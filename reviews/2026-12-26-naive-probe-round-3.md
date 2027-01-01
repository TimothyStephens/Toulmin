# Naive-agent probe campaign, round 3 (2026-12-26)

Rounds 1 and 2 are `reviews/2026-12-26-naive-probe-round-1.md` and
`-round-2.md`. This round went to the inventory areas no probe had reached
(round 1's list, items 1, 2 and 9: the claim lifecycle and the object
store, batch assembly and the torn tail, `tm-files`' persisted state) and
ran a naive, docs-only probe of the claims workflow. Four agents, in
parallel, against the binary built from c6ee91e; artefacts under
`.dev/probe/out/r3-*.md` while the checkout exists.

## Method and scores

| Probe | Agent's knowledge | Result |
| --- | --- | --- |
| Claims workflow (naive, docs only) | `docs/user/*.md`, `docs/errors.md`, `--help`, `fixtures/` | 90 scenarios predicted before any run, 88 run plus 14 follow-ups; 68 passed; 0 contradictions of the docs; 17 gaps, 4 imprecisions, 5 self-inconsistencies (every one a documented or design-conformant behaviour on inspection), 3 probe errors |
| Claim lifecycle and object store (informed hunt) | code, design 5.6, 6.x, 7.x, 9, 11.21, the binary | 4 medium (all in the object store), 4 low, 1 nit; the whole state machine, budgets, confirmations, 7.3 columns and flag transitions sound |
| Batch assembly and torn tail (informed hunt) | code, design 3, 11.3, 11.21, the record spec, the binary | 1 medium (a HEAD whose fields contradict the last batch is written over), 1 low, 1 design question, 1 nit; nine torn-tail shapes, every HEAD and packed-segment state, 25 SIGKILLs over 36 crash iterations, 3 concurrent writers (60/60), SIGSTOP fencing and racing breakers all sound |
| `tm-files` persisted state (informed hunt) | code, design 6.x, 11.7, 11.17, 11.19, the binary | 1 high and 2 medium already ruled on (the directory stat test, deferred to before gate C on 2026-12-20, with two further invisible changes found; `file hash --again`'s labels, 2026-12-19; one bad path ending the scan), 1 medium fixed (`table spec` over a file rewritten during the parse, landed on a 1.5 M-row table), 8 low (1 fixed, 1 documentation), 7 owner questions; identity, versions, the fold, the rebuild's carry-over, the parse cache's trust model, rename codes and the threshold boundary sound |

## Fixed this round

Object store (decisions "2026-12-26 kept objects compared with their
address at every read"):

- A kept object is decompressed through SHA-256 and compared with its
  address at every whole read (`Record::object_bytes`,
  `Record::inflate_object`, behind the Core's `read_bytes` and
  `bytes_file`): an object altered or truncated in the record is `E2103`
  and serves no check, no table and no scratch copy. Before, a valid zstd
  stream of an altered table at F1@v1's address gave `tm claim check` a
  recorded `assertion: fails` and `tm file rows` the altered rows; only
  `tm audit` would have found it.
- `tm file keep` over an address that already holds an object checks that
  object and replaces a corrupt one with the verified copy. Before, keeping
  a second file with the same content over a truncated object reported
  `kept: true, compressed_size: 0`.
- The keep's `E3203` for a file changed between the plan and the copy names
  the version.
- A claim's planned keeps are measured against `keep.budget_mib` again
  under the lock (as `tm file keep` already did).
- An empty `--qualifiers` is recorded as none.
- 11.21 Objects (design, `docs/spec/record.md` and `docs/spec/formats.md`)
  states the read-time comparison and the replacement.

Record (decisions "2026-12-26 a HEAD contradicting the last batch is
refused at lock time"):

- The lock walks to the last committed batch before `HEAD` (the open
  segment's frames up to `HEAD.offset`, as the boundary check already did,
  plus one payload read; at offset 0, the previous segment's last frame) and
  refuses `E2103 … head_field_mismatch` when `HEAD.last_id`, `seq` or
  `batch` disagree with it or `HEAD.epoch` is below the batch's; before the
  first batch, a HEAD that is not `seq` 0, `batch` 0 and the genesis. Before,
  `tm audit` reported the edited HEAD (exit 4, repairable), then any locked
  command, `tm status` included, wrote a batch on top of it and every later
  audit reported `fork_prev_mismatch` for good.

Files (decisions "2026-12-28 `table spec` hashes the file again after the
parse, and checksum list names are folded to NFC"):

- `tm table spec` hashes the file on disk again after the parse and refuses
  with `E3203` ("changed while it was being read; run the command again")
  when the bytes differ, through the one guard `parse_pinned` already had
  (`ops::still_pinned`). Before, a table rewritten during a long parse had
  its `dec` scales measured on the new bytes and its table cached under the
  old version's fingerprint; `tm file rows` then served, from the cache, a
  value the pinned bytes never held, until an audit of a cited version.
- A checksum list's names are folded to NFC before the comparison, as
  manifest entry names are: `md5sum *` beside files whose names the
  filesystem stores decomposed no longer reports `E3004` on the right
  digest. `ChecksumLine::name`'s documentation says what is compared (the
  entry names: a single file under its own name).
- `tm status --refresh`'s help says that an input above the inline threshold
  is left unconfirmed unless `--hash` is given too.
- The runbook row on the directory stat test names the two further changes
  the hunt found invisible to plain `tm status`: an entry added or removed in
  a subdirectory, and a change of `manifest.ignore`.

Documentation (the docs probe's 17 gaps and 4 imprecisions, as far as the
behaviour is settled): `docs/user/getting-started.md` now states the action
file's shape and codes (`E1003`, `E8103`, `E8104`, `E6201`, `E8101`), the
output streams and the exit of a declined `tm apply`, that a file applied
twice records its reviews twice, the `--state` values, that `c1` is a usage
error, what `tm claim history` holds, the add-time codes (`E6001`, `E6007`,
`E3302`, `E6002`) and that a page beyond the count or an unregistered panel
is recorded `fails` without a flag, that `tm report add` on a registered
report rescans, that a claim with no span is not flagged, one `text
drifted` per drifted span, that `update-text` records a revision even with
no drift, which verbs a retracted or superseded claim takes, the span flags,
that a review does not clear `assertion fails`, the flag subjects and the
order of the status lines, and that read commands print JSON with or
without `--json`; `docs/user/claims.md` the same at the citation, kind,
assertion and page sections; `tm claim list --help` names what the states
mean.

## Probe findings that are the design as written (not changed)

From the docs probe, checked against the design:

- A failing evidence check (page beyond the count, panel not registered)
  raises no flag: 5.6 defines `assertion fails` only, and 7.3 refuses keys
  alone at add time. The `0 ` before the version in the detail is 7.3's
  `<i> <subject>: <reason>` clause index.
- `tm claim check` and `tm claim review` on a retracted or superseded
  claim: section 9 names `E6202` for `update_text`, `retract` and
  `supersede` (item 70) and not for them.
- A declined `tm apply` exits 0 with `confirmed: false`, as `tm file keep`
  exits 0 with `kept: false`; `E3204` is the catalog's code for a claim's
  first keep alone.
- A non-JSON action file is `E1003`: section 9's `apply` row lists it.

From the tm-files hunt, already ruled on:

- An entry rewritten in place inside a registered directory, one added or
  removed in a subdirectory, or a `manifest.ignore` change: plain `tm
  status` and `--hash` record nothing and raise no flag; `--refresh`
  records the version. The scan compares the directory's own stat, not
  each entry's (items 28 and 30): p8-prep review M1, owner's choice (b),
  2026-12-20, to be fixed before gate C; both guides state it.
- `tm file hash --again` decides no second equivalence, so a re-sorted
  kept table is `content changed` from it and `metadata only` from `tm
  status`, and `evidence moved` depends on which command found the edit:
  punch list item 13, 2026-12-19, "no code change in gate A"; claims.md
  states it.
- One registered path that refuses (a link out of the repository, a mode
  000 file, a FIFO, a non-UTF-8 entry name) ends `tm status` before the
  commit: section 9's `status` row has a read fault propagate out of the
  command, which "writes no version for that file on that run"; its errors
  cell says "None" (for the owner, below).
- A file of exactly `hashing.inline_threshold` MiB is hashed in a plain
  scan; only "above" is unconfirmed (item 30).

## For the owner (round 3 additions)

- Whole-file citation of a kept version whose object and file are both
  gone: recorded `evidence: holds` with the assertion `not_checkable`,
  while a `cells` citation of the same version is `E3203` (ruling F2,
  2026-12-16, as the user guide states it). One rule for every citation
  type?
- `tm audit` lists nothing for a kept object missing from the store:
  `verify_objects` walks what is in the store, and the kept state is in the
  index, which the audit reads only under the lock. A `kept_object_missing`
  finding under the lock, exit 4?
- A registered report whose file is missing is invisible to `report
  check`, `report list`, `report spans` and `status`; `claim add` on it
  succeeds; `claim review` fails with a bare I/O error (5.4 needs the
  report's fingerprint). A status line and a code?
- A verdict `error` (a column dropped by a spec change, `E6005`) raises no
  flag; the owner finds it on the claim page alone.
- `claim update-text` with unchanged text records a revision, which
  outdates every pending review export of the claim (`E8101`): a no-op
  refusal, or a "sentence unchanged" line?
- `claim review` and `claim check` on a retracted or superseded claim are
  recorded (7.1's diagram has `review` from `promoted` only).
- A page beyond the count or an unregistered panel at add time is recorded
  `fails`, while an absent key is `E6003`: by citation type, as 7.3 reads?
- `tm claim check` prints no "file on disk differs" line (ruling m2 names
  add, supersede and revise).
- `E6201`'s catalog text ("unknown ref") also covers a `--ref` that is not
  the next one and an unregistered report; `E8103` ("malformed action
  file") does not cover a non-JSON file (`E1003`). Catalog wording.
- A `HEAD.segment` one past the segments present with `offset` 0 while the
  previous segment is plain and unsealed is accepted by the lock and the
  verifier; the writer opens the next segment and the previous is never
  packed. Refuse, or report?
- A torn tail has no plausibility bound: a HEAD replaced by an older copy
  (a backup restore, a stale `HEAD.tmp` rename) makes the next lock
  truncate every committed batch after it as a torn tail, and the audit is
  then clean. The writer never leaves more than one whole batch past HEAD,
  so two or more whole, linked frames there can only be a rollback: refuse
  with `E2103`, or name the count of whole batches about to go?
- `tm lock break` over an empty lock file waits the full takeover period
  and prints the holder as `:0`; a `lock.stale` beside a stale `lock`
  records the second displaced holder only; an unknown event type on the
  main chain is counted nowhere in the audit; the segment limit is
  reachable through the API alone; `HEAD.epoch` rises at every lock, so
  3.1's "the epoch of the last successful batch" reads as 11.21's lock-time
  write.
- `tm status --refresh` alone leaves every untouched file above the
  threshold `possibly changed (unconfirmed)` with 5.6's reason "Stat
  changed on …", its confirmation discarded, until `--hash` (item 30's
  letter for an entry with no previous snapshot; the same after the index
  file is deleted, since the stat cache goes with it): should `--refresh`
  imply `--hash` for what it un-confirms, or the reason read "not confirmed
  on this host"?
- `tm status` ends at the first registered path that refuses, and the
  other inputs' hand edits stay unrecorded across runs: skip and report the
  bad path, as a missing one is, or keep the row's propagation and fill its
  errors cell?
- A `--defer-hash` registration is outside the scan: not counted in
  `scanned`, its deletion never reported, `tm file hash` on it `E3203`.
- A path can be both a report and a registered input (`tm file register
  report.md` succeeds; `tm file rename F1 report.md` is accepted).
- Item 44 admits control characters in an identity: a path holding a
  newline registers and prints on two lines in `tm status` and `tm file
  list` (round 2 made the action-file listing printable).
- `--types` splits `COL:TYPE` at the last colon and `--missing` at the
  first (item 83's letter), so a column named `a:b` can take no missing
  tokens; and a `--missing COL:TOKENS` whose column names no `--types`
  column is a silent every-column token, so a typo (`pdaj:NA`) reaches
  `E3102` naming a row and column that look right. An unknown column as
  `E3103`?
- A registered identity through a symbolic link is the target's path
  (`relative()` resolves every link; item 44 calls the identity the
  spelling on disk): the owner types one path and the record holds another.
- Deleting `index.sqlite` is the only manual rebuild, and it drops the stat
  cache (the designed rebuild on a schema mismatch carries it): a `tm index
  rebuild` verb with 11.17's carry-over?
- A directory, or an unwritable cache directory, at a parse-cache path
  refuses `file rows` with the I/O error instead of being a miss (item 48
  (a)'s "never a refusal of its own" covers a file that does not read).
- A checksum list written away from its files (`sha256sum data/x.tsv` at
  the repository root) is `E3004` for a right digest under a name the
  entries do not have (item 50): a rule for such lists?
- Cost, for the NFR budgets: a 10,000-entry directory is a 2.5 MB
  `file.version_added` line and 62 s per new version, 100,000 entries
  27.5 MB and a 33 s `tm file show`; `tm table spec` over 1.5 M rows takes
  51 s in the typed-value conversion (`parse.rs`), not in DuckDB; `tm file
  register` prints a directory's summed entry sizes as "(N bytes)".
- The docs probe's remaining gaps: the `--json` field names of the read
  verbs (the pages' `tm-data` and the design's read-interface table hold
  them), and a flag catalogue in the user guide (5.6 is pointed to).

## Status at the end of round 3

The chain over the whole round-3 tree, in the sandbox at `-j1` on
2026-12-28: `cargo fmt`, `cargo clippy --workspace --all-targets -D
warnings`, `scripts/ci/spec-drift.sh`, `cargo test` for tm-formats,
tm-claims, tm-record, tm-files, tm-checker, tm-core and tm-cli, and
`validate.py --check` over the 26 parse-spec conformance cases: every step
exit 0, no test failed. Spec-drift failed once on the first run, since the
11.21 Objects paragraph had been edited in the design and
`docs/spec/record.md` but not in `docs/spec/formats.md`, which mirrors
11.21 too; the paragraph was copied there and the script rerun alone (it
is the only step that reads `docs/spec/`; no crate source changed after
the run). The new tests all ran and passed: the two object-store tests and
the two lock tests in tm-record, `kept_object_integrity` and
`pinned_bytes_recheck` in tm-core's scenarios, the NFD checksum name in
tm-files.

Not run here, as on every sandbox run: the two `tm-record` lock tests that
need `TM_NFS_DIR` (the CI NFS loopback mount) and the `tm-cli` error-code
diff that CI runs afterwards with `-- --ignored`; both are `#[ignore]`d by
design and CI covers them.

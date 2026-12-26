# Naive-agent probe campaign, round 1 (2026-12-26)

Branch `full-review-fixes` at 55488cc. Method: agents that had never seen the
conversation, each given one artefact, so that what they got wrong measures
what the artefact fails to say. Naive probes (documents only, no code, no
binary) wrote predictions that were then run against the real binary; informed
hunts (code and design) had to reproduce each finding. The agents' full reports
were written to `/tmp` and lost when the session ended; this file is the
summary from their returned results and from the reproductions run here.

## Method and scores

| Probe | Input given | Result |
| --- | --- | --- |
| CLI documentation (naive) | `docs/user/*.md`, `docs/errors.md`, every `--help` text, `fixtures/` | 50 scenarios predicted; 45 passed against the binary. Of the 5 failures, 2 were documentation gaps, 1 a documentation precision item, 2 probe-side setup errors (verified by hand). |
| Record format (naive) | `docs/spec/record.md`, `docs/spec/formats.md`, `docs/errors.md`, audit/lock help | Own canonical-JSON serializer and verifier: 43 checks OK, 0 mismatches against a 21-batch record (the writer's bytes reproduced exactly). 57 corrupted records written from the spec; the binary handled every one correctly; the 13 "misses" were the spec's silence on finding names, codes and exit codes. 25 reader-side points the spec does not state. |
| Library docs (naive) | doc-only extracts of `tm-record`, `tm-fsfacts`, `tm-files` | Verdict: none callable from the docs alone. 39 contradictions, 47 undefined references ("D19", "item 27", "11.7"), 542 edge questions. Discounted: "cut parameter lists" (14), an artefact of the extractor, since fixed. |
| Inventory | design, crates, tests | Every gate-A error code has a test; E2005, E2007, E2010, E3104 only in unit tests. Ten least-tested areas listed below. |
| Test audit (informed) | `tm-cli` and `tm-core` tests | 17 assertions that cannot fail, 13 flakiness items, one real bug, 14 of 16 `--json` shapes never asserted field by field, five specified test additions. |
| Record/fsfacts hunt (informed) | `tm-record`, `tm-fsfacts`, `tm-index`, `tm-core` drivers | 2 HIGH with reproductions, 3 MEDIUM, 5 LOW/NIT. |
| Bloat and performance (informed) | `tm-core`, `tm-cli` | 14 duplication items (~180 removable lines in one), 8 dead items, a ranked top ten. |
| Security hunt (informed) | view, apply, paths, untrusted tables | 16 findings: 1 high (a registered file swapped for a link out of the repository is followed on every later read), 6 medium, 9 low or nit; the sanitizer, the templates, `actions.js`, every SQL interpolation, the JSON caps, the PDF loops and the lock protocol under 50 parallel commit rounds held. |
| File lifecycle (naive, round 1b) | design 5.6, 6.1 to 6.3, 11.19, the `file.*` and `status` rows, user docs sections 2, 5, 8, help texts | 50 scenarios; 21 passed as written. Of the 29 failures, 4 were setups killed by another agent's cleanup, 10 were setups that needed `tm report add` and claims 1 to 6 (outside the texts given), 13 were a measurement error (fingerprints counted in `file show` JSON); re-run by hand, every rule held: a same-size in-place edit, a size-changing edit, a mtime-preserving rewrite under `trust_ctime false` and `hash --again` each record a new version `changed outside a run`; a re-sorted kept table is `metadata_only`, an unkept one `content_changed`; a recompressed `.gz` of the same content is `metadata_only`. One prediction was wrong on a fact the docs leave out: `hashing.inline_threshold` defaults to 64 MiB, so a 2 MiB file is hashed inline. |

## Security findings (informed hunt; reproductions in `.dev/probe/out/security-hunt.md` while it exists)

1. **High.** A registered path replaced by a symbolic link is followed out of the repository on every later read: `tm file hash`, `keep` and `tm file rows` recorded, stored and served `/etc/hostname` as `F1@v1`. The boundary ran at registration only. **Fixed**: every read resolves the path and refuses one outside the repository (`E3001`).
2. **Medium.** A FIFO at `main/lock` hung every writer, `tm lock status` and `tm lock break`; a link named `lock` was read as a holder. **Fixed**: the lock is opened without following a link and without blocking, must be a regular file, and is read with a cap.
3. **Medium.** `tm init --attach` accepted a record inside the repository, which could then be registered as its own input. **Fixed** (`E2002`, as `--record`).
4. **Medium.** `tm apply` printed `exported_at` raw; `ESC[3A ESC[J` in it erased the item listing the owner confirms. **Fixed**: `exported_at` must be a time (`E8103`); every listing line and the prompt escape control characters.
5. **Medium.** The action file was uncapped: a 70 MB note became one 73 MB event, 20 000 items one batch, and every replay paid. **Fixed**: 1000 items, 4000-character notes, an 8 MiB file.
6. **Medium, for the owner.** Nested blockquotes make the view's Markdown step quadratic (10 000 `>` took 65 s). Not changed: a cap on nesting or on sentence length is a design choice.
7. **Medium.** The report span scanner was quadratic in unclosed `[` per line (40 000 took 27 s on every `tm status`). **Fixed**: linear.
8. **Low-medium.** Decimal digits were parsed into a big integer before the width check (300 000 digits took 47 s). **Fixed**: a 6,400-digit cap on the text.
9. **Low.** Exports and audits wrote through symlinks inside `audit/`; the apply listing omitted the outcome and the note; fixed temporary names followed planted links; the lock was read whole; a non-UTF-8 `--record` left a half-initialized project; a refused attach could leave the project file; a malformed lock printed `held by :0`. **Fixed** (all). A symlink inside a registered directory is hashed as item 28 says (noted for the owner).

## Findings that are bugs (ordered by severity)

1. **HIGH. A locked command truncates the open segment to a `HEAD.offset` that is inside a committed batch** (`tm-record/src/lock.rs`, `truncate_torn_tail`). Reproduced: `HEAD.offset` set 5 bytes into batch 3; `tm audit` reports `head_offset_mismatch` (correct), but `tm status` truncates batch 3 and appends batch 4 after the stump; every later command fails `E2103 … not a batch header`. Violates 3.1 ("nothing truncates it"). The 2026-12-24 "not changed" note (my own, not an owner ruling) assumed `HEAD.offset` is right. **Fixed in this round**: the bytes up to `HEAD.offset` must frame exactly, else `E2103 head_offset_mismatch` at lock time.
2. **HIGH, owner ruling needed. A `HEAD` rolled back to an earlier batch boundary makes committed batches a "torn tail"**: `tm audit`'s own lock truncates them, records `chain.torn_tail_truncated`, and the next audit is clean; `tm file list` lost F1. The writer never leaves more than one frame beyond `HEAD.offset`, so two complete valid frames there is a state it cannot produce (a restored backup, an rsync that copied `HEAD` first, a tamper, or the N2 window). Proposed rule for 3.1: never truncate more than one complete valid chain-continuing frame; refuse with `E2103` otherwise. Not changed: it is a rule 3.1 does not have.
3. **MEDIUM. Two breakers of a stale lock can both hold it with one epoch**: the second breaker's `rename(lock, lock.stale)` can move the first breaker's fresh lock aside, and nothing checked that `main/lock` was still the holder's own inode. Partial demonstration: a holder whose lock was moved aside and replaced by a same-epoch copy committed. **Fixed**: `finish_lock` checks the inode after the HEAD write; the append's step 3 checks it too (`Lock::still_held`).
4. **MEDIUM. `HEAD.segment` far beyond the files with `offset` 0 makes every locked command loop under the lock** (`resume_seal` over `1..HEAD.segment`), heartbeat alive, so no takeover. **Fixed**: refused at lock time as `head_field_mismatch`, as the verifier already names it.
5. **MEDIUM, owner to confirm the reading. The racy-mtime rule compares the current mtime with this scan's marker**, not the stored snapshot with the marker of the scan that stored it (racy-git). A same-granule, same-size edit is never re-hashed on a coarse-timestamp filesystem. Reproduced with an emulated coarse granule. Proposed fix: do not cache a snapshot that is racy against its own scan's marker. Not yet changed.
6. **LOW. The verifier accepted a batch of zero events** (writer never produces one). **Fixed**: a header with `n` 0 or `len` 0 is not a header.
7. **LOW. Verifier gaps**: `HEAD.epoch` below the last batch's epoch; a stray segment beyond `HEAD.segment + 1`; a kept object that cannot be opened ended the audit with an I/O error instead of a finding. **Fixed** (all three).
8. **LOW. A taker that died between renaming a stale holder aside and writing its own holder** left an empty lock beside `lock.stale`; the next waiter renamed the empty file over the record, losing the displaced holder. **Fixed**: the empty file is removed instead.
9. **LOW. `record.json` and `HEAD.tmp` were written through `File::create`**, which follows a planted link. **Fixed**: exclusive create, a symbolic link refused.
10. **LOW. A refused `tm apply` leaves the Core's source labelled `static-view`** (`tm-core/src/ops/apply.rs`, restored on success only). No effect on the CLI (one command per process); wrong for library use and tests. To fix in round 2.
11. **LOW. Both test fixtures declare `tmp: TempDir` first and document it "dropped last"**; fields drop in declaration order, so the directory goes before the Core. Silent on Linux. To fix in round 2.
12. **LOW. `hash_file` has a stat-then-open window for a FIFO** (stated in a comment). Fix: open with `O_NONBLOCK`, `fstat` the descriptor, refuse anything but a regular file. Round 2.
13. **NIT**: the binding and project file writes lack a directory fsync; `**` in `manifest.ignore` is two `*` (neither crosses `/`), and patterns are not NFC-normalized while entry names are; the racy marker is one file in the repository root though an input may live on another filesystem; the step-3 lock re-read can see a torn in-place heartbeat write (unconfirmed; the inode check reduces it).

## Documentation defects

From the CLI probe (user docs and help texts):
- `getting-started.md` section 8's code block uses `F6@v1` and `F7`, which the walkthrough never registers; it cannot run as printed, and it mixes the removable and rename examples in one block.
- The lock is described as "waits and says who holds it" (section 8) and as exit 3 "not acquired" (exit codes); nothing says when one becomes the other.
- `evidence not kept` is a "label" in `file keep --help`, "carried" in section 8, and "flags and labels" are distinguished in `status --help` without a definition anywhere.
- Review outcomes: help says `confirmed, disputed, question`; section 6 says "confirm", "dispute", "question".
- Help texts leak design references ("11.8", "11.9", "5.6 name", "files.rows", "claims.show", "checker.describe_steps", "audit.last") that the user docs never define.
- Options with blank help descriptions: `file hash --again/--checksums`, `file register --title/--description/--source`, `claim retract --reason`, `claim review --note`, `settings set <KEY> <VALUES>`, the `<REF>` arguments, `file panels <NAMES>`.
- `tm help --help` fails with "unrecognized subcommand".
- Settings ranges (`keep.warn_mib`, `keep.budget_mib` are 1 or more) are in the design table but not the user docs; the probe predicted 0 to be legal (the binary refuses with `E7002`, correctly).
- `tm doctor` prints "DuckDB: v2.0.0"; the docs promise "the engine version".
- `tm table describe` reports an invalid steps file as `"valid": false` with exit 0 (a read verb's result, by design 726); `claims.md` says only that it "validates".
- `--json` output of write commands and the text formats are undocumented; the `rule` and `owner_command` error members have no meaning given anywhere.
- About 80 questions a user would need answered that the documents do not (the full list was lost with `/tmp`; the categories were exit codes per situation, idempotence of re-running each command, `0 spans` and refs without spans, what each command prints).

From the library-doc probe (discounting the extractor artefact):
- `tm-record`: the epoch rule in the public docs ("incremented") contradicts `lock_tests.rs` (above both HEAD's and the stale lock's); README says `verify() -> Vec<Finding>` but it returns `Result`; `E2103` covers at least eight situations; `E3203` means "hash mismatch" in `keep` and "absent" in `open_object`; `Head::write`, `seal`, `resume_seal`, `keep` are public with no word on whether callers may bypass the lock.
- `tm-fsfacts`: `decide` is documented as "The item 30 decision." and `Context`'s variants appear nowhere; `Manifest::build` leaves symlinked directories, dangling links and FIFOs unspecified; lib.rs's "two writers" omits `racy::Marker::touch`.
- `tm-files`: every `E3201` depends on "item 46's table" / "6.3", never reproduced; the cell-typing rules behind `E3102` live in fourteen docs of private functions; `page_count` lists `E3302` and no `Io`; `Candidate::of_file` returns `None` for a non-gzip `.gz` while `decompressed_fingerprint` returns `Err`.
- Across all three: bare "D19" / "item 27" / "11.7" pointers the reader cannot follow; `EventId` reused for five different digests.

From the record probe (the spec, for the owner): finding names (`head_offset_mismatch`, `head_field_mismatch`, `torn_tail_beyond_head`, `fork_prev_mismatch`, …) are never mapped to `E2101`/`E2102`/`E2103`; `E2101` is produced nowhere in record.md; the batch header (`b`, `n`, `epoch`, its canonical form) is covered by no hash and no reader check is stated; `HEAD.epoch` vs batch epochs after a locked command that wrote nothing; `E1002` vs `E2103` for a stored-line fault (11.2 vs 11.12); `project.init` in 11.3 is not an event type (11.16 has `project.created`); missing `HEAD`, missing segment, `HEAD.tmp`/`lock.stale` leftovers, a symlinked lock, wrong-typed or extra HEAD members; `record.json` field forms (`project_id`, `owner_id`, `hash_alg` other than sha256); the directory layout after `tm init` (only `main/` and `objects/` exist of the nine named); whether a batch may be empty; what `tm audit` does on a read-only (newer `format`) record; exit codes and the audit's output form; where chain findings go (`audit.completed.counts` has no chain count).

## Test-suite defects (tm-cli, tm-core)

- Assertions that cannot fail (17), the worst: the citing-rows check inside an `if let` (`cli.rs:4932`); permission-gated tests that skip silently as root (`cli.rs:439`, `5289`) while `project.rs:606` fails instead; `index_rebuild_budget.rs` asserts under 60 s for 2,000 events (~1000× the budget); `phases.carry == ZERO` where nothing writes it; `report_add.rs:124` `assert!(added.registered)` on a first add; `settings.rs:712` `u64_of == 0` then `int == None` (a regression to `Some(0)` passes both); loose floors (`>= 60`, `>= 40`) where exact counts exist.
- Flakiness: the `E2201` test waits the 30 s floor against a 500 ms heartbeat and is load-sensitive; whole-second sleeps for `at`; same-size in-place edits detected by stat (filesystem granularity); `sha256sum` shelled out (absent on macOS); ordered comparison of arrays with no `ORDER BY`; `shared()` fixture never dropped.
- Coverage: E3003 and E3104 have no producing test in either crate; the op-level `# Errors` paths of `claim_add`, `claim_check`, `claim_retract/review/supersede/update_text`, `file_hash`, `file_panels`, `file_register`, `report_check`, `settings_set`, `status`, `table_spec::set` are reached only through the binary; never invoked: `file list --level tracked / --kind output / --cited false / --retired true / --analysis`, `table spec --nan/--inf/--no-header/--delimiter`, `table preview --columns`, `claim review --outcome disputed`, `apply --yes-override`, `audit --since <id>`; no test of a successful `lock break` or `lock status` with a holder.
- Five additions specified (to write in round 2): a core-level two-process heartbeat test producing `E2201` without the 30 s wait, with the takeover mirror case; a refused `apply` leaving source and chain untouched; `bytes_unavailable_reason` over the real `files.show` shape; a rebuilt index equal to the synced one over a sealed segment; `tm table spec` and `tm status` over a non-UTF-8 path, a Latin-1 body and an empty body (`E3003`, `E3104`, the zero-row spec).

## Bloat and performance (tm-core, tm-cli)

Ranked by gain per line: compute the flags once in the export (the index page, file list and flags page each recompute them: four to five full passes); `current_verdict` as one targeted query instead of parsing every verdict body (key maps included) per claim; a `Core::read` helper for the read-transaction preamble repeated 45 times (~180 lines); one idempotence check per folded event instead of three, and per-batch timing; `preflight` returning the spans `rescan` writes (halves report I/O in five commands); cache `(sentence, state)` per ref in `drifts`; replace `tm-cli`'s six mirror enums with `value_parser` functions; collapse the one-variant `Actor`; a `OnceLock` for the ammonia `Builder` (rebuilt per sanitized string); delete the dead items (`files_bytes`, `html_path_under`, `is_claim_added`, `Locality::suitable`, `Core::with_source`, `ops::split`, `Source::plain`, `stat_cache::all`, `ReadIn.journal_lines/receipts`, the `Sync` payloads nobody reads) and collapse `Error::Record`/`Error::Claims` into `Error::Format`. `files_bytes` is a design-table query not yet exposed: the owner says whether it stays.

## Least-tested areas (inventory)

1. `tm-core/src/ops/{mod,claim_add,claim_check,file_attrs}.rs` (3,093 lines, no unit tests): keep/copy into the object store, size rules, `plan_keeps`/`apply_batch`, only via `cli.rs`.
2. `core/batch.rs` and `ops/read_in.rs`: batch assembly and the torn-tail event; `E2101` only in one scenario.
3. `record/scan.rs` (0 unit tests), `segment.rs`: three conformance tests.
4. `record/lock.rs`: fencing and takeover; the NFS tests are ignored without a mount.
5. `core/view/pages.rs` (1,788 lines, 1 unit test): no per-page escaping test.
6. `core/audit.rs` HTML; `html_path_under` unvalidated and unnamed by any test.
7. SQL identifier quoting (`quote_ident`, `translate::q`, `parse::sql_str`): no case has a `"` in a column name.
8. Index persistence (`index/apply.rs`, `stat_cache.rs`, `tm-index`): `fold_event` and 11.17 idempotence never named.
9. `tm-files` persisted state (identity, version, fold, parse cache: 1,082 lines, 0 unit tests).
10. The apply path (`ops/apply.rs`, `claims/reviews.rs`): browser-sourced input becomes chain writes, one scenario test.

## Status at the end of round 1

- Fixed in the working tree (tm-record), verification running: findings 1, 3, 4, 6, 7, 8, 9 above, with six new tests.
- Round 2 (next): findings 5, 10, 11, 12, 13; the documentation defects; the test-suite items and the five additions; the bloat top ten; probes of the five least-tested areas (naive design probes for 3.1 lock semantics, 6.x file states, 11.20 view escaping; informed hunts for SQL quoting and the index fold).
- For the owner: finding 2's rule; the racy-rule reading (5); the spec gaps of the record probe; `files_bytes`; the finding-name-to-code mapping.

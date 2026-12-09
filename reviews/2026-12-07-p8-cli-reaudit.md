# Re-audit: p8-cli at 1224a69 against the design review of cd193ef

Reviewer session, 2026-12-09. One pass of branch `p8-cli` against
`reviews/2026-12-07-p8-cli-design-decisions.md` (committed in cd193ef).
Read: that review; the 26 commits `cd193ef..1224a69` in order
(`git log --reverse`); the 15 new `docs/decisions.md` entries (lines
2172 to 2288); the design, runbook, and spec diffs; the code diff in full
(`tm-core`'s `audit.rs`, `ops/doctor.rs`, `ops/table_spec.rs`,
`ops/claim_add.rs`, `ops/view_export.rs`, `settings.rs`, `read/files.rs`,
`ops/file_attrs.rs`, the scenario diff; `tm-cli`'s `main.rs`, every
command file, `doctor_report.rs`, the `tests/cli.rs` diff, the README);
and, for the m2 and m4 questions, `ops/claim_check.rs`, `ops/mod.rs`'s
`table_of`, `locate_bytes`, `read_version`, `version_by_handle`,
`spec_of`, `read/audit.rs`, `index/apply.rs`'s `audits` fold,
`actor.rs`, `settings.rs`'s `harness_env_vars`, and the owner-operation
call sites of `claim_row`, `revision_content`, `latest_version`, and
`citable`.

Per the request I ran no test suite and no build. **The owner reports
that the workspace tests, the error-code diff, clippy, and CI passed;
that is recorded here as reported, not observed.** [Certain] means I
read it this session; [likely] is an inference from code read and not
run.

## Verdict

**Merge.** Nothing blocks it. Every owner ruling was applied, each
design edit comes before the code that depends on it, and every file
touched is explained by a ruling [Certain]. Nothing under
`conformance/`, `docs/spec/checker.md`, or the license files changed, and
nothing was built for gates B to D [Certain].

One Minor stays open, **r1**, which is the part of ruling m2 that was
not done. The audit still reads two of its inputs from the index: the
audit that `--since` names, and each cited version's pinned fingerprint
and spec used in the re-run. Even so, the design sentence added on this
branch says "a forged index row changes no audit result", and the
decisions entry says a forged cited fingerprint is "never read as
clean". Neither statement holds (see m2 below). It changes no stored
format, and in gate A it shows up only with a forged index, so it does
not block the merge. I recommend the builder close its design and
`--since` parts on this branch before merging: that is one narrowed
sentence, one runbook row, and about 20 lines. The cited-version part
should be built on the parse-cache branch before gate A acceptance.

One Minor needs the owner's ruling, **r2**: `harness.env_vars`
replaces the built-in harness variables instead of adding to them.
There are also eight Nits.

## The six Minors and nine Nits

| # | Status | Evidence |
| --- | --- | --- |
| m1 | Closed | Item 80 edited first (29fd39c), code 6f09333. `stopped` writes `files`, `verdicts`, `open` as `null` and `ran` `{verification:true, rehash:false, rerun:false}` (`audit.rs:297-311`); `html` prints "not run: verification found N finding(s)" under all four sections and a heading line naming what did not run (`section`, `html`); `audit_names` asserts the nulls, `ran`, and the page; a unit test renders both shapes. Residue in Nits t6 and t7. |
| m2 | **Open in part (r1)** | Design 3e2d65f, code 2d734bc: the stored verdict, the revision's content, the kind, and the latest version's expected fingerprint now come from the chain (`chain_event`, `audit.rs:492`; `read_version` at `audit.rs:426`). Still from the index: the `--since` audit (`since_audit`, `audit.rs:119`) and, through `check` → `cited_versions` (`claim_check.rs:47`) and `table_of` → `spec_of`, every cited version's pinned fingerprint and spec in the re-run. See m2 below. |
| m3 | Closed | Item 83 and the `table.spec` row edited first (0d06e7b), code 8370c2b: `table_spec::draft` and `set_from_flags` (`table_spec.rs:104`); `commands/table.rs` builds `Flags` and renders, nothing else. Residue in t4. |
| m4 | Closed differently | Held back to gate B (fd5092e): a sentence in item 83 and a runbook section 6 row (`runbook-to-p1.md:162`); nothing built. The design's own list, "Items held back from gate A" (design line 1370), was not updated (t2). See m4 below for the reading. |
| m5 | Closed | Item 83's rule (94879f6), code 8a0b10a: clap value parsers over the Core's own `parse` (`main.rs`, `version_handle` … `since`); `tm-cli/src` constructs no catalog error (grep for `Code::`, `Error::code`, `FormatError::new`: only `exit_code`'s match arms). Residue in t4. |
| m6 | Closed | Doctor row edited first (180b2d2), code 909421b: `doctor::Report::refusal` (`ops/doctor.rs:70`) decides `E2003`; `commands/doctor.rs` prints the report, prints the refusal on standard error, and exits `exit_code(Some(E2003))` = 1. Residue in t3 and t5. |
| n1 | Closed | 408a96c, `crates/tm-cli/README.md`. |
| n2 | Closed, one stale comment | Item 83 (1af5a80); guides 5dbdc9d (torn tail is exit 0; shortest round-trip decimal per 11.6; six double functions); `exit_code` lost the `E2101` arm in 8a0b10a (`main.rs:617-623`). The module doc at `main.rs:12-15` still lists `E2101` under exit 4 (t1). |
| n3 | Closed | 7.2 and the `claim.add` row (44bc7e9, `docs/spec/claims.md` mirrored), code 485d4c3 (`claim_add.rs`, the steps-null block); CLI case in `claim_add_refusals_name_their_codes`. See n3 below. |
| n4 | Closed | ca1a4bc, `runbook-to-p1.md:163`; nothing built. |
| n5 | Closed, one gap | de41f40: `report_file_verifies` (`view_export.rs:47`) checks `id_of` of the JSON, and of the HTML's `tm-data` block, against the name; the copy and the link rule use it; `Written.audit_skipped` is printed. The rest of the HTML page, outside its `tm-data` block, is not checked (t8). |
| n6 | Closed | b0fa77f: `u64_or` and `bool_or` replaced by `u64_of` and `bool_of` through `get`; the unit test holds every typed reader to its `DEFS` default. |
| n7 | Closed | 1cead12: `parity` runs twice; the second export (with `de.tsv` gone and its cache file dropped) asserts at least one refused entry, all `E3203`. |
| n8 | Closed | e8d91c8 then b76afe7: `rows_from_spelling`; `range_flags_with_keys` (`commands/mod.rs:257`) exits 2 for `--start` or `--limit` beside a `#` spelling. |
| n9 | Closed | adac5ea then a110884: `owner_done` (`commands/mod.rs:65`) on every owner verb (`init`, `status`, `file` ×7, `table spec`, `claim` ×6, `report add`, `apply` on all three paths, `lock break`, `settings set|unset`) and `harness_note` in `tm audit`; read verbs use `done` or `query`. |

## Item 8: the parse cache

The section 6 row (`runbook-to-p1.md:161`, 502957c) states the three
parts as ruled: (a) a schema check at every load, where a mismatch is a
miss (re-parse when the bytes are available, else `E3203`); (b) the
assertion is not checkable whenever the pinned bytes are unavailable;
(c) the audit re-parses and reports a differing cache under a new code.
It says the work is built "on its own branch before gate A acceptance",
lists the design edits, and names the parse-cache test that stays
[Certain]. Nothing for it was built here. `tm-files/src/parse_cache.rs`,
`ops/mod.rs` (`table_of`), and `tm-checker` are not in the diff. The
parse-cache test's only change is that its local `cache_file` closure
became the shared helper `cache_file(p, table)` for n7, and its
assertions are unchanged [Certain, the diff of `tests/cli.rs`].

## m1: can a stopped or partial audit still read as clean?

**In the JSON and on the page, no** [Certain]. Both stop paths
(`audit.rs:203`, before the lock, and `audit.rs:222`, the second verify
under the lock) go through `stopped`, which writes `null` for the three
parts, `ran.rehash` and `ran.rerun` `false`, and an `integrity` list that
is not empty. `html` renders `null` as "not run" and never as "none". An
error part-way through the re-hash or the re-run returns `Err` before
`write_report`, so no report is written that could be misread. The
command exits 1, or 4 for `E2103` [Certain].

**Through `tm audit last` and the view, yes, by design.** A stopped
audit records no event, so `audit.last` (`read/audit.rs:14`), `tm audit
last`, and the exported `index.html` and `audit.html` keep showing the
last *completed* audit. When that audit was clean, they show a clean
summary after a later audit found tampering. Item 80 says this
deliberately ("audit.last keeps naming the last completed audit, since a
stopped audit's report is on disk only"), and it cannot be otherwise
without trusting unauthenticated files under `<record>/audit/`. Nothing
at the point of reading says so, though: the result has no word
"completed", and section 10's `audit.last` row says "the last audit"
(t7).

## m2: when the index and the chain disagree

**About a verdict or a revision.** `recheck_verdicts` finds each
candidate through the index (the `claims` row and its current
revision's `verdicts` row). It then reads the `claim.checked` event by
ID and refuses with `E2103` when that event's `revision` is not the
index's `current_revision`. The whole audit stops there with no report,
and the command exits 4 [Certain, `audit.rs:535-547`]. It is not read as
clean. Two weaknesses remain, both outside r1:

- `E2103` is the record's "corruption" code, but here the record is
  sound and the index is wrong. This follows `read_version`'s existing
  convention.
- A *consistent* forgery of the candidate rows is not caught. For
  example, a deleted `verdicts` row skips the claim silently (`let
  Some(stored) = stored else { continue }`, `audit.rs:531`), and a
  `claims.current_revision` that points at an older revision together
  with its verdict re-checks the older one.

Both are the "index finds the candidates" half that section 9 and item
80 assign to the index on purpose. A cheap hardening would be to check
that each chain event's `ref` is the row's ref and to count the claims
that have no verdict row.

**About the last audit** [Certain, `audit.rs:119-147`, `index/apply.rs:84`]:

- `since_audit` reads the `audits` table only. `--since LAST` takes the
  index's newest row; `--since <id>` accepts any ID that has a row in the
  index.
- Neither form is confirmed on the chain. Item 80 defines `E7201` as "an
  ID that is not an `audit.completed` *on the chain*", and a row that is
  in the index but not on the chain passes.
- The row's `at`, taken from the index, decides which files are skipped.
- The resolved ID is written into `audit.completed.since`, which is an
  owner operation writing an ID it never confirmed. The section 9
  preamble (design line 640) forbids exactly that.

Re-reading the event by ID would close the confirmation. It would not
make `--since` forgery-proof, because its skip rule also trusts the stat
cache's `confirmed_at`, which lives in the same SQLite file (11.17;
`stat_cache.rs`). That trust is item 80's design and is acceptable, but
then the new sentence in item 80 and section 9's audit row ("the index
… is the baseline of nothing"; "so a forged index row changes no audit
result") is false for `--since`.

**`claim_check`'s `cited_versions`: does the rule cover it?** Yes. The
section 9 preamble says owner operations resolve their targets by event
ID and confirm them on the chain before writing, and that the index
only finds candidates. `claim.add`, `claim.check`, `claim.update_text`,
and `claim.supersede` all write a `claim.checked`. In it, the evidence
outcome is computed against `file_versions.fingerprint`
(`facts`, `locate_bytes`), the cache key and the bytes come from that
same index fingerprint (`table_of`), and `versions.parse_specs` records
the index's `parse_specs.spec_fingerprint`. None of these is confirmed
on the chain [Certain]. `tm audit` re-runs through the same `check`, so
its re-run baseline is the index too.

The decisions entry says a forged fingerprint there "shows as a changed
verdict, reported and never read as clean". That is true when the
latest version's fingerprint is forged, because the evidence moves
while the re-hash, now read from the chain, does not. It is false for a
cited version that is not the latest [likely, traced and not run]:

1. Claim C cites `F1@v1` by key. `F1@v2` is registered, its bytes are
   on disk, and v1 is not kept.
2. The true re-run gives evidence `not_checkable`, so the audit should
   report a verdict change.
3. Set `file_versions.fingerprint` for `F1@v1` to v2's fingerprint.
4. `facts` now sees "on disk and matching". `table_of` reads v2's bytes
   or cache as v1's table, and the evidence and assertion come out
   `holds`, equal to the stored verdict.
5. The re-hash of the latest version, v2, read from the chain, matches.

The audit completes clean.

**Before acceptance, or a section 6 row?** Make it a section 6 row on
this branch, built on the parse-cache branch **before gate A
acceptance**. Option 3(b) of item 8 decides "the pinned bytes are
available" exactly where `facts` and `locate_bytes` compare the disk
with `row.fingerprint`. If that fingerprint still comes from the index,
option 3's guarantee rests on the index. Resolving each cited version
through `read_version` and each spec through its `file.parse_spec_set`
fits into the same change.

**Other owner operations that resolve a target from the index**
[Certain, from the call sites]. None confirms the target on the chain
before writing:

| Operation | Read from the index | Written or decided from it |
| --- | --- | --- |
| `claim.check` (`recheck`, `claim_check.rs:360`) | revision and content (`claim_row`, `revision_content`) | writes `claim.checked` naming that revision |
| `claim.review` (`claim_review.rs:28-42`) | the revision | writes it into `claim.reviewed` |
| `claim.update_text`, `claim.retract`, `claim.supersede` | `claim_row`, and for `update_text` `revision_content` | the events they write |
| `apply` (`apply.rs:114`) | the current revision | compared with the action item's revision |
| `claim.add` | cited versions (`citable`), specs (`spec_of`), the report (`reports`) | the report row is what section 9 itself specifies |
| `table.spec`, `file.removable`, `file.restore`, `file.rename`, `file.panels` | file and version rows, used as is | the events they write |
| `file.keep`, `file.hash`, `status` | file and version rows | these do read the version event by ID (`read_version`) |

The preamble's rule is unapplied across most of gate A's owner
operations, not only in the audit. I recommend one section 6 row
covering the claim operations' revision targets and the file
operations' version rows, due at gate B, when other processes read the
index. The cited-version and spec part is the one tied to acceptance.

## m4: is gate B the right reading of D23?

**It is a correct application of the owner's condition.** D23 (design
line 1323) names no gate, so it does not "assign it to gate A". The two
places that locate the confirmation, 2.2's setup 3 (line 237) and the
5.3 row "Agent runs `tm` owner commands directly" (line 445, actor
"Session, unisolated"), both tie it to unisolated sessions, which gate B
brings [Certain]. One of the builder's three supports proves too much:
the gate B scope's "unisolated sessions and the D23 labels" (line 1363)
would move the *label* to gate B as well, and gate A built the label
(item 72). The conclusion still stands on the other two.

**Can an agent-issued owner command in gate A go unlabeled in a way the
design forbids?**

- **With a listed harness variable set: no** [Certain]. `Core::open`
  computes `Source::detect` once from `harness.env_vars`
  (`ops/mod.rs:119`). Every owner event carries `src.harness_env`, and
  every owner verb now prints the note.
- **The label is never shown after the command.** No read query or page
  reads `src`. Item 66 assigns owner-action labels to item 72, which
  says "shown … at the time of the command", so this is design-conformant
  in gate A. The owner should know a reviewed claim's page does not say
  that the review was possibly agent-issued.
- **One way the design arguably forbids: r2.** `harness_env_vars`
  (`settings.rs:490`) returns the stored list *instead of* the defaults.
  So `tm settings set harness.env_vars FOO` (labeled itself) unlabels
  every later command run under `CLAUDECODE` or `AGENTBOX_SESSION`.
  OQ7 (line 92) says the list is "extendable by the `harness.env_vars`
  setting", and 5.5's row (line 492) is "Extra agent-harness
  variables | Built-in list". Both read as additive. 11.19's row (line
  1116), whose defaults are those two names, and item 83's "set replaces
  the whole list" read as replace. This predates the branch and is the
  owner's call: the built-ins always apply and the setting adds, or the
  setting replaces and OQ7 and 5.5 say so.

## m5: does tm-cli still build a catalog error?

**No** [Certain]. `grep` over `crates/tm-cli/src` for `Code::`,
`Error::code`, `Error::at`, and `FormatError::new` finds only
`exit_code`'s match arms. The `Error::Io` values built in
`commands/mod.rs:88,97` and `init.rs:15` are not catalog errors.

The rule still has two gaps (t4):

- `file list --kind` is a plain `String` (`main.rs:214`). Item 83 says
  `[--kind input|output]`, so `--kind nonsense` is accepted and returns
  `[]` with exit 0. By the m5 rule it is a usage fault.
- Item 83's m3 text makes a `--types` entry without a colon `E3105`.
  That is a value not of its form `COL:TYPE`, which the m5 rule in the
  same item makes a usage fault. Item 83 states both, so one has to
  give.

## m6: which doctor checks change the exit code

`Report::refusal` (`ops/doctor.rs:70`) returns `E2003` for five
conditions. They map to the design like this [Certain]:

| Doctor check | Design source |
| --- | --- |
| Record not writable | Not in 2.3's words, but a precondition of both probes 2.3 names. Without it an unwritable record would show only as "probe not run" (`exclusive_create_probe` errs, then `.ok()` gives `None`). Fair. |
| Record fails atomic exclusive create | 2.3 (line 270): "refusing filesystems that fail". Matches. |
| Record fails the two-process rename-visibility probe | 2.3's "atomic rename", made the probe by item 30a. Matches. |
| Index and stat-cache directory on a network filesystem | 3.4 (line 307): "`tm doctor` refuses a network filesystem for the index and the stat cache". Matches. The stat cache is a table in the index file, so the `index` row covers both. |
| Index directory not writable | **3.4 does not say this.** The doctor row and the message cite "(3.4)" for it (t3). Keeping the refusal is reasonable; the citation is wrong. |

Warnings, which leave exit 0, are a probe that did not run, a network
record whose probes pass, and DuckDB not opening. That matches the
doctor row.

**Exit mapping.** It matches item 83: "1 refused by a catalog error
(code printed)". `exit_code(Some(E2003))` is 1, and the code is printed
on standard error after the full report [Certain]. Under `--json`,
standard output holds the report with a `refusal` member rather than
the bare 11.12 object that every other exit-1 verb prints. The ruling
("still prints its report") asks for that, but no design sentence says
`--json` differs here (t5). The CLI test makes the record directory
mode 0555 and returns early with a note when that does not take
(root). CI's `test` job runs on `ubuntu-24.04` without a container, so
as a non-root user [likely], and the test runs there.

## n3: E6002 for two cells versions with steps null

**Consistent** [Certain]:

- 7.2 (line 607) now states the rule.
- The `claim.add` row (line 664) makes it a permission condition and
  lists `E6002` for "an assertion with `steps` null whose `cells`
  citations name two versions, whose message names both", with `field`
  null like its two siblings.
- 11.8 (line 834) already says "the rows its `cells` citation names",
  in the singular. Leaving 11.8 unedited keeps `docs/spec/checker.md`
  unchanged, which is right.
- 11.23 (line 1164) allows many `cells` tuples by repeating the handle.
  Tuples on one version still pass.
- The code refuses only when there is an assertion and `steps` is null,
  so a qualitative claim, or a claim with steps, may still cite cells on
  two versions.
- `docs/spec/claims.md` mirrors 7.2.

**Does `E6002`'s row state the condition?** The catalog row (`docs/errors.md:63`,
generated) is one phrase, "missing required choice". It enumerates no
conditions for any code; the conditions live in section 9's per-operation
lists, and the `claim.add` row now has this one. The fit is loose (nothing
is missing; one table must be chosen and two were given), but 11.8 already
uses `E6002` for "a choice not among its listed values", and the 2026-12-03
ruling put kind mismatches under it. That is a family, not a second
condition. No change needed.

## Order: design before code

Every design edit precedes its code [Certain, `git log --reverse`]:

| Item | Design or runbook commit (2026-12-07) | Code commit (2026-12-08) |
| --- | --- | --- |
| item 8 | 502957c | none |
| m1 | 29fd39c | 6f09333 |
| m2 | 3e2d65f | 2d734bc |
| m3 | 0d06e7b | 8370c2b |
| m4 | fd5092e | none |
| m5 | 94879f6 | 8a0b10a |
| m6 | 180b2d2 | 909421b |
| n2 | 1af5a80 | 5dbdc9d, 8a0b10a |
| n3 | 44bc7e9 | 485d4c3 |
| n8 | e8d91c8 | b76afe7 |
| n9 | adac5ea | a110884 |

n1, n4, n5, n6, and n7 needed no design edit. 1224a69 is formatting
and one `#[allow(clippy::too_many_lines)]`; I read its diff and it
changes no behaviour [Certain].

## Files touched since cd193ef

There are 32 files, and every one is explained by a ruling [Certain,
`git diff --stat cd193ef..HEAD`]:

**`crates/tm-cli`**

| File | Rulings |
| --- | --- |
| `README.md` | n1 |
| `src/main.rs` | m5, n2 |
| `src/doctor_report.rs` | m6 |
| `src/commands/mod.rs` | n8, n9 |
| `src/commands/apply.rs` | n9 |
| `src/commands/audit.rs` | m1 text, m5, n9 |
| `src/commands/claim.rs` | m5, n9 |
| `src/commands/doctor.rs` | m6 |
| `src/commands/file.rs` | m5, n8, n9 |
| `src/commands/init.rs`, `lock.rs`, `report.rs`, `settings.rs`, `status.rs` | n9 |
| `src/commands/table.rs` | m3, n8, n9 |
| `src/commands/view.rs` | n5 |
| `tests/cli.rs` | m1, m3, m5, m6, n3, n7, n8, n9 |

**`crates/tm-core`**

| File | Rulings |
| --- | --- |
| `src/audit.rs` | m1, m2 |
| `src/ops/claim_add.rs` | n3 |
| `src/ops/doctor.rs` | m6 |
| `src/ops/file_attrs.rs` | n6 |
| `src/ops/table_spec.rs` | m3 |
| `src/ops/view_export.rs` | n5 |
| `src/read/files.rs` | n8 |
| `src/settings.rs` | n6 |
| `tests/scenarios/audit_tampering.rs` | m1, m2 |

**Docs**

| File | Rulings |
| --- | --- |
| `docs/decisions.md` | the 15 entries |
| `docs/design/runbook-to-p1.md` | item 8, m4, n4 rows |
| `docs/design/toulmin_v1_design.md` | seven paragraphs: 7.2, the `table.spec`, `claim.add`, `doctor`, and `audit` rows, items 80 and 83 |
| `docs/spec/claims.md` | the n3 mirror of 7.2 |
| `docs/user/claims.md`, `docs/user/getting-started.md` | n2, m6 |

None is unexplained.

## Boundaries

- `git diff cd193ef..HEAD` is empty for `conformance/`,
  `docs/spec/checker.md`, every path matching `*LICENSE*`, `reference/`,
  `.github/`, every `Cargo.toml`, `Cargo.lock`, and `deny.toml`
  [Certain].
- No new dependency was added.
- No verb, crate, or event type of gates B to D was added. The m4 and
  n4 rows are documentation only, and the clap tree changed only by
  value parsers [Certain].

## Findings of this pass

| # | Severity | Finding | Where |
| --- | --- | --- | --- |
| r1 | Minor | Ruling m2 was applied to three of the audit's inputs, not all of them. (a) `since_audit` resolves `--since` from the index's `audits` table and never confirms it on the chain. An ID the index holds and the chain lacks is not `E7201` (item 80 defines it "on the chain"), the row's `at` decides the skip set, and the unconfirmed ID is written into `audit.completed.since` (section 9 preamble). (b) The re-run's pinned fingerprints and specs come from the index (`cited_versions`, `spec_of`). A forged fingerprint on a cited version that is not the latest makes a changed verdict read as unchanged [likely, traced above]. (c) So item 80's new "so a forged index row changes no audit result", section 9's "is the baseline of nothing", the scenario's name, and the m2 decisions entry's "never read as clean" overstate what was built. | `audit.rs:119`; `claim_check.rs:47`; design lines 683, 1577; `decisions.md:2208`; `audit_tampering.rs:481` |
| r2 | Minor (owner) | `harness.env_vars` replaces the built-in variables rather than adding to them, so one `settings set` unlabels later agent-issued owner commands. OQ7 ("extendable") and 5.5 ("Extra agent-harness variables") read as additive; 11.19 and item 83's "set replaces the whole list" read as replace. This predates the branch. | `settings.rs:490`; design lines 92, 492, 1116 |
| t1 | Nit | The `main.rs` module doc still lists `E2101` under exit 4. | `main.rs:12-15` |
| t2 | Nit | m4: the confirmation is not in "Items held back from gate A", the list the gate B document picks up. | design line 1374 |
| t3 | Nit | The doctor row and the message cite 3.4 for "index directory not writable", which 3.4 does not say. | design line 679; `ops/doctor.rs:85` |
| t4 | Nit | The m5 rule has two gaps: `file list --kind` takes any string, and item 83 makes `--types` without a colon both `E3105` (m3 text) and a usage fault (m5 rule). | `main.rs:214`; design line 1585 |
| t5 | Nit | `tm doctor --json` on exit 1 prints the report with `refusal`, not the bare 11.12 object; no design sentence says this verb differs. | design line 679 |
| t6 | Nit | A stop at the second verify, under the lock, carries `since` as the resolved ID. Item 80 says a stopped report carries `since` null ("it skipped nothing"). This predates the branch and is reachable only by a tamper between the two verifies. | `audit.rs:222` |
| t7 | Nit | After a stopped audit, `tm audit last` and the view's audit summary show the previous completed audit with nothing saying "completed" or that a later audit may have stopped. Name it "last completed audit" in section 10's row, the page, and the CLI text. | `read/audit.rs:14`; design line 719 |
| t8 | Nit | n5 checks the HTML's `tm-data` block only, so a page edited outside that block (its rendered tables) is still copied under its hash. Compare the file with `audit::html(&object, &hash)`, which is deterministic. | `view_export.rs:47` |

Observations, which need no action on this branch:

- `E2103` is used for an index-and-chain disagreement, where the record
  is sound (m2 above). It follows `read_version`'s convention.
- The audit's candidate selection does not check each event's `ref`
  (m2 above).
- The `possibly agent-issued` label is never shown after the command
  (m4 above).
- The forgery scenario does not forge `file_versions`, so the third
  baseline read (`read_version` in `rehash_files`) has no test.

## Builder prompt

```
Re-audit of p8-cli at 1224a69 (reviews/2026-12-07-p8-cli-reaudit.md):
verdict merge; every ruling applied, design before code, nothing
unexplained. One Minor of ruling m2 open (r1), one Minor for the owner
(r2, do not build), eight Nits. Design first, then code, one commit
each; a decisions entry for each, naming the entry it corrects.

r1  On this branch:
    (a) Design: narrow item 80's "so a forged index row changes no audit
        result" and section 9's audit row "is the baseline of nothing" to
        what is built: the stored verdict, the revision's content, the
        kind, and the latest version's expected fingerprint are read from
        the chain; --since trusts the stat cache's confirmed_at by design;
        the re-run's cited fingerprints and specs are the index's until
        the runbook row below lands. Correct the m2 decisions entry's
        "never read as clean": a forged fingerprint on a cited version
        that is not the latest can make a changed verdict read as
        unchanged.
    (b) Code: since_audit confirms the audit on the chain. Read the
        audit.completed by ID (chain_event), refuse E7201 when the ID is
        not an audit.completed on the chain, and take `at` from the
        event's envelope, not the audits row. One scenario: an audits row
        inserted for an ID not on the chain, so --since <that id> is
        E7201.
    (c) Runbook section 6, two rows:
        - Gate A acceptance, built on the parse-cache branch with item 8:
          claim checks (claim.add, claim.check, claim.update_text,
          claim.supersede, and tm audit's re-run) resolve each cited
          version through its file.version_added (read_version) and each
          spec through its file.parse_spec_set by ID, so the 7.3 facts,
          table_of's cache key and bytes, and versions.parse_specs rest
          on the chain.
        - Gate B: section 9's resolve-by-ID rule for the remaining owner
          operations that take a target from the index: claim.check's and
          claim.review's revision, claim.update_text, claim.retract,
          claim.supersede, apply's revision comparison, and table.spec,
          file.removable, file.restore, file.rename, file.panels' version
          rows.
    Rename forged_index_rows_do_not_change_the_audit_result to name what
    it forges, and add a forged file_versions.fingerprint on the latest
    version to it (the third chain-read baseline is untested).
t1  main.rs:12-15: drop E2101 from the exit 4 list in the module doc.
t2  Design "Items held back from gate A", Gate B line: add D23's
    confirmation on owner actions when a harness variable is set.
t3  Doctor row and ops/doctor.rs message: the index "not writable"
    refusal is not 3.4's; cite it as the doctor row's own rule (an index
    directory that cannot be written cannot hold the index).
t4  file list --kind: a value parser for input|output (usage fault,
    exit 2). Item 83: make a --types entry without a colon a usage fault
    under the m5 rule, or name it as the m5 rule's exception; make the
    code agree.
t5  Item 83 or the doctor row: tm doctor --json on exit 1 prints its
    report, whose `refusal` member is the 11.12 object, not the bare
    object.
t6  audit.rs:222: pass None as `since` to stopped() on the under-lock
    stop, as item 80 says.
t7  Section 10's audit.last row, the view's audit summary, and tm audit
    last's text: "last completed audit"; one sentence that a stopped
    audit is not shown (its report is on disk only).
t8  view_export.rs report_file_verifies: for the .html, also require the
    file to equal audit::html(&object, &hash) byte for byte.

Do not build r2 (harness.env_vars additive or replacing); it waits for
the owner's ruling. Report: the design diff per item, the decisions
entries, and the host run of cargo test -p tm-core --test scenarios and
cargo test -p tm-cli.
```

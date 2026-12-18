# Re-audit: p8-keep at ca8422c (the owner's 2026-12-16 rulings on M1, m1 to m4, and n1 to n5; fix rounds F1 and F2; ruling O1)

Reviewer session, 2026-12-17. Read first, as asked:
`reviews/2026-12-16-p8-keep.md` (committed as dcb8b1d); then the 21 commits
`dcb8b1d..ca8422c` in order (`git log --reverse`): 22355c4 (M1 design),
e350e55 (n3 design), 8b4e675 (M1 and n3 code), 81ddd8e (m1 design), a24a3ce
(m1 code), a280309 (m2 design), 088a65d (m2 code), 896b784 (m3 tests),
7d883f8 (m4 test), e74d1fb (n1 design), b067a09 (n1 code), e67b80d (n2
design), e7b0b72 (n2 code and guide), c8b18b3 (n5 design and runbook),
38039f8 (the spec copies), 043b41c, 42d705a, ca8422c (F1), 8f40bcb (F2
design), 1e8b441 (F2 code), 0754efc (O1 runbook and decisions); the ten new
`docs/decisions.md` entries and the two edited ones (lines 2655, 2657, and
2703 to 2775); the word-level diff of the design, the runbook, the three
spec copies, and `getting-started.md`; and the code at HEAD:
`read/claims.rs` (`against_files`, `shown_unavailable`,
`bytes_unavailable_reason`, its two unit tests), `read/files.rs`
(`version_json`, `files_show`), `view/pages.rs` (`claim`, and a grep of
`view/` for every index, Record, and `ops` read), `ops/view_export.rs` (the
`call` helper and the three changed tests), `ops/claim_update_text.rs` in
full, `ops/claim_check.rs` (`Checked`, `locate`, `cited_versions`,
`run_checker`, `check`), `ops/claim_add.rs` (`plan_keeps`,
`size_confirmation_refused`), `ops/file_attrs.rs` (`keep_transition`,
`plan_cited_keeps`'s manifest skip, `KeptCited`), `ops/mod.rs`
(`read_version`), `tm-files`' `parse.rs` (`e3102`, `e3102_table`, both
call sites) and `version.rs` (`from_added`), `tm-claims`'
`evidence_exists.rs` (`Situation::of`, the rule table, the reasons), the
CLI's `claim.rs` in full, `mod.rs` (`verdict_text`'s doc), `file.rs`'s
show branch, the five new and four changed `tests/cli.rs` tests, the four
changed scenarios, and a grep of `docs/user/`, `docs/errors.md`, and the
catalog for the wordings the rulings touched.

Per the request I ran no test suite and no build. **The owner reports that
the workspace tests, the error-code diff, clippy, fmt, spec-drift, the
Python checks, the differential run (3400 cases, seed 17), and every CI job
passed; the request left its hash placeholder unfilled ("[PASTE THE HEAD
HASH]"), so I record the report against ca8422c, the HEAD I read, for the
owner to confirm. Recorded as reported, not observed.** [Certain] means I
read it this session; [likely] is an inference from code read and not run;
Guessing is marked where I fill a gap. The working tree is clean.

## Verdict

**Merge.** M1 is closed as prescribed: the reason is a pure function in the
read interface over the verdict body and `files.show` entries, the page
fetches and records those entries as `tm-data` calls, and `view/` makes no
index or Record read (grep: `view/*.rs` has no `tx()`, `version_by_handle`,
`file_by_handle`, `has_object`, `record`, or `crate::ops::` call; its one
`core.` read is the pre-existing `core.settings.rows_per_page()`) [Certain].
m1 to m4 and n1 to n5 are closed as ruled, m3 with the deviation the owner
accepted; F1 and F2 landed with O1's runbook row. Each design edit precedes
the code that depends on it; the 22 files touched are each explained by a
ruling; every boundary holds; no stored format changed. Five new Nits, none
blocking, with a builder prompt at the end: a guide paragraph that still
states the pre-F2 rule and promises the flag with the outcome (N1), the
runbook row's and the F2 addendum's enumeration of the unshown versions
missing one 7.3 cell (N2), n3 built with no test of the member or the clause
(N3), 7.3's "Removable and deleted, not kept" column reached by no Core or
CLI test, pre-existing (N4), and a guide parenthetical that names the keeping
operations without `update-text` (N5).

## The rulings

| Item | Status | Evidence |
| --- | --- | --- |
| M1 | Closed as prescribed | `read/claims.rs:834-891` `bytes_unavailable_reason(body, shows)` takes no `Core`; `view/pages.rs:1324-1341` calls `claims::against_files`, fetches `files::files_show` per file and pushes a `Call { query: "files.show", params: {"file": ..} }` for each, then the pure function; the CLI's `claim.rs:45-55` `unavailable_reason` does the same through `files_show`, used at `:108` (add and supersede through `add_confirming`, `:164`, `:168`), `:206` (check), `:258` (update-text); design 22355c4 before code 8b4e675; entry `decisions.md:2703` [Certain] |
| m1 | Closed, option (a) | `claim_update_text.rs:118` `plan_keeps` before `core.lock` (`:136`); `:142` `keep_planned` after `check`; `:143-145` batch `[claim.revised, claim.checked, file.kept...]`, one commit; `Outcome::NeedsConfirmation` (`:37-52`); CLI `claim.rs:232-283` asks once through `confirm_keep` (`:76-87`, shared with `add_confirming`), `E3204` on a decline, prints and reports `kept`; section 9's row (design `:673`) names the keep, `file.kept`, `E3202`, `E3204` (81ddd8e before a24a3ce); part 3 entry edited (`:2657`); test `claim_update_text_keeps_a_cited_version_the_add_could_not` (`cli.rs:939`) [Certain] |
| m2 | Closed, both parts | 7.3's reading paragraph (design `:627`): "the flag follows the next scan, not the check that found the difference ... the operation says so on its standard error ... recorded nowhere" (a280309 before 088a65d); `claim_check.rs:51` `Checked.disk_differs` from `cited.values()` facts (`:449-453`), computed after `checked_event` (`:447`) so the body gains nothing; `claim.rs:66-73` `eprintln!`, called at `:107` (add, supersede) and `:256` (update-text), not in `Check` (`:203`), as ruled; no `stat_cache` in `claim_check.rs` or `claim.rs` (grep); the R4 test asserts the line on standard error and `disk_differs` absent from the JSON (`cli.rs:1438-1475`); `docs/spec/claims.md` regenerated (38039f8) [Certain] |
| m3 | Closed as listed, one accepted deviation | `cli.rs:1043` `a_deleted_unkept_version_is_missing_not_kept_and_a_cells_claim_over_it_is_refused`: R4 add, file deleted, `tm claim check` is `not_checkable` with "missing, not kept" (7.3's third column), `assertion` null for the qualitative claim, then a `cells` claim over the version is `E3203` at add; `audit_idempotent.rs:61-107`: object and `de.tsv` removed, `claim_check::recheck` on C1 is `not_checkable`, the reason over F1's `files.show` is the kept-object clause (`:79-84`), stays so after the object is restored (`:90-93`, the deviation), and the re-check holds with no reason (`:95-106`) [Certain] |
| m4 | Closed | `cli.rs:777` `a_text_table_with_a_short_line_is_e3102_at_table_spec_and_content_changed_at_status`: G10's third field removed, `tm table spec` refused `E3102` with "cannot read the text table" (`:808`), then the good table cited (C11) and the same edit versioned `F7@v2` `content_changed` by `tm status` with `evidence moved` on C11; decisions addendum `:2655` [Certain] |
| n1 | Closed, second constructor | `parse.rs:55-57` `e3102_table(path, why)` → `<path>: cannot read the text table: ...` (`:299`) and `<path>: cannot read the Parquet table: ...` (`:425`); the cell constructor `e3102` (`:49-51`) unchanged; section 9's `table.spec` row (design `:653`) "table does not parse under its spec (a cell, with row and column; or the bytes, with the path)" and item 47 (`:1541`) edited first (e74d1fb before b067a09) [Certain] |
| n2 | Closed | `claim_add.rs:100` "answer y (a `y` line on standard input confirms, terminal or not)"; `getting-started.md:346-347` the same; section 9's `claim.add` row (design `:668`) adds the four other answers; `grep 'at a terminal'` over the catalog, `errors.md`, the guides, and the design: empty [Certain] |
| n3 | Closed, `directory` member; no test (N3) | Section 10's `files.show` row (design `:702`, e350e55 first); `read/files.rs:171-176` sets `directory` from `read_version(core, v)?.manifest.is_some()` per version after the index transaction; `version.rs:431` reads the chain's `manifest`; the reason's arm `read/claims.rs:876-878` "is a directory version: put it back at <path>", before the `tm file keep` arm (`:879-881`); no index column or event change [Certain] |
| n4 | No action, as ruled | Recorded in the review; nothing to check |
| n5 | Closed, sentence and runbook row | 11.21's Objects paragraph (design `:1148`): "stays in the store, named by no event: harmless under content addressing, counted in no budget ..., reported by no audit in gate A, and not removed on error"; runbook `:167`; `formats.md` and `record.md` regenerated (38039f8); `file_attrs.rs` unchanged since the review [Certain] |
| F1 | Closed | `view_export.rs:416-429` `call(calls, query, params)` finds a call by name and panics naming the recorded queries; every page keeps one exact `queries()` pin: `:461` (index), `:510` (T1), `:517` (F1), `:525` (C2), `:591` (C1), `:840` (C4); entries `:2761`, `:2769` [Certain] |
| F2, O1 | Closed as ruled | `read/claims.rs:790-812` `shown_unavailable`: the `evidence.detail` clauses whose reason is one of the four unavailable reasons (`:778-783`), plus the one version `against` names when it names one (`:809-811`); 11.20's row (design `:1135`, 8f40bcb before 1e8b441); runbook `:168` the later-gate format version; addendum `:2711`; unit tests `:921` (F3 fingerprint-only beside F1 kept: F3 named, F1 not) and `:945` (two kept, one object gone: neither named, the fallback) [Certain] |

## M1 in detail

**Reads under `view/`.** `pages.rs`'s imports are `read::{claims, files,
audit, flags, reports, settings}`, `view::actions`, and `ops::Core` as the
parameter type (`:16-25`); `grep` of `view/*.rs` for `.tx()`,
`version_by_handle`, `file_by_handle`, `has_object`, `record`, `IndexTx`,
`Record::`, `version_bytes`, `read_version`, and `crate::ops::<fn>(` is
empty; the one `core.<field>` read is `core.settings.rows_per_page()`
(`:1287`), present at dcb8b1d (`:1363` there). The exporter's two Record
calls are untouched (`view_export.rs` changed only in its tests) [Certain].

**Every input of the reason is in a compared `tm-data` entry.** The body is
the current revision's verdict from `claims.show`'s `verdicts` (`pages.rs
:1317-1323`, recorded at `:1289-1294`; `read/claims.rs:466` puts each
verdict's body in the result); the `files.show` entries are recorded at
`:1331-1336`, one per file of `against_files(body)` (`read/claims.rs
:755-769`, each file once, in `against` order). Both parity tests map
`files.show` to the verb: `static_view_parity.rs:51` to `files::files_show`
and `cli.rs:3901` to `tm file show <file> --json`; both assert C4's page
records `files.show` for F1 and F3 (`static_view_parity.rs:172-184`,
`cli.rs:3966-3979`); the claim page test asserts one `files.show` for F1 on
C1's page (`cli.rs:3210-3222`) [Certain].

**The CLI's `--json` equals the page's entry.** `tm file show` is
`query(files::files_show(&mut core, &handle)?)` (`commands/file.rs:120`), the
function the page calls with the same handle; equal by construction, and the
host's parity run is the owner's evidence that the wrapper strips to the same
value [Certain for the call; the run reported].

**One function, three callers.** `tm claim add`, `supersede` (through
`add_confirming`), `check`, and `update-text` build the `shows` the same way
(`claim.rs:45-55`) and call the same function, so their text and the page's
are equal by construction [Certain].

## The reason, case by case

The body shows a version unavailable in two ways (`shown_unavailable`,
`read/claims.rs:790-812`): an `evidence.detail` clause `<i> <version>:
<reason>` with one of `disk differs, bytes not kept`, `missing, not kept`,
`removable and deleted, not kept`, `fingerprint only and missing`; or being
the one version `against` names. The rule table (`evidence_exists.rs
:177-205`) decides which cells write those reasons: every citation type
writes them in the "Missing, not kept", "Removable and deleted", and
"Fingerprint only and missing" columns (`:180-182`, `:186-188`, `:193-195`,
`:200-202`); `Cells` and `Page` write `disk differs, bytes not kept` in the
"disk differs" column with the bytes not kept (`:179`, `:192`); `WholeFile`
in that column is `Holds` (`:185`) and `Panel` is `Check` (`:199`), neither
with a reason; a kept version whose object is gone is `KeptOrMatches`
(`Situation::of`, `:108-124`: `bytes_kept` from the index row) in every
row, so it holds with no reason. With that [Certain, read]:

| `against` | Version | Shown? | Clause | True? |
| --- | --- | --- | --- | --- |
| One version | kept, object gone (file gone or differing) | yes (`:809`) | "is kept; its object was not in the record at check time, which `tm audit` reports" | Yes: `locate` (`claim_check.rs:69-89`) gives a kept version's object when the disk does not match, and the Checker is `Unavailable` only when a `steps.tables` version has no bytes (`:296-306`); asserted `audit_idempotent.rs:79-84` |
| One version | kept, object present | yes | the same clause | Not reachable at check time; reached only when the store or the kept state changed after it: the restored object (the accepted deviation, asserted `:90-93`) and a version kept after the check (observation 1). The `tm audit` tail is stale in both |
| One version | fingerprint-only, missing or differing | yes | "is kept as its fingerprint only (the owner's choice): put its bytes back at <path>" | Yes; no `tm file keep`; asserted `cli.rs:3141` |
| One version | not kept: missing, removable and deleted, or differing | yes | "is not kept: put its bytes back at <path>, and `tm file keep <v>` keeps them" | Yes |
| One version | directory, gone | yes | "is a directory version: put it back at <path>" | Yes, if `directory` is true (below); no `tm file keep`; asserted by no test (N3). A directory present and matching is not a not-run case |
| Two or more | fingerprint-only and missing; not kept and missing or removable-deleted (any type); not kept or fingerprint-only and differing, `cells` or `page` | yes, by the detail | by its kept state, as above | Yes; the unit test `:921` is the fingerprint-only case beside a kept, present F1, which is not named |
| Two or more | kept, object gone | no | none; the fallback when nothing else is shown | The fallback, "the cited table's pinned bytes are unavailable at check time; `tm claim check` runs the check again", is true in both halves: the bytes were unavailable, and the command does record a new check. It names no way back; `tm audit` names the object (runbook `:168`). Accepted, O1; unit test `:945` |
| Two or more | not kept or fingerprint-only, differing, **whole-file** citation | no (`:185` holds) | none; the fallback | True in both halves; names no way back; here `tm audit` names nothing (no object is missing) and the signals are m2's line at the operation and `evidence moved` after `tm status`. The rule as ruled; not enumerated in the runbook row or the F2 addendum: N2 |
| Two or more | kept, object present; directory present | no | none | Right |

**Can it name `tm file keep` for a directory or fingerprint-only version?**
No [Certain]. The `fingerprint_only` arm is first (`:870`). A directory
version's `kept` is never `bytes` or `fingerprint_only`: `keep_transition`
refuses a manifest version with `E3201` before any transition, the
`--fingerprint-only` one included (`file_attrs.rs:55-62`), and
`plan_cited_keeps` skips one (`:280`); its entry's `directory` is true from
the chain's `file.version_added` (`read/files.rs:175`; `version.rs:431`
reads `manifest`, which `:327` writes for a directory), so the `_ if
directory` arm (`:876`) is taken before the `tm file keep` arm (`:879`). A
version with no entry among the shows, or whose entry lacks the version, gets
no clause (`:853-864`).

**Does it state anything it cannot know from the body and the entries?** The
kept-object clause's tail, "which `tm audit` reports", infers the missing
object from the kept state now and the not-run verdict then; true while the
store and the kept state are as at check time, stale when either changed
(the accepted deviation and observation 1). Nothing else is inferred: each
other clause names the kept state the entry carries and the path it carries.

## The `view_export` unit tests

**Expected values.** The call lists for C2, C1, and C4 gained `files.show`
at index 2 (`:525-533`, `:591-599`, `:840-848`), required by M1, and one
assertion is new: C2's `files.show` params name F1 (`:536-540`). Every other
expected value is as at dcb8b1d, found by name instead of position:
`claims.list`'s `report` "T1" (`:512-515`), `claims.list`'s `cited` "F1@v1"
(`:519-522`), `claims.show`'s and `claims.evidence`'s `limit` 500
(`:541-550`), `claims.citing_rows`'s params `{"ref": "C2", "limit": 500}`
and result `version` "F1@v1", `row_count` 2 (`:551-560`), C1's citing
`version` null and `row_count` 0 (`:601-607`), C4's `applies` false
(`:850-854`) [Certain, diff].

**An extra, missing, or reordered call still fails.** Each page keeps an
exact `assert_eq!(queries(&calls), [...])` over the whole list (`:461`,
`:510`, `:517`, `:525`, `:591`, `:840`), so a call added, dropped, or moved
fails that assertion; `call()` panics naming the recorded queries when the
call it looks for is absent (`:416-429`) [Certain].

## n3

Section 10's row (design `:702`), `tm file show --json` (`file.rs:120` →
`files_show`), and the page's entry (`pages.rs:1331`, `:1520`, the same
function) carry the same member [Certain]. It is computed at read time from
the chain (`read/files.rs:171-176`); `schema.sql` and `events.rs` are
unchanged since the review (`git diff --stat` empty), so no stored format is
touched [Certain]. No test asserts the member (`grep '"directory"'` over
`tm-cli/tests` and `tm-core/tests`: empty) or the clause (`grep 'is a
directory version: put it back'` outside `read/claims.rs`: empty) (N3).

## m1

**No gate A owner operation records a revision citing an unkept version and
keeps nothing** [Certain, grep]: `revised_event` has one caller in `ops/`,
`claim_update_text.rs`; `claim_add` and `claim_supersede` keep; `apply`
carries `claim.review`; `claim_retract` records no revision; there is no
`claim_accept.rs` (gate B). **After a refused update-text nothing is
written**: `E6202` (`:93`), `E6301` (`:102`, `:112`), `E3202` and
`NeedsConfirmation` (`plan_keeps`, `:118`) all precede `core.lock` (`:136`);
`E3204` is raised by the CLI (`claim.rs:76-87`, `:244-254`) after a
`NeedsConfirmation` return, before any second call [Certain]. The test
asserts the keep, one object more, `kept` `bytes`, and a second update-text
keeping nothing (`cli.rs:939-985`). Update-text's `E3202` and `E3204` paths
have no test of their own (observation 3; `confirm_keep` and `plan_keeps` are
the add's, which are tested).

## m2

Standard error only: `eprintln!` (`claim.rs:67-72`); the test runs the second
add with `--json` and asserts the line on standard error and the JSON without
a `disk_differs` member (`cli.rs:1438-1475`); `added()` and update-text's
JSON (`:270-283`) carry nothing new [Certain]. Nothing written: no
`stat_cache` in `claim_check.rs` or `claim.rs` (grep); `disk_differs` is
built after the `claim.checked` body (`claim_check.rs:447-453`) and lives in
the in-memory `Checked` [Certain]. The line prints for add, supersede, and
update-text, not for `tm claim check`, as ruled.

## m3: 7.3's columns in Core or CLI tests

| Column | Reached by | |
| --- | --- | --- |
| Kept, or on disk and matches | many | |
| On disk, disk differs | `cli.rs:1404` (whole-file: holds, the flag after `tm status`); `:3120` (`cells`: "disk differs, bytes not kept") | |
| Missing, not kept | `cli.rs:1043` (new) | |
| Removable and deleted, not kept | **none**: `grep 'removable and deleted\|expected.missing\|ExpectedMissing'` over `tm-cli/tests` and `tm-core/tests` is empty; the one removable test (`cli.rs:1744-1746`) marks F3 and asserts the second mark is `E3201`, deleting nothing and checking no claim; `tm-claims`' unit table alone (`tests/claims.rs:116-125`) | N4, pre-existing |
| Fingerprint only and missing | `cli.rs:3141`, `:1340` | |
| Retired | unreachable before gate C (`file_attrs.rs:388`) | not a gap |

## m4

A short line DuckDB's exception type moves: `duckdb_kind` returns `Fault`
for a prefix it does not know, `text_cells` propagates `Error::Engine`
(`parse.rs:296-301`), `main.rs` prints `tm: DuckDB: ...` with no object, and
the test's `refused` helper panics without the 11.12 object on standard
output (`cli.rs:244-260`); the second half's `p.json(&["status"])` fails the
same way. Both halves fail on a moved prefix [Certain, read]. The test pins
"cannot read the text table" (`:808`), which the table-level message carries
(`:299`).

## n1

The shape is the 11.12 object with `field` null, as before: `Error::code`
(`parse.rs:55-57`); only the message text changed. The conformance pins of
`E3102` are the checker's cell cases (`int_cell_wider_than_38_digits`,
`float64_overflow_cell`, `field` null) and none under `conformance/formats/`;
`docs/spec/formats.md:147` states the object's members, unchanged [Certain].

## Order, files, tests, boundaries

**Each design edit precedes its code** [Certain, `git log --reverse`]:
22355c4 and e350e55 before 8b4e675; 81ddd8e before a24a3ce; a280309 before
088a65d; e74d1fb before b067a09; e67b80d before e7b0b72; 8f40bcb before
1e8b441. m3, m4, and F1 change no design. c8b18b3 and 0754efc are documents
alone. 38039f8 regenerates the spec copies for a280309 and c8b18b3
(observation 2).

**Files touched (22), each explained**: `tm-cli/src/commands/claim.rs` (M1,
m1, m2), `mod.rs` (M1's doc pointer), `tests/cli.rs` (M1, m1, m2, m3, m4);
`tm-core/src/ops/claim_add.rs` (n2's message), `claim_check.rs` (m2),
`claim_update_text.rs` (m1), `view_export.rs` (F1); `read/claims.rs` (M1,
F2), `read/files.rs` (n3), `view/pages.rs` (M1);
`tests/scenarios/audit_idempotent.rs` (m3), `correct_claim.rs` and
`static_view_apply.rs` (m1's return type), `static_view_parity.rs` (M1);
`tm-files/src/parse.rs` (n1); `docs/decisions.md`; `runbook-to-p1.md` (n5,
O1); `toulmin_v1_design.md` (M1, n3, m1, m2, n1, n2, n5, F2);
`docs/spec/{claims,formats,record}.md` (m2, n5); `getting-started.md` (n2).
None unexplained [Certain].

**Existing tests that changed**, and the ruling that required each
[Certain, diff]: `view_export.rs`'s
`the_export_writes_the_gate_a_page_set_from_the_read_interface` and
`a_grouped_claim_gets_no_citing_rows_and_the_not_applicable_text` (M1's
`files.show` call; F1); `cli.rs`'s
`an_add_citing_a_version_whose_file_changed_since_registration_keeps_nothing_and_is_recorded`
(m2's line, which the ruling said the R4 test asserts),
`a_claim_page_for_a_version_whose_bytes_are_gone_shows_the_assertion_as_not_checkable`
(M1's prompt: the `files.show` call asserted; the clause text unchanged),
`static_view_parity_every_tm_data_entry_equals_the_verb_json` (M1);
`audit_idempotent.rs`'s
`two_audits_after_the_adds_are_clean_and_the_kept_objects_are_re_hashed`
(m3's list); `correct_claim.rs`'s two and `static_view_apply.rs`'s one
update-text call (m1's `Outcome`, no expectation changed). New: five CLI
tests (m1, m3, m4, and the two M1 assertions inside existing tests), two
unit tests in `read/claims.rs` (F2).

**Boundaries** [Certain, `git diff --stat dcb8b1d..HEAD -- <path>` empty]:
`conformance/` (so `conformance/checker/` unchanged and
`conformance/formats/` has no change at all), `docs/spec/checker.md`,
`deny.toml`, `.github/` (`ci.yml`), `Cargo.lock`, `Cargo.toml`,
`crates/tm-core/src/index/schema.sql`, `crates/tm-formats/src/events.rs`,
`reference/`, `scripts/`. **No stored format changed**: `directory` is
computed at read time; `disk_differs` is in-memory; the `claim.checked`,
`claim.revised`, and `file.kept` bodies are as before; an error message is
not stored. **Nothing for gates B to D**: the new public items are
`claim_update_text::Outcome`, `Checked.disk_differs`, `against_files`,
`bytes_unavailable_reason`, and `BYTES_UNAVAILABLE` (moved); no new
operation.

## New findings

None blocks. Graded against the rulings as made; the owner may defer all
five to after the merge.

| # | Grade | Finding |
| --- | --- | --- |
| N1 | Nit | `docs/user/claims.md:161-171` states the pre-F2 rule and m2's old promise: "names the way back for each cited version by its kept state" (now: only for a version the body shows unavailable; two kept versions with one object gone name none), and "Such a claim also carries the `evidence moved` flag" (now: after the next `tm status`). Not named by any ruling; the file is untouched since the review. Two sentences |
| N2 | Nit | The set of versions the body does not show is larger than the runbook row (`:168`) and the F2 addendum (`decisions.md:2711`) enumerate. They name the kept version whose object is gone; `WholeFile` in the "disk differs" column is `Holds` too (`evidence_exists.rs:185`), so a never-kept (after R4) or fingerprint-only version whose file differs, cited whole beside another version and named by `steps.tables`, gets no clause and the page says the fallback. There `tm audit` names nothing, where the row says it names the missing object; the signals are m2's line and `evidence moved` after a scan. 11.20's "such as" covers it; the row's and the addendum's enumerations do not. The later-gate fix the row proposes covers both. One clause each |
| N3 | Nit | n3 landed with no test: nothing asserts `directory` in `tm file show --json` or the page's entry, and nothing reaches the clause "is a directory version: put it back at <path>" (greps above). The D3 test (`cli.rs:1125`) registers a directory and asserts the keep is skipped and `tm file keep` is `E3201`; two assertions there (`directory` true for `F6@v1`, false for `F1@v1`) and one unit test in `read/claims.rs` (a body with detail "1 F6@v1: missing, not kept" beside F1, a show with `directory` true: the directory clause, no `tm file keep`) |
| N4 | Nit, pre-existing | 7.3's "Removable and deleted, not kept" column, and the `expected-missing` label it carries, are reached by no Core or CLI test; `tm-claims`' unit table alone. Reachable in gate A: a fingerprint-only version cited by a claim, its file marked removable and deleted, then `tm claim check` ("removable wins over fingerprint only", `Situation::of`). Not introduced by this branch; the review's m3 named the third column only. One CLI test |
| N5 | Nit | `getting-started.md:340-341`: "The first claim citing a version keeps it: `tm claim add` (and `tm claim supersede`) copies each cited version's bytes": after m1, `tm claim update-text` keeps the version an R4 add could not once the file is back. One parenthetical |

## Observations, no action asked

1. **The kept state now, the verdict then.** The accepted deviation (a kept
   version whose object was restored keeps the kept-object clause until a
   re-check) has a sibling with a different trigger: after an R4 add the
   owner puts the file back and runs `tm file keep F6@v1`; no re-check
   follows a keep (`file_attrs.rs` calls nothing in `claim_check`; `tm
   status` versions nothing for a file that matches its registration), so
   the page reads the version's `kept` `bytes` against the not-run verdict
   and says "its object was not in the record at check time, which `tm
   audit` reports": the first half is true, the tail is not. Same class as
   the accepted case; `tm claim check` clears both.
2. **Spec copies.** 38039f8 regenerates `docs/spec/claims.md` for a280309's
   7.3 sentence eight commits after it; the eight intermediate commits fail
   the spec-drift check. HEAD passes (reported). Bisectability only.
3. **Update-text's refusals.** Its `E3202` and `E3204` paths have no test;
   the code is the add's (`plan_keeps`, `confirm_keep`), and the second
   `NeedsConfirmation` arm in the CLI's `UpdateText` branch (`claim.rs
   :244-254`) is unreachable with `keep_confirmed` true, mirroring
   `add_confirming`'s.
4. **Cost of `directory`.** `files_show` now reads one chain event per
   version (`read_version`, its own index transaction each, `ops/mod.rs
   :737-762`) after its index pass; a claim page adds one `files.show` per
   file of `against`. Within gate A's sizes.
5. **m2's line for a directory.** `disk_differs` lists a directory version
   whose manifest differs (`locate` hashes the manifest), and the line says
   "the file on disk differs"; harmless, and `tm status` flags it the same
   way (D3).

## Builder prompt

```
Re-audit of p8-keep at ca8422c (reviews/2026-12-16-p8-keep-reaudit.md).
Verdict: merge. Nothing blocks; every ruling is closed as made. Five Nits
are documentation and tests, for after the merge unless the owner wants
them on this branch. No design rule changes; no stored format, no
conformance case, nothing under conformance/checker/. One commit per
item, a decisions line per item (N3 and N4 under the n3 and m3 entries).

N1  docs/user/claims.md:161-171. "names the way back for each cited
    version by its kept state" becomes "names the way back for each
    cited version the recorded verdict shows was unavailable (two kept
    versions with one object gone name none; tm audit names the
    object)"; "Such a claim also carries the evidence moved flag"
    becomes "... carries the evidence moved flag after the next tm
    status" (7.3, owner ruling m2).

N2  runbook-to-p1.md:168 and the F2 addendum (decisions.md:2711): after
    "a kept version whose object is gone beside another cited version
    has its evidence hold", add "as does a whole-file citation of a
    version whose file differs with its bytes not kept (7.3's
    whole-file cell holds), named by steps.tables beside another
    version; for that one tm audit names nothing and the signals are the
    operation's standard-error line and evidence moved after a scan".
    The later-gate fix in the row covers both; say so.

N3  Tests for n3. In a_claim_citing_a_directory_version_is_added_without_a_keep
    (cli.rs:1125) assert tm file show F6 --json's version entry has
    directory true and F1's has false. In read/claims.rs's tests, a body
    with against [F1@v1, F6@v1], evidence not_checkable with detail
    "1 F6@v1: missing, not kept", a show for F6 with directory true and
    kept "no": the reason is "...; F6@v1 is a directory version: put it
    back at <path>" and contains no "tm file keep".

N4  One CLI test for 7.3's "Removable and deleted, not kept" column:
    register_copy extra.tsv as F6, tm file keep F6@v1 --fingerprint-only,
    add a qualitative claim citing it whole, tm file removable F6,
    delete the file, tm claim check: evidence not_checkable with detail
    "removable and deleted, not kept" and the expected-missing label on
    the version (tm file show, or flags.list); and the reason text names
    the fingerprint-only way back. Tag the assertion with the column.

N5  getting-started.md:340-341: "(and tm claim supersede)" becomes
    "(tm claim supersede too, and tm claim update-text for a version an
    add could not keep because its file differed, once the file is
    back)".

Report: the diff of each item; on the host cargo test -p tm-core -p
tm-cli --test cli (N3 and N4 link DuckDB), the spec-drift check (no
spec section is touched; confirm), and the error-code diff (unchanged).
```

## Addendum

Reviewer session, 2026-12-18, at 9695bfc (HEAD; the working tree is clean).
Read: the re-audit above; the six commits `fa9ebd6..HEAD` in order, each as
a full diff (fa16020 N1, b0af0b5 N5, 50a4b0d N2, d8ea0e8 W1, 993732e N3,
9695bfc N4); the six new `docs/decisions.md` entries (`:2713`, `:2779` to
`:2817`); `docs/user/claims.md` and `docs/user/getting-started.md` in full;
the code the rulings touch at HEAD: `read/claims.rs` (`shown_unavailable`,
`bytes_unavailable_reason`, the four unit tests), the CLI's `claim.rs` in
full, `view/pages.rs`' reason block, `ops/claim_check.rs` (`locate`,
`table_names`, `run_checker`, `check`), `tm-claims`' `claim.rs` (`against`)
and `evidence_exists.rs` in full, `ops/claim_add.rs` (`build_content`,
`validate`), `ops/mod.rs` (`citable`, `kept_bytes`, `pinned_table`),
`tm-formats`' `steps.rs` (`Steps::check`) and `citation.rs` (`parse_cli`),
`read/flags.rs` (`evidence_moved`), `ops/status.rs` (the scan's missing
arm), `stat_cache.rs` (`put`), `tm-files`' `attributes.rs` (`Keep`); design
5.6, 6.2, 6.3, 7.1 to 7.3, section 10's `files.show` row, 11.20, items 48
and 74; the two new CLI tests with the D3 and m3 tests beside them; and,
for the guides' command lines, `main.rs`' argument surface and
`commands/mod.rs`' text formats.

Per the request I ran no test suite and no build. **The owner reports that
the workspace tests, the error-code diff, clippy, fmt, spec-drift, the
Python checks, the differential run (3400 cases, seed 17), and every CI job
passed on 9695bfc. Recorded as reported, not observed.** [Certain] means I
read it this session; [likely] is an inference from code read and not run.

### Verdict

**Not yet. One sentence this round wrote in `docs/user/claims.md` states
something the code does not do (B1), and the owner's rule makes a false
statement in a user guide the one finding that blocks. Two pre-existing
guide sentences fall under the same rule (B2, B3); the owner grades those.
Each is a one-clause edit, no code.** Everything else is closed or
punch-list: N1, N2, N5 as listed (N1 wider than listed); W1 as ruled, true
in the three cases asked about, with a fourth case where its conditional
tail is false; N4 as listed; N3 on its fallback branch, whose condition does
not hold, since the directory clause is reachable in gate A through a
quantitative claim that cites a directory beside its steps table, and the
clause is true when reached, so no page says anything false. Nothing
changed that the rulings do not explain; every boundary holds.

**B1.** `claims.md:175-177` (fa16020): "When the file differs from the cited
version, the `evidence moved` flag follows the next `tm status` scan, not
the operation that found the difference, which says so on standard error".
The line is `warn_disk_differs` (`claim.rs:66-72`), called for add and
supersede (`:107`) and update-text (`:256`) and not in the `Check` arm
(`:203-214`); `tm audit`'s re-run prints it nowhere. `tm claim check` on a
claim whose file now differs finds the difference and says nothing; 7.3's
paragraph (design `:627`) scopes the line to "a claim added, superseded, or
revised" [Certain]. Fix: "..., not the operation that found the difference;
`tm claim add`, `supersede`, and `update-text` say so on standard error,
and `tm claim check` does not".

**B2.** `claims.md:42` (pre-existing): "a cited version must be registered
and current". Citability is `ops::citable` (`ops/mod.rs:1071-1086`):
registered, not retired, the version exists; `claim_add.rs` has no
`latest`, `newer`, or `current` test (grep), section 9's `claim.add` row
asks "cited versions citable" (design `:668`), and `evidence moved: newer
version exists` (`read/flags.rs:290-297`) is the flag for a cited version
that is not the latest [Certain]. Whatever "current" adds to "registered",
the code checks nothing more. Fix: "registered and not retired".

**B3.** `getting-started.md:366-371` (pre-existing): "Edit or delete the
file and every claim citing that version loses its assertion check (...)
and carries the `evidence moved` flag until you restore the bytes". For a
deleted file the scan writes the stat-cache row with `snapshot` `None`
(`status.rs:233-238`; `stat_cache.rs:75-96` stores NULL), and the
disk-differs flag is raised only when `entry.snapshot.is_some()`
(`read/flags.rs:299-303`) [Certain]. A deleted file loses the assertion
check and is listed under `tm status`'s `missing` (labeled
`expected-missing` when removable, 5.6 `:526`); no `evidence moved`. Fix:
split the sentence: edit gives the flag; delete gives the missing listing.

### The rulings

| Item | Status | Evidence |
| --- | --- | --- |
| N1 | Closed differently: the two sentences as listed, plus W1's wording for the kept version, a sentence for the unshown version, and the standard-error clause the code does not honour for `tm claim check` (B1) | `claims.md:166-178` (fa16020); decisions `:2779` |
| N2 | Closed as listed | runbook `:168` and the F2 paragraph `:2711` name the whole-file case and say `tm audit` names nothing there: the cell is `Holds` (`evidence_exists.rs:185`), and a never-kept or fingerprint-only version has no object for the audit to miss [Certain]; `:2791` |
| N3 | Closed differently: the fallback (the member test and two unit tests) taken on a reason that does not hold; the clause is reachable in gate A, so the ruling's first branch, a CLI test of the clause, is owed (punch-list by the rule: the clause is true when reached) | member `cli.rs:1252-1280` (`directory` true for F6@v1, false for F1@v1); unit tests `read/claims.rs:980`, `:1000`; the reason below; decisions `:2797` |
| N4 | Closed as listed; the column reached through its precedence rule | `cli.rs:1128-1186`: fingerprint-only, removable, deleted; `tm claim check` → `not_checkable`, detail `0 F6@v1: removable and deleted, not kept`, no assertion, `expected-missing` on F6@v1 after `tm status`; `:2805` |
| N5 | Closed as listed | `getting-started.md:340-344`; `:2785` |
| W1 | Closed as ruled | `read/claims.rs:876-878` is the owner's string verbatim; the doc comment `:822-833` follows it; `audit_idempotent.rs:82-83` is the one expectation changed; `:2713` |

### W1

The clause goes to a shown-unavailable version whose `files.show` entry
says `kept` `bytes` now (`:876`); shown-unavailable is the one version
`against` names (`:809`) or a version an `evidence.detail` clause names
with one of the four unavailable reasons (`:790-808`) [Certain].

1. **Object gone, one cited version (G13).** True in all three parts: the
   bytes were unavailable (`locate`, `claim_check.rs:69-89`, finds no
   on-disk match, and `kept_bytes` needs `has_object`, `ops/mod.rs:863-866`);
   `tm claim check` records a new verdict; with the object still gone the
   re-check is `not_checkable` again and `tm audit`'s object verification
   names it; asserted `audit_idempotent.rs:61-107` [Certain].
2. **Restored, no re-check.** The first two parts true; the antecedent of
   the conditional is false (a re-check holds), so the tail says nothing
   false; asserted `:90-93` [Certain].
3. **Kept after the check, one cited version** (observation 1). "is kept"
   is true now; "its bytes were not available at check time" is true (an
   R4 add, or an add while the file was missing, is the only way a version
   reaches a not-run verdict unkept and is kept later); the re-check holds,
   so the conditional is vacuous [Certain, read].
4. **Not asked, and false.** A version the detail names, kept after the
   check, in a claim whose other cited table is unavailable at re-check
   time. `against` holds every cited version, the key-map version first
   (`claim_check.rs:447`; `tm-claims` `claim.rs:334-345`), so take a `page`
   citation F4@v1 missing at check time ("missing, not kept"), restored and
   `tm file keep`'d, beside steps over F1@v1 kept as its fingerprint only
   and missing: F4's clause says "if the outcome is the same `tm audit`
   names a kept object that is missing"; the re-check is `not_checkable`
   again, for F1, and `tm audit` names nothing (F4's object is present, F1
   has none). F1's fingerprint-only clause stands beside it, so the reader
   has the true cause; the conditional is still false. The decisions
   entry's "true in every case the kept state and the not-run verdict can
   combine" (`:2713`) over-claims by this case, and the doc comment's
   "said only of the one version `against` names" (`:827`) is wrong the
   same way: the detail path gives the clause too. Punch-list: drop the
   conditional ("run `tm claim check` again; `tm audit` names a kept
   object that is missing"), true in every case, vacuously when none is.

**11.20.** It does not quote the clause. Its Sections column (`:1135`) says
"a kept version whose object is missing from the record is named as
`tm audit`'s finding": the string no longer asserts the object is missing
(W1's point) and leads with `tm claim check`, keeping `tm audit` as the
conditional tail. Stale in the paraphrase, not contradicted outright. The
same column still says "the way back for each cited version by its kept
state", the pre-F2 wording the Queries column qualifies. Punch-list: one
clause each, with the spec copy regenerated.

**Tests.** d8ea0e8 changes one expected value, `audit_idempotent.rs:82`,
and its message `:83`; `cli.rs:3269` pins the fingerprint-only clause,
unchanged; no other test names the kept clause; the old string survives
only in `reviews/` and the history paragraphs of `decisions.md` (grep over
`*.md`, `*.rs`, `*.py`, `*.html`) [Certain].

### N1 and N5: the two guides, read in full

**Sentences that state something the code does not do:** B1, B2, B3 above.

**Incomplete, true as far as they go:** `claims.md:161-165` lists three
ways to a not-run assertion (fingerprint only, a kept object missing, "a
claim added while the file already differed") and omits a claim added while
the file was missing: `plan_cited_keeps` skips a version with no on-disk
bytes (`file_attrs.rs:287-289`), `citable` reads no disk, so the add is
recorded with `missing, not kept` and the assertion not run [Certain].
`getting-started.md:341-343`, "an earlier add could not because the file
differed": or because it was missing, the same path. `claims.md:171-174`,
"A version the verdict does not show ... is not named, and the text says
`tm claim check` runs the check again": the fallback is written only when
no version gets a clause (`:887-888`); with a fingerprint-only version
shown beside an unshown kept one, the text names the first and says
nothing of running the check again. True for the case the sentence names;
"and, when no version is named, the text says" makes it true in general.

**Checked and true** (so the owner need not re-read): the sample output of
`tm claim add` (`getting-started.md:186-193`) against `claim.rs:129-136`
and `mod.rs:152-165`, `:198-247`; every command, subcommand, and long
option the guides name against `main.rs` (`--record`/`--attach`,
`--defer-hash`, `--checksums` in GNU and BSD form with MD5 or SHA-256,
`checksum.rs:1-20`; `--format`, `--missing [COL:]TOKENS`,
`table_spec.rs:31`; `--limit`, `--columns`, `--steps`, `--flag`,
`--flags --name`, `--since`, `--out`, `--fingerprint-only`, `--reason`,
`--outcome`, `--note`; `settings set` with several values); the error
codes named (E2003, E2101, E3002, E3101, E3102, E3202, E3204, E3402, E5002,
E6003, E6201) where the guides put them; the exit codes (3 for E2201, 4
for E2102 and E2103, `main.rs:637-641`); the span rules (`spans.rs:3`,
`:20`); the citation escapes (`citation.rs:298-301`); "a table cited by
rows must have a parse spec" (`parse_cli`, `:248-255`); the steps ops'
required fields (`steps.rs:195-210`, `:324-411`); "keeping it again is
refused" (`attributes.rs:131`); `evidence not kept` from a fingerprint-only
cited version (`read/flags.rs:154`); supersede clearing `evidence moved`
(final states skipped, `:278`; `State::is_final`, `claim.rs:98-100`); the
kinds against their inputs (`build_content`, `claim_add.rs:169-189`); the
`tm claim check` way back for a kept version (W1's string). The static
binary and glibc build sentences (`getting-started.md:26-31`) are CI facts
I did not check.

### N3: the fallback's reason

The builder's chain has two true links and one false one. True: the
Checker is skipped only when a `steps.tables` version has no bytes
(`run_checker`, `:286-306`; `table_names`, `:245-280`); a directory has no
parse spec and is never a steps table (`Steps::check` refuses a table with
no spec at add, `steps.rs:496-510`, `E6002`, through `validate`). False:
"a claim citing a directory whole is qualitative over it with no assertion
check". Kind is per claim, not per citation. `build_content` takes every
`--cited` version into `cited` (`claim_add.rs:194-200`) and adds the steps
tables (`:253-260`); nothing refuses a cited version the steps do not read
(`validate`, `:282-360`, checks citability, the cells keys, and the steps
and assertion against the specs) [Certain]. So a quantitative claim with
steps over F6@v1 (a table kept as its fingerprint only) and `--cited
F7@v1` (a directory) is added; delete both; `tm claim check`: F6
`fingerprint only and missing`, F7 `missing, not kept` (`WholeFile,
MissingNotKept` → `NotCheckable`, `evidence_exists.rs:186`), the Checker
`Unavailable([F6])`, `against` `[F6@v1, F7@v1]`, both shown by the detail,
and the reason on `tm claim check`'s output and the claim page reads "...;
F6@v1 is kept as its fingerprint only (the owner's choice): put its bytes
back at extra.tsv; F7@v1 is a directory version: put it back at raw"
[Certain, read; not run]. The clause is true when reached and names no
`tm file keep`, so no page says anything false; the decisions entry
(`:2797-2803`) and the test's doc comment (`cli.rs:1243-1251`) say the
clause cannot arise, which is false, in a decisions entry and a test
comment. The first unit test (`:980`, `against` `[F1, F6]`, F6 named by
the detail) is this shape with F1 kept and its object gone; the second
(`:1000`, `against` `[F6]` alone) is unreachable: one cited version that
is a directory, with an assertion, needs steps over the directory, which
`Steps::check` refuses. Dead text: the arm (`:879-881`) is not dead. The
design states the directory clause nowhere: 11.20 lists three ways back
(`:1135`), section 10's row (`:702`) gives the member, and the code's doc
comment (`:829-831`) alone has the clause.

### N4: the column

7.3's table (`:617-622`) has both columns; its reading paragraph (`:627`)
states the precedence: "a missing version that is marked removable and not
kept (bytes not kept, or fingerprint only) is in 'Removable and deleted,
not kept', before 'Fingerprint only (owner chose) and missing'";
`Situation::of` tests `removable` before `fingerprint_only`
(`evidence_exists.rs:115-122`) [Certain]. 6.3's removable row (`:581`):
"Only if kept; a deleted removable file is `expected-missing`"; 5.6
(`:526`) the label. So 7.3 and 6.3 both put the test's version in the
removable column with the label, and the code agrees. The detail "removable
and deleted, not kept": "not kept" is bytes not kept, the sense 7.3's
parenthetical gives it and the sense of 5.6's `evidence not kept`, the
label a fingerprint-only cited version carries (`read/flags.rs:154`); true
of it. Shown to the owner: evidence `not checkable (0 F6@v1: removable and
deleted, not kept)`, `kept` `fingerprint_only` in `files.show`, `evidence
not kept` on the claim, `expected-missing` on the version; consistent,
nothing false. For a quantitative claim over such a table the reason would
add "F6@v1 is kept as its fingerprint only (the owner's choice): put its
bytes back at ..." beside the detail's "not kept": 6.2's and 7.3's
vocabularies on one line, each true in its own; observation. The test
reaches the column it is named for, by the only route a fingerprint-only
version has into it; the column's other half, bytes never kept (an R4 add
or an add while the file was missing, `tm file removable`, delete), takes
the same arm (`:117-118`) and is reached by no CLI test. The test's claim
is qualitative, so there is no reason text to assert; the prompt's
reason-text assertion was not built, and the fingerprint-only clause is
pinned at `cli.rs:3269`.

### Files, tests, boundaries

Seven files (`git diff --stat fa9ebd6..HEAD`): `cli.rs` (N3, N4: two new
tests), `read/claims.rs` (W1: the string and its doc comment; N3: a helper
and two unit tests under `#[cfg(test)]`), `audit_idempotent.rs` (W1's
expectation), `decisions.md`, `runbook-to-p1.md` (N2), `claims.md` (N1),
`getting-started.md` (N5). None unexplained. Non-test code change: W1's
string (`:877`) and the doc comment above it (`:822-833`), nothing else
[Certain, diff]. Boundaries, `git diff --stat fa9ebd6..HEAD` empty for
each: `conformance/` (so `conformance/checker/` unchanged and
`conformance/formats/` has no change at all), `docs/spec/` (`checker.md`
included), `deny.toml`, `.github/` (`ci.yml`), `Cargo.toml`, `Cargo.lock`,
`index/schema.sql`, `tm-formats/src/events.rs`, `reference/`, `scripts/`,
and `toulmin_v1_design.md` [Certain]. No stored format changed; no new
public item; nothing for gates B to D.

### Punch list (gate A acceptance)

1. W1's tail: the unconditional wording (case 4 above); the doc comment
   `:827`; decisions `:2713`'s "every case".
2. 11.20 (`:1135`): the kept version's way back is `tm claim check` again,
   `tm audit` for a kept object that is missing; "each cited version by its
   kept state" becomes the F2 rule; the directory clause added; the spec
   copy regenerated.
3. N3: the CLI test the ruling's first branch asked for, through the
   quantitative-claim path above; decisions `:2797-2803` and
   `cli.rs:1243-1251` corrected ("cannot arise" is false).
4. N4: the never-kept route to the column, one CLI test.
5. `claims.md:161-165` and `getting-started.md:341-343`: "or was missing";
   `claims.md:171-174`: "when no version is named".
6. `getting-started.md:344`: one 125-character line left by the N5 reflow.

### Builder prompt

```
Addendum to the p8-keep re-audit (reviews/2026-12-16-p8-keep-reaudit.md,
"## Addendum"). Three guide sentences state something the code does not
do; B1 is this round's and blocks, B2 and B3 are pre-existing and the
owner has graded them [owner: fill in]. One commit per item, docs only,
no code; a decisions line under the N1 entry for B1 and, if fixed, a
line each for B2 and B3.

B1  docs/user/claims.md:175-177. "the evidence moved flag follows the next
    tm status scan, not the operation that found the difference, which
    says so on standard error" becomes "... not the operation that found
    the difference; tm claim add, supersede, and update-text say so on
    standard error, and tm claim check does not" (claim.rs:203-214 prints
    no line; 7.3's paragraph).

B2  docs/user/claims.md:42. "a cited version must be registered and
    current" becomes "a cited version must be registered and not retired"
    (ops::citable; section 9's claim.add row).

B3  docs/user/getting-started.md:366-371. Split: "Edit the file and every
    claim citing that version loses its assertion check (not checkable,
    since nothing holds the table the check ran over) and carries the
    evidence moved flag until you restore the bytes or supersede the claim
    ...; delete it and the claim loses the check and tm status lists the
    file as missing (expected-missing when the file is marked removable)."
    A deleted file writes no snapshot to the stat cache, and the flag
    needs one (read/flags.rs:299-303).

Punch list, for gate A acceptance unless the owner pulls any forward:
items 1 to 6 of the addendum's list.

Report: the diff of each item; no test or spec section is touched (confirm
the spec-drift check is unaffected).
```

## Addendum 2

Reviewer session, 2026-12-18, at 814f9c1 (HEAD; the working tree is
clean). A confirmation pass of the eight commits `d149379..HEAD`, in
order, each as a full diff: 77d9938 (B1), f26835b (B2), cfa9829 (B3),
2347e69 (L1), 3a9a812 (B4), bd9d5c1 (D1), 4745ff2 (W2), 814f9c1 (N3c).
Read: the edited sentences only, not the guides or the design around them;
to test them, the CLI's `claim.rs` (`warn_disk_differs` and its callers),
`ops/mod.rs` (`citable`, `bytes_missing`), `ops/status.rs` (the scan,
`hand_edit`), `tm-files`' `version.rs` (`equivalence`, `Version::next`),
`read/flags.rs` (`stat_cache_flags`, `stands_for`, `evidence_moved`),
`ops/claim_check.rs` (`locate`, `pinned_test`, `evidence`, `table_names`,
`run_checker`, `check`), `ops/claim_add.rs` (`build_content`, `validate`),
`ops/file_attrs.rs` (`keep_transition`, `plan_cited_keeps`),
`read/claims.rs` (`shown_unavailable`, `bytes_unavailable_reason`, the
unit tests), `tm-claims`' rule table and flag table, `tm-files`'
`attributes.rs` (`MarkRemovable`), and `scripts/ci/spec-drift.sh`.

Per the request I ran no test suite and no build (the sandbox has no Rust
toolchain either). **The owner reports that the workspace tests, the
error-code diff, clippy, fmt, spec-drift, the Python checks, the
differential run (3400 cases, seed 17), and every CI job passed on
814f9c1. Recorded as reported, not observed.** [Certain] means I read it
this session; "read; not run" marks behaviour traced through code I read
and did not execute.

### Verdict

**Not yet.** Every ruled edit landed as ruled, nothing changed that the
rulings do not explain, and every boundary holds. But three sentences this
round edited still state something the code does not do (B5 to B7), and the
rule for this pass makes each block. None was written this round: each is
older text inside a sentence the round edited, and I passed all three in
the addendum (B7 and half of B5 sit in the B3 wording I wrote). A fourth
false sentence (B8) is one of the builder's three left-out items; it is in a
sentence the round did not edit, so it does not block by the pass's rule,
and by the request it is not a punch-list item: fix it in the same round.
All four are clauses in the two guides, no code.

**B5.** `claims.md:179-180` ("Restoring the bytes, or superseding the claim
with one citing the new version, clears the flag", made its own sentence by
B1) and `getting-started.md:372-373` ("carries the `evidence moved` flag
until you restore the bytes or supersede the claim", B3's sentence).
Restoring the bytes does not clear the flag in gate A [Certain, read; not
run]. The flag follows a scan, and the scan records the changed file as a
new version: `hand_edit` compares the file with the latest version alone
and writes `Version::next` when the fingerprints differ (`ops/status.rs
:154-157`, `:245-257`), `content_changed` unless the previous version's
kept bytes show the same table by key or the decompressed content is the
same (`version.rs:304-316`). So the flag's reason is "newer version exists"
(`read/flags.rs:289-297`). Restoring the bytes gives the next scan one more
version, compared with the latest and not with the cited one, so again
`content_changed`; `stands_for` stops at the first later version that is
not equal (`:251-269`), so the flag stays. A final state clears it (`:278`),
so a supersede does. Restoring does bring the assertion back at the next
`tm claim check` (`locate` uses on-disk bytes that match the pinned
fingerprint, `claim_check.rs:69-87`). The guides follow 5.6's clearing
column, "`tm claim accept`, a rerun, or restoring the bytes" (design
`:529`), which the flag table prints as the flag's `next`
(`tm-claims/src/flags.rs:107`): punch list 4.

**B6.** `claims.md:171-172`, in the sentence B4 edited: "`tm file keep`
once the bytes are back for a version never kept". A directory version is
never kept (`keep_transition` refuses one, `file_attrs.rs:55-62`, item 74;
the add skips one, `:280`), and where the body shows it unavailable its
clause is "is a directory version: put it back at <path>", with no `tm file
keep` (`read/claims.rs:878-880`). N3c's own correction says the clause
arises in gate A (decisions `:2809`). The claims guide mentions directories
nowhere.

**B7.** `getting-started.md:369-371`, B3's sentence: "Edit the file and
every claim citing that version loses its assertion check"; its delete
half, "delete it and the claim loses the check" (`:377-378`), takes the
same subject. The Checker needs the bytes of the `steps.tables` versions
only, or with no steps of the `cells` citations' version (`table_names`,
`claim_check.rs:245-280`; `run_checker`, `:286-306`), and `claim.add` takes
any other `--cited` version beside them (`claim_add.rs:194-201`,
`:252-262`). A claim with steps over a kept table and a whole-file or `page`
citation of a fingerprint-only file keeps its assertion check when that
file is edited or deleted [Certain, read; not run]. The same guide's
section 7 has the right subject: "moves every assertion checked over it to
`not checkable`" (`:330-331`).

**B8.** `claims.md:172-175`: "A version the verdict does not show ... is not
named, and the text says `tm claim check` runs the check again". The
fallback is written only when no version gets a clause (`read/claims.rs
:886-888`); beside a shown version the text names that one and says nothing
of running the check again. The unit test at `:933-950` builds that body
with F1 present; with F1 cited whole and its object gone the body and the
entries are the same, and the text (`:946`) names F3 alone. False, not
"true as far as it goes", as the addendum graded it.

### The items

| Item | Status | Evidence |
| --- | --- | --- |
| B1 | Closed as ruled; the sentence after it carries B5 | `claims.md:176-179` is the addendum's wording verbatim; `warn_disk_differs` (`claim.rs:66-72`) is called at `:107` (add and supersede, through `add_confirming`, `:164`, `:168`) and `:256` (update-text), not in `Check` (`:203-214`); 77d9938; decisions `:2789` |
| B2 | Closed as ruled | `claims.md:42-44` "registered and not retired"; `citable` (`ops/mod.rs:1071-1086`): registered, not retired, the version exists; f26835b; `:2827` |
| B3 | Closed as ruled (the deletion no longer carries the flag); the sentence carries B5 and B7 | `getting-started.md:369-380`; "missing from disk: <path>" (`commands/status.rs:44-45`) from the scan's missing arm, which writes no snapshot (`ops/status.rs:233-239`); `expected-missing` for a removable file whose latest version has no kept bytes (`read/flags.rs:214-223`); cfa9829; `:2829` |
| B4 | Closed as meant; the claims sentence carries B6 | below; 3a9a812; `:2791` |
| D1 | Closed: each edited phrase says what `read/claims.rs` does; the list it now gives is one case short (punch list 2) | below; bd9d5c1, before W2's code; `:2715` |
| W2 | Closed as ruled; true in all four cases | `read/claims.rs:876` is the owner's string verbatim; the doc comment `:822-834` follows it; `audit_idempotent.rs:82-83` is the one expectation changed; the old tail survives only in `reviews/` and decisions' W1 line (`:2713`), which W2's line (`:2717`) corrects; 4745ff2 |
| N3c | Closed | the test's doc comment (`cli.rs:1242-1251`) and the N3 entry (`:2807-2815`) say how the clause arises; runbook section 6 row `:169`, true as stated (`tm file removable` refuses only an already removable file, `attributes.rs:142-147`, so the never-kept route is reachable); 814f9c1 |
| L1 | Closed | `getting-started.md:345-346`, the text unchanged; the line was 126 characters (`:2799`), not the 125 I wrote; 2347e69 |

### W2 in the four cases

"{v} is kept; its bytes were not available at check time: run `tm claim
check` again": "is kept" is read now from the entry, "not available at check
time" is a fact of the recorded verdict, and the instruction promises no
outcome. True in all four [Certain, read; 1 and 2 are also asserted by the
G13 scenario]:

1. **Object gone, one cited version (G13).** No on-disk match and no object
   (`locate`); a re-check records a new verdict, `not_checkable` again while
   the object is gone; asserted `audit_idempotent.rs:80-84`.
2. **Object restored, no re-check.** The verdict is from when the object was
   gone; the text is unchanged before the re-check (`:89-94`), which then
   holds (`:95-100`).
3. **Kept after the check** (an R4 add, the file back, `tm file keep`).
   Unkept and differing at check time, kept now; the re-check holds.
4. **Kept after the check, beside another table still unavailable.** The
   re-check is `not_checkable` again, for the other table, whose own clause
   stands beside this one; the clause no longer predicts the audit, which
   was W1's false tail.

### D1, phrase by phrase

- "a version the body does not show gets no clause": the loop takes only
  shown versions (`read/claims.rs:855`; `shown_unavailable`, `:790-813`).
  Yes.
- "beside another cited version, a kept one whose object is gone, and a
  whole-file citation whose file differs with the bytes not kept, since 7.3
  holds both": neither gets an unavailable reason (whole-file is `Holds` in
  both columns, `evidence_exists.rs:184-185`), and the one-version rule
  needs `against` to hold one (`:809`). Yes for the two it names; with "such
  as" dropped the list reads as complete, and it is not (punch list 2).
- "the body records the Checker's list of unavailable tables nowhere
  (runbook section 6)": yes; the row is in section 6 (runbook `:118-172`).
- "only when no version gets a clause does the text say `tm claim check`
  runs the check again": `:886-888`. Yes.
- "the way back for each cited version the recorded verdict shows
  unavailable ..., by its kept state": `:855`, `:871`. Yes.
- "a kept version's bytes were not available at check time, and `tm claim
  check` again is its way back, with nothing said of the object": `:875-877`.
  Yes.
- "a directory version is put back at its path, and `tm file keep` is not
  named for it (item 74 refuses one; n3)": `:878-880`, after the
  fingerprint-only and kept arms and before the never-kept arm; item 74
  (design `:1577`) refuses `keep` on a directory version. Yes.

11.20 is in no `docs/spec/` copy (the four `design-sections` headers;
`spec-drift.sh:10-13`), as D1's line says; the addendum's punch item 2
asking for "the spec copy regenerated" was my error.

### B4: what the item meant, and whether each sentence is true

Yes, the item meant those words in those two places: the addendum named
both sentences and both omissions (`claims.md`'s list of ways to a not-run
assertion lacked an add while the file was missing; the update-text
parenthetical had "because the file differed" only), and both insertions
read as meant.

- `getting-started.md:340-345`: true. `plan_cited_keeps` skips a version
  with no matching bytes on disk (`file_attrs.rs:287-289`) and `citable`
  reads no disk, so the add keeps nothing; update-text plans the same keeps
  (`claim_update_text.rs:118`) and keeps the version once the file matches.
- `claims.md:162-172`: the inserted clause is true, for the same reason (a
  steps table missing at add puts the Checker at `Unavailable`; a `cells`
  claim over one is refused at add, `E3203`, the m3 test). The sentence as a
  whole is not: its tail is B6.

### The builder's three left-out items

1. B3's delete half and the whole-file evidence check: an omission, not a
   false statement about the evidence check; it is part of B7's fix, since
   "the claim loses the check" has B7's subject. If B7 is overruled, punch
   list.
2. `getting-started.md:350` (115 characters, from e7b0b72) and `:352` (91,
   from 0b85458): formatting older than this round. Punch list.
3. "when no version is named": false (B8), so not a punch-list item.

### Files, order, boundaries

Eight files (`git diff --name-only d149379..HEAD`), each explained: `cli.rs`
(N3c, doc comment only), `read/claims.rs` (W2's string and its doc
comment), `audit_idempotent.rs` (W2's expectation), `decisions.md` (B1, B2,
B3, L1, B4, D1, W2, N3c), `runbook-to-p1.md` (N3c, one row),
`toulmin_v1_design.md` (D1, the 11.20 row only), `claims.md` (B1, B2, B4),
`getting-started.md` (B3, L1, B4). The only non-test code change is W2's
string (`:876`) and the doc comment above it; D1's design commit precedes
W2's code. `git diff --name-only d149379..HEAD` is empty for `conformance/`,
`docs/spec/`, `deny.toml`, `.github/` (`ci.yml`), `Cargo.toml`,
`Cargo.lock`, `index/schema.sql`, `tm-formats/src/events.rs`, `reference/`,
`scripts/`, `view/`, and `tm-cli/src/` [Certain]. No stored format changed:
the reason is computed at read time from an unchanged `claim.checked` body.

### Corrections to the addendum

N3's example said F6 and F7 are both shown by the detail. F6, a steps table
no `--cited` names, has no evidence clause: evidence is computed over the
`--cited` citations alone (`claim_check.rs:200`; `build_content` puts steps
tables into `cited`, not `citations`, `claim_add.rs:252-262`), so the reason
names F7 alone. The clause still arises, so N3c's correction stands. Also
corrected above: punch item 2's spec copy, B8's grade, L1's length, and B5
to B7, all three passed by me.

### Punch list (gate A acceptance)

1. The owner's carry (runbook `:169`): the CLI test of the directory clause
   and the never-kept route into 7.3's removable column. In the directory
   test cite the steps table whole as well: left uncited it is unshown (item
   2), and the reason names the directory alone after "the cited table's
   pinned bytes are unavailable", though putting the directory back does
   not let the check run.
2. A third unshown case: a steps table no `--cited` names (a join's right
   table, or the one table when the citations name something else),
   unavailable for any reason, missing included, beside another cited
   version, has no evidence clause, so it gets no clause, and the text is
   the fallback when nothing else is shown. Add it to 11.20's list (or
   restore "such as"), the runbook row `:168` ("two cases"), the F2
   paragraph (`decisions.md:2711`), and `shown_unavailable`'s doc comment
   (`read/claims.rs:786-789`, which names the kept case alone). The later
   gate's format version covers it. The re-audit's case table missed it too.
3. `a_directory_version_shows_directory_true_and_the_reason_names_no_keep`
   asserts the member only, as its doc comment now says: rename it, or give
   the name to the owed test.
4. 5.6's clearing column and the flag table's `next`
   (`tm-claims/src/flags.rs:107`) offer "restoring the bytes" for `evidence
   moved`, which does not clear the reason a gate A edit raises (B5). A
   runbook row for gate B, where `tm claim accept` arrives and the column can
   be settled.
5. Formatting: `getting-started.md:350`, `:352`; the 42-character doc-comment
   line `read/claims.rs:832` left by W2's rewrap.
6. Found in passing, pre-existing: `tm claim check` on a `cells` or `page`
   citation of a kept version whose object is gone and whose file no longer
   matches refuses with `E3203` through `pinned_test` (`claim_check.rs
   :159-176`), and the message says "they are not kept" of a kept version
   (`ops/mod.rs:870-880`).

### Builder prompt

```
Addendum 2 to the p8-keep re-audit (reviews/2026-12-16-p8-keep-reaudit.md,
"## Addendum 2"). Every ruled edit landed and nothing else changed. Three
sentences the round edited still state something the code does not do
(B5 to B7) and block under the pass's rule; B8 is false in an unedited
sentence and goes in the same round. Docs only: no code, test, design
doc, or docs/spec/ change. One commit per item (B5's getting-started half
lands with B7, which rewrites that sentence); one new decisions entry for
the round, a line per item. The wording is the reviewer's; the owner may
change it.

B5  Restoring the bytes does not clear evidence moved: the scan records
    the edit as a new version (ops/status.rs:154-157, :245-257), the flag
    says a newer version exists (read/flags.rs:289-297), and a restored
    file is one more version that leaves it; a final state clears it
    (:278). docs/user/claims.md:179-180, "Restoring the bytes, or
    superseding the claim with one citing the new version, clears the
    flag.", becomes: "The scan records the changed file as a new version,
    so the flag says a newer version exists: superseding the claim with
    one citing the new version clears it; restoring the bytes does not,
    though with the bytes back tm claim check runs the assertion again."
    Add a runbook section 6 row (punch item 4): 5.6's clearing column and
    the flag's printed next (tm-claims/src/flags.rs:107) offer "restoring
    the bytes", which does not clear "newer version exists"; settle it at
    gate B, where tm claim accept arrives. The decisions line says the
    guides now state the code and differ from that column.

B6  docs/user/claims.md:171-172: "tm claim check again for a kept
    version, and tm file keep once the bytes are back for a version never
    kept." becomes "tm claim check again for a kept version, tm file keep
    once the bytes are back for a file version never kept, and the
    directory back at its path for a directory version, which tm file
    keep refuses." (read/claims.rs:878-880; item 74).

B7  docs/user/getting-started.md:369-380, with B5's half; the sentence
    becomes:
    "Edit the file and every assertion checked over that version goes
    `not checkable`, since nothing holds the table the check ran over,
    and a `cells` or `page` citation of it goes `not checkable` in the
    evidence check too; the next `tm status` records the edit as a new
    version, and from then the claims citing the old one carry the
    `evidence moved` flag (a newer version exists) until you supersede
    them with ones citing the new version (unless the file is a `.gz` or
    `.bgz` whose decompressed content is unchanged: that version is
    `metadata only`, decided from the recorded decompressed fingerprint
    and never from the parse cache, and flags nothing). Restoring the
    bytes brings the assertion check back at the next `tm claim check`
    but not the flag, since the edit's version is still newer than the
    cited one. Delete the file and every assertion checked over it goes
    `not checkable`, every citation of it goes `not checkable` in the
    evidence check, and `tm status` lists the file as missing
    (`expected-missing` when the file is marked removable)."
    Sources: table_names and run_checker (claim_check.rs:245-306);
    evidence_exists.rs:179-202; the guide's section 7, :330-331.

B8  docs/user/claims.md:172-175: "is not named, and the text says tm
    claim check runs the check again" becomes "is not named, and, when no
    version is named, the text says tm claim check runs the check again"
    (read/claims.rs:886-888).

Punch list, for gate A acceptance unless the owner pulls any forward:
items 1 to 6 of Addendum 2's list.

Report: the diff of each item; confirm that no code, test,
toulmin_v1_design.md, or docs/spec/ file is touched (the runbook row is
the one docs/design/ change), so the spec-drift check is unaffected.
```

## Addendum 3

Reviewer session, 2026-12-18, at 9aee8a1 (HEAD; the working tree is
clean). A confirmation pass of the commits after Addendum 2's commit,
`git log --reverse 99dd4ab..HEAD`, each as a full diff. There are two:
ce505db (B6) and 9aee8a1 (B8). Read: the two sentences they rewrote, each
whole (`claims.md:162-173`, `:173-176`), and their two decisions lines
(`decisions.md:2833`, `:2835`). To test them: `read/claims.rs`
(`shown_unavailable`, `bytes_unavailable_reason`), `ops/file_attrs.rs`
(`keep_transition`, `plan_cited_keeps`), `ops/claim_check.rs` (`locate`,
`cited_table`, `pinned_test`, `evidence`, `table_names`, `run_checker`),
`tm-claims`' `evidence_exists.rs` (`Situation::of`, `cell`) and flag
table, `tm-files`' `parse.rs` (`cells`, `parquet_cells`), `view/pages.rs`
(the reason's caller, `verdict_view`), and the design's `claim.add` row
(`:668`). No other sentence of either guide was graded. What I saw beside
the two sentences while finding where they end is on the punch list, by
the rule.

Per the request I ran no test suite and no build. **The owner reports
that spec-drift and every CI job passed on a commit the request does not
name (its hash was left as the placeholder "[PASTE THE HEAD HASH]"), and
that the workspace tests, the error-code diff, clippy, fmt, the Python
checks, and the differential run passed on 814f9c1. Recorded as
reported, not observed. The CI report is tied to no commit until the
owner names one.** Since 814f9c1 the changed files are this review
(99dd4ab), `docs/decisions.md`, and `docs/user/claims.md`
(`git diff --name-only 814f9c1..HEAD`) [Certain], so no code, test, or CI
file changed after the run the owner reports.

### The rulings

The owner's, as the request gives them. B5 to B8 are fixed in the
reviewer's wording, docs only. B5's runbook row says the 5.6 mismatch is
settled before the gate A acceptance sign-off, not at gate B (Addendum
2's builder prompt said gate B). The owner's decision on whether
restoring the bytes clears the flag is pending. Addendum 2's six
punch-list items go to a pre-acceptance branch whose first item is a full
audit of both guides against the code. This pass confirms the four edits
only: a false clause in a sentence this round rewrote, or a change the
rulings do not explain, blocks; anything else noticed is a punch-list
item for that audit.

### Verdict

**Not yet.** The branch carries two of the four ruled edits. B6 and B8
landed as ruled, in the reviewer's wording verbatim, and every clause
they wrote is true. B5 and B7 are not on the branch. No commit after
99dd4ab touches `getting-started.md` or the runbook, and the sentence B5
replaces still stands in `claims.md`, so both stay open and block, as in
Addendum 2. One more clause blocks by the pass's rule (B9). The sentence
B6 rewrote opens "Adding a claim keeps the versions it cites" and now
names a directory version among them, which the add does not keep. I
passed that clause in Addendum 2. Nothing changed that the rulings do not
explain, and every boundary holds.

**B5 and B7: not on the branch** [Certain]. `git log 99dd4ab..HEAD` is
ce505db and 9aee8a1, and `git diff --name-only 99dd4ab..HEAD` is
`docs/decisions.md` and `docs/user/claims.md`. `claims.md:181-182` is
B5's sentence word for word ("Restoring the bytes, or superseding the
claim with one citing the new version, clears the flag."), rewrapped by
both commits. `getting-started.md:368-380` is the text Addendum 2 read:
B7's "every claim citing that version loses its assertion check"
(`:370`) and "delete it and the claim loses the check" (`:377-378`),
and B5's "until you restore the bytes" (`:372-373`). Runbook section 6
has no row for 5.6's clearing column; its last row is N3c's (`:169`). The
new decisions entry is headed "(B5 to B8)" (`:2831`) and has lines for
B6 (`:2833`) and B8 (`:2835`) alone. B5's wording is in no commit but
99dd4ab (`git log --all -S 'restoring the bytes does not'`). This
clone's last pull fast-forwarded 99dd4ab to 9aee8a1 (reflog). Its origin
(`/home/vmuser/repos/toulmin`) is not mounted in this session, so I
cannot tell whether the two commits exist unpushed in the builder's
repository.

**B9.** `claims.md:162-163`, in the sentence ce505db rewrote: "Adding a
claim keeps the versions it cites". The add does not keep a directory
version: `plan_cited_keeps` skips one (`file_attrs.rs:280-282`). The
design's `claim.add` row says so ("a directory version (item 74: no raw
bytes; skipped, not refused, 6.3), is not kept", design `:668`), and so
does B6's own decisions line ("`plan_cited_keeps` skips one", `:2833`)
[Certain, read; not run]. The sentence lists its other exceptions (a
version kept as its fingerprint only, `:163-164`; an add while the file
differed or was missing, `:165-166`) and not this one. Since B6 it names
a directory version among the cited versions (`:172-173`), so it says
the add keeps the directory version its tail says `tm file keep`
refuses. The list of causes after "so this happens for" stays complete:
"this" is the cited table's bytes being unavailable, and a directory
version is never a table [likely, read; not run: a table needs a parse
spec (`cited_table`, `claim_check.rs:140-141`), and the three readers
open a file (`parse.rs:457-461`, `:420`), so `tm table spec` on a
directory fails]. Addendum 2's B4 section found the sentence's tail false
for directory versions and passed its head, which is false for the same
case. The fix is to the head alone (builder prompt below).

### The items

| Item | Status | Evidence |
| --- | --- | --- |
| B5 | Open: not on the branch | `claims.md:181-182` and `getting-started.md:372-373` unchanged in words; no runbook row (section 6 ends at `:169`); no B5 line under `decisions.md:2831` |
| B6 | Closed as ruled; its sentence carries B9 | `claims.md:171-173` is the builder prompt's wording verbatim. Each way back is an arm of `bytes_unavailable_reason`, by `kept`: fingerprint only `:872-874`, kept `:875-877`, directory `:878-880`, a file never kept `:881-883`. `keep_transition` refuses a directory version before it reads `fingerprint_only` (`file_attrs.rs:55-62`, `E3201`), so no directory version is kept in either form, and the directory arm is the one a directory version reaches; ce505db; decisions `:2833`, true clause by clause |
| B7 | Open: not on the branch | `getting-started.md:368-380` is Addendum 2's text: the subject is still "every claim citing that version" (`:370`) and "the claim" (`:377-378`); no B7 line |
| B8 | Closed as ruled | `claims.md:173-176` is the builder prompt's wording verbatim. A version the body does not show gets no clause (`read/claims.rs:855`), and the fallback is written only when no clause is (`:886-888`). The example holds: a kept version is in 7.3's kept column when missing and in disk-differs with `kept` true when its file differs (`Situation::of`, `evidence_exists.rs:108-124`), so a whole-file citation of it holds (`:184-185`), a panel one runs its label test (`:198-199`), and a `cells` or `page` one runs the pinned test, which refuses with `E3203` once the object is gone (`claim_check.rs:219-221`, `:140-145`); no recorded verdict shows it; 9aee8a1; decisions `:2835`, true |

### Files, order, boundaries

Two files (`git diff --name-only 99dd4ab..HEAD`), both on the allowed
list: `docs/user/claims.md` (B6, B8) and `docs/decisions.md` (one new
entry, a line each for B6 and B8). `getting-started.md` and
`runbook-to-p1.md`, the other two allowed, are untouched: that is B5 and
B7 not landing. No code, test, `toulmin_v1_design.md`, `docs/spec/`, or
conformance file changed. `git diff --name-only 99dd4ab..HEAD` is empty
for `crates/`, `tests/`, `conformance/`, `docs/spec/`, `docs/design/`,
`scripts/`, `app/`, `reference/`, `fixtures/`, `dev/`, `.github/`,
`Cargo.toml`, `Cargo.lock`, and `deny.toml` [Certain]. Spec-drift's
inputs (`docs/spec/`, the design, `docs/errors.md`; `spec-drift.sh:2-5`)
are unchanged. One commit per item, each message naming its item.
`git diff --check` is clean, and the rewrapped lines are at most 74
characters (`claims.md:162-182`).

### Corrections to Addendum 2

Addendum 2's B4 section graded `claims.md:162-172` false at its tail
alone; its head was false for the same directory case (B9). Addendum 2's
builder prompt put B5's runbook row at gate B; the owner has since ruled
it before the gate A acceptance sign-off. That is a ruling, not an error,
recorded here because the builder prompt below replaces the line.

### Punch list (the pre-acceptance branch's guide audit)

Items 1 to 6 of Addendum 2's list, as ruled. Seen this pass outside the
two sentences, not graded:

7. `claims.md:176-177`, "A `cells` citation's evidence check is `not
   checkable` as well", follows a list that names "a kept object missing
   from the record". A `cells` citation of a kept version whose object is
   gone and whose file is missing or differs is in a `Check` cell
   (`evidence_exists.rs:177-178`). The pinned test runs, and `tm claim
   check` refuses with `E3203` (`claim_check.rs:219-221`, `:140-145`) and
   records no verdict [Certain, read; not run]. Item 6 is the code side;
   the sentence follows its ruling.
8. `shown_unavailable`'s doc comment (`read/claims.rs:786-789`) gives "its
   evidence holds" as why a kept version whose object is gone is not
   shown. That is true of a whole-file citation (`evidence_exists.rs
   :184-185`); a panel citation runs its label test (`:198-199`), and a
   `cells` or `page` one refuses (item 6). Fix it with item 2's edit to
   the same comment.

### Builder prompt

```
Addendum 3 to the p8-keep re-audit (reviews/2026-12-16-p8-keep-reaudit.md,
"## Addendum 3"). B6 and B8 landed as ruled and are closed. B5 and B7 are
not on the branch: no commit after 99dd4ab touches getting-started.md or
the runbook, and claims.md:181-182 still says restoring the bytes clears
the flag. If you made those commits, push them; otherwise make them now.
One more clause blocks (B9; the wording is the reviewer's, and the owner
may change it). Docs only: no code, test, toulmin_v1_design.md,
docs/spec/, or conformance change; the runbook row is the one
docs/design/ change. One commit per item (B5's getting-started half
lands with B7, which rewrites that sentence).

B5  docs/user/claims.md:181-182, "Restoring the bytes, or superseding the
    claim with one citing the new version, clears the flag.", becomes:
    "The scan records the changed file as a new version, so the flag
    says a newer version exists: superseding the claim with one citing
    the new version clears it; restoring the bytes does not, though with
    the bytes back `tm claim check` runs the assertion again."
    Runbook section 6, a row after :169 (owner ruling: settled before
    the gate A acceptance sign-off, not at gate B):
      Finding: 5.6's clearing column for `evidence moved` (design :529)
      and the flag table's next (tm-claims/src/flags.rs:107) offer
      "restoring the bytes", which does not clear the reason a gate A
      edit raises: the next scan records the edit as a new version, so
      the flag says a newer version exists, and a restored file is one
      more version (ops/status.rs, hand_edit; read/flags.rs,
      stands_for). The guides state the code (re-audit addendum 2, B5,
      2026-12-18).
      Surfaces at: Gate A acceptance, before the sign-off (owner ruling,
      2026-12-18).
      Fix when it does: the owner rules whether restoring the bytes
      clears the flag. If it does, the flag's computation changes, and
      the guides' B5 sentences with it; if not, 5.6's column and the
      flag table's next drop "restoring the bytes" for that reason.
    Decisions: a B5 line under the entry at decisions.md:2831, saying
    the guides now state the code and differ from 5.6's column until the
    owner rules.

B7  docs/user/getting-started.md:368-380, with B5's half. The sentence
    from "Edit the file" to "marked removable)." becomes:
    "Edit the file and every assertion checked over that version goes
    `not checkable`, since nothing holds the table the check ran over,
    and a `cells` or `page` citation of it goes `not checkable` in the
    evidence check too; the next `tm status` records the edit as a new
    version, and from then the claims citing the old one carry the
    `evidence moved` flag (a newer version exists) until you supersede
    them with ones citing the new version (unless the file is a `.gz` or
    `.bgz` whose decompressed content is unchanged: that version is
    `metadata only`, decided from the recorded decompressed fingerprint
    and never from the parse cache, and flags nothing). Restoring the
    bytes brings the assertion check back at the next `tm claim check`
    but not the flag, since the edit's version is still newer than the
    cited one. Delete the file and every assertion checked over it goes
    `not checkable`, every citation of it goes `not checkable` in the
    evidence check, and `tm status` lists the file as missing
    (`expected-missing` when the file is marked removable)."
    Decisions: a B7 line under the entry at decisions.md:2831.

B9  docs/user/claims.md:162-163: "Adding a claim keeps the versions it
    cites, so this happens for" becomes "Adding a claim keeps the
    versions it cites, a directory version excepted, so this happens
    for". The add skips a directory version (ops/file_attrs.rs:280-282;
    design :668, "skipped, not refused"). Decisions: a new entry,
    "## 2026-12-18 P8 (p8-keep) re-audit addendum 3: the add keeps no
    directory version (B9)", one line.

Punch list: Addendum 2's items 1 to 6 and Addendum 3's items 7 and 8 go
to the pre-acceptance branch, with its guide audit.

Report: the diff of each item; confirm that
git diff --name-only 99dd4ab..HEAD lists only docs/user/claims.md,
docs/user/getting-started.md, docs/decisions.md, and
docs/design/runbook-to-p1.md; and name the commit the CI run passed on
(Addendum 3's request left that hash blank).
```

## Addendum 4

Reviewer session, 2026-12-18, at dc81ca8 (HEAD; the working tree was clean
before this addendum). A confirmation pass of the commits after Addendum
3's commit, `git log --reverse 010d6fe..HEAD`, each as a full diff. The
request gave that hash as the placeholder "[PASTE THE ADDENDUM 3 COMMIT'S
HASH FROM STEP 1]"; 010d6fe is the one commit whose diff adds "## Addendum
3" (`git log -S`) [Certain]. There are two: ee7a907 (B7, with B5's
getting-started half) and dc81ca8 (B9). Read: the passages they rewrote
(`getting-started.md:369-387`; `claims.md:162-163`, as a word diff), the
two sentences B1b and B5 rewrite (`claims.md:178-183`), runbook section
6's last row, and the two decisions additions (`decisions.md:2837`,
`:2839-2841`). To test them: `tm-fsfacts`' `needs_rehash.rs` (`decide`);
`ops/status.rs` (`look`, `hand_edit`, `status`); the CLI's
`commands/status.rs`, `commands/claim.rs` (`warn_disk_differs`), and
`ClaimCmd` (`main.rs:422-510`); `read/flags.rs` (`stat_cache_flags`,
`stands_for`, `evidence_moved`, the metadata-only unit test); `tm-claims`'
`claim.rs` (`is_final`), `evidence_exists.rs` (`Situation::of`, `cell`),
and flag table; `ops/claim_check.rs` (`locate`, `table_names`,
`run_checker`); `ops/mod.rs` (`kept_bytes`, `bytes_kept`); `tm-files`'
`version.rs` (`equivalence`, `Version::next`); `ops/file_attrs.rs`
(`plan_cited_keeps`); and the design's rows `:521`, `:529`, `:668` and
item 30 (`:1506`). No other sentence of either guide was graded; what I
saw beside them is on the punch list, by the rule.

Per the request I ran no test suite and no build. **The owner reports that
CI passed on 9aee8a1 for the previous round, that spec-drift and every CI
job passed on a commit this request does not name (its hash was again left
as the placeholder "[PASTE THE HEAD HASH]"), and that the workspace tests,
the error-code diff, clippy, fmt, the Python checks, and the differential
run passed on 814f9c1. Recorded as reported, not observed. This round's CI
report is tied to no commit until the owner names one.** Since 814f9c1,
and since 9aee8a1, the changed files are `docs/decisions.md`,
`docs/user/claims.md`, `docs/user/getting-started.md`, and this review
(`git diff --name-only`) [Certain], so no code, test, or CI file changed
after either run. No CI job reads those three docs files: `ci.yml` names
none, and under `scripts/ci/` only a comment does (`smoke.sh:6`) [likely,
read; not run].

### The rulings

The owner's, as the request gives them. The builder held B5 and B7 on
purpose: for a file above `hashing.inline_threshold`, plain `tm status`
lists the file as possibly changed (unconfirmed) and records no version
(`needs_rehash.rs:77-80`; `ops/status.rs:118-119`, `:241-244`); only `tm
status --hash` records one, so "the next `tm status` records the edit as a
new version" was false for such a file. B1b: the earlier B1 sentence gains
the same qualifier. B5 and B7: the reviewer's wording, with the large-file
qualifier and "or retract" beside "supersede" (a retracted claim is
final). B5's runbook row: the reviewer's text, with the same qualifier.
B9: as written. This pass reads the four rewritten sentences and the new
runbook row clause by clause; a false clause in one of them, or a change
the rulings do not explain, blocks; anything else is a punch-list item for
the guide audit.

### Verdict

**Not yet.** Two of the five ruled edits are on the branch: B7, which
carries B5's getting-started half, and B9. Both landed as ruled, and every
clause they wrote is true. B1b, B5's `claims.md` sentence, and B5's
runbook row are not on the branch, and the two sentences those edits
replace still stand. Both are false. B1's says the `evidence moved` flag
follows the next `tm status` scan, which plain `tm status` does not do
above the threshold. B5's says restoring the bytes clears the flag
(Addendum 2). Those two block. Nothing changed that the rulings do not
explain, and every boundary holds.

One new finding, B10, goes to the owner before B1b lands. B1's sentence is
false in a second case: a `metadata only` edit raises no flag. B1b as
ruled adds the large-file qualifier and leaves this case. If B1b lands
without it, the sentence will still hold a false clause and will block the
next pass. I closed B1 in Addendum 2 and missed it.

**B1b and B5: not on the branch** [Certain]. `git diff --name-only
010d6fe..HEAD` is `docs/decisions.md`, `docs/user/claims.md`, and
`docs/user/getting-started.md`. The one commit touching `claims.md` is
dc81ca8, whose word diff is B9's phrase alone. `claims.md:178-181` is B1's
sentence word for word ("the `evidence moved` flag follows the next `tm
status` scan"), and `:182-183` is B5's ("Restoring the bytes, or
superseding the claim with one citing the new version, clears the flag.").
The runbook's last commit is 814f9c1 (`git log -1`), so section 6 still
ends at N3c's row (`:169`). `decisions.md` has a B7 line (`:2837`) whose
last sentence covers B5's getting-started half, and no B5 or B1b line.
B5's wording ("restoring the bytes does not") is in no commit but this
review's (99dd4ab, 010d6fe; `git log --all -S`). This clone's last pull
fast-forwarded 010d6fe to dc81ca8 (reflog), and `origin/p8-keep` is
dc81ca8; its origin is not mounted here, so I cannot tell whether the
missing edits exist unpushed.

B1's sentence above the threshold [Certain, read; not run]: plain `tm
status` writes the new snapshot with no fingerprint and no version
(`ops/status.rs:241-244`), so `evidence_moved` finds no newer version
(`read/flags.rs:289-297`) and its disk-differs arm, which needs a
fingerprint, cannot fire (`:299-302`). The citing claims carry no
`evidence moved` until `tm status --hash`; the scan lists the file and
flags the version `possibly changed (unconfirmed)` (`:225-233`).

**B10.** `claims.md:178-181`, the sentence B1b rewrites: "When the file
differs from the cited version, the `evidence moved` flag follows the next
`tm status` scan". A scan that labels the new version `metadata only`
raises no flag [Certain, read; not run]. A kept table re-sorted in place
is the same table by key, decided from the kept bytes
(`ops/status.rs:158-184`; `version.rs:265-269`). A `.gz` or `.bgz` version
whose decompressed content is unchanged gets the same label
(`version.rs:270-274`, `:311-314`). `stands_for` takes either as the cited
version (`read/flags.rs:243-245`, `:261-262`), and the stat cache then
holds its fingerprint (`ops/status.rs:250-255`), so neither arm of
`evidence_moved` fires (`read/flags.rs:289-302`). The unit test
`a_metadata_only_version_is_the_version_it_equals` asserts no `evidence
moved` after the re-sort (`read/flags.rs:504-518`). `getting-started.md`
states the exception (`:327-328`, and B7's `:378-381`); `claims.md` does
not, anywhere. The fix belongs in the same sentence and the same commit as
B1b (builder prompt below; the wording is mine).

### The items

| Item | Status | Evidence |
| --- | --- | --- |
| B1b | Open: not on the branch | `claims.md:178-181` unchanged in words, no qualifier; dc81ca8's word diff is B9's phrase alone; no B1b line in `decisions.md` |
| B5 | Open: the getting-started half landed and is true; the `claims.md` sentence, the runbook row, and the decisions line did not | `getting-started.md:381-383` (ee7a907; below); `claims.md:182-183` unchanged; runbook section 6 ends at `:169`; no B5 line (B7's line, `:2837`, covers the getting-started half) |
| B7 | Closed as ruled | `getting-started.md:369-387` is Addendum 3's wording plus the two ruled insertions and nothing else (word diff against Addendum 3's builder prompt): the qualifier `:373-376`, "or retract them" `:378`; every clause true (below); ee7a907; decisions `:2837`, true |
| B9 | Closed as ruled | `claims.md:162-163` "Adding a claim keeps the versions it cites, a directory version excepted, so this happens for", the builder prompt's wording verbatim; dc81ca8's word diff is that phrase alone, the rest rewrapped; `plan_cited_keeps` skips a directory version (`file_attrs.rs:280-282`) and keeps every other unkept version whose matching bytes are on disk (`:276-278`, `:287-289`); design `:668` "skipped, not refused"; decisions `:2839-2841`, true |
| Runbook row | Open: not on the branch | `runbook-to-p1.md` is not in `git diff --name-only 010d6fe..HEAD`; section 6's last row is N3c's (`:169`) |

### B7, clause by clause

Each clause was read and traced through the code; none was run.

- "Edit the file and every assertion checked over that version goes `not
  checkable`, since nothing holds the table the check ran over": `locate`
  hashes the disk at check time, at any size (`claim_check.rs:69-74`;
  `file_register.rs:47-56`). With no match it falls back to `kept_bytes`
  (`:82-86`), which is `None` for a version not kept or kept as its
  fingerprint only (`ops/mod.rs:863-866`, `:448-450`). `run_checker` then
  stops at `Unavailable` for any table it reads
  (`claim_check.rs:296-306`): the steps tables or, with no steps, the
  `cells` versions (`:245-279`). True.
- "a `cells` or `page` citation of it goes `not checkable` in the evidence
  check too": a differing file with no kept bytes is `DiskDiffers { kept:
  false }` (`evidence_exists.rs:109-113`), which is `NotCheckable` for
  `cells` (`:179`) and `page` (`:192`). True.
- "the next `tm status` records the edit as a new version": at or below
  the threshold `decide` is `HashNow` (`needs_rehash.rs:70-82`).
  `hand_edit` compares the file with the latest version
  (`ops/status.rs:154-157`) and writes `Version::next` (`:185-193`,
  `:245-257`), and the CLI prints "new version ... (changed outside a
  run)" (`commands/status.rs:38-40`). Only `tm status` writes such a
  version (`Origin::ChangedOutsideRun` at `ops/status.rs:191` alone).
  True.
- "(for a file above `hashing.inline_threshold`, plain `tm status` lists
  it as possibly changed (unconfirmed), and `tm status --hash` records the
  version)": "above" is strictly larger (`needs_rehash.rs:77-78`). Plain
  `tm status` is the `Scan` context (`ops/status.rs:206`), which gives
  `Unconfirmed` (`needs_rehash.rs:77-80`). That prints "possibly changed
  (unconfirmed): <path>" (`commands/status.rs:41-43`), flags the version
  (`read/flags.rs:225-233`), and writes no version
  (`ops/status.rs:241-244`). The entry it writes has no fingerprint, so
  every later plain scan says the same (`:111`). `--hash` is the `Run`
  context (`:206`), where the `Unconfirmed` arm does not apply, so the
  file is hashed and versioned (`needs_rehash.rs:82`;
  `ops/status.rs:245-257`), after a plain scan too. True.
- "and from then the claims citing the old one carry the `evidence moved`
  flag (a newer version exists)": every live claim citing the version gets
  the reason "newer version exists" (`read/flags.rs:289-297`), from the
  first later version not labelled equal (`stands_for`, `:251-269`). True.
- "until you supersede them with ones citing the new version or retract
  them": `evidence_moved` skips a claim in a final state
  (`read/flags.rs:278-280`), and `is_final` is retracted or superseded
  (`claim.rs:98-99`). A replacement citing the new version has no newer
  version. Gate A has no other way: no claim verb accepts
  (`main.rs:422-510`), and no version is removed. True.
- "(unless the file is a `.gz` or `.bgz` whose decompressed content is
  unchanged: that version is `metadata only`, decided from the recorded
  decompressed fingerprint and never from the parse cache, and flags
  nothing)": for a version not kept, `hand_edit` has no previous table,
  since it parses only kept bytes (`ops/status.rs:158-184`). The label
  therefore comes from the recorded decompressed fingerprints
  (`version.rs:270-274`; `.gz` and `.bgz`, `:187-192`): `metadata_only`
  (`:311-314`). `stands_for` takes that version as the cited one
  (`read/flags.rs:243-245`, `:261-262`), so neither arm flags. True.
- "Restoring the bytes brings the assertion check back at the next `tm
  claim check`": `locate` matches the restored file
  (`claim_check.rs:72-74`, `:82-83`). True.
- "but not the flag, since the edit's version is still newer than the
  cited one": the next scan compares the restored file with the latest
  version, the edit's, and records one more (`ops/status.rs:154-157`;
  `version.rs:304-316`). The edit's version stays in the list, and
  `stands_for` still stops at it (`read/flags.rs:251-269`). True.
- "Delete the file and every assertion checked over it goes `not
  checkable`": no file and no kept bytes, so `locate` gives `None`
  (`claim_check.rs:71`, `:85`). True.
- "every citation of it goes `not checkable` in the evidence check": a
  missing version with no kept bytes falls in one of three columns
  (`evidence_exists.rs:115-123`), each `NotCheckable` for every citation
  type (`:180-182`, `:186-188`, `:193-195`, `:200-206`). True.
- "and `tm status` lists the file as missing (`expected-missing` when the
  file is marked removable)": the scan's `NotFound` arm comes before any
  size test (`ops/status.rs:96-102`, `:233-239`) and prints "missing from
  disk: <path>" (`commands/status.rs:44-45`). The label needs a removable
  file whose latest version has no kept bytes (`read/flags.rs:214-223`);
  the paragraph's version, the one in the working copy, is such a version.
  True, and the deletion needs no large-file qualifier.

B7's decisions line (`decisions.md:2837`) says what the sentence says,
with its sources; it is true.

### Files, order, boundaries

Three files changed (`git diff --name-only 010d6fe..HEAD`), all on the
allowed list:

- `docs/user/getting-started.md`: B7, with B5's getting-started half.
- `docs/user/claims.md`: B9.
- `docs/decisions.md`: B7's line under the entry at `:2831`, and B9's new
  entry at `:2839`.

`docs/design/runbook-to-p1.md`, the other allowed file, is untouched: that
is B5's row not landing. This review is untouched too. No code, test,
`toulmin_v1_design.md`, `docs/spec/`, or conformance file changed. `git
diff --name-only 010d6fe..HEAD` is empty for `crates/`, `tests/`,
`conformance/`, `docs/spec/`, `docs/design/`, `docs/errors.md`,
`scripts/`, `app/`, `reference/`, `fixtures/`, `dev/`, `.github/`,
`Cargo.toml`, `Cargo.lock`, and `deny.toml` [Certain]. There is one commit
per item, and each message names its item. `git diff --check
010d6fe..HEAD` is clean, and no rewrapped line is longer than 73
characters (`claims.md:162-183`, `getting-started.md:368-388`).

### Corrections to Addendums 2 and 3

- Addendum 2 closed B1 with a clause that is false in two cases: above the
  threshold (B1b) and for a `metadata only` version (B10). Addendums 2 and
  3 put the large-file error into B5's wording ("The scan records the
  changed file as a new version") and B7's ("the next `tm status` records
  the edit"). The builder caught it.
- My wording for B5 and B7 named supersede as the only thing that clears
  the flag. A retract clears it too (`read/flags.rs:278-280`).
- Addendum 3 read B5's and B7's absence as possibly unpushed commits. The
  builder held them on purpose.
- Addendum 3 asked which commit the CI run passed on. The owner names
  9aee8a1.

### Punch list (the pre-acceptance branch's guide audit)

Items 1 to 6 of Addendum 2's list and items 7 and 8 of Addendum 3's, as
ruled. Seen this pass outside the graded clauses, not graded:

9. `tm claim add`, `supersede`, and `update-text` print "tm status will
   flag the citing claims" (`commands/claim.rs:69`). That line is false in
   B1b's case and in B10's. Fixing it is a code change. Until it is made,
   the "say so" in B1's sentence points at a line that lacks both
   qualifiers.
10. `getting-started.md:368-369` gives two reasons a version is not kept:
    no claim cites it yet, or only its fingerprint was kept.
    `claims.md:162-166` adds two more: a directory version (B9), and a
    version whose claim was added while the file differed or was missing
    (B4).
11. The clearing action for `possibly changed (unconfirmed)` is "`tm
    status --refresh --hash`, or the next `tm run`" (design `:521`;
    `tm-claims/src/flags.rs:96`). B7 says `tm status --hash`. Both record
    the version. The unconfirmed entry has no fingerprint, so `--hash`
    alone hashes it (`ops/status.rs:111`), while `--refresh` re-hashes
    every registered file as well. Pick one, or say why they differ.
12. `getting-started.md:374-375` sets the flag's name in plain text inside
    a parenthesis, so the name's own parenthesis nests inside it. Write it
    in code, `possibly changed (unconfirmed)`, as the paragraph does for
    `evidence moved` (`:377`).

### Builder prompt

```
Addendum 4 to the p8-keep re-audit (reviews/2026-12-16-p8-keep-reaudit.md,
"## Addendum 4"). B7 (with B5's getting-started half) and B9 landed as
ruled and are closed; every clause is true. B1b, B5's claims.md
sentence, and B5's runbook row are not on the branch: no commit after
010d6fe touches docs/design/runbook-to-p1.md, and claims.md:178-183 is
unchanged in words. If you made those commits, push them; otherwise
make them now. One new finding, B10, is in the sentence B1b rewrites;
the owner rules on it before you start. The wording below is the
reviewer's; the owner may change it. Docs only: no code, test,
toulmin_v1_design.md, docs/spec/, or conformance change; the runbook
row is the one docs/design/ change. One commit per item (B10 lands
with B1b, in the same sentence).

B1b + B10  docs/user/claims.md:178-181. The sentence from "When the
    file differs" to "`tm claim check` does not." becomes:
    "When the file differs from the cited version, the `evidence moved`
    flag follows the next `tm status` scan, not the operation that
    found the difference, unless that scan labels the new version
    `metadata only` (the same table by key, as after re-sorting a kept
    table in place, or a `.gz` or `.bgz` whose decompressed content is
    unchanged), which raises no flag; above `hashing.inline_threshold`
    that scan is `tm status --hash`, since plain `tm status` lists the
    file as `possibly changed (unconfirmed)` and records no version;
    `tm claim add`, `supersede`, and `update-text` say so on standard
    error, and `tm claim check` does not."
    Sources: needs_rehash.rs:77-80; ops/status.rs:158-184, :241-244;
    read/flags.rs:243-245, :289-302; version.rs:265-274; the unit test
    a_metadata_only_version_is_the_version_it_equals (read/flags.rs:444).
    If the owner overrules B10, drop "unless that scan labels ... which
    raises no flag".
    Decisions: a new entry, "## 2026-12-18 P8 (p8-keep) re-audit
    addendum 4: the flag follows tm status --hash above the inline
    threshold, and a metadata-only version raises no flag (B1b, B10)",
    a line per item.

B5  docs/user/claims.md:182-183, "Restoring the bytes, or superseding
    the claim with one citing the new version, clears the flag.",
    becomes:
    "The scan records the changed file as a new version (above the
    threshold, `tm status --hash` does), so the flag says a newer
    version exists: superseding the claim with one citing the new
    version clears it, as does retracting the claim; restoring the
    bytes does not, though with the bytes back `tm claim check` runs
    the assertion again."
    Runbook section 6, a row after :169 (owner ruling: settled before
    the gate A acceptance sign-off):
      Finding: 5.6's clearing column for `evidence moved` (design :529)
      and the flag table's next (tm-claims/src/flags.rs:107) offer
      "restoring the bytes", which does not clear the reason a gate A
      edit raises: the next scan records the edit as a new version
      (for a file above `hashing.inline_threshold`, the next
      `tm status --hash`; plain `tm status` records none), so the flag
      says a newer version exists, and a restored file is one more
      version (ops/status.rs, hand_edit; read/flags.rs, stands_for).
      The guides state the code (re-audit addendum 2, B5, 2026-12-18).
      Surfaces at: Gate A acceptance, before the sign-off (owner
      ruling, 2026-12-18).
      Fix when it does: the owner rules whether restoring the bytes
      clears the flag. If it does, the flag's computation changes, and
      the guides' B5 sentences with it; if not, 5.6's column and the
      flag table's next drop "restoring the bytes" for that reason.
    Decisions: a B5 line under the entry at decisions.md:2831, saying
    the claims guide and the runbook row now state the code (B7's line
    covers the getting-started half) and differ from 5.6's column until
    the owner rules.

Punch list: Addendum 2's items 1 to 6, Addendum 3's 7 and 8, and
Addendum 4's 9 to 12 go to the pre-acceptance branch, with its guide
audit.

Report: the diff of each item; confirm that
git diff --name-only 010d6fe..HEAD lists only docs/user/claims.md,
docs/user/getting-started.md, docs/decisions.md, and
docs/design/runbook-to-p1.md; and name the commit the CI run passed on
(this request left that hash blank again).
```

## Addendum 5

Reviewer session, 2026-12-18, at d93db67 (HEAD; the working tree was clean
before this addendum). A confirmation pass of the commits after Addendum
4's commit, `git log --reverse f35db75..HEAD`, each as a full diff. The
request gave that hash as the placeholder "[PASTE THE ADDENDUM 4 COMMIT'S
HASH FROM STEP 1]"; f35db75 is the one commit whose diff adds "## Addendum
4" (`git log -S`) [Certain]. There are two: f433381 (B1b and B10) and
d93db67 (B5 and its runbook row). Graded clause by clause: the B1b + B10
sentence (`claims.md:178-187`), the B5 sentence (`:187-192`), and runbook
section 6's new row (`runbook-to-p1.md:170`). Read, not graded: the three
decisions lines (`decisions.md:2839`, `:2847`, `:2849`). To test them:
`tm-fsfacts`' `needs_rehash.rs` (`decide`); `ops/status.rs` (`look`,
`hand_edit`, `status`); `tm-files`' `version.rs` (`Candidate::of_file`,
`same_table_by_key`, `equivalence`, `Version::next`); `read/flags.rs`
(`stat_cache_flags`, `equals_previous`, `stands_for`, `evidence_moved`);
`ops/claim_check.rs` (`locate`, `check`); the CLI's `commands/claim.rs`
(`warn_disk_differs`, `run`) and `commands/status.rs`; `tm-claims`'
`claim.rs` (`is_final`) and flag table; every writer of the stat cache and
every caller of `Version::next` (`ops/file_hash.rs`,
`ops/file_register.rs`, `ops/file_attrs.rs`' `rename`, `audit.rs`);
`ops/mod.rs` (`citable`); `settings.rs`; and the design's rows `:529` and
`:652` and item 45 (`:1539`). No other sentence was graded; what I saw
beside them is on the punch list, by the rule.

Per the request I ran no test suite and no build. **The owner reports that
CI passed on dc81ca8 for the previous round, that spec-drift and every CI
job passed on a commit this request does not name (its hash was again left
as the placeholder "[PASTE THE HEAD HASH]"), and that the workspace tests,
the error-code diff, clippy, fmt, the Python checks, and the differential
run passed on 814f9c1, after which no file outside the docs and the review
changed. Recorded as reported, not observed. This round's CI report is
tied to no commit until the owner names one.** The last part holds: since
814f9c1 the changed files are `docs/decisions.md`,
`docs/design/runbook-to-p1.md`, `docs/user/claims.md`,
`docs/user/getting-started.md`, and this review, and since dc81ca8 the
same less `getting-started.md` (`git diff --name-only`) [Certain]. No CI
job reads the three files this round changed: spec-drift reads the design,
`docs/spec/`, and `docs/errors.md` (`spec-drift.sh:2-5`, `:27`), `ci.yml`
names `docs/decisions.md` in a comment only (`:134`), and `smoke.sh` names
the getting-started guide in a comment (`:6`) [likely, read; not run].

### The rulings

The owner's, as the request gives them. B1b + B10: the reviewer's wording.
B5: the reviewer's wording with one change, "Once the scan has recorded
the changed file as a new version that is not `metadata only` (above the
threshold, `tm status --hash` does), the flag says a newer version exists:
...", since the reviewer's version said every recorded new version raises
the flag, which is false for a `metadata only` one. The runbook row: the
reviewer's text. Convergence rule: if either sentence still has a false
clause, the fix is to delete that sentence and send the topic to the guide
audit; there is no further wording round on this branch. This pass reads
the two sentences and the row clause by clause; a false clause in one of
them, or a change the rulings do not explain, blocks; anything else is a
punch-list item for the guide audit.

The builder deleted neither sentence: both stand (`claims.md:178-187`,
`:187-192`), and the decisions lines report the ruled wordings, not a
deletion (`decisions.md:2847`, `:2849`, `:2839`) [Certain].

### Verdict

**Not yet. One clause blocks, in the runbook row (B11).** The row says
"the next scan records the edit as a new version (...), so the flag says a
newer version exists". That is the clause the owner ruled false in my B5
wording: a version the scan labels `metadata only` raises no flag. The row
is my text from Addendum 4, landed as ruled.

B1b + B10 and B5 are closed: both sentences are the ruled wordings word
for word, and every clause of each is true. Every other clause of the row
is true. Nothing changed that the rulings do not explain, and every
boundary holds.

If the owner reads the row's frame, "the reason a gate A edit raises", as
confining it to edits that raise the flag, the clause is true, B11 closes,
and the verdict is merge. I do not read it that way. The clause after the
colon is stated of "the edit" with no condition. It is the construction
the owner's B5 change replaced with a condition. And the row now
contradicts the guides it says state the code (`claims.md:180-183`;
`getting-started.md:327-328`, `:378-381`).

**B11.** `runbook-to-p1.md:170`, first cell: "which does not clear the
reason a gate A edit raises: the next scan records the edit as a new
version (for a file above `hashing.inline_threshold`, the next `tm status
--hash`; plain `tm status` records none), so the flag says a newer version
exists, and a restored file is one more version". For a kept table
re-sorted in place, or a `.gz` or `.bgz` whose decompressed content is
unchanged, the scan records the edit as a new version labelled
`metadata_only` (`ops/status.rs:158-193`; `version.rs:265-274`,
`:311-314`). `stands_for` takes that version as the cited one
(`read/flags.rs:243-245`, `:261-262`), the stat cache holds its
fingerprint (`ops/status.rs:249-255`), and neither arm of `evidence_moved`
fires (`read/flags.rs:289-313`). The unit test
`a_metadata_only_version_is_the_version_it_equals` (`:444`) asserts it
[Certain, read; not run]. The fix (builder prompt below; mine, built from
the owner's B5 words) puts the row's clause under the B5 condition. Under
the convergence rule's delete instead, the explanation after the colon
goes and the sources stay.

### The items

| Item | Status | Evidence |
| --- | --- | --- |
| B1b + B10 | Closed as ruled | `claims.md:178-187` is Addendum 4's wording verbatim (compared with whitespace normalized); f433381; every clause true (below); decisions `:2845-2849` |
| B5 | Closed as ruled | `claims.md:187-192` is Addendum 4's wording with the owner's change, verbatim; d93db67; every clause true (below); decisions `:2839`, under the entry at `:2831` as asked |
| Runbook row | Open: B11 | `runbook-to-p1.md:170` is Addendum 4's text verbatim (d93db67); "so the flag says a newer version exists" is false for a `metadata only` edit (above) |

### B1b + B10, clause by clause

Each clause was read and traced through the code; none was run. "The next
`tm status` scan" is read as the sentence's "When" sets it: the next scan
after the file came to differ.

- "When the file differs from the cited version, the `evidence moved` flag
  follows the next `tm status` scan": at or below the threshold a stat
  change is `HashNow` (`needs_rehash.rs:70-82`), `hand_edit` writes the
  next version against the latest one (`ops/status.rs:146-193`), and
  `stands_for` stops at it, so every live claim citing the earlier version
  carries "newer version exists" (`read/flags.rs:257-266`, `:289-297`).
  True. A claim may cite an older version (`ops/mod.rs:1071-1086`; B2):
  the flag then followed the scan that recorded the later version, or no
  flag follows if each later version is `metadata only`, which is the
  exception below.
- "not the operation that found the difference": the four operations hash
  the disk in `locate` (`claim_check.rs:69-74`) and write neither a
  version nor the stat cache. The stat cache's writers are `tm status`,
  `tm file register`, `tm file hash`, `tm audit` (only for a file equal to
  its latest version, `audit.rs:534-543`), and `tm file rename`, which
  moves a row (`file_attrs.rs:436-445`). `Version::next`'s callers are
  `ops/status.rs`, `ops/file_register.rs`, and `ops/file_hash.rs`. No
  `ops/claim_*.rs` file calls either (grep). True. `tm file hash --again`
  records an edit too; that is item 13, not this clause, whose operations
  are the four the sentence names.
- "unless that scan labels the new version `metadata only` (the same table
  by key, as after re-sorting a kept table in place,": `hand_edit` parses
  the previous version's kept bytes and the file under the spec on the
  chain (`ops/status.rs:158-184`). Re-sorted rows are the same rows by key
  (`version.rs:223-248`), so the equivalence is `SameTableByKey`
  (`:265-269`) and the label `metadata_only` (`:311-314`). True.
- "or a `.gz` or `.bgz` whose decompressed content is unchanged)": every
  candidate with such a name carries its decompressed fingerprint
  (`version.rs:105-111`, `:187-193`), and equal ones are
  `SameDecompressed` (`:270-274`), labelled `metadata_only`. True.
- "which raises no flag": as in B11 above (`read/flags.rs:243-245`,
  `:261-262`, `:289-313`; `ops/status.rs:249-255`; the unit test at
  `read/flags.rs:444`). `carried_forward`, the other label `stands_for`
  treats as equal, is never written in gate A: `Version::next` has no arm
  for it (`version.rs:311-316`). True.
- "above `hashing.inline_threshold` that scan is `tm status --hash`":
  `--hash` is the `Run` context (`ops/status.rs:206`), where the
  `Unconfirmed` arm does not apply (`needs_rehash.rs:77-82`), so the file
  is hashed and versioned. That holds after a plain scan too, whose entry
  has no fingerprint (`ops/status.rs:111`). True.
- "since plain `tm status` lists the file as `possibly changed
  (unconfirmed)` and records no version": the `Scan` context gives
  `Unconfirmed` above the threshold, strictly larger
  (`needs_rehash.rs:77-80`; 64 MiB by default, `settings.rs:73-79`). The
  scan records no version and writes the entry with no fingerprint
  (`ops/status.rs:241-244`), the CLI prints "possibly changed
  (unconfirmed): <path>" (`commands/status.rs:41-43`), and the flag is
  listed (`read/flags.rs:225-233`). True.
- "`tm claim add`, `supersede`, and `update-text` say so on standard
  error": `warn_disk_differs` prints "<version>: the file on disk differs
  from the pinned version; tm status will flag the citing claims"
  (`commands/claim.rs:66-72`) for add and supersede through
  `add_confirming` (`:107`, `:164-171`) and for update-text (`:256`), for
  each cited version on disk whose fingerprint differs
  (`claim_check.rs:449-453`). True; the line lacks both qualifiers (item
  9, widened by item 14).
- "and `tm claim check` does not": the `Check` arm prints no such line
  (`commands/claim.rs:203-214`). True.

The decisions lines (`:2847`, `:2849`) were read, not graded. The default
they name, 64 MiB, is the code's (`settings.rs:76`). The guide lines they
cite are in sections 7 and 8 (`getting-started.md:327-328`, `:378-381`).

### B5, clause by clause

- "Once the scan has recorded the changed file as a new version that is
  not `metadata only`": a gate A version after the first is
  `metadata_only` or `content_changed` (`version.rs:311-316`), so this is
  a `content_changed` version written by `hand_edit`
  (`ops/status.rs:185-193`). A condition; nothing to grade.
- "(above the threshold, `tm status --hash` does)": as in B1b. True.
- "the flag says a newer version exists": `stands_for` stops at the first
  later version not labelled equal (`read/flags.rs:257-266`), and every
  live claim citing the earlier version gets "newer version exists: <file>
  is at <version>" (`:289-297`). True.
- "superseding the claim with one citing the new version clears it": a
  superseded claim is final (`claim.rs:98-100`), and `evidence_moved`
  skips a final claim (`read/flags.rs:278-280`). The replacement cites the
  latest version, which has no newer one and whose fingerprint the stat
  cache holds (`ops/status.rs:249-255`), so neither arm fires. True.
- "as does retracting the claim": a retracted claim is final too
  (`claim.rs:98-100`). True.
- "restoring the bytes does not": the edit's version stays in the list,
  and `stands_for` still stops at it (`read/flags.rs:257-266`), before the
  next scan and after it. That scan compares the restored file with the
  latest version, the edit's, and records one more
  (`ops/status.rs:154-157`, `:187-193`). True.
- "though with the bytes back `tm claim check` runs the assertion again":
  `locate` hashes the disk at check time, and on a match with the cited
  fingerprint the Checker reads the file on disk (`claim_check.rs:69-74`,
  `:82-83`). True.

The decisions line (`:2839`) was read, not graded. Its first clause, "the
scan records the edit as a new version (`hand_edit`), whose reason on the
flag is "newer version exists"", carries B11's generality. The builder
prompt asks B11's line to say so.

### The runbook row, clause by clause

- "5.6's clearing column for `evidence moved` (design :529) ... offer
  "restoring the bytes"": design `:529`'s last cell is "`tm claim accept`,
  a rerun, or restoring the bytes". True.
- "and the flag table's next (tm-claims/src/flags.rs:107)": the same three
  (`flags.rs:107`). True.
- "which does not clear the reason a gate A edit raises": the reason is
  "newer version exists", which a restore leaves (B5 above). True.
- "the next scan records the edit as a new version (for a file above
  `hashing.inline_threshold`, the next `tm status --hash`; plain `tm
  status` records none)": as in B1b, of an edit the scan sees. True.
- "so the flag says a newer version exists": **false** for an edit the
  scan labels `metadata only` (B11).
- "and a restored file is one more version (ops/status.rs, hand_edit;
  read/flags.rs, stands_for)": as in B5's "restoring the bytes does not".
  True.
- "The guides state the code (re-audit addendum 2, B5, 2026-12-18).":
  `claims.md:187-192` and `getting-started.md:381-383`; Addendum 2, dated
  2026-12-18, raised B5. True.
- Surfaces at, "Gate A acceptance, before the sign-off (owner ruling,
  2026-12-18).": the ruling Addendum 3 records (`:1047-1049`). True.
- Fix when it does: a plan. "The guides' B5 sentences" are the two named
  above. Nothing false.

### Files, order, boundaries

Three files changed (`git diff --name-only f35db75..HEAD`), all on the
allowed list:

- `docs/user/claims.md`: B1b + B10 (f433381) and B5 (d93db67).
- `docs/decisions.md`: the addendum 4 entry with B1b's and B10's lines
  (`:2845-2849`; f433381), and B5's line under the entry at `:2831`
  (`:2839`; d93db67).
- `docs/design/runbook-to-p1.md`: B5's row (`:170`; d93db67).

This review is untouched since f35db75. No code, test,
`toulmin_v1_design.md`, `docs/spec/`, or conformance file changed: `git
diff --name-only f35db75..HEAD` is empty for `crates/`, `tests/`,
`conformance/`, `docs/spec/`, `docs/design/toulmin_v1_design.md`,
`docs/errors.md`, `scripts/`, `app/`, `reference/`, `fixtures/`, `dev/`,
`.github/`, `Cargo.toml`, `Cargo.lock`, `deny.toml`,
`rust-toolchain.toml`, and `clippy.toml` [Certain]. There is one commit
per item, with B10 in B1b's commit as asked, and each message names its
items. `git diff --check f35db75..HEAD` is clean. `claims.md:178-192`
holds two lines of 74 characters (`:185`, `:190`), the same width as three
earlier prose lines (`:42`, `:149`, `:158`). This clone's `origin/p8-keep`
is d93db67.

### Corrections to Addendum 4

- My B5 wording said the scan's new version makes the flag say a newer
  version exists, which is false for a `metadata only` one. The owner
  caught it and ruled the condition. My runbook row says the same thing,
  and the owner's ruling took the row as written (B11).

### Punch list (the pre-acceptance branch's guide audit)

Items 1 to 6 of Addendum 2's list, 7 and 8 of Addendum 3's, and 9 to 12 of
Addendum 4's, as ruled. Seen this pass outside the graded clauses, not
graded:

13. `tm file hash F --again` records an edit as a new version at any size
    (`file_hash.rs:67-73`; `main.rs:208-216`; design `:652`), so the flag
    follows it with no `tm status`. The guides name only `tm status` and
    `tm status --hash`. It passes no tables to `equivalence`
    (`file_hash.rs:63-66`), so it labels a re-sorted kept table
    `content_changed` and flags the citing claims, where `tm status`
    labels the same edit `metadata only` (`ops/status.rs:158-193`). Item
    45 states the three equivalences for every next version, the second
    decided while the previous version's bytes are available (design
    `:1539`); 5.6 names only `tm status` as deciding it (`:529`). Decide
    which governs, then say it in the guides, and in the code if item 45
    governs.
14. Item 9's line is printed, and no flag follows, in a third case: the
    cited version's file holds a later version already recorded as
    `metadata only` (a claim citing `F1@v1`, given `tm claim update-text`
    after a re-sort was recorded as `F1@v2`). `locate` compares the disk
    with `F1@v1`'s fingerprint alone (`claim_check.rs:72-74`), so
    `disk_differs` lists it (`:449-453`). But `stands_for` takes `F1@v2`
    as `F1@v1` (`read/flags.rs:257-266`), so no scan flags the claim. The
    guide sentence holds: the flag would have followed the scan after the
    re-sort, and that scan labelled the version `metadata only`.
15. `evidence moved`'s disk-differs arm (`read/flags.rs:299-313`) has no
    gate A path I found [likely, read; not run]. Every fingerprint the
    stat cache is given is the file's latest version's
    (`ops/status.rs:233-262`, `file_hash.rs:77-115`,
    `file_register.rs:182-193`, `audit.rs:534-543`; a rename moves a row,
    `file_attrs.rs:436-445`). With no newer version, the latest is in
    `stands_for`'s list. "Upstream changed" is gate C's. So in gate A the
    flag's one reason is "newer version exists", and 5.6's "restoring the
    bytes" fits only the disk-differs reason. That bears on the owner's
    ruling at the sign-off (`runbook-to-p1.md:170`).
16. Runbook section 6's new row ends each cell with a period and starts
    its third cell with a lowercase "the". The section's other rows do
    neither. My text, landed as ruled.

### Builder prompt

```
Addendum 5 to the p8-keep re-audit (reviews/2026-12-16-p8-keep-reaudit.md,
"## Addendum 5"). B1b + B10 (f433381) and B5 (d93db67) landed as ruled
and are closed; every clause of both claims.md sentences is true. The
runbook row landed as ruled, and one clause of it is false (B11): it is
the reviewer's text from Addendum 4. The owner rules on B11 before you
start: the fix below (the reviewer's, built from the owner's B5 words),
the convergence rule's delete, or the row stands as written. Docs only:
no code, test, toulmin_v1_design.md, docs/spec/, or conformance change.
One commit, named for B11.

B11  docs/design/runbook-to-p1.md:170, first cell. Replace
    "the next scan records the edit as a new version (for a file above
    `hashing.inline_threshold`, the next `tm status --hash`; plain
    `tm status` records none), so the flag says a newer version exists,
    and a restored file is one more version"
    with
    "once the next scan has recorded the edit as a new version that is
    not `metadata only` (for a file above `hashing.inline_threshold`,
    the next `tm status --hash`; plain `tm status` records none), the
    flag says a newer version exists, and a restored file is one more
    version"
    Nothing else in the row changes. Why: a version the scan labels
    `metadata only` (a kept table re-sorted in place, or a .gz or .bgz
    whose decompressed content is unchanged) raises no flag
    (ops/status.rs, hand_edit; read/flags.rs, stands_for; the unit test
    a_metadata_only_version_is_the_version_it_equals), the owner's
    correction to the claims guide's B5 sentence.
    If the owner rules the convergence delete instead: remove from
    ": the next scan records" through "one more version", so the cell
    reads "..., which does not clear the reason a gate A edit raises
    (ops/status.rs, hand_edit; read/flags.rs, stands_for). The guides
    state the code (...)".
    Decisions: a new entry, "## 2026-12-18 P8 (p8-keep) re-audit
    addendum 5: the runbook row takes the B5 condition (B11)", one
    line. It says the row said every recorded edit makes the flag say a
    newer version exists, while a metadata-only version raises no flag
    (B10). So the row takes the condition the owner ruled for the claims
    guide's B5 sentence. B5's line at decisions.md:2839 ("the scan
    records the edit as a new version") reads with the same condition.

Punch list: Addendum 2's items 1 to 6, Addendum 3's 7 and 8, Addendum
4's 9 to 12, and Addendum 5's 13 to 16 go to the pre-acceptance branch,
with its guide audit.

Report: the diff; confirm that git diff --name-only d93db67..HEAD lists
only docs/design/runbook-to-p1.md and docs/decisions.md; and name the
commit this round's CI run passed on (the request for Addendum 5 left
"[PASTE THE HEAD HASH]" blank again).
```

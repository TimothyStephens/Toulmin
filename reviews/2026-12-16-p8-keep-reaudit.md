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

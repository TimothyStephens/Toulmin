# Everything outstanding, in order

Date: 2026-11-10. Written against `toulmin_v1_design.md` at 1,604 lines (the file sent after the twelve decisions). Sections 0, 6, and 7 are things only you can do; sections 1 to 5 are one patch I write once you answer; section 8 starts the build.

---

## 0. Merge the design fork

The repository copy is behind by three sets of changes it has never seen: the agentbox reconciliation, the P0 outcomes, and the twelve decisions. Patches will not apply cleanly, so this is a replace-and-verify.

```bash
cd ~/repos/toulmin
git checkout main && git pull
git ls-files | grep -i toulmin_v1_design     # confirm the path, call it $D
cp "$D" /tmp/repo-design-before.md
diff -u /tmp/repo-design-before.md ~/Downloads/toulmin_v1_design.md > /tmp/fork.diff
less /tmp/fork.diff
```

Read every `-` line in `/tmp/fork.diff` that is not immediately followed by a `+` line saying the same thing differently. Your builder's three edits from 1b2ec63 (the D24 pointer, item 1's duckdb features, item 5's toolchain note) will appear that way, because I wrote equivalents independently. If a `-` line carries anything I do not have, stop and send me the hunk. Otherwise:

```bash
cp ~/Downloads/toulmin_v1_design.md "$D"
git add "$D" && git commit -m "design: agentbox reconciliation, P0 outcomes, twelve P1 decisions

Supersedes the three design edits in 1b2ec63 with equivalent wording.
Adds the agentbox interface reconciliation (2026-11-10), the P0
portability and determinism outcomes with the glibc 2.17 libm
measurement, and the twelve decisions in decisions-p1.md.

Co-Authored-By: Claude Opus 5 <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01WRpgBkRRnParJ8VhF4vNq1"
git rev-parse --short HEAD
```

Also commit, on the same branch or a docs branch: `decisions-p1.md` under `docs/design/`, and the glibc 2.17 libm result appended to `docs/decisions/musl-spike.md` under a "glibc 2.17 libm check" heading, with the note that nothing builds or runs the fallback until the CI job switches on at P8.

Send me the short hash. Everything after this works from the repo.

---

## 1. Where `claim_keys` comes from, and what `E6003` means

**The hole.** Section 1.1 says a quantitative claim's grounds are the cells its steps produce, mapped back to input keys. `claims.citing_rows` reads `claim_keys(ref, version, key_tuple)`. Nothing populates that table. `claim.checked` stores `key_map_hash`, a digest, not the tuples. Separately, section 9 makes an absent cited key a refusal of `claim.add` (`E6003`) while 7.3 records it as verdict `fails`; an implementer must pick one.

**Recommendation, four parts.**

- `claim.checked` gains `key_map`: the list of key tuples in final-row order, the same list `key_map_hash` digests. The Claims fold populates `claim_keys` from the newest verdict for each ref and version. The author's citations are stored exactly as given and are never rewritten, because a citation is what the author claimed and the key map is what the check found; they diverge legitimately when a new version arrives.
- A new setting `claims.max_final_rows`, default 10,000, gate A. A claim whose final rows exceed it is refused at add time with `E6006`. Rationale: the key map is stored in a hashed event and shown on the claim page; a claim nobody can review is not evidence, and without a cap one claim can put a megabyte in the chain.
- `E6003` is narrowed: it fires only when a `cells` citation names a key absent from the pinned version **at add time**, which is a typo in the command. 7.3 governs everything after that, including re-checks against a new version where the key has gone: verdict `fails`, not a refusal.
- `steps` may be `null` on a claim that carries an assertion. The final table is then the cited rows named by the `cells` citation, in key order. This is what the fixture's claim 10 needs and it makes a single-cell `value` assertion work without a pipeline.

**Changes.** 11.16 `claim.checked`; 11.17 fold list and item 70; section 9 `claim.add` row; 7.3's note; 11.19 new setting; item 20 new code; 11.8's `steps` optionality; item 65.

**Answer needed only on the cap.** 10,000 with a refusal, a different number, or no cap at all.

---

## 2. How a span reaches the `spans` table

**The hole.** `spans` is fold-written from `report.registered.spans`, but a report is registered before its claims exist, so a span added afterwards never reaches the table. `reports.spans`, the drift check, and the two span flags then have no source, and the system runs without ever flagging anything.

**Recommendation.** Make spans scan-derived rather than event-derived, exactly like the stat cache. A registered report's spans are disk state in a git working tree that Toulmin does not control, so trying to track every edit through the chain is the wrong shape.

- `report.registered` carries `{"report","path"}` only; the `spans` key goes.
- `tm report check` and `tm status` rescan every registered report from the working tree and rewrite the `spans` table, which moves out of the fold's ownership and joins `stat_cache` as a table excluded from rebuild drops.
- `points at a retracted claim` and `points at a superseded claim` move from the fold-written list to the scan-derived list in item 66, because they depend on a scanned span and a chain state together.
- Drift compares `claim_revisions.sentence` with the scanned span text, normalized per 11.22.

**Changes.** 11.16 `report.registered`; 11.17 `spans` ownership and the drop rule; item 66; item 70 (drops `spans`); item 74 `report_check.rs` and `status.rs`; item 78 `reports.rs`; CUJ 6's wording.

**No answer needed** unless you want the event-based alternative, which costs a new event type written by three operations.

---

## 3. Who writes `expected.json`

**The hole.** Item 59 says the Rust example binary writes `expected.json`; item 87 says the Rust Checker never writes it. If the Rust side produces the expected values, the Python checker is being compared against Rust rather than against the spec, and D21 buys nothing.

**Recommendation.**

- `expected.json` for all 60 conformance cases is written by a third agent session that reads `docs/spec/checker.md` and the case inputs only, and is signed off by you at the existing P4 checkpoint. Neither implementation is consulted or exists yet when it runs.
- Item 59's example binary writes `observed.json`, never `expected.json`. Same for `refcheck.py`.
- A difference between the two implementations is recorded in `docs/decisions/checker-diffs.md` and ruled against `checker.md`; whichever implementation disagrees with the spec is fixed, and the spec is amended only through that record.

That makes three independent readings of the spec: the cases, the Rust, the Python. It is the only arrangement in which a conformance failure tells you something.

**Changes.** Items 59, 87, 92; the P4 and P5 checkpoints; `docs/decisions/checker-diffs.md` and `checker-spec-review.md` added to item 93's file list.

**Answer needed.** Whether the cases come from a third session or from you directly. A third session is more independent; you are faster and already know the answers.

---

## 4. What the "gate A code list" is

**The hole.** The Verification Plan's error-codes test diffs observed codes against "the gate A code list". Item 20 defines the catalog as every code in sections 9 and 11, which includes gate B, C, and D codes that gate A can never produce, so the test fails forever or cannot be written.

**Recommendation.** Each catalog entry carries a `gate` field (`A`, `B`, `C`, `D`) in `tm-formats/src/errors.rs`. The error-codes test filters to `gate == A`. `build.rs` prints the gate as a column in `docs/errors.md`, so the catalog is self-describing and a code moving gates is one edit in one place.

**Changes.** Item 20; item 25; 11.12; the Verification Plan's Error codes row.

**No answer needed.**

---

## 5. Where the stat cache lives

**The hole.** 3.4 says "a node-local file beside the index"; 11.17 says a table inside the index database. Item 77 follows 11.17. Two implementers, two layouts, and `--since LAST` silently reads the wrong one.

**Recommendation.** The table inside the index database, as 11.17 has it: one file to locate, one integrity check, one thing `tm doctor` tests for locality, and the "excluded from rebuild drops" rule is already written. Fix 3.4's wording to match.

**Changes.** 3.4 one sentence.

**No answer needed.**

---

## 6. Let the build find these

Recorded so they are not lost, with where each surfaces. Do not fix them now.

| Finding | Surfaces at | Fix when it does |
| --- | --- | --- |
| `tm-record/src/scan.rs` resolves by event ID "via the index", inverting the crate graph | P2, `cargo build -p tm-record` | The Core looks up `(segment, offset)` in `events` and calls a Record read-by-position; the Record owns only the linear fallback |
| `view_export.rs` is in item 74 (P7) but needs item 79's templates (P8) | P7, `cargo test -p tm-core` | Move `view_export.rs` to P8, or stub it in P7. **Done** (P7, 2026-11-27): moved to item 79 (P8); item 74 no longer lists it |
| Item 5a (the 8 MiB stack rule) is a rule about a P8 file placed in P0 | Reading the phase table | Move the sentence into item 83. **Done** (P8, 2026-12-03): item 83 opens with the rule and item 5a points at it (4bd86ae) |
| `bench-index.sh` has no entry point in P7 | P7 checkpoint | Point it at `examples/gen-chain.rs` plus a small runner. **Done** (P7, 2026-11-27): `bench-index.sh` builds `tm-record`'s `gen-chain` example and `tm-core`'s `index-rebuild` example (items 8 and 76) |
| `verdict_data_changed` is in `conformance/record/tamper/` but `tm-record` cannot detect it | P2 checkpoint | Move that case to item 82's `audit_tampering.rs` only |
| `claim_events` is claimed by both the Core (11.17) and the Claims fold (item 70) | P6 or P7, duplicate rows | Give it to the Claims fold; remove it from the Core's list in 11.17 |
| Section 12 lacks `table describe` and `table preview --steps`, which item 83 has | P8, the G9 parity test | Add both verbs to section 12. **Done** (P8, 2026-12-03): section 12's `tm table` row names both; `tm report` gains `list` for `reports.list`, which the index page calls and no verb served (240037d; docs/decisions.md) |
| `--cited-keys` is in 11.23 but not item 83, and its file format is undefined | P8, writing `claim add` | Define it or drop it; the repeated `#col=value` form covers the common case. **Done** (P8, 2026-12-03): dropped; a further tuple repeats `--cited` (d06d103) |
| Item 66 calls several labels "flags" and stores them in `flags` | P6, writing the fold | Split the list by kind as 5.6 has it |
| 11.18.4's `{col}`, `{as}`, `{left_col}`, `{right_col}` have no backtick rule | P4, writing `describe.rs` | Same rule as `{expr}`: as written, backticks only where the grammar requires |
| The gate A half of `action_file.rs` has no `tm-formats` item | P7, writing `apply.rs` (item 74 gives `apply.rs` to P7, not P8) | Add it to item 20's neighbourhood. **Done** (P7, 2026-11-28): item 19a, `tm-formats/src/action_file.rs`, called from `apply.rs`, which passes its code through. The Python cross-check and the `conformance/formats/` cases for the action file remain for P8. **Done** (P8, 2026-12-01): `conformance/formats/action_file/` (item 90) and `reference/formats/action_file.py` (item 88), run by `test_formats.py` and `tm-formats`' conformance test |
| `tm-data` block layout cannot hold a query called twice on one page | P8, the parity test | A list of `{query, params, result}`. **Done** (P8, 2026-12-01): 11.20 says a list of `{"query","params","result"}`, one entry per call in page order |
| Item 83's `claim add --report PATH` takes a path; bodies carry a `T<n>` report handle (P1 ruling, 2026-11-11) | P7, writing `claim_add.rs` | `report add` allocates `T<n>`; `claim add --report` accepts a path or a handle and resolves a path through `reports`. **Done** (P7, 2026-11-27): section 9's `claim.add` row, item 74, and item 83: a `T<n>` or a path resolved through `reports`, `E6201` when none matches |
| Verification Plan's Scenario row says eight tests; item 82 lists ten | P8, writing `tests/scenarios.rs` | Make the row say ten. **Done** (P8, 2026-12-03): the row says ten (d06d103) |
| Fuzz job is wired to `pull_request`; the Verification Plan says scheduled | P4, when `tm-checker` gives it targets | Move it to a schedule, or it adds ten minutes to every PR from P4 on |
| `conformance/checker/assertions/eval/<name>/observed.p1.json` holds outcomes the Rust side chose in P1 | P4, before the third session starts | That session writes `expected.json` from `checker.md` and `case.json` only and must not open `observed.p1.json`; put that line in its prompt |
| 11.10's `COLLATE BINARY` spelling was rejected by DuckDB's parser in a P2 test | P4, writing the translator | State the spelling DuckDB accepts, or state that no `COLLATE` clause is the binary default and 11.10 means that |
| tm-core's unit tests need an `OwnerCap` and the crate-private route of P3 decision 1 does not reach a crate that only calls the Core | P7, first test in tm-core | Decide whether tm-core tests get a test-only constructor behind a `cfg(test)` feature the CI grep ignores, or go through a tm-cli integration test. **Done** (owner ruling 1, P7, 2026-11-27): `tm-owner-cap` gains the `test-support` feature exposing `OwnerCap::for_tests()`, enabled only through `[dev-dependencies]`; `check-owner-cap.sh` fails if any crate enables it elsewhere; `new_for_cli` stays `tm-cli`'s (4.2 rule 4, item 43) |
| A dec column cannot hold values beyond DECIMAL(38, s), and one small value sets the whole column's scale | P8, writing docs/user/getting-started.md | Say that p-values, fold changes, and any column spanning many orders of magnitude belong in float64 columns, and dec is for exact quantities; use the fixture's padj column as the example. **Done** (P8, 2026-12-03): `docs/user/getting-started.md`'s column-type section and `docs/user/claims.md`'s numbers section state the limit (a `dec` cell at most 38 digits at the column's scale; computed values in decimal128, 34 digits, exponent up to 6144; computed `int`s bounded the same way) with the fixture's `padj` as the example and `float64` for p-values and other measurements that range across exponents |
| The decimal context (Emax 999999, Emin -999999) and positional writing let one derive store a value of a million digits; the underflow conformance case's expected.json is 2 MB | P7, before the first claim.checked is written | Decide whether to narrow the context (decimal128's 6143 would reopen rulings 35 and 36 and regenerate their cases) or cap a value's written length with an error code; after P7 writes a record, either change breaks stored events. **Done** (owner ruling 56, 2026-11-24): the context is IEEE 754-2008 decimal128, `Emax` 6144, `Emin` -6143, in 11.6, 11.18.1, and 11.18.2; no length cap |
| 5.6's `restored` label (item 66) has no 11.17 column: the Files fold's `file.restored` sets `retired = 0` and records nothing else | P7, writing `read/flags.rs` | Add a `files.restored` column that the Files fold sets, or read the label from the `file.restored` events. **Done** (P7, 2026-11-27): `files.restored` in 11.17, set by the Files fold (item 51) |
| 11.22 says a span's other attributes are stored as given, and that two spans with one ref are both recorded; `spans` has no attributes column, and its key `(report, ref, line)` cannot hold two spans with one ref on one line | P7, writing `report_check.rs` | Add an attributes column and a position column to the key, or say the attributes are dropped and one span per ref per line is kept. **Done** (P7, 2026-11-27): 11.17's `spans` gains `pos` in the key and an `attributes` column |
| Item 83's `claim add --ref REF` takes a ref from the author, while item 64 has the Core allocate the next `C<n>` | P7, writing `claim_add.rs` | Refuse a `--ref` other than the allocated one, or drop `--ref` and print the allocated ref. **Done** (P7, 2026-11-27): `--ref` is an expectation, refused with `E6201` when it is not the allocated ref, and optional (item 64, section 9, item 83) |
| The `claim.checked` body of a claim with no assertion (qualitative, or `steps` and `assertion` null): what `sql`, `steps`, `versions`, and the hashes hold when the Checker does not run | P7, writing `claim_add.rs` | State it in 11.16; `tm-claims`' `checked_event` takes the Checker's part from the caller and decides nothing. **Done** (P7, 2026-11-27): 11.16's `claim.checked` row states the body of a claim the Checker does not run |
| Item 64 has the Core confirm the index's highest `C<n>` against the chain's last `claim.added`, and says nothing of a mismatch | P7, writing `claim_add.rs` | Rebuild or catch the index up and retry, or refuse; `tm_claims::refs::allocate` returns the mismatch with both numbers. **Done** (P7, 2026-11-27): rebuild and retry once, then `E2103` naming both numbers (item 64) |
| Section 9's `draft.promote` row lists `claim.checked` before `claim.added`, while item 70 folds a `claim.checked` after its claim's `claim.added` (the fold raises `assertion fails` only on a claim whose row exists) | Gate B, writing `draft.promote` | List `claim.added` before `claim.checked` in the row and in the batch |
| `promoted, not reviewed` stays open on a retracted or superseded claim that was never reviewed (5.6's clearing action is "any review"), so `flags.list` and `tm status` would offer `tm claim review` for a withdrawn claim | P7, writing `read/flags.rs` | `read/flags.rs` hides it on final-state claims, or the Claims fold clears it on `claim.retracted` and `claim.superseded` as it clears `assertion fails`. **Done** (P7, 2026-11-27): the Claims fold clears it on retract and supersede (item 70, 5.6) |
| After a `group`, the key map holds `by` tuples (11.18.2 Key mapping), which `claim_keys` files under the `from` version beside row keys, so `claims.citing_rows` does not list a grouped claim for the rows its groups aggregate | P7, writing item 78's `claims.citing_rows` | Decide what `citing_rows` returns for a claim whose final table comes from a `group`. **Done** (P7, 2026-11-27): a grouped claim is left out of `citing_rows` (11.17, section 10) |
| `login_node.pattern` is checked as a non-empty string only (11.19; D24: item 1 has no regex crate, and nothing reads the setting before gate C), so a stored `settings.changed` may hold a value gate C's reader refuses | Gate C, writing the setting's reader | Add a regex crate to item 1 (D24: pinned exactly), validate the pattern in `settings.set` from then on, and decide the reader's answer to an invalid pattern already stored: refuse the command with `E7002` naming the setting and the fix (`tm settings set login_node.pattern ...`), or treat no node as a login node and warn once per command. Nothing rewrites the stored event |
| Item 70's "(the glossary's claim ID)" holds for owner claims only: a promoted agent claim's ID is its `claim.proposed`'s, while the fold sets `claims.id` to the main-chain `claim.added` ID | Gate B, design | Say which event's ID `claims.id` holds for a promoted claim |
| `reference/checker/refcheck.py:155` loads `expected.json` with plain `json.loads`, whose default `parse_int` is `int`, so a bare integer of more than 4,300 digits would raise `ValueError` at CPython's int-string limit; unreachable from a well-formed file, whose integers are canonical JSON (P7 review, second addendum, 2026-11-27) | P7 core | Load with `canonical_json`'s guarded `_parse_int`, or leave it and say why. **Done** (P7, 2026-11-27): owner ruling 2: loaded with `parse_int=_parse_int` |
| `reference/formats/canonical_json.py:152`, the `E1001` message f-string, formats an int unguarded, so a direct caller passing an int of more than 4,300 digits gets `ValueError` instead of `E1001`; unreachable through `loads`, whose `_parse_int` guards the limit (P7 review, second addendum, 2026-11-27) | P7 core | Omit the value from the message past the limit, or format it through a guarded helper. **Done** (P7, 2026-11-27): owner ruling 2: formatted through `_int_text`, the same rule as `typed_values.int_text` |
| The reference relies on the C `_decimal` module: the pure-Python `_pydecimal` fallback converts coefficients with `int()` and would crash at 6,145 digits, which ruling 56 puts in range (P7 review, second addendum, 2026-11-27) | P7 core | Decide whether to assert the C implementation at import (`import _decimal` must succeed) or to document the requirement. **Done** (P7, 2026-11-27): owner ruling 2: `typed_values` imports `_decimal` at start and exits with a message when it is absent |
| The index rebuild's per-event cost is unmeasured. CI's `bench-index` job (`ubuntu-24.04`) rebuilt the million-event chain in 27.35 s at f535ebc, run 46549957643; the owner's host VM at the same commit took 64.49 s, 2.4 times slower and over the 60 s budget, with the side-file connection already at `synchronous = OFF` and `journal_mode = MEMORY`, so the cost is not per-batch sync. Owner ruling (2026-12-01): the budget is measured by the CI job, as the design states; the host figure does not block P7 | P8, instrumenting the rebuild | `index-rebuild` prints the time of each phase (carrying `stat_cache` and `spans`, the record scan, the fold, the sync, the rename); `bench-index.sh` reuses a chain when `TM_BENCH_CHAIN` names a directory. Reduce the per-event cost only if CI's margin under the 60 s budget falls below 25 percent; it is 54 percent now. **Done** (P8, 2026-12-01): `index::rebuild` returns the phase times (`Phases`), `index-rebuild` prints them, `bench-index.sh` honours `TM_BENCH_CHAIN` (items 8 and 76); the per-event cost is not reduced |
| Item 83's `claim show REF`, `claim evidence REF`, and `claim citing-rows REF` carry no `--limit`, while section 10 gives `claims.show`, `claims.evidence`, and `claims.citing_rows` a `limit` parameter (default `view.rows_per_page`) and every claim page passes it as an explicit `params.limit` (11.20), so the CLI as drawn cannot reproduce a page's block exported under a non-default `view.rows_per_page` (p8-view re-audit N12, 2026-12-02) | P8 (p8-cli), writing item 83's `claim` verbs and the G9 parity test | `claim show REF [--limit N]`, `claim evidence REF [--limit N]`, `claim citing-rows REF [--limit N]`, default `view.rows_per_page`; the G9 parity test passes each `tm-data` entry's `params.limit` to the verb, so it can run with a non-default `view.rows_per_page`; item 83 is edited when the verbs are built. **Done** (P8, 2026-12-03): item 83's three verbs take `[--limit N]`, default `view.rows_per_page` (240037d); the parity test passes each entry's `limit` |
| `claims.citing_rows` decides `applies` ("grouped") from the claim's current revision's steps (`read/claims.rs`, `has_group` on the current revision, 2026-12-02 N8), which is safe only while `claim.add` and `claim.update_text` are the sole writers of revisions and neither changes steps, so the current revision's steps are the verdict's revision's steps (owner ruling, 2026-12-03) | Gate B, when a session may propose a revision with different steps (7.1: any session may revise an unpromoted ref) | The query reads the grouping from the verdict's own revision (`verdicts.revision`, the `claim_revisions` row it names) instead of the claim's current revision, so the key map it joins and the steps it judges belong to one revision. Documented only; the query is not changed now |
| Section 10's `files.bytes` (owner only) has no CLI verb and no page calls it: section 12 and item 83 name none, and the P8 CLI (2026-12-03) built none, since a verb no page or test calls has no caller to decide its spelling (owner ruling 3, 2026-12-03) | Gate B, when a caller appears (a viewer download, a session reading a cited version's bytes, or a script) | Decide its verb (`tm file bytes HANDLE`, or a `--bytes` on `file show`) from what the caller needs, or remove the query from section 10 if none appears |
| The parse cache is trusted as the pinned table on every path that produces or shows a verdict (`claim.add`, `claim.check`, `claim.update_text`, `claim.supersede`, the 7.3 pinned key test, `claims.evidence`, `files.rows`, `checker.preview_steps`, `tm audit`'s re-run), with no check of the loaded batch against the spec, the pinned bytes, or any recorded hash, so an assertion is shown as `holds` beside evidence `not_checkable` when the pinned bytes are gone, and a cache file of another schema is met as `E5001` or `E3102`, neither its row's condition (`reviews/2026-12-07-p8-cli-design-decisions.md`, M1 and item 8) | Gate A acceptance, on its own branch after p8-cli merges | Owner ruling (2026-12-07): the review's option 3, all three parts: (a) a schema check at every cache load, with a mismatch counted as a miss (re-parse from the pinned bytes when available, else `E3203`); (b) the assertion is not checkable whenever the pinned bytes are unavailable; (c) `tm audit` re-parses cited tables from the pinned bytes and reports a differing cache under a new code. Built on its own branch before gate A acceptance, with the design edits the review lists (item 48, 7.2, 7.3, item 80, section 9's audit row, section 10's `claims.evidence`, the Error codes row, item 82). On p8-cli the parse-cache test (`a_parse_cache_file_of_another_schema_is_an_e5001_verdict_with_steps_and_e3102_for_cells`) and the code stay as they are. **Done** (p8-cache, 2026-12-11): item 48 states the trust model; `table_of` checks every cache batch against the spec and re-parses a miss from the pinned bytes; a check whose cited table's bytes are unavailable records the assertion `not_checkable` (7.2, 11.16); `tm audit` parses every cited table from the bytes and reports a differing cache under `E3402`; the parse-cache test is `a_parse_cache_file_of_another_schema_is_a_miss_reparsed_from_the_pinned_bytes` and `E5001` is named in the Error codes row as not produced |
| `tm audit`'s re-run reads each cited version's pinned fingerprint and spec from the index: it goes through `claim.check`'s path, where `cited_versions` and the 7.3 facts read `file_versions.fingerprint` and `table_of` and `spec_of` read `parse_specs`, so a forged fingerprint on a cited version that is not the latest can make a changed verdict read as unchanged, and option 3(b) of the parse-cache row above decides "the pinned bytes are available" against that same index fingerprint (`reviews/2026-12-07-p8-cli-reaudit.md`, r1; owner ruling, 2026-12-09) | Gate A acceptance, on the parse-cache branch, before acceptance | The audit's re-run, and the claim checks that share its path (`claim.add`, `claim.check`, `claim.update_text`, `claim.supersede`), read each cited version's fingerprint from its `file.version_added` (`read_version`) and its spec from its `file.parse_spec_set`, both on the chain by event ID, so the 7.3 facts, `table_of`'s cache key and bytes, and `versions.parse_specs` rest on the chain; item 80 and section 9's audit row then drop the sentence that these inputs are still the index's, and the scenario `forged_latest_fingerprint_changes_no_audit_result` (`crates/tm-core/tests/scenarios/audit_tampering.rs`, written in that final form by follow-up f12 on 2026-12-11: every half asserts no change) then passes. **Done** (p8-cache, 2026-12-11): `pinned_version` and `spec_on_chain` (`ops/mod.rs`) read the fingerprint and the spec from the chain for `cited_versions`, `pinned_table`, and the audit's cache check; item 80 and section 9's audit row say so; the scenario `forged_cited_fingerprint_and_spec_rows_do_not_change_the_audit_result` forges both rows |
| Section 9's resolve-by-ID rule is unapplied for most gate A owner operations: `claim.check` and `claim.review` take the revision from `claims.current_revision`, `claim.update_text`, `claim.retract`, and `claim.supersede` take the claim row (and `update_text` the revision's content) from the index, `apply` compares the action item's revision with the index's, and `table.spec`, `file.removable`, `file.restore`, `file.rename`, and `file.panels` use the index's file and version rows as they are; none confirms its target on the chain before writing (`reviews/2026-12-07-p8-cli-reaudit.md`, m2's table; owner ruling, 2026-12-09) | Gate B, when sessions and other processes read and write beside the index | `claim.check`, `claim.review`, `claim.update_text`, `claim.retract`, `claim.supersede`, `apply`, and the file operations (`table.spec`, `file.removable`, `file.restore`, `file.rename`, `file.panels`) resolve their targets from the chain by event ID, as `file.keep`, `file.hash`, and `status` already do through `read_version`, and refuse when the index's candidate is not the chain's |
| D23's confirmation on owner actions when a known harness variable is set (2.2 setup 3; 5.3) is not built: the P8 CLI records `src.harness_env` and prints the `possibly agent-issued` note, and no verb asks (p8-cli review m4, 2026-12-07) | Gate B, with unisolated sessions (`tm session start --unisolated`), where D23 and 5.3 place it | Every owner verb asks for a `y` on standard input, as `tm apply` does, when `Source::possibly_agent_issued()` is true, in the Core's decision and the CLI's prompt (the `file keep` pattern); item 83 and item 72 are edited then |
| `tm apply`'s `--yes-override` gate is enforced in the CLI (`commands/apply.rs`: an item that sets an override without the flag is a usage fault, exit 2); `ops::apply::commit` takes no flag, so another front end could commit an override item. Unreachable in gate A, whose only action is `claim.review` and no item sets an override (11.15) (p8-cli review n4, 2026-12-07) | Gate B, when `draft.promote` arrives with its override field (11.15; section 9's `draft.promote` row) | `ops::apply::commit` takes the flag and refuses an override item without it in the Core (4.2 rule 4: permissions are checked in the Core and nowhere else); the CLI passes `--yes-override` through and decides nothing |
| `claim.add` keeps nothing in gate A, while D4 ("bytes are copied on first citation by a promoted claim"), 6.2 ("Kept: first promotion citing it, or `tm file keep`"), and 7.1 ("owner claim: added (main chain) == promoted") make an owner's `claim.add` a first promotion; section 9's `claim.add` row (no keep, where `draft.promote`'s row has "Files: keep cited versions on first promotion"), CUJ 6's Then, and `docs/user/getting-started.md` section 8 ("The first promotion of a claim copies the cited version; before that you can keep a version yourself") say or imply no keep, so the design disagrees with itself (`reviews/2026-12-12-p8-cache.md`, item 4; owner ruling A, 2026-12-12, `docs/decisions.md`) | Gate A acceptance, on its own branch after p8-cache merges, before acceptance | Owner ruling (2026-12-12): `claim.add` keeps each cited version not yet kept, as a first promotion does (D4 via 7.1): under `keep.budget_mib` (5.5, OQ5) and with the fingerprint-only choice 6.2 gives a promotion. Section 9's `claim.add` row (library calls and events gain the keep and `file.kept`), CUJ 6's Then, and the guide's section 8 are edited on that branch, with its decisions entry; whether `claim.supersede`'s new claim keeps the same way is decided there. Not built on p8-cache **Done** (p8-keep, 2026-12-15): `claim.add` and `claim.supersede` keep each cited version not yet kept through `file_attrs::plan_cited_keeps` and `keep_planned`, the `tm file keep` path with its size rules, `file.kept` (reason `promotion`) in the claim's batch; a refused keep (`E3202`, or a declined confirmation) refuses the add with nothing written; a version whose bytes are unavailable, a kept one, a fingerprint-only one, and a directory version are not kept and the claim is recorded; the three places, 5.4, 6.2, 7.1, item 74, and 11.20's claim page row (the not-checkable reason no longer names `tm file keep` for a fingerprint-only version) are edited, with `docs/user/claims.md`. The same branch built the parser item the p8-cache re-audit addendum deferred (n9's `parse.rs:150-155` and n10: a table that does not parse is told from a read that faulted, for both formats, the Parquet error naming the path; item 47)
| The object store can hold an object no `file.kept` names: `keep_planned` copies each planned version in turn, so an `E3203` on a later copy of the same add leaves the earlier copies, and a crash between a copy and the batch commit leaves every copy; `tm audit`'s `verify_objects` re-hashes each object and cross-checks nothing against the chain, so it reports neither (p8-keep review n5, 2026-12-16; 11.21 states it) | A later gate, when the audit's report gains object rows | `tm audit` lists unreferenced objects (objects no `file.kept` on the chain names) under their own heading, with their sizes, and offers no removal in V1 |
| The not-checkable reason (11.20) names a cited version only where the `claim.checked` body shows its bytes were unavailable: an `evidence.detail` clause with one of 7.3's four unavailable reasons, or the one version `against` names; in three cases the body has no such clause and the Checker's `Unavailable` list is recorded nowhere, so beside another cited version the reason names no version: a kept version whose object is gone (a whole-file citation of it holds and a panel citation runs its label test; a `cells` or `page` citation's check is refused with `E3203` and records nothing), where `tm audit` names the missing object; a whole-file citation whose file differs with the bytes not kept (never kept, or fingerprint only; 7.3's whole-file cell holds), where `tm audit` names nothing and the signals are the operation's standard-error line and `evidence moved` once a scan records the changed file as a new version that is not `metadata only` (the next `tm status`, or `tm status --hash` above `hashing.inline_threshold`, where plain `tm status` records none; a version labeled `metadata only` raises nothing); and a steps table no `--cited` names (a join's right table, or the one table when the citations name another version), unavailable for any reason, which has no citation and so no evidence clause (owner ruling F2, 2026-12-16, accepted for gate A with no new stored value; re-audit N2, 2026-12-18; re-audit addendum 2, item 2) | A later gate, with a `claim.checked` format version | `claim.checked` records the Checker's list of unavailable versions, so the reason can name, beside another cited version, a kept version whose object is gone, a whole-file version whose file differs with the bytes not kept, or a steps table no `--cited` names |
| Two CLI tests the re-audit's N3 and N4 asked for are not built: the not-checkable reason's directory clause ("is a directory version: put it back at", no `tm file keep`), reachable through a quantitative claim that cites a directory whole beside its steps table, and asserted only by unit tests of `bytes_unavailable_reason` (the N3 CLI test asserts the `directory` member alone); and the never-kept route into 7.3's "Removable and deleted, not kept" column (a version an R4 add, or an add while the file was missing, left unkept, its file marked removable and deleted), where the N4 test reaches the column through a fingerprint-only version (re-audit addendum N3c, 2026-12-18) | Gate A acceptance | A CLI test of the directory clause: steps over a table kept as its fingerprint only, `--cited` a directory, both removed, and `tm claim check`'s reason and the claim page name the directory with "put it back at" and no `tm file keep`; and a CLI test of the never-kept route: `tm claim check` records evidence `not_checkable` with the detail `removable and deleted, not kept`. **Done** (p8-prep, 2026-12-19): `a_directory_cited_beside_an_unavailable_steps_table_is_put_back_at_its_path_and_never_kept` cites the steps table whole beside the directory (addendum 2's item 1), so the reason names both; `a_never_kept_version_marked_removable_and_deleted_is_not_checkable_with_its_7_3_detail` reaches the column through an R4 add |
| 5.6's clearing column for `evidence moved` (design :529) and the flag table's next (tm-claims/src/flags.rs:107) offer "restoring the bytes", which does not clear the reason a gate A edit raises: once the next scan has recorded the edit as a new version that is not `metadata only` (for a file above `hashing.inline_threshold`, the next `tm status --hash`; plain `tm status` records none), the flag says a newer version exists, and a restored file is one more version (ops/status.rs, hand_edit; read/flags.rs, stands_for). The guides state the code (re-audit addendum 2, B5, 2026-12-18) | Gate A acceptance, before the sign-off (owner ruling, 2026-12-18) | The owner rules whether restoring the bytes clears the flag. If it does, the flag's computation changes, and the guides' B5 sentences with it; if not, 5.6's column and the flag table's next drop "restoring the bytes" for that reason. **Done** (p8-prep, 2026-12-19): owner decision of 2026-12-18, restoring the bytes clears the flag, as 5.6 says. `stands_for` (read/flags.rs) walks from the last version holding the cited version's fingerprint, so a version a scan records with the cited bytes after a newer one clears "newer version exists", and a later version that is not `metadata only` raises it again; the guides' B5 and B7 sentences state the rule; the flag table's next names only gate A's ways, the cited bytes put back and recorded by a scan, a supersede, or a retract (`Name::next_command`, tm-claims/src/flags.rs), while 5.6's column keeps `tm claim accept` and a rerun for the later gates |
| `tm file hash F --again` records an edit as a new version at any size and passes no tables to `equivalence` (`ops/file_hash.rs`), so it labels a re-sorted kept table `content_changed`, and the claims citing the earlier version read `evidence moved`, where `tm status` labels the same edit `metadata only` from the earlier version's kept bytes and flags nothing (`ops/status.rs`, `hand_edit`); item 45 states the three equivalences for every next version, the second decided while the previous version's bytes are available, and 5.6 names `tm status` alone as deciding it. The direction is conservative, a flag raised and never hidden; the guides say which command records which label (re-audit addendum 5, item 13; owner ruling, 2026-12-19: no code change in gate A) | A later gate | Decide whether item 45 or 5.6 governs `file.hash --again`; if item 45, it decides the second equivalence from the previous version's kept bytes as `hand_edit` does, and the guides drop the difference |
| Two checkouts of one repository on one machine share one index and one stat cache: the index directory is `<cache root>/<project-id>/<hostname>/`, which names no checkout, and stat cache rows are keyed by repository-relative path (`project.rs`, `index/locate.rs`, `stat_cache.rs`), so getting-started's "On a second checkout ... `tm init --attach`" on the same machine and cache root puts two working copies on one row per path. If the copies differ, each checkout's scan sees the other file's inode, hashes, and records its own bytes as a new version; under the restore rule each alternation clears and raises `evidence moved` for every claim citing either, and the flag describes whichever checkout scanned last. Pre-existing (3.4's index is per machine), and not item 15's two-index case (p8-prep review O1, 2026-12-20) | Gate A acceptance, if the owner attaches a second checkout on one machine; otherwise a later gate | Key the index directory, or the stat cache rows, by repository root as well; or have `tm init --attach` refuse a second root of one project on one host and cache root; or have the guide say a second checkout on one machine needs its own `XDG_CACHE_HOME` |
| `tm status` compares a directory version's own stat (`ops/status.rs`, `look`; the stat cache row's snapshot is the directory's, `Candidate::of_directory` in `tm-files/src/version.rs`), which a file rewritten in place inside the directory leaves unchanged, so the scan records neither an edit nor a restore made that way: after a recorded restore an in-place edit stays hidden, and after an in-place restore the flag stays. Items 28 and 30 give every manifest entry a snapshot and decide from previous and current snapshots; the scan does not do that directory test. Gate A states the gap: `evidence moved`'s next and both guides name `tm status --refresh` for a directory whose files were rewritten in place, and `a_directory_restored_in_place_is_recorded_by_tm_status_refresh_alone` pins it (p8-prep review M1, owner's choice (b), 2026-12-20) | Before gate C (owner ruling, 2026-12-20) | The scan compares each manifest entry's snapshot with the previous manifest's, as items 28 and 30 describe; then the next, the guides, and the test drop `tm status --refresh` for a directory |

---

## 6a. After P1 merges

`.local-tools/` in the agentbox checkout holds about 2 GB of P0 toolchain material the builder said could go once P1 landed. `du -sh .local-tools && rm -rf .local-tools` there, not in the Toulmin repo.

## 7. agentbox artifacts, on a host with podman and OMP

Off the critical path; gates drafting the gate B design document, which is after P8.

```bash
cd <agentbox repo> && git checkout toulmin-gate-b
make itest
python3 -m unittest tests.integration.test_toulmin     # artifact 3 and the inspect grep
make omp-env-probe                                      # deviation 6
```

If the inspect grep finds the token, nothing else on that branch matters until it is fixed. Ask the builder one question whatever the result: confirm that `mount_socket_dir` is exempted from the `must_not_mount` glob check and that the exemption covers only that one directory.

---

## 8. Start P1

After sections 0 to 5 are committed. P1 is `tm-formats`, its conformance cases, and the Python formats cross-check; its checkpoint is `cargo test -p tm-formats` and `python3 reference/formats/test_formats.py` passing with identical hashes for every case.

Prompt for the implementing agent:

```
Task: P1 of the Toulmin V1 gate A plan. Read docs/design/toulmin_v1_design.md,
specifically sections 11.1 to 11.23, the Detailed Implementation Plan's phase
table and items 11 to 25, 88, 90, 93, and 94, and the Verification Plan rows
for Conformance: formats and Spec drift. Build exactly those items and nothing
else.

Before writing any file under conformance/formats/, re-read
docs/design/implementation_readiness_report.md, session 2 round 1. Every
Blocker and Major there that is not already resolved in the design must be
resolved by editing the design document and recording the decision in the
commit message, never by deciding it in code first. A conformance case freezes
a format; the design is where a format is decided.

Phase checkpoint: cargo test -p tm-formats passes, and
python3 reference/formats/test_formats.py passes, and the two produce identical
IDs for every case under conformance/formats/. Do not start P2.

Report: the checkpoint output, every design edit you made with its reason, and
any item you could not build without inventing something, as a numbered list.
```

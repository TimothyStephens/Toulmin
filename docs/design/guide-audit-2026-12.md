# Guide audit, December 2026 (gate A acceptance)

Date: 2026-12-19. Branch `p8-prep`, Part 3 of its brief: one full audit of
what the owner reads during gate A acceptance. Scope: every sentence of
`docs/user/getting-started.md` and `docs/user/claims.md`, `README.md`, and
every text the CLI prints that tells the owner what to do next: the flag
table's next commands for the names gate A raises (`tm-claims/src/flags.rs`,
`Name::next_command`), the line `tm claim add`, `supersede`, and `update-text`
print on standard error, and the ways on in gate A error messages that
name a command.

Method: each statement was read against the code that decides it, named
in the table. Verdicts: **true**; **false** (the code does otherwise in
at least one case); **unbacked** (no gate A code does what it says).
Every false or unbacked statement was fixed in the commit named, or the
fix was stopped and reported (one). A statement Parts 1 and 2 of the
branch had already rewritten is graded as it read when this audit ran,
with that commit named. Locations are `file:line` in the tree of the
commit that adds this file; a fixed statement is located at its fixed
text. Shell commands inside code blocks are covered by the row of the
sentence that says they are run by the test suite.

## Counts

| Verdict | Guides and README | CLI texts | Total |
| --- | --- | --- | --- |
| true | 87 | 24 | 111 |
| false, fixed | 17 | 1 | 18 |
| unbacked, fixed | 7 | 0 | 7 |
| removed | 0 | 0 | 0 |
| false, not fixed (stopped) | 0 | 1 | 1 |
| rows | 111 | 26 | 137 |

Parts 1 and 2 of this branch, under the owner's rulings, had already made
three CLI texts true before the audit ran, which graded them as it found
them: the `evidence moved` and `possibly changed (unconfirmed)` next
commands (c9e0dca, a6cf631) and the standard-error line (b643602); the
guide sentences those parts rewrote are graded the same way, their
commits named. One false statement the audit fixed was introduced on this
branch: the claims guide's "say so" lost its antecedent when 2299060
inserted a sentence before it.

## Stopped, not fixed

- `expected-missing` carries the next "Permanent" (5.6: a label, and
  labels are permanent), but `read/flags.rs` computes it at read time from
  the stat cache (item 66), so it is gone once a scan finds the file back
  on disk. Making the printed text true needs a decision on the name's
  kind, which the brief's one-condition rule leaves to the owner: (a)
  gate A's next says it lasts while the file is missing and a scan that
  finds it back removes it, the kind staying a label; (b) 5.6 makes it a
  flag with that clearing action; (c) the label is stored when first
  computed, so it stays (a new stored value).

## Found in passing, not in the audited texts

- CUJ 1 calls the parse spec "frozen"; the code lets `tm table spec` run
  again and the new spec replaces the old for later checks
  (`tm-files/src/fold.rs`, `parse_specs`). The guide now says so; the
  design's word is the owner's to settle.
- Two indexes over one record (a second host, or a second cache root,
  3.4) each keep their own stat cache, so one index can hold a row for
  bytes it confirmed before a later version came through the other; the
  scan then leaves the file unchanged. The standard-error line and the
  `tm table spec` way on leave out, or change, the next-scan clause in
  that case rather than promise it (b643602, 9bbac50).

## The acceptance files

- `fixtures/ACCEPTANCE.md` exists and holds item 82a's checklist: the
  paper named; every input table registered; every claim in the paper's
  results section entered with `tm claim add`; every verdict reviewed in
  the static view; signed by date. It also asks for a parse spec per
  table and a `tm audit` with zero differences.
- `docs/decisions/musl-spike.md` exists (item 10; the Gate exit criteria
  row A).

## Guides and README

| Location | Statement | Verdict | Code that decides it | Commit |
| --- | --- | --- | --- | --- |
| `docs/user/getting-started.md:3` | Every claim is linked to versions, steps, rows, and "the recorded check that the sentence still holds" | false (fixed) | `claim_add::build_content` (a qualitative claim has no steps); `claim_check::check` (evidence and assertion) | 2facbd9 |
| `docs/user/getting-started.md:8` | The fixture: three tables, a two-page PDF, a PNG with two panels, ten claims | true | `fixtures/` (three `.tsv`, `figure.pdf` `/Count 2`, `tm file panels F5 A B`, `claims/1` to `claims/10`) | - |
| `docs/user/getting-started.md:10` | Every command shown is run against the fixture by the test suite or the smoke script | false (fixed) | `tm file keep F6 --fingerprint-only` after `tm file keep F6@v1` is `E3201` (`keep_transition`); the test keeps F7 (`file_rows_lineage_keep_removable_rename_panels_and_restore`) | 2facbd9 |
| `docs/user/getting-started.md:16` | Toulmin runs beside git | true | `project_init.rs` (`is_git_repository`, `E2009`) | - |
| `docs/user/getting-started.md:17` | Toulmin copies into its record only the files claims cite | false (fixed) | `file_attrs::keep` copies a version no claim cites | 2facbd9 |
| `docs/user/getting-started.md:23` | `tm` is one static binary | true | `.github/workflows/release.yml` (musl build; `symbol-versions.sh --static`) | - |
| `docs/user/getting-started.md:30` | No daemon, no database server, no root | true | DuckDB and SQLite embedded (`tm-duckdb`, `tm-index`); no server process | - |
| `docs/user/getting-started.md:31` | "The only runtime dependency is `git` on the path" | unbacked (fixed) | no `Command::new("git")` in any crate; `project_init.rs` checks `.git` (`E2009`) | 2facbd9 |
| `docs/user/getting-started.md:33` | The glibc build: glibc 2.17, host `log` and `exp`, last digit may differ; static carries its own | true | `release.yml` (gnu2.17 build); design Portability and Risks (glibc fallback); 11.6 15-digit rounding | - |
| `docs/user/getting-started.md:38` | Every command accepts `--json`; a read verb prints the query result the view embeds | true | `main.rs` (`--json` global); `commands::query`; G9 parity test | - |
| `docs/user/getting-started.md:44` | The record holds the history and kept files; put it outside the repository | true | `project_init.rs` (`E2002` for a record inside the repository); `tm-record` segments and `objects/` | - |
| `docs/user/getting-started.md:53` | `.toulmin/project.json` holds the project ID only; the binding is under `~/.config/toulmin/projects/` | true | `project.rs` (`ProjectFile`, `Dirs::binding_path`) | - |
| `docs/user/getting-started.md:55` | `tm init --attach` binds another checkout or machine | true | `init_attach_binds_a_second_checkout_to_the_record` | - |
| `docs/user/getting-started.md:58` | `tm doctor` probes the record and cache directories, reports the engine, exits 1 with `E2003` | true | `ops/doctor.rs` (`probe_dir`, DuckDB facts); `commands/doctor.rs`; `doctor_*` tests | - |
| `docs/user/getting-started.md:69` | An identity, a title, a description, a source; first version hashed on the spot | true | `file_register.rs`; `tm-files/src/identity.rs` | - |
| `docs/user/getting-started.md:83` | Handles in registration order | true | `tm-files` identity allocation; fixture test | - |
| `docs/user/getting-started.md:85` | "A file without them is refused with `E3002`" | false (fixed) | `main.rs` (`title: String`, required by clap: exit 2); `identity.rs` (`E3002` for an empty or blank one) | 2facbd9 |
| `docs/user/getting-started.md:87` | Defer the hash; compare a GNU or BSD, MD5 or SHA-256 checksum list once | true | `--defer-hash`; `tm-files/src/checksum.rs` | - |
| `docs/user/getting-started.md:105` | Panels are registered by name for citation | true | `file_panels.rs` | - |
| `docs/user/getting-started.md:113` | Citable by rows with a parse spec: unique key, types, missing tokens | true | `claim_add` (`E6001` without a spec); `parse.rs` (`check_keys`) | - |
| `docs/user/getting-started.md:115` | "The spec is frozen with the file, so every check reads the table the same way" | false (fixed) | `tm-files/src/fold.rs` (`INSERT OR REPLACE INTO parse_specs`); `spec_on_chain` | 2facbd9 |
| `docs/user/getting-started.md:128` | Format from the extension or `--format`; `--missing` per column or all; `E3101`; `E3102` names row and column | true | `table_spec::draft`; `parse.rs` | - |
| `docs/user/getting-started.md:138` | `dec` at one scale; 38 digits; decimal128 bounds | true | `parse.rs` (scale inference); `typed_value.rs` (38 digits); 11.6 | - |
| `docs/user/getting-started.md:148` | `float64` read as doubles, shortest round-trip decimal; log family in doubles | true | 11.6; `typed_value.rs` | - |
| `docs/user/getting-started.md:155` | "one such value would set the whole column's scale to 300 places and the next smaller one would be refused" | false (fixed) | `parse_dec_written` (limit `DEC_DIGITS` 38) and "a scale above 38" (`parse.rs`): the value itself is `E3102` | 2facbd9 |
| `docs/user/getting-started.md:160` | Rule of thumb for `dec` and `float64` | true (advice) | - | - |
| `docs/user/getting-started.md:173` | Spans; refs allocated in order; a `--ref` mismatch is refused | true | `claim_add` (`E6201`); 11.22 | - |
| `docs/user/getting-started.md:186` | The add keeps the cited bytes "when no earlier claim or `tm file keep` did" | false (fixed) | `plan_cited_keeps` skips fingerprint-only, directory, and unavailable versions | 2facbd9 |
| `docs/user/getting-started.md:190` | The add runs both checks and prints the verdict with step row counts | true | `commands/claim.rs` (`verdict_text`) | - |
| `docs/user/getting-started.md:204` | "A qualitative claim cites a whole file, a page, or a panel ...; a mixed claim ... without steps" | false (fixed) | `build_content` (no restriction on a qualitative claim's citations; a mixed claim may have steps) | 2facbd9 |
| `docs/user/getting-started.md:224` | `tm table describe` and `preview --steps` record nothing | true | `read/checker.rs` (a read query) | - |
| `docs/user/getting-started.md:243` | `--flag "assertion fails"` lists C2 | true | `claims_list` filter; fixture `claims/2/assert.json` | - |
| `docs/user/getting-started.md:249` | `tm status` reads in, scans, rescans spans, lists flags with their next | true | `ops/status.rs` | - |
| `docs/user/getting-started.md:259` | `report spans`, `report check`, `report list` | true | `report_check.rs` (`SpanDrift::to_json`); `read/reports.rs` | - |
| `docs/user/getting-started.md:269` | An edited span is `text drifted` until `tm claim update-text` | true | `read/flags.rs` (`span_flags`); `claim_update_text.rs` | - |
| `docs/user/getting-started.md:276` | Retract keeps the claim visible; supersede points back; review | true | `tm-claims/src/fold.rs` | - |
| `docs/user/getting-started.md:290` | Every revision, verdict, and review is an event; `tm claim show` lists them | true | `claims_show` (revisions, verdicts, reviews) | - |
| `docs/user/getting-started.md:295` | `tm view` writes the page set into an empty directory | true | `view_export.rs` (`E8001`); 11.20 | - |
| `docs/user/getting-started.md:303` | "every step's table with the cited rows highlighted"; a `tm-data` block | false (fixed) | `view/pages.rs` (emphasis on the final step only) | 2facbd9 |
| `docs/user/getting-started.md:310` | Ticks become an action file; `tm apply` prints one line per item and asks | true | `view/templates/claim.html`; `commands/apply.rs` | - |
| `docs/user/getting-started.md:320` | The audit re-hashes, verifies, re-runs, compares; zero differences twice | true | `audit.rs`; `audit_reports_zero_differences_twice_and_audit_last_reads_it_back` | - |
| `docs/user/getting-started.md:332` | Tampering reported by name; exit 4 on integrity | true | `audit_tampering.rs` scenarios; `exit_code_4_when_the_audit_finds_an_integrity_failure` | - |
| `docs/user/getting-started.md:334` | "A cited version is kept when the first claim citing it is added"; "a re-sort in place is labeled `metadata only`" | false (fixed) | `plan_cited_keeps` exceptions; `hand_edit` decides the second equivalence only with a parse spec | 2facbd9 |
| `docs/user/getting-started.md:340` | `tm file hash --again` records at any size, `metadata only` only for `.gz`/`.bgz` | true | `file_hash.rs` (`equivalence(.., None)`) | 2299060 (item 13) |
| `docs/user/getting-started.md:343` | A fingerprint-only version's assertions go `not checkable`; the audit never trusts the cache alone | true | `run_checker` (`Unavailable`); item 48 | - |
| `docs/user/getting-started.md:348` | The audit parses from the bytes and reports a differing cache under `E3402` after rewriting it | true | `audit.rs` (cache check) | - |
| `docs/user/getting-started.md:351` | "The report is written as `audit.json` and `audit.html`" | false (fixed) | `audit.rs` `write_report` (`<report hash>.json`, `.html`) | 2facbd9 |
| `docs/user/getting-started.md:357` | "copies each cited version's bytes" (section 8) | false (fixed) | `plan_cited_keeps` | 2facbd9 |
| `docs/user/getting-started.md:363` | Above `keep.warn_mib` (1024) the add asks; decline or no answer is `E3204` | true | `settings.rs` (default 1024); `claim_add.rs` (`size_confirmation_refused`) | - |
| `docs/user/getting-started.md:368` | Over `keep.budget_mib` the add is `E3202`, the message naming two ways on | true | `file_attrs.rs` (`E3202` message) | - |
| `docs/user/getting-started.md:371` | Keep before any claim, or the fingerprint only; no upgrade; `evidence not kept` | true | `keep_transition`; `read/flags.rs` (`index_labels`) | - |
| `docs/user/getting-started.md:374` | "`F6` below is a file registered after the claims", with `tm file keep F6 --fingerprint-only` in the block | false (fixed) | `keep_transition` (`E3201` for a kept latest) | 2facbd9 |
| `docs/user/getting-started.md:388` | The four ways a version stays unkept | true | `plan_cited_keeps` | f9525c0 (item 10) |
| `docs/user/getting-started.md:392` | An edit makes assertions and `cells`/`page` evidence `not checkable`; the next scan records a version | true | `run_checker`; 7.3 `cell`; `ops/status.rs`; `needs_rehash::decide` | b090f1a (item 12) |
| `docs/user/getting-started.md:398` | `evidence moved` until supersede, retract, or the old bytes back and scanned; `.gz` exception | true | `stands_for`; `is_final`; `equivalence` | 0f5e6ba (Part 1) |
| `docs/user/getting-started.md:404` | Restoring the bytes brings the check back; the scan records the cited fingerprint; a later version raises the flag again | true | `locate`; `stands_for` | 0f5e6ba (Part 1) |
| `docs/user/getting-started.md:409` | A deletion: `not checkable`; listed missing; `expected-missing` when removable | true | 7.3 `cell`; `ops/status.rs` (`missing`); `stat_cache_flags` | - |
| `docs/user/getting-started.md:412` | A kept version keeps both checks running | true | `kept_bytes` | - |
| `docs/user/getting-started.md:415` | Settings are events | true | `settings_set.rs` (`settings.changed`) | - |
| `docs/user/getting-started.md:424` | Lock: wait and name the holder; `lock status`; `lock break` refuses a live one | true | `commands/mod.rs` (wait line); `ops/lock.rs` (`E2201`) | - |
| `docs/user/getting-started.md:438` | Exit codes 0 to 4, torn tail `E2101` exit 0 | true | `main.rs`; `exit_code_*` tests; `audit.rs` (torn tail) | - |
| `docs/user/getting-started.md:444` | The catalog is `docs/errors.md` | true | `docs/errors.md` | - |
| `docs/user/claims.md:3` | "A claim is a sentence, versions, steps, and an assertion"; the assertion check "for a quantitative claim" | false (fixed) | `build_content`; `Kind::has_assertion_check` (mixed too) | eaf3694 |
| `docs/user/claims.md:8` | Toulmin never judges the science | true | no such check exists | - |
| `docs/user/claims.md:11` | Every command here is run by the test suite | unbacked (fixed) | no test ran `tm status --hash`; added `above_the_inline_threshold_tm_status_hash_records_what_plain_status_leaves_unconfirmed` | 66143ab |
| `docs/user/claims.md:22` | "The span's text is the sentence Toulmin records" | false (fixed) | `claim_add` records `--sentence`; `report_check::drifts`; `claim_update_text.rs` records the span's text | eaf3694 |
| `docs/user/claims.md:26` | Fenced spans are not spans; inline code makes drift not checkable | true | `tm-claims/src/spans.rs`; 11.22 | - |
| `docs/user/claims.md:32` | Four citation forms | true | 11.23; `Citation::parse_cli` | - |
| `docs/user/claims.md:42` | Escapes; `E6003`; registered and not retired; a spec for rows | true | `Citation::parse_cli`; `claim_add` (`E6003`); `citable` | - |
| `docs/user/claims.md:52` | The kind table | true | `build_content` (`E6002`) | - |
| `docs/user/claims.md:56` | Qualifiers are free text | true | `claim_add::Args::qualifiers` | - |
| `docs/user/claims.md:61` | The steps file and claim 1 | true | `fixtures/claims/1/steps.json` | - |
| `docs/user/claims.md:82` | The op table | true | `tm-formats/src/steps.rs` ("take needs an earlier sort or rank"); `docs/spec/checker.md` | - |
| `docs/user/claims.md:91` | Expression syntax | true | `tm-formats/src/expr.rs` | - |
| `docs/user/claims.md:93` | "rounded to 15 significant digits so the result is the same on every machine" | false (fixed) | design Portability and Risks: the glibc build takes `log` and `exp` from the host | eaf3694 |
| `docs/user/claims.md:101` | describe validates without reading; preview runs without recording | true | `read/checker.rs` | - |
| `docs/user/claims.md:108` | decimal128; one scale per `dec` column; 38 digits; `E5002`; `float64` entry | true | 11.6; `parse.rs`; `typed_value.rs` | - |
| `docs/user/claims.md:123` | The assertion file and claim 1 | true | `fixtures/claims/1/assert.json` | - |
| `docs/user/claims.md:137` | The assertion kinds | true | 11.9; `tm-formats/src/assertion.rs` | - |
| `docs/user/claims.md:143` | `row`, `op`, `tol`, positional decimals, missing never satisfies | true | 11.9; 11.18.3 | - |
| `docs/user/claims.md:152` | Claim 2 fails: -2.50 within 0.01 against -2.40 | true | `fixtures/claims/2/assert.json`; `fixtures/de.tsv` | - |
| `docs/user/claims.md:159` | The claim page path | true | `view_export.rs` | - |
| `docs/user/claims.md:162` | Two checks named; no overall word; non-holds first | true | 11.20; `view/pages.rs` | - |
| `docs/user/claims.md:166` | Not checkable when pinned bytes are unavailable; the four causes | true | `run_checker`; `plan_cited_keeps` | - |
| `docs/user/claims.md:172` | The way back per kept state, only where the verdict shows it | true | `read/claims.rs` (`bytes_unavailable_reason`, `shown_unavailable`) | - |
| `docs/user/claims.md:179` | An unshown version is not named; the fallback text | true | `bytes_unavailable_reason` | - |
| `docs/user/claims.md:182` | A `cells` citation is not checkable too, except a kept one whose object is gone: `E3203` | true | `claim_check.rs` (`pinned_test`, `cited_table`) | 255eca9 (item 7) |
| `docs/user/claims.md:186` | `evidence moved` follows the next scan; `metadata only` exception; `--hash` above the threshold | true | `stands_for`; `hand_edit`; `needs_rehash::decide` | - |
| `docs/user/claims.md:193` | add, supersede, update-text "say so on standard error": after 2299060 put the `tm file hash` sentence before it, "so" pointed at that sentence | false (fixed) | `commands/claim.rs` (`warn_disk_differs`, `disk_differs_line`) | eaf3694 (antecedent), b643602 (items 9, 14) |
| `docs/user/claims.md:196` | `tm file hash --again` labels a re-sort `content changed` | true | `file_hash.rs` | 2299060 (item 13) |
| `docs/user/claims.md:200` | Newer version exists; cleared by supersede, retract, or the cited bytes back once scanned | true | `stands_for`; `is_final` | 0f5e6ba (Part 1) |
| `docs/user/claims.md:210` | Step tables capped, final step emphasized, `tm claim evidence --json` | true | 11.20; `view/pages.rs`; `claims_evidence` | - |
| `docs/user/claims.md:216` | Flags with their next | true | `Flag::next` (`Name::next_command`) | - |
| `docs/user/claims.md:217` | Citing rows; not applicable after `group` | true | `claims_citing_rows` (`applies`) | - |
| `docs/user/claims.md:221` | The tree is the registered input in gate A | true | `files.lineage` (one node) | - |
| `docs/user/claims.md:223` | History lists the events in order | true | `claims_history` | - |
| `docs/user/claims.md:224` | Review ticks feed `actions.json` | true | `view/static/actions.js`; 11.15 | - |
| `docs/user/claims.md:227` | The same data via the four verbs | true | G9 parity test | - |
| `README.md:3` | Single-user CLI for Linux workstations and clusters | true | design Overview | - |
| `README.md:4` | Links every claim to versions, steps, rows, "and the history of the analysis runs" | unbacked (fixed) | runs arrive with gate C (Gate exit criteria); a qualitative claim has no steps | 0d0258f |
| `README.md:8` | Checks what it can, never shows not checkable as passed | true | G1; `read/claims.rs`; 11.20 | - |
| `README.md:11` | "built first for reports drafted by sandboxed AI agents" | unbacked (fixed) | agent sessions arrive with gate B | 0d0258f |
| `README.md:16` | "changes not carried downstream", "a script edited until a claim passes" | unbacked (fixed) | staleness and code versions arrive with gate C | 0d0258f |
| `README.md:21` | "isolation keeps agents out of the record, and unisolated work is labeled" | unbacked (fixed) | sessions arrive with gate B; hash chains: `tm-record`, `tm audit` | 0d0258f |
| `README.md:24` | No anchor and no signing in V1 | true | design Threat stance | - |
| `README.md:29` | One static binary, copied | true | `release.yml` | - |
| `README.md:36` | "`git` on the path is the only runtime dependency" | unbacked (fixed) | no `Command::new("git")`; `project_init.rs` (`E2009`) | 0d0258f |
| `README.md:38` | The glibc 2.17 build | true | `release.yml` | - |
| `README.md:43` | The documentation list | true | the files exist; `scripts/ci/spec-drift.sh` | - |
| `README.md:56` | The workspace layout | true | `Cargo.toml` members | - |
| `README.md:65` | Licenses | true | `LICENSE`, `docs/spec/LICENSE` | - |

## CLI texts that tell the owner what to do next

| Location | Statement | Verdict | Code that decides it | Commit |
| --- | --- | --- | --- | --- |
| `crates/tm-claims/src/flags.rs:149` | `possibly changed (unconfirmed)` next: `tm status --hash`, or `tm status --refresh --hash`, which hashes every registered file again (5.6's "the next `tm run`" dropped) | true | `tm run` is gate C; `ops/status.rs` (`look`), `needs_rehash::decide` (`--hash` hashes the row without a fingerprint) | a6cf631 (item 11), test 66143ab |
| `crates/tm-claims/src/flags.rs:146` | `evidence moved` next: restoring the cited bytes (recorded by the next `tm status`, `--hash` above the threshold), a supersede, or a retract (5.6's `tm claim accept` and rerun dropped) | true | `tm claim accept` and runs are later gates'; `stands_for`, `is_final` | c9e0dca (Part 1), 0f5e6ba |
| `crates/tm-claims/src/flags.rs:101` | `expected-missing` (label) next: "Permanent" | false (not fixed: stopped) | `read/flags.rs` (`stat_cache_flags`): computed from the stat cache, gone once a scan finds the file back | - |
| `crates/tm-claims/src/flags.rs:110` | `text drifted` next: "`tm claim update-text`, or editing the span back" | true | `claim_update_text.rs`; `report_check::drifts` | - |
| `crates/tm-claims/src/flags.rs:111` | `points at a retracted claim` next: "Edit the span" | true | `read/flags.rs` (`span_flags`, from the scanned spans) | - |
| `crates/tm-claims/src/flags.rs:112` | `points at a superseded claim` next: "Edit the span" | true | `read/flags.rs` (`span_flags`) | - |
| `crates/tm-claims/src/flags.rs:109` | `assertion fails` next: "A revision, a supersede, or a retract" | true | `tm-claims/src/fold.rs` (`revised`, retract, supersede clear it; `tm claim update-text` writes `claim.revised`) | - |
| `crates/tm-claims/src/flags.rs:113` | `promoted, not reviewed` next: "Any review" | true | `fold.rs` (`reviewed`); `tm claim review`, `tm apply` | - |
| `crates/tm-claims/src/flags.rs:98` | `restored`, `removable`, `evidence not kept`, `retracted`, `superseded` (labels) next: "Permanent" | true | no gate A action removes them (`index_labels`, `state_labels`) | - |
| `crates/tm-cli/src/commands/claim.rs:68` | disk-differs line: the difference, then "it holds <latest>, already recorded, so the next scan records no new version", or "the next tm status records it as a new version, labeled metadata only if ...", or nothing more | true | `claim_check::disk_differs` (`NextScan`); `stands_for` (no flag for `metadata only`); `needs_rehash::decide` | b643602 (items 9, 14) |
| `crates/tm-core/src/project.rs:301` | `E2004`: "run `tm init`" | true | `project_init.rs` writes `.toulmin/project.json` | - |
| `crates/tm-core/src/project.rs:310` | "run `tm init --attach RECORD_PATH`" (no binding) | true | `project_init::attach` writes the binding | - |
| `crates/tm-core/src/project.rs:333` | "run `tm init --attach <record>`" (root not served) | true | `project_init::attach` adds the root | - |
| `crates/tm-core/src/ops/project_init.rs:110` | `E2011`: "use `tm init --attach`" | true | `project_init::attach` binds a checkout that has a project file | - |
| `crates/tm-core/src/ops/file_attrs.rs:111` | `E3202`: keep the fingerprint only, or raise `keep.budget_mib` | true | `size_rules` (no budget for a fingerprint-only keep); `plan_cited_keeps` skips a fingerprint-only version | - |
| `crates/tm-core/src/ops/claim_add.rs:100` | `E3204`: answer y, keep the fingerprint only, or raise `keep.warn_mib` | true | `commands/claim.rs` (`confirm_keep`); `size_rules` | - |
| `crates/tm-core/src/ops/mod.rs:721` | "(`tm report add`)" | true | `report_add.rs` | - |
| `crates/tm-core/src/ops/mod.rs:986` | "(`tm table spec`)" | true | `table_spec::set` | - |
| `crates/tm-core/src/ops/table_spec.rs:206` | `table.spec` `E3203`: "... and its bytes are not kept; run `tm status` to version the file first" | false (fixed) | `bytes_missing` cases (missing file, kept object gone, directory); `needs_rehash::decide` above the threshold; `version_first` | 9bbac50 |
| `crates/tm-core/src/ops/table_spec.rs:237` | "(`tm file hash`)" (no version) | true | `file_hash::hash` | - |
| `crates/tm-files/src/attributes.rs:115` | "(`tm file register`)" | true | `file_register.rs` | - |
| `crates/tm-files/src/attributes.rs:130` | "(`tm file hash`)" (keep with no version) | true | `file_hash::hash` | - |
| `crates/tm-files/src/attributes.rs:120` | `E3005`: "use `--again`" | true | `Action::Hash { again }` | - |
| `crates/tm-cli/src/commands/file.rs:71` | "hashing deferred (`tm file hash`)" | true | `file_hash::hash` | - |
| `crates/tm-cli/src/commands/apply.rs:22` | "pass --yes-override" (unreachable in gate A) | true | `commands/apply.rs`; runbook section 6 (no gate A item sets an override) | - |
| `crates/tm-core/src/read/claims.rs:876` | not-checkable reason clauses: bytes back, `tm claim check` again, `tm file keep`, directory back | true | `bytes_unavailable_reason`; tests of item 1 | - |

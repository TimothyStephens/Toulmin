# Design review: p8-cli at 4f374a0 (the CLI, scenarios, docs, and smoke; second half of P8)

Reviewer session, 2026-12-07. Scope: the 37 commits after the p8-view
merge, `6e38892..4f374a0`, read in order (`git log --reverse`); the
branch's design and runbook diff; the 18 new `docs/decisions.md` entries;
`crates/tm-cli` in full (`main.rs`, the twelve command files,
`doctor_report.rs`, `tests/error_codes.rs`, and the tests of `tests/cli.rs`
the items name: the audit tests, the parse-cache test, the exit-code
tests, the parity half, the claim-add refusals, the probe child); the Core
diff (`lib.rs`'s `api`, `ops/mod.rs`'s `open_unsynced` and `table_of`,
`read/files.rs`'s `rows_from_cli`, `claim_add.rs`, `settings.rs`,
`project_init.rs`, `view_export.rs`'s tests, `pages.rs`) and the whole of
`audit.rs`; `ops/claim_check.rs`'s evidence and `checker_run`;
`tm-files/src/parse_cache.rs`; `tm-checker/src/run.rs`'s `cells_rows`;
`tm-record`'s `Record::open` and `verify`; `index/mod.rs`'s `open` and
`sync`; `index/locate.rs`; `tm-fsfacts`' `rename_probe_child`; the ten
scenario modules and `common.rs`; `ci.yml`, `release.yml`, `smoke.sh`,
`check-owner-cap.sh`, `symbol-versions.sh`; `deny.toml` and the two
`Cargo.toml` diffs; `docs/user/*.md`, `README.md`, the two licenses, the
spec mirrors, `fixtures/expected.json`, `fixtures/README.md`,
`fixtures/specs/de.json`; the catalog rows of every code named below.

Read before the branch, as asked: the design in full, `docs/decisions.md`
(the P8 entries in full, the headings of the rest), runbook section 6,
and my p8-view review and re-audit.

Per the request I ran no test suite and no build. CI green is recorded
here as reported. **[Certain]** means I read it this session; **[likely]**
is an inference from code read and not run.

## Verdict

**Merge.** No Blocker. One Major, item 8's finding, which needs the
owner's ruling and which I recommend landing before gate A's acceptance,
not before the merge: it changes no stored format and the branch's own
tests document the present behaviour. Six Minors, each a design sentence
or a small move of code; nine Nits. Every owner ruling of 2026-12-03 and
2026-12-04 is applied as ruled, design edit before code, with its
decisions entry [Certain, from the log order and the entries].

## Findings

| # | Severity | Finding | Design | Commit |
| --- | --- | --- | --- | --- |
| M1 | Major | The parse cache is trusted as the pinned table on every path that produces or shows a verdict (`claim.add`, `claim.check`, `claim.update_text`, `claim.supersede`, the 7.3 pinned key test, `claims.evidence`, `files.rows`, `checker.preview_steps`, and `tm audit`'s re-run), with no check of the loaded batch against the spec, the pinned bytes, or any recorded hash; nothing in the record or the index names a hash of a parsed table or of a cache file. So an assertion is shown as `holds` beside evidence `not_checkable` when the pinned bytes are gone (the branch's own `verdict_data_changed` and the CLI audit test assert it), and a cache file of another schema is met as `E5001` (verdict `error`) for a steps claim and `E3102` (refused) for a cells claim, neither its row's condition. Item 8 below has the analysis and three options; I recommend option 3. | G1; 7.2; 7.3; item 48; 11.17 and section 10 (`claims.evidence` "from the parse cache"); item 80 (`cause`); 11.12; Verification Plan, Error codes | 3941b06, 4b5071e, 5e3e5a7, 4ff32bc |
| m1 | Minor | A stopped audit's report has the shape of a clean one: `files: []`, `verdicts: []`, `open: {flags: [], unreviewed: []}`, and `audit.html` prints "none" under Hash mismatches, Verdict changes, and Open flags. Only `integrity` being non-empty (and the absent `audit.completed`) says the re-hash and the re-run never ran; a reader of the page is not told. Item 80 should mark it: `files`, `verdicts`, and `open` are `null` when verification stopped the audit (`[]` means ran and found nothing), and the page says "not run: verification found N finding(s)". | Item 80; CUJ 8; G13 | ab99a79, 347293a |
| m2 | Minor | `tm audit`'s baseline is the index, not the chain: `recheck_verdicts` reads the stored verdict from `verdicts.body` and the revision from `claim_revisions`, and `rehash_files` reads the expected fingerprint from `file_versions`. Section 9 says owner operations confirm their targets on the chain and use the index only to find candidates; 5.3 says a corrupt index that passes the integrity check returns wrong rows and owner operations never trust it. The one command whose job is validation compares against a cache. Pre-existing from P7's `audit.rs`; the fix is to read the `claim.checked`, the revision, and the `file.version_added` by position through `events` (11.17, item 37). Timing is the owner's; it is small. | Section 9 preamble; 5.3 (index row); G13; item 80 | P7 `audit.rs` (touched here by 347293a) |
| m3 | Minor | `tm table spec`'s draft rule lives in the CLI (`commands/table.rs` `draft`): the format from the extension (`.tsv`, `.tab`, `.csv`, `.parquet`, `.pq`), the default delimiter per format, `header` unless `--no-header`, and which column each `--missing` applies to. That is a rule about 11.7's document, held in the front end, and item 83 names no extension table. `rows_from_cli` went into the Core for the stated reason that the CLI holds no logic; this should follow (a `table_spec::draft` taking the flags), or item 83 should state the mapping. | 4.2 rule 3; item 83; 11.7 | 1bc0be0 |
| m4 | Minor | 2.2 (setup 3), 5.3, and D23 say a known harness variable triggers a confirmation on owner actions and the `possibly agent-issued` label. The CLI records the label (`src.harness_env`) and prints a note on three verbs (`file register`, `claim add`, `status`); no verb asks. Not listed by the builder, and not in "Items held back from gate A". Either gate B brings the confirmation with unisolated sessions (add it to the held-back list) or the CLI asks now; say which. | 2.2; 5.3 "Agent runs `tm` owner commands directly"; D23; item 72; item 83 | 1bc0be0 |
| m5 | Minor | Malformed arguments are met two ways: a non-handle or non-ref becomes a catalog error the CLI constructs itself (`E3007` for `file lineage X`, `claim list --cited X`; `E6201` for `claim show X` and `claim list --report X`), while `--since nonsense`, `--state x`, `--kind x`, and an untellable `table spec` format are usage faults (exit 2). The CLI choosing catalog codes is the front end deciding what 11.12 reserves for the catalog's condition ("unknown ref" is not "not a ref"), and `E3007` is not among `claims.list`'s codes. Pick one rule in item 83: an argument not of its form is a usage fault, except the 11.23 spelling, which 11.23 makes `E6007`; or every such argument is parsed by the Core, which chooses the code. | Item 83 (exit codes); 11.12; section 9 read-interface row; 11.23 | 1bc0be0 |
| m6 | Minor | `tm doctor` exits 0 whatever it finds. 2.3 says `tm doctor` tests the record path, "refusing filesystems that fail"; 3.4 says it "refuses a network filesystem for the index and the stat cache"; gate C's cluster checks build on it. A script, and the smoke run, cannot read the result from the exit code. `E2003`'s row, "filesystem unsuitable", is the condition. Either the doctor row gains `E2003` (exit 1) for a failed probe, or 2.3 and 3.4 say "reports", not "refuses". | Section 9 `doctor` row; 2.3; 3.4; item 85 | 1bc0be0 |
| n1 | Nit | `crates/tm-cli/README.md` says `tests/error_codes.rs` "is skipped unless `TM_ERROR_LOG` is set"; since 4f374a0 it is `#[ignore]`d and fails when the variable is unset. | Verification Plan, Error codes | 4f374a0 |
| n2 | Nit | Docs: the exit-code table in `getting-started.md` lists "a torn tail" under exit 4, but a torn tail is consumed by the audit's lock and reported under `E2101` with exit 0 (3.1; the branch's own test); the CLI's `E2101` to 4 mapping is unreachable. `claims.md` says a `float64` value enters the steps as "exact decimals of the doubles read" (11.6: the shortest round-trip decimal string); both guides name four of 11.18.2's six double functions (`log2` and `log10` missing). | 3.1; item 83; 11.6; 11.18.2 | d59132f, 1bc0be0 |
| n3 | Nit | With `steps` null and two `cells` citations on different versions, `cells_rows` takes the first citation's table and ignores the other's keys, silently. 11.8 says "its `cells` citation" (one). State the rule: a `steps`-null assertion's `cells` citations name one version, `E6002` otherwise. | 11.8; 7.2; section 9 `claim.add` | b44a15d (the guard it kept) |
| n4 | Nit | `tm apply`'s `--yes-override` gate is enforced in the CLI (`apply.rs:19`); `ops::apply::commit` takes no flag, so another front end could commit an override item. Unreachable in gate A (no item sets an override); gate B's promote path needs the check in the Core (rule 4). A runbook section 6 row. | 4.2 rule 4; 11.15 | 1bc0be0 |
| n5 | Nit | `view.export` copies `<record>/audit/<hash>.json` and `.html` into the export without checking the JSON's id against its name, so a derived report edited in place is served under its hash. Not a G13 case; one `id_of` before the copy. | Item 80; 11.20 `audit.html` | P8-view (unchanged here) |
| n6 | Nit | After 836515e the effective value comes from `Settings::get`, which applies the 11.19 table, so the per-reader fallbacks (`u64_or("view.rows_per_page", 500)` and the rest) are dead for every key with a default; they stay as a second copy of the numbers. Drop them, or one unit test holds each accessor's fallback equal to `DEFS`. | 11.19 | 836515e |
| n7 | Nit | The CLI half of the G9 parity test never meets a refused entry: its `error` branch is written but the export it reads has none (the Core half does the `E3203` case). One refused page in the CLI half, or say the Core half covers it. | G9; 11.20 | 651077c, 2ee6441 |
| n8 | Nit | `rows_from_cli` is named after its caller; gate B's agent `query` passes the same 11.23 spelling. With the `cells` spelling `--start` and `--limit` are accepted and ignored. Name it after the spelling (`rows_from_spelling`) and make `--start` with keys a usage fault, or say they are ignored. | Section 10 `files.rows`; item 83 | 244ccde |
| n9 | Nit | The `possibly agent-issued` note is printed by `file register`, `claim add`, and `status` and by no other owner verb; the label is recorded on every one. Print it from `done` for every owner verb, or from none. | 5.6; item 72 | 1bc0be0 |

## The sixteen items

### 1. Decisions made without guidance

The eighteen listed, each against the design [Certain]:

- **`tm report list`.** Section 12 edited first (240037d) with the reason (G9: every section 10 query has a verb; the index page calls `reports.list`). Consistent; forecloses nothing.
- **`file rows` and `table preview` spelling** (a version handle for a row range with `--start` 0-based and `--limit` default `view.rows_per_page`, or the 11.23 `cells` form for rows by key, `--columns`). Section 10 gives `files.rows` "key values or row range, columns" and no spelling; reusing 11.23 adds no second key syntax. Consistent; the agent `query` of gate B gets the same function. n8 for the ignored `--start`.
- **`status --flags [--name] [--subject]`, no lock.** Section 10's two `flags.list` filters; 3.1's rule that read-only commands take no lock. Consistent; `--flags` conflicts with `--refresh` and `--hash` in the tree, so `status --flags` cannot read in by accident.
- **The hidden `probe-child` verb.** Item 74 said the `tm` binary acts as the probe child and named no verb; item 83 now names it. Consistent. See item 2 for reachability.
- **`--cited-keys` dropped.** 11.23 edited first (d06d103); the runbook row's second option; the fixture needs one tuple per claim; a claim over many rows is written with steps. Consistent; a key-list file can arrive later as a new flag without touching stored formats.
- **`tm_core::api` and `rows_from_cli`.** Re-exports only, so the CLI names no library (rule 3) [Certain: `grep` over `tm-cli/src` finds no `use` of a crate but `tm_core`, `tm_owner_cap`, `clap`, `serde_json`, `mimalloc`, `std`]. `rows_from_cli` needs the version's parse spec to type the key values, which the CLI cannot read, so the Core is the right place (item 3). n8 on its name.
- **`audit::Report.errors`.** Section 9's audit row lists `E2101`, `E2102`, `E2103`, `E3401` as what the audit reports; before this nothing constructed `E2101` or `E3401`. The list is a rendering beside `audit.json`, whose item 80 shape is unchanged. Consistent.
- **Exit codes.** Item 83's five, as mapped: 3 for `E2201` (which only `tm lock break` returns, since every other command waits for a live holder, consistent with 3.1, which names no timeout), 4 for `E2101`/`E2102`/`E2103` as errors and for an audit whose `findings` is non-empty, 2 for usage, 1 otherwise. The `E2101` to 4 arm is unreachable (n2). Consistent.
- **Non-catalog errors exit 1 with no code.** Item 83 lists five codes; no sixth is added. See item 4.
- **`--json` on a refusal prints the 11.12 object** on standard output, for every verb. Section 10 says so for read verbs; extending it to owner verbs is one rule. The parity test depends on it. Consistent.
- **`tm apply` reads `y` from standard input; a decline exits 0.** 11.15: "asks for confirmation"; no code names a decline, and a successful no-op is the natural reading. The plan lines go to standard error so `--json` stays parseable. Consistent. n4 on where the override gate lives.
- **The `file keep` prompt.** 5.5's confirmation above `keep.warn_mib`; the Core decides (`Keep::NeedsConfirmation`) and the CLI only asks and calls again. Consistent.
- **The `table spec` defaults.** m3.
- **`tm doctor` exits 0.** m6.
- **`mimalloc`.** NFR Portability; item 1 names it. Consistent.
- **`expected.json`'s verdict shape** `{"evidence","assertion"}` with `flags` a list of 5.6 names, filled from the README (never from a test), asserted by `register_and_claim.rs` and `tests/cli.rs`, held to its shape by `tm-files`' fixture test. Consistent with 11.20 (no overall verdict word) and item 82a.
- **The two licenses.** MIT and CC0 1.0 are the usual texts for item 97's "permissive, code" and "public domain dedication"; both on `deny.toml`'s license allow list; the owner decides the texts, as the entry says. Consistent.
- **`Core::open_unsynced`.** The owner's ruling 2; used by `tm audit` alone (item 6). Consistent.

Not listed, each checked [Certain]:

- `commands::open` walks up from the working directory to the nearest `.toulmin/project.json` and resolves given paths against the working directory (`Core.cwd`). OQ6 and item 73 say the file is at the repository root; walking up is how git behaves; consistent, forecloses nothing.
- The CLI constructs catalog errors for malformed handles and refs (m5).
- No confirmation on a harness variable (m4).
- `file keep F<n>` and `file panels F<n>` take the latest version for a bare file handle. Section 12 and item 83 say `HANDLE`; consistent.
- `tm apply` with an empty item list exits 0 without a prompt; `tm lock break` with no holder exits 0 ("nothing to break"). Fine.
- The stopped audit's report shape (m1).
- An owner verb's `--json` shapes (`claim add`'s ref, two event IDs, the verdict without its key map, the flags, the span count; `audit`'s `report_hash`, `event`, paths, `integrity`, `errors`, `report`). Renderings, no record format; `tm audit --json` prints its object on exit 4 too, which a script needs. Fine.
- Every verb constructs the one `OwnerCap` before dispatch, `probe-child` included. One per process, as item 83 says; the child needs none. Harmless.
- The harness note on three verbs (n9).

Nothing listed or unlisted forecloses gates B to D: the tree holds no verb of theirs (item 2), the Core functions the CLI calls are section 9's and section 10's, and the three Core additions change no stored format [Certain].

### 2. The command tree against sections 9 and 12

Every gate A row of section 9 has exactly one verb [Certain, `main.rs` against the table]: `project.init` (`init --record|--attach`), `settings.set|show|unset`, `file.register`, `file.hash`, `table.spec`, `file.keep|removable|restore|rename`, `file.panels`, `claim.add`, `claim.check`, `claim.review`, `claim.update_text`, `claim.retract`, `claim.supersede`, `report.add`, `report.check`, `view.export` (`view --out`), `apply`, `audit`, `lock.status|break`, `doctor`, `status`. Every gate A read query has one verb: `files.list|show|lineage|rows` (`file show` and `file versions` are both `files.show`, as section 12 states), `claims.list|show|evidence|citing_rows|history`, `reports.list|spans`, `flags.list` (`status --flags`), `settings.show`, `audit.last`, `checker.preview_steps` (`table preview --steps`), `checker.describe_steps` (`table describe`). `files.bytes` has none, recorded as a gate B row (item 14).

Every flag item 83 names exists with its form, and I found no flag item 83 does not name [Certain]: `init`, `status` (five), `file register` (five), `file hash` (`--again`, `--checksums`), `file list` (six filters), `file rows` (three), `file lineage --depth`, `file keep --fingerprint-only`, `table spec` (eight), `table preview` (four, `--steps` excluding the range flags), `table describe --steps`, `claim add` (eight, `--assert FILE` spelled as item 83 has it after 7130477), `claim show|evidence|citing-rows --limit`, `claim list` (six filters), `claim review --outcome --note`, `claim retract --reason`, `claim supersede` with `claim add`'s flags, `report check [REPORT]`, `view --out`, `apply --yes-override`, `audit --since --out`, `audit last`, `settings set KEY VALUE...`, `--json` global.

Nothing of a later gate is reachable [Certain]: no `analysis`, `run`, `session`, `draft`, `upgrade`, `view --serve`, `status --stale|--pending`, or `claim accept`. `file restore` exists for its `E3201` refusal, as item 86 says. `file list --analysis` and `--kind output` are accepted and passed to the Core as filters, which return nothing in gate A; harmless.

**The hidden verb.** `#[command(hide = true)]` hides it from `--help`; a user who types `tm probe-child` runs it [Certain]. It calls `tm_fsfacts::probes::rename_probe_child`, which renames `$TM_PROBE_FROM` to `$TM_PROBE_TO` and nothing else; with either variable unset it fails [Certain, `probes.rs:229-242`]. It opens no project, takes no lock, writes no record; what it can rename is what the user's shell could rename with `mv`. Nothing but the probe's rename.

### 3. Thinness

Each command parses, calls one Core function, and renders [Certain], with these exceptions:

- `commands/table.rs` `draft` holds the 11.7 draft rule (m3).
- `commands/file.rs` `version_arg`, `commands/claim.rs` `ref_arg` and the `--report` arm construct `E3007` and `E6201` (m5).
- `commands/apply.rs:19` enforces the override gate (n4).
- `commands/audit.rs` parses `--since` into `Since::Last|Event` and exits 2 otherwise; maps `findings` to exit 4. Parsing and rendering.
- `commands/claim.rs` validates `--state` and `--kind` through the Core's `State::parse` and `Kind::parse` and exits 2. Parsing.

No command checks a permission (the `file keep` prompt and the harness note read what the Core decided). No command calls a library other than `tm-core` and `tm-owner-cap`: the manifest lists `clap`, `mimalloc`, `serde_json`, `tm-core`, `tm-owner-cap` (with `construct`) and the dev-dependencies `assert_cmd`, `tempfile` [Certain]. `OwnerCap::new_for_cli` appears once, in `main.rs`; `check-owner-cap.sh` greps every crate but `tm-owner-cap` and `tm-cli` for it, refuses `test-support` outside `[dev-dependencies]` and anywhere in the root manifest (with its own negative test), and builds the other binary crates standalone (none in gate A) [Certain].

**Is `rows_from_cli` parsing that belongs in the Core?** Yes. It parses the 11.23 spelling through `Citation::parse_cli` with the version's parse spec, which item 19 puts in `tm-formats` and which needs an index read for the spec; the CLI cannot do it without reading the index. n8 on the name and the ignored `--start`.

### 4. Exit codes and errors

**Which errors exit 1 with no code.** `Error::Io`, `Error::Index` (SQLite), `Error::Engine` (DuckDB outside the Checker: `tm table spec`'s parse, `preview_steps`' engine), `Error::Render` (a template), and the probe child's failure mapped to `Io` [Certain, `lib.rs:110-130`]. With `--json` such a refusal prints the message on standard error and nothing on standard output. None needs a catalog code in gate A: each is an environment failure outside any section 9 row's conditions, and 11.12 keys codes to conditions. The one a user is likeliest to meet, DuckDB refusing to open with a `checker.temp_directory` or `checker.memory_limit_mib` the machine cannot honour, is machine-dependent and would be the Checker's `E5001` inside a check; outside one it has no row, and inventing one is the owner's call, not the builder's.

**The error-code diff** [Certain, `error_codes.rs` and `ci.yml`]: the test holds no list; it reads the codes after "Not produced by any test:" from the design's Error codes row (now "none"), fails if a named code is not a gate A catalog code, panics when `TM_ERROR_LOG` is unset ("is unset; set it..."), when the file does not read, and when it is empty, and fails on any gate A code absent from the log. It is `#[ignore]`d with the reason in the attribute, so the `test` job's workspace run (which has no variable) passes it over. The `error-codes` job sets the variable at job level, truncates the file, runs `cargo test --workspace --locked --no-fail-fast` as one step, and runs the ignored test as the next step with no `continue-on-error` and no event condition; a failure in either step fails the job. A real gate.

**`E2003`.** Produced by `project_init.rs`'s unit test running `check_record_filesystem` with `false` as the probe child: the rename-visibility probe fails, which is the row's "filesystem unsuitable" (item 30a makes that probe the test of suitability). Its row's condition [Certain]. **`E5001`.** Produced by the parse-cache test through `Table::from_arrow` on a batch of another schema; 7.3 reserves `error` for "failures of the checker itself (parse error, DuckDB error)", and a batch the Core handed over that does not match the spec is a fault of the Core's cache, not of the Checker. Not its row's condition as used here; item 8e.

### 5. The malformed claim

`E6002`'s catalog row is "missing required choice"; section 9's `claim.add` row now states the condition explicitly (`field` null for "an assertion with `steps` null and no `cells` citation, whose message names `--steps`"), and 7.2 says where the final table comes from and that the Checker never sees the claim [Certain]. `build_content` refuses after the citations are parsed and before any event; `claim.supersede` builds through the same function; the CLI test asserts `E6002`, `field` null, the message naming `--steps`, `HEAD` unchanged, for `quantitative` and `mixed` and through `supersede`, and that a cells claim without steps is added with its `count` assertion holding [Certain]. The Checker's `cells_rows` guard stays for the same shape and is now unreachable from `claim.add`.

**Other combinations.** Walking kind, citation, steps, and assertion against section 9's permission column and the Checker [Certain, `build_content` and `run.rs`]: a `qualitative` claim with steps or an assertion is refused (`E6002`, kind mismatch); steps without an assertion are refused; a `steps.tables` entry not among the citations is added to `cited` (section 9); a `tables` entry with no spec is `E6002` at validation; `E6004` at evaluation (a column type that changed at a re-check) and `E5002` overflow are recorded as `error` by design (11.9, 11.18.2). One shape is accepted and decided silently: a `steps`-null assertion with two `cells` citations on different versions, where the Checker takes the first citation's table (n3). No accepted shape reaches a recorded `error` that the design does not name.

### 6. Audit on a tampered record

**From `main` to the report** [Certain]: `real_main` → `commands::audit::run` → `open_unsynced` → `find_repo_root` (reads `.toulmin/project.json`) → `Core::open_unsynced` → `Project::open` (project file, binding, `Record::open`, which reads `record.json` only: `E2007`, `E2008`, `E2010`, `E2004`, `E2005`, and `E2103` for a `record.json` that is not a record header) → `index::open` (`PRAGMA integrity_check`; a failing index is removed and recreated, never refused) → `Settings::load` → `audit::audit` → `record.verify()`. Nothing before `verify` reads a segment, `HEAD`, or an object; what can refuse first is the project files and `record.json`, none of them an item 41 case. A tampered index cannot refuse: it is recreated. Then, on a record that verified or holds a torn tail alone, `core.lock` → `Locked::new` (index catch-up under the lock, read-in, the torn-tail truncation) → `reload_settings` → `--since` resolved (`E7201` only here) → `verify` again → re-hash → re-run → `audit.completed`. As ruled.

**Other users of the unsynced open.** `tm audit` alone; `tm audit last` opens normally, as a read of the index [Certain, `grep open_unsynced`].

**`audit_tampering.rs`.** All eight item 41 cases plus `head_field_mismatch` go through `audit_names`, which panics on a refusal, asserts the name in `findings`, the name and code in `audit.json`'s `integrity`, the code in `errors` (and that every error is `E2101`/`E2102`/`E2103`/`E3401`), `event` `None`, `files` and `verdicts` empty, `open` empty, both files written, the page naming the case and its code, and `HEAD` byte-for-byte as the tamper left it. The torn-tail case asserts the audit completes, `findings` empty, one `E2101` whose message says "truncated", one `chain.torn_tail_truncated` on the chain. `verdict_data_changed` asserts the two files, the dependents, the two `E3401`s, `C10` alone changed with cause `data changed`, evidence `holds` to `not_checkable`, assertion `holds`. No case accepts a bare refusal [Certain].

**Honesty of the stopped report.** m1: the CLI's text says "no lock taken, no audit.completed recorded"; `audit.json` and `audit.html` do not.

**Can a tamper make the audit report a clean record?** Within the stance [Certain]: (a) a consistent rewrite of the chain, accepted in 5.2; (b) a tamper confined to the parse cache: the file on disk still matches, so the re-hash is clean, and the re-run reads the cache; a change that alters a result is reported as a verdict change with cause `data changed` (misnamed: no data changed), one that does not alter a result is not detected (item 8); (c) a tamper of the index's `verdicts.body`, `claim_revisions`, or `file_versions` row in place: the index head stays on the chain, no rebuild runs, and the audit compares against the forged baseline (m2); (d) a tamper of `<record>/audit/<hash>.json` after the fact is served under its hash (n5). (b) to (d) are in the owner's cache and record directories, which the stance puts out of an agent's reach; (c) and (d) are also what G13 exists to catch when the environment, not an agent, is the cause.

### 7. Tests changed after host runs

| Test | Change | Still asserts its goal? |
| --- | --- | --- |
| `audit_idempotent` (0d30685) | `at2 >= at1` instead of `at1 != at2`; the two reports equal with `at` nulled | Yes. Item 82: "differ only in `at`" is satisfied by equal-apart-from-`at`; 11.2's `at` is whole seconds, so two audits in one second may share it. Counts asserted (10 re-run, 5 re-hashed, 0 mismatches, 0 changed, 11 open flags) [Certain] |
| `correct_claim` (a5a501e) | `text drifted` asserted on claim `C3` with the span in the reason | Yes. 5.6 puts `text drifted` on the claim; G11 says `tm status` flags "exactly that claim" [Certain] |
| `static_view_parity` (2ee6441) | The copied `audit/<hash>.html` set aside; 19 pages asserted | Yes. The copy is item 80's page, whose block is the report object, not 11.20's call list; every entry of every other page is compared, and `compared >= 60` [Certain] |
| `verdict_data_changed` and the CLI audit test (5e3e5a7, 4ff32bc) | `samples.tsv` (cited by key by `C10`, bytes not kept) edited beside `de.tsv` (cited whole) | Yes, for item 82 as edited: 7.3's cells cell gives `not_checkable` and the audit's cause is `data changed`; the whole-file citations change no verdict and are `E3401` with dependents. The assertion `holds` they also assert is M1's question [Certain] |
| `tm-files` fixture test (7e30752) | `expected.json` held to item 82a's filled shape instead of the P3 stub | Yes. Item 82a retires the stub at P8; every other rule of the test is unchanged [Certain] |

### 8. The parse cache

**a. What the record and the index store about a parsed table** [Certain]: `file.parse_spec_set` carries the spec and its fingerprint; `file.version_added` the file's fingerprint; `claim.checked.versions.parse_specs` maps each handle to the spec fingerprint the check used; `final_rows_hash` and `key_map_hash` digest the final table and the key map, not the input; the index's `parse_specs` row holds `spec` and `spec_fingerprint`. No hash of the parsed table (the Arrow batch or its canonical rows) and no hash of the cache file exists anywhere, so nothing a read could check a loaded batch against. The only thing that can be checked is the step-0 derivation itself: re-parse the pinned bytes with the spec and compare, which needs the bytes.

**b. Trust model** [Certain]: the cache is `<cache root>/toulmin/<project-id>/<hostname>/parse-cache/`, beside the index on node-local disk (item 76, `locate.rs`); the directory is on the must-not-mount list by containment (11.14 lists the index and stat-cache directory in use; NFR Security lists index and stat cache). It is written by the owner's CLI and, in gate B, by the agent tool server (2.1's process table), outside the sandbox. It has no integrity check of its own; `index::open` checks the index with `PRAGMA integrity_check` and 5.3 has a row for a corrupt index; the cache has neither. 3.4 calls the index "never the source of truth"; nothing says that of the cache, and in practice it is the source of every table the record reads once written.

**c. Paths resting on the cache** [Certain, `table_of` and its callers]: `claim.add`, `claim.check`, `claim.update_text`, `claim.supersede` (through `checker_run`); the 7.3 pinned key test for a `cells` citation (`pinned_test` → `table_of` → `key_tuples`); `claims.evidence` (the page and `tm claim evidence`); `files.rows` (`tm file rows`, `tm table preview`); `checker.preview_steps`; `tm audit`'s re-run of every claim; `table.spec`'s key-uniqueness check on a later version (gate C). On every one, `table_of` returns the cached batch when the file exists and reads the pinned bytes only on a miss (then from the file on disk if it matches the fingerprint, else the kept object, else `E3203`). The evidence-exists check hashes the on-disk file at check time (7.3, item 66) to decide "disk differs", but that hash never touches the cache or the table. So on no path are the pinned bytes read beside a cache hit, and on no path is the batch checked against the spec before use: the Checker's `from_arrow` and `key_tuples` meet a mismatch by accident, with the two codes.

**d. Consistency with G1 and 7.3.** Not consistent, in my reading. 7.3 says every check "runs against the pinned version", and its cells row makes the evidence outcome depend on whether the pinned bytes are available (kept, or on disk and matching); 6.3 says an unkept version's bytes are "guaranteed available" only while on disk; D4 and 5.5's `evidence not kept` exist because an unkept version may be gone. When the bytes are gone, the pinned table is gone too, and the cache is a node-local copy nothing can verify. An assertion shown as `holds` over it, beside evidence `not checkable` for the same version, is a check whose input the system cannot confirm, which G1 says is shown as "not checkable, never as passed". The branch records that pair, and the 2026-12-03 entry (item 2) calls it the design's cell; the cell is for the evidence check, and the design says nothing about the assertion's input when the bytes are gone. The whole-file row has the same gap: `C1` to `C6` keep `holds` on both checks after `de.tsv` is edited, their assertions re-run from a cache the design never promised to keep.

**e. The codes.** `E3102`'s row is "type parse failure" (11.7: a cell that does not read as its column's type, naming the data row and column); a batch lacking a spec column is not that, and the nearest row is `E3103` "unknown column". `E5001`'s row is "checker error", which 7.3 glosses as a failure of the checker itself; a Core-supplied batch that does not match the spec the Core also supplied is not that. Both are used off their rows' conditions here, which 11.12's one-condition rule forbids. The owner's ruling asked the builder to report what happens; this is the report.

**Options.**

1. **Check the batch against the spec and a recorded content hash at every read; a mismatch is an absent cache; re-parse from the pinned bytes when available, else record not checkable.** Design sentences: item 48 (the cache file is checked at every read against the spec and the table's recorded hash; a mismatch is a miss); 11.16 (where the hash lives: `claim.checked` tv 2 with an `input_rows_hash` per `against` entry, the canonical-JSON hash of each input table in key order, since a per-version hash on `file.parse_spec_set` does not cover later versions and the index is rebuildable); 7.2 and 7.3 (the assertion over a table whose bytes are unavailable and whose cache does not match is `not_checkable`); 11.18.3's Verdicts row stays (the Core records the outcome, the Checker never produces it); the Error codes row. Cost: an event `tv` bump (the P1 envelope cases, the Python formats cross-check, the Claims fold); a hash of every input table on every check (one canonical-JSON pass per table per check, which `tm audit` multiplies by the claim count); the first check of a claim has nothing to compare against and reads the pinned bytes anyway. The strongest guarantee (a corrupt cache is caught even when the bytes are available, without a re-parse) at the highest cost.

2. **Keep the present behaviour and document the cache as trusted.** Design sentences: 3.4 or item 48 ("the parse cache is a derived copy of the pinned table, trusted as that table wherever the record reads one; it lives beside the index on the must-not-mount list and is rebuilt from the pinned bytes when absent"); 7.2 ("the assertion is checked over the cached pinned table whatever 7.3 says of the bytes"); a 5.3 row ("parse cache corrupted or edited: a change that alters a result is reported by `tm audit` as a verdict change; one that does not is not detected"); the Error codes row keeps the two codes, which means either widening `E3102`'s and `E5001`'s rows (against the one-condition rule) or adding the schema check of option 3a anyway. Cost: no code; it narrows what `evidence not kept` and D4 mean (an unkept table stays checkable by cache on the node that parsed it, and not on another login node), and it leaves the G1 pair as a stated exception.

3. **Recommended: the cache is a memo of the pinned table, valid only while the pinned bytes are available, checked against the spec at every read, and verified by the audit.** Three parts. (a) `table_of` checks the loaded batch's schema against the spec (column names and item 47's Arrow types); a mismatch is a miss: re-parse from the pinned bytes when they are available, else `E3203` bytes missing, its row's condition; the two code misuses go away and the parse-cache test becomes a re-parse test. (b) The assertion check follows 7.3's columns: it runs, from the cache or a fresh parse, only when the pinned bytes are available (kept, or on disk and matching); otherwise the recorded `assertion.outcome` is `not_checkable` with `observed` null, and `claims.evidence` is refused with `E3203` as it already is on a cache miss. The outcome set of 11.16 already includes `not_checkable`, so no `tv` bump [likely: the body check validates `assertion.outcome` against the four words]. (c) `tm audit` re-parses every cited version whose pinned bytes are available and compares the rows with the cache (the audit already reads every such file once to re-hash it), rewrites a differing cache, and reports it under a new code in the audit's block (`E3402`, "parse cache differs", by 11.12's next-free-number rule) with the verdicts that rested on it; `cause` gains `cache differed`, so `data changed` means the data. Design sentences: item 48 (memo, schema check, miss rule); 7.2 (the assertion is checked over the pinned table, which is available in 7.3's first two columns and not otherwise; `not_checkable` then); 7.3 (one sentence after the table: the assertion check is `not_checkable` in every column where the cells row is, for every citation type, since the table is the version's bytes); 11.20 (the `verdict assertion not-checkable` span already exists); item 80 (the re-parse, `E3402`, the cause); section 9's audit row (`E3402`); section 10's `claims.evidence` ("recomputed from the pinned table; `E3203` when its bytes are unavailable"); the Error codes row (`E5001` returns to "not produced by any test" with its reason, `E3402` produced by a cache-tamper audit test); item 82's `verdict_data_changed` sentence (`C1` to `C6` now change too: assertion `not_checkable`, evidence `holds`, flag `evidence moved`; `C10` changes on both checks). Cost: Core-only code (one schema comparison per load; one parse per cited version per audit, the same order as the re-hash the audit already does); the two tests and the 2026-12-03 entries on item 2 and the parse-cache ruling are superseded; no stored format changes; verdicts recorded before the change stay valid.

**Recommendation.** Option 3. (a) and (b) before gate A's acceptance: the acceptance exercise is an owner entering a paper's claims on registered tables and reviewing them, and an owner who edits or moves a table during it sees `holds` from a copy the design never named; the change is Core-side, alters no format, and the fixture's expected outcomes stay as they are. (c) can land with (a) and (b) or follow in the same phase; it does not gate acceptance, since G13's listed cases do not include the cache, but it is the only path that distinguishes a changed table from a changed cache. Option 1's hash is not needed once (a) to (c) are in: with the bytes available the audit re-derives the table, and without them nothing is shown as holding.

### 9. Settings

One place [Certain]: `Settings::load` now keeps only rows holding a typed value, so an unset key is absent; `Settings::get` returns the stored value, else `default_value` from the 11.19 `DEFS` table, else `None`; `show` reads the same `get` and reports `set_by` null for an absent key; the typed accessors go through `get`. The per-reader fallbacks (`u64_or(key, 500)` and the like) remain in the code but are reached only when a key has no default or its stored value is not an integer, which the table rules out for keys with defaults; they cannot drift in effect, only in text (n6). The unit test loads a set row and an unset row from the `settings` table as 11.17 leaves them and asserts `get`, `rows_per_page`, `set_by`, and `show` for each.

**The view's limit after an unset.** In force [Certain]: `pages.rs` reads `core.settings.rows_per_page()`; `the_export_after_an_unset_uses_the_default_limit` exports with the setting at 1 (the `C2` page capped at 1, every claim query's `limit` 1), unsets it, exports again, and asserts the cap text at 500, every `limit` 500, the index row "500 (default)" with a blank set-by cell, and the embedded `settings.show` entry with the default and `set_by` null.

### 10. `--json` and G9

Both halves compare every entry on every page [Certain]: the Core half iterates every `.html` under the export with a `tm-data` block (19 pages; the copied audit report set aside) and calls the read function with the entry's `params`, comparing `result` or `error`; the CLI half does the same through `tm <verb> --json` built by `args_for` from the entry's `params` (`--limit` passed from `params.limit`; a refused entry run through `p.refused` and compared with the error object); each asserts `compared >= 60`; both run under `view.rows_per_page` 3 and assert the claim queries' `limit` is 3. The Core half also covers a refused query (`de.tsv` removed, the cache dropped, `claims.evidence` `E3203` on the page and from the function); the CLI half's refused branch is never reached (n7). Section 10's rule that a refused query returns the 11.12 object and nothing else is what makes the two compare; `real_main` prints `f.to_json()` for every catalog refusal under `--json`.

### 11. `holds_scan`, the escaping fixture, `fixtures/`

`holds_scan` [Certain]: it collects every `<span class="verdict <check> <outcome>">` on every page with its byte offset, requires the check to be `evidence` or `assertion` and the outcome one of the four words, resolves the claim (the page's own ref on a claim page, else the last `claims/C<n>.html` link in the same table row), and for every `holds` asserts the record's outcome for that claim and check is `holds`; it pairs at least 40 and asserts the index shows `C2`'s assertion as `fails` and never as `holds`. A check with another outcome shown as `holds` fails the first assertion; the "Recomputed now" span is paired too, so a recomputed `holds` beside a recorded `fails` would fail. The scan reads the class only, as 11.20's M3 rule intends.

The escaping fixture is not weakened: the `view_export.rs` diff adds the settings assertions and the unset test and removes nothing [Certain, the diff]. `fixtures/` is well formed under the `tm-files` test as edited (specs, steps, assertions, citations against the specs, and `expected.json`'s shape) [Certain]; the fixture's `padj` is `dec` at scale 4 (`specs/de.json`), as the guides say.

### 12. The docs

Every command the two guides show is run by `tests/cli.rs` or `smoke.sh` [Certain, by grep of each verb and flag: `--checksums`, `--defer-hash`, `--again`, `versions`, `panels`, `lineage --depth`, `rows --columns`, `preview --limit`, `--start`, `describe`, `--qualifiers` (through `claims/10/args.txt`, which the CLI fixture builder reads), `citing-rows`, `history`, `--flag`, `--flags --name`, `--subject`, `--text`, `spans`, `check`, `update-text`, `retract`, `supersede`, `review`, `apply`, `audit last|--since|--out`, `keep --fingerprint-only`, `removable`, `rename`, `settings set manifest.ignore`, `unset`, `lock status|break`, `doctor`, `init --attach`]. The decimal128 limit (34 digits, exponent 6144, a `dec` cell at most 38 digits at the column's scale, computed `int`s bounded the same way) and the `float64` advice for p-values are in both guides with the fixture's `padj` as the example [Certain]. The README's threat stance is the Overview's three points, "does not defend against an owner who gives an agent full rights, or against a determined attacker", the hash chains, isolation, labeling, and "no outside anchor and no signing in V1" [Certain]; nothing beyond the design. n2 for the three wording slips.

### 13. Smoke and release

`smoke.sh` runs `init`, `file register`, `table spec`, `report add`, `claim add`, `view --out`, `audit`, and `status --flags --json`, asserts the `C1` page exists, under a temporary `HOME`, `XDG_CONFIG_HOME`, and `XDG_CACHE_HOME` with the harness variables unset; the Verification Plan's six are there, plus the `report add` that `claim add` needs [Certain]. The `smoke` job runs it in `centos:7`, `rockylinux:8`, and `rockylinux:9`, once per binary, `needs: [musl-build, glibc-fallback]`, `fail-fast: false` on the matrix only, no `continue-on-error`; the `musl-build` job builds with `--locked`, runs `symbol-versions.sh --static`, and uploads; `glibc-fallback` builds with `cargo zigbuild` at `gnu.2.17`, runs `symbol-versions.sh --max-glibc 2.17`, and uploads; all three run on `push` to `main` and on `pull_request`, their P8 guards now pass (`crates/tm-cli` exists), and none is skipped [Certain, `ci.yml`]. `release.yml` builds both on a tag and attaches checksums (unchanged on this branch). Both `cargo test --workspace` steps (the `test` job and the `error-codes` job) carry `--no-fail-fast` [Certain].

### 14. Section 6

The P8 rows marked done are done as each says [Certain, the runbook diff against the code]: item 5a moved into item 83; section 12's `table describe` and `table preview --steps` (and `report list`); `--cited-keys` dropped; the Scenario row says ten; the `dec` versus `float64` guidance in both guides; `--limit` on `claim show|evidence|citing-rows` with the parity tests passing each entry's `limit`. Two gate B rows are added and nothing built for them: `claims.citing_rows` reading the grouping from the verdict's own revision (documented only; `read/claims.rs` unchanged on this branch), and `files.bytes`' verb (none in the tree; the P7 `files_bytes` function is the Core's and predates the branch). No row of another phase is touched: the diff changes the six P8 rows and appends the two [Certain].

### 15. New dependencies

`tm-cli` adds `clap`, `mimalloc`, `serde_json` and the dev-dependencies `assert_cmd` and `tempfile`, every one in item 1's list; `tm-core` adds `tm-record` with its `gen-chain` feature under `[dev-dependencies]` for `index_rebuild_budget.rs` [Certain]. `deny.toml` gains 22 names, all transitive crates of `clap` and `assert_cmd` in the lock file (the P0 rule that the allow list is the lock file's names), and no `ignore` entry [Certain, the diff: additions to `allow` only].

### 16. Boundaries

Nothing under `conformance/` is in the diff; `docs/spec/checker.md` is unchanged; `docs/spec/claims.md` and `formats.md` change by exactly the 7.2 paragraph and the 11.23 sentence the design changed (spec drift) [Certain, diffstat and diff]. No library manifest changes; the only Core dependency change is a dev-dependency [Certain]. Permissions are checked in the Core: the CLI's two prompts act on Core decisions, the harness note is display, and the one policy check in the front end is the unreachable override gate (n4) [Certain].

## Builder prompt

```
Review of p8-cli at 4f374a0: verdict merge, one Major (M1, the parse
cache) held for the owner's ruling and left out of this prompt, six
Minors, nine Nits (reviews/2026-12-07-p8-cli-design-decisions.md).
Design first, then code, one commit each; log each in docs/decisions.md
and name any earlier entry it changes.

m1  Item 80: a stopped audit's report carries files, verdicts, and
    open as null (not run), [] meaning ran and found nothing; the page
    says "not run: verification found N finding(s)". audit.rs stopped()
    and html(); update audit_names in audit_tampering.rs and the two
    CLI audit tests.
m2  Section 9's resolve-by-ID rule applied to tm audit: recheck_verdicts
    reads the stored claim.checked and the revision from the chain by
    position (events -> Record read_at), and rehash_files reads the
    expected fingerprint from the file.version_added event; one
    scenario asserts a forged verdicts.body row does not change the
    audit's result. Owner's call on timing; say in the entry if it is
    deferred to a section 6 row.
m3  Move the table spec draft rule into the Core (table_spec::draft
    from the flags: format from extension, default delimiter, header,
    the --missing distribution) and state the extension table in item
    83; or state the mapping in item 83 and say the CLI holds it.
m4  2.2 / D23: either add the harness-variable confirmation to "Items
    held back from gate A" (gate B, with unisolated sessions) or make
    every owner verb ask when Source.possibly_agent_issued() is true
    (y from standard input, as tm apply does). Owner's choice; one
    sentence in item 83 either way.
m5  Item 83: one rule for malformed arguments. Either every argument
    clap accepts but that is not of its form is a usage fault (exit 2)
    except the 11.23 spelling (E6007, per 11.23), and the three
    CLI-side catalog constructions (version_arg, ref_arg, the --report
    arm) become usage faults; or the Core parses them and chooses the
    code. State it, then make the verbs agree.
m6  Section 9 doctor row and 2.3/3.4: either tm doctor exits 1 with
    E2003 when a probe fails (the row gains the code) or 2.3 and 3.4
    say "reports" instead of "refuses". Owner's choice; state it.
n1  crates/tm-cli/README.md: error_codes.rs is #[ignore]d and fails
    when TM_ERROR_LOG is unset; CI runs it with -- --ignored.
n2  Docs: drop "a torn tail" from exit 4 in getting-started.md (it is
    exit 0 with E2101 reported); claims.md: a float64 value enters the
    steps as the shortest round-trip decimal of the double (11.6), not
    "exact decimals"; both guides name all six double functions (log,
    log2, log10, exp, mean, median). Remove the unreachable E2101 arm
    from exit_code() or keep it and say so in item 83.
n3  11.8 / section 9 claim.add: a steps-null assertion's cells
    citations name one version, E6002 otherwise; build_content
    enforces it; one case in claim_add_refusals_name_their_codes.
n4  Runbook section 6 row: tm apply's --yes-override gate is enforced
    in the CLI; gate B moves it into ops::apply (commit takes the
    flag) when draft.promote arrives (rule 4).
n5  ops/view_export.rs copy_audit_report: check id_of(the JSON) equals
    the hash in its name before copying; skip and record otherwise.
n6  settings.rs: drop the per-reader fallbacks in favour of get() over
    DEFS, or add one unit test holding each fallback equal to its DEFS
    default.
n7  tests/cli.rs parity: add the refused-entry export (de.tsv removed,
    cache dropped) so the CLI half's error branch runs once; or say in
    the test that the Core half covers it.
n8  Rename rows_from_cli after the spelling (rows_from_spelling) and
    make --start with the cells spelling a usage fault, or document
    that it is ignored, in item 83.
n9  Print the possibly agent-issued note from done() for every owner
    verb, or from none; say which in item 83.

Report: the design diff per item, the decisions entries, and the host
run of cargo test -p tm-core --test scenarios and cargo test -p tm-cli.
```

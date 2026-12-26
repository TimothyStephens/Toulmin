# Full repository review, 2026-12-22

Scope: whole repository at b64633c (main, after the p8-prep merge). Files: 1,672 tracked (about 58k lines of Rust in 11 crates, 6k of Python, 600 of shell). No uncommitted work.

Method: the `full-review` skill. Fourteen reviewers in fresh contexts, each given only the repo's rules and its own files: eleven by area (correctness, security, types and interfaces, performance, tests, design, docs, operability; accessibility for the static view), plus three across the repo (dependencies and supply chain, user documentation, the owner/agent security boundary). Every candidate then went to a verifier told to disprove it, batched by area (twelve verifiers). 252 raw candidates; 238 after merging duplicates; 226 confirmed, 10 disproved, 2 uncertain. Rows at confidence 80 or above are in the findings tables; the rest are under "Possible issues".

The session that ran this review also wrote four commits in this tree (dd5931a to 050014d: the E2001 test, the one-write error log, the error-log line check). The reviewers and verifiers did not see that session's reasoning. No finding lands in those lines except row 42, a README paragraph that 050014d rewrapped; the wrong clause predates it.

Confidence and evidence come from the verifiers, who read the code. Rows marked "ran" were also reproduced. Everything else is from reading.

## Findings

### High

| # | Area | Location | Problem | How it fails | Fix | Conf. |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Security | `crates/tm-checker/src/translate.rs:75-88` (also `:320`) | A steps file's table name is written raw into a `--` SQL comment. duckdb-rs `prepare` runs every statement before the last. Nothing restricts table names (`tm-formats/src/steps.rs:451-458`) | `{"tables":{"de\nCOPY (SELECT 42) TO '/tmp/x'; --":"F1@v1"},"from":<same>,…}` runs the COPY as the owner on `tm table preview --steps`. Stored in `claim.added`, it runs again on every `claim check`, `tm audit` and `tm view`. Critical once gate B's out-of-sandbox tool server exposes `preview_steps` to agents | Write the name escaped, as column names are, or restrict names to identifiers. Set `enable_external_access=false` on the Checker engine. Add a test with a newline in a name | 90 |
| 2 | Dependencies | `Cargo.toml:42`; `crates/tm-files/src/parse.rs:148-153` | parquet is built without the snap/gzip/brotli/lz4 codecs, and "Disabled feature" is classed as bytes-do-not-parse | `tm table spec x.parquet` on a Snappy file (the pandas/pyarrow/DuckDB default) gives E3102. `tm status` then labels such a file `content_changed` for good | Enable at least `snap` (and allow it in deny.toml), or report an unsupported codec as its own error. Add a Snappy test | 90 |
| 3 | Performance | `crates/tm-record/src/verify.rs:384-390` | `tm audit` reads each kept object whole (`fs::read` + `zstd::decode_all`). One read error drops every finding already collected | A kept 4 GiB table (allowed after confirmation; no budget by default) holds both copies in memory and can OOM-kill the audit | Stream through `open_object` into the hasher. Report a read error as a finding | 85 |
| 4 | Security | `crates/tm-core/src/project.rs:117-125, 65-77` | `project_id` is only checked non-empty, then joined into the binding and index paths | An absolute or `..` ID in a merged `.toulmin/project.json` makes `tm` read a binding from inside the repository and use a forged record. The threat table (design :446) says this is prevented | Refuse IDs not matching `^p-[0-9a-f]{16}$` with E2010 (project file, binding, attach) | 80 |
| 5 | Security | `crates/tm-core/src/index/locate.rs:36-41` | `/tmp/toulmin-$UID` (used whenever `XDG_CACHE_HOME` is unset) is created with the umask's mode. An existing directory or symlink is accepted with no owner or mode check. The design (NFR "Security and privacy") says 0700 | With umask 022 on a shared login node, other users can read the index, the parsed tables and scratch copies of kept bytes. A pre-created directory lets them swap cache files | Create it 0700. Refuse unless it is a real directory owned by the user with no group/other bits | 80 (Medium if shared nodes are out of scope) |

### Medium

| # | Area | Location | Problem | How it fails | Fix | Conf. |
| --- | --- | --- | --- | --- | --- | --- |
| 6 | Correctness | `crates/tm-core/src/read/claims.rs:468` | Span flags are matched by searching the reason text for " C<n> " | `retract C2 --reason "duplicate of C1"` puts C2's span flag on C1's show and page | Match on the claim's span subjects | 90 |
| 7 | Correctness | `crates/tm-record/src/lock.rs:409-428` | Taking over a lock file that doesn't parse records a holder with an empty host and heartbeat | A process killed between creating and writing the lock file: the next command fails E1002 and the takeover never reaches the chain | Record `taken_over` only when epoch ≠ 0. Add a test | 90 |
| 8 | Cross-check | `reference/checker/ops.py:346-361` | Python accepts `group` by `member_count` (a duplicate column); Rust refuses with E6002 | Ran: Python says `holds` with corrupted cells. No conformance case reaches it | Refuse it. Add a case | 90 |
| 9 | Tests | `crates/tm-files/tests/files.rs:995-1036` | The only Parquet parse test is a str/dec cache readback | Rows 2, 10 and 11 all pass CI | Add a typed Parquet fixture (all types, NaN/inf/null, Snappy) | 90 |
| 10 | Correctness | `crates/tm-files/src/parse.rs:488-515` | A Parquet NaN/Inf ignores the spec's `nan`/`inf` mapping | The same data gives `missing` from CSV and NaN from Parquet, so verdicts and hashes differ | Map typed NaN/Inf through the spec | 85 |
| 11 | Correctness | `crates/tm-files/src/parse.rs:490-502` | `Decimal128(p,0)` in an `int` column is refused | An integer column stored as DECIMAL gives E3102 on row 1 | Accept scale-0 decimals | 85 |
| 12 | Correctness | `crates/tm-files/src/identity.rs:108-127` | A non-NFC path is normalized, not refused (decisions "2026-11-12 P3: an input path's form" says refuse) | An NFD file name is stored as NFC: `tm status` calls it missing, and a re-register duplicates it | Refuse with E3001. Fix the test | 85 |
| 13 | Robustness | `crates/tm-formats/src/expr.rs:414-543` | Expression parsing and tree walks recurse with no depth limit | 100k `(` or `-` overflows the stack and aborts `tm`. Stored steps are re-validated on read | Add a depth limit with E6006 | 85 |
| 14 | Correctness | `crates/tm-core/src/view/templates/claim.html:30-41` | "Recomputed now" is shown only when step tables exist | After a spec change (or an engine failure) the page shows the old verdict and no error | Show the error outside the steps branch | 85 |
| 15 | Tests | `crates/tm-core/src/view/actions.rs:38-64` | No test runs `static/actions.js`; the tests use a Rust copy of its output | Breaking the script breaks every `actions.json` while the tests pass | Run the page in headless Chromium and feed the download to `apply` | 85 |
| 16 | Tests | `crates/tm-core/src/index/mod.rs:152-197` | `sync`'s rebuild triggers and the integrity recreate are untested | An inverted condition there passes CI | Tests with forged `head` rows and a corrupt file | 85 |
| 17 | Tests | `crates/tm-cli/src/commands/file.rs:171-184`; `claim.rs:191-195, 256-267` | The keep confirmation of `file keep`, `update-text` and `supersede` is untested | — | Add y/n stdin tests | 85 |
| 18 | Performance | `crates/tm-record/src/scan.rs:246-273` (via `tm-core/src/index/mod.rs:179-193, 526`) | `read_at` decodes a whole segment (up to 64 MiB) per line read; `sync` uses it on every open, lock and commit | Every command reads the open segment in full. An audit decodes packed segments thousands of times | Skip it when HEAD matches. Read at an offset. Cache decoded segments | 85 |
| 19 | Operability | `crates/tm-record/src/lib.rs:204-207` | A bad or missing HEAD gives E1003 (no path) or I/O, though the docs promise E2103 | A truncated HEAD exits 1 with "not I-JSON" instead of integrity exit 4 | Map it to E2103 with the path | 85 |
| 20 | Performance | `crates/tm-record/src/scan.rs:156-191` | `load_segment` parses the whole segment before yielding | Each post-commit fold re-parses up to ~170k events | Use a frame cursor and skip without parsing | 85 |
| 21 | Tests | `crates/tm-record/src/head.rs:148-157` | The "lock carries another epoch" fence is untested | Weakening it fails no test | Add a test | 85 |
| 22 | Correctness | `crates/tm-fsfacts/src/probes.rs:184-197` | The rename probe leaves `.toulmin-probe-*.a` on early `?` returns | `tm init` failing at fsync or spawn makes every retry fail E2001 "not empty" | Clean up on every exit | 85 |
| 23 | Correctness | `crates/tm-fsfacts/src/manifest.rs:227-230` | ELOOP/ENOTDIR links fail the whole walk | `ln -s x x` in a registered directory breaks register, status and checks | Treat them as dangling | 85 |
| 24 | Correctness | `crates/tm-core/src/view/pages.rs:1086-1102` | A report page only finds claims of that report | A span in a second report shows "no verdict" and no link | Use the span's own claim data (needs an 11.20 change) | 80 |
| 25 | Tests | `crates/tm-core/src/view/pages.rs:1205-1209` | Beyond-the-cap rows, "row N of M" and emphasis are untested on pages | — | Page assertions at `rows_per_page=3` | 80 |
| 26 | Concurrency | `crates/tm-core/src/ops/file_register.rs:137-146` | The duplicate check runs before the lock; `files.path` is not unique | Two `file register X` calls give F1 and F2 for one path | Check under the lock | 80 |
| 27 | Correctness | `ops/claim_add.rs:501-516`, `claim_retract.rs:36-37`, `claim_update_text.rs:145-156`, `report_add.rs:78-81`, `status.rs:267-277`; `tm-cli commands/claim.rs:132,230,282` | Errors after `commit` exit 1 although the events are on the chain | A non-UTF-8 byte in any report: `claim add` commits C5 and exits 1; the retry writes C6 | Turn post-commit failures into warnings | 80 |
| 28 | Concurrency | `crates/tm-core/src/index/mod.rs:472-486` | Deferred fold transactions get SQLITE_BUSY immediately (reproduced with sqlite3) | A concurrent fold fails "database is locked", possibly in `commit` after the append | Use `BEGIN IMMEDIATE` for folds | 80 |
| 29 | Correctness | `crates/tm-files/src/parse.rs:268-275` | DuckDB turns a blank line in a one-column file into a NULL row, which becomes `""` | A key-only table with a trailing blank line gets a `""` key | Set an explicit `nullstr`. Add a one-column case | 80 |
| 30 | Performance | `crates/tm-files/src/parse.rs:303-321, 674` | The table is held about five times over, outside DuckDB's memory limit | A 1 GB TSV peaks at several GB on a login node | Type cells straight from the Arrow columns | 80 |
| 31 | Correctness | `crates/tm-files/src/version.rs:105-138` (also `tm-fsfacts/src/manifest.rs:100-103`) | The snapshot is taken after hashing and cached as confirmed | A file still being written is cached with a mid-write fingerprint; status says Unchanged until `--refresh` | Snapshot before the hash, re-stat after | 80 |
| 32 | Tests | `crates/tm-fsfacts/tests/fsfacts.rs:236-268` | No FIFO, socket, ELOOP or ENOTDIR cases | Row 23 is untested | Add them | 80 |

### Low

| # | Area | Location | Problem | How it fails | Fix | Conf. |
| --- | --- | --- | --- | --- | --- | --- |
| 33 | Supply chain | `deny.toml:22-29`; `.github/workflows/ci.yml:167` | Ran: `cargo deny --locked check` fails with 0.21.0 on RUSTSEC-2026-0374 (basic-toml via askama) and -0543 (chrono via arrow), both "unmaintained". CI's floating `cargo-deny-action@v2` passes only because 0.22 narrowed the default scope (decisions :1426-1447) | The gate's result depends on the tool version, not the repo | Set the `unmaintained` scope explicitly. Pin the action | 100 (tool) |
| 34 | Docs | `crates/tm-cli/src/main.rs:93-95` | A bare `about` makes clap print the Cargo description | `tm --help` opens with developer text containing literal backticks | Drop `about` | 92 |
| 35 | Docs | `crates/tm-owner-cap/src/lib.rs:5-8,18`; `README.md:5-13` | Calls `new_for_cli` the only constructor, but `for_tests()` exists. Lists 2 of 3 CI checks. Names crates that don't exist | Misleads an audit of rule 4 | Describe both constructors and all 3 checks | 95 |
| 36 | Docs | `crates/tm-formats/README.md:56,58-60` | Describes `observed.p1.json`, removed 2026-11-18 | — | Drop it | 95 |
| 37 | Cross-check | `crates/tm-formats/src/expr.rs:256` | Rust treats form feed as whitespace; Python does not | `padj\f< 0.05` parses in one and fails in the other | Owner to rule on the set, then align | 95 |
| 38 | Correctness | `crates/tm-formats/src/steps.rs:262-269` | `group_by` with `scope:"all"` is checked out of D17's order | Rust `/ops/0/zz`; spec and Python `/ops/0/group_by` | Apply the scope rule first | 95 |
| 39 | Performance | `crates/tm-formats/src/envelope.rs:156-166` | `line_of` serializes each envelope twice | — | Hash the text it already built | 95 |
| 40 | Operability | `crates/tm-formats/src/expr.rs:406-412`…; `steps.rs:585,660` | Error messages print Rust Debug forms with no position | "+ on Some(Dec) and Some(Str)" | Print tag names and offsets | 95 |
| 41 | Correctness | `crates/tm-core/src/view/templates/claim.html:3` | A `<p>` nested inside `<p class="sentence">` | Ran in Chromium: an empty `p.sentence` and a stray paragraph | Use a `div` | 90 |
| 42 | Docs | `crates/tm-cli/README.md:17,26-29` | Says error_codes.rs is ignored (only the diff test is); omits the exemption list | — | Correct the paragraph | 90 |
| 43 | Correctness | `crates/tm-record/src/verify.rs:336-348` | The offset-inside-a-batch branch is unreachable | That case is mislabelled as segment_line_removed | Compare against frame ends | 90 |
| 44 | Correctness | `crates/tm-formats/src/typed_value.rs:291-295` | `0e40` fails the width check | E3102 for zero (Python reads 0) | Special-case a zero mantissa | 90 |
| 45 | Correctness | `crates/tm-formats/src/typed_value.rs:826-829` | `abs()` at `i128::MIN` wraps in release builds | A 39-digit value is accepted | Use `unsigned_abs` | 90 |
| 46 | Correctness | `crates/tm-formats/src/typed_value.rs:335-346` | `round_to_context` mishandles the carry; only tests call it | — | Delete it, or share tm-checker's `fix` | 90 |
| 47 | Cross-check | `crates/tm-formats/src/assertion.rs:259-405` | With two faults, the order differs from Python; one case contradicts 11.9 ("/op before /tol") | — | Check `/op` before `tol` | 90 |
| 48 | Cross-check | `crates/tm-formats/src/steps.rs:428-470` | Top-level order differs from Python | `{"steps":2,…,"x":1}`: Rust `/x`, Python `/steps` | Owner to rule, then align | 90 |
| 49 | Cross-check | `reference/checker/exprs.py:64-67` | `isdigit` accepts non-ASCII digits, then crashes | Ran: `a > ²` raises AttributeError | Compare against `"0"`–`"9"` | 90 |
| 50 | Operability | `crates/tm-files/src/parse.rs:671-678` | A cell wider than 38 digits gets E3102 with no row or column (11.7 requires both) | — | Check width per cell | 90 |
| 51 | Operability | `crates/tm-files/src/checksum.rs:209-214` | Wrong line number in the mixed-algorithm error | Reports "line 2" for line 3 | Keep source line numbers | 90 |
| 52 | Tests | `crates/tm-core/tests/scenarios/audit_idempotent.rs:149-155` | Both audits share one `at`, so the assertion cannot fail | — | Use a fresh Core | 90 |
| 53 | Design | `crates/tm-fsfacts/src/hash.rs:130,137-147` | The panic fallback is unreachable | — | Remove it | 90 |
| 54 | Docs | `crates/tm-fsfacts/src/lib.rs:3-5,33` | "Pure; nothing touches the record directory" is false (the probes write there) | Hides row 22 | State the side effects | 90 |
| 55 | Concurrency | `crates/tm-core/src/ops/settings_set.rs:15-37` | `previous` is read before the lock | Concurrent `settings set` calls record a false `previous` | Reload under the lock | 85 |
| 56 | Design | `ops/settings_set.rs:58-63`; `read/settings.rs:8-12` | Two identical `settings.show` functions; the parity test covers the one the CLI doesn't use | — | Keep one | 85 |
| 57 | Docs | `crates/tm-core/src/ops/claim_add.rs:273-278` | The documented refusal order is not the code's | — | Align | 85 |
| 58 | Docs | `crates/tm-record/README.md:18,22-26` (also `lib.rs:12-13`) | The `append` signature lacks `&OwnerCap`; says no consumer enables `gen-chain`, but tm-core's tests do | — | Correct | 95 |
| 59 | Robustness | `crates/tm-record/src/objects.rs:57-104` | A temp file is left in `objects/tmp` on encode/fsync/rename failure | ENOSPC mid-keep leaves a partial file forever | Remove it with a drop guard | 85 |
| 60 | Design | `crates/tm-formats/src/typed_value.rs:57-63` | Negative-scale decimals make `==` disagree with the encoding | Dec(1,-2) ≠ Dec(100,0) | Normalize, or fix the doc | 85 |
| 61 | Design | `crates/tm-formats/src/schema.rs:175-195` | The `nonempty` helper gives the wrong code, so emptiness is re-checked by hand 4 times | — | Report empty as `missing` | 85 |
| 62 | Tests | `crates/tm-formats/tests/conformance.rs:85-87,226-227` | Unknown column types in a case are swallowed | — | Fail on them | 85 |
| 63 | Cross-check | `crates/tm-formats/src/canonical.rs:246-263` | Lone surrogates are replaced before the duplicate check | Rust E1003 vs 11.1/Python E1001 | Check duplicates on the raw names | 85 |
| 64 | Cross-check | `crates/tm-formats/src/canonical.rs:300-320` | `-0.`, `1.5e` and similar: Rust E1003, Python E1001 | — | Run the E1001 checks first | 85 |
| 65 | Cross-check | `crates/tm-formats/src/action_file.rs:166-176`; `reference/formats/action_file.py:119-121` | `"note": null`: Rust E8103, Python accepts | — | Align. Add a case | 85 |
| 66 | Correctness | `crates/tm-formats/src/events/reports.rs:10` | Report path may be `""` | — | Use `NonEmptyStr` | 85 |
| 67 | Cross-check | `reference/formats/action_file.py:28-29` | `$` accepts a trailing newline | Ran: `"C1\n"` accepted | Use `fullmatch` | 85 |
| 68 | Cross-check | `reference/checker/assertion.py:68-69,90-91` | Non-string `kind`/`op` gives E6002; 11.9 and Rust give E6004 | Ran | Split the type and choice checks | 85 |
| 69 | Tooling | `conformance/checker/tools/write_cases.py:16-22` | The generator cannot run from where it is committed; no CI step regenerates the cases | ModuleNotFoundError | Fix the paths. Add a regenerate-and-diff step | 85 |
| 70 | CI | `scripts/ci/symbol-versions.sh:40-45` | `\|\| true` swallows readelf failures | Ran: a text file passes `--static` | Fail when readelf fails | 85 |
| 71 | CI | `.github/workflows/release.yml:1-4,24-37` | A stale `gate` guard can make a tag run green with nothing published | — | Remove it | 85 |
| 72 | CI | `scripts/differential.sh:112,138-155` | The case count is never checked | Zero cases passes | Check the count | 85 |
| 73 | Cross-check | `reference/checker/tables.py:217` | `csv.reader(strict=False)` accepts bad quoting | Ran with DuckDB 1.2.0: DuckDB refuses `"1"5`; Python reads 15 | Use `strict=True` → E3102 | 85 |
| 74 | CI | `.github/workflows/release.yml:11,94-106` | A dispatch from a branch builds both binaries, then fails at publish | — | Publish only on tags | 85 |
| 75 | Performance | `crates/tm-files/src/parse.rs:782-810` | `column_by_name` is called per cell | — | Resolve columns once | 85 |
| 76 | CI security | `scripts/ci/check-owner-cap.sh:44-64` | The line-based scan misses `test-support` on a continuation line or in a renamed table | Ran: both forms print OK | Parse with `tomllib` | 85 |
| 77 | Correctness | `crates/tm-fsfacts/src/manifest.rs:199-205,225` | The non-UTF-8 name check runs before the type check | A non-UTF-8 socket name blocks registering the directory | Check the type first | 85 |
| 78 | Tests | `crates/tm-cli/tests/cli.rs:667-675` | `.all()` passes on an empty result | — | Assert non-empty | 80 |
| 79 | Correctness | `crates/tm-cli/src/commands/file.rs:37,155`; `table.rs:41,106` | The usage check runs after opening the project | E2004 (exit 1) instead of exit 2 | Check before `open()` | 80 |
| 80 | Docs | `crates/tm-core/src/read/files.rs:32` | Documented as `LIKE`; actually a substring match | — | Fix the doc | 80 |
| 81 | Correctness | `crates/tm-record/src/verify.rs:450-462` | Two findings for one batch | Contradicts "first failure is the finding" | Return early | 80 |
| 82 | Cross-check | `crates/tm-checker/src/translate.rs:195-201` | `take.n` ≥ 2^63 gives E5001; Python returns all rows | — | Clamp | 80 |
| 83 | Tests | `crates/tm-checker/tests/property.rs:1-10,198-225` | Never generates `select` or `join`; uses one assertion | — | Add them | 80 |
| 84 | Tests | `crates/tm-core/src/view/actions.rs:108-115` | The "no inline handlers" test doesn't check for handlers | — | Check, or rename | 80 |
| 85 | Cross-check | `reference/checker/tables.py:68-70` | Missing keys are iterated from a set: the reported key varies between runs | Ran | Iterate a tuple | 80 |
| 86 | Cross-check | `reference/checker/tables.py:164-166` | Unbounded dec exponent | Ran: InvalidOperation or MemoryError | Bound it first | 80 |
| 87 | Cross-check | `reference/checker/tables.py:73-74` | `"spec": true` is accepted | Rust gives E3105 | Add a type check | 80 |
| 88 | Cross-check | `reference/checker/tables.py:226-229` | Header names compared raw; Rust NFC-normalizes them | — | Owner to rule, then align | 80 |
| 89 | CI | `scripts/ci/spec-drift.sh:35,75-89` | Deleting a spec file still passes | — | Assert the four files | 80 |

### Nit

| # | Location | Problem | Conf. |
| --- | --- | --- | --- |
| 90 | `crates/tm-core/src/view/mod.rs:367-375` | `checks_html` doc says the report page uses it; it does not | 95 |
| 91 | `crates/tm-core/src/view/pages.rs:1624-1626` | Dead filter after `as_object()` | 95 |
| 92 | `crates/tm-formats/src/schema.rs:119-120` | Doc contradicts the (correct) code | 95 |
| 93 | `crates/tm-formats/src/typed_value.rs:348-372` | `dec_from_digits` parses twice; its doc narrates an alternative | 95 |
| 94 | `crates/tm-formats/src/canonical.rs:5-9,366,434-436` | Says ±2^53; the limit is 2^53−1 | 95 |
| 95 | `crates/tm-formats/src/version.rs:47-51` | `may_write` has no caller | 95 |
| 96 | `crates/tm-record/src/segment.rs:386-394` | `decode_all` is unused and its doc is wrong | 95 |
| 97 | `crates/tm-fsfacts/src/time.rs:37-56` | `Time::now` duplicates `from_system` | 95 |
| 98 | `crates/tm-core/src/ops/mod.rs:201-209` | `Core::lock` errors omit Index and E1002 | 90 |
| 99 | `crates/tm-core/src/ops/file_hash.rs:28-31` | Errors omit E3203 | 90 |
| 100 | `crates/tm-core/src/stat_cache.rs:36-66` | Duplicated row decoding | 90 |
| 101 | `crates/tm-core/tests/scenarios/audit_tampering.rs:91-95` | Doc says "empty"; the test asserts null | 90 |
| 102 | `crates/tm-cli/src/commands/mod.rs:34-35` | `Outcome` doc omits doctor's exit 1 | 90 |
| 103 | `crates/tm-cli/src/main.rs:141,204,274,367` | Backticks in help text | 90 |
| 104 | `crates/tm-formats/src/events/mod.rs:35-36` | `Form::Any` doc | 90 |
| 105 | `crates/tm-checker/src/translate.rs:53-54` | `key_json` doc | 90 |
| 106 | `crates/{tm-checker,tm-core,tm-files}/Cargo.toml` | Unused `sha2` dependency | 90 |
| 107 | `reference/formats/test_formats.py:167` | Assertion that cannot fail | 90 |
| 108 | `crates/tm-fsfacts/src/probes.rs:36` | 0xEF53 is labelled "ext4" (it is ext2/3/4) | 90 |
| 109 | `crates/tm-core/src/ops/file_panels.rs:20-43` | Copies `resolve_version` ("cannot panels this file") | 85 |
| 110 | `crates/tm-core/src/ops/report_check.rs:252-264` | Dead E6201 re-check | 85 |

## Possible issues (confirmed below 80, or uncertain)

Races would be settled by a two-process test. DuckDB behaviours marked "host DuckDB" would be settled by running the `read_csv` calls on the host with the bundled DuckDB version.

Medium:
- Claim state and revision read before the lock: `ops/claim_retract.rs:24-35`, `claim_supersede.rs:62-84`, `claim_update_text.rs:79-136`, `claim_check.rs:579-591`. Concurrent retract and supersede both succeed (70).
- `ops/file_attrs.rs:170-188`: `keep` decides on the row read before the lock; concurrent keeps can downgrade a version; the `Bytes::Kept` branch is dead (65).
- `ops/mod.rs:927-971`: kept objects are read whole into memory; scratch copies are never removed (75).
- `ops/claim_add.rs:285-311`, `claim_check.rs:216-225`: every `cells` citation reloads and re-hashes its table (70).
- `tm-cli commands/doctor.rs:13-16`: doctor opens the index before probing, so an unwritable index directory gives a bare error instead of the report; `open_unsynced` also opens the index (75).
- `read/flags.rs:89-115` via `ops/view_export.rs:234-248`: the full flag computation runs per page query, so the view export is quadratic (75).
- `read/claims.rs:444-454`: `current` revision chosen by `at`, not `current_revision` (75). Same root cause: "latest" verdict, review and audit ordered by wall-clock `at` (`read/claims.rs:164,221,245`, `read/audit.rs:19`, `audit.rs:147`) (70).
- `index/mod.rs:403-421`: a rebuild renames over a database other processes have open (55).
- `index/mod.rs:101-113`: any integrity-check error is treated as corruption and drops `stat_cache` and `spans` (60).
- `tm-cli commands/claim.rs:119-127, 256-267` with `ops/file_attrs.rs:291-298`: the size prompt names one version, and the yes keeps every over-threshold version (70).
- `tm-duckdb/src/lib.rs:111-125`, `tm-checker/src/engine.rs:27-31`: external file access is on in the Checker engine (65).
- `tm-record/src/lock.rs:314-328`: torn-tail truncation without a batch-boundary check; the normal path is blocked by the catch-up scan, so it takes a race (55).
- `tm-record/src/lock.rs:426-427`: a race between two waiters renaming the stale lock (65).
- `tm-record/src/layout.rs:46`: requiring exactly five header members blocks reading a higher-format record (75).
- `tm-record/src/lock.rs:494-495`: epoch reused when a paused holder is taken over (70).
- `tm-fsfacts/src/manifest.rs:98,206`: NFC/NFD twin names in a registered directory make `tm status` fail every time (E1002 from `check_manifest`) (75).
- `tm-fsfacts/src/probes.rs:149-158`: the single-process O_EXCL probe cannot detect NFSv2 (70).
- `tm-fsfacts/src/racy.rs:3-5` and the design's Risks row: Lustre stamps times with client clocks, and `tm doctor` has no skew check (60).
- `tm-fsfacts/src/snapshot.rs:47-49`: on kernels without statx (CentOS 7), a FIFO at a registered path hangs `tm status` (75).
- host DuckDB: `tm-files/src/parse.rs:263-276` gzip auto-detect vs raw header read (75); `parse.rs:271` glob characters in paths (75); `parse.rs:279-293` duplicate or case-colliding header names give `Error::Engine` and stop `tm status`, High if a single empty name also fails (75); `parse.rs:408-414` dictionary-encoded columns refused (75).
- `tm-files/src/version.rs:107-109, 201-205`: a corrupt `.gz` aborts `tm status` (70).
- `.github/workflows/release.yml:13-14`: `contents: write` for every job, and checkout persists the token (75).
- `release.yml:103`: `softprops/action-gh-release@v2`, a mutable tag, in the job that holds the write token (70).
- `release.yml`: no third-party licence notices shipped with the binaries (BSD-3 zstd, MPL-2.0 cssparser) (75).

Low:
- tm-core operations: `ops/apply.rs:147-212` no re-check after the confirmation prompt (60); `ops/file_register.rs:159-180` `--checksums` silently ignored with `--defer-hash` (75); `ops/mod.rs:709-727` report resolution depends on handle numbering (55); `ops/mod.rs:955-974` fixed scratch name with a truncating write (45); `ops/file_panels.rs:44-45` hashes and reads the whole file to sniff 16 bytes (70); repeated hashing in one command (60); hash-then-parse window (45); `ops/project_init.rs:128-154` and `204-247` refusals leave a directory or project file behind (65, 60); `ops/report_check.rs:139-141` T10 sorts before T2 (70); `Locked::commit` would repeat queued events on a second commit (uncertain, 35).
- Static view: Enter in the note field submits the form as a GET, putting the note in the URL (70); the style-sheet comment overstates the colour rule (55); `.missing` contrast 2.6–3.5:1 (70); flag reasons only in `title` attributes (65); a failed export leaves files and the retry gets E8001 (60); render errors give no page context (35); the audit report is read three times (40); export not a snapshot (40); "Clear" wipes all ticks without a prompt (45).
- Index: relative `XDG_CACHE_HOME`/`TMPDIR`/`XDG_CONFIG_HOME` accepted (70); the schema-version rebuild cannot survive a real schema change (70).
- CLI: broken pipe panics (exit 1 in dev builds, abort in release) (70); glibc label "unknown (static binary)" (55); `file panels` echoes the raw handle as `version` (75); lock-wait test timing (45); `--json` prints nothing on non-catalog errors (60).
- Checker and DuckDB: Arrow registrations kept until the engine drops (55); the timer adds up to 10 ms per query (75); `mean` via DuckDB `avg` under spill (uncertain, 45); Arrow iterator panic, latent (30); a non-integer rank position reads as absent (55).
- tm-formats: the 512-level nesting cap is undocumented, untested and differs from Python (75); integer forms are not capped at 2^53−1 (70); `def_of` falls back silently (75).
- tm-record: busy loop on a dangling lock symlink (70); a huge `HEAD.segment` hangs `tm audit` (70); missing fsync of a new shard's parent (60); two writes per event line (75).
- tm-fsfacts: 5-digit years from far-future mtimes (65); `bandwidth_mib` applies per thread (75); per-file 1 MiB buffer (55); EINTR aborts a hash (20); `exists()` on a probe error (25); `is_writable` ignores the remove (35); getrandom fallback skips /dev/urandom (60); glob backtracking (35); 30 ms sleeps in tests (40); thin `from_json` tests (70).
- tm-files and tm-claims: the header read loads the whole file (70); a draft `scale` is overwritten (70); parse-cache fixed temp name (70); lopdf loads the whole PDF (50); `tm-claims/src/flags.rs:113` clearing text omits retract and supersede (70).
- Security and dependencies: `.toulmin/project.json.tmp` follows a symlink (55); unversioned `cargo install` in CI (65); no test or CI gate before release (60); pip installs without hashes (55); fuzz pins copied by hand (60); CI actions pinned by tag (55).
- Python and CI: `validate.py` lacks the missing-spec check (75); parse-spec check order differs (70); UTF-8 decoded before parsing on both sides, against 11.1 (70); `check-owner-cap.sh` pipefail fallthrough, latent (60); release toolchain settings duplicated from ci.yml (70).
- Docs: getting-started never shows making the fixture a git repository (65); the tm-formats README says `build.rs` writes `docs/errors.md` (70).

Nit: `project.init` design row lists `settings.changed` (45); harness test covers 6 of 22 verbs, intended per decision n9 (35); tm-cli README "depends on no library crate:" (65); mirror enums in tm-cli (55); leaked test TempDir (70); `apply` empty plan has no `confirmed` (45); `scientific` truncates rather than rounds (45); `maxlength=2000` on the note (50); `locate.rs` doc omits the hostname directory (65); probe timeout doc (60); BMP sniff (30); drift.rs uses its own NFC (50); askama's `config` pulls in basic-toml (25); duplicate zstd wrappers (55); fuzz lock not audited (50); `docs/user/claims.md` lists `between` for `compare_rows` (55); tm-duckdb doc tuple order (70); E1001 message length (70); tm-index clamp (15).

Disproved: the per-add chain scan (accepted in decisions, P7); the unknown-column panic (validation runs first); NULL row numbers dropped (the row column is never NULL); `cells` scan cost (k is small); `in_envelope` logging two codes (item 20 and the Verification Plan row specify it); F6/F7 not registered in the guide (the guide explains them); the bench-index count (decision f2); differential `true`/`1` comparison (no field can hold both); manifest re-hash on every build (gap recorded with an owner ruling, decisions 2026-12-20 M1).

## Coverage

Reviewed: all 11 crates (source and tests), `reference/`, `conformance/checker/tools/`, `scripts/`, both workflows, the user docs and the crate READMEs.

Tools (run in the sandbox):
- `cargo fmt --all --check`: pass.
- `cargo clippy --workspace --all-targets --locked -j1 -- -D warnings`: pass.
- `cargo test -p tm-formats -p tm-fsfacts -p tm-index -p tm-claims -p tm-record -p tm-owner-cap --locked -j1 --no-fail-fast`: 116 passed, 0 failed, 2 ignored.
- `TM_ERRORS_OUT=/tmp/rv-errors.md cargo build -p tm-formats`, then `scripts/ci/spec-drift.sh`: pass.
- gen-chain `--conformance` into /tmp, then `diff -r` against `conformance/record`: identical.
- `python3 -I reference/formats/test_formats.py`: 6 tests OK. `refcheck.py --check` over 167 case directories: 0 failed. `validate.py --check`: 42/42 and 35/35.
- `cargo deny --locked check` (0.21.0): fail, row 33.
- `cargo audit`: exit 0 with 4 warnings (the two unmaintained crates; parquet RUSTSEC-2026-0595, ignored in deny.toml with a reason the verifier found sound; `pin-project-lite` 0.2.17 yanked).

Not run: anything that links DuckDB, which cannot link in the sandbox. That covers the tests of tm-duckdb, tm-checker, tm-files, tm-core and tm-cli, the checker conformance and property tests, the differential test, smoke, the musl and glibc builds, bench-index, coverage, insta, fuzz, the error-code diff, and `check-owner-cap.sh` check 3.

Verifiers checked by reading code plus small experiments: sqlite3, the Python reference, headless Chromium, and DuckDB 1.2.0 in a scratch venv under /tmp for row 73. DuckDB behaviour in row 29 and the "host DuckDB" items comes from reading the bundled C++ source.

Skimmed: the conformance case data (about 1,184 files; the cross-checks ran over them), about half of `tm-cli/tests/cli.rs`, `tm-checker/examples/gencases.rs`, the fuzz targets, and the bodies of `audit_tampering.rs`. Not reviewed: `docs/spec/` (spec-drift enforces it) and `reviews/`. The design and `docs/decisions.md` were read by search only.

Done well: the cross-check machinery holds up. Every Python/Rust divergence found is on input no conformance case reaches, and every suite that could run in the sandbox passed.

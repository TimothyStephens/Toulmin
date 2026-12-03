# tm-cli

Toulmin's owner command line, the `tm` binary (design 4.1, section 12,
items 83 to 86). Thin by rule: each command parses its arguments, calls
one Core function, and renders the result. It holds no logic of its own,
checks no permission, and depends on no library crate: `tm-core`,
`tm-owner-cap` (with the `construct` feature, enabled here and nowhere
else), `clap`, `mimalloc`, and `serde_json`. It constructs one `OwnerCap`
per process (4.2 rule 4; `scripts/ci/check-owner-cap.sh`).

| File | Item | What |
| --- | --- | --- |
| `src/main.rs` | 83 | The `clap` tree for the gate A objects and verbs; the 8 MiB worker thread the entry point runs on; the exit codes (0 success, 1 a catalog error with its code printed, 2 usage, 3 lock not acquired, 4 integrity failure found); `--json` on every command |
| `src/commands/{init,status,file,table,claim,report,view,apply,audit,doctor,lock,settings}.rs` | 84 | One file per object; `mod.rs` holds what they share (opening the project from the working directory, the lock-wait message, the verdict and flag renderers) |
| `src/doctor_report.rs` | 85 | The text renderer for the Core's `doctor` result |
| `tests/cli.rs` | 86 | End to end over `fixtures/` with `assert_cmd`: one test per command with a reachable gate A path, one per exit code, and the CLI half of the G9 parity test (every `tm-data` entry of the static view against the verb's `--json`) |
| `tests/error_codes.rs` | 86 | The Verification Plan's error-code diff: every gate A code in `$TM_ERROR_LOG` |

A read verb's `--json` is the query's result, the same JSON a static
page's `tm-data` entry holds for the same query and parameters (11.20,
G9). A refused command prints the 11.12 error object as its `--json`.

## Tests

Every test binary links DuckDB (through `tm-core`), so `cargo test -p
tm-cli` runs on the host, not in the sandbox. `tests/error_codes.rs` is
skipped unless `TM_ERROR_LOG` is set; CI sets it and runs it after the
other suites.

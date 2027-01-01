# Naive-agent probe campaign, round 2 (2026-12-26)

Round 1 is `reviews/2026-12-26-naive-probe-round-1.md`. This round closed the
security and boundary findings of round 1 (commit e2a5b0b), then ran five
agents in parallel against the least-tested areas and the test suite, and
worked the bloat and performance list. Agent artefacts live under
`.dev/probe/out/` (git-excluded) while the checkout exists; what matters is
summarized here.

## Method and scores

| Probe | Agent's knowledge | Result |
| --- | --- | --- |
| Static view escaping (black-box) | design 11.20, user docs, the binary | 0 raw findings over 21 pages and two exports; every user-controlled string escaped or sanitized; headless Chromium: no dialog, no external request, no `on*`, no image; 8 doubtful items, all low |
| Apply path (informed hunt) | design 11.15, spec, code, the binary | 8 reproduced findings: 2 medium (a retracted or superseded target reviewed; the report fingerprint taken at plan time), 6 low or nit |
| SQL quoting and index fold (informed hunt) | design 11.17, code, the binary | 5 reproduced findings: 1 high (steps table names differing only in ASCII case share one engine table: wrong verdict or a panic), 1 medium (a `"` inside a header name swallows the rest of the header), 3 low or nit; the fold is idempotent and every kill heals |
| Test repairs | the test files, the code | 11 weak assertions tightened, 1 flaky query fixed, 1 new test; 3 items left with reasons |
| Test additions | the code | 4 new scenarios (heartbeat lapse and takeover without the 30 s wait, a refused apply, `bytes_unavailable_reason` over real bodies, rebuilt index equals synced) |

## Fixed this round

Security and boundary (commit e2a5b0b; decisions "2026-12-26 security
findings of the probe campaign"): the repository boundary at every read
(`E3001` for a registered path swapped for a link out of the repository);
the lock file opened `O_NOFOLLOW | O_NONBLOCK`, regular, 64 KiB; `tm init
--attach` refusing a record inside the repository and a non-UTF-8 path;
the action file's `exported_at` a time, 1000 items, 4000-character notes,
the listing printable; exclusive creation of seals, reports and export
copies; the span scanner and the digit parsers bounded; help texts.

Apply path (decisions "2026-12-26 apply path after the informed hunt"):

- A claim retracted or superseded after the file's `chain_head` is
  `E8101` at planning and under the lock ("was retracted since the
  export"); a claim already closed at the export stays reviewable.
- The `claim.reviewed` events are built under the lock, in `tm apply` and
  `tm claim review`, so `report_fingerprint` is the report's at the write
  (5.4), not at the plan.
- The action file's byte cap is derived from the item and note caps (about
  16 MiB); the fixed 8 MiB refused a view-legal file of CJK notes.
- A FIFO at the action file path is refused (`open_regular`, shared with
  `hash_file`, whose stat-then-open window is closed by the same opener).
- The `E8101` text names a revision that was never the ref's as such.
- Section 9's `apply` row lists `E6201` and names retraction and
  supersession as target changes.

View: the `tm-data` and `tm-review` JSON embeds escape U+2028 and U+2029 as
well as `<`, `>`, `&`.

Bloat and performance (decisions "2026-12-26 bloat and performance after
the probe campaign"): the flags once per export; one query per current
verdict; `Core::read` for the read-transaction preamble (15 sites); `drifts`
one lookup per ref; the sanitizer built once; seven dead items removed;
`write_small` syncs its directory; `manifest.ignore` patterns folded to NFC.

Tests (`.dev/probe/out/test-audit-fixes.md`, `test-additions.md`):

- Tightened: citing-rows check asserting in both branches; root-gated tests
  skip only as root and otherwise require the mode to hold; the rebuild
  budget test measures 1,000 against 2,000 events (ratio under 4, 10 s
  absolute); exact counts for parity (82), listing spans (17), re-hashed
  files (5), forged rows; `report_add` second add `registered == false`;
  `settings` pins where `keep.budget_mib`'s `None` comes from; the forged
  verdict row found by content, not by unordered position.
- Added: `heartbeat_lapse.rs` (a break against a live heartbeat is `E2201`
  in seconds; a lapsed holder is taken over and its commit is `E2102`),
  `apply_refused_untouched.rs`, `apply_outdated_target.rs` (this round's
  apply fixes), `bytes_unavailable_reason.rs`, `rebuilt_index_equals_synced.rs`
  (a 4 KiB segment limit so the chain spans a sealed segment),
  `table_spec_and_status_over_a_latin1_body_an_empty_body_and_a_non_utf8_path`
  in the CLI suite.
- Left, with reasons: whole-second sleeps for a later `at` (no clock
  override exists in the binary or the Core); same-size in-place edits
  (ctime and the racy-marker rule already force a hash); the `sha256sum`
  shell-out (no `sha2` dev-dependency in tm-cli); the `shared()` fixture.

## SQL quoting and the index fold

Fixed (decisions "2026-12-26 steps table names and header quotes after the
SQL and index hunt"):

- Two `tables` names that differ only in ASCII case are `E6002` at the
  second name before any statement runs: DuckDB folds ASCII case in quoted
  identifiers, so `"input.L"` replaced `"input.l"` and a later join read the
  wrong table (0 rows where the control gave 3, a recorded `assertion
  fails`), or indexed past the Rust-side table and panicked. The join's
  "already registered" check compares as the engine does. The reference
  checker accepts the pair: D41 in `docs/decisions/checker-diffs.md`.
- A `"` inside an unquoted header field is the character, as DuckDB and the
  reference read it; `a"b` in a header put the Rust header splitter into
  quoted mode for the rest of the line, so no later column could be named.

Sound (the hunt's checks): every other hostile name (`"`, `'`, `;`, `--`,
`$$`, `é`, keywords, `c0`, 100 000 characters, the empty name, NFC twins,
table names holding `; DROP TABLE` and newlines) through spec, preview,
describe, steps, claim add and the recorded SQL: identifiers are positional
and quoted. The incremental fold and a delete-and-rebuild agree row for row
over 57 events of every type; a head ahead, behind, or at a wrong position
converges; 53 SIGKILLs during rebuild, `claim check` and `status` all healed
on the next command with no side files.

Not changed:

- After the index file is lost, `claim show`, `report list` and `report
  spans` say zero spans until `tm status` or `tm report check` rescans
  (design 3.4 makes `spans` scan-derived). For the owner: rescan on those
  reads, or report the count as unknown.
- A delimiter equal to `"`, or a line break, is accepted by the parse spec
  check (both implementations check one character only) and fails later
  with a misleading `E3103`. For the owner: refuse with `E3105` on both
  sides.
- A derived column name holding a backtick renders as `` `a`b` ``, which
  the expression grammar cannot read back; a steps column name that is not
  NFC is "unknown" while the header's is folded. Validity rules shared with
  the reference: for the owner.
- A writer killed by SIGKILL leaves `main/lock` to a dead pid, and every
  later write and `lock break` waits the full takeover period (300 s by
  default) even on the same host where the pid is gone (OQ2, by design).

## Low items not changed (view probe)

- Bidi (U+202E) and zero-width characters in file paths are rendered as
  they are: display spoofing of a path, no script. The CLI listing escapes
  them (`apply::printable`); the pages could mark them. For the owner:
  whether the view escapes or marks them.
- Block-level Markdown in a file title renders `<p>`/`<div>` inside the
  `<h1>`; sanitized Markdown may carry `<h1>`, `<table>`, `<details>` into
  table cells (structure spoofing; `class` is stripped so no verdict
  colour can be forged). For the owner: whether titles and sentences admit
  block elements, or only inline Markdown.
- `http://user:pw@host/` links are kept (an allowed scheme).
- No Content-Security-Policy on the static pages: the design assigns CSP
  to the live pages only; a `meta` CSP on the static pages would be a
  design addition.
- Documentation gaps the probe had to guess: the sanitizer's allow list;
  which fields are rendered Markdown (title, description, sentence, span
  text, review note) and which are escaped text (source, qualifiers,
  retraction reason, panel names, settings, paths, column names, cells);
  RFC 4180 quoting of TSV cells; that a Markdown link inside a span is not
  a span (`]` must be escaped, 11.22); that file paths are never links.

## For the owner (round 2 additions to round 1's list)

- `E8104` and every owner operation read the index (`events`,
  `claims.current_revision`); item 80 and 5.3 say owner operations never
  trust the index. Resolving through the record is a cost and consistency
  decision across all owner operations.
- Under `--json`, a non-catalog error (a registered report file missing)
  prints nothing on stdout; 11.12's object needs a code and the catalog has
  none for an I/O failure.
- Duplicate items in one action file, and a file applied twice, each record
  every item as a new review; no design rule asks for idempotence.
- `**` in `manifest.ignore`: item 28 defines `*` only, so `**/*.tmp` matches
  at one depth; a `.gitignore`-trained user expects any depth.
- `files_bytes` (a design-table query not yet exposed): keep or delete.
- The view items above (bidi marking, block Markdown in titles, CSP).
- A TSV cell with an unbalanced `"` fails `E3102` with a message echoing the
  absolute repository path and the whole table (the view probe's side
  observation).

## Status at the end of round 2

The chain over the whole round-2 tree, in the sandbox at `-j1` on
2026-12-26: `cargo fmt`, `cargo clippy --workspace --all-targets -D
warnings`, `scripts/ci/spec-drift.sh`, `cargo test` for tm-formats,
tm-claims, tm-record, tm-files, tm-checker, tm-core and tm-cli, and
`validate.py --check` over the 26 parse-spec conformance cases: every step
exit 0, no test failed. The new scenarios (`apply_outdated_target`,
`apply_refused_untouched`, `bytes_unavailable_reason`, `heartbeat_lapse`,
`rebuilt_index_equals_synced`), the tightened ones, the CLI's Latin-1 and
non-UTF-8 test and the checker's case-twin test all ran and passed.

Not run here, as on every sandbox run: the two `tm-record` lock tests that
need `TM_NFS_DIR` (the CI NFS loopback mount) and the `tm-cli` error-code
diff that CI runs afterwards with `-- --ignored`; both are `#[ignore]`d by
design and CI covers them.

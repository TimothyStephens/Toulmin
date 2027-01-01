# Naive-agent probe campaign, round 4 (2026-12-29)

Rounds 1 to 3 are `reviews/2026-12-26-naive-probe-round-{1,2,3}.md`. This
round went to the areas no probe had reached: the checker against the
independent reference, the span scanner, the audit's trust model, project
setup and settings, the file and report workflows as a naive reader, and a
coverage matrix of section 9, 5.6 and 7.3 against the tests. Six agents in
parallel against the binary built from 54b797f, then one test-writing agent
over the matrix's gaps; artefacts under `.dev/probe/out/r4-*.md` while the
checkout exists.

## Method and scores

| Probe | Agent's knowledge | Result |
| --- | --- | --- |
| File, table, report, status, settings, doctor, lock, audit and view workflows (naive, docs only) | `docs/user/*.md`, `docs/errors.md`, `--help`, `fixtures/` | 177 scenarios, 171 predicted before any run; 128 passed; 5 contradictions (1 code fix, 3 documentation, 1 a ruling of 2026-11), 28 gaps, 8 imprecisions, 2 self-inconsistencies, 3 probe errors |
| Span scanner and reports (informed hunt) | design 5.4, 5.6, 9, 11.22, item 68, the code, the binary | 0 high; 5 medium (1 fixed: scanner memory; 1 design as written: `--flags`; 3 a 5.6 gap for the owner: a missing, renamed or non-UTF-8 report), 9 low (1 fixed: the add's span count), 1 nit; the grammar held on every edge tried |
| Audit trust model (informed hunt) | design 3.1, 3.4, 5.3, 5.5, item 80, 11.12, 11.17, 11.21, the code, the binary | 2 high (both the index-trust theme of rounds 2 and 3, now with a forged revision written to the chain), 5 medium (1 fixed: index damage ended the audit blaming the chain; 1 fixed in part: the lock hashes the last batch; 1 by design), 6 low, 4 nits (2 fixed); every in-range chain forgery found by name |
| Project setup, settings, doctor, lock (informed hunt) | design 2.3, 3.4, 9, 11.19, item 30a, the code, the binary | 1 high (fixed: two in-bounds lock settings let a live holder be taken over), 4 medium (1 fixed: a half-initialized init; 2 given recovery messages; 1 for the owner: two checkouts of one record), 8 low (1 fixed: the doctor over an unreadable lock), 6 nits; all 24 settings at their bounds, the lock and the doctor's refusals as the rows say |
| Checker vs the Python reference vs the CLI (adversarial differential) | `docs/spec/checker.md`, `conformance/`, `docs/decisions/checker-diffs.md`, both refchecks, the binary | 2,448 hand cases, 2,305 agreeing on all seven fields (all 625 expression cases); the splits are the `mean` algorithm at the 15th digit over groups of about 495 rows, the `datetime` range, minus-zero cells, two reference hangs and spec-silent CSV edges, every one a spec or reference ruling; 49 of 50 CLI end-to-end cases agree with the Rust refcheck (the 50th a duplicate-key document the CLI rightly refuses) |
| Coverage matrix (read-only) | the design's section 9, 5.6, 7.3, 11.12, `docs/errors.md`, every test | every gate A code raised and mentioned in a test; the 7.3 `fails` cells, five flag clearings, nine refusals and the `E2102` exit untested; five message stretches; section 9 rows missing codes their verbs raise; eleven smells |

## Fixed this round

Decisions "2026-12-30 round 4 of the naive-agent probe campaign" has each
item with its cause and what was rejected.

- Audit: an index that places an event wrongly or lost its row is rebuilt
  under the audit's lock and the checks run again (before: `E2103` "not on
  the chain", exit 4, no report, at every later audit); `--out` is checked
  before the work; a finding's text carries its code once.
- Record: the lock hashes the last committed batch's payload against its
  header and refuses `E2103` when a byte changed inside it (earlier
  batches stay the verifier's).
- Settings: `lock.takeover_seconds` under twice `lock.heartbeat_seconds`
  is `E7002`, whichever key is set.
- Init and doctor: a repository root that refuses the project file leaves
  no record and no binding; `E2011` and the attach's `E2006` name the way
  out after a moved or deleted record; `tm doctor` reports a lock file
  that does not read instead of dying.
- Spans: the scanner's memory is constant per line (1.7 GiB on a 50 MB
  one-line report before); `claim add`'s span count line says what it
  counts.
- Files: `tm table spec` re-hashes the file after the parse; an unreadable
  checksum list is `E3006`.
- Documentation: the guide corrections of the docs probe (five
  contradictions, the gaps worth a sentence), `--flags` as a read of the
  last scan, the lock pair rule, `--` before a negative value.
- Tests: 13 added or extended from the coverage matrix (the 7.3 `fails`
  cells, five flag clearings, nine refusals, exit 4 for a contradicting
  HEAD, four smells), plus one per fix above.

## Probe findings that are the design or a ruling (not changed)

- `E2004` for a project file naming another project than the binding or
  the record: OQ6's ruling (decisions, 2026-11).
- `tm status --flags` lists the last scan's span flags: `flags.list` is a
  read query that takes no lock and reads nothing in (item 83); the guide
  now says so.
- `tm status` ends at a read fault of one registered path; a cells
  citation of a missing kept object is `E3203`; `tm file hash --again`
  decides no second equivalence; the directory stat test: rounds 2 and 3.
- `tm audit --since LAST` trusts `confirmed_at` (item 80, "by design").
- `tm audit` exits 0 on hash mismatches and verdict changes: item 83 maps
  exit 4 to the integrity list alone.

## For the owner (round 4 additions)

The decisions entry's "Not changed, for the owner" paragraph holds the full
list with each probe's evidence. The ones to rule on first:

1. Owner operations and the index (rounds 2 and 3, now with proof): a
   forged `claim_revisions.assertion` was checked as `holds` and written
   onto the chain by `update-text`; a forged `current_revision` let a review
   and an apply record a stale revision; a forged `files.path` hid a hand
   edit from the audit; a forged `lock.takeover_seconds` row was honoured.
   Resolve through the record, or add `index_differs` to the audit and a
   rebuild verb?
2. A deleted kept object: no audit finding, and no re-keep (`E3201`).
3. `mean`: DuckDB's compensated sum or the reference's plain sum; the two
   checkers disagree at the 15th digit on a third of realistic groups.
4. `datetime` outside 1677 to 2262 is `E3102` (Arrow nanoseconds) while
   11.6 allows 0001 to 9999.
5. A report that is missing, renamed, a directory or no longer UTF-8:
   bare I/O errors, silently dropped spans and flags, or every writing
   command blocked.
6. Two checkouts of one record alternating versions at every scan.
7. The reference checker's two hangs and its minus-zero reading
   (`reference/` changes only by ruling).
8. Catalog wording and section 9 rows listed in the decisions entry.

## Status at the end of round 4

The chain over the whole round-4 tree, in the sandbox at `-j1` on
2026-12-30: `cargo fmt`, `cargo clippy --workspace --all-targets -D
warnings`, `scripts/ci/spec-drift.sh`, `cargo test` for tm-formats,
tm-claims, tm-record, tm-files, tm-checker, tm-core and tm-cli, and
`validate.py --check` over the 26 parse-spec conformance cases: every step
exit 0, no test failed (tm-core's scenario suite 53, tm-cli's 89). Two
earlier runs of the chain over this round's tree failed and were fixed
before this one: a scenario pinning the audit's old `E2103` stop on a
forged `parse_specs` or `file_versions` row now asserts the claim check's
`E2103` and the audit's rebuild; and the init cleanup's first form emptied
a pre-existing record directory on an `E2001` refusal, caught by
`init_record_on_a_directory_holding_a_record_or_not_empty_is_e2001_and_writes_nothing`,
and is now confined to a record this init created.

CI over 1a44d4f failed in the "conformance suites" and "Python formats
and checker cross-checks" jobs, both on `reference/formats/test_formats.py`:
the three `conformance/formats/action_file/` cases round 2 added for the
item, note and `exported_at` limits expect `E8103`, and the Python
reference, which implements 11.15 as written, accepts all three. The
chain of every round ran the Rust conformance test and `validate.py` but
not `test_formats.py` or the `refcheck.py` loop, so the gap was not seen
here. Fixed on 2026-12-31 by moving the three cases into a `tm-formats`
unit test (docs/decisions.md, "2026-12-31 the action-file limits leave the
conformance suite"); the chain script now runs the Python steps CI runs.

CI's "cargo test --workspace" and "every gate A error code is produced"
jobs failed on the year change: `exit_code_4_when_the_audit_finds_an_integrity_failure`
(tm-cli, from 2026-12-03) found the first event's year by the literal
`2026-` and, on 2027-01-01, found nothing. The error-code diff itself was
not reached; reproduced in the sandbox on 2027-01-01 with `cargo test
--workspace --locked --no-fail-fast` under `TM_ERROR_LOG` (the one failure)
and the ignored diff run afterwards over the same log (passed: every gate
A code was produced, the exemption list being empty). Fixed by changing
the first digit of the event's `at` year whatever it is, so the test no
longer depends on the calendar.

CI's "cargo deny and cargo audit" job failed on 2027-01-01 on
RUSTSEC-2026-0756, published 2026-12-31: ammonia 4.2.7, the view's HTML
sanitizer, panics on deeply nested CSS in a `style` attribute; patched in
4.2.9. The pin in the root Cargo.toml and the lock move to 4.2.9; no other
lock entry changes, and the fuzz workspace's pins are untouched. Checked
here with `cargo audit` on both lock files, `cargo deny check` (0.21 here,
0.22.2 in CI), `check-fuzz-pins.py`, tm-core's clippy and its view tests.

Not run here, as on every sandbox run: the two `tm-record` lock tests that
need `TM_NFS_DIR` (the CI NFS loopback mount) and the `tm-cli` error-code
diff that CI runs afterwards with `-- --ignored`; both are `#[ignore]`d by
design and CI covers them.

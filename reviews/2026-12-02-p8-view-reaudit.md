# Re-audit: p8-view at 8e5d23c against reviews/2026-12-02-p8-view-design-decisions.md

Reviewer session, 2026-12-02. Scope: the 26 commits after the review,
`ac5d949..8e5d23c`, read in order (`git log --reverse`); the design diff
over that range; the fourteen new `docs/decisions.md` entries; the diffs of
`read/claims.rs`, `view/mod.rs`, `view/pages.rs`, `ops/view_export.rs`,
`audit.rs`, the four templates, `style.css`, `catalog.rs`, `errors.md`,
`bench-index.sh`; the 2026-12-01 gap-decision bullets each ruling touches;
11.17, 11.19, 7.2, 7.3, G1, item 83, and `view-read-interface-check.md`.

No test suite and no build ran here, per the request. The owner reports
that the workspace tests, clippy, and CI passed; that is recorded as
reported by the owner, not verified in this session. The builder's own
decisions entries say each `tm-core` test links DuckDB and was the host's
to run, and that `cargo test -p tm-formats` and the Python formats
cross-check passed in the sandbox for M6.

**[Certain]** means I read it this session. **[likely]** is an inference
from code read and not run.

## Verdict

**Merge.** Every Minor and every Nit of the review is closed, eight as
listed and M5 differently, each with its design sentence before its code
and its decisions entry. The three places the builder went beyond the
rulings are consistent with the design and lose nothing it requires. What
stays open is five Nits found in this pass (N8 to N12 below): three
wording or record-keeping items, one pre-existing edge of
`claims.citing_rows`, and one item 83 gap the CLI half needs. None blocks
the merge; the builder prompt at the end carries them.

## The eight Minors and seven Nits

| # | State | Evidence |
| --- | --- | --- |
| M1 | Closed as ruled | Design 40ba599: 11.20 gains the `{"query","params","error"}` entry and the "shows the code and says the section is not available" sentence; section 10 gains "a query refused with a catalog error returns the 11.12 error object and nothing else". Code d71399d: `view/mod.rs` `Call::result` is `Result<Value, Value>`, `to_json` writes `result` or `error`; `pages.rs` `Refusal`; `claim.html:30` "This section is not available: `claims.evidence` was refused with `E3203` (...)"; test `a_refused_query_is_an_error_entry_and_an_unavailable_section` (`view_export.rs`). Decisions entry names the 2026-12-01 bullet it supersedes. |
| M2 | Closed as ruled | Design cd0d1e8: section 9's `view.export` row lists `Record::head()` and the report copy as the exporter's two calls; 11.20 says the view module reads only through the read interface. No code change; `view/` makes no Record call (the M4 predicate is built in `ops/view_export.rs:150-151` and handed in). |
| M3 | Closed as ruled | Design df93f1c: 11.20's span-class sentence and the `checks all-hold` / `not-all-hold` cell rule. Code a532bdd: `outcome_html(check, outcome, code)` writes `verdict evidence holds` etc.; `checks_html` lists a non-holding check first and sets `all-hold` only when every check holds; `style.css:19` withholds the holds color inside `not-all-hold`; `report.html` heads the column "Evidence"; unit tests for both functions and page assertions. |
| M4 | Closed as ruled | Design 5c32052: the `audit.html` row links only when the export holds the report, else shows the hash and says so; the index follows. Code d65d06f: `pages::InExport` predicate, `AuditView::href: Option<String>`, both templates; test `the_audit_report_is_linked_only_when_the_export_holds_it` (an audit `--out` elsewhere, then one to the record). |
| M5 | Closed differently | The ruling asked for the P1 limit restored and no block growing with the final row count. Design 097967a: `claims.show` takes `limit` and cuts each verdict's `key_map` to it with `key_map_count`; `claims.citing_rows` takes `ref, limit` and returns `{"ref","revision","version","rows","row_count","limit"}`; 11.20's bound sentence. Code 8aa395c: `read/claims.rs` `verdict_json` and the rewritten `claims_citing_rows` (one self-join on `claim_keys`); `pages.rs:1276-1340`; `claim.html:54` states the count and names `tm claim citing-rows <ref> --json`; test `the_claim_page_blocks_are_bounded_by_the_limit`. Decisions entry names the bullet it supersedes. See a and c below. |
| M6 | Closed as ruled | Design 541b2ea: section 9's Errors column, one condition. Code 87aa564: `catalog.rs` "output path exists and is not an empty directory", `errors.md` regenerated, `check_dir` unchanged in behaviour (`view_export.rs:45-72`). Decisions entry names the bullet it supersedes. |
| M7 | Closed as ruled | Design df0aa6c: 11.20's URL sentence (`http`, `https`, `mailto` kept; relative and other schemes dropped, text kept). Code e78acf5: `sanitizer()` sets `url_schemes` to the three and `url_relative(Deny)`; test `links_keep_only_http_https_and_mailto_urls` with three kept and eight dropped forms and the scheme set held to three. |
| M8 | Closed as ruled | Design 6473087: item 80 says the block is the report object under 11.20's escaping rule. Code 0aa24a4: `audit.rs:458` `crate::view::script_json(report)`; test `the_audit_page_block_is_the_report_object_under_the_escaping_rule`. |
| N1 | Closed as ruled | Design 641440b; code 2a8c7a5: `SpanView::text_html` is `markdown_inline` of the scanned text; `report.html:11`. |
| N2 | Closed as ruled | c1dab53 and 8e5d23c: the fixture's title, C1's sentence, and C1's review note carry `<script>alert(n)</script>`, the third column is `note<b>`; the sweep over eight pages lacks every raw form; each shown form is asserted where it appears. See the N2 answer below. |
| N3 | Closed as ruled | Design 8f25c35 (item 8); code 4979c03: `bench-index.sh:48-56` captures the runner's line and compares the folded count with `EVENTS` when `TM_BENCH_CHAIN` is set; `set -euo pipefail` at line 22 keeps a runner failure fatal through the `tee`; the runner's line format matches (`index-rebuild.rs:43`). |
| N4 | Closed as ruled | d770bb6: decisions entry records the always-on timing and its cost; no code. |
| N5 | Closed as ruled | ca8bf5a: 11.20's sentence on ticks under an earlier head. |
| N6 | Closed as ruled | Design a87e8cf; code db115c7: `typed_cell(v, emphasized)` keeps the positional text when emphasized; `typed_table` passes the column's or the row's emphasis; two unit tests. |
| N7 | Closed as ruled | 88991ce: 11.20 reads "every parameter of the query under its section 10 name, `null` for one not given, and `{}` for a query that takes none"; `Call::params` doc says the same. |

## The three places beyond the rulings

### a. `claims.citing_rows` takes `ref` and `limit`, no `revision`

Consistent with the design, and nothing the design requires is lost
[Certain]:

- Every mention of citing rows in the design (CUJ 4's claim page, the
  Rebuttal row of the Toulmin table, "computed, not stored", D12, item 83's
  `citing-rows` verb, 11.20's claim row) is about the claim's current
  evidence; none names a revision or an earlier version. Gate B's agent
  `query` dispatches to the section 10 row by name, so it gets the same
  `ref, limit` signature. G10's re-check against a new version moves the
  current verdict's `against` to the new version, and the query follows
  it.
- Section 10 and 11.17 agree: 11.17 says the Claims fold replaces every
  `claim_keys` row for the `(ref, version)` pair on each `claim.checked`,
  the version being the body's first `against`; section 10 reads the pair
  of the current revision's latest verdict, which is the ref's latest
  check, so the rows it reads are that verdict's. One nuance the decisions
  entry overstates: 11.17 deletes per `(ref, version)`, so a superseded
  revision checked against a *different* version leaves its rows in the
  table; they are unreachable through this query (it filters on the
  current version) and harm nothing. The entry's "could not be answered
  from it" is true for a re-check against the same version.
- Key map order: the query orders by `a.rowid`; `claim_keys` is a rowid
  table (`schema.sql:28`, no `WITHOUT ROWID`), the fold deletes then
  inserts in key map order, and nothing in the workspace runs `VACUUM`
  (which may renumber rowids), so rowid order is insertion order [likely].
- The claim itself is left out by `b.ref <> a.ref`; a grouped *other*
  claim by `has_group` on its current revision, as 11.17 says.

One edge, pre-existing on the branch and not in the rulings (N8): when the
*subject* claim's own steps hold a `group`, its key map holds `by` tuples
(11.18.2), and the self-join matches them against other claims' row keys
for the same version; section 10 calls the result "rows another claim
cites", which a `by` tuple is not. 11.17 already applies the reasoning to
the listed claim ("rather than matched by a tuple that happens to equal a
row key"); the symmetric rule for the subject is `version: null` and no
rows. Nit; one `has_group` test on the subject and one section 10 clause.

### b. The recomputed line shows the assertion check alone

Nothing is lost [Certain]: the Checker's `Verdict::outcome` is `Holds`,
`Fails`, or `Error` (`tm-checker/src/verdict.rs:16-23`), the outcome of the
assertion check; `claims.evidence` runs `checker_run` only
(`read/claims.rs:639-642`) and never re-runs the 7.3 evidence-exists
check. So the "combined outcome" the old line showed beside the assertion
was the same word except on `error`, where `assertion` is `None` and the
old line read "no system check (check error (E...))"; the new line reads
"Recomputed now: assertion error (E...)", which is the better of the two.
Every section 11.20 required before this change is on the page
(`claim.html`): sentence, kind, qualifiers; the steps from step 0, each
collapsible with description, cap, true count, and the command; the
emphasis and beyond-cap rows; the recorded assertion and verdict with the
version block, the error row, and the SQL; flags with clearing actions;
reviews; other claims citing these rows; the analysis tree; history and
revisions; review tick boxes. The owner compares the recorded "Assertion"
row of the Verdict table with the "Recomputed now: assertion" line, both
labeled, both carrying `verdict assertion <outcome>`; agreement or
disagreement is read off the two words, and `tm audit` names the cause
(CUJ 8), as the first review accepted.

### c. The bound is `view.rows_per_page`, default 500, per block

- It is the limit the P1 view check set [Certain]: finding 1's option (b),
  "`claims.evidence` gains a `limit` parameter; the page embeds the first
  `view.rows_per_page` rows and states plainly that the rest are available
  through `tm claim evidence --json`". M5 carries the same shape to
  `claims.show` and `claims.citing_rows`.
- 11.19 lists it: `view.rows_per_page`, int, rows, default 500, "1 or
  more", gate A (design line 1103); `settings.rs:151-155` validates with
  `Check::AtLeast(1)` and `rows_per_page()` reads it with the 500 default
  [Certain].
- No other page's query list changed [Certain]: the design diff touches
  the claim row's Sections column (the citing-rows clause) and the report
  row's Sections column (N1, M3 wording); `claims.citing_rows` was already
  in the claim row's Queries column. The one parity-visible change is that
  every claim page now makes the call (a qualitative claim's result has
  `version: null`, `row_count: 0`), which the page-set test asserts.

## The other checks

**M5, a claim whose final table has 100,000 rows** [Certain, by reading
the three functions and the template]:

| Block | Size on the page | What the page says |
| --- | --- | --- |
| `claims.show` | every verdict's `key_map` cut to 500 tuples; `key_map_count` 100,000; `key_map_hash` whole | the key map is not rendered; the count is in the block |
| `claims.evidence` | step 0 and every step at most 500 rows; the final step 500 plus the rows the assertion names beyond the cap (at most two); `row_count` true | "Step k: 100,000 rows (first 500 shown)"; the cap sentence names `tm claim evidence <ref> --json` |
| `claims.citing_rows` | at most 500 rows; `row_count` true | "N rows another claim cites; the first 500 shown, `tm claim citing-rows <ref> --json` returns the rest" |
| `claims.history`, `files.lineage` | per event, per node; not row-bound | unchanged |

The CLI's `--json` for the same query and parameters equals the block:
each entry's `params` carries `limit: 500` explicitly and the page calls
the same function the CLI will (`claims_show`, `claims_evidence`,
`claims_citing_rows`), whose default is the same setting. One gap for the
CLI half (N12): item 83's tree reads `claim show|list|evidence|history|
citing-rows|check REF` with no `--limit` on `show`, `evidence`, or
`citing-rows`, so the CLI as drawn cannot reproduce a page exported under
another `view.rows_per_page`; section 10 gives all three the parameter.

**M1, can a page show less than 11.20 requires without saying so?** No
[Certain]. The claim page's Evidence section is the refusal text when
`claims.evidence` is refused, never empty, and the recorded verdict stays
(the test asserts both). The other page queries are called with `?`, so a
catalog refusal there (none can arise: every ref, report, version, and
file handle a page passes came from a read-interface result on the same
record) would stop the export with the error rather than embed it. The
design sentence is general ("a query a page makes") and the code applies
it to the one query that can be refused; the asymmetry hides nothing, and
either path reports.

**M3, can a scan pair every outcome word with its check?** Yes [Certain].
Outcome words are written by `outcome_html` only, always with the check in
the class; the text beside names it on every page: the claim page's
`<th>Evidence exists</th>` and `<th>Assertion</th>` rows and "Recomputed
now: assertion"; the index and file pages' `checks_html` cell ("evidence
...; assertion ..."); the report page's "Evidence" and "Assertion" column
heads. Drift words ("unchanged", "text drifted"), states, review outcomes,
and flag names are not outcome spans. No page or cell reads a failing or
uncheckable claim as holding: `checks_html` puts the non-holding check
first and `not-all-hold` on the cell (tested for fails, not_checkable,
error, and no check at all; a qualitative claim's one check is its
evidence). Two wording Nits: (N9) the index and file pages head the checks
column "Verdict" (`index.html:20`, `file.html:24`) while 11.20 says a
claim has no overall verdict word; "Checks" matches the class. (N10)
11.20's one-cell sentence names "a report page" among its examples, but
the report page shows the two checks in two columns, each headed with its
check, and colors a green "holds" under Evidence beside a red "fails"
under Assertion; the row text is right ("evidence outcome, assertion
outcome"), so the parenthetical should drop the report page or the report
page should use the one cell.

**M7, any URL form that still passes and should not?** None found. With
`url_schemes` {`http`, `https`, `mailto`} and `UrlRelative::Deny`, an
`href` keeps its URL only when the `url` crate parses it to one of the
three schemes; upper-case `JAVASCRIPT:` (tested), a scheme with embedded
tabs or leading controls (stripped by the URL parser before the scheme
test [likely]), an entity-encoded scheme in a Markdown destination
(decoded by pulldown-cmark before ammonia sees it [likely]), and
protocol-relative, root-relative, plain, and fragment URLs (tested) are
all dropped. ammonia also treats `cite` on `blockquote`, `q`, `del`, `ins`
as a URL attribute under the same policy [likely]; `img` is removed. An
`http` URL to any host is kept, which is the ruling.

**N2, would the escaping test fail for raw markup from every place?** For
the places the ruling named, yes [Certain]: the claim sentence (C1's, on
the claim, index, and report pages), the column name (`note<b>` in the
step tables' heads and the parse spec, swept on all eight pages), the
review note, and the title; also the description, a qualifier, a key
cell, a step description's `>`, the span's current text (the report file
carries C1's script element, and the sweep lacks `<script>alert` on
`reports/T1.html`), and the lineage node's title. Not covered, because the
fixture carries no markup there: a file's `source`, a path, a setting
value, a flag reason, an error message. Those are item 82's to cover; not
re-tabled.

**Each design edit precedes the code that depends on it** [Certain, from
the log order]: M1 40ba599 → d71399d; M3 df93f1c → a532bdd; M4 5c32052 →
d65d06f; M5 097967a → 8aa395c; M6 541b2ea → 87aa564; M7 df0aa6c → e78acf5;
M8 6473087 → 0aa24a4; N1 641440b → 2a8c7a5; N3 8f25c35 → 4979c03; N6
a87e8cf → db115c7. M2, N4, N5, N7 are design or decisions only; N2 is test
only.

**Supersession.** M1, M5, and M6's entries name the 2026-12-01 bullet each
replaces; N7's says its bullet stands. M3, M4, M7, N1 replace no bullet
(the 2026-12-01 list has none on span classes, the audit copy, the URL
policy, or the drift columns). N6's entry changes what the 2026-12-01
scientific-notation bullet says (every number over 20 characters, in
every cell) without naming it (N11, record-keeping).

**Files touched since the review** (15, `git diff --stat ac5d949..HEAD`),
each explained by a ruling: `audit.rs` (M8); `ops/view_export.rs` (M1,
M3, M4, M5, M6, N1, N2); `read/claims.rs` (M5); `view/mod.rs` (M1, M3,
M7, N6); `view/pages.rs` (M1, M3, M4, M5, N1); `static/style.css` (M1's
`.unavailable`, M3); `templates/audit.html`, `index.html` (M4);
`claim.html` (M1, M5); `report.html` (M3, N1); `tm-formats/src/catalog.rs`
and `docs/errors.md` (M6); `scripts/ci/bench-index.sh` (N3);
`docs/decisions.md`; `docs/design/toulmin_v1_design.md`. Nothing the
rulings do not explain.

**Boundaries** [Certain]: nothing under `conformance/checker/`,
`conformance/formats/`, `reference/`, `docs/spec/`, or `tests/scenarios`
is in the diff; `crates/` holds no `tm-cli`; the only `docs/` changes are
the design, the decisions log, and the regenerated error catalog.

## Open items from this pass

| # | Severity | Finding | Design |
| --- | --- | --- | --- |
| N8 | Nit | `claims.citing_rows` on a subject claim whose own steps hold a `group` matches its `by` tuples against other claims' row keys; the symmetric rule to 11.17's listing rule is `version: null` and no rows. Pre-existing on the branch. | Section 10 `claims.citing_rows`; 11.17 |
| N9 | Nit | The index and file pages head the checks cell "Verdict"; 11.20 says a claim has no overall verdict word. | 11.20; `index.html:20`; `file.html:24` |
| N10 | Nit | 11.20's one-cell sentence lists "a report page", which shows two columns and a green evidence "holds" beside a failing assertion; drop the example or use the cell. | 11.20 `reports/T<n>.html` |
| N11 | Nit | N6's decisions entry does not name the 2026-12-01 scientific-notation bullet it changes. | `docs/decisions.md` |
| N12 | Nit | Item 83's `claim show|evidence|citing-rows` carry no `--limit`; section 10 gives all three the parameter, and the G9 parity test needs it to reproduce a page under a non-default `view.rows_per_page`. For the CLI half. | Item 83; section 10 |

## Builder prompt

```
Re-audit of p8-view at 8e5d23c: verdict merge; every Minor and Nit of
the first review is closed (reviews/2026-12-02-p8-view-reaudit.md).
Five Nits from the re-audit, none blocking; land with the CLI half.
Design first, then code, one commit each; log each in docs/decisions.md
and name any 2026-12-01 bullet an entry changes.

N8  Section 10 claims.citing_rows: add "a claim whose own current
    revision's steps hold a group has version null and no rows (its key
    map holds by tuples, not row keys, 11.17)"; read/claims.rs applies
    has_group to the subject before the join; one test with a grouped
    subject.
N9  index.html and file.html: head the checks column "Checks" (the
    cell's class), not "Verdict"; update the view_export assertions if
    any match the header.
N10 11.20: in the one-cell sentence, replace "(the index, a report page,
    a file page)" with "(the index, a file page)" and leave the report
    row's two columns as they are; or make the report page use
    checks_html in one column. Owner's choice; state it.
N11 docs/decisions.md N6 entry: add the sentence naming the 2026-12-01
    gap-decision bullet on scientific notation that it changes.
N12 Item 83: `claim show|evidence|citing-rows REF [--limit N]` (default
    view.rows_per_page), so the CLI reproduces a page's block under any
    setting; the G9 parity test passes each entry's params.limit.

Report: the design diff per item and the decisions entries; the host run
of cargo test -p tm-core for N8 and N9.
```

## Addendum, 2026-12-03

Reviewer session. Scope: the six commits after the re-audit's own commit,
`7d1822f..fb2be04` (`git log --reverse 8e5d23c..HEAD`), each read in full;
the current `read/claims.rs` (`claims_citing_rows`, `current_verdict`,
`has_group`, `revision_content`), `view/pages.rs:1318-1345`, `claim.html`,
`index.html`, `file.html`; the Claims fold's `checked` and `revised`
(`tm-claims/src/fold.rs:238-320`), `ops/claim_check.rs:301-372`,
`ops/claim_update_text.rs`, `ops/claim_supersede.rs`; `schema.sql:28`;
11.17, section 10, 11.20, item 83, runbook section 6; the five new
decisions entries. No test suite and no build ran here, per the request;
the owner reports that the workspace tests (36 in `tm-core`), clippy, and
CI passed, recorded as reported by the owner.

| # | State | Evidence |
| --- | --- | --- |
| N8 | Closed as ruled | Design edc6c6c: section 10's row gains `applies` (false for a claim whose own current revision's steps hold a `group`, with `version` null, `rows` `[]`, `row_count` 0; true otherwise, a claim with no key map included); 11.20's claim row says the section states the query does not apply and never shows an empty list. Code 1cebe09: `read/claims.rs:530` `applies = !has_group(revision_content(current_revision))` before the join, `version` forced `None` when it does not apply, so the join (`if let Some(version)`) never runs; `pages.rs:1340` reads `applies` off the same value it records; `claim.html:54` shows the not-applicable text in the `!citing_applies` branch, before the `citing.is_empty()` branch. Test `a_grouped_claim_gets_no_citing_rows_and_the_not_applicable_text`: C4 groups by `gene_id`, its `by` tuple `G1` equals a row key, it gets `applies` false and no rows, C2's rows still name C3 alone, the page carries the text and no count, table, or "None.", and the `tm-data` entry carries `applies` false. Decisions entry present; it says no 2026-12-01 bullet changes (the citing-rows bullet was M5's to supersede) [Certain]. Answers below. |
| N9 | Closed as ruled | f6ac893: `index.html:20` and `file.html:24` head the column "Checks"; the page test asserts `<th>Sentence</th><th>Checks</th>` on both pages and no `<th>Verdict</th>` on either. 11.20 names no heading, so no design edit; decisions entry present [Certain]. |
| N10 | Closed as ruled | d92f486: 11.20's one-cell sentence reads "(the index, a file page; the report page shows the two checks in two columns, each headed with its check)"; no code change; decisions entry states the owner's choice was the wording, not the one cell [Certain]. |
| N11 | Closed as ruled | 9f71c12: the N6 entry gains a "Supersession" paragraph quoting the 2026-12-01 scientific-notation bullet (`docs/decisions.md:1856`, text matches) and stating what of it stands (threshold, 15 digits, `title`, `tm-data` positional) and what changes (emphasized cells) [Certain]. |
| N12 | Closed as ruled, nothing built | fb2be04: one runbook section 6 row names the gap (item 83's three verbs carry no `--limit` while section 10 and every claim page pass `limit`), where it surfaces (P8, p8-cli, item 83's `claim` verbs and the G9 parity test), and the fix (`[--limit N]` on `claim show`, `claim evidence`, `claim citing-rows`, default `view.rows_per_page`; the parity test passes each entry's `params.limit`; item 83 edited when the verbs are built). Enough to act on. Item 83 is unchanged (the design diff touches lines 706, 1124, 1127 only); no CLI file exists or is touched; decisions entry present [Certain]. |
| Order | Holds | edc6c6c (design) precedes 1cebe09 (code) for N8; N9 is code and test with no design dependency; N10, N11, N12 are design or decisions only [Certain, log order]. |
| Files | All explained | Ten files in `git diff --stat 8e5d23c..HEAD`: `read/claims.rs`, `view/pages.rs`, `claim.html` (N8); `index.html`, `file.html` (N9); `ops/view_export.rs` (N8 and N9 tests only, +145); `docs/design/toulmin_v1_design.md` (N8, N10; three lines); `docs/design/runbook-to-p1.md` (N12; one row); `docs/decisions.md` (N8 to N12; 30 lines, all five entries read); `reviews/2026-12-02-p8-view-reaudit.md` (the re-audit itself, 7d1822f). Nothing the rulings do not explain [Certain]. |
| Boundaries | Hold | Nothing under `conformance/checker/`, `conformance/formats/`, `reference/`, `docs/spec/`, or `tests/scenarios` is in the diff; `crates/` holds no `tm-cli`; `docs/errors.md` and `catalog.rs` are untouched [Certain]. |
| Tests | As reported by the owner | Workspace tests (36 in `tm-core`), clippy, and CI passed on the host; each new decisions entry says the page tests link DuckDB and only `cargo check --all-targets`, clippy, and `cargo fmt --check` ran in the sandbox. Not run here. |

### The N8 questions

**Can a grouped subject claim still get citing rows by any path?** No
[Certain]. `claims_citing_rows` is the only reader of `claim_keys` in the
workspace outside the fold (`grep claim_keys`: `fold.rs`, `apply.rs` doc,
`schema.sql`, `read/claims.rs`, a comment in `tm-files/parse.rs`, and the
`tm-claims` tests); in it `applies` is computed first, `version` is `None`
when it is false, and the join and every `rows`/`row_count` write sit
under `if let Some(version)`. The page reads `rows` and `applies` off that
one result.

**Can a row-keyed subject be matched against a grouped claim's `by`
tuples from the other side?** The join matches them, the listing does not
count them [Certain]: for each matched `b.ref`, `listed` holds `None` when
`has_group` is true on the other claim's current revision
(`read/claims.rs:577-592`), so nothing is pushed onto that tuple's
`claims`, and `flush` counts a tuple only when its `claims` is non-empty.
The new test asserts it directly: C4's `by` tuples equal C2's and C3's
row keys, and C2's rows name C3 alone.

**Can the guard (current revision's steps) and the key map (latest check
for `(ref, version)`) disagree?** Not through section 9 [Certain]. Only two
ops create a revision: `claim.add` and `claim.update_text`; each commits
the `claim.revised` (or the first revision) and its `claim.checked` in one
batch (`claim_update_text.rs:74-80`, `claim_add.rs:343`), and
`update_text` copies the content and replaces the sentence only
(`next = content; next.sentence = span.text`), so `steps` never change
across a ref's revisions and `has_group` is the same on every revision.
`tm claim check REF` checks the current revision only
(`claim_check.rs:355-372`), so the latest check of a ref is always of its
current revision, and `current_verdict` reads that revision's latest
verdict, whose `against[0]` is the version whose `claim_keys` rows the
fold last wrote. On the other side, a claim's `(ref, v)` rows may be from
an earlier check against a different version than its current verdict's,
but its grouping is the same on every revision, so the guard is right for
those rows too. The one path to a disagreement is a record whose events
the Core did not write (a hand-written `claim.checked` whose `key_map`
holds `by` tuples under a revision whose steps hold no `group`); that is
not a case the design admits, and no fix is needed. Were one wanted, the
smallest is to decide the subject's `applies` from the verdict's own
revision (`VerdictRow::revision`, already loaded) instead of
`row.current_revision`; the other side would need a `revision` column on
`claim_keys`, a schema version bump, and is not worth it.

**Does the page distinguish "does not apply" from "no other claim cites
these rows"?** Yes [Certain]. `claim.html:54` tests `!citing_applies`
first and writes "This section does not apply to a grouped claim: after a
`group`, the key map holds `by` tuples, not row keys ..."; only when it
applies and `rows` is empty does it write "None."; otherwise the count and
table. The test asserts the first form is present and the other two
absent on C4's page, and that C2's page lacks the first. One observation,
not a finding: a claim with `applies` true and no key map (a qualitative
claim, `version` null) also reads "None.", which is true of it and is the
pre-existing behaviour the ruling kept ("a claim with no key map
included").

**Is the `tm-data` item equal to what the read interface returns?** Yes
[Certain]: `pages.rs:1320-1324` calls `claims::claims_citing_rows(core,
claim_ref, Some(limit))`, records `Ok(citing_json.clone())` with
`params {"ref", "limit"}`, and renders from the same `citing_json`;
`applies` is a result field, not a parameter, so `params` is unchanged
and the CLI's `--json` for the same `ref, limit` will carry it.

### Verdict

**Merge.** N8 to N12 are closed as the owner ruled, each design edit
before its code, every touched file explained, the boundaries intact,
and nothing built for the CLI half. Nothing stays open; no builder prompt.

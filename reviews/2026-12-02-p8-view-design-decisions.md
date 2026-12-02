# Design review: p8-view at 5f6bd9f (the static view, first half of P8)

Reviewer session, 2026-12-02. Scope: the eleven commits after the p7-core
merge, `97042f8..5f6bd9f`: three design commits (11.20, items 8, 19a, 76,
88, 90, section 9's `view.export` row, the Verification Plan row, three
runbook rows), the action file's conformance cases and Python cross-check,
the rebuild instrumentation, the static view, and its four test fixes and
the ammonia pin.

Read in full: `docs/design/toulmin_v1_design.md`; `docs/decisions.md`'s
three new entries (2026-12-01 and 2026-12-02) and the headings of the rest;
runbook section 6; `docs/design/view-read-interface-check.md`; the branch's
design diff; `crates/tm-core/src/view/{mod,pages,actions}.rs`, the six
templates, `static/actions.js`, `static/style.css`, `askama.toml`,
`ops/view_export.rs`; the diffs of `index/mod.rs`, `examples/index-rebuild.rs`,
`bench-index.sh`, `read/claims.rs`, `lib.rs`, `deny.toml`, `Cargo.toml`;
`tm-formats/src/action_file.rs`, `reference/formats/action_file.py`, the 28
cases under `conformance/formats/action_file/`, `tests/conformance.rs` and
`test_formats.py`; the read-interface JSON shapes the pages read
(`read/{files,claims,reports,flags,audit}.rs`, `settings.rs`,
`ops/report_check.rs`); P7's `audit.rs` where it writes `audit.html`.

Per the request I ran no test suite and no build. I ran one probe: a
two-page copy of the review form and `static/actions.js` opened from
`file://` in headless Chromium (Playwright), to see whether ticks share local
storage across claim pages and whether a planted storage value reaches the
page. CI green is recorded here as reported.

**[Certain]** means I read or ran it this session. **[likely]** is an
inference from code read and not run.

## Verdict

**Merge.** No Blocker and no Major. Eight Minors, each a design sentence or a
small test, none foreclosing the CLI or gates B to D; seven Nits. The two
Minors to land before the CLI half starts the G9 parity test are M1 (the
error form of a `tm-data` entry) and M3 (the span class the G1 scan needs).

## Findings

| # | Severity | Finding | Design | Commit |
| --- | --- | --- | --- | --- |
| M1 | Minor | A failed `claims.evidence` is embedded as `result: {"error": <11.12 object>}`. 11.20 says `result` is "the exact JSON that query returned"; a refused query returned none, so the G9 parity test has no CLI value to compare it with, and the shape is the builder's. The page does say so ("The evidence could not be recomputed: ..."), so nothing is hidden. Needs one 11.20 sentence: when a page's query is refused with a catalog error, the entry's `result` is `{"error": <the 11.12 object>}`, the page states the refusal where the section would be, the export goes on, and the parity test compares it with the CLI's `--json` error object for the same call. | 11.20; section 10 `claims.evidence`; G9 | 5178894 |
| M2 | Minor | Section 9's `view.export` row says the only library calls are the read interface, but `ops/view_export.rs` reads the chain head through `Record::head()` and copies the audit report by reading `<record>/audit/<hash>.{html,json}` from the record directory (`view_export.rs:116,136`). Both are needed (11.20 as edited asks for the head and the copy) and neither opens the index or a library from `view/`; the row should list them, or `audit.last` should also return the report's absolute source path so the Core copies through a stated interface. | Section 9 `view.export`; 11.20; item 78 | 97042f8, 5178894 |
| M3 | Minor | G1 and 7.3: on C2 (evidence holds, assertion fails) the two words are both `<span class="verdict holds">` and `<span class="verdict fails">`. Every place that shows them labels them in text ("Evidence exists" row, "evidence holds; assertion fails" cell, two columns on the report page), so a reader of the claim page is not misled; on the index the first word in a failing claim's Verdict cell is a green "holds", which a skim can take as the claim holding, and item 82's `holds_scan.rs` cannot pair a word with its check from the class alone. Smallest change: the span's class names the check (`verdict evidence holds`, `verdict assertion fails`), with the 11.20 sentence "A page never shows an outcome word without the name of its check, in the text beside it and in the span's class, so a reader and the G1 scan pair each word with its check; a claim has no overall verdict word." | G1; 7.2; 7.3; 11.20 | 5178894 |
| M4 | Minor | 11.20 (as edited) says the audit link "resolves in every export". It does not when the last audit was written with `tm audit --out OTHER`: item 80 then writes the report under `OTHER/audit/`, not the record, and `copy_audit_report` silently skips (`view_export.rs:118`). The page then links a file that is not there and says nothing. Either the sentence is qualified and the page says "report not in this export" when the copy found no source, or `tm audit --out` also writes the record's copy. | 11.20 `audit.html`; item 80; section 10 `audit.last` | 97042f8, 5178894 |
| M5 | Minor | `claims.show` returns every verdict's whole `claim.checked` body, `key_map` included, and the claim page embeds it in `tm-data` and then repeats the key map as the `keys` parameter of `claims.citing_rows`. The P1 view check (finding 1) gave `claims.evidence` a `limit` so a claim over a large final table does not embed every row; the key map is one tuple per final row, so the page is unbounded again, twice. 11.17 says `claims.show` reads "SQL, steps, hashes, versions, and error" from the body, not the map. Options: `claims.show` omits `key_map` (keeps `key_map_hash`) and `claims.citing_rows` takes `ref` as an alternative to `keys`, reading `claim_keys`; or 11.20 states that the claim page carries the key map and the parity test accepts it. The first is a section 10 change and the owner's call. | Section 10 `claims.show`, `claims.citing_rows`; 11.17; `view-read-interface-check.md` 1 | 5178894 (relies on P7's `claims_show`) |
| M6 | Minor | `E8001` "output directory not empty" is also returned for a `DIR` that exists and is not a directory (`view_export.rs:42`). Under the 2026-11-27 one-condition rule (11.12) that is a second condition on one code, the rule the P7 review applied to four other codes. Smallest: the row's Errors column reads "`E8001` output path not an empty directory (absent or `audit/`-only is accepted; a file, or any other entry, is refused)", so the catalog row states the condition the code is used for. | 11.12; section 9 `view.export` | 97042f8, 5178894 |
| M7 | Minor | The sanitizer test holds the tag list to the twelve elements and checks a `javascript:` link, but not a `data:` link, which the owner's ruling named. ammonia's default scheme list excludes `data` [likely], so the behaviour is right; the test does not say so. The configuration also leaves `url_relative` at ammonia's pass-through default, so a protocol-relative `[x](//host/p)` survives as a link (a navigation on click, not a resource load; "no external resources" holds). Add `data:` and `//host` to the test; consider `UrlRelative::Deny` since no owner prose needs a relative link. | 11.20; 4.4 Browser row | ded9c28 |
| M8 | Minor | P7's `audit.html` (`audit.rs:455`) writes its `tm-data` block as the report object with `</` written `<\/`; 11.20 as edited on this branch says every `tm-data` block is a list of `{query, params, result}` with every `<` written `<`, and item 80 points at 11.20 for the block. The export copies that page into `DIR/audit/`, so one page of the export now disagrees with the rule. Smallest: `audit.rs` uses `view::script_json`, and item 80 says the audit page's block is the report object, not a call list. | 11.20; item 80 | 97042f8 |
| N1 | Nit | The report page renders the recorded sentence as Markdown (`markdown_inline`) and the current text as escaped plain text, so the two columns a reader compares for drift render differently (`Gene *X*` in italics beside `Gene *X*` raw). Both are owner-written; render both the same way. | 11.20 `reports/T<n>.html`; 11.22 | 5178894 |
| N2 | Nit | The escaping test's fixture puts markup in a `str` key cell, the file description, a qualifier, and a step description's `>`, and checks the `tm-data` and `tm-review` blocks. It would not catch raw markup in a claim sentence, a span's current text, a column name, a review note, a title (checked only for `<em>`), a source, a path, a setting value, or a lineage title. Until item 82's scenario tests exist, this test stands for 11.20's rule; one claim sentence, one column name, and one review note carrying `<b>` would make it stand for the rule. | 11.20 | cd8dd3a, 53b51a5 |
| N3 | Nit | `bench-index.sh` reuses `TM_BENCH_CHAIN` when `record.json` exists, without checking that the chain holds `EVENTS` events; a host run against a smaller chain passes the budget trivially. The runner prints the folded count; the script could compare it. CI never sets the variable, so the CI result is unchanged. | Item 8 | 39fca2f |
| N4 | Nit | The phase timing is always on: `fold_after` now calls `fold_after_timed`, so every rebuild and every incremental `sync` takes two `Instant::now()` per event. Against 27 microseconds per event it is noise [likely], but the bench now measures the instrumentation with the rebuild. | Item 76 | 39fca2f |
| N5 | Nit | Ticks are kept under `tm-actions:<chain_head>` and never removed except by the page's "Clear every tick" for that head; every export at a new head leaves the old key behind. Harmless; worth one sentence in 11.20 or the user guide. | 11.20 | 5178894 |
| N6 | Nit | A number longer than 20 characters is shown at 15 significant digits with the positional text in `title`, emphasized assertion cells included; a reviewer comparing an emphasized cell with a 34-digit `expected` by eye sees a rounded value. 11.6 permits the notation; the emphasized column could keep the positional text. | 11.6; 11.20 | 5178894 |
| N7 | Nit | 11.20 says `params` holds "the parameters used"; the pages write every optional parameter with an explicit `null`. Consistent with "empty when the query takes none" and better for the parity test; make the sentence say "every parameter of the query, `null` when not given". | 11.20 | 97042f8, 5178894 |

## The eleven items

### 1. Decisions the builder made without guidance

Each listed decision, checked against the design:

- **Which strings go through the sanitizer.** Sentence, qualifiers, title, description, source, review note: rendered as CommonMark, cleaned by ammonia without `img`, links `rel="noopener noreferrer"`. Everything else from the record or a file is escaped text. Consistent with 11.20 ("the viewer's Markdown sanitizer for every owner- or agent-written string") and 4.4's Browser row; escaping the rest is stricter than the sentence and safe. One inconsistency is N1 (the report page renders the two drift columns differently). Forecloses nothing: gate D inherits the sanitizer by 4.4 [Certain].
- **Scientific notation above 20 characters, positional text in `title`.** 11.6 says a page may display scientific notation and `tm-data` keeps the positional form; `typed_text` leaves the value as is [Certain]. N6.
- **`claims.list`'s verdict summary gains `error`.** Section 10 says "verdicts"; 7.3 says an error outcome is shown with its code; the summary needed the code for the index, report, and file pages. Consistent; the CLI's `--json` is the same function, so parity holds [Certain].
- **`citing_rows` from the verdict's first `against` and its `key_map`.** 11.17 files `claim_keys` under the body's first `against` entry; skipped on a null key map; the claim itself is left out. Consistent. The size consequence is M5.
- **A failed `claims.evidence` as `{"error": ...}`.** Right to keep the export going (CUJ 4 is one export for a whole review); the shape needs its sentence: M1.
- **Explicit-null params.** N7.
- **The exporter's page iteration** from the index page's `files.list`, `claims.list`, `reports.list` results, with a report's path handed from `reports.list` so the report page makes only its two calls. Consistent with 11.20's Queries column and item 78 [Certain].
- **Flag grouping** by kind (flags, then labels) then name. 11.20 says "grouped by kind"; section 10 says kind is `label` or `flag`. Consistent.
- **The `E8001` definition.** M6.
- **Tick boxes in local storage per chain head, `tm-review` block.** 11.20 was edited first to say so [Certain]. The probe: Chromium shares storage across `file://` claim pages (a tick on C1 shows as count 1 on C2; both ticks reach one file), so the design's sentence holds in the browser the owner is likeliest to use; Firefox scopes `file://` storage by directory, and every claim page is under `claims/`, so it holds there too [likely]. Gate D's live viewer serves pages from one origin, so nothing here forecloses it.
- **Assets under `DIR/static/`.** 11.20 edited to say so [Certain].
- **The audit report copy.** M4.

Decisions the builder did not list:

- `Record::head()` for the chain head and a direct read of `<record>/audit/` for the copy: M2.
- `claims.show`'s whole verdict body, key map included, in `tm-data`, and the key map again in `citing_rows`'s params: M5.
- The report page's two drift columns rendered differently: N1.
- The sanitizer's URL policy beyond `img` and `rel`: relative and protocol-relative URLs pass; `data:` is refused by ammonia's default scheme list but untested: M7.
- `index.html` lists every claim, report, and file with verdict, counts, and title, and the last audit's summary, beyond 11.20's "counts, open flags with next commands, current settings, links". Consistent (they are the links) [Certain].
- The claim page shows `claims.evidence`'s recomputed assertion and verdict ("Recomputed now") beside the recorded verdict. Section 10 lists "assertion result" in the query's return; showing it is consistent, and both are labeled. If the two differ (data changed since the check), the page shows both without a sentence saying they differ; `tm audit` is the place that explains it (CUJ 8). Acceptable.
- The review note input is capped at 2,000 characters (`maxlength`). 11.16's `note` is any string. Harmless; the CLI's `tm claim review --note` has no cap, so the two paths differ by a limit the design does not name. Nit-level; not tabled.
- The claim page reads `view.rows_per_page` from the Core's settings rather than from `settings.show`'s result. The limit is a parameter, not a page value; consistent with section 10's default.
- The review form's "no review" radio removes the tick; "Clear every tick" clears the head's key. Fine.
- `Error::Render` with no catalog code; listed in decisions, not in the request. A template that does not render is a build defect, not a user condition; fine.

Nothing listed or unlisted forecloses the CLI (every page value comes from a read-interface JSON the CLI will print) or gates B to D (the sanitizer, the action file shape, and the `tm-review` block are what gate D's viewer and gate B's `apply` extend) [Certain].

### 2. Each page against 11.20, fed only through the read interface

Checked page by page against the Sections column and the JSON each read function emits [Certain]:

- `index.html`: counts, open flags (kind `flag`) with next commands, settings with default and set-by, links; plus claims, reports, files, last audit. Six calls in 11.20's order.
- `reports/T<n>.html`: spans in file order (`reports.spans` returns `drifts(core, Some(handle))`, which orders by line then position per the P7 work) with ref, recorded sentence, current text, drift word; beside each the claim's verdict, assertion outcome, and flags from `claims.list` (by report). Two calls.
- `claims/<ref>.html`: sentence, kind, qualifiers; step 0 then every step, each `<details>`, with description, true count, `tm claim evidence <ref> --json` named; emphasis on the final step only from `emphasized_rows` and `emphasized_columns`; beyond-cap rows labeled "row N of M"; the `steps: null` title "Step 0: the cited rows"; verdict with the version block, SQL, error; flags with clearing actions (claims.show's flags carry `next`, the P1 check's option b); reviews; other claims citing these rows; the tree (one `registered_input` node); history and revisions; review tick boxes. `claims.show`, `claims.evidence`, `claims.citing_rows` (when a key map exists), `claims.history`, `files.lineage` per cited version.
- `files/<file>.html`: title, description, source; attributes; flags and labels on the file and its versions; per version fingerprint, origin, content label, size, kept, decompressed fingerprint, panels, event, and the claims citing it from `claims.list` (by cited version); parse spec with columns, scales, missing tokens, fingerprint. 11.20 names no rows for this page, which is why the test stopped looking for a cell (beeb147) [Certain].
- `flags.html`: every flag and label grouped. One call.
- `audit.html`: the summary, counts, and the link. One call.

Every key the pages read exists in the emitting function (`panels`, `kept`, `cited_count`, `attributes.*`, `parse_spec.spec`, `drift`, `state`, `emphasized_rows[].position`, `beyond_cap[].role`, `verdict`, `error`, `nodes[].{kind,path,title,file,fingerprint,labels}`, `counts`, `path`, `set_by`, `default`) [Certain]. No module under `view/` names `core.index`, `core.record`, a library crate's functions, or the parse cache; the two direct touches are in `ops/view_export.rs` (M2) and `pages.rs:1246` reads the settings value [Certain].

### 3. Untrusted text

Walked every landing [Certain]:

- **HTML text.** Askama's HTML escaper on every `{{ }}` (the test accepts its `&#62;`); the hand-built fragments (`typed_table`, `outcome_html`, `typed_cell`, the muted spans) go through `audit::escape`, which escapes `& < > " '`. Column names, types, cells, SQL, reasons, next commands, paths, handles, citation words, assertion words, step descriptions, error text: escaped.
- **Attributes.** `href`, `title`, `data-ref`, `data-revision`, `class`: askama-escaped or `escape`d; `typed_cell`'s `title` is `escape`d. Hrefs are built from handles the read interface returned; `claim_link` and the tree node use the handle text unparsed, so a malformed handle would make a dead link, never an attribute break.
- **URLs.** Only Markdown links carry an author URL; ammonia's scheme list drops `javascript:` (tested) and `data:` (default list, M7); relative URLs pass (M7). `<link>` and `<script src>` are relative paths the exporter wrote.
- **`tm-data` and `tm-review`.** `script_json` writes `<`, `>`, `&` as `\u` escapes over serde's output, so `</script>`, `<!--`, and `<script>` are data; the test decodes the block back and checks no raw character remains. `tm-review` carries an ID, a time, a ref, and an ID.
- **Local storage.** Key `tm-actions:<chain_head>` from the `tm-review` block. Values read back reach the page only as `input.checked`, `input.value` (the note), and `textContent` (the count); the probe planted `<img onerror>`, `<b>`, and `<script>` in a stored item and reloaded: the note field's value is the raw text and the document holds no `<img` and no `<script>alert` [Certain]. The download serializes storage to JSON; `tm apply` validates it (`E8103`).
- **Markdown.** pulldown-cmark passes raw HTML through; ammonia removes it (comments stripped, `script` and `style` content dropped, event handlers dropped: tested).
- **Network.** No `url(`, no `@import`, no `fetch`, no absolute URL in the script or sheet (tested); the pages link one sheet and one script by relative path; no `img`. Nothing loads from the network. A Markdown link navigates on click only.
- **The script** builds `{actions: 1, exported_at, chain_head, items: [{op: "claim.review", ref, revision, outcome, note?}]}` and nothing else; `actions.rs`'s test holds that shape to `tm-formats`' validator.

Can a value change the page or end a block? No: a cell, title, sentence, or path with markup, quotes, `</script>`, or `<!--` is escaped as text, sanitized as Markdown, or `\u`-escaped in the blocks. The one way a value shapes the page is a Markdown link's target, bounded by ammonia's scheme list (M7).

**The escaping test** (`view_export.rs`, after cd8dd3a and 53b51a5): both host failures were fixture and expectation errors (a `<b>` in a `dec` cell is `E3102` by 11.7, so the markup moved to the `str` key; C2's evidence holds and its assertion fails, as 7.3 and 11.18.3 say), not view defects [Certain]. Would it still fail if raw markup appeared on a page? For the key cell `G3<b>`: yes, on every page (`lacks(page, "G3<b>")` over the five pages). For the description and the qualifier: yes, on the file page and C1. For a step description's `>`: yes. For a claim sentence, a span's current text, a column name, a review note, a title, a source, a path, a setting, or a lineage title: no, the fixture carries no markup there (N2). The block check (`no raw < > &` in `tm-data` and `tm-review`) would fail for any value in any block.

### 4. The sanitizer and RUSTSEC-2026-0533

- Pin: `Cargo.toml` `ammonia = "=4.2.5"`; the lock changed one entry [Certain].
- No ignore entry: `deny.toml`'s `ignore` holds RUSTSEC-2026-0595 only [Certain].
- The test (`the_sanitizer_allows_no_integration_point_or_raw_text_element`) asserts none of the twelve named elements is in `sanitizer().clone_tags()` and that a nested MathML/SVG input with `title`, `style`, `textarea`, `script`, `noscript`, and three handlers comes out with none of them and with `<em>ok</em>` [Certain].
- Links: `javascript:` tested; `data:` not tested, refused by ammonia's default scheme list [likely]; protocol-relative passes (M7).

### 5. The `tm-data` block

Layout: a JSON list of `{query, params, result}` in call order, as the section 6 row and 11.20 (edited first) say [Certain]. Each `result` is a `.clone()` of the value the read function returned (`files_list`, `claims_list_json`, `reports_list`, `audit_last`, `settings_show`, `reports_spans`, `claims_show`, `claims_evidence`, `claims_citing_rows`, `claims_history`, `files_lineage`, `files_show`); `flags.list` is `Flag::to_json` over `flags_list`'s `Vec<Flag>`, the one JSON rendering that struct has, so the CLI will print the same [Certain]. The one entry that is not what a query returned is the failed `claims.evidence` (M1). Can a page then show less than the design requires without saying so? No: the page states the refusal in the Evidence section and still shows the recorded verdict; the step tables are the part missing, and the text names the error [Certain].

### 6. G1 and 7.3

`outcome_html` writes "holds" for `holds` only; `error` carries its code; `None` is "no system check" (7.2's qualitative row); the recorded verdict's code comes from the body's `error`, the summary's from the new `error` member. The count-free description is `checker.describe_steps`'s (section 10); the claim page shows `claims.evidence`'s descriptions, which carry counts the Checker computed, and shows them beside the true row count [Certain]. The accepted case (evidence holds, assertion fails) is M3: the reader of the claim page sees two labeled rows and the `assertion fails` flag; the index reader sees "evidence holds; assertion fails" with a green first word; the G1 scan cannot pair word and check by class. The smallest change and its sentence are in M3.

### 7. `view_export.rs`

- **Directory rule.** `check_dir`: absent is fine; a non-directory is `E8001` (M6); any entry but a directory named `audit` is `E8001` with the entry named. Then `create_dir_all`, `static/`, index, flags, audit, reports, claims, files, the audit copy. Matches the section 9 row as edited [Certain].
- **The audit report's path.** `audit.last` returns `audit/<report_hash>.html`; the page links `<prefix>audit/<hash>.html`; the copy reads `<record>/audit/<hash>.{html,json}` when `DIR/audit/` lacks them (M2, M4) [Certain].
- **Same record, same bytes?** No: `exported_at` is the command's time and is written into `index.html` and every claim page's `tm-review` block, so two exports of one record differ there [Certain]. Everything else is deterministic [likely]: serde_json preserves insertion order, the view uses `BTreeMap` only, and the read functions order their rows; two exports with the same `at` would be byte-identical. 11.20 asks for `exported_at` on the page, so this is by design.

### 8. The action file

The 28 cases, `action_file.rs`, and `action_file.py` agree on every outcome, code, and field by construction of the tests (CI green, as reported), and by reading: both check the file's four members (absent first in order, then unknown members in canonical UTF-16 order), then values in order, then each item (object, `op` one of three, held-back ops as `op` alone, a review's members then `ref`, `revision`, `outcome`, `note`); Python treats `bool` as not an integer and a negative as not a version, matching Rust's `as_u64` [Certain]. Every code is `E8103` for a shape fault, the one condition 11.15 states for it; `E1001`/`E1003` stay with the I-JSON level, which the cases leave to `canonical/`. `S4.12` as a review ref is valid on both sides, as 11.16 says the ref form holds in every gate. Item 90's `expect` shape (`{"valid": true, "items"}` or `{"code","field"}`) is what the cases carry. Nothing under `conformance/checker/` or any existing `conformance/formats/` case changed [Certain, diffstat].

### 9. The index bench instrumentation

`rebuild` returns `rebuild_timed(...).events`, so its result and signature are unchanged; `Phases` splits carry, scan, fold, sync, rename, the scan and the fold measured apart inside the one interleaved pass as item 76 (edited) says; the runner prints a second line; `bench-index.sh` times the runner as before and reads nothing from its output, so the CI result is unchanged apart from the always-on timing cost (N4). `TM_BENCH_CHAIN` unset: the script generates into its temporary directory exactly as before [Certain]. Set: reuse when `record.json` exists, else generate into it and leave it (N3).

### 10. Section 6

Three rows marked done on this branch, each done as the row says: the action file's cases and cross-check (item 90, item 88, run by both tests); the `tm-data` list; the rebuild phases and `TM_BENCH_CHAIN`, with the per-event cost left alone under the row's own condition [Certain]. The rows left for the CLI half are untouched: section 12's `table describe` and `table preview --steps` (not added), `--cited-keys` (still in 11.23, not in item 83), the Verification Plan's Scenario row (still "eight item 82 tests"), the dec-column guidance for `getting-started.md` [Certain].

### 11. Boundaries

The view is in `tm-core`; it names `tm_claims::claim::{Kind, State}`, `tm_files::Level`, and `tm_formats` types for their `as_str` and parsers and calls no library function; `view.export` takes `&OwnerCap` and writes nothing to the record; no library gained a dependency on another. `conformance/checker/`, `reference/checker/`, `docs/spec/`, `crates/tm-cli`, and `tests/scenarios` are not in the diff; no existing `conformance/formats/` case changed; `tm-core`'s three new dependencies are item 1's [Certain].

## Builder prompt

```
Review of p8-view at 5f6bd9f: verdict merge, eight Minors, seven Nits
(reviews/2026-12-02-p8-view-design-decisions.md). Land M1 and M3 before
the CLI half's parity and holds-scan tests; the rest with it. Design
first, then code, one commit each; log each in docs/decisions.md.

M1  11.20: add the sentence for a refused page query: the tm-data entry's
    result is {"error": <the 11.12 object>}, the page states the refusal
    in that section, the export goes on, and the G9 parity test compares
    the entry with the CLI's --json error object for the same call.
M2  Section 9 view.export row: list the two calls beside the read
    interface (Record::head for the chain head; the copy of the last
    audit's report files from the record's audit/ directory), or make
    audit.last return the report's source path and copy through it.
M3  view/mod.rs outcome_html takes the check name and writes
    class="verdict evidence holds" / "verdict assertion fails" (and
    not-checkable, error); 11.20 gains: "A page never shows an outcome
    word without the name of its check, in the text beside it and in the
    span's class, so a reader and the G1 scan pair each word with its
    check; a claim has no overall verdict word." Update the view_export
    test's expected strings.
M4  11.20 audit.html: say what happens when the record holds no copy of
    the last report (tm audit --out OTHER): the page says the report is
    not in this export, and copy_audit_report records it in Written; or
    item 80 has tm audit --out also write the record's copy. Owner's
    choice; state it.
M5  Owner decision needed: claims.show returns the whole verdict body
    (key_map included) and the claim page repeats the key map as
    citing_rows's keys, so the page is unbounded in the final row count.
    Options: (a) claims.show omits key_map (keeps key_map_hash) and
    claims.citing_rows takes ref as an alternative to keys, reading
    claim_keys (section 10, 11.17); (b) 11.20 states the claim page
    carries the key map. Do not change code before the ruling.
M6  Section 9 view.export Errors column: "E8001 output path not an empty
    directory (absent, or holding only audit/, is accepted; a file, or
    any other entry, is refused)", so the code's one condition is stated.
M7  view/mod.rs test: add a data: link and a //host link to the Markdown
    sanitizer test (both must not survive as hrefs); set
    url_relative(UrlRelative::Deny) unless the owner wants relative
    links in prose; state the URL rule in 11.20 in one sentence.
M8  audit.rs html(): write the tm-data block through view::script_json;
    item 80: say the audit page's block is the report object (not a
    call list) written under 11.20's escaping rule.
N1  report page: render the current text with markdown_inline as the
    recorded sentence is, or render both escaped; say which in 11.20.
N2  view_export test fixture: put <b> in one claim sentence, one column
    name, and one review note so the escaping test covers the values
    the sentence of 11.20 names.
N3  bench-index.sh: after the runner, compare the folded count with
    EVENTS and fail on a mismatch when TM_BENCH_CHAIN is set.
N4  Note in the decisions entry that the timing is always on and its
    cost per event; no code change unless the bench moves.
N5  11.20 or docs/user: one sentence that ticks for earlier chain heads
    stay in the browser until cleared there.
N6  typed_cell: keep the positional text for an emphasized column, or
    say in 11.20 that emphasized cells may be shown in scientific
    notation too.
N7  11.20: "params holds every parameter of the query, null when not
    given; {} for a query that takes none."

Report: the design diff per finding, the decisions entries, and the
host run of cargo test -p tm-core (the view tests link DuckDB).
```

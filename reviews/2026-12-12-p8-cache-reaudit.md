# Re-audit: p8-cache at db19a2a (the owner's 2026-12-12 rulings on M1, m1 to m3, and the six Nits; three test-only fixes)

Reviewer session, 2026-12-14. Read first, as asked:
`reviews/2026-12-12-p8-cache.md` (written at cd6b3c2, committed as
09bcc22); then the nineteen commits `09bcc22..db19a2a` in order (`git log
--reverse`): 69bcf43 (decisions A and B, the runbook row), 5a8dc9a (M1
design), 92f75e2 (m1 design), 218625b (m2 design), 1c58812 (m3 design),
d57222b (n1), db93553 (n2), dad1fa5 (n4 design), 8387d2e (n5), 922a15a (M1
code), 19d1741 (m1 code), a9d7734 (n3), f8420a7 (m2 code), 5474095 (m3
test), 0cf2e15 (n4 code), 0c337bc (n6), dcd5dc4, d8cd7b0, db19a2a (the
test-only fixes); the eleven new `docs/decisions.md` entries (lines 2529 to
2609); the word-level diff of the design, the runbook, `docs/spec/claims.md`,
and the two user guides; and the code at HEAD: `ops/status.rs` (`parsed`,
`hand_edit`), `ops/mod.rs` (`read_version` to `read_bytes`, `cached_table`
to `pinned_table`), `audit.rs` (`audit`, `rerun_candidates`,
`verify_parse_caches`, `recheck_verdicts`, `cause`), `view/pages.rs`
(`BYTES_UNAVAILABLE`, `verdict_view`), `templates/claim.html`,
`commands/mod.rs` (`verdict_text`), `read/flags.rs` (`equals_previous`,
`stands_for`, `evidence_moved`, the unit test), `tests/error_codes.rs` in
full, the three new and one changed `tests/cli.rs` tests, the two new
scenarios and the n3 assertion in `audit_tampering.rs`, the conformance
case, `tm-files`' `version.rs` (`equivalence`, `from_added`, `next`),
`fold.rs` (`version_added`, the `parse_specs` insert), `lib.rs` (the error
enum), `parse_cache.rs` (`store`), `tm-checker`'s `run.rs` (every `observed`
construction), `tm-formats`' `events/files.rs` (`file.parse_spec_set`) and
`id.rs` (`VersionHandle`), `ops/file_hash.rs`, `ops/table_spec.rs`, and a
grep over the workspace for every reader of the cache.

Per the request I ran no test suite and no build. **The owner reports that
the workspace tests, the error-code diff, clippy, and every CI job passed
on db19a2a; recorded as reported, not observed.** [Certain] means I read it
this session; [likely] is an inference from code read and not run.

## Verdict

**m4 blocks; merge once it lands.** It is one call in `hand_edit` and the
design sentences that call makes true. Everything the owner ruled is built:
M1's cache-alone half is closed (no `metadata_only` label is written unless
the previous version's bytes are kept), its schema-check half is closed
(the one `load` in the workspace is `cached_table`, and every reader goes
through it), m1 to m3 are closed as ruled, the six Nits are closed, each
design edit precedes its code, no stored format changed, nothing of the
`claim.add` keep was built, and the three test-only commits were the right
fix on each count below.

m4 is the residue of M1 inside the window the owner accepted for every
other reader. With the previous version kept, `hand_edit` reads its table
through `table_of`, which serves the cached batch whenever it matches the
spec and parses the kept bytes only on a miss; so a right-schema cache
with altered values still decides the label (5.3's window), while item 45,
item 48 (d), 5.6's row, the status row, and ruling B as recorded say the
table is "parsed from its pinned bytes". For every other reader the window
ends at the next `tm audit`, which re-parses, rewrites, and reports. A
label is permanent (5.6) and the audit never reads one, so this is the one
reader whose consequence outlives the check the design names. The fix is
`parse_pinned` in place of `table_of` on that path: the kept bytes are in
the record, a hand edit is an owner action, and the candidate is parsed
from disk anyway. I own part of this: my M1 builder prompt prescribed
`cached_table` before ruling B's "parsed from those bytes" existed, and the
builder followed both. If the owner would rather keep the cache read, the
alternative is to make the five sentences say what the code does and that
a label written in the window is outside the audit's correction; the
prompt gives both.

## The three test-only commits

Both failures were in the tests, not the code, and in each the test still
fails for the thing it was written to catch [Certain, read].

**dcd5dc4, `a_metadata_only_version_is_the_version_it_equals`
(`read/flags.rs`).** The fixture registered, cited, and re-sorted an unkept
table and expected `metadata_only`. Under ruling B that label is written
only from the previous version's pinned bytes, which the re-sort takes off
disk, so the code gives `content_changed` and the flag, which is what the
host saw and what the new CLI test
`a_re_sorted_unkept_table_is_content_changed_and_flags_the_citing_claims`
(`cli.rs:603`) asserts. Changing the test was right: its premise was the
behaviour the ruling removed, and its purpose (P7 M2: the flags reader
treats a `metadata_only` version as the version it equals) is kept by
keeping F1@v1 first (`flags.rs:494`). It still fails if the label goes
wrong (`:506`, `metadata_only` asserted on v2), if the flags reader stops
treating the label as equal (`:511`), or if a content change stops flagging
(`:522`, then one `newer version exists` flag). The unkept path it no
longer covers is the CLI test's.

**d8cd7b0 and db19a2a,
`a_claim_page_for_a_version_whose_bytes_are_gone_shows_the_assertion_as_not_checkable`
(`cli.rs:2263`).** Two failures. The reason was on the page and the test
spelled the apostrophe's escape as askama does not (d8cd7b0): test-only,
superseded by db19a2a, which decodes the page's character references
(`html_decoded`, `cli.rs:311`) so the test looks for text, not a spelling.
The parity failure was the test's own sequencing: 0cf2e15 put the `tm
claim check C1` text check between the export and `tm claim show`; each
check records a `claim.checked`, so the page's embedded `claims.show` and
the CLI's were read at different record states. Nothing made the page and
the verb differ at one state, so moving the text check before the export
(`:2278`) was right. The test still fails if the page drops or moves the
reason (`:2305` on: the span must be present, and the text after it, past
whitespace and tags only, must begin with the reason and name `tm file
keep`), if the CLI text drops the clause (`:2278` to `:2283`), or if parity
breaks (`:2331` compares the whole `claims.show` result, and the last
verdict must be the not-checkable one).

Observation, not a finding: 922a15a left the flags unit test failing for
nine commits and 0cf2e15 the claim-page test for three. Neither test runs
in the builder's sandbox (each entry says "Unverified in the sandbox":
DuckDB), so the "commit after each green step" rule was met at the head,
as the owner reports, and not between.

## Findings

| # | Status | Evidence |
| --- | --- | --- |
| M1 | **Closed differently**: the cache-alone half closed as ruled (no label without kept bytes); the schema-check half closed through `table_of`; the design's "parsed from its pinned bytes" is wider than the code (m4) | 5a8dc9a then 922a15a. `status.rs:164` gates the second equivalence on `kept_bytes`; `:166` reads the previous table through `table_of` (`cached_table`'s `matches_spec` check, `ops/mod.rs:979-983`); `:171` stores the candidate's batch; `:177` passes `None` without the bytes, so `equivalence` (`tm-files/src/version.rs:257`) cannot answer `SameTableByKey`. Tests `cli.rs:574`, `:603`, `:640` [Certain] |
| m1 | Closed (one wording residue, n8) | 92f75e2 then 19d1741. `ops/mod.rs:751-759` (`read_version`: the event's `version` must be the row's handle), `:814-824` (`spec_on_chain`: the event's `file` must be the file asked for); scenario `audit_tampering.rs:806`, both halves, `E2103` from the audit and from `claim_check::recheck`. Item 80 and the audit row (design lines 1582, 686) list the inputs that remain as the code has them; the entry corrects the part 2 and part 3 entries it names [Certain] |
| m2 | Closed | 218625b then f8420a7. `audit.rs:304` resolves `rerun_candidates` once (`:566` `Rerun`, `:577`: the `claims` row and the `verdicts` row find the candidate, the `E2103` revision check, content and kind from the chain); `:651-664` builds the verify set from each `content.cited`; `:743` re-runs the same list. Scenario `:873`: six `claim_cites` rows deleted, cache altered, `E3402` naming F1@v1 and C1 to C6, no verdict change, cache rewritten [Certain] |
| m3 | Closed | 1c58812 then 5474095. The row (design line 1636): "Not produced by any test: [`E5001`]."; `error_codes.rs:42-69` parses exactly that list, panics on a missing marker or `]`, asserts each entry is a backticked `E<nnnn>`; `:76-89` runs in the workspace suite without the log; `:126-130` fails on an exempt code the log holds [Certain] |
| n1 | Closed | d57222b; design line 456, "no verdict of holds or fails is recorded" [Certain] |
| n2 | Closed, design only (the pass-the-bytes option rejected in the entry, with the reason) | db93553; 7.3 (line 626) and item 80 (line 1582) state the hashes as the code makes them; `docs/spec/claims.md` mirrors, and spec drift passes as reported [Certain] |
| n3 | Closed | a9d7734. `parse_pinned_table` (`ops/mod.rs:991`) parses without storing; `audit.rs:692-700` stores on `!equal` and reports `E3402` on `had_file && !equal`; scenario `:1274-1284` asserts the second audit leaves the file's mtime [Certain] |
| n4 | Closed | dad1fa5 then 0cf2e15. `pages.rs:828` (`BYTES_UNAVAILABLE`), `:909-912` (the assertion text when the outcome is `not_checkable` and `observed` is null); `claim.html:21` renders it in a muted span right after the assertion span; `commands/mod.rs:211-216` prints it in parentheses after the word; test `cli.rs:2278-2325` [Certain] |
| n5 | Closed (wording residue n7) | 8387d2e; `getting-started.md:320-327` (section 7: `tm file keep` before the edit prevents it; a kept re-sort is `metadata only` and flags nothing), `:346-353` (section 8: what an edit or deletion without a keep does and what clears it); `claims.md:159-167` [Certain] |
| n6 | Closed | 0c337bc: `claim.checked.observed_null.valid.json`, `assertion` `{"outcome":"not_checkable","observed":null,"expected":{...}}`, `steps` `[]`, hashes and `key_map` `null`, the body `not_checkable_members` writes; the only path under `conformance/` in the diff, so no existing case changed [Certain]; accepted by `tm-formats` and the Python cross-check as the owner reports |
| **m4** | **Minor, new; blocks** | `status.rs:166` reads the previous version's table through `table_of`, which returns the cached batch when it matches the spec (`ops/mod.rs:1037`) and parses the kept bytes only on a miss (`:1040`). Item 45 (line 1538), item 48 (d) (line 1541), 5.6's `evidence moved` row (line 528), the status row (line 689), and ruling B (`decisions.md`, the A and B entry: "parsed from those bytes under the parse spec") say the previous table is parsed from its pinned bytes. A right-schema cache with altered values under a kept version therefore decides the label (5.3's window, line 456: "read as the pinned table on the node that holds it; `tm audit` is the check"); the label is permanent (5.6, line 502) and `audit.rs` never reads `content_label` (grep: no hit), so the audit reports the cache under `E3402` and rewrites it but nothing names or corrects the label. Every other reader's exposure to the window ends at the next audit [Certain, read]. Fix: `parse_pinned` in place of `table_of` at `status.rs:166` (parse the kept bytes, rewrite the cache); the three CLI tests of 922a15a pass as written [likely: the another-schema test asserts a rewrite, which `parse_pinned` does]. Or make the five sentences say what the code does and that a label written in the window is outside the audit's correction |
| n7 | Nit, new | 5.6's new sentence (line 528) and the status row (line 689) say that with the bytes unavailable the version is `content changed` and the flag is raised "as for any other new version". `equivalence` (`version.rs:270-274`) still answers `SameDecompressed`, and `Version::next` (`:312`) labels it `metadata_only`, for a `.gz` or `.bgz` whose decompressed fingerprints agree, from the chain's `decompressed_fingerprint` (`from_added`, `:432`) and the disk, with no bytes and no cache. Item 45 and the M1 entry ("unless the decompressed fingerprints agree") say so; 5.6, the status row, and the guide's section 8 paragraph (every edit without a keep flags) omit it [Certain] |
| n8 | Nit, new | Item 80 (line 1582) and the audit row (line 686): "a forgery there moves a result to `not_checkable`, `E3203`, or `E2103`, never to clean", followed by "a `verdicts` row deleted skips the claim, and a `claim_cites` row deleted under-reports `files[].dependents`". The two deletions drop an item from the report silently (`rerun_candidates`, `audit.rs:577`: `let Some(stored) = stored else { continue }`; `:511`), which for that item reads as clean: `verdicts_rerun` counts what ran and nothing says a claim was skipped (the p8-cli re-audit's standing observation). The sentence contradicts its own examples [Certain] |
| n9 | Nit, new | `status.rs:130`: `parsed` treats `Error::Files(_) \| Error::Format(_)` as "does not parse under the spec". `Error::Files` wraps every `tm_files::Error` (`tm-files/src/lib.rs:39-57`: `Io`, `Format`, `Engine`, `Arrow`, `Parquet`, `Index`), so a cache write failure in `parse_pinned`'s `store` (`Io`, `Parquet`), an engine fault, or an unreadable scratch file on this path becomes `content_changed` and a flag, while the M1 entry says "other errors propagate". The direction is conservative: a flag raised, never suppressed [Certain] |

## The checks asked for

### M1

**Every place the code loads a cached table** [Certain, grep over
`.load(`, `parse_cache()`, `cached_table`, `table_of(`, `pinned_table(`,
and `parse_pinned` in non-test code]. One `load`: `cached_table`
(`ops/mod.rs:973-985`), which returns a batch only when the file reads as
Parquet and `matches_spec` holds. Its callers: `table_of` (`:1037`) and the
audit's `verify_parse_caches` (`audit.rs:689`). `table_of`'s callers:
`claim_check::cited_table` (`claim_check.rs:141`: the check path of
`claim.add`, `claim.check`, `claim.update_text`, `claim.supersede`,
`claims.evidence`, and the audit's re-run), `pinned_table`
(`ops/mod.rs:1062`, called by `claim_add.rs:241` for the key validation,
`read/files.rs:255`, and `read/checker.rs:60`), and `status::hand_edit`
(`status.rs:166`). `table_spec.rs:233-234` stores only. The scenarios load
directly (`audit_tampering.rs`), as tests. So item 48's "every reader
treats it so" is true of each reader for (a)'s schema check. (d)'s "parses
both tables from their bytes" is not true of `hand_edit` while the cache
matches the spec (m4).

**Can a `content_label` be written when the previous version's bytes are
unavailable, by any path?** By the second equivalence, no: `hand_edit`
builds tables only inside `kept_bytes`'s `Some` (`status.rs:164-173`), and
`file_hash::hash` passes `None` (`file_hash.rs:64`), the only other
`equivalence` caller (grep). By the third, yes: `metadata_only` for a
`.gz`/`.bgz` whose decompressed fingerprints agree, from the chain's
`decompressed_fingerprint` and the disk, on both paths; that rests on the
chain, not the cache, and ruling B leaves it alone (n7 for the wording).
`content_changed` is the default and suppresses nothing [Certain].

**Where a label is written from kept bytes, does the flags reader still
treat a `metadata_only` version as the version it equals?** Yes:
`equals_previous` (`flags.rs:243`), `stands_for` (`:251`), and
`evidence_moved` (`:276`) are not in the diff, and the unit test
(`:506-514`) and the CLI test (`cli.rs:574`) assert it over a label written
from kept bytes [Certain].

**Does an in-place edit of a never-kept file now always raise the flag,
and do 5.6 and the guide say so?** For a table, yes: no tables reach
`equivalence`, the label is `content_changed`, `stands_for` returns the
newer version, and the flag is `newer version exists` on every citing
claim (CLI test `:603` asserts C1 to C6 and the cache file untouched). For
a `.gz`/`.bgz` recompressed to the same content, no, by the third
equivalence (n7). 5.6 and the status row say "content changed" and "raised
as for any other new version" without that exception; the guide's section 7
says it for a kept table and section 8 says every edit without a keep
flags, with the same exception [Certain].

### m1

**Does section 9 claim exactly what the code does about the index inputs
that remain?** The list (the kept state, `removable` and `retired`, each
candidate row and its `event_id`, the candidate sets, `--since`) is the
code's, and the prior review's trace of each forgery stands [Certain].
"Never to clean" is wider for a deleted candidate row (n8). The binding
checks are stated as built.

**Can the new `E2103` checks refuse a legitimate row?** No [Certain, read]:
the fold writes `file_versions.version` from the event's `version`
(`tm-files/src/fold.rs:105-117`) and `parse_specs.file` from the event's
`file` (`:141-143`); every `VersionRow` in the Core is built from a row
(`ops/mod.rs:553`) or copies one with its handle (`status.rs:159`);
`table.spec` writes `file` as `identity.file.to_string()`
(`table_spec.rs:238`), the Display `spec_on_chain` compares with;
`file.parse_spec_set`'s `file` key is required at `tv` 1
(`events/files.rs:81-87`); a rename keeps the handle; and `from_added`
reads a `tv` 1 `file.version_added` as well. The check sits in
`read_version`, so `pinned_version`, the re-hash, `file.keep`,
`file.hash`, and `tm status` carry it, as the entry says.

### m2

**Can a forged or missing `claim_cites` row change what the audit checks
or reports?** Only `files[].dependents` (`audit.rs:511`), which item 80
and the entry state. The verify set and the re-run set are one list read
from the chain (`:304`, `:651-664`, `:743`), and `cause` reads
`content.cited`. The `E3402` list keeps the old order:
`BTreeMap<VersionHandle>` orders by `(file, version)` numerically
(`id.rs:110-116`, derived `Ord`), and refs are pushed in claim order with
duplicates dropped. `open.flags` comes from `compute` over the index
(`:309`), 5.6's design, unchanged. An `E2103` from a forged `verdicts` row
now surfaces before any cache is compared or rewritten, as the entry says
[Certain].

### m3

**Can any rewording of the row exempt a code silently?** No [Certain]: the
parser finds the literal `Not produced by any test: [`, takes the text to
the first `]`, and panics when either is missing; each entry must be a
backticked `E<nnnn>`, so prose inside the brackets fails; the prose after
the list is never read. A code can be exempted only by writing it in the
list, which is explicit, and the row at HEAD matches (line 1636). **Does
the test refuse a code that a test produced?** Yes, in the ignored diff
(`error_codes.rs:126-130`); the workspace-run test (`:76`) checks the
list's form and gate without the log, as the row and the entry say.

### n4

The page states the reason in a muted span right after the assertion span
(`claim.html:21`) and `tm claim check`'s text in parentheses after the word
(`commands/mod.rs:211-216`), both from one constant that names `tm file
keep` (`pages.rs:828`). The condition, `not_checkable` with `observed`
`null`, is written by `not_checkable_members` alone
(`claim_check.rs:377`); the Checker always writes an object for `observed`
(`tm-checker/src/run.rs:680-717`: `{"cell"}`, `{"position"}`, `{"count"}`,
`{"left","right"}`, `{"present"}`), so the reason never shows for a
`not_checkable` the Checker decided, a reserved citation's among them
[Certain]. The index, report, and file pages use `outcome_html` alone
(`pages.rs:1115-1116`, `:1270`), the word by itself as 11.20 (line 1134)
says. The CLI's `--json` equals the page's entry: the body is unchanged,
and the test's G9 assertion compares the whole `claims.show` result
(`cli.rs:2331`).

### `observed` `null`

The case is the valid form the design names (line 610: "`not_checkable`
with `observed` `null` (11.16)"), with `steps` `[]`, hashes and `key_map`
`null`, `sql` `""`, `versions.parse_specs` `{}`, the body
`not_checkable_members` writes; the body validator's `Form::Null` for
`observed` was built in part 2 and `tm-formats` is not in the diff. The
Python reference never reads `observed` (grep over `reference/formats/`: no
hit) and its envelope check is the line's ID (`test_formats.py:11-15`)
[Certain]; the line and ID were produced by the reference's `ids.line_of`
per the entry, and both suites accept the case as the owner reports. No
existing case changed: the new file is the only path under `conformance/`
in `git diff --name-only 09bcc22..HEAD`, and `conformance/checker/` is
untouched [Certain].

### The `claim.add` keeping decision

Entry A (`decisions.md`, "owner decisions A and B") states the ruling, its
basis (D4, 6.2, 7.1), the two rejected options and why, the budget and
fingerprint-only terms, and names the three places that now disagree:
section 9's `claim.add` row, CUJ 6's Then, and `getting-started.md`
section 8. The runbook's section 6 row (69bcf43, `runbook-to-p1.md:166`)
says the same, that it is built on its own branch after p8-cache merges
and before acceptance, and that `claim.supersede`'s keep is decided there.
Nothing was built: `claim_add.rs`, `claim_supersede.rs`, and
`file_attrs.rs` are not in the diff, no `file.kept` emission was added, and
the guide's section 8 first sentence stands as the entry says
(`getting-started.md:335`) [Certain].

### Order, files, boundaries

**Each design edit precedes the code that depends on it** [Certain, `git
log --reverse`]: 5a8dc9a before 922a15a (M1); 92f75e2 before 19d1741 (m1);
218625b before f8420a7 (m2); 1c58812 before 5474095 (m3); dad1fa5 before
0cf2e15 (n4); 8387d2e (n5, docs) before 922a15a, whose behaviour its
section 7 sentence describes; n3's code (a9d7734) needed no design edit,
item 80 already saying it; n6's case follows 11.16 as edited in 604ed6b.
Decisions A and B (69bcf43) precede everything.

**Files touched since the review** (16) and the ruling that explains each
[Certain, `git diff --stat 09bcc22..HEAD`]:
`conformance/formats/envelope/claim.checked.observed_null.valid.json`
(n6); `crates/tm-cli/src/commands/mod.rs` (n4); `crates/tm-cli/tests/cli.rs`
(M1's three tests, n4's assertions, d8cd7b0, db19a2a);
`crates/tm-cli/tests/error_codes.rs` (m3); `crates/tm-core/src/audit.rs`
(m2, n3); `crates/tm-core/src/ops/mod.rs` (m1, n3);
`crates/tm-core/src/ops/status.rs` (M1); `crates/tm-core/src/read/flags.rs`
(dcd5dc4, inside `mod tests`, line 399 on); `crates/tm-core/src/view/pages.rs`
(n4); `crates/tm-core/tests/scenarios/audit_tampering.rs` (m1, m2, n3);
`docs/decisions.md` (eleven entries); `docs/design/runbook-to-p1.md` (A);
`docs/design/toulmin_v1_design.md` (M1, m1, m2, m3, n1, n2, n4);
`docs/spec/claims.md` (n2's mirror); `docs/user/claims.md` and
`docs/user/getting-started.md` (n5). None is unexplained.

**Boundaries** [Certain, `git diff 09bcc22..HEAD` on each path, empty]:
`conformance/checker/`, `docs/spec/checker.md`, `docs/spec/formats.md`,
`deny.toml` (no new ignore entry), `.github/` (`ci.yml` unchanged, so the
p8-followup expression check stands), every `Cargo.toml` and `Cargo.lock`,
`crates/tm-core/src/index/schema.sql`, `crates/tm-formats`,
`crates/tm-files`, `crates/tm-record`, `crates/tm-checker`,
`crates/tm-claims`, `reference/`, `scripts/`, `catalog.rs`, and
`docs/errors.md`. No event body gained or lost a key, the cache file's
schema is `spec_schema` as before, and `audit.json`'s shape is unchanged
(`verdicts` entries keep `ref`, `revision`, `stored`, `observed`, `cause`).
Nothing of gates B to D: no new verb, event type, index table, or crate;
the new public items are `parse_pinned_table` and `BYTES_UNAVAILABLE`.

## Observations, no action on this branch

- n3's mtime assertion (`audit_tampering.rs:1274-1284`) passes spuriously
  when both audits fall in one mtime tick; a regression that always
  rewrites is caught whenever the ticks differ, which with nanosecond
  stamps is every run in practice [likely].
- `tm status` no longer writes the candidate's cache when the previous
  version is unkept (the store at `status.rs:171` is inside the kept
  branch); the first `table_of` on the new version writes it. A memo, and
  no design sentence says otherwise.
- The three test-only commits are dated 2026-12-13 and 2026-12-14 and
  change no behaviour, so they need no decisions entry.

## Builder prompt

```
Re-audit of p8-cache at db19a2a (reviews/2026-12-12-p8-cache-reaudit.md):
m4 blocks, merge once it lands. M1's two halves, m1 to m3, and n1 to n6
are closed as ruled; the three test-only fixes were right. One Minor and
three Nits; design first, then code, one commit each; a decisions entry
for m4 naming the M1 entry it corrects, and one line each for n7 to n9.

m4  ops/status.rs hand_edit (line 166): parse the previous version's
    table from its kept bytes with parse_pinned (which stores the batch,
    rewriting the cache) instead of table_of, so the second equivalence
    never reads the cached batch. A hand edit is an owner action, the
    kept bytes are in the record, the candidate is parsed from disk
    anyway, and a label is permanent and outside tm audit's correction
    (the audit reports a differing cache under E3402 and rewrites it but
    never revisits a content_label). Design: item 48 (d) says "parses
    both tables from their bytes, the previous version's from its kept
    bytes and never from the cache, and rewrites the cache from them"
    and drops "checks the previous version's cached batch against the
    spec at load"; the status row says the same; item 45, 5.6's row, and
    the A/B entry already say "parsed from its pinned bytes" and become
    exact. The three CLI tests of 922a15a pass as written (the
    another-schema test asserts a rewrite, which parse_pinned does). One
    scenario beside the audit ones, with with_g10_fold_change: F1@v1
    kept; de.tsv edited so G10's fold change is -2.50; F1@v1's cache
    replaced by a right-schema batch equal to that edited table; tm
    status labels F1@v2 content_changed, flags C1 to C6, and leaves
    F1@v1's cache holding -2.40 afterwards (rewritten from the kept
    bytes).
    If the owner prefers to keep the cache read: instead make item 45,
    item 48 (d), 5.6's row, the status row, and the M1 entry say that
    the previous table is the cached batch when it matches the spec,
    parsed from the kept bytes only on a miss, and that a label written
    in 5.3's window is permanent and not corrected by tm audit, which
    reports the cache alone.
n7  5.6's evidence moved row and section 9's status row: "with the bytes
    unavailable the version is content changed" gains "unless the
    decompressed content is the same (item 45's third equivalence,
    decided from the chain's decompressed fingerprint, not the cache)";
    docs/user/getting-started.md section 8's new paragraph: "a table"
    in place of "the file", or the same exception in a parenthesis.
n8  Item 80 and section 9's audit row: "a forgery there moves a result to
    not_checkable, E3203, or E2103, never to clean" becomes "a forged
    value there moves a result to not_checkable, E3203, or E2103, never
    to clean; a deleted candidate row drops its item from the audit
    silently: a verdicts row deleted skips the claim, counted in neither
    verdicts_rerun nor verdicts_changed, and a claim_cites row deleted
    under-reports files[].dependents (the p8-cli re-audit's standing
    observation)".
n9  ops/status.rs parsed (line 130): match Error::Files(tm_files::Error::
    Format(_)) alone, the parser's E3101 to E3103, so a cache write
    failure, an engine fault, or an unreadable scratch file propagates
    out of tm status as the M1 entry says; or make the entry say that
    every tm-files error on either table gives no second equivalence
    (content_changed, the flag raised) and why that is the safe side.

Report: the design diff per item, the entries, and the host run of
cargo test -p tm-cli (the three status tests and the claim-page test),
cargo test -p tm-core (the flags unit test and the scenarios), and the
error-codes job on the new head.
```

## Addendum

Addendum at 4c74c35, reviewer session, 2026-12-15. Read, as asked: the
re-audit above; the five commits after it in order (`git log --reverse
98208d1..HEAD`: f96cba8, de62f58, 7e80254, 462c056, 4c74c35), each in
full; the four new `docs/decisions.md` entries (lines 2611 to 2637); the
word-level diff of the design and the guide; `ops/status.rs` in full;
`ops/mod.rs` from `read_version` to `pinned_table` (lines 737 to 1064);
`tm-core`'s error enum and its `From<tm_files::Error>` and
`From<tm_record::Error>` (`lib.rs:65-87`, `:156-173`); `tm-files`' error
enum, `parse.rs` in full, `parse_cache.rs` in full, and `version.rs`'s
`equivalence` and `Version::next`; `tm-duckdb`'s error enum and `query`;
the new scenario and its helpers; the three status CLI tests of 922a15a;
the audit's `verify_parse_caches`, `rerun_candidates`, and `cause`;
`Core::lock`, `Locked`, and its `Drop`; `tm-record`'s lock header and
`objects.rs`; `table_spec.rs`'s format rule; and a grep over the workspace
for every caller of `table_of`, `cached_table`, `parse_pinned`,
`pinned_table`, `equivalence`, and `Version::next`.

Per the request I ran no test suite and no build. **The owner reports that
the workspace tests, the error-code diff, clippy, fmt, spec-drift, the
Python checks, the differential run (3400 cases, seed 17), and every CI
job passed on 4c74c35; recorded as reported, not observed.** [Certain]
means I read it this session; [likely] is an inference from code read and
not run. The crate registry is not on this sandbox, so one claim about the
`parquet` crate below is from memory and tagged so.

### Verdict

**Merge.** m4 is closed as ruled, n7 and n8 as ruled, and n9 as ruled
with the deferral the owner pre-ruled: one line in `parse.rs` classes a
DuckDB fault as `E3102`, and the only label it can write is
`content_changed`, so it is recorded below as deferred to p8-keep's first
commit and not counted open. Each design edit precedes its code, the five
files touched are the rulings', no existing test changed, and every
boundary holds. Four new Nits, none blocking: n10 is the one "yes" to the
owner's last n9 question (a candidate under a Parquet spec that does not
read as Parquet now stops `tm status`, where item 45 gives
`content_changed`); it writes nothing, is visible, and is the mirror of
the deferred line, so I recommend deferring it with that item, the owner
to confirm. n11 to n13 are wording residues, one sentence each. The
builder prompt at the end covers them.

### m4 and n7 to n9

| # | Status | Evidence |
| --- | --- | --- |
| m4 | **Closed as ruled** | f96cba8 then de62f58. `status.rs:168-175`: `hand_edit` reads the previous version's table with `parse_pinned` (`ops/mod.rs:1007-1018`: `parse_pinned_table`, then `store`; no `load`); `table_of` is no longer imported (`status.rs:19`); the old cache is neither read nor compared and nothing is reported. Scenario `audit_tampering.rs:951`. The m4 entry (`decisions.md:2611-2617`) names the M1 entry it corrects [Certain] |
| n7 | Closed as ruled | 7e80254. 5.6's row (design line 528) and the status row (line 689) gain "unless the decompressed content is the same (item 45's third equivalence, decided from the chain's decompressed fingerprint, not the cache)"; the guide's section 8 paragraph carries it in a parenthesis (`getting-started.md:351-354`). Matches `equivalence` (`version.rs:270-274`) and `Version::next` (`:312`). Entry at `decisions.md:2619` [Certain] |
| n8 | Closed as ruled | 462c056. Item 80 (line 1582) and the audit row (line 686): "a forged value in the first four moves a result to `not_checkable`, `E3203`, or `E2103`, never to clean ... ; a deleted candidate row drops its item from the audit silently: a `verdicts` row deleted skips the claim, counted in neither `verdicts_rerun` nor `verdicts_changed`, and a `claim_cites` row deleted under-reports `files[].dependents`". Matches `rerun_candidates` (`audit.rs:592-594`, `continue`) and `:511`. Entry at `decisions.md:2625` [Certain] |
| n9 | Closed as ruled; **deferred to p8-keep's first commit: `crates/tm-files/src/parse.rs:150-155`** | 4c74c35. `status.rs:132` matches `Error::Files(tm_files::Error::Format(_))` alone; `tm-core`'s `From` (`lib.rs:165-172`) leaves `Format`, `Engine`, `Arrow`, and `Parquet` inside `Error::Files` and maps `Io` and `Index` out, so the arm is the parser's `E3101` to `E3103` and nothing else. `text_cells` maps every `tm_duckdb::Error::Duckdb` from the `read_csv` query to `E3102` (`parse.rs:150-155`), so a DuckDB I/O failure or an out-of-memory stop under `memory_limit` during that read is classed as a parse failure and writes `content_changed`; no other label can follow (below). Entry at `decisions.md:2631` [Certain for the mapping; likely for DuckDB reporting those two as query errors, not run] |

### The m4 checks

**Every call of `table_of` and `cached_table`** [Certain, grep over
non-test code]. `cached_table` (`ops/mod.rs:973-984`, the one `load` in
the workspace): `table_of` (`:1037`) and the audit's `verify_parse_caches`
(`audit.rs:689`, compare only; the fresh table is `parse_pinned_table`,
`:692`). `table_of` (`:1029-1041`): `claim_check::cited_table`
(`claim_check.rs:141`) and `pinned_table` (`ops/mod.rs:1062`, whose
callers are `claim_add.rs:241`, `read/files.rs:255`, and
`read/checker.rs:60`). `status.rs` calls neither.

**Can any path that writes a `content_label` still read a cached batch?**
No [Certain]. A label is written only by `Version::next`
(`version.rs:311-316`) from an `Equivalence`, and `equivalence`
(`:257-276`) has two callers: `hand_edit` (`status.rs:186`), whose tables
are `parse_pinned`'s batch and the candidate parsed from disk
(`:176-178`), and `file_hash::hash` (`file_hash.rs:64`), which passes
`None`. `file_register.rs:164` writes a first version (`previous` `None`,
so no label). The fold copies the event's label into the index
(`fold.rs:128`); it decides nothing.

**Does the new scenario fail if `table_of` is restored?** Yes [likely,
read, not run]. `with_g10_fold_change` keeps the batch's schema and the
decimal column's precision and scale (`audit_tampering.rs:1244-1260`), so
`matches_spec` (`parse.rs:502`) holds and `cached_table` would return the
forged batch (G10 at -2.50); the candidate parses to -2.50;
`same_table_by_key` is true; the label is `metadata_only` and the
assertion at `:1001` fails, after it the flags assertion (`:1015`, no
`evidence moved` would be raised) and the cache assertion (`:1019-1021`,
the file would still hold -2.50). The test first asserts that the
fixture's cache holds -2.40 (`:957-962`), written by `claim_add`'s key
validation in `Fx::with_claims` (`common.rs:135`), so the forged store at
`:963-969` replaces a real file.

**Do item 45, item 48 (d), 5.6's row, the status row, and the A/B entry
say what the code does?** Four do [Certain]: item 45 (line 1538, "parsed
from its pinned bytes and the candidate's from the file on disk"), item 48
(d) (line 1541, "the previous version's from its kept bytes and never from
the cache, and rewrites the cache from them; ... `tm status` does not
compare the old cache with the parsed table and reports nothing"), 5.6's
row (line 528, "both tables parsed from their bytes ... the parse cache
alone never decides it"), and the status row (line 689, (d)'s words). The
A/B entry's ruling B (`decisions.md:2535`) says "parsed from those bytes
under the parse spec and checked against it like every other reader (item
48 (a))": the first clause is the code; the second names item 48 (a)'s
load-time check of a cached batch, which this path no longer performs
because it loads nothing. The m4 entry (`:2613`) calls that entry "already
exact" instead of naming the clause it supersedes (n11).

**Is the write lock held where `parse_pinned` stores the batch?** Yes
[Certain]. `status` takes it at `status.rs:204` (`Core::lock`,
`ops/mod.rs:203-211`, which is `Record::lock`, `tm-record/src/lock.rs:382`:
the main-chain lock of item 35, the one writer) and releases it at `:278`;
`hand_edit` runs inside the scan loop between them (`:248`), and the two
stores are `parse_pinned`'s (`ops/mod.rs:1016`) and the candidate's
(`status.rs:180-181`). Readers that take no lock (the read queries through
`pinned_table`) see the old file or the new one, never a torn one: `store`
writes a temporary name and renames it into place (`parse_cache.rs:63-72`),
as for every other writer of the cache.

### The n9 checks

**Which failures become `E3101` to `E3103`** [Certain, `parse.rs` read].
Text: a header that is not UTF-8 (`:110`, `E3102`); a spec column the
header lacks (`check_header`, `:138`, `E3103`); **every
`tm_duckdb::Error::Duckdb` from the `read_csv` query (`:150-155`,
`E3102`, "cannot read the text table")**; a cell that does not read as its
type, a special token in a non-float column, a `dec` that does not fit the
scale, a key cell that is missing (`type_cell`, `typed_table`,
`check_keys`, `E3102`); a duplicate key (`check_keys`, `E3101`). Parquet:
a spec column the file lacks (`:278`, `:285`, `E3103`); a value of the
wrong type, a date or timestamp out of range, a column type item 47 does
not read (`parquet_cell`, `E3102`). Not classed, so propagating after n9:
`read_file` on the header (`:104`, `Error::Io`), `tm_duckdb::open`
(`:139`, `Error::Engine`), the per-call timeout and the Arrow
concatenation (`:154`, `Error::Engine`; `tm-duckdb/src/lib.rs:182` turns
an interrupted query into `Timeout`), the `cast` to `Utf8`
(`Error::Arrow`), `File::open` on a Parquet file (`:273`, `Error::Io`),
and `read_parquet` (`:274`, `Error::Parquet` or `Error::Arrow`). Dropping
the old `Error::Format(_)` arm changed nothing: no `tm-core` catalog error
arises inside either parse (`bytes_file` and `read_bytes` give `Io` or
`Record`, the parser gives `Files`, `store` gives `Io` or `Files`).

**Can an engine fault, an I/O error, or an out-of-memory condition during
that read be classed as one of them, and so write a permanent
`content_changed`?** Yes, on the text path. DuckDB reads the file itself
inside the `read_csv` query, and `:150-155` turns any `Duckdb` error into
`E3102`: an I/O failure while it reads, the stop under `memory_limit`
(`tm-duckdb/src/lib.rs:122`), an internal fault; only the timeout escapes
as `Engine`. The same line serves the previous version's side:
`parse_pinned` inflates the kept object into the scratch directory and
DuckDB reads the scratch file (`ops/mod.rs:997-999`). So a transient fault
there writes a permanent `content_changed` and the flag. This is the
owner's pre-ruled case: **deferred to p8-keep's first commit,
`crates/tm-files/src/parse.rs:150-155`** [Certain for the mapping; likely
for DuckDB's reporting of I/O and out-of-memory as query errors, not run].

**Can any such path write a label other than `content_changed`?** No
[Certain]. With either table `None`, `tables` stays `None`
(`status.rs:158-183`) and `equivalence` (`version.rs:265-275`) can answer
only `SameDecompressed`, from the two decompressed fingerprints alone, or
`Different`; `SameDecompressed` is the right label whatever the parse did
(equal decompressed bytes are the same table). So the misclassification
can only turn a `metadata_only` into `content_changed` (a re-sorted kept
table during a fault), the flag raised, never suppressed.

**After the narrowing, can `tm status` write a label when the previous
version's kept bytes could not be read or the cache could not be
written?** No [Certain, read]. The kept object: `open_object` gives
`Error::Io` or `E3203` as `Error::Record` (`objects.rs:117-128`,
`lib.rs:156-163`); `read_to_end` and the scratch write give `Error::Io`
(`ops/mod.rs:896-907`, `:933-939`); none is `Error::Files(Format)`, so
each propagates out of `parsed` and out of `status`. The cache: `store`
gives `tm_files::Error::Io`, mapped to `Error::Io`, or `Error::Parquet`
(`parse_cache.rs:52-74`), from `parse_pinned` through `parsed` and from
`status.rs:180-181` through `?`; both propagate. A propagated error ends
the scan at `:248`: the `file.version_added` events of hand edits found
earlier in the same run are not committed (`Locked`'s `Drop` commits the
queued events alone, `ops/mod.rs:393-405`), the stat cache is not written,
and the next run finds them again, which is the ruling's "refused with the
fault and can be repeated". One case the ruling's wording covers by
"unavailable" rather than by error: `kept_bytes` decides availability by
`Path::exists` on the object (`objects.rs:41-43`, `ops/mod.rs:863-866`),
which is false for an unreachable store as for a missing one, so a kept
version whose object store is unmounted or unreadable at scan time is
labeled `content_changed` with no error; conservative, an observation.

**Does any error that should give `content_changed` now stop `tm status`
instead?** Yes, one: a candidate under a Parquet spec that does not read
as Parquet (n10, below). Every other candidate that "does not parse under
the spec" is `E3101` to `E3103` and still gives `content_changed`.

### New findings

| # | Status | Evidence |
| --- | --- | --- |
| n10 | Nit, new; not blocking; owner to confirm the deferral | `parquet_cells` (`parse.rs:273-274`) returns `read_parquet`'s `Error::Parquet` or `Error::Arrow` for a file that is not Parquet (truncated, replaced, an interrupted export), the parse contract listing them beside `Engine` and `Io` rather than under `E3101` to `E3103` (`:530-533`), while `text_cells` turns the same condition for a text table into `E3102` (`:150-155`). Before 4c74c35 both gave no second equivalence and `content_changed`, the label item 45 (line 1538) gives a candidate that differs under all three equivalences; after it the Parquet case propagates (`status.rs:133`): `tm status` exits 1 (`main.rs:637-643`) with "Parquet: ..." that names no path (`tm-files/src/lib.rs:95`), writes no version, and refuses again on every run until a readable file is at the path, since the candidate's bytes are the condition. Nothing is written, the fault is visible, the remedy is to restore or regenerate the file, so it does not block. The two sides are one classification gap in `parse.rs`: text faults read as parse failures (the n9 deferral) and Parquet parse failures read as faults. A status-local arm for `Files(Parquet)` and `Files(Arrow)` on the candidate's parse would re-admit the fault class for Parquet (the `parquet` crate wraps an I/O error as `ParquetError::External` [likely, from memory]), so the fix is the same p8-keep item: class by kind in `parse.rs` for both formats and name the path in the Parquet error. Recommend recording it with the n9 deferral; the status-local arm is in the prompt should the owner prefer `content_changed` now [Certain, read] |
| n11 | Nit, new | `decisions.md:2535`, ruling B as recorded: "and checked against it like every other reader (item 48 (a))" describes the load-time check this path no longer performs; the m4 entry (`:2613`) calls the A/B entry "already exact" rather than naming the clause it supersedes. One sentence in the m4 entry; entries are not rewritten [Certain] |
| n12 | Nit, new | The n9 entry (`decisions.md:2633`) and the 4c74c35 message say `Error::Files` wraps every `tm_files::Error`, listing `Io` and `Index`; `tm-core`'s `From` maps those two to `Error::Io` and `Error::Index` (`lib.rs:168-169`), so of a cache write failure only the Parquet half (`parse_cache.rs:68-70`) was ever classed as a parse failure, and the `Io` half (`:62`, `:67`, `:71-72`) propagated before n9 as after. My n9 row above carries the same list; I own that. The finding stood for `Engine`, `Arrow`, and `Parquet`. One clause in the entry [Certain] |
| n13 | Nit, new | `tm-files/src/version.rs:250-251`, `equivalence`'s doc: "`tables` carries the previous version's parsed table (from the parse cache)"; since de62f58 that table comes from the kept bytes and never from the cache. The one documentation sentence the m4 change left stale; `tm-files` is otherwise untouched on this branch. "(parsed from its kept bytes)" [Certain] |

### Order, files, boundaries, tests

**Each design edit precedes the code that depends on it** [Certain, `git
log --reverse`]: f96cba8 (design, m4) before de62f58 (code, m4); 7e80254
(n7) and 462c056 (n8) are design and guide only; 4c74c35 (n9) changes no
design sentence, and the sentence it depends on, the M1 entry's "other
errors propagate" (2026-12-12), precedes it; the status row's error column
lists catalog codes only and none is added.

**Files touched since the re-audit** (`git diff --stat 98208d1..HEAD`,
five) and the ruling that explains each [Certain]:
`crates/tm-core/src/ops/status.rs` (m4, n9);
`crates/tm-core/tests/scenarios/audit_tampering.rs` (m4's scenario);
`docs/decisions.md` (the four entries); `docs/design/toulmin_v1_design.md`
(m4, n7, n8); `docs/user/getting-started.md` (n7). None is unexplained. The
working tree is clean.

**No existing test changed** [Certain]: the only line removed under a test
path since 98208d1 is the scenario file's `use` line, which gains
`status`; `cli.rs`, `flags.rs`, and every other test file are not in the
diff. The three CLI tests of 922a15a stand as written and still hold under
`parse_pinned` [likely, read]: the kept re-sort parses the kept bytes and
gets `metadata_only`; the unkept re-sort never reaches `parse_pinned`
(`kept_bytes` is `None`) and leaves the cache file untouched; the
another-schema test's cache is never loaded, the kept bytes are parsed and
stored, so the file is rewritten as the test asserts.

**Boundaries** [Certain, `git diff --name-only 98208d1..HEAD -- <path>`
empty for each]: `conformance/checker/`, `docs/spec/checker.md`,
`docs/spec/formats.md`, `deny.toml` (no new ignore entry), `.github/`
(`ci.yml` unchanged), `crates/tm-formats`, `crates/tm-files`,
`crates/tm-record`, `crates/tm-checker`, `crates/tm-claims`, `reference/`,
`scripts/`, `crates/tm-core/src/index/schema.sql`, `docs/errors.md`,
`Cargo.lock`. No stored format changed: no event body, index column, or
cache schema is in the diff. Nothing of gates B to D and nothing of the
`claim.add` keep: `claim_add.rs`, `claim_supersede.rs`, and
`file_attrs.rs` are not in the diff, no new public item was added (the
scenario is a test), and the m4 code change is one call plus its imports.

### Observations, no action on this branch

- After a hand edit of a kept table, `tm status` rewrites the previous
  version's cache silently, as item 48 (d) now says, so a cache altered
  before the edit, and a claim added over it, is no longer found by the
  next audit's `E3402`: the audit still re-runs every claim from the bytes
  and reports a changed verdict, but `cause` (`audit.rs:209-235`) falls
  through to `data changed` rather than `cache differed`. The owner's
  ruling accepted the unreported overwrite; this is its one knock-on in
  the report.
- `parse_pinned` in `hand_edit` stores the previous version's batch before
  the candidate parses; a candidate that then fails with `E3102` leaves
  the rewritten cache, which is the pinned table, so nothing is lost.
- The two scratch files `bytes_file` writes under `<cache>/scratch` are
  not removed, as before m4 on every other path.

### Builder prompt

```
Addendum to the p8-cache re-audit at 4c74c35
(reviews/2026-12-12-p8-cache-reaudit.md, "## Addendum"): merge. m4 and
n7 to n9 are closed as ruled; n9 carries the owner's pre-ruled deferral
(tm-files/src/parse.rs:150-155, a DuckDB fault during read_csv is
E3102 and writes content_changed; p8-keep's first commit). Four new
Nits, none blocking; docs first, one commit each, no test changes.

n10 (owner to confirm) A candidate under a Parquet spec that does not
    read as Parquet now stops tm status: parquet_cells
    (parse.rs:273-274) returns Error::Parquet or Error::Arrow, which
    status.rs:133 propagates, where text_cells (parse.rs:150-155) makes
    the same condition E3102 and content_changed, the label item 45
    gives. Default: record it with the n9 deferral as one p8-keep item,
    "parse.rs classes a table that does not parse apart from a read
    that faulted, for both formats, and names the path in the Parquet
    error": one line in the n9 decisions entry and one in the
    runbook's section 6 keep row (docs/design/runbook-to-p1.md:166),
    where p8-keep's work is listed (no TODO file exists). Alternative, only if the owner
    prefers content_changed now: in status.rs's parsed, class
    Error::Files(tm_files::Error::Parquet(_) | tm_files::Error::Arrow(_))
    as no second equivalence for the candidate's parse only (not for
    parse_pinned's), with a decisions line saying that this re-admits a
    fault inside the Parquet reader as content_changed for that format,
    and a CLI test beside the three of 922a15a: F1 given a Parquet spec
    fixture, the file replaced by non-Parquet bytes, tm status versions
    it content_changed and flags the citing claims.
n11 decisions.md, the m4 entry (line 2613): after "ruling B's 'parsed
    from those bytes' (the A and B entry) were already exact" add that
    the entry's clause "and checked against it like every other reader
    (item 48 (a))" described M1's load-time check and is superseded by
    this entry; the path loads nothing.
n12 decisions.md, the n9 entry (line 2633): "Error::Files wraps every
    tm_files::Error (Io, Format, Engine, Arrow, Parquet, Index)" becomes
    "Error::Files wraps tm_files' Format, Engine, Arrow, and Parquet
    (tm-core's From maps Io and Index to Error::Io and Error::Index)",
    and "a cache write failure" becomes "a cache write failure in the
    Parquet writer (the Io half already propagated)".
n13 crates/tm-files/src/version.rs:250-251, equivalence's doc: "(from
    the parse cache)" becomes "(parsed from its kept bytes; status's
    hand_edit)". Doc only; tm-files' code is unchanged.

Report: the diff of each, and on the host cargo test -p tm-files and
the error-codes job (n13 touches a doc comment in a built crate).
```

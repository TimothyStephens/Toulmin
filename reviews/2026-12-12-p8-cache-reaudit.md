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

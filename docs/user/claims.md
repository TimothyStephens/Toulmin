# Writing claims

A claim is a sentence in your report and the file versions it rests on;
a quantitative or mixed claim adds an assertion about cells of those
versions and, when it has them, the query steps that produce the cells.
Toulmin checks two things about every claim and records both outcomes:
that the cited evidence exists, and, for a claim with an assertion, that
the assertion holds. It never judges whether the sentence is good
science; that stays with you and your reviewers.

The commands named here are run against the fixture under `fixtures/` by
the test suite, most of them with `--json` or with arguments other than
the ones shown, so the suite checks their JSON and not the text they
print; `docs/user/getting-started.md` walks the fixture end to end.

## The span in the report

Write the sentence in the Markdown report as a span with the claim's ref:

```markdown
[G05 has the fifth highest fold change among significant genes]{.claim ref=C1}.
```

The ref is `C<n>` for a claim you add yourself. Toulmin records the
sentence you give `tm claim add` and compares it with the text of every
span carrying the ref, in every registered report: when one differs, as
after you edit the span, `tm status` flags the claim `text drifted`.
`tm claim update-text C1` records the text of the first span with the
ref in the claim's report and re-runs the checks; a span with other
text, such as the same claim tagged in the abstract and in the results
with different wording, stays drifted until edited to match. A span
inside a fenced code block is not a span; a span whose text holds inline
code is recorded but its drift is not checkable (`tm report check`
prints `not checkable`, `tm report spans` gives `drift:
"not_checkable"` with `inline_code: true`, and `tm claim update-text`
records the text with its backticks). Two spans with the same ref that
both drift raise one `text drifted` flag each, naming the span.

## Citations: `--cited`

Each `--cited` names one version of a registered file, in one of four
forms:

| Form | Cites | Kind |
| --- | --- | --- |
| `F1@v1` | The whole file | `whole_file` |
| `F1@v1#gene_id=G10` | The row whose key is `G10`; one `#<column>=<value>` per key column, in the spec's key order (`F2@v1#condition=treated#batch=2` for a composite key) | `cells` |
| `F4@v1#page=2` | Page 2 of a PDF | `page` |
| `F5@v1#panel=B` | Panel `B` of an image, registered with `tm file panels` | `panel` |

Repeat `--cited` to cite more rows or more files. Inside a value, `\#`,
`\=`, and `\\` escape the three special characters. A cited key that is
not in the table is refused at add time (`E6003`); a cited version must be
registered and not retired, and a table cited by rows must have a parse
spec. A page beyond the page count or a panel not registered is accepted
and recorded as evidence `fails`, the detail naming the citation by its
position from 0 (`0 F4@v1: page beyond the page count`), and raises no
flag. A file or version that does not exist is `E6001`; a key column
named wrongly or out of key order, `#page=0`, or a `#<column>=` citation
of a table without a parse spec is `E6007`; `#page=` on a file that is
not a PDF is `E3302`. Two `cells` citations of one table cite two of its
rows; `tm claim list` shows the version once in `cited`.

## The kind: `--kind`

| Kind | Needs | Checks |
| --- | --- | --- |
| `quantitative` | `--steps` and `--assert` (or `--assert` alone with a `cells` citation) | Evidence exists, and the assertion |
| `qualitative` | Neither | Evidence exists only; the page shows "no system check" for the assertion |
| `mixed` | `--assert`, with `--steps` or, without them, a `cells` citation | Both, for the quantitative part |

A kind that does not match the inputs (`--kind qualitative` with
`--assert`, `--steps` without `--assert`) is refused with `E6002`, exit
1. `--qualifiers "in this experiment"` records free text shown beside the
sentence ("likely", "in this dataset").

## The steps file: `--steps`

The steps file names the tables the pipeline reads, the one it starts
from, and the operations in order. The fixture's claim 1:

```json
{
  "steps": 1,
  "tables": {"de": "F1@v1"},
  "from": "de",
  "ops": [
    {"op": "filter", "v": 1, "where": "padj < 0.05"},
    {"op": "sort", "v": 1, "by": [{"column": "log2FoldChange", "dir": "desc"}], "missing": "last"},
    {"op": "take", "v": 1, "n": 5}
  ]
}
```

The operations and the choices each one must state (a choice left out is
refused with the field named):

| Op | Required fields | What it does |
| --- | --- | --- |
| `filter` | `where` | Keeps the rows where the expression is true; a missing value never matches |
| `select` | `columns` | Keeps the listed columns (the key stays) |
| `sort` | `by` (a list of `{column, dir}`), `missing` (`first` or `last`) | Orders the rows; the table's key breaks every tie |
| `take` | `n` | Keeps the first `n` rows; needs an earlier `sort` or `rank` |
| `rank` | `by`, `dir`, `ties` (`min`, `max`, `dense`, `ordinal`), `missing` (`first`, `last`, `exclude`), `scope` (`all` or `group`, with `group_by`) | Adds a `rank` column |
| `derive` | `as`, `expr` | Adds a computed column: arithmetic, comparison, `abs`, `log`, `log2`, `log10`, `exp`, `coalesce`, string equality |
| `group` | `by`, `aggregates` (a list of `{as, fn, column}`; `fn` in `count`, `sum`, `mean`, `min`, `max`, `median`) | One row per group, with the member count and a fingerprint of the members' keys |
| `join` | `right`, `on` (a list of `{left, right}`), `kind` (`inner` or `left`) | Joins a second table from `tables`; the pairs must cover the right table's key |

Expressions use the column names, in backticks when a name is not ASCII
letters, digits, and underscores starting with a letter or an underscore
(a name with a space, punctuation, a leading digit, or a non-ASCII
letter) or is one of the words `missing`, `true`, `false`, `and`, `or`,
and `not`, which written bare are read as literals or operators; numbers
(`0.05`, `1e-3`), strings in double quotes, `and`, `or`, `not`, and the
comparison operators. Arithmetic is decimal: `int` arithmetic is exact,
and every `dec` result, a division's included, is rounded to 34
significant digits (the next section); `log`, `log2`, `log10`, `exp`,
`mean`, and `median` are computed as doubles and rounded to 15
significant digits, below the digit where two maths libraries' last-bit
difference shows; the static binary carries its own maths library, so it
gives the same result on every machine, and the glibc build may differ
in the last digit (`docs/user/getting-started.md`, Install).

`tm table describe --steps claims/1/steps.json` validates a steps file
and describes each step in a sentence without reading any table (a
file that is JSON but does not validate is reported, not refused: the
result says `valid: false` with the error's code and field, and the
command exits 0, like every read; a file that is not JSON is `E1003`,
exit 1, and one that cannot be read is an I/O error);
`tm table preview --steps claims/1/steps.json` runs it and shows every
step's output without recording anything.

### Numbers: `dec`, `int`, and `float64`

The steps compute `dec` values in decimal128: each result is rounded
half-even to 34 significant digits, with an exponent up to 6144, and
`int` arithmetic is exact, up to 6,145 digits. A `dec` column is read at
one scale for the whole column (measured by `tm table spec`, the largest
number of decimal places in the version it reads, and stored with the
spec, so `1.5` in a scale-4 column is `1.5000`; a later version holding
a value with more places, other than trailing zeros, does not parse
under the spec, `E3102`, until `tm table spec` runs again), a `dec` cell
holds at most 38 digits at that scale, and a computed `int` is bounded
like a computed `dec`: a result whose exponent passes 6144 is an
overflow, recorded as verdict `error` with `E5002`. A column of very
small or very large measurements, such as p-values, is declared
`float64` in the parse spec; each value enters the steps as the shortest
decimal that reads back as the same double (`3.2e-15` becomes
`0.0000000000000032`; an integral double has no fraction), and the
operations above apply to them unchanged. See the column-type section of
`docs/user/getting-started.md` for the choice.

## The assertion file: `--assert`

The assertion compares the final table with what the sentence says. The
fixture's claim 1 asserts the rank of `G05`:

```json
{
  "assert": 1,
  "kind": "rank",
  "row": [{"t": "str", "v": "G05"}],
  "expected": {"t": "int", "v": "5"}
}
```

| Kind | Fields | Holds when |
| --- | --- | --- |
| `value` | `row`, `column`, `op`, `expected`, optional `tol` | The cell compares to `expected` |
| `rank` | `row`, `expected` | The row's 1-based position in the final order equals `expected` |
| `count` | `op`, `expected` | The final row count compares to `expected` |
| `compare_rows` | `left` and `right` (each `{row, column}`), `op`, optional `tol` | The two cells compare |
| `exists` | `row` | The row is in the final table |

`row` lists the key values in key order as typed values
(`{"t":"str","v":"G05"}`, `{"t":"int","v":"2"}`, `{"t":"dec","v":"0.0010"}`);
`op` is one of `eq`, `ne`, `lt`, `le`, `gt`, `ge`, or, for `value` and
`count` only, `between` (with `expected` a two-element list);
`tol` is `{"abs":"0.01","rel":"0"}` and
must be stated when a tolerance is meant, since an absent `tol` means
exact. A decimal is written in positional notation, never with an
exponent. A missing value never satisfies a comparison, so the assertion
fails rather than passing by accident.

The fixture's claim 2 asserts that `G10`'s fold change is `-2.50` within
`0.01`; the table says `-2.40`, so its assertion fails and the claim
carries the `assertion fails` flag. That is the paper's error, left in the
fixture so the view has something to show. A review does not clear the
flag; a revision, a supersede, or a retract does.

## Reading a claim page

`tm view --out review/` writes `review/claims/C1.html`. Top to bottom:

- **Sentence, kind, qualifiers**, and the ref.
- **Verdict**: the two checks by name, "Evidence exists" and "Assertion",
  each with its own outcome (`holds`, `fails`, `not checkable`, or `error`
  with its code). A claim has no single verdict word; in a cell that lists
  both checks (the index and the file pages), a check that does not hold
  is listed first. The assertion is `not checkable` when the cited table's
  pinned bytes are unavailable, so nothing can run the check. Adding a
  claim keeps the versions it cites, a directory version excepted, so this
  happens for a version the owner kept as its fingerprint only
  (`tm file keep --fingerprint-only`), for a kept object missing from the
  record, or for a claim added while the file already differed from the
  cited version or was missing; the page says so beside the word and names
  the way back for a cited version only where the recorded verdict shows
  its bytes were unavailable (its evidence detail names the version, or it
  is the one version cited): the bytes back at the file's path for a
  fingerprint-only version (nothing upgrades it to kept bytes),
  `tm claim check` again for a kept version, `tm file keep` once the bytes
  are back for a file version never kept, and the directory back at its
  path for a directory version, which `tm file keep` refuses. A version
  the verdict does not show, such as a kept one whose object is gone
  beside another cited version, is not named, and, when no version is
  named, the text says `tm claim check` runs the check again. A `cells`
  citation's evidence check is `not checkable` as well, except of a kept
  version whose object is missing from the record: its key test needs the
  table, so the check is refused with `E3203` and records nothing, as it
  is for a `page` citation of that version. When the file differs from the
  cited version, the `evidence moved` flag follows the next `tm status`
  scan, not the operation that found the difference, unless that scan
  labels the new version `metadata only` (the same table by key, as after
  re-sorting a kept table in place, or a `.gz` or `.bgz` whose
  decompressed content is unchanged), which raises no flag; above
  `hashing.inline_threshold` that scan is `tm status --hash`, since plain
  `tm status` lists the file as `possibly changed (unconfirmed)` and
  records no version; and for a directory version `tm status` compares the
  directory's own stat, which changes when an entry is added, removed, or
  renamed directly in it, so a file rewritten in place inside it is
  recorded by `tm status --refresh`, not by plain `tm status`.
  `tm claim add`, `supersede`, and `update-text` say on standard error
  that the file differs, and what the next scan does with it where that
  can be said, and `tm claim check` does not. `tm file hash F1 --again`
  also records the changed file as a new version, at any size, but labels
  it `metadata only` only for a `.gz` or `.bgz` whose decompressed content
  is unchanged, so a re-sorted table it records is `content changed` and
  raises the flag. Once the scan has recorded the changed file as a new
  version that is not `metadata only` (above the threshold,
  `tm status --hash` does), the flag says a newer version exists:
  superseding the claim with one citing the new version clears it, as does
  retracting the claim, and so does putting the cited version's bytes
  back, once a scan records them (`tm status`, `tm status --hash` above
  the threshold, or `tm status --refresh` for a directory whose files were
  rewritten in place) as one more version with the cited version's
  fingerprint: from then the flag reads only the versions recorded after
  that one, and the next that is not `metadata only` raises it again. With
  the bytes back, `tm claim check` runs the assertion again.
- **Evidence**: step 0, the cited table as the first operation sees it,
  then every step's output, each collapsible, capped at
  `view.rows_per_page` rows with its true count stated. The final step's
  rows are the cited rows; the row and the column the assertion names
  are emphasized, and a named row beyond the cap is shown with its
  position. `tm claim evidence C1 --json` returns the same tables. When
  a cited table's pinned bytes are unavailable, the section shows the
  `E3203` with which that query was refused, instead of the tables.
- **Flags** with the action that clears each; **Reviews**.
- **Other claims citing these rows**: the rows of this claim's final
  table that another claim's checked final table (its key map) also
  holds, with those claims; a claim with no assertion check, such as a
  qualitative claim citing a row by key, is never listed. For a claim
  whose steps group rows, the section says the query does not apply,
  since a group's key is not a row key (`tm claim citing-rows` gives
  `applies: false` and no rows for it, and `applies: true` and no rows
  for a claim with no final table, such as a qualitative one).
- **Analysis tree**: in gate A, the registered input itself; later gates
  add the runs and code versions that produced the cited version.
- **History**: every event of the claim in order (`claim.added`,
  `claim.checked`, `claim.revised`, `claim.reviewed`, `claim.retracted`,
  `claim.superseded`); flags are computed, not recorded, so none is an
  event here.
- **Review**: tick boxes whose ticks the page's script assembles into
  `actions.json` for `tm apply`.

The same data is in the page's `tm-data` block and in
`tm claim show C1 --json`, `tm claim evidence C1 --json`,
`tm claim citing-rows C1 --json`, and `tm claim history C1 --json`.

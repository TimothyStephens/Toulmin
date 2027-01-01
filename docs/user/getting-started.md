# Getting started with Toulmin

Toulmin links every claim in a report to the exact evidence behind it:
the registered file versions it cites and, for a claim with steps, the
declared query steps applied to them and the rows those steps produce;
and it records the checks it can run, that the cited evidence exists and,
for a claim with an assertion, that the assertion holds. This guide walks
through one small project, the fixture under `fixtures/` in the
repository: three tables, a two-page PDF, a PNG with two panels, and a
report with ten claims. The `tm` commands in the code blocks below are
run against that fixture by the test suite (`crates/tm-cli/tests/cli.rs`)
or by the smoke script (`scripts/ci/smoke.sh`), with paths and values of
the test's own where a block shows an example path or value. Many run
there only with `--json` added, so the suite checks their JSON and not
the text they print.

Toulmin runs beside git. Git keeps your code and your report text; Toulmin
fingerprints your data files, records your claims and their checks, and
copies into its record only the file versions that claims cite or that
you keep with `tm file keep`.

## Install

`tm` is one static binary. Copy it somewhere on your `PATH`:

```sh
cp tm-x86_64-linux-musl ~/bin/tm && chmod +x ~/bin/tm
tm --version
```

Nothing else is installed: no daemon, no database server, no root.
`tm init` wants a git repository (it refuses a directory without `.git`,
`E2009`), and `tm` never runs `git` itself. A second build,
`tm-x86_64-linux-gnu2.17`, is for machines where the static binary cannot
run; it needs glibc 2.17 or newer and takes `log` and `exp` from the
host's maths library, so a verdict that depends on them may differ in its
last digit between machines (the static binary carries its own).

Every command accepts `--json`, which prints the result as JSON. A
writing command prints text without it. The read commands that return a
query's result print the same JSON either way: `file show`, `file list`,
`file versions`, `file rows`, `file lineage`, `table preview`,
`table describe`, `claim show`, `claim list`, `claim evidence`,
`claim history`, `claim citing-rows`, `report list`, `report spans`,
`status --flags`, and `audit last`; `lock status`, `settings show`,
`report check`, and `doctor` print text without `--json`. For a read
command that JSON is the query's result, and for the queries the static
view's pages call (`show`, `list`, `evidence`, and others) it is the
same data the pages embed.

## 1. Initialize the project

Run `tm init` in the root of a git repository. The record directory holds
the append-only event history and the kept files; put it outside the
repository, on a filesystem every machine that will run `tm` can see.
To follow along with the fixture, copy it and make the copy a repository
first:

```sh
cp -r fixtures cold-stress
cd cold-stress
git init
tm init --record ~/toulmin-records/cold-stress
```

This writes `.toulmin/project.json` (commit it: it holds the project ID
only) and binds this checkout to the record in
`$XDG_CONFIG_HOME/toulmin/projects/` (`~/.config/toulmin/projects/` when
`XDG_CONFIG_HOME` is not set or is empty). On a second checkout or
another machine, bind the same record with
`tm init --attach ~/toulmin-records/cold-stress`.

`tm doctor` checks the record directory (atomic create, rename visibility
across two processes) and the local cache directory, and reports the
DuckDB version it was built with. It prints its full report either way, and exits 1 with
`E2003` when a directory is unsuitable:

```sh
tm doctor
```

## 2. Register the input files

A registered file has an identity (its path in the repository), a title,
a description, and, optionally, a source (`--source`). The first version
is hashed on the spot:

```sh
tm file register de.tsv \
  --title "Differential expression, cold stress" \
  --description "Per-gene log2 fold change, adjusted p-value, and base mean" \
  --source fixture
tm file register samples.tsv --title "Sample sheet" --description "Six samples, two conditions, three batches"
tm file register counts.tsv --title "Raw counts" --description "Integer counts per gene and sample"
tm file register figure.pdf --title "Figure 1" --description "Two pages of plots"
tm file register figure.png --title "Figure 1 panels" --description "Panels A and B"
```

Files get handles in registration order: `F1` is `de.tsv`, `F2` is
`samples.tsv`, and so on; a version is `F1@v1`. A title and a description
are required: leaving out `--title` or `--description` is a usage error
(exit 2), and an empty or blank one is refused with `E3002`. A path that
does not exist or lies outside the repository is `E3001`, and a path
already registered (`./de.tsv` names the same file) is `E3201`. For a large
file or directory, register the identity now and hash later, inside a
batch job if you like, and compare a provider's checksum list (GNU or BSD
form, MD5 or SHA-256) once; had `counts.tsv` been registered that way:

```sh
tm file register counts.tsv --title "Raw counts" --description "Integer counts per gene and sample" --defer-hash
sha256sum counts.tsv > counts.sha256
tm file hash F3 --checksums counts.sha256
```

Look at what is registered:

```sh
tm file list
tm file show F1
tm file versions de.tsv
```

Panels on an image version are registered by name, so a claim can cite
one. The command sets the whole list: run again with other names it
replaces the earlier ones, and a panel a claim cites can be dropped that
way (the next `tm audit` then reports that claim's verdict as changed):

```sh
tm file panels F5 A B
```

## 3. Set each table's parse spec

A table is citable by rows once it has a parse spec: a key that is unique
in the file, a type per column, and the tokens that mean missing. The spec
is recorded with the file, and running `tm table spec` again records a new
one, which later checks read the table under:

```sh
tm table spec de.tsv --key gene_id \
  --types gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec \
  --missing padj:NA
tm table spec samples.tsv --key condition,batch \
  --types sample_id:str,condition:str,batch:int
tm table spec counts.tsv --key gene_id \
  --types gene_id:str,S1:int,S2:int,S3:int,S4:int,S5:int,S6:int
```

The format comes from the file's extension (`.tsv` or `.tab`, `.csv`,
`.parquet` or `.pq`), or pass `--format`; a wrong `--format` or
`--delimiter` on a text table shows as `E3103`, the first spec column
"not in the header", since the header then reads as one column.
`--types` names the columns the spec covers, in file order; a header
column it leaves out is not part of the table and is not mentioned.
`--missing padj:NA` lists the missing tokens of one column; `--missing
NA` would list them for every column. A duplicate key is refused with
the offending values (`E3101`); a cell that does not read as its
column's type, an `int` or `dec` value wider than 38 digits among them,
is refused naming the row and column (`E3102`). `tm table preview` and
`tm file rows` on a version with no parse spec are `E6001`, and a
`--columns` name the table lacks is `E6005`.

### Column types: `dec` or `float64`

Choose each numeric column's type by what the numbers are.

- `int` and `dec` are exact. A `dec` column is read as decimals at one
  scale for the whole column: `tm table spec` measures it, the largest
  number of decimal places in the version it reads, and stores it with
  the spec, so `1.5` in a column whose other values have four places is
  `1.5000`, and a later version holding a value with more places (other
  than trailing zeros) does not parse under the spec (`E3102`) until
  `tm table spec` runs again. A `dec` cell holds at most 38 digits at
  that scale. Every `dec` value a claim's steps compute is rounded to
  decimal128: 34 significant digits, with an exponent up to 6144 (a
  division always gives a `dec`); `int` arithmetic is exact, up to 6,145
  digits. Use `dec` for exact quantities: the fixture's `log2FoldChange`
  (two places) and `baseMean` (one place), and its `padj`, whose values
  are between 0.0008 and 0.5 and fit four places.
- `float64` is for measurements that span many orders of magnitude or
  are very small or very large: p-values like `3.2e-15`, concentrations,
  anything a pipeline writes in scientific notation. A `float64` column is
  read as IEEE doubles; each value enters a claim's steps as the shortest
  decimal that reads back as the same double (an integral double without
  a fraction), and `log`, `log2`, `log10`, `exp`, `mean`, and `median` are
  computed as doubles. Had the fixture's `padj` held real genome-wide
  p-values (`1e-300`), one such value would be refused as a `dec`
  (`E3102`): written in positional notation it needs 300 decimal places,
  and a `dec` column's scale is at most 38; that column is declared
  `float64`.

The rule of thumb: counts, fold changes read off a table at two places,
and identifiers are `dec` or `int`; p-values and other quantities that
range across exponents are `float64`.

Preview a table through its spec before writing a claim against it:

```sh
tm table preview F1@v1 --limit 3
tm file rows F1@v1#gene_id=G10 --columns padj
```

## 4. Register the report and add claims

Claims live in a Markdown report as spans: `[sentence]{.claim ref=C1}`.
Register the report, then add each claim with the same ref the span
carries. The ref is allocated in order (`C1`, `C2`, ...), and `--ref` says
which one you expect; a mismatch is refused (`E6201`, the message
naming the next ref; the same code refuses an unknown ref anywhere and a
`--report` that is not registered).

```sh
tm report add report.md
tm claim add --report report.md --ref C1 \
  --sentence "G05 has the fifth highest fold change among significant genes" \
  --cited F1@v1 --steps claims/1/steps.json --assert claims/1/assert.json \
  --kind quantitative
```

The command writes the claim into the record, keeps the cited version's
bytes in the same batch when no earlier claim or `tm file keep` did and
it can (an owner's claim is promoted on arrival, and the first promotion
citing a version keeps it; section 8 names the versions it cannot keep),
runs both checks (the evidence exists; the assertion holds), and prints
the verdict with the row count after each step:

```text
C1 added (1 span(s) with its ref in the registered reports)
kept F1@v1 (... bytes compressed)
evidence exists: holds
assertion: holds (observed {"position":5}, expected {"t":"int","v":"5"})
step 1: filter -> 8 rows (Keep rows where padj < 0.05 ...)
step 2: sort -> 8 rows (Sort by log2FoldChange descending ...)
step 3: take -> 5 rows (Take the first 5 rows ...)
flag `promoted, not reviewed` on claim C1: ...
```

Claims 2 to 6 are added the same way, each with its own steps and
assertion files, so the next ref is `C7`:

```sh
tm claim add --report report.md --ref C2 \
  --sentence "G10 is downregulated 2.5-fold (log2) among the genes with padj below 0.01" \
  --cited F1@v1 --steps claims/2/steps.json --assert claims/2/assert.json \
  --kind quantitative
tm claim add --report report.md --ref C3 \
  --sentence "Eight genes are upregulated" \
  --cited F1@v1 --steps claims/3/steps.json --assert claims/3/assert.json \
  --kind quantitative
tm claim add --report report.md --ref C4 \
  --sentence "G01 has lower mean control counts than G11" \
  --cited F1@v1 --cited F3@v1 --steps claims/4/steps.json \
  --assert claims/4/assert.json --kind quantitative
tm claim add --report report.md --ref C5 \
  --sentence "G10 is the most abundant downregulated gene" \
  --cited F1@v1 --steps claims/5/steps.json --assert claims/5/assert.json \
  --kind quantitative
tm claim add --report report.md --ref C6 \
  --sentence "Three genes pass padj below 0.01" \
  --cited F1@v1 --steps claims/6/steps.json --assert claims/6/assert.json \
  --kind quantitative
```

A qualitative claim has no steps and no assertion; the fixture's cite a
whole file, a page, and a panel. The fixture's mixed claim cites cells by
key and asserts on them without steps:

```sh
tm claim add --report report.md --ref C7 \
  --sentence "Six samples were sequenced, three per condition, one per batch" \
  --cited F2@v1 --kind qualitative
tm claim add --report report.md --ref C8 \
  --sentence "The second page of the figure shows the treated samples" \
  --cited F4@v1#page=2 --kind qualitative
tm claim add --report report.md --ref C9 \
  --sentence "Panel B shows the treated samples" \
  --cited F5@v1#panel=B --kind qualitative
tm claim add --report report.md --ref C10 \
  --sentence "The treated sample from batch 2 is S5" \
  --cited F2@v1#condition=treated#batch=2 --assert claims/10/assert.json \
  --kind mixed --qualifiers "in this experiment"
```

A citation of a file or version that does not exist is refused with
`E6001`; a key column named wrongly or out of key order, a `#page=` that
is not a positive integer, or a `#<column>=` citation of a table without
a parse spec with `E6007`; a page citation of a file that is not a PDF
with `E3302`; a kind that does not match the inputs (`--kind qualitative`
with `--assert`, `--steps` without `--assert`) with `E6002`, exit 1. A
page beyond the page count or a panel not registered is not refused: the
claim is added with its evidence check `fails`, the detail naming the
citation by its position from 0 (`0 F4@v1: page beyond the page count`),
and no flag is raised for it, so it shows on the claim's own line and
page, not in `tm status`.

`docs/user/claims.md` describes the citation syntax, the steps file, and
the assertion file. Before writing a steps file against real data, run it
without recording anything:

```sh
tm table describe --steps claims/1/steps.json
tm table preview --steps claims/1/steps.json
```

Read a claim back:

```sh
tm claim list
tm claim show C1
tm claim evidence C1 --limit 3
tm claim citing-rows C1
tm claim history C2
```

`tm claim list --flag "assertion fails"` lists the claims whose assertion
failed; in the fixture that is `C2`, whose sentence overstates a fold
change. `--state` takes `added` (no review yet), `reviewed` (at least
one review, by `tm claim review` or `tm apply`), `retracted`, and
`superseded`, so `--state added` leaves out the reviewed claims. A ref
is written as `C1`: `c1` is a usage error (exit 2), not `E6201`.
`tm claim history` lists the claim's own events (`claim.added`,
`claim.checked`, `claim.revised`, `claim.reviewed`, `claim.retracted`,
`claim.superseded`); flags are computed from the record, not recorded,
so no line of it raises or clears one.

## 5. Spans, drift, and corrections

`tm status` reads in, scans the registered inputs for changes, rescans
the report's spans, and lists every open flag with the action that
clears it:

```sh
tm status
tm status --flags
tm status --flags --name "assertion fails"
```

`tm status --flags` is a read of the last scan, so after editing a report
run `tm status` (or `tm report check`) first; the span flags it lists
otherwise are the previous scan's. `--name` and `--subject` match
exactly: `--subject F9@v3` finds a version's flag, `--subject F9` does
not.

`tm report spans T1` lists each span with its recorded sentence, its
text as of the last rescan of the reports (`tm status`,
`tm report check`, `tm report add`, and `tm claim add`, `supersede`,
`update-text`, and `retract` rescan them), and whether the two drifted;
`tm report check` rescans and reports drift per span; `tm report list`
counts them per report:

```sh
tm report spans T1
tm report check
tm report list
```

`tm report add` on a report already registered rescans its spans and
exits 0; a path that is not a file in the repository is `E3001`; an
unknown report handle anywhere is `E6201`. A span whose ref names no
claim is accepted: `tm report spans` lists it without a sentence and
`tm report check` prints it as `unknown ref`, and no flag is raised. A claim whose
report holds no span with its ref, because the span was removed, fenced,
or never written, is not flagged: `tm report list` and `tm claim show`
show the span count, and `tm claim update-text` on it is `E6301`.

When you edit a sentence in the report, `tm status` flags that claim
`text drifted`, once per drifted span (the reason names the span's
position): every span carrying the claim's ref, in every registered
report, is compared with the recorded sentence. `tm claim update-text`
records the text of the first span with the ref in the claim's report
and re-runs the checks; a span with other text stays drifted until you
edit it to match. It records a revision even when the span's text equals
the recorded sentence, and a revision outdates every pending review
export of the claim (`E8101`), so run it when the text has drifted:

```sh
tm claim update-text C3
```

A claim that is wrong is retracted with a reason and stays visible; one
that should be replaced is superseded by a new claim that points back at
it; a claim you have checked by hand gets a review:

```sh
tm claim retract C2 --reason "wrong contrast"
tm claim supersede C6 --report report.md --ref C11 \
  --sentence "Exactly three genes pass padj below 0.01" \
  --cited F1@v1 --steps claims/6/steps.json --assert claims/6/assert.json \
  --kind quantitative
tm claim review C1 --outcome confirmed --note "checked by hand"
tm claim check C1
```

Nothing is overwritten: every revision, verdict, and review is a new
event, and `tm claim show` lists them all. A retracted or superseded
claim takes no further `retract`, `supersede`, or `update-text`
(`E6202`); `tm claim check` and `tm claim review` still run on it, and
the reading commands show it. A span whose ref is retracted or
superseded is flagged `points at a retracted claim` or `points at a
superseded claim` until you edit the span. A review does not clear
`assertion fails` (a revision, a supersede, or a retract does), and a
`disputed` review raises no flag.

## 6. The static view and the review round trip

`tm view --out DIR` writes one page per claim, file, and report, plus an
index, the open flags, and the last completed audit, into a directory
that does not exist yet or is empty apart from an `audit/` subdirectory
(`E8001` otherwise). The audit's report is copied from the record; an
audit run with `--out DIR` wrote its report there instead, so the view
then holds no copy and says so on standard error:

```sh
tm view --out review/
```

Open `review/index.html`. Each claim page shows the sentence, every
step's table (the cited rows highlighted in the final step; when a cited
table's pinned bytes are unavailable, the `E3203` with which the query
that reads them was refused instead), the assertion and its verdict, the
flags, the reviews, the other claims citing the same rows, and the
analysis tree. Each page embeds the data it was built from in a
`tm-data` block, the same JSON `tm ... --json` prints.

Tick "confirm", "dispute", or "question" on the claim pages (recorded as
the outcomes `confirmed`, `disputed`, and `question`, the values
`tm claim review --outcome` takes); the page's
script assembles an action file and offers it as a download. Save it and
apply it; `tm apply` prints one line per item, with its outcome and the
start of its note, and asks before writing. A file with more than 1000
items or a note over 4000 characters is refused (`E8103`), as is one longer
than those caps allow (about 16 MiB). A claim retracted or superseded since
the export, like one revised since, is refused (`E8101`): export again.

```sh
tm apply review/actions.json
```

The action file is `{"actions": 1, "exported_at": <time>, "chain_head":
<the export's chain head>, "items": [...]}`, each item `{"op":
"claim.review", "ref": "C3", "revision": <the claim's revision at the
export>, "outcome": "confirmed" | "disputed" | "question", "note":
<optional>}`; a claim page's `tm-review` block holds these values, so a
file can be written by hand. A file that is not JSON is `E1003`; one of
another shape is `E8103`, naming the member; a `chain_head` not on this
chain is `E8104`; an unknown ref is `E6201`; a revision the claim never
had is `E8101`. The item lines and the question go to standard error;
the result (`applied N item(s): N event(s) written`, or with `--json` an
object with `applied`, `items`, `chain_head`, and `confirmed`) goes to
standard output; a `y` line on standard input confirms, as for a keep. A
decline, or standard input ended, writes nothing and exits 0 with
`confirmed: false`, as `tm file keep` does with `kept: false`; only a
claim's first keep makes a decline an error (`E3204`, section 8). Every
item applied is a review: a file applied twice records its reviews
twice.

## 7. Audit

`tm audit` re-hashes every registered file, verifies the chain and the
kept files, re-runs every claim check, and compares each with its stored
verdict. On an unchanged project it reports zero differences; run twice,
the two reports differ only in their time, and so in the hash that
names them:

```sh
tm audit
tm audit last
tm audit --since LAST
tm audit --out reports/
```

A changed byte in a segment, a removed line, or a changed kept file is
reported by name (and the command exits 4 when the chain's integrity
failed), and so is a table edited by hand that no `tm status` has
recorded yet. Once `tm status` has recorded the edit it is a new
version: the audit compares the disk with that version and reports
nothing, and the edit shows in `tm file versions` and as
`evidence moved` on the claims citing the earlier version (on none when
the new version is `metadata only` or no claim cites the earlier
version). A cited version is kept when the first claim citing it is
added (section 8 names the exceptions), so a table edited or deleted by
hand afterwards leaves every check running over the kept bytes, and an
edit to a table with a parse spec that changes only the bytes (a re-sort
in place), made while the version before it has kept bytes, is labeled
`metadata only` by the `tm status` that records it and flags no claim.
`tm file hash F1 --again` records an edit too, at any size, but labels
it `metadata only` only for a `.gz` or `.bgz` whose decompressed content
is unchanged, so a re-sort it records is `content changed` and the
claims citing the earlier version carry `evidence moved`. A version the
owner kept as its fingerprint only (`tm file keep F2 --fingerprint-only`
before the claim) has no kept bytes: editing or deleting its file moves
every assertion checked over it to `not checkable`, since the audit
never takes a verdict from the parse cache alone. With the bytes
available, the audit parses each cited table from them, compares the
result with the parse cache, and reports a cache that differs under
`E3402` after rewriting it. The report is written as two files named by
its hash, `<hash>.json` and `<hash>.html`, under the record's `audit/`
directory, or under `DIR/audit/` with `--out`.

## 8. Keeping files, settings, and the lock

The first claim citing a version keeps it: `tm claim add` (and
`tm claim supersede`, and `tm claim update-text`, which keeps a cited
version an earlier add could not because the file differed or was
missing, once the file is back) copies the bytes of each cited version
not yet kept into the record, compressed and content-addressed, in the
claim's own batch, the way a promotion does, except for the versions
listed below that it cannot keep. Above `keep.warn_mib` (1024 MiB by
default) the command asks once before copying, naming every cited
version above the threshold, as `tm file keep` does; a decline, or no
answer (standard input ended), refuses the add with `E3204` and records
nothing: answer `y` (a `y` line on standard input confirms, terminal or
not) to keep them all, keep each such version as its fingerprint only
first, or raise `keep.warn_mib`. When the copy would pass
`keep.budget_mib` the add is refused with `E3202`, and the message names
the two ways on: keep the version as its fingerprint only first, or
raise the budget. You can also keep a version before any claim cites it,
or keep its fingerprint only; a fingerprint-only version stays so (no
later add upgrades it, and the claims citing it carry
`evidence not kept`). Every version the claims of section 4 cite is
already kept, and keeping one again is refused (`E3201`, as is keeping
the bytes of a fingerprint-only version or a directory version), so the block registers
two more files first: `F6@v1` is then kept with its bytes, and `F7` as
its fingerprint only. Both settings take a whole number of MiB, 1 or
more (`E7002` otherwise); `keep.budget_mib` is unset by default.

```sh
printf 'id\tn\nx\t1\n' > extra.tsv
tm file register extra.tsv --title "Extra table" --description "A table kept with its bytes"
printf 'notes\n' > notes.txt
tm file register notes.txt --title "Notes" --description "A file kept as its fingerprint"
tm file keep F6@v1
tm file keep F7 --fingerprint-only
tm settings set keep.budget_mib 4096
```

A `tm status` line that starts with `flag` names something to act on
and what clears it (a command, `Any review`, or `Edit the span`); one
that starts with `label` records a state that stays until the owner
changes it (`removable`, `restored`, `evidence not kept`, `metadata
only`, `retracted`, `superseded`). Flags are on claims (`promoted, not
reviewed`, `assertion fails`, `text drifted`, `evidence moved`, `cited
file retired`), on spans (`points at a retracted claim`, `points at a
superseded claim`), and on file versions (`possibly changed
(unconfirmed)`, `expected-missing`); the lines are ordered by subject as
text (`C1`, `C10`, `C2`). The table of every flag and label, with what
raises and clears it, is section 5.6 of
`docs/design/toulmin_v1_design.md`.

A file you expect to delete is marked `removable` (its versions then
carry the `expected-missing` flag while it is gone instead of counting
as missing); a rename on disk is recorded with `tm file rename`, which
moves nothing itself, so the block moves the file first; `tm file
lineage` shows a version's ancestry.

```sh
tm file removable F3
mv counts.tsv raw_counts.tsv
tm file rename F3 raw_counts.tsv
tm file lineage F1@v1
```

A version that is not kept is held nowhere outside your working copy: no
claim cites it yet; the owner kept only its fingerprint; it is a
directory version, which is never kept; or the claims citing it were
added, superseded, or revised while the file differed from it or was
missing. Edit the file and every assertion checked over that version
goes `not checkable`, since a check never reads a table without its
pinned bytes, and a `cells` or `page` citation of it goes
`not checkable` in the evidence check too; the next `tm status` records
the edit as a new version (for a file above `hashing.inline_threshold`,
64 MiB by default, plain `tm status` lists it as `possibly changed
(unconfirmed)`, and
`tm status --hash` records the version; for a directory version
`tm status` compares the directory's own stat, which changes when an
entry is added, removed, or renamed directly in it, so a file rewritten
in place inside it is recorded by `tm status --refresh`, not by plain
`tm status`), and from then the claims citing the old one carry the
`evidence moved` flag (a newer version exists) until you supersede them
with ones citing the new version, retract them, or put the old bytes
back and a scan records them (unless the file is a `.gz` or `.bgz` whose
decompressed content is unchanged: that version is `metadata only`,
decided from the recorded decompressed fingerprint and never from the
parse cache, and flags nothing). Restoring the bytes brings the
assertion check back at the next `tm claim check`; the scan that records
them (`tm status`, `tm status --hash` above the threshold, or
`tm status --refresh` for a directory whose files were rewritten in
place) records a version with the cited version's fingerprint, and the
next version after it that is not `metadata only` raises the flag again.
Delete the file and every assertion checked over it goes
`not checkable`, every citation of it goes `not checkable` in the
evidence check, and `tm status` lists the file as missing
(`expected-missing` when the file is marked removable, a flag that lasts
while the file is missing and goes at the first `tm status` that finds
it back). A kept version keeps both checks running whatever happens to
the file. The record's copy is compared with its fingerprint every time
it is read: one altered or truncated in the record is `E2103`, serves no
check and no table, and `tm audit` names it; keeping the same bytes
again (`tm file keep` of another file with the same content) replaces
it.

Settings are recorded as events, so every reader sees them:

```sh
tm settings show
tm settings set view.rows_per_page 3
tm settings set manifest.ignore "*.log" tmp/
tm settings unset view.rows_per_page
```

A negative value needs `--` before it (`tm settings set keep.budget_mib
-- -5`, which is then `E7002`); without it the shell flag parser reads
`-5` as an option and exits 2.

Every writing command takes a lock on the record; `tm audit` holds it
while it re-hashes the files and re-runs the checks. A command that
finds the lock held waits, printing who holds it and the time until a
takeover is allowed, for as long as the holder's heartbeat keeps
changing; once the heartbeat has not changed for `lock.takeover_seconds`
(300 by default) it takes the lock over and records `lock.taken_over`.
`tm lock status` shows the holder; `tm lock break` waits one takeover
period and then takes over a lock whose heartbeat has stopped, and is
the one command that exits 3 (`E2201`) when the heartbeat still beats;
with no holder it exits 0 and says so. `lock.takeover_seconds` takes 30
to 86400 and at least twice `lock.heartbeat_seconds` (1 to 60), so one
late heartbeat never costs a live holder its lock (`E7002` for a pair
that would). A writer displaced by a takeover fails its own commit with
`E2102` (exit 4) and records nothing:

```sh
tm lock status
tm lock break
```

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Refused by a catalog error: the code (`E6201`, ...) is printed, and `--json` prints the error object; a value the command line accepted and `tm` refuses is one too (a malformed citation, `E6007`; a setting value outside its form, `E7002`). Also a failure that carries no catalog code (an I/O, index, or engine error): its message is printed, with no code and no error object |
| 2 | Usage: an argument missing or not of its form, or arguments that do not go together (no code, no error object) |
| 3 | `tm lock break` found a live holder (`E2201`); every other command waits for the lock instead |
| 4 | An integrity failure was found (a fork, corruption, or an audit with integrity findings); a torn tail is not one: `tm audit` truncates it, records it, and reports it under `E2101` with exit 0 |

The error catalog is `docs/errors.md`.

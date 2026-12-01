# Re-audit: p7-context at 21838b4, against reviews/2026-11-24-p7-context.md

Reviewer session, 2026-11-26. One pass over the fifteen commits
1cac95d..21838b4 on `p7-context`: ruling 57 (9d82ff5); D21 and D22
(df5b79c, 8edd6ff); the design edit (ea155f6); the Rust side (1dd694b,
c8a973e, d737e60, 9e5685f, 21838b4); the Python side (7534a61); the two
conformance cases (2eb27db, and d40a322 from the independent case writer);
the design's item 89 (95234d7); the crate README (2dd6ce9, 9d3745b). Read
first: the earlier review; rulings 56 and 57 at the end of
`docs/decisions/checker-spec-review.md`; D21 and D22 in
`docs/decisions/checker-diffs.md` (246-269); the three 2026-11-24 entries at
the bottom of `docs/decisions.md` (1565-1588).

Per the request, I ran no test suite and built nothing. Everything I ran
was read-only or under `/tmp`:
- greps, and word-level diffs of every design and spec line the commits
  changed;
- Python's `decimal` from the standard library, on literal strings;
- the reference parser's `exprs.number_literal` and `exprs.parse` on
  literal strings (no case directories, no `refcheck.py`);
- a recomputation of the two hashes of each `crates/tm-checker/tests/cases/`
  file through `reference/formats/canonical_json`, calibrated on the clamp
  case whose hash the earlier review reproduced by hand.

Every Rust behaviour below comes from reading the code. The builder did
not compile `tm-checker` either (c8a973e, d737e60: "Not compiled in the
sandbox (DuckDB)"; decisions.md 1588: "`tests/big_int.rs` was not run in
the sandbox"). `tm-formats` was run by the builder (D21's Applied
paragraph names the rerun and the unit test). CI is the check for the Rust
side.

**[Certain]** means I read it or ran one of those this session.
**[likely]** means I inferred it from code I read but did not run.

## Verdict

**Merge. Nothing blocks.**

One finding stays open and does not block: D22's fix is complete for the
input the owner ruled on and incomplete at libmpdec's boundary. The
reference still crashes on `x < 10e999999999999999999`, an exponent of
exactly 18 digits with a two-digit mantissa, where Rust gives `E6004`
[Certain, ran]. It predates the branch, is narrower than the crash the
branch removed, and nothing in the suites or the generator reaches it. The
D22 entry's Applied paragraph (checker-diffs.md 268) overstates the fix and
needs one correction. Details and a three-line fix are in "The open
finding" below.

## A, B, C, and the nits

- **A (D21). Closed as ruled.** Rust's parser checks the range as it
  reads an `INT` or `DEC` token (`crates/tm-formats/src/expr.rs:515-516`,
  in `primary`), and `Expr::type_of` (715) no longer does, so the check
  runs in `Steps::from_json`'s shape pass (`steps.rs:190`). Unit test
  `literal_range_is_a_shape_check` (`steps.rs:833`) holds the review's
  four cases to `E6004` at the expression; conformance case
  `conformance/formats/steps/invalid/derive_existing_as_literal_out_of_range.json`
  holds case d. Commits 1dd694b and 2eb27db. Python is unchanged, as
  ruled. [Certain by reading]
- **B (D22). Closed for the ruled input, open at the boundary.**
  `exprs.number_literal` refuses an exponent of more than 18 significant
  digits on the text before `Decimal` (`reference/checker/exprs.py:42,
  251-255`); `1e99999999999999999999` and `1e-99999999999999999999` are
  `E6004` [Certain, ran]. `10e999999999999999999` still raises
  `decimal.InvalidOperation` from `Decimal(text)` (256) [Certain, ran]:
  libmpdec's limit is on the adjusted exponent, which is the exponent plus
  the integer digits minus one, and 999999999999999999 + 1 is past
  `MAX_EMAX`. See "The open finding".
- **C. Closed by ruling 57 and its implementation.** Rust: `int_fits`
  (`crates/tm-checker/src/eval.rs:143`) refuses a result of more than
  6,145 digits, `arith` applies it to every `int` `+`, `-`, `*` (448-458),
  and `sum` folds through `arith` (542-561). Python: `int_result`
  (`exprs.py:444`) refuses `abs(n) >= 10^6145` (`typed_values.py:47`),
  `arith` (452-459) and the `sum` loop (`ops.py:615-618`) call it. The two
  bounds agree: more than 6,145 digits is the same set as magnitude at
  least 10^6145. A computed `int`, a `coalesce`-widened `int`, and a
  `group` `by` value are now at most 6,145 digits, so the key map and the
  rows of a `claim.checked` record are bounded. [Certain by reading]
- **Nit 1 (11.6 names clamp 0). Closed for the design and both spec
  copies**: `toulmin_v1_design.md:808`, `docs/spec/checker.md:9`,
  `docs/spec/formats.md:80` read "rounding half-even, clamp 0 (11.18.2
  Precision)" (ea155f6). The four code-side mentions the nit also listed
  still name decimal128 without clamp: `crates/tm-checker/README.md:12`,
  `eval.rs:3-4`, `reference/checker/README.md:65-69`,
  `typed_values.py:7-9`. Open, cosmetic; `fix`'s own doc (`eval.rs:105`)
  has `clamp=0`. [Certain]
- **Nit 2 (crate README's Tests list). Closed.**
  `crates/tm-checker/README.md:35-43` names `tests/big_int.rs` and
  `tests/cases/` as cross-checks whose `expected.json` is `refcheck.py`'s
  output, and 44-45 name `tests/encoding.rs` (item 53) and
  `tests/run_result.rs` (item 55); the two descriptions match the files'
  module docs. Commits 2dd6ce9, 9d3745b. [Certain]
- **Nit 3 (AMBIGUITIES 39 and 43 say "Superseded"). Open.**
  `conformance/checker/cases/AMBIGUITIES.md` is not in the branch's diff;
  lines 54 and 69 still read "Superseded by the decimal128 context". The
  case writer's file; it was not among the accepted items and nothing was
  assigned. [Certain]

## Confirmations

### The D21 case

`conformance/formats/steps/invalid/derive_existing_as_literal_out_of_range.json`
[Certain]:
- `as` is `padj`, present in the `de` spec; `expr` is `padj * 1e6145`;
  `expect` is `E6004` at `/ops/0/expr`. The description cites 11.18.1,
  11.8, and D21.
- Its `tables` and `specs` blocks are those of the sibling
  `derive_existing_column.json` (`padj * 2`, `E6002` at `/ops/0/as`), so
  the pair differs only in the literal and the error, which is D21's
  point.
- Both sides run it: `crates/tm-formats/tests/conformance.rs` compares
  code and field (`expect_error`, 63-75); CI's Python loop runs
  `validate.py --check` over `steps/invalid/*.json` (`ci.yml:132`). The
  earlier review ran case d on Python and got `E6004` `/ops/0/expr`.

### The ruling 57 case

`conformance/checker/cases/derive_int_overflow_past_emax/` (d40a322)
[Certain]:
- `expr` is `x * L * L` with `L` exactly `1` followed by 3,072 zeros,
  written twice (3,073 digits each, adjusted exponent 3072, in range);
  `x` is an `int` column with cells 9 and 10; key `id`.
- Row a: 9 × 10^6144 has 6,145 digits, adjusted exponent 6144, in
  range. Row b: 10^6145 has 6,146 digits, adjusted exponent 6145,
  Overflow. `expected.json` is verdict `error`, `E5002` at `/ops/0/expr`,
  the five row-level fields null (ruling 37). Both implementations give
  this by reading: `ndigits` 6146 - 1 > 6144 in Rust, `10^6145 >=
  INT_LIMIT` in Python.
- The NOTES.md entry works both rows by hand and each step holds. The
  entry cites 11.6, 11.18.2 Types, Precision, and Domain, and item 92, and
  no ruling number, as NOTES.md never does.
- The commit subject attributes it to the independent case writer, and
  the files are the case, `NOTES.md`, and `tools/write_cases.py`, all in
  the case writer's directory. Every commit on the branch carries the same
  `Claude-Session` trailer, so, as before, the trailer says nothing about
  who wrote what.
- `crates/tm-checker/tests/snapshots/derive_int_overflow_past_emax.snap`
  (21838b4) is the sibling `derive_overflow_emax.snap` with the table
  renamed, hand-written since the builder could not run `cargo insta`.
  Same shape of case, so the same single statement [likely].

### No other case under conformance/checker changed

`git diff --name-status 1cac95d..HEAD -- conformance/checker` lists
`NOTES.md` (modified), the new case's five files (added), and
`tools/write_cases.py` (modified). No existing case is modified or
deleted. [Certain]

## The builder's additions beyond the rulings

### 1. The 11.18.1 order rule within one expression

Design line 1025 (and `checker.md:94`): the expression is tokenized whole
and parsed left to right, the check runs as the parser reaches the
literal, so a token error anywhere or a syntax error before the literal is
`E6006`, and a syntax error after it is `E6004`.

True of both implementations. Rust's `parse` (expr.rs:590) calls `lex`
over the whole text before parsing, and `primary` checks the literal
(515-516); Python's `Parser.__init__` calls `tokenize` over the whole
text, and `p_primary` calls `number_literal`. I probed the corners on
Python [Certain, ran] and read Rust's `call` and `primary` for the same
inputs [Certain by reading]:

| Input | Both | Why |
| --- | --- | --- |
| `x < 1e6145 +`, `(1e6145`, `abs(1e6145,)`, `1 < 1e6145 < 2` | `E6004` | the literal is reached before the fault |
| `x < * 1e6145`, `abs(,1e6145)`, `x < and 1e6145` | `E6006` | a syntax error before it |
| `x < 1e6145 + "x`, `x + 1e6145 * \`` | `E6006` | a token error after it; both lex first |
| `nope(1e6145)`, `nope(2, 1e6145)` | `E6006` | both check the call's name before its arguments |
| `abs(2, 1e6145)`, `coalesce(1e6145)` | `E6004` | both count arguments after parsing them all |
| `abs 1e6145`, `1 1e6145 2`, `missing(1e6145)` | `E6006` | the literal is a leftover token, never reached as a value |

The last row is the one place a reader might expect `E6004`; the
sentence's "as the parser reaches the literal" covers it, and the two
implementations agree, so I would leave the wording.

### 2. The sum bound on partial sums

The `group` row (design 1043, `checker.md:112`): `sum` adds `int`
members "exactly with each partial sum bounded as the Precision row
bounds an `int` result". Decisions.md 1572 records it as a case the ruling
leaves open and gives the example (two 6,145-digit members and their
negation: `E5002`; reordered so no partial sum passes the bound: the
total).

Sound, for three reasons. It is what both implementations do without
special code: Rust's `sum` is a fold through `arith`, and Python's loop
calls `int_result` per addition. It mirrors `dec`, whose `sum` already
raises Overflow on the addition that passes `Emax` and already depends on
member order through rounding. And it is the rule already in force inside
one expression: `x * L * L - x * L * L` is `E5002` at the first product in
both implementations, so an intermediate past the bound is an error
wherever it arises. The Rust unit test
`int_result_past_emax_is_overflow` (eval.rs:672) pins the two orders. The
owner should confirm the choice, since the ruling left it open; I would.

### 3. The 11.7 and Where-row edits

Both were needed: each sentence said an `int` is unbounded and would have
contradicted ruling 57 inside the sections `checker.md` copies.
- 11.7 (design 826, `checker.md:27`, `formats.md:98`): "11.6's bound for a
  computed value (adjusted exponent at most `Emax` 6144, so at most 6,145
  digits) applies to computed `int` values, which never leave Rust or
  Python as Arrow". Accurate; "bound for a computed value ... applies to
  computed `int` values" says "computed" twice, which I would not bother
  to change.
- Where row (design 1031, `checker.md:100`): "an `int` can be wider than
  38 digits" replaces "has no size limit" as the reason no value enters
  DuckDB as `DECIMAL`. The right reason, and the crate README's copy of
  the sentence (22-23) says the same.

### 4. The 18-digit D22 threshold

The number is right: libmpdec's `MAX_EMAX` is 999999999999999999, 18
digits, on 64-bit builds, and 8edd6ff's note scoping out 32-bit builds is
fine. The quantity it is applied to is wrong: `Decimal` refuses an
*adjusted* exponent past `MAX_EMAX`, and the text check counts the
exponent's digits alone. A mantissa with two or more integer digits and an
exponent within a few of `MAX_EMAX` passes the check and crashes. The
remaining crash set is, for a mantissa with d integer digits (leading
zeros stripped), every exponent from 10^18 - d + 1 to 10^18 - 1. Details
below.

## The open finding: D22 at the boundary

- **Ran** [Certain]: Python 3.11.2's `Decimal` on the literals, then the
  reference's own functions.

  | Literal | `Decimal(text)` | `exprs.number_literal` | Rust (read) |
  | --- | --- | --- | --- |
  | `1e999999999999999999` (18 nines) | adjusted 999999999999999999 | `E6004` | `E6004` |
  | `1.5e999999999999999999` | same | `E6004` | `E6004` |
  | `99e999999999999999998` | same | `E6004` | `E6004` |
  | `10e999999999999999999` | `InvalidOperation` | **crash** | `E6004` |
  | `1e1000000000000000000` (19 digits) | `InvalidOperation` | `E6004` (text check) | `E6004` |

  `exprs.parse("x < 10e999999999999999999")` raises the same
  `InvalidOperation`, so `validate.py` and `refcheck.py` would exit 1 as
  in the original B.
- **Rust** (`expr.rs:214-226`): the exponent fits an `i64`, the mantissa
  has two significant digits, the adjusted exponent is 10^18, outside the
  range, `E6004`. [Certain by reading]
- **Record.** D22's Applied paragraph (checker-diffs.md 268) says "an
  exponent of 18 digits or fewer reaches `Decimal`, which holds it". It
  holds it only when the adjusted exponent is at most `MAX_EMAX`. The
  docstring (exprs.py 247-250) says the same.
- **Why it does not block.** The crash predates the branch, which removed
  the 19-digits-and-up class; the residue needs a hand-written literal
  with an 18-digit exponent and a multi-digit mantissa; the generator's
  out-of-range arm draws `1e1000000` and five literals near 6144, none of
  this form; no conformance case has it; the Rust side is right. It is
  the owner's ruling applied as worded, and the wording chose a mechanism
  that is necessary but not sufficient.
- **Fix** (three lines, within the same ruling-specified exception, since
  it is still a check on the text before `Decimal`): once the exponent has
  18 digits or fewer, compute the adjusted exponent from the text with
  Python integers, exactly as Rust's `adjusted_exponent` does: exponent
  value, minus the fraction's length, plus the significant digits, minus
  one; refuse outside [-6143, 6144]; then call `Decimal(text)` only for
  the value. That makes libmpdec's limits irrelevant and the two
  implementations' checks identical. The minimal alternative is to extend
  the existing condition with "or the exponent value plus the integer
  digits minus one exceeds 999999999999999999". Either way, correct the
  Applied sentence, and add a `steps/invalid` formats case
  (`x < 10e999999999999999999`, `E6004` at `/ops/0/where`) so CI holds
  both sides to it through `validate.py --check` and the Rust
  conformance test.

## Other checks

- **Spec copies.** Every design line the branch changed inside a copied
  section appears verbatim in `docs/spec/checker.md` (11.6, 11.7, 11.8,
  11.18.1, the Where, Types, Precision, Domain, and `group` rows), and the
  11.6, 11.7, and 11.8 lines in `docs/spec/formats.md`; item 89 is in
  neither, as the files' `design-sections` lists say. The spec-drift
  script was not run. [Certain]
- **Crate cases.** `int_literal_6145_digits` now has `i` = 0 on row a;
  `y` is 6,145 nines, 10^6145 - 6 for `i` = -5, and missing; its
  `final_rows_hash` (`sha256:41fcda42…`) and unchanged `key_map_hash`
  recompute. `int_result_past_emax` shares `steps.json`, `specs/big.json`,
  and `assertion.json` byte for byte with it and differs only in the CSV
  (`i` = 1 on row a); its `expected.json` is `E5002` at `/ops/0/expr` with
  nulls. `int_expected_6145_digits` is unchanged and its hash recomputes.
  [Certain, ran the recomputation]
- **Compile hazards, by reading.** `TypedValue: PartialEq` is implemented
  by hand (`typed_value.rs:83`), so the new `assert_eq!`s on values
  compile; `BigInt * i32` exists in num-bigint 0.4.8; `&BigInt + &BigInt`
  gives a `BigInt`; the `check_literal_range(&s, ..).map(|()| ..s..)`
  borrow ends before the move. Nothing found, but CI must build it.
- **The eval test `decimal128_limits`** builds its operands with
  `Lit::Dec(..).value()`, not through `parse`, so moving the range check
  into the parser does not touch it; the `expr.rs` type tests now parse
  and type in one `and_then` (941). [Certain]
- **Generator arm** (`gencases.rs:2417-2436`): `{e}` is 10^6144 (6,145
  digits, the largest in-range power of ten) and `{n}` is 10^6145 - 1; each
  of the four shapes overflows for |x| >= 1, the second for x != -1, as
  the comment says, and the column's tag is `Int`. Item 89 (design 1588)
  now says five arms of six, four `dec` and one `int`, which is the code.
  [Certain by reading]
- **Decisions entries** 1565, 1574, and 1582 describe what the commits do.
  The claims "`refcheck.py --check` passes on all 163 directories" and
  "on all three directories under `tests/cases/`" are the builder's; I did
  not rerun them.

## Scope and what I did not do

I reopened nothing from the earlier review's seven checks; the commits
here touch ruling 56's ground only at 11.6's wording. I did not compile or
run any Rust, did not run `refcheck.py`, `validate.py`, the spec-drift
script, or any test. I did not check intermediate commits.

## Prompt for the builder

> On `p7-context`, close D22 at the boundary. `exprs.number_literal`
> still crashes with `decimal.InvalidOperation` on
> `10e999999999999999999`: the exponent has 18 digits, so the text check
> passes it, and `Decimal` refuses an adjusted exponent of 10^18 (its limit
> is on the adjusted exponent, not the exponent). Once the exponent has 18
> digits or fewer, compute the adjusted exponent from the text with Python
> ints, as `tm-formats`' `adjusted_exponent` does (exponent value, minus
> the fraction length, plus the significant digits, minus one), refuse
> outside [-6143, 6144], and call `Decimal(text)` only for the value.
> Correct D22's Applied sentence in `docs/decisions/checker-diffs.md`
> ("an exponent of 18 digits or fewer reaches `Decimal`, which holds it")
> and the docstring, add a `conformance/formats/steps/invalid` case
> (`x < 10e999999999999999999`, `E6004` at `/ops/0/where`), log the change
> in `docs/decisions.md` under the same ruling-specified exception, and
> run `validate.py --check` over `steps/invalid` and `steps/valid`.
> Optional, cosmetic: the four code-side mentions of decimal128 without
> clamp 0 (`crates/tm-checker/README.md:12`, `eval.rs:3-4`,
> `reference/checker/README.md:65`, `typed_values.py:7`).

## Addendum, 2026-11-26

Second pass over the six commits since 21838b4: 4b795e4 (ruling 57
addendum), cfce625, 527bfc1, 8cc7dc9, d5113d5, 7ae3410. As before, no test
suite was run and no Rust was compiled (`rustc` is not in the sandbox).
Python's `decimal`, `exprs.number_literal`, `exprs.adjusted_exponent`, and
`exprs.parse` ran on literal strings, once with HEAD's `exprs.py` and once
with cfce625~1's copied to `/tmp` beside the current `errors.py` (unchanged
since) and `typed_values.py` (changed since only in its docstring). Rust by
reading. The owner reports that `tm-checker` compiled, the workspace tests,
clippy, and the differential run passed on the host, and that CI is green;
recorded as reported, not verified here.

- **B at the 10^18 boundary: closed.** `exprs.adjusted_exponent`
  (`exprs.py:242-253`) computes the adjusted exponent from the text with
  Python ints, and `number_literal` checks it against the bounds (273-277)
  before `Decimal(text)` (278), which now runs only for a literal that
  passed. Ran, every one `E6004`: the five literals of the D22 re-audit
  table (`10e999999999999999999`, `1e999999999999999999`,
  `0e999999999999999999`, `0.1e-999999999999999999`,
  `1e-999999999999999999`), this review's `1e1000000000000000000`,
  `99e999999999999999998`, and `1.5e999999999999999999`, and
  `exprs.parse("x < 10e999999999999999999")`, which crashed before. Rust by
  reading (`expr.rs:214-224`): 999999999999999999 fits an `i64`, two
  significant digits, adjusted exponent 10^18, `E6004`. The new case
  `conformance/formats/steps/invalid/where_literal_exponent_18_digits.json`
  expects `E6004` at `/ops/0/where`; `conformance.rs` finds cases with
  `read_dir` (41) and `ci.yml:132` globs `steps/invalid/*.json`, so both
  sides are held to it. [Certain] The fix opens a different boundary; see
  the verdict.
- **Zero coefficients: Rust and Python agree.** Rust's `adjusted_exponent`
  concatenates the integer and fraction digits, strips leading zeros, and
  takes `max(1)` (`expr.rs:220-223`), so a zero coefficient counts one
  digit, which the unit test `adjusted_exponent("0.000") == Some(-3)` (977)
  pins. By reading: `0e6144` is 6144 - 0 + 1 - 1 = 6144, in range;
  `0.0e6145` is 6145 - 1 + 1 - 1 = 6144, in range; `0e6145` is 6145,
  `E6004`. Python ran: `0e6144` and `0.0e6145` valid, text formula and
  `Decimal.adjusted()` both 6144; `0e6145` `E6004`. Also ran and worked by
  hand against the Rust formula: `00e6144`, `0.00e6146`, `0e-6143`,
  `0.0e-6142` valid; `0e-6144`, `0.0e-6143` `E6004`. No disagreement.
  [Certain]
- **D22's Applied sentence (`checker-diffs.md:268`) is now true.** Each
  clause matches the code: the digit-count refusal runs first
  (`exprs.py:269-272`, leading zeros and the sign stripped); `Decimal`'s
  limit is on the adjusted exponent (ran: `Decimal("1e999999999999999999")`
  holds, `Decimal("10e999999999999999999")` raises); the adjusted exponent
  is computed from the text and checked against the unchanged bounds before
  `Decimal` (273-278); and the 2026-11-24 rerun's four results reproduce
  (`1e99999999999999999999` and `1e-99999999999999999999` `E6004`,
  `1e999999999999999999` `E6004`, `1e000000000000000000000000001` valid).
  Its "through `Decimal`" is dated 2026-11-24 and was true then; today that
  literal is `E6004` from the text formula. The Applied 2026-11-26 line
  (281) matches the code; its `validate.py` rerun is the builder's.
  [Certain by reading and the probes]
- **The Python range bounds are unchanged.** `typed_values.py` at cfce625~1
  and at HEAD have the same `CONTEXT` (prec 34, `Emax` 6144, `Emin` -6143),
  `EMAX`, `EMIN`, and `INT_LIMIT` (lines 25-27, 43-47); the file's only
  change on the branch is two docstring lines (7ae3410). `exprs.py`'s diff
  is confined to `adjusted_exponent` and `number_literal`, and
  `EXPONENT_DIGITS` 18 (42) is untouched. The decisions.md entry's nine
  boundary literals rerun as it states: `1e6144`, `9.9e6144`, `1e-6143`,
  `0.1e-6142`, `0e6144`, `0.0e6145` valid; `1e6145`, `0e6145`, `1e-6144`
  `E6004`. [Certain]
- **7ae3410 is comments and prose only.** Six lines in four files: a table
  cell in `crates/tm-checker/README.md:12`, two `//!` lines in
  `eval.rs:4-5`, a fenced text line in `reference/checker/README.md:68`,
  and two lines of `typed_values.py`'s module docstring (8-9, inside the
  `"""` block at 1-13). Each adds "clamp 0" and nothing else. Closes nit 1.
  [Certain]
- **Nothing under `conformance/checker` changed.** `git diff --name-status
  cfce625~1..HEAD -- conformance/checker` is empty, and so is the same diff
  over 21838b4..HEAD; the only conformance change since the re-audit is the
  added formats case. [Certain]
- **Reported and recorded.** The ruling 57 addendum is in the repo
  (4b795e4, `checker-spec-review.md:136-138`): the bound applies to every
  partial sum of `sum`, in row order, confirming ea155f6 and c8a973e; that
  closes this review's item 2. Nit 3 is closed by owner ruling as given in
  the request: `AMBIGUITIES.md` lines 54 and 69 stay as the case writer
  wrote them; no written record of that ruling is in the repo. The host
  compile, tests, clippy, differential run, and green CI are the owner's
  report, not verified here.

### Verdict

**Blocked by one finding.** 527bfc1 closes the 10^18 boundary and opens one
at 4,300 characters. `exprs.adjusted_exponent` converts the exponent's raw
text with `int(exponent)` (`exprs.py:250`), and CPython's int-string limit
refuses a string of more than 4,300 digit characters, leading zeros counted
and the sign not. The digit-count check in front strips leading zeros, so
an exponent of 18 or fewer significant digits written with 4,301 or more
characters passes it and reaches `int()`.

- **Ran** [Certain]: `1e` followed by 4,300 zeros and `1` raises
  `ValueError: Exceeds the limit (4300 digits) for integer string
  conversion` from `number_literal`, and `exprs.parse` on
  `x < 1e0…01` with the same literal raises the same; `1e` followed by
  4,301 zeros does too; with 4,299 zeros the literal is valid, adjusted
  exponent 1; a `+` or `-` sign changes nothing. The pre-fix `exprs.py`
  (cfce625~1) accepts every one of these. Rust accepts them by reading:
  `parse::<i64>()` (`expr.rs:216`) has no length limit and gives 1,
  adjusted exponent 1, in range. `validate.py` catches only `CheckError`
  and `FormatError` (50, 65), so this is a traceback and exit 1, as the
  original B was.
- **Reachable.** No cap on a `where` or `expr` string's length anywhere:
  `maxLength` appears in no schema, `steps.rs` has no length check, and
  the formats spec states none; a 6,145-digit literal is already a
  documented input. Nothing in the suites or the generator writes it (the
  builder's reported green runs would have crashed on one).
- **Why it blocks where the 10^18 residue did not.** That crash predated
  the branch. This one is introduced by the fix under review, in the
  function it changed, on a literal both implementations accepted before
  the branch. The D22 Applied line promises leading zeros behave "as in
  Rust, whose `i64` parse also skips leading zeros"; that now holds up to
  4,300 characters only. The repository already guards this limit the right
  way in `reference/formats/canonical_json.py:_parse_int` (45-47): check
  the text, then `int()`.
- **Fix**, two lines, within the same ruling-specified exception: in
  `adjusted_exponent`, convert the stripped digits,
  `sign = -1 if exponent.startswith("-") else 1` and
  `exp = sign * int(exponent.lstrip("+-").lstrip("0") or "0")`, so that at
  most 18 characters reach `int()` once `number_literal`'s digit-count
  check has run (or move the conversion into `number_literal` after that
  check). Correct the docstring's "Python ints, which have no such limit"
  (266) to say the leading zeros are stripped before the conversion, add a
  sentence to D22's Applied 2026-11-26 line and to the 2026-11-26 entry in
  `docs/decisions.md`, and add a `conformance/formats/steps/valid` case
  (`x < 1e` with 4,300 zeros then `1`, a `filter` over the same `t` as
  `where_literal_exponent_18_digits`) so CI holds both sides to it through
  `validate.py --check` and the Rust conformance test.

Everything else checked here passes. With that fix in and `validate.py
--check` rerun over `steps/valid` and `steps/invalid`, the verdict returns
to merge.

### Prompt for the builder

> On `p7-context`, `exprs.adjusted_exponent`
> (`reference/checker/exprs.py:250`) calls `int(exponent)` on the exponent's
> raw text, and CPython's int-string limit raises `ValueError` past 4,300
> digit characters, leading zeros counted. `x < 1e` followed by 4,300 zeros
> and `1` crashes `validate.py` with a traceback where Rust gives valid (its
> `i64` parse has no length limit) and where the reference before 527bfc1
> also gave valid. Convert the stripped digits instead:
> `sign = -1 if exponent.startswith("-") else 1` and
> `exp = sign * int(exponent.lstrip("+-").lstrip("0") or "0")`, the way
> `reference/formats/canonical_json.py:_parse_int` guards the same limit.
> Correct the docstring ("Python ints, which have no such limit": say the
> leading zeros are stripped first), add one sentence to D22's Applied
> 2026-11-26 line in `docs/decisions/checker-diffs.md` and to the
> 2026-11-26 entry in `docs/decisions.md`, add a
> `conformance/formats/steps/valid` case with that literal as a `filter`
> over the same table as `where_literal_exponent_18_digits`, and run
> `validate.py --check` over `steps/valid` and `steps/invalid` and
> `reference/formats/test_formats.py`. Do not touch `conformance/checker/`.

## Addendum 2, 2026-11-26

Third pass, run 2026-11-27, over the five commits since 7ae3410: 152a2de,
12bc4b3, 2afce51, 7813ae4, 657d413. `git diff --stat 7ae3410..HEAD` is four
files: `reference/checker/exprs.py` (12 lines in, 4 out, all inside
`adjusted_exponent` and `number_literal`), the new case,
`docs/decisions.md`, `docs/decisions/checker-diffs.md`. As before, no test
suite was run and no Rust compiled (no `rustc` in the sandbox). Python
probes ran `exprs.number_literal`, `exprs.adjusted_exponent`, and
`exprs.parse` on literal strings, and, for the int-to-text direction,
`ops.run` in-process over an in-memory table, mirroring
`refcheck.check_case` line by line. Rust by reading. The owner reports that
the workspace tests (which run the new case through Rust), clippy, the
differential run, and CI passed; recorded as reported, not verified here.

- **The blocker: closed.** `adjusted_exponent` (`exprs.py:255-256`) reads
  the sign from the text and gives `int()` the exponent with its sign and
  leading zeros removed; `number_literal`'s 18-digit check (277) strips the
  same way and runs first, so at most 18 characters reach `int()`. Ran,
  `Z` 4,300 zeros, `W` 10,000: the builder's seven reproduce (`1eZ1` 10,
  `1e+Z1` 10, `1e-Z1` 0.1, `1eZ0` 1, `1Ze-4300` and `0.Z01e4302` valid,
  `1eZ6145` `E6004`), and `exprs.parse("x < …")` agrees on each. Mine,
  every one as Rust's formula gives by reading (`expr.rs:214-224`;
  `i64::from_str` takes a `+` or `-` and any run of leading zeros, no
  length cap; the lexer, 284-290, takes digits without limit): signs at
  the bounds, `1e+Z6144`, `1eZ6144`, `1E+Z6144`, `1e-Z6143` valid,
  `1e+Z6145`, `1e-Z6144` `E6004`; `1eW1`, `1e-W1` valid; `1eW` and `1e-W`
  followed by 18 nines `E6004` from the adjusted check; `1eW` followed by
  19 nines `E6004` from the digit count (Rust: 19 nines does not fit an
  `i64`, `None`, `E6004`); long mantissa, an `INT` of 6,145 digits valid
  and exact as `int`, 6,146 `E6004`, `1` + `W` with `e-3856` valid
  (adjusted 6144), `e-3855` `E6004`, `e-Z3856` valid; long fraction, `0.`
  + 6,142 zeros + `1` valid (-6143), 6,143 zeros `E6004`, `0.` + `W` +
  `1e3858` valid, `e3857` `E6004`, `e+Z3858` valid; `1.` + `W`, the same
  with `eZ6144`, and 6,145 nines `.` `W` valid, with `e1` `E6004`. The
  text formula equals `Decimal.adjusted()` on every literal `Decimal`
  accepts. [Certain]
- **The sweep list: complete for every `int(` call, each reason true;
  one implicit conversion it does not cover.** `grep -rn '\bint('` over
  the two directories finds exactly the seven call sites the list names
  (`exprs.py:256, 294`; `typed_values.py:241, 265, 282`;
  `canonical_json.py:47`; `tables.py:162`) and no other; `_is_int` is
  `isinstance` (`ops.py:70-71`). Reasons against the code: `int(d)` is on
  a `Decimal` (294; ran, the 6,145-digit `INT` literal evaluates exactly);
  `_parse_int` checks `len(text.lstrip("-")) > 16` before `int(text)`
  (45-47) and the `json` scanner's integer token has no leading zeros;
  `parse_cell` runs `INT_RE.fullmatch` (no leading zeros) and the 38-digit
  width check on the text before `int(text)` (153-162); `parse_typed` is
  `int(Decimal(v))` after `INT_RE.fullmatch` (235-241); `DATE_RE`'s groups
  are `[0-9]{4}`, `{2}`, `{2}` and `DATETIME_RE`'s `hh`, `mm`, `ss` are
  `[0-9]{2}`, both `fullmatch` (51-55, 262, 276). The miss:
  `refcheck.py:155` loads `expected.json` with plain `json.loads`, whose
  default `parse_int` is `int`, so a bare JSON integer of more than 4,300
  digits there is a `ValueError` traceback, not a reported difference (ran
  `json.loads("1" * 5000)`). Every other file goes through
  `canonical_json.parse` (`refcheck.load_json`; `validate.py:43, 74`).
  Unreachable from a well-formed `expected.json`: the result's only bare
  integers are the per-step `rows` counts, and every typed `int` is a
  string. Non-blocking. [Certain]
- **Int to text: every path a 6,145-digit int can reach is guarded;
  nothing crashes.** Ran, in-process, over an `int` column with cells 4,
  5, 4, and missing: `derive big = x * L * L` (`L` = 10^3072), `-big`,
  `abs`, `coalesce(big, 0.5)` (widened to `dec`), `log10(big)`,
  comparisons, `join`, `sort` and `rank` by `big`, `take`, a `filter`
  whose literal carries the 4,300-zero exponent, `group` by `big` with
  `count` and `max`, and `group` by a constant with `sum`, `mean`,
  `median`, `max`; then `to_json` of every row, `id_of` of the rows and
  the key map, `json.dumps` of the whole result, every description. All
  completed: `sum` of 4e6144 and 5e6144 is the exact 6,145-digit 9e6144,
  the key map holds two 6,145-digit keys, `mean` and `median` are missing
  (the double is inf), and `s + s2` past the bound is `E5002`. The places,
  from a grep for `str(`, `repr(`, `format(`, f-strings, `%`, and
  `json.dumps` over both directories:
  - `typed_values.int_text` (65-69): `str(n)` under 10^4000, else
    `str(Decimal(n))`. Reached by every `int` `Value` through `to_json`
    (95): rows, key map, group keys, `member_count`, `rank`. `Decimal(int)`
    and `str(Decimal)` are libmpdec's, not the int-string path; ran, 6,145
    digits exact, positional, sign kept, on both sides of 10^4000 and at
    10^4300. Safe.
  - `Value.__repr__` (101): formats `to_json()`, so the int is already
    text; ran, fine.
  - `format_dec` (128), `dec_from_double` (156),
    `dec_from_double_shortest` (168): a `Decimal` or a `float`, never an
    int. A widened int (`exprs.py:417, 520`; `as_decimal`, 177) becomes a
    `Decimal` by `Decimal(int)`, a binary import in `_decimal`, no text.
  - `describe.number` (12): `format(n, ",")` on a row or group count, or
    `take`'s `n`, which `canonical_json.parse` bounds to 2^53-1 (16
    digits). A computed int never reaches it.
  - `exprs.render` (590): a literal re-emits its text, `node[2]`, never
    `str(value)`; the description of `big = x * L * L` carries the
    3,073-digit literal verbatim (ran, 6,179 characters), and the
    `filter`'s carries the 4,303-character one.
  - `ops.pointer` (53) `str(p)`: a member name or an op index.
    `ops.not_a_choice` (67) `{value!r}`: `steps` or `v` from the document,
    bounded by the loader. Every other message in `ops.py`, `exprs.py`
    (279, 284: `text[:40]`), `tables.py` (`{text!r}`, a scale, a row
    number), `assertion.py` (`.t`, `len`, keys), `errors.py`, and
    `validate.py` formats a type, a name, cell text, or a small count,
    never a computed value.
  - `refcheck.py:152` and `136` `json.dumps`: the result holds counts,
    strings, and `to_json` objects; `expected.json`'s leaves are bounded
    by its own loader. Ran on the pipeline's result, 24,721 characters.
  - `canonical_json._serialize` (150-153): `str(value)` only after
    `abs(value) > LIMIT` passed; the refusal's message at 152 formats the
    int in an f-string, which is `ValueError` instead of `E1001` for a
    Python int of more than 4,300 digits (ran `canonical({"a": 9 *
    10**6144})`). Unreachable from the checker: every value it hashes went
    through `to_json` first, and `parse` bounds file ints; only a direct
    caller with such an int reaches it. Non-blocking.
  - `canonical_json.py:22, 46, 49, 54, 132`, `ids.py`: a constant, text
    already bounded, hex digests, a code point.
  - One dependency, not a defect: all of this holds because `decimal` is
    the C `_decimal` (ran: loaded, libmpdec 2.5.1). The pure-Python
    fallback `_pydecimal` builds `Decimal(int)` with `str(abs(value))` and
    `int(Decimal)` with `int(self._int)`, and both raise the same
    `ValueError` at 6,145 digits (ran). Standard CPython builds ship
    `_decimal`. [Certain]
- **The docstrings and the Applied line.** `number_literal`'s docstring
  (263-275) is true clause by clause: the digit-count refusal runs first
  without a conversion (277), the stripped text reaches `int()` (256), the
  adjusted exponent is checked before `Decimal(text)` (281-286), and "no
  such limit" refers to `MAX_EMAX`. `adjusted_exponent`'s (243-253) is
  true at its one call site, after the check (`exprs.py:281` is the only
  caller, grep); its "holds any exponent the text can write" is not true
  of the bare function, which raises `ValueError` on an exponent of 4,301
  significant digits and holds 4,300 (ran). D22's Applied line
  (`checker-diffs.md:281`) is true except one count: "an exponent of 4,300
  or more characters" should read "more than 4,300 digit characters"; the
  pre-fix `exprs.py` (7ae3410, run from a copy) accepts an exponent of
  exactly 4,300 digits and one of a sign and 4,300 digits (4,301
  characters), and crashes at 4,301 digits. The re-audit paragraph below
  it (282, and the table's "4,301 digits") and the `decisions.md` entry
  (1596-1610) have it right. Both non-blocking. [Certain]
- **The Python range bounds are unchanged.** `typed_values.py:24-47` at
  HEAD: `prec` 34, `Emax` 6144, `Emin` -6143, `EMAX`, `EMIN`, `INT_LIMIT`
  10^6145; its only change since cfce625~1 is two docstring lines.
  `EXPONENT_DIGITS` 18 (`exprs.py:42`) is untouched, and the branch's
  `exprs.py` diff since 7ae3410 lies inside lines 245-275. The nine
  boundary literals rerun as recorded: `1e6144`, `9.9e6144`, `1e-6143`,
  `0.1e-6142`, `0e6144`, `0.0e6145` valid; `1e6145`, `0e6145`, `1e-6144`
  `E6004`. [Certain]
- **Nothing under `conformance/checker` changed.** `git diff
  --name-status 7ae3410..HEAD -- conformance/checker` is empty. [Certain]
- **The new case.**
  `conformance/formats/steps/valid/where_literal_exponent_leading_zeros.json`:
  the `where` is `x < 1e`, exactly 4,300 zeros (regex-counted), `1`;
  ASCII, newline-terminated; `tables`, `from`, `specs`, and the op's
  members equal the sibling
  `steps/invalid/where_literal_exponent_18_digits.json`'s, which differs
  only in its literal; `expect` is `{"valid": true}`. Through the
  reference in-process (`ops.validate_shape`, then
  `validate_against_specs` with the case's specs): valid; the sibling:
  `E6004` `/ops/0/where`. Rust by reading: `lex` takes the digits,
  `adjusted_exponent` gives 1, `check_literal_range` passes;
  `conformance.rs` runs every `steps/valid` case through
  `Steps::from_json` then `check` and requires `Ok` (207-215), and
  `ci.yml:132` runs `validate.py --check` over `steps/valid/*.json`. The
  case is now the ninth under `steps/valid`. [Certain by reading and the
  in-process run]
- **Reported and recorded.** The owner's report: workspace tests with the
  new case through Rust, clippy, the differential run, CI green; not
  verified here. `decisions.md` 1596-1610 records the fix, the sweep, and
  the builder's reruns; the owner ruling on nit 3 is now written down at
  1612-1614, closing the first addendum's note that no record of it was
  in the repo. [Certain]

### Verdict

**Merge.** The blocker is closed on the ruled input and at the limits
around it; the Python reference and Rust agree on every probe; no
int-to-text path a computed int can reach crashes. Four non-blocking
items remain, none of which changes behaviour on a valid input: the
Applied line's count, a clause in `adjusted_exponent`'s docstring,
`refcheck.py:155`'s loader, and `canonical_json.py:152`'s message.

### Prompt for the builder

> On `p7-context`, four non-blocking corrections from the re-audit's
> second addendum. (1) `docs/decisions/checker-diffs.md:281`: "an exponent
> of 4,300 or more characters" is off by one and counts characters; write
> "an exponent of more than 4,300 digit characters" (exactly 4,300 digits,
> or a sign and 4,300 digits, was accepted before the fix). (2)
> `reference/checker/exprs.py:247-248`, the `adjusted_exponent` docstring:
> "it holds any exponent the text can write" is true only behind
> `number_literal`'s 18-digit check; the bare function raises `ValueError`
> on 4,301 significant exponent digits. Say "any exponent of at most 18
> significant digits, which the caller has checked". (3)
> `reference/checker/refcheck.py:155` loads `expected.json` with plain
> `json.loads`, whose default `parse_int` is `int()`, the one implicit
> `int()` on file text the sweep's wording does not cover; load it with
> `load_json` as the case's other four files are, and add the line to the
> sweep list in `docs/decisions.md`. (4)
> `reference/formats/canonical_json.py:152`: the `E1001` message formats
> the refused int in an f-string, which is `ValueError` for a Python int
> over 4,300 digits; unreachable from the checker, but render it through
> `Decimal` or drop the value from the message. Rerun `validate.py --check`
> over `steps/valid` and `steps/invalid`, `test_formats.py`, and
> `refcheck.py --check` over the three case directories. Do not touch
> `conformance/checker/`.

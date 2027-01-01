# Decisions and deviations log

Deviations from `docs/design/toulmin_v1_design.md`, one entry each: date,
what was done differently, why. Design-level decisions with their own record
live under `docs/decisions/`.

## 2026-11-10 P0: glibc 2.17 fallback built with zig, not in a CentOS 7 container

**What.** ci.yml and release.yml build the glibc 2.17 fallback with
`cargo zigbuild --target x86_64-unknown-linux-gnu.2.17` (glibc 2.17 headers,
zig's statically linked C++ runtime), not "inside a CentOS 7 container with
static libstdc++" as the design's Portability section words it. The CentOS 7
container build was made once, on the owner's host with podman, and its
results are in `docs/decisions/musl-spike.md`; the smoke runs on CentOS 7,
Rocky 8 and Rocky 9 were made in real containers on the host and, in the
agentbox session (no container runtime), through those distributions'
loaders and root filesystems.

**Why.** The CentOS 7 build needs an end-of-life base image and an opt-out
(`DUCKDB_CUSTOM_PLATFORM`) for an ABI DuckDB upstream refuses, and it still
links `libstdc++.so.6` dynamically at the gcc 4.8 level. The zig path needs
neither and is checked by the same symbol ceilings and the same smoke
containers. The CentOS 7 recipe is kept as the known-good alternative if the
zig job fails on CI.

## 2026-11-10 P0: local musl std built from rust-src

**What.** The local musl static spike builds used `-Zbuild-std` (via
`RUSTC_BOOTSTRAP=1` on the pinned stable 1.99.1) with the `rust-src`
component, `relocation-model=static`, and the cross toolchain's `libgcc_eh.a`
as `libunwind`. CI uses the rustup `x86_64-unknown-linux-musl` std component
and none of these flags; `.cargo/config.toml` holds only `+crt-static`.

**Why.** The sandbox proxy blocks `static.rust-lang.org`, the only source of
the prebuilt musl std; conda-forge ships Rust 1.99.1 but no musl std. The
std sources are identical, so the numbers the spike prints are the ones that
matter; the P0 checkpoint still requires the spike to pass on CI with the
rustup component.

## 2026-11-10 P0: deny.toml "allowed-crate list" is the lock file's crate names

**What.** Item 4's allowed-crate list is `[bans] allow` in `deny.toml`,
holding every crate name in `Cargo.lock` (workspace members included),
regenerated and reviewed whenever the lock changes.

**Why.** cargo-deny applies `allow` to the whole graph, so a list of the
direct dependencies alone would fail on every transitive crate. Listing the
lock's names keeps the design's intent (no crate enters unreviewed) with a
mechanical update.

## 2026-11-10 P0: symbol-versions.sh accepts CentOS 7's libstdc++ levels

**What.** For the glibc fallback the script's ceiling is GLIBC 2.17 and, for
GLIBCXX and CXXABI, the levels CentOS 7's libstdc++ 4.8.5 exports (3.4.19 and
1.3.7), rather than requiring that no libstdc++ version be referenced.

**Why.** "Static libstdc++" as the design states it is a means; the test that
matters is that the binary loads on CentOS 7. A fully static C++ runtime
references no GLIBCXX version and passes; a devtoolset-style hybrid link
would reference 3.4.19 and below and also runs there.

## 2026-11-10 P0: Cargo.lock is empty between the spike's deletion and P1

**What.** Item 2 commits `Cargo.lock`, and item 1's exact pins were locked
by building the spike. Deleting the spike (item 9) leaves a workspace with
no members, so the committed lock holds no packages until P1 adds the first
crate. The lint and deny-audit CI jobs, which cargo cannot run on a
memberless workspace, are no-ops until `crates/` exists.

**Why.** Item 9 requires the spike to be deleted in the change that lands
the decision record, and cargo cannot lock dependencies no member uses. The
pins themselves stay exact in `Cargo.toml`, so P1's first `cargo build`
locks the same versions the spike built against; `deny.toml`'s allowed-crate
list is kept as reviewed for P0 and re-checked when P1 regenerates the lock.


## 2026-11-11 P1: event bodies are schema-checked JSON, not one struct per type

**What.** Item 14 asks for "typed bodies for exactly the 11.16 gate A
types". `tm-formats` has a closed `EventType` enum with one variant per
11.16 row, and each type's body schema is a declared list of `(key, form)`
in its namespace module (`events/{project,settings,files,...}.rs`). A
`KnownEvent` is a type plus a body validated against that schema and held
as a JSON object; there is no Rust struct with a field per body key.

**Why.** Most body values have no form stated in 11.16 (titles, notes,
sizes, `sql`, `versions` members), so per-type structs would hold
`serde_json::Value` fields and add nothing a schema table does not. The
closed set, the exact key sets, the stated forms, and "an opaque event
cannot be written" all hold. The libraries that fold these events (P3,
P6, P7) can add typed accessors when they read a body.

## 2026-11-11 P1: no decimal arithmetic in typed_value.rs

**What.** Item 15 covers "the 11.6 encoding over `bigdecimal` at 34-digit
precision, half-even". `typed_value.rs` has the encoding, the lexical
rules, the 34-digit context rounding (`round_to_context`), both
IEEE-double conversions, and the Arrow mapping. It does not implement the
arithmetic operators `derive` uses (`+`, `-`, `*`, `/` with the General
Decimal Arithmetic ideal exponents) or the `E5002` overflow condition.

**Why.** Arithmetic is evaluated by the Checker (11.18.2, item 54, P4),
and where `E5002` begins is one of the facts the readiness report's B3
lists for P4's 11.18.5. Building it in P1 would decide that boundary in
code. The assertion rules item 18 needs use exact, unrounded arithmetic
(11.18.3), which `bigdecimal` gives directly.

## 2026-11-11 P1: CI gains the cross-implementation ID diff and builds the catalog for spec drift

**What.** `.github/workflows/ci.yml` (item 6) changed in two jobs. The
`conformance` job now runs the formats suite once more with
`TM_FORMATS_IDS_OUT` set, runs `python3 -I reference/formats/test_formats.py`
the same way, and diffs the two listings. The `spec-drift` job installs
the toolchain and builds `tm-formats` with `TM_ERRORS_OUT` set before
running `scripts/ci/spec-drift.sh`.

**Why.** The P1 checkpoint requires identical IDs for every case, and no
job compared the two implementations' outputs. `spec-drift.sh` (P0) fails
when `docs/errors.md` exists and `TM_ERRORS_OUT` does not point at
`build.rs` output, and the job as written in P0 never built anything.

## 2026-11-11 P1: conformance case format documented in the crate README

**What.** The shape of every file under `conformance/formats/` is
described in `crates/tm-formats/README.md`, not in a file under
`conformance/`.

**Why.** Item 90 lists only the case directories, and every crate has a
README (Detailed Implementation Plan preamble). The format is a test
harness contract between `tests/conformance.rs` and
`reference/formats/test_formats.py`, not a Toulmin format.

## 2026-11-11 P1: deny.toml allow list extended, not regenerated

**What.** P1's first build locked 106 packages. Six names not in the P0
allow list were added (`bigdecimal`, `equivalent`, `indexmap`, `tinyvec`,
`tm-formats`, `unicode-normalization`). The P0 names that the lock no
longer holds (DuckDB, mimalloc, rustix, and their dependencies, plus the
deleted `musl-duckdb`) were kept rather than dropped.

**Why.** Those crates are pinned workspace dependencies, reviewed at P0,
that P2 brings back with `tm-duckdb` and `tm-fsfacts`; regenerating from
the P1 lock would delete and re-add them a phase later. `cargo deny check`
passes (bans, licenses, sources, advisories). `musl-duckdb` should be
removed when P2 regenerates the list.

## 2026-11-11 P1: Arrow conversion errors in tm-formats use E3102

**What.** `typed_value::to_arrow` and `from_arrow` report a value that does
not fit item 47's Arrow type (scale above the column's, more than 38
digits, a timestamp outside the nanosecond range, a value of another type)
as `E3102` with no `field`.

**Why.** Item 47 names `E3102` for exactly these failures during parsing,
and item 15 places the conversion in `tm-formats`. The row and column
`E3102` carries are added by `tm-files` (P3), which knows them.

**Note, 2026-11-11 (review N9).** `to_arrow` is for parsed table values
on their way into DuckDB (item 47) and is not on the `derive` path: a
derived value that overflows is 11.6's `E5002`, decided at P4, and must
not reach `to_arrow` to surface as `E3102`.

## 2026-11-11 P1 review: clarification of pre-P1 decision 3 (negative zero)

**What.** Decision 3 in `docs/design/decisions-p1.md` says a computed
negative zero "is written `0`". 11.6 and `typed_value.rs` read that as
"written without its sign, scale kept": `-0.00` is `0.00`, not `0`. The
owner confirmed this reading on the P1 review (M6).

**Why.** Decision 3 fixes the sign, and the scale rules it adopts (the
General Decimal Arithmetic ideal exponents) fix the scale; dropping the
scale as well would make zero the one value whose scale the arithmetic
rules do not predict. No design text changed.

## 2026-11-11 P1 review: snapshot `ino` is a decimal string (B2)

**What.** 11.16's `snapshot` object carries `ino` as a decimal string
(`0|[1-9][0-9]*`) instead of a JSON integer; `size`, `mtime_ns`, and
`ctime_ns` stay integers. `events/mod.rs` checks the string form and the
`file.version_added` conformance cases carry it.

**Why.** Owner's ruling on the review: 11.1 caps JSON integers at 2^53-1
and inode numbers are unsigned 64-bit, so Lustre, GPFS, and XFS with
`inode64` would hit `E1001` at `file.register`. Recorded as a dated note
under decision 10 in `decisions-p1.md`.

## 2026-11-11 P1 review: report handle is `R<n>` (M7)

**What.** 11.16 fixes the report handle as `R<n>`, allocated by
`report.add` like `F<n>`; `report.registered` carries `report` and
`path`; `claim.added.report` is an `R<n>`; 11.20's report page is
`reports/R<n>.html`. The "format not fixed in gate A" sentence is gone,
`ReportHandle` parses `R<n>`, and the `report.registered` and
`claim.added` conformance cases carry `R1`.

**Why.** Owner's ruling on the review. Disagreement recorded: the design
already uses `R<n>` for run handles (the glossary's `R12`, 11.16's
`origin.run`, `tm run again R10`, the CUJs). The field a handle sits in
tells the two apart in the record, but the glossary presents handles as
one namespace the CLI and the view pages address by handle alone. Applied
as ruled; the collision is reported for a one-letter decision before P6
builds `report.add`.

**Ruling, 2026-11-11.** The owner changed the report handle to `T<n>`;
`R<n>` stays the run handle. 11.16, section 9's `report.add` row, 11.20's
page path (`reports/T<n>.html`), `ReportHandle`, and the `report.registered`
and `claim.added` cases now carry `T<n>`.

## 2026-11-11 P1 review: assertion cases split into schema and eval (M5)

**What.** `conformance/formats/assertions/` holds only
`schema/*.json` (11.9 validity and refusal). The evaluation cases, which
name an `observed` value and an 11.18.3 outcome or error, moved unchanged
to `conformance/checker/assertions/eval/`; `tests/conformance.rs` in
`tm-formats` no longer reads them, and no test runs them until
`tm-checker`'s conformance test (item 59) at P4. Items 59, 90, and 92, the
P5 row, and the two Verification Plan conformance rows say so.

**Why.** Owner's ruling on the review: an assertion's outcome is a
Checker fact, and P1 does not freeze 11.18.3. The `evaluate` function and
its unit tests stay in `assertion.rs` (item 18), unchanged.

**Layout, 2026-11-11 (owner).** Each eval case is a directory
`eval/<name>/` with `case.json` (the assertion and `observed`) and
`observed.p1.json` (the outcome or error the P1 Rust side gave). P4's
independent session writes `expected.json` from `checker.md` and
`case.json` only, so it cannot mistake P1's outcome for the expectation;
`observed.p1.json` is kept only for comparison. Item 92 states this.

## 2026-11-11 P1 review: integer range is plus or minus 2^53-1 (N1)

**What.** 11.1, `canonical.rs`, and `canonical_json.py` accept integers
within plus or minus 2^53-1 and refuse 2^53 itself with `E1001`. The
`int_limits` canonical case and the RFC 8785 test changed accordingly.

**Why.** RFC 7493 (I-JSON) gives `[-(2^53)+1, 2^53-1]` as the range every
implementation represents exactly; the earlier text, inclusive of 2^53,
did not match the standard 11.1 cites.

## 2026-11-11 P1 review: a non-NFC `str` is normalized, not refused (N3)

**What.** 11.6 says a `str` `v` that is not NFC is replaced by its NFC
form when read, never refused. `TypedValue::from_json` normalizes instead
of raising `E1004`; the `str_not_nfc` typed-value case now expects the
normalized value.

**Why.** Owner's ruling on the review: 11.6's table said "NFC-normalized"
and its lexical-form paragraph said "must already be NFC", and the two
disagreed on whether a reader refuses. Normalizing matches the table and
11.22's drift normalization, which also normalizes rather than refuses.

## 2026-11-11 P1 review: formats codes on the section 9 rows (N4)

**What.** `claim.add` (and `claim.supersede`, which reads "as
`claim.add`") lists `E1001`, `E1003`, and `E1004` for its `--steps` and
`--assert` files; `apply` lists `E1001` and `E1003` for the action file.
No other gate A row reads a JSON document the user supplies.

**Why.** Owner's ruling on the review: section 9 names the codes each
operation can produce, and these three were produced only by rows that
did not list them.

## 2026-11-11 P1 review: a higher nested format version makes the event opaque (M1)

**What.** 11.16 says a `steps.steps`, op `v`, `assertion.assert`, or
`spec.spec` above the reader's highest known version makes the whole
event opaque under 11.11, like a higher `tv`; the body is not checked.
`E6002` for an unknown version stays for author input. `envelope.rs`
checks this before the body schema, and two envelope cases (`claim.added`
with `filter` v2, `file.parse_spec_set` with `spec` 2) read as opaque.

**Why.** Reviewer's fix. Without it a later op version would turn a valid
later chain into `E1002` at the line level for a gate A reader, defeating
per-op versioning.

## 2026-11-11 P1 review: both ref spellings are one form; `kind` is `input` or `output` (M2)

**What.** `ClaimRef` parses `C<n>` and `S<n>.<m>`; 11.16 says the ref form
is the same in every gate and gate A operations allocate only `C<n>`.
`file.registered.kind` is `input` or `output`. 11.22's span regex now
follows the no-leading-zero rule. The two invalid cases that froze the
refusals (`claim.retracted` with `S4.12`, `file.registered` with
`output`) are replaced by other refusals, and valid cases carry each.

**Why.** Reviewer's fix: the glossary, 7.1, 5.4, 11.22, and 6.1 already
give promoted session claims and output files main-chain events at tv 1,
so refusing them in the body form would cost gate B and C a tv bump on
seven types.

## 2026-11-11 P1 review: `src` only for owner actors; reserved `src.confirmed_by` (M3)

**What.** 11.2: `src` is `null` unless `actor.kind` is `owner`, and then
carries the three D23 facts plus the reserved `confirmed_by` (an event
ID) when present. 11.13 lists `src.confirmed_by`. `Head.src` is an
`Option`; the journal-line case carries `src: null`, and new cases cover
a session actor with `src`, an owner without it, and `confirmed_by`.
I chose `null` rather than "absent or null" so one fact has one encoding.

**Why.** Reviewer's fix: 11.2 says `src` is for owner actions, and D27
needs somewhere to put the confirming viewer event's hash without an
`env` or `tv` bump.

## 2026-11-11 P1 review: a form for every body value (M4)

**What.** 11.16 states a form for every key; the one `Any` left is
`claim.checked.assertion.observed`, decided at P4 (item 18, B3). Choices
made here: `content_label` is `content_changed`, `carried_forward`, or
`metadata_only` (snake_case like `origin.kind`); `size` and
`compressed_size` are integers, a directory version's meaning being item
28's; `algorithm` is `md5` or `sha256`; `title`, `description`,
`sentence`, `reason`, and `description` in `claim.checked.steps` are
non-empty strings; `source`, `qualifiers`, `note`, and `evidence.detail`
are strings or `null`; `key_map` is a list of lists of typed values;
`parse_specs` maps version handles to IDs. `events/*.rs` checks each.

**Why.** Reviewer's fix: `Any` in a hashed body lets one fact take two
encodings and two IDs, and tightening later at the same `tv` would break
frozen valid lines. The reviewer's table showed each "open" form was in
fact stated elsewhere in the design.

## 2026-11-11 P1 review: assertions are checked against the table schema (M5, second part)

**What.** 11.9 states a validation-time check of an assertion against the
final table's schema (`row` arity and types, `column` existence,
`expected` and `compare_rows` type compatibility) with the codes and
pointers; `Assertion::check(&TableSchema)` implements it, and
`assertions/schema/` cases with a `table` member exercise it. 11.9 also
says a mismatch found at a re-check is verdict `error` with `E6004`.

**Why.** Reviewer's fix: the type mismatches the moved eval cases raised
at evaluation time are catchable before anything runs, since
`TableSchema` exists, and 7.3 says re-checks record rather than refuse.

## 2026-11-11 P1 review: the formats row says what Python checks when (M8)

**What.** The Verification Plan's "Conformance: formats" row now says
Python checks the meaning of `canonical/`, `ids/`, and the line level of
`envelope/` at P1, and of `steps/` and `assertions/schema/` from P5; the
rest of the suite is a hash agreement at P1.

**Why.** Reviewer's finding: the row claimed "by both" for validation
results the Python side does not compute until item 87's `validate.py`.

## 2026-11-11 P1 review: nits taken (N7, N8, N10) and declined (N2, N5, N6, N11)

**What.** N7: the Spec drift row states the normalization rule itself and
names the script as its implementation. N8: `conformance/formats/` gains
`parse_spec/` and `citations/` (JSON form and CLI spelling), so `E3103`,
`E3104`, `E3105`, and `E6007` have cases; item 90 lists them. N10: the
11.18.2 `rank` row says a table with a `rank` column must `select` it
away first.

Declined: N2 (fault precedence), because "either code is conforming"
would make the `float_before_duplicate` case and the Python check
ambiguous, and the rule is stated in 11.1, not left to an implementation;
N5 (a separate code for schema faults), because it adds a code the
catalog gates and section 9 would have to carry for a readability gain G2
does not require, and `field` already locates each fault; N6 needs no
change (noted: `E6006` is taken); N11, because changing ID derivation is
a `record.json` `hash_alg` change, not an envelope version change, and a
line's ID must be checkable to chain `prev`.

## 2026-11-11 P2: everything beyond `HEAD.offset` is a torn tail

**What.** 3.1 said a torn tail is a batch beyond `HEAD.offset` whose
declared length is not satisfied or whose hash does not match, which left
a complete, valid batch beyond `HEAD.offset` undefined. 3.1 now says
`HEAD` is the commit point (11.21 step 3) and every byte beyond
`HEAD.offset` is uncommitted and is truncated as a torn tail at lock
time; `HEAD.offset` beyond the segment's end or inside a batch is
corruption (`head_offset_mismatch`), never truncated.

**Why.** A crash between 11.21's step 2 (segment synced) and step 3
(`HEAD` renamed) leaves exactly that state, and the command that wrote
it never finished, so its batch was never acknowledged. Treating it as a
fork would wedge the record after an ordinary crash; truncating it is
the rollback the write sequence implies.

## 2026-11-11 P2: fencing compares `HEAD.epoch` for equality, and re-reads the lock before the `HEAD` rename

**What.** 3.1's pre-append check refuses when `HEAD.epoch` differs from
the writer's own epoch, not only when it is higher. 11.21 step 3 gains a
re-read of `main/lock` immediately before the rename: a lock file that
is absent or carries another epoch stops the writer with `E2102`.

**Why.** A writer wrote its own epoch to `HEAD` when it took the lock, so
any other value there is another writer's. The lock re-read closes the
window in which a holder paused after step 2 wakes after a takeover and
renames a stale `HEAD` over the new holder's: the new holder has by then
truncated the paused writer's batch as a torn tail, and the stale `HEAD`
would point into it.

## 2026-11-11 P2: segment numbering, canonical small files, the initial `HEAD`, and event positions

**What.** 11.3 now states what the record conformance chains freeze:
segments are numbered from `000001`; batch headers are canonical JSON
with `b` from 1 and the writer's epoch; `HEAD`, `lock`, and
`record.json` are canonical JSON plus one newline; `project.init` writes
`HEAD` as seq 0, segment 1, offset 0, `last_id` the main chain's genesis
string, batch 0, epoch 0; the lock file's field forms; a record whose
`format` is above the binary's opens read-only. An event's position is
`(segment, offset)` with `offset` the byte offset of its line in the
segment's uncompressed bytes; 11.17 says `events.segment` and
`events.offset` hold it, and 11.21 that packed offsets are uncompressed
offsets.

**Why.** Each of these is a byte in a frozen fixture or a column the Core
will fill, and none had one stated encoding. The genesis string as the
initial `last_id` removes a special case from the first append.

## 2026-11-11 P2: the Record never reads the index (plan-M5; runbook section 6)

**What.** Item 37 no longer has `scan.rs` resolve an event ID "via the
index's `events` table". The Record reads by position and scans linearly
by ID; the Core resolves an ID to a position through `events` and asks
the Record for that position. 11.17 states the same from the index side.

**Why.** The readiness report's plan-M5 and the runbook's first section 6
row: a Record that reads the Core's index inverts the crate graph (rule
6, rule 1). The fix is the one the runbook names.

## 2026-11-11 P2: `verdict_data_changed` leaves `conformance/record/tamper/` (plan-M1; runbook section 6)

**What.** Item 41 lists eight tampering cases; `verdict_data_changed` is
item 82's `audit_tampering.rs` case only, where item 82 already lists it.

**Why.** `tm-record` cannot detect a changed verdict's data: the chain
and the objects verify clean, and only the Checker's re-run sees the
difference. A Record conformance case for it could never pass.

## 2026-11-11 P2: verification reports a list of findings, with `head_field_mismatch` and a fixed check order

**What.** Item 38's `VerifyReport` enum is a list of `Finding`s, one
variant per item 41 case plus `head_field_mismatch` for a `HEAD` whose
`seq`, `last_id`, `batch`, or `segment` disagrees with the committed
events; an empty list is clean. Within a batch the checks run line count,
line IDs, payload hash, then links, and the first failure names the
finding.

**Why.** One record can carry several faults and `tm audit` should list
them all; a fixed order is what makes each tampering case report one
name rather than whichever check happened to run first. `HEAD`'s other
fields had no finding to land in.

## 2026-11-11 P2: manifest walk rules, exclude pattern grammar, and a directory version's `size`

**What.** Item 28 states what a manifest walk includes (regular files;
subdirectories walked; symbolic links, sockets, pipes, and devices are
not entries), the entry path form (relative, `/`-separated, NFC, UTF-8
or `E3003`), the exclude pattern grammar (trailing `/` names a directory
anywhere; no `/` matches the final component; `/` elsewhere matches the
whole relative path; `*`, `?`, `[...]`, and `\` as in a shell glob), and
that a directory version's `size` is the sum of its entries' sizes.

**Why.** The `manifest.ignore` default (`.snakemake/`, `*.swp`) implies
these rules without stating them, and two implementers would otherwise
produce two entry sets for one directory. Links are left out so a cycle
cannot occur and a manifest describes what the directory holds. The
manifest fingerprint itself is not decided here: see the P2 report's
collision on decision 10.

## 2026-11-11 P2: `hashing.trust_ctime` has git's meaning; the re-hash decision is stated

**What.** Item 30 defines a stat change as a difference in `size`,
`mtime`, `mtime_ns`, or `ino`, plus `ctime` and `ctime_ns` when
`hashing.trust_ctime` is true, and states the decision table: `Audit` is
always `HashNow`; a new entry, a stat change, or a racy mtime is
`HashNow`, except in a `Scan` for a file above
`hashing.inline_threshold`, which is `Unconfirmed`; else `Unchanged`.
Item 29 drops its clause about `trust_ctime` and points at item 30.

**Why.** Item 29's "when `hashing.trust_ctime` is false, every
stat-changed file is re-hashed" did not say what `true` skips. The
setting is named after git's `core.trustctime`, and the design cites
git's racy-clean rule as prior art, so it takes git's meaning: `false`
ignores ctime differences, for filesystems whose backup or migration
tools rewrite ctime. Item 31's "mtime-unchanged content change caught by
ctime" case holds under the default.

## 2026-11-11 P2: the racy marker's placement

**What.** Item 29 says the marker is an empty `.toulmin-marker-<random>`
file created and removed in a directory the caller names on the same
filesystem (the repository root for a disk scan, the output's directory
for the wrapper), compared with the file's mtime at the precision the
filesystem reports.

**Why.** "The marker file the snapshot writes to the same filesystem"
named no directory, and the library cannot know which filesystem a
caller's files are on without being told.

## 2026-11-11 P2: `gen-chain` regenerates the record cases with a small segment limit

**What.** Item 40's example takes `--events N --out DIR` (the flags
`bench-index.sh` already passes) and `--conformance DIR`, which rewrites
`conformance/record/` with a segment limit of a few kilobytes so sealed
and packed segments appear in fixtures of a few kilobytes. The writer's
default stays 64 MiB; nothing a reader does depends on the limit.

**Why.** A packed segment cannot otherwise exist in a fixture smaller
than 64 MiB, and a committed generator keeps the cases reproducible, which
P1's uncommitted generator did not.

## 2026-11-11 P2: `Record::append` takes the `Lock`, not yet an `OwnerCap`

**What.** Item 39 and rule 4 give the main-chain append an `&OwnerCap`
argument. `tm-owner-cap` is item 43, built in P3, so P2's
`Record::append(&Lock, &Batch)` takes the held lock and the framed batch
only. P3 adds the capability parameter when the crate exists.

**Why.** P2 builds exactly items 26 to 42; building item 43 early would
cross the phase line, and a placeholder type in `tm-record` would be a
second definition of the one type the design wants constructible only in
`tm-cli`. Nothing in gate A calls `append` before P7.

**Retired, 2026-11-12 (P3).** `tm-owner-cap` exists and
`Record::append(&OwnerCap, &Lock, &Batch)` takes the capability as item 39
and rule 4 say. The crate's tests and generator use the crate-private path
behind it (items 40 and 42, the P3 entry below).

## 2026-11-11 P2: the manifest fingerprint is not built (collision on decision 10)

**What.** `tm-fsfacts::manifest` builds entries, excludes, sizes, and
diffs, but has no `fingerprint()` and emits no 11.16 `manifest` object.
`Manifest::entries_json` is the input either rule would digest.

**Why.** Decision 10 (decisions-p1.md) and 11.16 define the manifest
fingerprint as `sha256:` of the canonical JSON of `entries`, and each
entry carries its `snapshot`. A directory whose files were only touched,
or copied with `cp -r`, would then get a new fingerprint and a new
version labeled `content_changed`, which contradicts 5.6's `metadata
only` ("snapshot changed, content did not") and `carried forward`, D22's
"identical content stops the spread", and would make `tm audit` report
`E3401` for every touched directory. Under the P2 rule for collisions
with settled decisions the code picks no side; the P2 report carries the
collision and the two candidate rules (digest `entries` as written, or
digest `[{path, fingerprint}]` and keep snapshots as stat facts).

## 2026-11-11 P2: two Record conditions without a catalog code

**What.** Opening a directory with no `record.json` reports `E2004`
("binding missing", the nearest record-resolution code, item 73). A
`record.json` whose `format` is above `RECORD_FORMAT` opens read-only and
every write returns `Error::NewerFormat`, a variant without a catalog
code.

**Why.** Section 9 and 11.12 give no code for either; NFR Rollout
describes the newer-format behaviour ("refuses writes and says which
binary version is needed") without a code. Adding codes is a catalog
change the design decides, so both are reported for a ruling rather than
invented here.

## 2026-11-12 P2: the manifest fingerprint digests paths and fingerprints only (ruling on decision 10)

**What.** The owner ruled on the collision logged on 2026-11-11: the
manifest `fingerprint` is `sha256:` of the canonical JSON of
`[{"path","fingerprint"}]` in 11.10 path order, and `entries` keep
`snapshot` as a stat fact outside the digest. 11.16, items 28 and 31, and
decision 10 of decisions-p1.md (dated note) now say so; `tm-fsfacts`
builds it, with the item 31 case that two manifests whose files differ
only in mtime and inode share a fingerprint.

**Why.** Digesting snapshots would label a touched or copied directory
`content_changed`, against 5.6's `metadata only` and `carried forward`
labels and D22.

## 2026-11-12 P2: `E2007` and `E2008` replace the `E2004` reuse and the codeless `NewerFormat` variant

**What.** Two record codes, gate A: `E2007` no `record.json` at the
record path, `E2008` record format newer than this binary (the record
opens read-only and every write is refused, naming the format needed).
Section 9 (`project.init` and `read_in` rows), 11.12, item 73, and NFR
Rollout carry them; `tm-formats`' catalog declares them; `Record::open`
and every write in `tm-record` report them in place of `E2004` and
`Error::NewerFormat`.

**Why.** The owner ruled on the two codeless conditions logged on
2026-11-11. The ruling asked for `E2006` and `E2007`, but `E2006` is
already "binding conflicts or config directory unwritable" (section 9,
catalog, errors.md), so the next free codes were taken with the owner's
agreement rather than renumbering a settled P1 code.

## 2026-11-12 P2: dev builds compile the bundled DuckDB without debuginfo

**What.** `Cargo.toml` sets `[profile.dev.package.libduckdb-sys] debug =
false`. The design (item 5, D24) fixes the release profile and the lint
levels; it says nothing about the dev profile, so this is a build-setting
addition, not a change to anything settled. The release build is
unaffected.

**Why.** With debuginfo on, the dev `libduckdb.a` is 2.9 GiB and the
`tm-duckdb` test binary 1 GiB. In the 4 GiB sandbox the link thrashed the
page cache for three hours and read 540 GB before it was stopped (P2,
2026-11-12). Nothing in the workspace debugs DuckDB's internals.

## 2026-11-12 P2 review B1: a crash between the seal and the `HEAD` rename is a torn tail

**What.** 3.1 and 11.21 step 0 now say: the open segment's length is that
of whichever form exists (a packed segment's uncompressed length
included); a plain segment numbered `HEAD.segment + 1` is uncommitted and
is removed at lock time as a torn tail, recorded as
`chain.torn_tail_truncated` with that segment number, offset 0, and its
length; a writer that finds `HEAD.segment` packed-only rolls to the next
segment without sealing again; `tm audit` reports the state as
`torn_tail_beyond_head`. A plain `HEAD.segment + 1` beside a plain
`HEAD.segment` stays `head_field_mismatch`, as the code already reported
it. `finish_lock`, the append fence, step 0, and `verify` follow;
`conformance/record/chains/crash_after_seal` and a `tests/lock.rs` case
cover it. The eight item 41 cases and the existing chain fixtures are
unchanged.

**Why.** The P2 review (B1): `seal` removes the plain file before the
batch's `HEAD` rename, so a crash in that window left `HEAD` pointing at
a packed segment whose plain length read as 0. Every later lock failed
with `E2103` and `tm audit` called the orphan a fork, against decision 1's
own reason for the torn-tail rule. The owner ruled for the minimal fix,
not a reorder of step 0.

## 2026-11-12 P2 review M1: a symbolic link to a regular file is a manifest entry

**What.** Item 28 and 11.16: a symbolic link whose target is a regular
file is an entry under the link's relative path with the target's
fingerprint and snapshot; a link to a directory is not walked; a dangling
link is not an entry. The entry shape is unchanged. Item 31 gains the case;
`tm-fsfacts::manifest` follows.

**Why.** The P2 review (M1): the P2 rule skipped every link, so a
directory of links had an empty entry list and the fingerprint of `[]`.
Nextflow's `publishDir` publishes outputs as symbolic links by default and
the design names Nextflow as an expected tool, so at gate C a published
results directory would version as empty and nothing downstream would
have lineage. `entries` are frozen in `file.version_added` bodies from P3
on, so the rule had to be settled now; the owner chose option (a).

## 2026-11-12 P2 review N1: a stale lock is broken by renaming it aside

**What.** 3.1: the taker renames the stale `main/lock` to `main/lock.stale`
before its `O_EXCL` create and removes the side file once its own lock
exists; `finish_lock`'s cleanup removes the lock path only when it is
still the taker's inode, as `release` already did.

**Why.** The P2 review (N1): read, compare, `remove_file` let two waiters
both pass the compare, and the loser's cleanup could remove the winner's
file. A rename is won by exactly one waiter.

## 2026-11-12 P2 review N2: 5.3 says "prevent, or record as a truncation"

**What.** The two writer rows of 5.3 read "Prevent, or record as a
truncation (the one-syscall-pair window named in 3.1)", and 3.1 names the
window between the step-3 lock re-read and the `HEAD` rename with its
three outcomes: committed under the taker's `HEAD`, truncated and
recorded, or a stale `HEAD` that `tm audit` reports.

**Why.** The P2 review (N2): "Prevent" overstated the mechanism by that
window. The third outcome is the builder's addition to the review's two:
a paused writer whose rename lands after the taker has written leaves
`HEAD` pointing into the taker's bytes, which audit reports as
`head_offset_mismatch` or `head_field_mismatch` and the next lock may
refuse with `E2103`. It is detectable, never silent, and needs a writer
paused for the takeover timeout inside one syscall pair. Closing it
(per-writer `HEAD.tmp` names, removed by the taker so the stale rename
fails) is a mechanism change the review did not ask for and is left for
the owner.

## 2026-11-12 P2 review N3: what `hashing.trust_ctime: false` gives up

**What.** Item 30, 11.19, and a 5.5 row say it: a same-size,
`mtime`-preserving rewrite on the same inode is `Unchanged` in `Scan` and
`Run`, so `tm status` and the wrapper reuse the recorded hash until the
next audit.

**Why.** The P2 review (N3): the cost of the opt-in was unstated and 5.5's
table of weaker options did not list it.

## 2026-11-12 P2 review N4: a directory exclude pattern is one component followed by `/`

**What.** Item 28 says so, that `Excludes` refuses anything else, and that
`settings.set` reports the refusal as `E7002`. The parser already behaved
this way.

**Why.** The P2 review (N4): the grammar did not define `a/b/`, which the
parser refused without the design saying so.

## 2026-11-12 P2 review N5: `HEAD.format` follows `record.json`'s `format`

**What.** 11.3: a record format change that alters `HEAD` bumps both, so
`HEAD.format` never exceeds `record.json`'s; a read-only open accepts a
higher `HEAD.format` whose seven known fields parse, ignoring other
members; a writable record with another `HEAD.format`, or a `HEAD.format`
above `record.json`'s, is `E2103`. `Head::read_with` and the Record's
read paths follow.

**Why.** The P2 review (N5): `Head::read` mapped any `format != 1` to
`E2103`, so a future record format that moved `HEAD.format` could not be
read at all, against 11.3 and NFR Rollout's "opens for reading".

## 2026-11-12 P2 review N6: CI regenerates the record cases and diffs them

**What.** Item 40 and the conformance job: `gen-chain --conformance` into
a temporary directory, empty directories dropped, `diff -r` against
`conformance/record/`, any difference fails.

**Why.** The P2 review (N6): the cases are only as frozen as the
generator; the diff makes every writer change that alters bytes a visible
review item, which is what the formats cases give P1.

## 2026-11-12 P2 re-audit N1b: the displaced holder is read from `lock.stale`

**What.** 3.1: the taker reads `main/lock.stale` before removing it; when
it parses as a holder, that holder is the one displaced, whichever waiter
won the rename. `finish_lock` does so and uses it when the acquiring
waiter did not rename anything itself.

**Why.** The re-audit (N1b): with two waiters, the one that renamed the
stale lock aside can lose the `O_EXCL` create to the other, which clears
nothing and queued nothing, so the epoch moved but no `lock.taken_over`
was recorded. The side file is exactly the broken lock's content, so
reading it completes the audit trail whichever waiter wins.

## 2026-11-12 P2 re-audit: a packed open segment longer than `HEAD.offset` is `head_offset_mismatch`

**What.** 3.1 says it in one clause; `verify` reports it so, as the lock's
`truncate_torn_tail` already refused it (`E2103 head_offset_mismatch`). No
new tamper case: item 41's set is fixed; a unit test in `verify.rs`
covers it.

**Why.** The re-audit: the two paths named the same state differently.
The writer never produces it (a seal happens only when the plain length
equals `HEAD.offset`), so it is reachable by tampering only, and nothing
truncates a packed segment.

## 2026-11-12 P3: tests and the generator append through the crate-private path

**What.** Items 40 and 42: `tm-record`'s lock cases live in
`src/lock_tests.rs` and the generator's logic in `src/gen_chain.rs`, both
appending through the crate-private function behind the public
`Record::append(&OwnerCap, &Lock, &Batch)`. The example and the CI NFS job
call them; the NFS job runs `cargo test -p tm-record --lib -- --ignored nfs`.

**Why.** Rule 4 and item 8: no crate other than `tm-cli` names
`OwnerCap::new_for_cli`, and `tm-cli` does not exist before P8, so no test
outside the crate can hold a capability. A test-only constructor would be
a second way to make the one value the design wants constructible in one
place; moving the tests inside the crate changes nothing the CI check
guards.

**Note, 2026-11-12.** `gen_chain` sits behind tm-record's `gen-chain` cargo feature, enabled by its own tests and example through a dev-dependency on itself, so the generator is not part of the API tm-core sees.

## 2026-11-12 P3: an input path's form (item 44)

**What.** Files accepts an input path that is repository-relative,
`/`-separated, NFC, non-empty, with no empty, `.`, or `..` component, and
refuses any other form as `E3001`; the Core checks that the path exists
inside the project.

**Why.** 6.1 makes the path the identity, so one spelling per file is
needed before anything is keyed on it, and section 9 lists `E3001` as the
code for a path outside the project.

## 2026-11-12 P3: when an input gets a new version (item 45)

**What.** A candidate equivalent to the latest version under any of the
three equivalences adds no version; one that differs under all three is
the next version with `content_label` `content_changed`. `carried_forward`
and `metadata_only` are run-output labels for gate C.

**Why.** Item 45's "new version if different content" said nothing about
the equal case; decision 9's review note (a touch is no version) and 5.6's
placement of the two other labels on output versions fix it.

## 2026-11-12 P3: the transition table (item 46), reading rules (item 47), cache path (item 48), image signature (item 49), fold updates (item 51)

**What.** Each item now states what its code does: the allowed and refused
transitions behind `E3201`; RFC 4180 reading, the empty-field token, row
numbering in `E3102`, the scale rule, and Parquet's Arrow path; the cache
file layout; the image signatures behind `E3301`; which rows each Files
event writes.

**Why.** None was stated, and each is a fact a second implementation or a
reviewer needs; none touches a frozen format.

## 2026-11-12 P3: `samples.tsv` is keyed by `(condition, batch)`; `expected.json` is a stub (item 82a)

**What.** Claim 10's composite-key `cells` citation names `samples.tsv`,
whose key is `(condition, batch)`; no fourth table. `expected.json` holds
`{"claims":{"<n>":{"verdict","flags"}}}` with `null` for every claim until
P8; `fixtures/README.md` carries each claim's intended answer in prose.

**Why.** The readiness report (impl-M7) found claim 10 impossible on
single-key tables; six samples in two conditions and three batches give a
natural composite key without a new table. Verdicts are P8 scenario
outcomes, and freezing them before the Checker exists would freeze a
guess.

## 2026-11-12 P3: NaN and infinity tokens (item 47), checksum file rules (item 50), `args.txt` form (item 82a)

**What.** Item 47 names the tokens a `float64` column reads as NaN and
infinity and says they are `E3102` elsewhere unless listed as missing.
Item 50 states which lines a checksum file may hold, that it mixes no
algorithms, and what a mismatch is. Item 82a says `args.txt` holds one
argument per line, unquoted.

**Why.** Each was needed to write the code or the fixture and was
unstated; the readiness report (impl-M7) had asked for the `args.txt`
format.

## 2026-11-12 P3: `flate2` and `md-5` join item 1's dependency list

**What.** Item 1 names `flate2` (default backend) for inflating `.gz` and
`.bgz` files and `md-5` for comparing provider-supplied checksum lists;
every Toulmin fingerprint stays sha256. Both were already in `Cargo.lock`
(as libduckdb-sys's build dependency and lopdf's dependency).

**Why.** The owner ruled on the two P3 collisions: D22's
decompressed-content equivalence and item 50's MD5 lists cannot be built
without them.

## 2026-11-12 P3: `E3006` checksum list unreadable, `E3302` not a PDF page tree

**What.** Section 9 (`file.register`, `claim.add`), 11.12, the catalog,
and docs/errors.md name the two conditions P3 had reported as codeless;
`tm-files` reports them under these codes.

**Why.** The owner ruled; each code is the next free one in the block its
operation already uses (`E30xx` for `file.register`, `E33xx` for the
citation-type checks of item 49).

## 2026-11-12 P3: a candidate's decompressed fingerprint, and where it lives

**What.** Item 45: a `.gz` or `.bgz` candidate carries the `sha256:` of
its decompressed bytes; Files compares it with the latest version's; the
event body does not carry it, so the Core keeps the latest version's in
the 11.17 stat cache row, which gains `decompressed_fingerprint`.

**Why.** The equivalence compares two files of which the earlier one may
no longer be on disk, so its decompressed digest must be kept somewhere;
the stat cache is node-local, which is the degradation D22 accepts for a
staleness cutoff (on another node the candidate is simply a new version).

## 2026-11-12 P3: the P1 manifest cases change (the 2026-11-11 ruling on decision 10)

**What.** `tm-formats`' envelope check computes the manifest fingerprint
as 11.16 says since the 2026-11-11 ruling: `sha256:` of
`[{"path","fingerprint"}]` in 11.10 order. The two P1 cases
`file.version_added.manifest.valid.json` and
`file.version_added.manifest_unsorted.invalid.json` are regenerated with
that fingerprint, which changes a frozen P1 line and its ID.

**Why.** The owner ruled on the P3 collision: the P1 case froze the rule
decision 10 had before the owner's 2026-11-11 ruling amended it, and a
directory version from `tm-fsfacts` could not validate while both stood.

## 2026-11-12 P3 review B1: every byte-different candidate is a new version; the label carries the equivalence

**What.** Item 45: a candidate with the latest version's fingerprint adds
no version; one with another fingerprint is version `n + 1`,
`content_changed` when it differs under all three equivalences, else
`metadata_only`. 5.6's `metadata only` row is on any version with the
reason "snapshot or bytes changed, content did not"; section 8 rule 2
counts a `metadata_only` or `carried_forward` version as the version it
equals. `Version::next` takes the `Equivalence` and sets the label; the
equivalent short-circuit stays only for same bytes. This replaces the
P3 entry "when an input gets a new version".

**Why.** The P3 review (B1): under the earlier rule a re-sorted table or
a recompressed `.gz` left the latest version's fingerprint one the disk
no longer matched, so 7.3 flagged every citing claim `evidence moved`,
`tm audit` reported `E3401` on an unchanged project, and a later keep
failed `E3203`. Run outputs already work the other way (a carried-forward
rerun is a version with a label), and the label, not the absence of a
version, is what stops the spread (D22).

## 2026-11-12 P3 review M1: `file.version_added` `tv` 2 carries the decompressed fingerprint

**What.** 11.16 gains the `tv` 2 row: `tv` 1's keys plus
`decompressed_fingerprint`, an ID for a `.gz` or `.bgz` version and
`null` otherwise. 11.17's `file_versions` gains the column and
`stat_cache` loses it; 11.5's receipt gains `decompressed` beside
`hashes`, computed by the wrapper (gate C). `tm-formats` validates both
versions; Files writes `tv` 2; the fold fills the column; two envelope
cases for `tv` 2 are added (no P1 case changes). This replaces the P3
entry that placed the digest in the stat cache.

**Why.** The P3 review (M1): a node-local cache cannot label a version
on a second login node, so the third equivalence would have held on one
node and not another, against D22 and G7. The body is on every node; the
`tv` machinery of 11.11 and 11.16 exists for exactly this change.

## 2026-11-12 P3 review nits N1 to N7

**What.** Item 46: `hash` is a transition (registered, no version, or
`--again`; `E3005` otherwise) and the two refusals the code makes are
stated. Item 82a: P8 fills `expected.json` from the README's answers
before the scenario tests run. Item 47 and 11.6, 11.7: `table.spec`
records the larger of the draft's scale and the largest seen; Parquet
decimals are read at their declared scale as written; a key cell that is
`missing`, `nan`, or `inf` is `E3102`. The hashing budget row notes the
two passes a compressed entry costs.

**Why.** Each was a gap the review named. On the scale rule the builder
chose the larger of draft and observed: an owner can then reserve room
for a later version without changing the spec fingerprint every claim's
`versions.parse_specs` records, and `E3102` still guards beyond the
reserved scale; the cost is that a reserved scale wider than the data
widens the DuckDB `DECIMAL(38, s)` column, which changes no value.


## 2026-11-16 P4: the checker.md sign-off applied to the design (rulings 1 to 34)

**What.** `docs/decisions/checker-spec-review.md`'s 34 rulings land in
the design in one commit: 11.6, 11.7, 11.8, 11.9, 11.12, 11.18.1 to
11.18.4, 11.20, section 9's read-interface row, section 10's
`claims.evidence` row, and items 47, 55, and 92. The four contradictions
(rows 5, 16, 20, 23) lose their losing sentence: "Parsed values keep the
scale as written", "Decimal overflow beyond 34 digits gives verdict
`error`", "`tol` is `{"abs":"0","rel":"0"}` by default", and "the row's
rank in the final table". Row 12's sentence is copied from item 47 into
11.7 verbatim; item 92 carries rows 1, 2, 3, and 22 verbatim.
`docs/spec/checker.md` and `docs/spec/formats.md` are regenerated in the
same commit so `spec-drift.sh` stays green.

Ruling 32's rule as the owner gave it at sign-off: the exponent part is
`[eE][+-]?DIGIT+` after an `INT` or `DEC`; a number with an exponent is
always a `dec`; its scale is the number of digits after the point once
written positionally, minimum 0 (`1e3` is `1000`, scale 0; `1.50e-2` is
`0.0150`, scale 4); unary minus stays an operator and the minus inside an
exponent belongs to the literal. In a CSV `dec` column the same
conversion runs before 11.7's column-scale rule (row 5).

Three placements the table left to the editor:
- Ruling 34's "tm-checker item that defines the result type" is item 55
  (`run.rs`), not item 58 (`verdict.rs`): item 58's `Verdict` is the
  `claim.checked` body, and putting per-step tables there would change
  11.16 and every stored event; item 55 already owns per-step outputs.
- Rulings 33 and 34 name "section 9's `claims.evidence` row". Section 9
  has only the read-interface row that mentions `claims.evidence`;
  section 10 holds the query's row. Both are edited. The query's
  `truncated` field and "with neighbors" are replaced by each step's true
  row count, since ruling 33 moves highlighting from cited rows to the
  final step.
- Item 47's "the token must read as the column's type in its 11.6 `v`
  form" would have contradicted ruling 32 for `dec` cells; it gains the
  exponent exception, and its largest-fraction rule counts digits in
  positional form.

**Why.** The owner signed all 31 case-writer rulings and added 32 to 34
on 2026-11-16 (`docs/decisions/checker-spec-review.md`).

## 2026-11-16 P4: the expression lexer reads exponent literals; a P1 case changes (ruling 32)

**What.** `tm-formats`' lexer accepts `EXPNUM` per 11.18.1: an `INT` or
`DEC` followed by `[eE][+-]?DIGIT+` is one `dec` literal, kept as written
for `{expr}`. The P1 case `conformance/formats/expr/err_exponent.json`
(`a > 1e5`, `E6006`) is regenerated as a valid case and renamed
`literal_exponent.json` (render `a > 1e5`, type `bool`);
`literal_exponent_unary_minus.json` is added (`a * -1.50e-2`, type `dec`:
unary minus on a literal whose exponent carries its own minus).
`typed_values/dec_exponent.json` is unchanged: a typed value's `v` stays
positional.

**Why.** Ruling 32 of `docs/decisions/checker-spec-review.md` (owner,
2026-11-16) makes exponent literals valid and names this case as one to
regenerate. A frozen P1 case changes only because the design it froze
changed (c1312c9).

## 2026-11-16 P4: tm-files reads exponent cells in dec columns (ruling 32)

**What.** Before this change a `dec` cell written with an exponent
(`3.2e-15`) was `E3102` ("is not dec"); a `float64` cell already read
exponents through Rust's `f64` parser, as item 47 states. Now a `dec`
cell may carry `[eE][+-]?DIGIT+` after its `dec` `v` form; it is
converted exactly to positional form (`tm_formats::typed_value::
parse_dec_written`) before the column-scale rule, both when `table.spec`
measures the largest scale and when a version is parsed. An `int` cell
with an exponent stays `E3102`. The converter refuses an exponent whose
positional form needs more than 38 digits before or after the point,
which `DECIMAL(38, s)` could not hold anyway (`E3102`, 11.6), so a cell
like `1e999999` cannot make the reader allocate a million-digit string.
A fixture-level test reads `3.2e-15` in a `dec` column and `1.5E+300` in
a `float64` column.

**Why.** Ruling 32 and 11.7 as amended in c1312c9.

## 2026-11-17 P4: owner rulings 35 to 40 applied to the design

**What.** 11.6 and 11.18.2 (Precision, Domain) fix the decimal context in
both implementations: precision 34, `Emax` 999999, `Emin` -999999,
half-even; Overflow past `Emax` is `E5002`; underflow is subnormal, then
zero, and not an error (35; "the context's `Emax`" is replaced by the
numbers). 11.18.1 and 11.6: a numeric literal whose adjusted exponent is
outside that range is `E6004` at validation, at its `where` or `expr`
member (36). Item 92: on error `steps`, `columns`, `final_rows`,
`final_rows_hash`, and `key_map_hash` are each null (37). 11.20, section
10's `claims.evidence`, and item 55: steps begin with step 0, the cited
input table; the final step's rows all come from the key map; the rows
and column the assertion names carry the emphasis; a capped final step
adds every assertion-named row beyond the cap with its position (38).
11.7 and item 47: a `dec` cell is `E3102` only when writing it at the
column's scale would change its value, replacing the sentence ruling 5
added (39). Ruling 40 accepts the earlier placements and needs no text.
`docs/design/runbook-to-p1.md` section 6 gains the P8 row on `dec`
versus `float64` columns. `docs/spec/` is regenerated in this commit.

Two readings the rulings left to the editor: ruling 36 says "a numeric
literal", so the range check covers `INT` and `DEC` literals without an
exponent as well (a literal of a million digits is refused like
`1e1000000`); and ruling 38 does not withdraw ruling 33's `cells`
citation columns, so they stay in the emphasized-column list beside the
assertion's column.

**Why.** Owner rulings 35 to 40 of
`docs/decisions/checker-spec-review.md`, 2026-11-17.

## 2026-11-17 P4: tm-files accepts a dec cell whose extra digits are zeros (ruling 39)

**What.** A parsed `dec` cell is compared with itself written at the
column's scale; it is `E3102` only when the two values differ, and it is
stored at the column's scale (ruling 5). A scale-3 column now accepts
`0.0010` and `1.0e-3` as `0.001` and still refuses `0.0011`. Before,
any fraction longer than the scale was `E3102`. `table.spec`'s scale
measurement (the largest fraction length seen) is unchanged.

**Why.** Ruling 39 and 11.7 as amended in 1b565f5.

## 2026-11-17 P4: an expression literal outside the decimal context is E6004; two formats cases added (ruling 36)

**What.** `tm-formats`' expression validation (`Expr::type_of`) refuses a
numeric literal whose adjusted exponent is above `Emax` 999999 or below
`Emin` -999999 with `E6004` at the expression's pointer (the `where` or
`expr` member). The adjusted exponent is computed from the written text
(`expr::adjusted_exponent`, as Python's `Decimal.adjusted`), so
`1e1000000` is never built. The check covers every numeric literal, as
the ruling says, not only those with an exponent. Two invalid cases are
added under `conformance/formats/expr/`: `literal_exponent_overflow`
(`a > 1e1000000`) and `literal_exponent_underflow` (`a > 1e-1000000`),
each `E6004`.

**Why.** Ruling 36 of `docs/decisions/checker-spec-review.md` (owner,
2026-11-17) and 11.18.1 as amended in 1b565f5; it is the reason
`conformance/formats/` changes in this commit.

## 2026-11-17 P4: owner rulings 41 to 47 applied to the design

**What.** 11.18.2 `select` keeps the table's column order and never
reorders; 11.18.4's `{cols}` is the op's list as written, for `select`
without the implicit key columns (41). 11.12 and 11.18.2: every
evaluation error, `E5002` included, points at the member holding the
expression or aggregate that raised it (`expr`, `where`, or the
aggregate entry), no finer, generalizing ruling 27 (42). 11.7 and item
47: at `table.spec` a cell's shown scale counts trailing zeros in
positional form, and the column's scale is the largest shown (43). 11.6:
the exact product has the sum of the scales and GDA then rounds past 34
significant digits, in one sentence (44). 11.18.1: an exponent literal
is positional before any arithmetic, and the reference implementation
quantizes it (45). 11.7 and item 47: in a `str` column `nan` is the
string `"nan"`; the token rule covers `int`, `dec`, `bool`, `date`, and
`datetime` (`E3102` unless missing) and `float64` (a value) (46). 11.6:
"These four are the only places last-digit differences are tolerated" is
removed; the `log` family row's six functions stand (47). `docs/spec/`
is regenerated in this commit.

**Why.** Owner rulings 41 to 47 of
`docs/decisions/checker-spec-review.md`, 2026-11-17.

## 2026-11-17 P4: tm-files reads nan and inf tokens in a str column as text (ruling 46)

**What.** A `str` cell reading `nan` (or `inf`, `-Inf`, and the rest of
item 47's tokens) was `E3102` ("declare float64 or list it under
missing"); it is now the string as written. `int`, `dec`, `bool`,
`date`, and `datetime` columns still refuse such a token unless it is in
the `missing` list, and `float64` columns still read it as a value. The
shown-scale rule of ruling 43 needed no change: `table.spec` already
measured the positional fraction with trailing zeros (a first version
holding `0.0010` gave scale 4).

**Why.** Ruling 46 and 11.7 as amended in 1f033e1.

## 2026-11-17 P4: an exponent literal gives the evaluator a positional dec (ruling 45)

**What.** Before this change no code turned an expression literal into a
value: `Lit::Dec` held only the text as written (for `{expr}`), and the
evaluator is P4's `tm-checker`, not yet written. `Lit::value` now gives
each literal's typed value: an `INT` its digits, a `DEC` its fraction
digits as scale, and a literal with an exponent converted to positional
notation first, scale the digits after the point once positional,
minimum 0 (`1e3` is `1000`, scale 0; `1.5e-2` is `0.015`, scale 3;
`1.5 * 1e3` is `1500.0`). `tm-checker`'s `eval.rs` takes literal values
from it.

**Why.** Ruling 45 and 11.18.1 as amended in 1f033e1.

## 2026-11-17 P4: tm-checker hands DuckDB order keys, not decimal columns, and keeps the typed values in Rust

**Moved into the design, 2026-11-17.** No longer a deviation: the owner
ruled the encoding a design decision, now stated in 11.18.2's Where row
(with the property the Checker's correctness rests on and what the stored
`sql` records) and in item 53. Kept below as the record of why.

**What.** Item 53 lists `isnan` guards among the translator's features, and
11.6 maps a parsed `dec` column to `DECIMAL(38, s)`. The Checker does not
pass decimals to `DuckDB` at all. For each relational step it registers the
current table with a row number and one column per table column: `str` as
itself, `bool` as `BOOLEAN`, and every other value as an order key, a text
whose binary order is the 11.18.2 order and whose equality is value
equality (`int` `2` and `dec` `2.0` share a key); `missing`, `nan`, and
`inf` are SQL `NULL`. `DuckDB` sorts, ranks, groups, takes, and joins on
those keys and returns row numbers, ranks, and group results; the output
table is assembled in Rust from the input rows, so every typed value,
scale included, comes out as it went in. There are no `isnan` guards
because a non-finite value never reaches `DuckDB` as a number.

**Why.** A derived `dec` column holds values of different scales on
different rows (`10 / 4` is `2.5` and `4 / 4` is `1`, 11.6; the cases
`derive_div_exact` and `derive_div_rounds`), a 34-digit quotient next to a
large value needs more than 38 digits at one common scale, and an `int` is
of arbitrary size. No one `DuckDB` decimal type holds such a column, and
`DOUBLE` would break ties and equality. The keys keep `DuckDB` doing the
relational work exactly, with the explicit ordering clauses item 53 asks
for.

## 2026-11-17 P4: tm-checker stores one statement per relational step, not one CTE chain

**Moved into the design, 2026-11-17.** No longer a deviation: 11.18.2's
Where row and item 53 now say one statement per relational step and what
the stored `sql` records. Kept below as the record of why.

**What.** Item 53 says "one CTE per step". The stored `sql` is the list of
statements that ran, in order: step 0 (the start table in key order), then
one `SELECT` per relational op over the table registered for its input
step, each headed by a comment that names the encoded columns. A `filter`
or `derive` step appears as a comment line naming the table it produced,
which the next statement reads (11.18.2 Where: "names the derived columns
as inputs").

**Why.** `filter` and `derive` run in Rust between relational steps, so a
single CTE chain could not be the SQL that ran, and the claim page needs
every step's own table and count (11.20). Storing what ran keeps `sql`
honest and makes each step reproducible on its own input.

## 2026-11-17 P4: tm-checker computes the group aggregate sum in Rust

**Moved into the design, 2026-11-17.** No longer a deviation: 11.18.2's
`group` row and item 53 now say `sum` is computed in Rust from the members
`DuckDB` lists. Kept below as the record of why.

**What.** 11.18.2 runs `group` in `DuckDB`. The grouping, the group order,
`count`, `min`, `max`, `mean`, `median`, `member_count`, and
`member_keys_hash` are computed by the group statement; `sum` is computed
in Rust from the members `DuckDB` lists, in the 11.6 context (the design
edit of the same date in 11.18.2's `group` row states the rule). The
statement carries `NULL AS a<j>` in its place.

**Why.** `DuckDB` can only add the values as decimals of one scale with at
most 38 digits, which a derived column or a large `int` exceeds, and its
result would not round at 34 digits as the reference checker's Python
`decimal` does.

## 2026-11-17 P4: tm-checker takes tm-files only as a dev-dependency

**What.** The conformance test, the snapshot test, `examples/refcheck.rs`,
and the `csv_parse` fuzz target read case CSVs through
`tm_files::parse::parse`; the library itself depends on `tm-formats` and
`tm-duckdb` only.

**Why.** 4.2 rule 1: libraries never call each other; the Core hands the
Checker parsed Arrow tables. Reading the cases through Files' own parser
keeps the tests on the path real checks take.

The tm-files dev-dependency entry above stays a deviation note: the design
says nothing about a library's dev-dependencies, so there is no design text
to change (4.2 rule 1 governs only what a library calls at run time).

## 2026-11-17 P4: claim.checked hashes and key_map are nullable on an error verdict (tv 1 kept)

**What.** 11.16's `claim.checked` row now lets `final_rows_hash`,
`key_map_hash`, and `key_map` be `null`, which the Checker writes when its
verdict is `error` (it stopped before a final table existed). Before, the
row gave the two hashes only the ID form and `key_map` only the list form,
so no valid body could record an error verdict. The body check accepts
`null` for the three whatever the outcome. `tv` stays 1.

**Why tv 1 stays.** No `claim.checked` line exists in any record yet (the
Claims library that writes it is P6), and the change only loosens the
form: every line valid before is valid after, so every frozen valid case
under `conformance/formats/` keeps its validity and its ID. A `tv` bump is
for a change a reader of old lines must tell apart, which a loosening is
not.

## 2026-11-17 P4: assertion.observed's form is written into 11.16 but not checked

**Superseded, 2026-11-17,** by the P4 review entry on M1 and M2 below:
`observed` is now checked and the P1 cases are regenerated.

**What.** 11.16 now gives the per-kind form the Checker writes for
`claim.checked.assertion.observed` (`{"cell"}`, `{"position"}`,
`{"count"}`, `{"left","right"}`, `{"present"}`). The body check still
accepts any JSON there.

**Why.** The frozen P1 case
`conformance/formats/envelope/claim.checked.valid.json` carries
`"observed":{"t":"dec","v":"0.00310"}`, a bare typed value, which is not
the form. Tightening the check would turn a frozen valid case invalid, so
11.16 says the check stays open and why.

## 2026-11-17 cargo-deny ignores RUSTSEC-2026-0543 (chrono unmaintained)

**What.** `deny.toml` `[advisories] ignore` lists RUSTSEC-2026-0543 by ID,
with its reason. Every other advisory still fails the check. Owner's
decision, 2026-11-17.

**Why.** The advisory, published after the last green run, marks every
chrono version unmaintained with no safe upgrade, so `cargo deny check`
failed on main as well as on p4-checker. chrono 0.4.45 is reached only
through arrow 60.1, which item 1 pins exactly; no Toulmin crate depends on
it directly. D14's check stays on everything else. Revisit at the next
arrow upgrade: drop the entry once arrow no longer pulls chrono in.

## 2026-11-17 P4 review M1 and M2: the P1 claim.checked cases change

**What.** 11.16 gives `assertion.expected` a `null` for `compare_rows` and
`exists` (M1), and `assertion.observed` one of five forms (M2), which
`tm-formats` now checks (`Form::Null(&Form::Expected)`, `Form::Observed`).
The two P1 cases are regenerated with
`"observed":{"cell":{"t":"dec","v":"0.00310"}}`, which changes a frozen P1
line and its ID:

- `envelope/claim.checked.valid.json`:
  `sha256:712f5ffbdad786c68505d08e4ec8e5ed855fb4b7b044845265d4a02372d8fa3d`
  becomes
  `sha256:b15c1792f9af415b1b0397075b8d61d922fed3f8e6766b6c058bd3402518564b`;
- `envelope/claim.checked.invalid.json` (no `expect.id`; its line's ID)
  `sha256:ccaccdb4d479d467f539428069e9400a3825c0044b0486790381c41956a6677a`
  becomes
  `sha256:208e229cf40ef65efaa37f782218b58da33ba091d73da01231dfc5bd7c7149a4`,
  so that its one fault is still `/body/versions/build`.

Two cases are added: `claim.checked.bare_observed.invalid.json`, whose
line is the old valid line byte for byte (ID `sha256:712f5ffb...`), now
`E1002` at `/body/assertion/observed`; and
`claim.checked.compare_rows.valid.json`, with `expected` null and
`observed` `{"left","right"}`. All four lines were written with the Python
reference's `line_of`.

**Why.** The P4 review's M1 and M2, adopted by the owner: the Checker
writes `expected` null for two of the five kinds, which the old form
refused, and an open `observed` could not be tightened at `tv` 1 once a
record exists (P7). The P1 valid case was the only `observed` in the
repository not in the per-kind form. Ruling-driven regeneration, as for
the P3 manifest cases (2026-11-12).

## 2026-11-17 P4 review N1: gap-filling decisions are logged in the code commit

The review's N1: two decisions in 3accbb9 and b617d20 (with `steps` null,
step 0 is the cited rows; emphasized columns are limited to those the
final table has) filled design gaps in code with no `docs/decisions.md`
entry until 5ce3cfc. From now on a decision that fills a gap during
coding gets its entry in the same commit as the code.

## 2026-11-17 P4: the checker conformance harness reports a table tm-files refuses as the case's error verdict

**What.** `tests/common/case.rs` (shared by the conformance test, the
snapshot test, and `examples/refcheck.rs`) parses each case table through
`tm_files::parse::parse`. When that returns a catalog error, the case's
observed result is now verdict `error` with that code and field, every
row-level field null (item 92's error form), and the Checker does not run;
the snapshot records `-- no SQL: a table did not parse (<code>); the
Checker did not run`. Before, any parse failure was a harness error, so a
case expecting a cell `E3102` could not pass. A non-catalog failure (I/O,
Arrow) is still a harness error.

**Why.** The case writer's `float64_overflow_cell` (ruling 53) expects
verdict `error` with `E3102` and field null (ruling 54), and item 92's case
format has the case directory hold the raw table, so the harness stands in
for the parse step the Core runs before the Checker. tm-files already gives
the cell `E3102` field null, so nothing in tm-files changed for ruling 54.

## 2026-11-18 P4 close: observed.p1.json removed

**What.** The 28 `observed.p1.json` files under `conformance/checker/assertions/eval/` are deleted.

**Why.** They held the P1 Rust author's answers, kept so the P4 independent case writer could not mistake them for the spec-derived answers. That session wrote `expected.json` beside each from `checker.md` alone, and all 28 pairs agreed (P4 builder's rule 3d diff, confirmed by the P4 review). The agreement is recorded; the files are now a second answer per case and a trap for P5.

## 2026-11-18 P5: the case generator's buckets, seeding, and `gen.json` (item 89)

**What.** Item 89 now fixes what the design left open for
`examples/gencases.rs`: its invocation (`--out DIR --n N [--seed SEED]
[--start I]`); sixteen named coverage buckets assigned round-robin by case
index, so N = 10,000 gives 625 cases per bucket; a per-case SplitMix64
stream seeded from `(SEED, index)`, so a case does not depend on N and one
case can be regenerated alone; a `gen.json` file in each case directory
holding `{"seed","index","bucket"}`; how values are drawn (small domains
for ties, every spec type, NFC and NFD spellings, backticked names,
exponent cells, NaN and Inf tokens under both settings); three buckets
that produce errors on purpose (`E6004`, `E3102`, `E5002`); and a redraw
loop against `tm-formats`' validation for every other bucket, so nearly
every case runs.

**Why.** The design said what the generator must cover and nothing about
how, and the P5 brief's design-first rule makes each of those choices a
design edit before code. Round-robin buckets make the count per bucket a
property of N alone, which the P5 report can state. The per-case seed
makes a differing case reproducible from its `gen.json` without rerunning
the whole suite. Validation-with-redraw keeps the suite about semantics
rather than about validation refusals, which the conformance suites
already cover; the three error buckets stay because rulings 36, 53, and
16 make those errors Checker behaviour the two implementations must share.
No `rand` dependency: SplitMix64 is a dozen lines, and D24 fixes the
dependency list.

Seventeen buckets since 2026-11-20 (`malformed` added), so N = 10,000
gives 588 or 589 cases per bucket.

## 2026-11-18 P5: both refcheck implementations print to standard output (item 59)

**What.** Item 59 said the example binary "writes `observed.json`" beside
the case; the P4 binary did that and printed nothing. Item 59 and item 89
now state one contract for both implementations: one case directory as the
only argument, the item 92 `expected.json` object on standard output, exit
0 whatever the verdict, non-zero with a message on standard error only when
the case cannot be run at all. `examples/refcheck.rs` is changed to match.

**Why.** The Python side was given `python3 refcheck.py CASE_DIR` with the
object on standard output, and a differential script that reads one side
from a file and the other from a pipe is two code paths for one
comparison. Writing into the case directory also puts a file item 92 does
not name next to the inputs the other implementation is about to read.

## 2026-11-18 P5: the differential script's seed, retention path, and runner classes (item 89, Verification Plan)

**What.** `scripts/differential.sh N [SEED]` takes its seed from the
command line, defaulting to the current Unix time, and prints it first;
differing cases are kept under `target/differential/<SEED>/<case>/` with
both outputs and both standard errors; the CI job passes the workflow
run's id as the seed and uploads that directory as an artifact. The two
runner classes are `ubuntu-24.04` (x64) and `ubuntu-24.04-arm` (arm64).

**Why.** 11.6 asks for "the same cases on two CPU generations"; one seed
shared by both matrix legs is what makes them the same cases, and the run
id is the one value both legs have and a reader can find later. A fresh
seed per run explores more of the space; any difference is a defect and
its case is kept, so the suite is no less reproducible for it. The
retention path is under `target/` because it is build output in the
git-ignored place for build output, and it is named by seed so two runs
do not overwrite each other. **Deviation:** GitHub-hosted runners do not
let a workflow choose an x64 CPU generation (the x64 pool is one class
whatever the image), so the second class is arm64 rather than an older
x64 generation. It still meets the purpose, which is to run DuckDB's
runtime-selected code paths on two different CPUs, and it is the only
second CPU GitHub offers for Linux. The design text names both classes and
says why.

## 2026-11-20 P5: rulings D3, D4, D5 and two clarifications edit 11.6, 11.9, 11.18.2, 11.18.3, and item 92

**What.** After the first two 10,000-case differential runs
(`docs/decisions/checker-diffs.md`, entries D1 to D5), the owner ruled and
the design changed first: 11.9 and the 11.18.3 `compare_rows` row make the
operator and `tol` check static against the left column's type (D3); 11.6
says a subnormal double is a value and is never flushed to zero and that
an integral double is written `7`, not `7.0` (D4, D2); the 11.18.2 Where
and `group` rows move `median` from DuckDB to Rust over the member doubles,
with the formula stated (D4); item 92 says every table file is
`tables/<name>.csv` whatever its format (D1) and that a harness parses
every table before validating the steps and the assertion (D5). The
Python reference checker changed twice under ruling-specified exceptions
to its no-edit rule: the `7.0` form (D2) and the parse-first order (D5).

**Why.** D3: whether a claim is well-formed cannot depend on which rows a
version of the data contains, and the M5 ruling already made the check
static for `value`. D4: DuckDB's `median` interpolates between the two
middle doubles in a way that loses a subnormal result (`5e-324` twice gives
`0`, `1e-310` twice loses low bits), while `avg` over the same members and
`median` over an odd count are right, so the loss is inside the
interpolation and the member rows DuckDB already lists for `sum` are the
clean source; a 324-digit positional `dec` is accepted because the
no-exponent rule stands for every value (changing it would change every
hash) and the static view may display it in scientific notation (ruling
32). D5: the product parses a table at `table.spec`, before any claim
exists, so a claim is never validated against a table that did not parse.

## 2026-11-20 P5: the reference checker's README readings become design rules

**What.** `reference/checker/README.md` lists 22 readings the Python
session took where `checker.md` was silent. Readings 11 and 15 are the D5
and D3 rulings above. Of the other 20, the ones both implementations
already follow are now one sentence each in the section they concern:
reading 4's agreeing half and 19 in 11.8; 9, 12, and 21's header and
datetime parts in 11.7; 16's `/op` half and 17's codes in 11.9; 5, 7, 8,
and 13 in the 11.18.2 Types, `group`, Domain, and Missing rows; 14 in
11.18.4; 22 in item 92, inline, replacing the pointer to
`crates/tm-formats/README.md`. The readings the two implementations do
not share went to `docs/decisions/checker-diffs.md` as entries D6 to D17
instead of into the design: 1, 2, 3, 4's other half, 6, 10, 16's pointer,
17's phase, 18, 21's pointer, and 20 (moot once D16 is ruled). Reading
21's blank-line rule is in neither, since what Rust does with a blank
line in a CSV was not established.

**Why.** A fourth implementer should not rediscover a reading that both
implementations already share, and the design is where it is found. A
reading only one side follows is not yet a rule: writing it into the
design would put one implementation out of conformance before the owner
chose a side, which the P5 brief ("fix nothing until the owner rules")
forbids, so each is an entry with a proposed sentence. The source is the
README's list, kept there so the code and its assumptions stay together;
the README itself was not edited beyond reading 11, which the D5 ruling
changed.

## 2026-11-20 P5: rulings D6 to D18 on the latent differences

**What.** The owner ruled on the twelve latent differences the README readings exposed (`docs/decisions/checker-diffs.md` D6 to D17) and one more found while ruling (D18, blank lines). The design changed first: 11.7 (no trimming in any column type; blank lines skipped; `E3103` at `/columns/<i>/name`), 11.8 (the version handle form; a `tables` entry with no spec; repeated names in a column list; a `v` that is not a positive integer and an empty `as` as `E6004`; the finer `E6002` pointers for `group` and `join`; the within-op check order and `as` before `expr`), 11.9 (`/op` before `/tol`; `/expected/1` for `between` bounds; `list`, `nan`, and `inf` in `row` refused at the shape check), the 11.18.2 Precision row (unary minus and `abs` apply the context), and item 92 (the `observed.p1.json` mention, removed on 2026-11-18, is gone). Item 89 gains a generator bucket that draws malformed ops. Rust changes for D6, D8, D9, D11, D13, D14, and D17's order; Python for D7, D10, D12, D15, D16, and D17's codes, under the same ruling-specified exception as D2 and D5.

**Why.** Each is a place the specification was silent and the two implementations chose differently; none showed in 30,000 generated cases because the generator does not draw the inputs. A fourth implementer should find each decided, and the differential should be able to reach them, which the new bucket gives it.


## 2026-11-20 P5: ruling D19, arithmetic runs in the expression's static type

**What.** The CI differential (workflow run 44803194352, seed 44803194352) found one differing case, `c02857-derive`, with the same hashes on the x64 and the arm64 runner: a `derive` whose expression multiplies `coalesce` over an `int` and a `dec` column, where Rust rounded the product at 34 significant digits and the Python reference multiplied two integral run-time values as `int`, exactly. The owner ruled Rust right (`docs/decisions/checker-diffs.md` D19) and the design changed first: the 11.18.2 Precision row says arithmetic is performed in the expression's static type, so a `dec`-typed operand is a `dec` at run time whatever branch `coalesce` took, and only an expression whose static type is `int` is exact and unbounded. The Python reference checker changed under a ruling-specified exception to its no-edit rule, as for D2 and D5: `exprs.bind` marks every `coalesce` whose static type is `dec`, and the value it chooses is a `Decimal` in the context from then on; `ops.py` binds a `filter` or `derive` expression once per step before evaluating it. The conformance case `derive_coalesce_static_dec` holds an 18-digit `int` cell squared through `coalesce`. Its `expected.json` was written by this session through `conformance/checker/tools/write_cases.py`, not by the independent case writer item 87 names; its rows are hand-derived in `conformance/checker/cases/NOTES.md` from the Precision row, and the file was then checked equal to both implementations, the Rust `refcheck` example field for field and the Python checker with `--check`. The generator's `digit34` bucket draws the shape in one arm of six.

**Why.** The static type is what 11.18.2's Types row assigns and what the `derive` column is declared as; the value a row's `coalesce` happens to choose cannot change the type of the arithmetic around it, or two rows of one column would be computed under different rules and a reader could not tell from the steps which rule applied. Rust binds the expression once with the static type, which is the simpler model; the Python side evaluated by run-time tag, which agreed everywhere except where an `int` chosen under a `dec` type met a product past 34 digits.

## 2026-11-23 P5: review follow-ups (reviews/2026-11-23-p5-reference-design-decisions.md)

**What.** The P5 design-decisions review's verdict was merge, with four minors and three nits, each applied as follows. m1: the D19 entry above now records who wrote `derive_coalesce_static_dec`'s `expected.json` and how it was checked; the case is unchanged. m2: `docs/decisions/checker-diffs.md`'s CI differential section records the three host runs of the `malformed` bucket (seeds 1795118323, 2, and 3; 459, 444, and 436 of 588 refused by `tm_checker::rules::validate`; no `error` or `run` row). m3: item 89 gains, design first, an underflow arm of the `overflow` bucket, a `log` of a 310-digit `int` in `logexp`, and a second undefined member in the `malformed` bucket's bad-`scope` defect, and `gencases.rs` draws them; no conformance case is written here, since the independent case writer adds one for each of the two semantic rules (Domain row: underflow is subnormal then zero and not an error; an `int` too large for a double gives `missing` under `log`) after this lands. m4: the `[ ! -f reference/checker/refcheck.py ]` guards in the python-crosscheck and differential CI jobs are deleted, since item 87 landed; `scripts/differential.sh` keeps its own exit-1 check. Nits: the P5 checkpoint row of the phase table states the one-case-directory `refcheck` contract and the schema-file arguments of `validate.py`; `reference/checker/README.md` names `reference/formats/`, `conformance/formats/steps/`, and `conformance/formats/assertions/` as the repository has them; "sixteen" becomes seventeen in checker-diffs D17's Applied line.

**Why.** The README's `reference-formats/`, `formats-steps`, and `formats-assertions` names were the Python session's working layout, as the import path 5f0eb4e corrected was; 5f0eb4e and this README edit are path-only and change no behaviour. A guard that makes a job a no-op when a file is absent hides the job's failure once the file is expected, so it goes when the phase that adds the file lands. The m1 note matters because item 87 makes the independence of `expected.json` from both implementations the thing that makes a conformance failure informative, and this one case does not have that independence: it is a regression case for a ruled difference, checked against both sides, and the record should say so.

## 2026-11-23 cargo-deny ignores RUSTSEC-2026-0595 (parquet bloom filters in encrypted files); the RUSTSEC-2026-0543 ignore is removed

**What.** `deny.toml` `[advisories] ignore` lists RUSTSEC-2026-0595 by ID,
with its reason, and no longer lists RUSTSEC-2026-0543. Every other
advisory still fails the check. Owner's decision, 2026-11-23.

**Why.** RUSTSEC-2026-0595, published 2026-11-23, reports that parquet
writes bloom filters in plaintext when it writes an encrypted file;
patched versions start at 60.2.0, and item 1 pins parquet with arrow at
exactly 60.1.0. Toulmin writes Parquet only for the parse cache (item 48),
in `crates/tm-files/src/parse_cache.rs`, through `ArrowWriter` with
default properties: no encryption and no bloom filters, so the vulnerable
path is unreachable. Revisit at the next arrow upgrade: drop the entry
once parquet is 60.2.0 or later. The chrono ignore is dead, not because
the advisory was withdrawn or chrono moved: RUSTSEC-2026-0543 is unchanged
in the advisory database and chrono is still 0.4.45, reached only through
arrow. cargo-deny 0.22.0 (2026-11-19, the version `cargo-deny-action@v2`
installs) changed `advisories.unmaintained` to default to `workspace`
scope, so an unmaintained crate is reported only when a workspace crate
depends on it directly, and chrono no longer matches. Under cargo-deny
0.21 and earlier the chrono advisory fails the check again; anyone running
an older cargo-deny locally sees it.

## 2026-11-23 P5: ruling D20, an `int` cell is at most 38 digits

**What.** The independent case writer's `log_of_int_beyond_double` (b48e8be) holds a 401-digit `int` cell. Rust refuses it with `E3102` under item 47 (`int` is `Decimal128(38,0)`); the Python reference checker read it at full width. The owner ruled Rust right (`docs/decisions/checker-diffs.md` D20) and the design changed first: 11.7 says an `int` cell wider than 38 digits is `E3102` and that 11.6's arbitrary size applies to computed `int` values, and the 11.18.2 Domain row says only a computed `int` can be too large for a double. The Python reference checker changed under a ruling-specified exception to its no-edit rule, as for D2 and D5: `tables.py` refuses an `int` cell wider than 38 digits with `E3102`, field null, the message naming the row and column. `conformance/checker/` is not touched; the case writer rewrites the case.

**Why.** The limit was a fact of the Rust parser's Arrow mapping in item 47, which `docs/spec/checker.md` does not copy, so the two independent readers of that file could not know it; a fourth implementer reading only `checker.md` would make the same mistake. Writing it into 11.7 puts it where both readers look, as ruling 12 did for the NaN tokens.

**Completed 2026-11-23.** The re-audit found that `tables.py` called `int(text)` before the 38-digit test, so a cell over CPython's 4,300-digit int-string limit raised `ValueError` (exit 1) instead of giving `E3102`. `tables.py` now tests the width on the text, `len(text.lstrip("-")) > 38` (`INT_RE` admits no leading zeros, so this is the digit count), before calling `int(text)`. The owner ruled this part of D20's own text, under the same ruling-specified exception.

## 2026-11-23 P5: ruling on AMBIGUITIES 43, the scale of an underflowed result; the million-digit value deferred

**What.** The independent case writer's `conformance/checker/cases/AMBIGUITIES.md` item 43 asked what scale an underflowed result has, and took the General Decimal Arithmetic exponent for `derive_underflow_subnormal_then_zero`. The owner ruled it decided by existing text, and the 11.18.2 Precision row now says so: "An underflowed result keeps the exponent General Decimal Arithmetic gives it, so its scale is the negative of that exponent; a result that underflows to zero is written at that scale." `docs/spec/checker.md` is regenerated from the design. No code and no case changes. `docs/design/runbook-to-p1.md` section 6 gains a row: the context (`Emax` 999999, `Emin` -999999) with positional writing lets one `derive` store a value of a million digits, and the underflow case's `expected.json` is 2 MB; the choice between narrowing the context and capping a value's written length with an error code surfaces at P7, before the first `claim.checked` is written.

**Why.** Ruling 35 says underflow follows the General Decimal Arithmetic specification, which fixes the exponent (Etiny, -1000032, for a subnormal or an underflowed zero), and decision 3's clarification keeps a zero's scale, so the case writer's reading is the only one the text allows; the sentence states it where a fourth implementer looks, without changing what either implementation does. The size is a real cost but not a P5 one: narrowing the context to decimal128's 6143 would reopen rulings 35 and 36 and regenerate their cases, and a length cap needs an error code, so it is deferred to the point after which it cannot be made freely: once P7 writes a record, either change breaks stored events.

## 2026-11-23 P5: re-audit follow-ups (reviews/2026-11-23-p5-reference-reaudit.md)

**What.** The P5 re-audit's verdict was merge, with three small follow-ups. First (m3), D17's written order: the `malformed` bucket's undefined-member defect set `rank`'s `scope` to `grp` and added `zz` then `aa`, but 11.8 checks `rank`'s `scope` before undefined members, so both checkers reported `/ops/<i>/scope` and the members' order was never compared. Item 89 now names two shapes, design first (570a4cf): an undefined member beside a bad `scope` (the `scope` is reported first), and, with `scope` valid, two undefined members written out of sorted order (the first written is reported); the repeated-name defect sometimes repeats a `sort` `by` column. `gencases.rs` draws one shape or the other per case with even odds, keeping seventeen defects (0d8ef93); a `sort` `by` column is repeated in half the repeated-name cases that have a `sort`, a `select` column otherwise. `docs/spec/` does not copy item 89, and spec-drift passes. Second, `tables.py` tested an `int` cell's width after `int(text)`; it now tests the text first (661f33f), recorded under the D20 entry above. Third, the 2026-11-18 buckets entry now states the seventeen buckets and 588 or 589 cases per bucket at N = 10,000.

**Why.** A defect whose second check is never reached tests nothing about that check: the order in which undefined members are reported is a ruling (D17) that the differential could not see. Splitting the shapes keeps the scope-first rule covered and makes the written order observable. The `int` width belongs to the text because an `int` cell is at most 38 digits (11.7), and converting first lets an interpreter limit decide the outcome. The buckets entry predated the `malformed` bucket, and its "sixteen" and "625" were stale.

## 2026-11-24 P6: the Claims library's gap decisions, written into the design first (24438db, 94c39b6)

**What.** Every choice `tm-claims` needed and the design did not make went into the design before the code: 11.16 orders `claim.checked.against` with the key map's version first (the `from` table's, or with `steps` null the `cells` citation's), then the rest in 11.10 order; 11.17 says `claim_keys` rows belong to that first entry, `key_tuple` is a tuple's canonical JSON, and a null `key_map` deletes the pair's rows; 7.3 gains a paragraph on how its columns overlap (disk differs wins over kept, a kept version missing from disk is in the first column, removable wins over fingerprint only), that `evidence moved` goes with every disk-differs outcome, how citations combine (`fails`, then `not_checkable`, then `holds`; no citations is `not_checkable`, with `detail` `null` since there is no clause to give), and the exact `evidence.detail` clauses; 11.22 gains the scanner rules (a logical line is one LF-split line without its CR, numbered from 1; candidates left to right with the leftmost `[` winning, so `[a [b]{.claim ref=C1}` records `a [b`; `\]` the only escape, unescaped in the recorded text; attributes need `.claim` first and exactly one valid `ref=`, anything else is silently not a span; CommonMark-style fences with at most three spaces of indent, a closing run at least as long, and an unclosed fence running to the end; ATX headings and `{.kind}` classes; `section_kind` `null` under a heading without a class) and drift on both texts normalized; item 70 lists the rows each event writes, `claims.id` and `created_event` as the `claim.added` ID, the state transitions (`reviewed` only from `added`; `retracted` and `superseded` from `added` or `reviewed`, final; a revision leaves the state), `claim_cites` as the current revision's `cited`, one `claim_events` row per `claim.` event under its body's `ref`, and the two flags' spelling, reasons, and raise and clear events (`assertion fails` is not raised on a retracted or superseded claim). `tm-claims` implements exactly that.

**Runbook section 6 rows done.** "`claim_events` is claimed by both the Core and the Claims fold": given to the Claims fold, removed from the Core's list in 11.17. "Item 66 calls several labels flags": item 66 is split by kind as 5.6 has it; only `assertion fails` and `promoted, not reviewed` are stored in `flags`, the five labels are read from the rows their events fold into, and the scan-derived list says it holds one label, `expected-missing` (94c39b6). Five P7 rows are added: the `restored` label's missing column, the `spans` table against 11.22's attributes and same-line duplicates, `claim add --ref` against allocation, the `claim.checked` body of a claim the Checker does not run, and what the Core does on a ref allocation mismatch.

**Also.** `deny.toml`'s allow list gains `tm-claims` (the 2026-11-10 rule: every lock name). 7.3 is followed as written where it is irregular: the page row's "removable and deleted" cell carries no `expected-missing` label, and the panel row's "disk differs" cell is `Holds` without the registered-label test the first column applies; both are frozen in `tests/claims.rs` as the table states them and are reported to the owner rather than changed.

**Why.** Rule 2 of the P6 brief: a decision the design does not make is a design edit. The `against` order lets the fold find the key map's version without reading the checked revision, which the 11.17 fold contract forbids; the rest are what the scanner, the 7.3 match, and the fold cannot be written without.

## 2026-11-24 P6: owner rulings on two 7.3 cells

**What.** The P6 entry above reported two 7.3 cells that `tm-claims` followed as written. The owner ruled on both, 2026-11-24, and the design changed first (1898aa2), then the code and tests (0734f11). Ruling 1: the page row's "Removable and deleted, not kept" cell is `not checkable`, labeled `expected-missing`, as the cells, whole-file, and panel rows have it. Ruling 2: the panel row's "On disk, disk differs" cell is "Holds if the label is registered on the pinned image version; fails otherwise; flag `evidence moved`". `docs/spec/claims.md` is regenerated. This replaces the P6 entry's "Also" sentence on the two cells.

**Why.** Ruling 1: the label records the owner's deletion, which does not depend on the citation type. Ruling 2: labels are recorded metadata (`file.panels_set` on the version), so the first column's test applies without the file, and a disk change cannot turn a label that is not registered into a holding citation.

## 2026-11-24 P6 review M1: `against` is ordered by the checked revision, not by the verdict

**What.** 11.16's `claim.checked.against` puts the checked revision's `from` table's version first when the revision has `steps`, or its `cells` citation's version when `steps` is null and it has one, whatever the verdict (`error` included); then the others in 11.10 order, each once; with neither, all in 11.10 order. This replaces "when the check has a final table, ... and otherwise all in 11.10 order" (24438db). 11.17's `claim_keys` sentence is unchanged: the first entry is the pair a `key_map` replaces, and a null `key_map` deletes that pair's rows. `tm_claims::claim::against` keeps its signature; the caller passes the revision's `from` (or `cells`) version for every verdict. `docs/spec/formats.md` is regenerated.

**Why.** The review (reviews/2026-11-24-p6-claims-design-decisions.md, M1), proposal accepted by the owner as written: with the old rule an `error` verdict sorted every handle, so the fold's null-`key_map` deletion landed on whichever version sorted first and left the key-map version's rows standing when that was another version (`F3@v1` joined with `F1@v1`); and an `E6004` found at evaluation, which leaves a final table that is not the verdict's evidence, had two readings and so two encodings. Ordering by the claim gives one encoding per revision and always clears the right pair. The rule is the P6 builder's own; this is the design edit, and the regression test is in the next commit.

## 2026-11-24 P6 review m1: item 76 no longer gives `claim_events` to the Core

**What.** Item 76's `src/index/apply.rs` writes the Core-owned tables `head`, `events`, `opaque_events`, `settings`, and `audits`; `claim_events` is gone from that list, as it went from 11.17's in 24438db.

**Why.** The review (m1), accepted by the owner: the runbook section 6 row was done in 11.17 and item 70 only, so the design still named two writers, and an `apply.rs` inserting after the Claims fold's `INSERT OR IGNORE` would hit the `(ref, event_id)` key.

## 2026-11-24 P6 review m2: the body check confirms `against` is distinct and sorted after its first entry

**What.** 11.16 now says what the `claim.checked` body check confirms of `against`: the handles are distinct, and the entries after the first are in 11.10 order; a violation is `E1002` at `/body/against/<i>` for the first entry that repeats an earlier entry or, from the third entry on, sorts before the entry before it. Which entry comes first cannot be confirmed from the body (the revision decides it), and 11.16 says so. `tm-formats` implements the check in the next commit, with one valid and one invalid envelope case added; `docs/spec/formats.md` is regenerated.

**Why.** The review (m2), option (a) chosen by the owner: 24438db gave `against` a form the P1 body check did not follow, so a list with a repeated handle validated, and 11.16 makes a value not of its stated form `E1002`. No `claim.checked` line exists in any record yet (P7 writes the first), so tightening at `tv` 1 now breaks nothing stored; after P7 it could turn a stored line invalid. Every frozen `claim.checked` case has a one-entry `against`, so none changes validity or ID.

## 2026-11-24 P6 review m3: a `claim.checked` is folded after its claim's `claim.added`

**What.** Item 70 says a `claim.checked` is folded after its claim's `claim.added`, and a batch puts them in that order. Runbook section 6 gains a gate B row: section 9's `draft.promote` row lists `claim.checked` before `claim.added`.

**Why.** The review (m3), accepted by the owner: the fold raises `assertion fails` only when the claim's row exists and is not final, so a `claim.checked` folded first raises nothing. Gate A's `claim.add` and `claim.supersede` rows already list `claim.added` first; nothing required it, and gate B's promote row has the other order.

## 2026-11-24 P6 review nits 1 to 3: three design sentences made exact

**What.** 7.3: `evidence.detail` is `null` for `holds` and for a claim with no citations (nit 1); the `evidence moved: disk differs` flag goes with every outcome in the "disk differs" column of every row that names a version (nit 2). 11.17: `against` joins the list of JSON-valued columns (nit 3). `docs/spec/claims.md` and `docs/spec/formats.md` are regenerated. No code changes: `Evidence::combine` already writes `null` for no citations, `cell` gives the reserved row no flag, and the fold already stores `verdicts.against` as canonical JSON.

**Why.** The review's nits 1 to 3, accepted by the owner: as written, 7.3 gave a second reader `""` for zero citations (a different hashed body from the code's `null`), its flag sentence covered the reserved row that `cell` and the tests leave unflagged, and 11.17's list omitted a column the fold writes as JSON.

## 2026-11-24 P6 review nits 4 to 6: recorded as runbook rows, not fixed

**What.** Runbook section 6 gains three rows: for P7, `promoted, not reviewed` on retracted and superseded claims (`read/flags.rs` hides it, or the fold clears it on retract and supersede), and `claims.citing_rows` for a claim whose final table comes from a `group` (its key map holds `by` tuples under the `from` version); for gate B, item 70's "(the glossary's claim ID)" is wrong for a promoted agent claim.

**Why.** The review's nits 4 to 6, which the owner placed as rows rather than fixes: each is a choice for the phase that meets it, and none changes what P6 stores for gate A owner claims.

## 2026-11-24 P7: owner ruling 56, the decimal context is decimal128, written into the design first

**What.** Owner ruling 56 (`docs/decisions/checker-spec-review.md`) narrows the context of rulings 35 and 36 to IEEE 754-2008 decimal128: precision 34, `Emax` 6144, `Emin` -6143, rounding half-even. The design changed first: 11.6's `dec` row and the 11.18.2 Precision row name the context decimal128 and give the new limits (Python's `Emax=6144`, `Emin=-6143`); the Domain row's Overflow and underflow bounds are 6144 and -6143; 11.18.1's quantize example is `9.9e6144` (6,145 positional digits), and its literal-range sentence gives `Emax` 6144 and `Emin` -6143, with `1e6145` and `1e-6144` refused and `9.9e6144` and `1e-6143` accepted; item 89's underflow arm multiplies by `1e-6143`. `docs/spec/checker.md` and `docs/spec/formats.md` are regenerated. The runbook section 6 row on million-digit values is marked done, citing the ruling; no length cap is added. Rulings 35 and 36 stand except for their numbers.

**Why.** The ruling: `Emax` 999999 and `Emin` -999999 were Python's defaults and let one value be written with a million digits (the underflow conformance case's `expected.json` is 2 MB), which a hashed record must not hold. Decimal128's bounds limit a positional `dec` to about 6,200 characters. It is decided before P7 writes the first record, after which a change would alter stored events.

## 2026-11-24 P7: ruling 56 in the Python reference checker, under a ruling-specified exception

**What.** The Python reference checker changed under a ruling-specified exception to its no-edit rule, as for D2 and D5: `typed_values.CONTEXT` is decimal128 (`prec=34`, `Emax=6144`, `Emin=-6143`, `ROUND_HALF_EVEN`, Overflow trapped), and `EMAX` and `EMIN` are 6144 and -6143. The literal-range check in `exprs.number_literal` now covers every numeric literal, `INT` and `DEC` as well as a literal with an exponent; before, it checked only a literal with an exponent. The README's context block names decimal128.

**Why.** Ruling 56 narrows the context. The wider check is ruling 36's rule as 11.18.1 states it ("a numeric literal"), which `tm-formats` already applied to every literal (the 2026-11-17 ruling 36 entry above); under `Emax` 999999 the gap needed a literal of a million digits, under 6144 a 6,146-digit `INT` or a `DEC` with 6,143 leading fraction zeros reaches it, so the two implementations would differ on a case a generator or a case writer can write. Not fixed, outside the ruling: an `INT` literal of 4,301 to 6,145 digits is in range, and Python's `int()` refuses it (the interpreter's default `sys.set_int_max_str_digits` limit of 4,300), so `refcheck.py` exits with a `ValueError` where Rust evaluates it; reported to the owner.

**Checked.** `reference/formats/test_formats.py` and `validate.py --check` over `conformance/formats/steps/` and `conformance/formats/assertions/schema/` pass. `refcheck.py --check` over every `conformance/checker/` case passes except `derive_overflow_emax` (now `E6004`: `9.9e999999` is out of range) and `derive_underflow_subnormal_then_zero` (now `E6004`: `1e-999999` is out of range); `conformance/checker/` is not touched, and the independent case writer re-derives both, so CI's `python-crosscheck` checker step fails until then.

## 2026-11-24 P7: an INT literal of 4,301 to 6,145 digits evaluates in the Python reference checker (owner ruling)

**What.** The owner ruled, 2026-11-24, that an `INT` literal of 4,301 to 6,145 digits is valid under ruling 56 (adjusted exponent at most 6144) and that the Python reference checker, which raised `ValueError` on it, is wrong. The Python reference checker changed under a ruling-specified exception to its no-edit rule, as for the `tables.py` fix (D20): `exprs.number_literal` builds an `INT` literal's value as `int(Decimal(text))` instead of `int(text)`, and `Value.to_json` writes an `int` through `typed_values.int_text`, which uses `str(Decimal(n))` for 4,001 digits or more instead of `str(n)`. Neither conversion is bound by CPython's int-string limit (4,300 digits), and both are exact; the process-wide limit is left alone. This replaces the "Not fixed" sentence of the ruling 56 Python entry above. Not changed: parsing a typed value from JSON (`typed_values.py`, an assertion's `expected` or `row`) still uses `int(v)`, so an `int` of more than 4,300 digits there still raises; the ruling names the literal only.

**Test.** `crates/tm-checker/tests/cases/int_literal_6145_digits/` derives `y = i + 9…9` (6,145 nines) over `i` = 1, -5, and missing; `y` is 10^6145 (6,146 digits), 10^6145 - 6, and missing, checked by hand outside the checker. Its `expected.json` is `refcheck.py`'s output. `tests/int_literal.rs` compares the Rust run with it, and CI's Python checker loop now also covers `crates/tm-checker/tests/cases/*/`, so the two sides are held to one file; the case is not under `conformance/checker/`, which the independent case writer owns. Before the fix `refcheck.py` raised `ValueError` on this case; after it, `--check` passes. `tm-formats`' `expr` unit test gains a 6,145-digit `INT` (in range, its value exact) and a 6,146-digit one (`E6004`). The Rust test was not run in the sandbox (DuckDB).

## 2026-11-24 P7: two formats cases at decimal128's literal boundary (ruling 56)

**What.** Owner ruling of 2026-11-24 on the ruling 56 report: `conformance/formats/expr/` gains `literal_exponent_decimal128_max` (`a > 9.9e6144`, adjusted exponent 6144, valid, type `bool`, rendered as written) and `literal_exponent_decimal128_over` (`a > 1e6145`, adjusted exponent 6145, `E6004`, field `""`). New files only; `literal_exponent_overflow` and `literal_exponent_underflow` are unchanged, descriptions included. Expression cases carry no envelope line or ID, so the Python reference's `line_of` does not apply; `reference/formats/test_formats.py` does not read `expr/`. Both cases pass `tm-formats`' conformance test, and `reference/checker/exprs.parse` gives the same outcomes.

**Why.** The existing cases test the range only at a million, which is out of range under either context; these two hold the boundary ruling 56 set.

## 2026-11-24 P7: an `int` of more than 4,300 digits in an assertion's `expected` or `row` is read in the Python reference checker (owner ruling)

**What.** The owner ruled, 2026-11-24, that the Python reference checker is wrong to raise `ValueError` on an `int` typed value of more than 4,300 digits in an assertion's `expected` or `row` (CPython's int-string limit). It changed under the same ruling-specified exception to its no-edit rule as the literal fix above: `typed_values.parse_typed` reads an `int` `v` as `int(Decimal(v))`, exact and not bound by the limit. This replaces that entry's "Not changed" sentence. Not changed, outside the ruling: `reference/formats/canonical_json._parse_int` still calls `int(text)` on a bare JSON integer before its 2^53-1 range check, so a bare JSON number of more than 4,300 digits raises there instead of giving `E1001`; reported to the owner.

**Test.** `crates/tm-checker/tests/cases/int_expected_6145_digits/` derives `y = i + 9…9` (6,144 nines) over `i` = 1 and 2 and asserts row `a`'s `y` equals the 6,145-digit `int` 10^6144; the verdict is `holds`, and `y` is 10^6144 and 10^6144 + 1, checked by hand. Its `expected.json` is `refcheck.py`'s output; before the fix `refcheck.py` raised `ValueError` on it, and with an `expected` one greater the verdict is `fails`. `tests/int_literal.rs` is renamed `tests/big_int.rs` and compares every case under `tests/cases/` with its `expected.json`; CI's Python checker loop already covers the directory. The Rust test was not run in the sandbox (DuckDB).

## 2026-11-24 P7: the decimal context has clamp 0, stated in the 11.18.2 Precision row (AMBIGUITIES 44)

**What.** The independent case writer's `conformance/checker/cases/AMBIGUITIES.md` item 44 asked whether the decimal128 context of ruling 56 clamps (decimal128's format, Python `clamp=1`) or not (the Python parameters 11.18.2 lists leave `clamp` at 0). The owner ruled clamp 0. The 11.18.2 Precision row now says: the context has clamp 0 (Python `decimal`'s default); a result keeps any exponent up to `Emax`, never padded down to `Emax` - 33 = 6111; the exponent can show in a later result's scale, with the example `(1.000000000000000000000000000000001e6133 * 1 - 1e6133 * 1) * (1.000000000000000000000000000000001e53 * 1 - 1e53 * 1) * 1e-6130`, which is `0.0000000001`, not `0.0000000001000000000`. `docs/spec/checker.md` is regenerated. Neither implementation changes: the Python context already has `clamp=0`, and `tm-checker`'s `fix` pads no non-zero result (it clamps only a zero's exponent, to `Emax`).

**The owner's first wording was withdrawn.** It read "clamp 0 (Python decimal's default); values are written positionally, so the fold-down clamp would perform is never visible in a written value." That is false: the fold-down changes a value's exponent, and a later operation takes its scale from that exponent. In the example, the two brackets are one ulp each, `1E+6100` and `1E+20`, whose product is `1E+6120`; under clamp 1 it is padded to `1000000000E+6111`, and multiplying by `1e-6130` gives `1000000000E-19` instead of `1E-10`, so the written values differ (checked with Python `decimal` under both settings). With the first wording, a fourth implementer could take decimal128's own clamp 1 believing it invisible, and their hashes would differ on such a case. AMBIGUITIES 44's "No case depends on it: clamping changes only the exponent of an integral value, never the value" has the same flaw; that file belongs to the case writer and is not edited.

## 2026-11-24 P7: a bare JSON integer of more than 4,300 digits is E1001 in the Python formats reference (owner ruling)

**What.** The owner ruled, 2026-11-24, that `reference/formats/canonical_json._parse_int` is wrong to raise `ValueError` on a bare JSON integer of more than 4,300 digits (CPython's int-string limit) where `tm-formats` gives `E1001`. It changed under the same ruling-specified exception to the no-edit rule as the two `int` fixes above: the range is checked on the text first, and an integer of more digits than 2^53-1's sixteen is `E1001` before `int(text)` runs (JSON allows no leading zeros, so the digit count decides; the message shortens a long number). Integers of sixteen digits or fewer go through the old value check unchanged. This replaces the "Not changed" sentence of the previous entry.

**Test.** `conformance/formats/canonical/int_4301_digits.json` (`[` then 4,301 ones then `]`, `E1001`). `tm-formats`' conformance test and `reference/formats/test_formats.py` both pass it, and the two sides' ID-or-code lists are equal (319 lines); before the fix `test_formats.py` failed on it with `ValueError`.

## 2026-11-24 P7: the literal range check is a shape check (D21); computed integers are bounded (ruling 57); 11.6 names clamp 0

**What.** Design edits for three owner decisions of 2026-11-24, `docs/spec/checker.md` and `docs/spec/formats.md` regenerated in the same commit:
- D21 (`docs/decisions/checker-diffs.md`): 11.18.1 says the literal range check needs no parse spec, so it is a shape check, made wherever steps are read (11.8), before any check against the cited specs. It also says when it runs within one expression: the text is tokenized whole and parsed left to right, and the check runs as the parser reaches the literal, so a token error anywhere or a syntax error before the literal is `E6006`, and a syntax error after it is `E6004`. Both implementations already lex then parse by recursive descent; the sentence fixes the order so they cannot differ on `x < 1e6145 +`. 11.8's "Checks that need no parse spec" names the range check among them.
- Ruling 57: the 11.6 `int` row replaces "arbitrary size" with the bound (a cell at most 38 digits; a computed value exact, and Overflow `E5002` past adjusted exponent 6144); the 11.18.2 Types row says `+`, `-`, `*` on two `int` are exact up to the Precision row's bound; the Precision row replaces "`int` results are of arbitrary size and never overflow" with the bound, at the member holding the expression or aggregate, and says both implementations check it explicitly since neither integer type has it; "exact and unbounded" becomes "exact"; the Domain row's `E5002` sentence covers the `int` bound.
- Nit 1 of the review: 11.6's `dec` row says "rounding half-even, clamp 0 (11.18.2 Precision)", so `formats.md`, which copies 11.6 but not 11.18.2, no longer reads as decimal128's own clamp 1.

**Beyond the sections ruling 57 names.** Three sentences outside 11.6 and the Types, Precision, and Domain rows said an `int` is unbounded and would contradict the ruling: 11.7's "11.6's arbitrary size applies to computed `int` values" now names 11.6's bound; the Where row's reason no value enters DuckDB as `DECIMAL` says "an `int` can be wider than 38 digits" instead of "has no size limit"; and the `group` row's `sum` adds `int` members "exactly with each partial sum bounded as the Precision row bounds an `int` result". The last decides a case the ruling leaves open, members whose running sum passes the bound and comes back (two 6,145-digit members and a negative one): `E5002`, as for a `dec` `sum`, which both implementations already check after each addition, and as `tm-checker`'s `eval::sum` already would once `arith` carries the bound.

## 2026-11-24 P7: the Python reference checker refuses a long exponent without crashing (D22) and bounds computed ints (ruling 57)

**What.** Two changes to `reference/checker/`, each a ruling-specified exception to its no-edit rule:
- D22 (`docs/decisions/checker-diffs.md`, ruling of 2026-11-24): `exprs.number_literal` checks the exponent's digit count on the text before calling `Decimal`. More than 18 significant digits (libmpdec's `MAX_EMAX`, 999999999999999999, has 18) is `E6004`; such a literal is out of range whatever its mantissa. `x < 1e99999999999999999999` was a `decimal.InvalidOperation` crash and is now `E6004`, as in Rust.
- Ruling 57: `exprs.arith` passes an `int` `+`, `-`, or `*` result through `exprs.int_result`, which raises `E5002` when its magnitude is at least `typed_values.INT_LIMIT` = 10^6145 (adjusted exponent above 6144); `ops.aggregate`'s `int` `sum` checks each partial sum the same way, as the `dec` `sum` does and as 11.18.2's `group` row now says. The caller sets `field`, as for every `E5002`. Unary minus and `abs` are not checked: their operand is already within the bound.

**Test.** Run by hand through `exprs` and `ops`: 10^6145 - 1 plus 0 is kept, plus 1 is `E5002`; -(10^6145 - 1) - 1, and 10^6144 * 10, are `E5002`; 10^6144 * 9 is kept; `sum` over (10^6145 - 1, the same, its negation) is `E5002`, and over the same members reordered so no partial sum passes the bound is 10^6145 - 1, the same values as `tm-checker`'s `eval::tests::int_result_past_emax_is_overflow`. `refcheck.py --check` passes on all 163 directories under `conformance/checker/cases/` and `conformance/checker/assertions/eval/`, so no case there changes under ruling 57; under `crates/tm-checker/tests/cases/`, `int_literal_6145_digits` changes (its row `i` = 1 is 10^6145, now `E5002`) and is rewritten in the next commit.

## 2026-11-24 P7: `int_literal_6145_digits` stays in range; `int_result_past_emax` overflows (ruling 57)

**What.** `crates/tm-checker/tests/cases/int_literal_6145_digits/` computed 10^6145 (6,146 digits) for `i` = 1, which ruling 57 makes `E5002`. Its expression is unchanged (`i + 9…9`, 6,145 nines, the largest in-range `INT` literal) and its row `a` now has `i` = 0, so `y` is 10^6145 - 1, the largest `int` result, and 10^6145 - 6 for `i` = -5, both checked by hand. The new sibling `int_result_past_emax/` is the same case with `i` = 1 on row `a`: `E5002` at `/ops/0/expr`, every row-level field null (ruling 37). Both `expected.json` files are `refcheck.py`'s output, as for every case in the directory; these are cross-checks held to both implementations, outside `conformance/checker/`. `tests/big_int.rs` expects three cases and checks the two values.

**Why not 6,144 nines.** The owner's example kept the case in range by shortening the literal; keeping the literal and changing the row keeps what the case was written for (a 6,145-digit `INT` literal through Python's int-string limit) and puts the two cases on either side of the bound.

**Test.** `refcheck.py --check` passes on all three directories under `crates/tm-checker/tests/cases/`. `tests/big_int.rs` was not run in the sandbox (DuckDB).

## 2026-11-26 P7: the Python reference checker computes a literal's adjusted exponent from the text (D22 re-audit)

**What.** The D22 fix of 2026-11-24 missed the boundary: it counted the exponent's digits, but libmpdec's limit is on the adjusted exponent, so `x < 10e999999999999999999` (an 18-digit exponent, adjusted exponent 10^18) still crashed `exprs.number_literal` with `decimal.InvalidOperation` where Rust gives `E6004`. The Python reference checker changed under the same ruling-specified exception to its no-edit rule as D22: once the exponent has 18 digits or fewer, `exprs.adjusted_exponent` computes the adjusted exponent from the text with Python ints, as `tm-formats`' `adjusted_exponent` does (the exponent less the fraction's length, plus the significant digits less one, a zero coefficient counting one digit), and `number_literal` checks it against the unchanged bounds `EMIN` -6143 and `EMAX` 6144 before calling `Decimal(text)`, which now runs only for a literal that passed. The digit-count check stays in front of it. The docstring says the limit is on the adjusted exponent.

**Checked.** The five probes of the D22 re-audit (`docs/decisions/checker-diffs.md`), each as `filter` `x < <literal>` through `validate.py`: `10e999999999999999999`, `1e999999999999999999`, `0e999999999999999999`, `0.1e-999999999999999999`, and `1e-999999999999999999` are all `E6004` `/ops/0/where`, equal to `Steps::from_json` then `Steps::check` in `tm-formats`; before, the first exited 1 with `decimal.InvalidOperation`. The text formula agrees with `Decimal.adjusted()` on every literal of a grid of ten mantissas by seven exponents that `Decimal` accepts, and the boundaries hold: `1e6144`, `9.9e6144`, `1e-6143`, `0.1e-6142`, `0e6144`, and `0.0e6145` (adjusted 6144) are in range; `1e6145`, `0e6145`, and `1e-6144` are `E6004`. `reference/formats/test_formats.py`, `validate.py --check` over `conformance/formats/steps/` and `assertions/schema/`, and `refcheck.py --check` over all 167 directories under `conformance/checker/cases/`, `conformance/checker/assertions/eval/`, and `crates/tm-checker/tests/cases/` pass.

## 2026-11-27 P7: the Python reference checker converts a literal's exponent with its leading zeros stripped (D22 re-audit)

**What.** The D22 fix of 2026-11-26 introduced a crash: `exprs.adjusted_exponent` called `int(exponent)` on the exponent's raw text, and CPython's int-string limit (4,300 digit characters, leading zeros counted) raises `ValueError` there, while the 18-significant-digit text check in front strips leading zeros and so lets such an exponent through. `x < 1e` followed by 4,300 zeros and `1` exited `validate.py` with `ValueError` where `tm-formats` gives valid and where the reference before 527bfc1 also gave valid. The Python reference checker changed under the same ruling-specified exception to its no-edit rule as D22: the sign is read from the text (`sign = -1 if exponent.startswith("-") else 1`) and `int()` is given the exponent with its sign and leading zeros removed (`sign * int(exponent.lstrip("+-").lstrip("0") or "0")`), which the 18-digit check has already bounded, as `canonical_json._parse_int` guards the same limit by checking the digit count on the text first. The `adjusted_exponent` docstring says the leading zeros are stripped first; the bounds, the 18-digit check, and `number_literal` are unchanged.

**Sweep.** Every `int()` call in `reference/checker/` and `reference/formats/` whose argument is text taken from a literal, a cell, or a file, and why each cannot reach the limit:
- `exprs.adjusted_exponent` (a literal's exponent): fixed as above; after the 18-digit check, the stripped text has at most 18 characters.
- `exprs.number_literal`, `int(d)` on an `INT` literal: the argument is a `Decimal`, not text; `int(Decimal)` is not bound by the limit (the ruling 56 entry of 2026-11-24).
- `canonical_json._parse_int` (a bare JSON integer from a file): the text's digit count is checked against 2^53-1's sixteen digits before `int(text)`, and JSON allows no leading zeros (the 2026-11-24 `E1001` entry).
- `tables.parse_cell`, `int(text)` on an `int` cell: `INT_RE` (`-?(0|[1-9][0-9]*)`) allows no leading zeros, and the 38-digit width check on the text precedes the conversion (D20).
- `typed_values.parse_typed`, an `int` `v` of an `expected` or `row`: `int(Decimal(v))`, not bound by the limit (the 2026-11-24 entry).
- `typed_values.valid_date`, `int(g)` on `DATE_RE`'s groups: the groups are four, two, and two digit characters by the regex.
- `typed_values.valid_datetime`, `int(hh)`, `int(mm)`, `int(ss)`: `DATETIME_RE`'s groups are two digit characters each.
No other `int()` call in the two directories takes text (`ops._is_int` is an `isinstance` check).

**Checked.** The seven probes of the D22 re-audit of 2026-11-27 (`docs/decisions/checker-diffs.md`), each as `filter` `x < <literal>` through `validate.py` with `Z` 4,300 zeros: `1eZ1`, `1e+Z1`, `1e-Z1`, `1eZ0`, a 4,301-digit mantissa with `e-4300`, and `0.` with 4,301 zeros then `1e4302` are valid, and `1eZ6145` is `E6004` `/ops/0/where`, equal to `Steps::from_json` then `Steps::check` in `tm-formats`; before, the first five exited 1 with `ValueError`. The text formula still agrees with `Decimal.adjusted()` on a grid of ten mantissas by seven exponents, signed and zero-padded exponents among them. `reference/formats/test_formats.py`, `validate.py --check` over `conformance/formats/steps/` and `assertions/schema/`, and `refcheck.py --check` over every directory under `conformance/checker/cases/`, `conformance/checker/assertions/eval/`, and `crates/tm-checker/tests/cases/` pass.

## 2026-11-24 P7 review nit 3: AMBIGUITIES 39 and 43 keep the case writer's wording

**What.** Owner ruling, 2026-11-24, on nit 3 of reviews/2026-11-24-p7-context.md: `conformance/checker/cases/AMBIGUITIES.md` items 39 and 43 end "Superseded by the decimal128 context (Emax 6144, Emin -6143)", and the review noted that only their numbers are superseded, since 39's reading (quantize exactly) still holds for `9.9e6144` and 43's reading (the scale is the General Decimal Arithmetic exponent) is the 11.18.2 Precision row's rule. The wording stays as the case writer wrote it; no change. The file belongs to the independent case writer, as the AMBIGUITIES 44 entry above records, and the review itself said there is nothing for the builder to do.

## 2026-11-27 P7: owner ruling 2, three ruling-specified exceptions to the `reference/` no-edit rule (the p7-context review's second addendum)

**What.** The three P7 core rows the P7 review's second addendum added to `docs/design/runbook-to-p1.md` section 6, each a change to `reference/` under a ruling-specified exception to its no-edit rule, as for D2, D5, D19, D20, and D22, in one commit:
- `reference/checker/typed_values.py` imports `_decimal` before `decimal` and exits with a message naming the requirement when it is absent: the pure-Python `_pydecimal` fallback converts coefficients with `int()` and fails at CPython's int-string limit (4,300 digits), while ruling 56 puts values of up to 6,145 digits in range. `typed_values` is the module that defines the context and is imported by every entry point (`refcheck.py`, `validate.py`), so the check runs once at start.
- `reference/checker/refcheck.py` loads `expected.json` with `json.loads(text, parse_int=canonical_json._parse_int)`, which checks a bare integer's digit count on the text before `int()` (the 2026-11-24 `E1001` entry), so an integer of more than 4,300 digits is `E1001` and not `ValueError`. Unreachable from a well-formed file, whose bare integers are canonical JSON within 2^53-1.
- `reference/formats/canonical_json.py`'s `_serialize` formats the out-of-range integer in its `E1001` message through `_int_text`, the same rule as the checker's `typed_values.int_text` (`str(n)` below 10^4000, else `str(Decimal(n))`, exact and not bound by the limit), shortened by `_short`; a direct caller passing an int of more than 4,300 digits now gets `E1001` instead of `ValueError`. `canonical_json` imports `Decimal` for this and nothing else; it does not import the checker package.

No other behaviour in `reference/` changes.

**Checked.** `python3 -I reference/formats/test_formats.py` passes (5 tests); `validate.py --check` over `conformance/formats/steps/invalid/`, `steps/valid/`, and `assertions/schema/` reports 77 of 77; `refcheck.py --check` passes on all 167 directories under `conformance/checker/cases/`, `conformance/checker/assertions/eval/`, and `crates/tm-checker/tests/cases/`. `canonical({"a": 10**5000})` is `E1001` with the number shortened to its first 20 characters and its length.

## 2026-11-27 P7: the Core's gap decisions made in code, and what the sandbox could not run

**What.** `tm-core` (items 72 to 78, 80, 81) is built against the design as edited on 2026-11-27 (4055a76, dbbdcb6). Where a row said nothing, the code chose, each choice listed here (rule 2 of the P7 brief) and reported for a ruling where it picks a code the design does not list:
- `tm init` on a directory with no `.git` is refused with `E2002` and a message naming the reason; the Assumptions table says `tm init` refuses when the project is not a repository and gives no code, and `E2002` is the init row's nearest. Reported.
- `claim.retract`, `claim.supersede`, and `claim.update_text` on a claim already retracted or superseded are refused with `E6201` and a message naming the state (item 70 makes the two states final; section 9 lists only `E6201` for these rows). Reported.
- `tm audit --since ID` naming an event that is not an `audit.completed` on the chain is `E6201`. Reported.
- `tm apply` on an action file that is I-JSON but not of 11.15's shape, or whose item is anything but a well-formed `claim.review`, is `E8102` (11.20's code for a promote or approve item); `E8101` covers a `chain_head` not on the chain as well as a target revised since the export.
- `login_node.pattern` (gate C) is accepted as any non-empty string: the workspace has no regex crate (D24) and nothing reads the setting before gate C, whose reader validates it. The other 11.19 validations are implemented, `manifest.ignore` through `tm-fsfacts`' `Excludes` and `files.agent_denied` through Files' input-path rule.
- `AGENTBOX_AGENT`'s value is returned with the detected `src` facts for the command's output (the `possibly agent-issued` label) and is not stored: 11.2's `src` has no slot for it (item 72's wording).
- A `stat_cache` row with a snapshot and no fingerprint records an unconfirmed observation (item 30's `Unconfirmed`), the source of the `possibly changed (unconfirmed)` flag; a row with a `NULL` snapshot records an absent path (11.17).
- `tm status --refresh` ignores the cache's snapshots, so every registered input is decided as new; `--hash` scans in item 30's `Run` context, so a stat-changed file above `hashing.inline_threshold` is hashed instead of left unconfirmed. A `metadata_only` hand edit (same table by key) is detected only when the identity has a parse spec and the previous version is in the parse cache.
- `checker.describe_steps` renders the 11.18.4 descriptions with row counts 0, since it has no data; `checker.preview_steps` runs the Checker with the trivially true assertion `count >= 0` and reports the step tables and any error, not the assertion.
- `files.rows` returns rows in key order (11.18.2 Initial order), each with its 0-based position, and takes a key list or a position range; the range form serves "with neighbors".
- `file.keep` above `keep.warn_mib` returns a needs-confirmation result unless the caller confirms (the prompt is the CLI's, 5.5); `keep.budget_mib` is compared with the kept versions' sizes plus this one's.
- `claim.review` records the fingerprint of the report file on disk; a claim whose report is not registered (not reachable in gate A) records the fingerprint of empty bytes.
- `index::open` removes and recreates a database that fails `PRAGMA integrity_check` (3.4's "triggers a rebuild"), and `sync` rebuilds when the recorded head is not on the chain, is ahead of it, or carries another `schema_version`.
- Ref allocation confirms the index against the chain by scanning the chain's `claim.added` events (item 64), once per `claim add`.
- `claim.add` makes section 9's refusals before the lock in this order: citability (`E6001`), a `cells` key absent at add time (`E6003`), a `page` citation on a file without a page tree (`E3302`), then `tm-checker`'s `rules::validate` for the first 11.8 or 11.9 error; the Checker's own verdict `error` is reserved for what those checks cannot see.
- `files.lineage` returns the registered input as the only node and no edges (the gate A tree stub of the exit criteria).
- The Checker's `versions.duckdb` for a claim it does not run comes from opening `tm-duckdb` once for its facts (11.16 as edited).

**Also.** `tm-files`' fold sets `files.restored` (item 51) and its fold test's schema gains the column; `tm-claims`' fold clears `promoted, not reviewed` on `claim.retracted` and `claim.superseded` (item 70) and `tests/claims.rs` asserts it. `scripts/ci/bench-index.sh` builds `tm-record`'s `gen-chain` example and `tm-core`'s `index-rebuild` example (item 8).

**Unverified in the sandbox.** Every test binary of `tm-core` links DuckDB (through `tm-checker` and `tm-files`), which the sandbox cannot link; `cargo check -p tm-core --all-targets --locked` is the check that ran. `cargo test -p tm-core`, `cargo test -p tm-files`, `bench-index.sh`'s 60 s budget (the fold runs about five prepared-per-call statements per event through `tm-index`), and the scenario behaviour of every operation over `fixtures/` are the owner's to run on the host.

## 2026-11-27 P7 follow-up: codes used only for their catalog condition; describe_steps shows no count

**What.** Owner ruling on the P7 report's four codes chosen in code (the entry above): a code is used only for the condition its catalog row states. None of the four rows stated the condition, so four codes are added, each the next free number in the hundreds block of its operation, written into section 9 and the catalog (125fa03, this commit), with `docs/errors.md` regenerated:
- `E2009` project root not a git repository: `tm init` on a directory with no `.git` (was `E2002`, whose row is "record path inside repository").
- `E6202` claim retracted or superseded: `claim.update_text`, `claim.retract`, and `claim.supersede` on a claim in one of item 70's final states, one code for all three (was `E6201`, "unknown ref", though the ref is known).
- `E7201` unknown audit: `tm audit --since` naming no `audit.completed` (`LAST` before the first audit, or an ID that is not one). `--since` takes an event ID, not a claim ref, so `E6201` did not fit. The audit row had no block of its own in 11.12's core digit (`E70xx` is settings, `E71xx` sessions), so `E72xx` opens for audit; a decision the design did not make, logged here.
- `E8103` malformed action file: an action file that is I-JSON but not of 11.15's shape, or an item that is not a well-formed instance of its `op`. `tm-formats` holds no validator for the action file (only `version::ACTIONS`), so there was no code to pass through. `E8102` now covers only an item whose `op` is `draft.promote` or `run.approve`, the 11.15 actions gate A does not apply (11.20).

The two read-interface items:
- `checker.describe_steps` rendered the 11.18.4 descriptions with counts of 0 it had not computed. Its output reaches the owner through `tm table describe --steps FILE` (item 83) and a session through the MCP `query` tool (section 10, Agent: Yes), so it now renders no count: section 10 and item 56 define the count-free form (the template's text before the `;` that precedes the counts, closed with the period), `tm-checker`'s `describe` is split into a head and a count clause so `describe` is unchanged byte for byte and `describe_without_counts` shares its head, and `read/checker.rs` calls the latter.
- `checker.preview_steps` returns `steps` (each step's op, description, columns, key, rows capped at `limit`, and true `row_count`), `error` (the Checker's error when one stopped the run, else null), and `limit`. It returns no verdict and no assertion outcome: the `count >= 0` stand-in exists only because the Checker's request type requires an assertion, and its result is dropped. No change; the doc comment now says so.

**Not reopened.** `E8101` still covers a `chain_head` that is not on the chain as well as a target revised since the export; the ruling named four cases and this is not one of them, so it is reported, not changed.

**Unverified in the sandbox.** As in the entry above: `tm-core`'s and `tm-checker`'s tests (the new `with_and_without_counts` test included) link DuckDB. `cargo check -p tm-core --all-targets --locked`, `cargo test -p tm-formats --locked`, `cargo fmt --all --check`, and spec-drift ran.

## 2026-11-28 P7 host run: the rebuild's statement path, and the clippy list

**What.** The host's `scripts/ci/bench-index.sh` rebuilt the million-event chain in 67 s against the 60 s budget (item 8; gate A exit criterion), and `cargo clippy --workspace --all-targets -- -D warnings` listed 31 findings in `tm-core`, which the sandbox cannot run clippy over at the workspace shape. Two changes the design does not speak to, made in this commit:
- `tm-index` prepares statements through `rusqlite`'s per-connection statement cache (`prepare_cached`, capacity 64) instead of parsing each statement on every call. The fold runs four statements per `file.registered` event (two idempotence lookups, the `files` row, the `events` row), so a replay parsed each of them a million times. Measured outside the repository on the sandbox's disk with the fold's exact statement pattern, 200,000 events in 100-event batches: 10.5 s with per-call `prepare`, 4.7 s cached, 2.8 s cached with the rebuild pragmas below. The design says nothing about statement preparation; `IndexTx`'s API is unchanged.
- `index::rebuild` sets `PRAGMA journal_mode = MEMORY` and `PRAGMA synchronous = OFF` for the replay and restores `DELETE` and `FULL` afterwards, whether the replay succeeded or not. The index is derived and replayable (3.4), and a rebuild cut short by a crash leaves a file that the next `index::open` finds failing `integrity_check` and recreates, so the replay needs no durability of its own. Catch-up folds (`sync` after a batch) keep the default journal and `synchronous`.

The clippy list: three `struct_field_names` findings are allowed with the reason that the field mirrors a design key (`Source.source` for 11.2's `src.source`, `Report.report_hash` for `audit.completed`'s and section 10's name, `Project.project_id` for project.json's and the binding's key); `Added.added` is renamed `event` (the `claim.added` event) beside `checked_event`; `add_locked`'s eight arguments are allowed with a reason (the claim's parts before its ref exists, plus the supersede link); `audit`, `apply::plan`, and `flags::compute` are split into named helpers with no change of order or behaviour; `Keep::Kept` boxes its `Version`; `is_markdown` compares the last extension case-insensitively through `rsplit_once` (the same answers as before, including a file named `.md`); the rest are the one-line rewrites clippy names.

**Unverified in the sandbox.** `bench-index.sh` links DuckDB and runs on the host; the 60 s budget is predicted from the measurement above, not observed. `cargo test -p tm-index` runs here and did.

## 2026-11-28 P7 review m5: `login_node.pattern` is checked as a non-empty string at gate A and as a regular expression at gate C

**What.** 11.19's row and the sentence after the table now say so (owner ruling 6 on reviews/2026-11-28-p7-core-design-decisions.md m5), and runbook section 6 gains a gate C row: add a regex crate to item 1, validate the pattern in `settings.set` from then on, and decide what the reader does with an invalid pattern already stored (`E7002` naming the setting, or no login node and a warning); nothing rewrites the stored event. No regex crate enters gate A (D24). The code is unchanged: `settings.rs`'s `Check::Regex` is the non-empty check.

**Why.** 11.19 said gate A applies every row's validation and the row said "valid regex"; the builder's choice (logged on 2026-11-27) deviated without the design recording it. Writing the split into 11.19 keeps the design the authority and names the gate that owes the rest.

## 2026-11-28 P7 review m6: item 72 says the harness name is shown, not stored

**What.** Item 72 now reads that `AGENTBOX_AGENT`'s value, when set, is shown with the `possibly agent-issued` label at the time of the command and not recorded, 11.2's `src` having no slot for it; the harness name is recorded per session by gate B's `session.confirmed` (owner ruling 7 on reviews/2026-11-28-p7-core-design-decisions.md m6). `actor.rs` already did this (the 2026-11-27 entry); the design was not edited then.

**Why.** Two design sentences conflicted and the code had chosen 11.2, a frozen format. Nothing is foreclosed: gate B records the name where it belongs.

## 2026-11-28 P7 review n4: the Risks row says one transaction per batch

**What.** The rebuild-budget row of the Risks table read "folds are batched per segment"; 11.17's fold contract says one transaction per main-chain batch, which `index/mod.rs` follows (`apply_batch`). The row now says so (reviews/2026-11-28-p7-core-design-decisions.md n4). No code changes.

## 2026-11-28 P7 review n6: the evidence-exists check hashes the cited version, not the stat cache

**What.** 7.3's prose (and `docs/spec/claims.md`) now says that "disk differs" for an outcome is decided by hashing the on-disk file at check time, directory versions included, never from the stat cache; D19's stat-only tier serves `tm status` and the scan-derived flags, and `tm audit --since` is the one check that trusts a confirmation, for the files it skips (reviews/2026-11-28-p7-core-design-decisions.md n6). `claim_check.rs`'s `pinned_test` already hashes; no code changes.

**Why.** A `claim.checked` is a recorded verdict. The stat cache is node-local and says only "unchanged since this node confirmed it"; a verdict that rested on it would differ between login nodes for the same bytes. The cost (one hash per cited version per check) is bounded by the cited versions, not the project, and `tm audit --since` already has the stat-cache tier where the design wants it.

## 2026-11-28 P7 review n1 and n2: two unlisted decisions written into section 9

**What.** Two choices the 2026-11-27 entry did not list, found in the code by the review, are now in section 9 (3c31c57): `table.spec` parses the latest version's bytes, the file on disk when it still matches that version's fingerprint and else the kept object, and is `E3203` when the disk differs and nothing is kept, with the advice to run `tm status` first (n1; the parse cache is keyed by file fingerprint and spec fingerprint, item 48, so the spec must be measured against a known version); `claim.add` adds every version `steps.tables` names to `cited` when `--cited` did not, each once, so 11.16's `against` covers each table the check read (n2). The code is as it was.

## 2026-11-28 P7 review m4: `check-owner-cap.sh` reads the workspace manifest too

**What.** Item 8 and 4.2 rule 4 (8b6eb7d) say the CI check also fails when the workspace manifest names `tm-owner-cap`'s `test-support` feature anywhere, and `scripts/ci/check-owner-cap.sh` check 2 now takes the root `Cargo.toml` with `crates/*/Cargo.toml`; for the root any mention of the feature fails, since a `features = ["test-support"]` on the `[workspace.dependencies]` entry reaches every `tm-owner-cap.workspace = true` user's normal build, `tm` included. The check is a shell function over its argument list, and the script tests itself: it writes a copy of the workspace manifest whose `tm-owner-cap` entry enables the feature to a temporary directory and fails if check 2 accepts it (owner ruling 5 on reviews/2026-11-28-p7-core-design-decisions.md m4).

**Checked.** `scripts/ci/check-owner-cap.sh` passes in the sandbox, its self-test included; run by hand, the function refuses the root negative and a crate manifest enabling the feature under `[dependencies]`.

## 2026-11-28 P7 review M1: a locked command refused after acquisition commits the lock's queued events alone

**What.** 3.1 (Torn tail, Takeover) and item 75 now say that a command refused after `Core::lock` commits the queued `chain.torn_tail_truncated` and `lock.taken_over` as a batch of their own before the lock is released, as `tm lock break` writes them (owner ruling 1 on reviews/2026-11-28-p7-core-design-decisions.md M1). In `tm-core`, `Core::lock` takes the command's `&OwnerCap`, and `Locked` holds it: `release` commits the queued events alone when no batch was committed under the lock (so a command with nothing of its own to write, such as `tm report add` on a registered path, records them too), and dropping a `Locked` on an error path does the same, so every `?` after acquisition is covered without each operation naming the case. A failure of that fallback append cannot be reported from a drop; the chain is then as the failed append left it, which 3.1 covers. `Locked::lock` is a read accessor; `lock.break` builds its `Locked` through the same constructor.

**Why.** The Record truncates the tail and increments the epoch at acquisition; the Core wrote the record of either only as the first events of a command's batch, so `E3004` from a checksum list, `E3005`, `E6201`, every Checker refusal inside the lock, and every other refusal after acquisition lost the fact, and the next lock found nothing to say. The design's order already accepts the loss on a crash in that window; a refusal is the Core's to handle.

**Tests written, not run here.** `crates/tm-core/src/ops/locked_tests.rs`: a refused `file.register` (`E3004` from a wrong checksum list, compared inside the lock) after a torn tail records `chain.torn_tail_truncated` once and the chain verifies clean; a refused command after a takeover (a holder whose heartbeat stopped, `lock.takeover_seconds` forced to 1 in the index) records `lock.taken_over` naming the displaced holder; a release with no commit records the queue. `crates/tm-core/src/testutil.rs` is the shared fixture (`tm init` under one temporary directory). Every `tm-core` test binary links DuckDB, which the sandbox cannot link: `cargo check -p tm-core --all-targets --locked` is what ran.

## 2026-11-28 P7 review n5: `flags.list` filters by `name`; `kind` is `label` or `flag`

**What.** Section 10 (9157fe4) names the parameter `name` (a 5.6 name) and says every returned flag's `kind` is `label` or `flag`, 5.6's Kind column, and nothing else; the one-shape sentence lists kind, name, subject kind, subject, reason, and next command. `read/flags.rs`'s `flags_list` takes `name`; the JSON shape is unchanged (reviews/2026-11-28-p7-core-design-decisions.md n5). The P8 CLI and the G9 parity test meet one word with one meaning.

## 2026-11-28 P7 review M2: `evidence moved` walks past `metadata_only` and `carried_forward` versions

**What.** 5.6's `evidence moved` row (bdcbbba) says that for the newer-version and the disk-differs reasons a version labeled `metadata only` or `carried forward` is the version it equals (section 8 rule 2). `read/flags.rs` now computes, per cited version, the versions it stands for: itself and every later version with one of the two labels up to the first that has neither, which is the newer version when one exists; disk differs when the stat cache's confirmed fingerprint is none of theirs (owner ruling 2 on reviews/2026-11-28-p7-core-design-decisions.md M2). 7.3's outcome table is untouched: a claim's check still runs against the pinned bytes, and its re-check against the equivalent version gives the same verdict.

**Why.** The P3 review's B1 ruling made a byte-different but equivalent candidate a new version labeled `metadata_only` so that a re-sorted table or a recompressed `.gz` would not flag every citing claim; the code raised the flag one level up, on any higher version number, with a clearing action (`tm claim accept`) that is gate C's.

**Tests written, not run here** (DuckDB). `read/flags.rs`: a registered table with a spec and a qualitative claim citing `F1@v1`; the file re-sorted, `tm status` writes `F1@v2` as `metadata_only` and `flags.list` raises no `evidence moved`; a cell edited, `F1@v3` is `content_changed` and the claim is flagged with "newer version exists"; and a pure test of the walk over four labeled versions.

## 2026-11-28 P7 review m1 and m2: four codes for conditions no row stated; every other code confirmed against its row

**What.** Owner ruling 3 on reviews/2026-11-28-p7-core-design-decisions.md (the standing rule of 2026-11-27, now also written into 11.12): each condition gets the next free number in its operation's block, in section 9's row, the catalog, and `docs/errors.md` (design in 80b4228):
- `E8104` chain head not on this chain: `tm apply` on a file whose `chain_head` is not in `events` (exported from another record, or from a chain since forked). `E8101` keeps "target changed since export".
- `E2010` malformed project file or binding: `.toulmin/project.json` or the binding present but not canonical JSON or not of item 73's shape, from every command that resolves the project. `E2004` keeps "binding missing" and the three-way ID disagreement OQ6 gives it.
- `E2011` repository already initialized: `tm init --record` on a root that has a project file. `E2001`'s row states a record that exists at the record path (the Record's own refusal), not this.
- `E3007` unknown file or version: a handle or path that names no registered file, or an `F<n>@v<m>` the index does not hold, in `files.show`, `files.rows`, `files.lineage`, `files.bytes`, `file.hash`, `file.keep`, `file.removable`, `file.restore`, `file.rename`, `file.panels`, and `table.spec`. `E6001` keeps "version not citable" for citing: `citable()` (tracked, retired, or absent version named by a citation), `claim.add`'s and `claim.check`'s cited versions, a `steps.tables` entry that is not a cited version, and a `cells` citation or `files.rows` on a table with no parse spec (section 9's "parse specs present for cells"). `claims.citing_rows` answers an unknown version with an empty list and raises nothing.

**Every other code the Core returns, against its row** (the grep of `Code::E` over `crates/tm-core/src`, `settings.rs`'s `E7001`/`E7002` table aside):
- `E2002` record path inside the repository; `E2003` the two filesystem probes; `E2005` root not in the binding; `E2006` the binding cannot be written, or `--attach` names another record than the binding; `E2009` no `.git`: each its row.
- `E2004`: the project file names another project than the binding or the record, `--attach` on a root whose project file names another project (OQ6's ID disagreement); also no `.toulmin/project.json` and no binding file (item 73: "binding missing" read as the repository being bound to no record). Borderline, reported: the no-project-file case is a repository with no binding at all, which the row's words cover but OQ6 does not name.
- `E2103`: an index `current_revision` or revision row that does not read (item 64 sanctions it for the ref mismatch), an event ID the index does not place or places wrongly, an opaque event where a `file.version_added` was expected, a ref allocation that does not settle after one rebuild: corruption, its row.
- `E3001`: a path outside the repository, the root itself, a registered path that does not exist or is neither file nor directory (item 44), and now `report.add` on a path that is not a file: its row. `E3003` non-UTF-8: its row.
- `E3105`: a stored parse spec or its fingerprint that does not read: its row ("invalid parse spec"); unreachable from a chain the writer validated.
- `E3201`: `register` on a registered path, `rename` onto one, `keep` of a directory version, `keep` or `panels` on a version-less identity, and item 46's transitions: its row. `E3202` keep above the budget: its row.
- `E3203`: bytes neither on disk at the pinned fingerprint nor kept (`locate_bytes`, `table.spec`), `file.hash` on a path not on disk: its row; two `E3203`s in `file_register.rs` and `file_hash.rs` are unreachable guards ("a first version always exists", "no version and no change").
- `E6002` a kind that does not match its inputs (`field` null, its row); `E6002`/`E6004` from `read/checker.rs` and `claim_check.rs` for a `tables` member that is not an object or a version handle, the codes `Steps::from_json` gives the same faults; `E6003`, `E6005` (`files.rows` `/columns`), `E6007`: their rows.
- `E6201`: an unknown ref in `claim.review`, `claim.update_text`, `claim.retract`, `claim.supersede`, `claim.check`, `claims.show`, `claims.evidence`, `claims.history`, and an `apply` item; an unknown report in `claim.add`, `report.check`, `reports.spans`; a `--ref` that is not the next `C<n>`: section 9 lists each. `E6202` the three final-state refusals; `E6301` no span; `E6601` not `.md` or `.markdown`; `E7201`; `E8101` a revision that is not current; `E8102`; `E8103` (now `tm-formats`', passed through; one `E8103` in `apply.rs` for an outcome the validator accepted is unreachable): their rows.
- Borderline, reported and not changed: `table.spec` on a registered file with no version yet, and on a tracked (not registered) file, is `E6001` "version not citable"; the row's Permission column states both conditions and lists no code, and nothing about such a file is citable. `E6001` for a `files.rows` of a table with no parse spec is the same judgment.

No further mismatch found.

## 2026-11-28 P7 review m7: the action-file validator lives in `tm-formats` (item 19a)

**What.** `crates/tm-formats/src/action_file.rs` (item 19a, ac3f0ad): `ActionFile::from_bytes` (I-JSON, `E1003`, `E1001`) and `from_json` (`E8103` with `field` at the member: `actions` 1, `exported_at` non-empty, `chain_head` an ID, `items` a list; a `claim.review` item read in full with `ref`, `revision`, `outcome` one of `confirmed`, `disputed`, `question`, optional `note`, and no other key; a `draft.promote` or `run.approve` item read as its `op` alone, gate B's shape; any other `op` `E8103`). `tm-core`'s `apply.rs` calls it and passes its code through, maps a held-back item to `E8102`, and keeps its own checks (`E8104`, `E6201`, `E8101`). The runbook row is marked done at P7, where it surfaced (item 74 gives `apply.rs` to P7); the Python cross-check and the `conformance/formats/` cases for the action file remain for P8 (owner ruling 8 on reviews/2026-11-28-p7-core-design-decisions.md m7).

**Why.** 11.11 lists the action file among the versioned formats, the gate B held-back list presumes a gate A `action_file.rs`, and gate D's `viewer.confirm_action` applies the same checks: one validator for two front ends.

**Checked.** `cargo test -p tm-formats --locked`: the module's four tests (a review item in full, the two held-back ops, sixteen shape faults each at its member, and the formats codes from bytes) pass with the rest of the crate.

## 2026-11-28 P7 review m3: `describe_steps` passes each op its input key

**What.** `read/checker.rs` computes the key per op as the run does (`tm-checker`'s `run.rs` passes `cur.key`): the `from` table's key, which a `group` replaces with its `by` tuple for the ops after it (11.18.2 `group`, Key mapping); every other op keeps its input key, a `join`'s output key being the left key. So a `sort` after a `group` says "ties broken by condition", as the run does (owner ruling 4 on reviews/2026-11-28-p7-core-design-decisions.md m3). `tm-checker`'s `describe` and `describe_without_counts` are unchanged, so no output of the Checker's own `describe` changes; the walk is the Core's, over `Steps::check`'s rules, and no per-step schema is exposed from `tm-formats`.

**Test written, not run here** (DuckDB): `sort`, `group by condition`, `sort` over a table keyed `(condition, batch)` gives keys `[condition, batch]`, `[condition, batch]`, `[condition]`, and the two sort sentences end "ties broken by condition and batch" and "ties broken by condition".

## 2026-11-28 P7 review m8: the rebuild replays into a side file and renames it over the index

**What.** 3.4 and 11.17 (f7d481f, 5b31a0d) say a rebuild never works in the live file. `index/mod.rs`: an index on disk is rebuilt into `index.sqlite.rebuild-<random>` beside it, a fresh database with the 11.17 schema that carries `stat_cache` and `spans` across through `ATTACH` (the two tables a rebuild never drops, neither rebuildable from the chain), replays the chain from the first segment with the journal in memory and `synchronous` off (nothing reads the side file until it is complete), is synced (`fsync` of the file, then of the directory after the rename), and is renamed over `index.sqlite`; the open connection is then reopened on the new file, and a replay that fails removes its side file. A crash at any point leaves the old index in place. An in-memory index (tests) replays in place as before. `tm-index`'s `Index` learns the path it was opened at (`Index::path`); its API is otherwise unchanged (owner ruling 9 on reviews/2026-11-28-p7-core-design-decisions.md m8).

**Why.** The 2026-11-28 host-run entry put the pragmas on the live file, and a process crash inside a transaction under `journal_mode = MEMORY` very likely corrupts it; the next open would recreate the database empty and the node's stat cache (every confirmation on this node) would be lost. The side file keeps the pragmas' speed, which the 60 s budget needs, and the old file's safety.

**Test written, not run here** (DuckDB): an index with a `stat_cache` row, a `spans` row, and a stale `files` row, rebuilt from an empty record, keeps the first two, loses the third, passes `integrity_check`, leaves no side file, and reopens at the same path. `cargo test -p tm-index` ran here and passes. The host's `bench-index.sh` measures the budget on the new path.

## 2026-11-28 P7 review n3: `tm audit` lists a registered file absent from disk

**What.** Item 80 (db69dc9) says the report's `files` holds one entry per registered file whose re-hash disagrees with its latest version plus one per registered file absent from disk, the latter with `observed` `null`, `last_confirmed` as the stat cache has it, and its `dependents`, counted in neither `files_rehashed` nor `mismatches` (the `counts` shape of 11.16's `audit.completed` is frozen and gains no member); a cited version of an absent file also fails the verdict comparison through 7.3's missing column. `audit.rs` does so (reviews/2026-11-28-p7-core-design-decisions.md n3).

**Test written, not run here** (DuckDB): a registered file removed from disk appears once in `files` with `observed` null and no dependents; both counts stay 0.

## 2026-11-28 P7 review n7: `report.add` on a path that is not a file is `E3001`

**What.** Section 9's `report.add` row (3c31c57) lists `E6601` for a name that does not end in `.md` or `.markdown` and `E3001` for a path under the repository that is not a file (item 44's existence check, as `file.register` makes it); `report_add.rs` returns `E3001` there instead of `E6601` (reviews/2026-11-28-p7-core-design-decisions.md n7).

**Test written, not run here** (DuckDB): a directory named `notes.md` and an absent `absent.md` are `E3001`; `notes.txt` is `E6601`; `report.md` registers.

## 2026-11-30 P7 re-audit m9: `Locked::new` holds the lock before the index catch-up and read-in

**What.** Item 75 (aada50a) says "on every error path" includes the index catch-up and read-in that run inside `Core::lock` after the Record has acquired the lock, and that a panic is a crash, not an error path. `ops/mod.rs`'s `Locked::new` now builds the `Locked` (`committed: false`, an empty `ReadIn`) around the `Lock` first and runs `index::sync` and `read_in` through it, so a failure of either drops a `Locked`, whose `Drop` commits the queued `chain.torn_tail_truncated` and `lock.taken_over` as a batch of their own, instead of a bare `Lock`, whose `Drop` only removes the lock file (owner ruling 1 on reviews/2026-11-28-p7-core-reaudit.md m9). `batch::commit` touches no index, so the fallback append succeeds when the index is what failed; the `index::sync` inside `commit` then fails again and the drop swallows it, with the batch already on the chain, and the next command's `sync` folds it.

**Why.** The Record truncates the tail and increments the epoch at acquisition; before this change an index that did not open or fold at that moment (an I/O or SQLite error during the fold) lost the record of both, the loss M1 closed for every refusal after `Core::lock` returned.

**Tests written, not run here** (every `tm-core` test binary links DuckDB). `ops/locked_tests.rs`: after a torn tail, a `Core::lock` whose `index::sync` fails (the index's `head` table dropped before the lock) and, separately, one whose read-in fails, each record `chain.torn_tail_truncated` once, release the lock, verify clean, and give the next lock nothing to record. Read-in cannot fail by itself in gate A (the lock's own bodies always validate), so `read_in.rs` gains a `#[cfg(test)]` thread-local hook (`read_in::fail::next`) that makes the next read-in on the test's thread return `E1002`; it compiles into no shipped binary. `index::schema_if_not_exists` is `pub(crate)` so the first test can restore the table. `cargo check -p tm-core --all-targets --locked` and `cargo fmt --all --check` ran.

## 2026-11-30 P7 re-audit n8: a rebuild under the lock removes the side files earlier runs left; a failed rebuild removes its own

**What.** 3.4 (3f8d643, `docs/spec/record.md` mirrored) says a rebuild under the main-chain lock first removes any `index.sqlite.rebuild-*` file an earlier run left behind, that a rebuild on open, outside the lock, leaves them, and that a rebuild failing before its rename removes its own side file (owner ruling 2 on reviews/2026-11-28-p7-core-reaudit.md n8). `index/mod.rs`: `sync` and `rebuild` take a `MainLock` (`Held` from `Locked::new`, `Locked::commit`, and `claim.add`'s ref-mismatch rebuild; `NotHeld` from `Core::with_project`, `attach`, and the `index-rebuild` example), and `rebuild_into_side_file` sweeps every directory entry named `<index>.rebuild-*` (SQLite companions included) when it is `Held`. Every failure of the side file's build, from its open through the carry, the fold, the closing pragmas, and the `fsync`, and a failed rename, now removes the side file; before, only the fold's did.

**Why.** The random suffix (5b31a0d) means a later rebuild never reuses a leftover, and nothing swept them, so the cache directory grew by one index per crash or failed rebuild. The sweep runs only under the lock because the rebuild also runs at `Core::open` without it (3.4's integrity and missing-head cases), where two commands may be rebuilding at once into two side files and a sweep would unlink a live one. A locked sweep still removes the side file of a concurrent unlocked rebuild in progress; that rebuild then fails at its `fsync` or rename with the old index intact, the command reports the I/O error, and the next command rebuilds again. Accepted: the window is one rebuild long and both commands must start one at once.

**Tests.** `index/mod.rs`: two stale side files (one a `-journal`) and an unrelated `index.sqlite-other` beside the index survive a `NotHeld` rebuild; a `Held` rebuild removes the two and leaves the third, and the index passes `integrity_check`. The existing m8 test rebuilds `Held`. Written, not run here (every `tm-core` test binary links DuckDB); `cargo check -p tm-core --all-targets --locked` and `cargo fmt --all --check` ran.

## 2026-11-30 P7 re-audit n9: the Record's lock wait budget runs from the first read of the holder (80c5f93)

**What.** Commit 80c5f93 of 2026-11-29 changed `tm-record`'s `Record::lock` (a P2 crate, on the P7 branch) without an entry here; this is it (owner ruling 3 on reviews/2026-11-28-p7-core-reaudit.md n9). `LockOptions::wait`, the time to wait for a live holder before `E2201`, was measured from the call, while the stale window (the heartbeat unchanged for `lock.takeover_seconds`) was measured from the first read of the holder. `break_lock` waits one takeover period plus one poll, so when the first read of the lock file was slow the budget ran out before the takeover was allowed. Now both run from the first read of the holder, and each poll reads the clock once and uses that reading for both the stale window and the budget, so a holder unchanged since the first read reaches the takeover before a wait of one takeover period plus one poll ends. No code outside `lock.rs` changed; `LockOptions`' doc says where the wait is measured from.

**Why.** CI's NFS loopback mount: `paused_holder_is_fenced_out_nfs` failed with `E2201` while the paused holder's heartbeat never changed, because the first read on that mount took long enough to spend the margin.

**Design.** 3.1's Takeover rule, the heartbeat unchanged for the timeout "measured on the local monotonic clock between two reads", is unchanged: the stale window still runs between the first read and a later one. The wait budget is the caller's option, which 3.1 does not place; it now starts where the stale window does. No design edit.

## 2026-11-30 P7 re-audit n10: section 9 lists `E6001` for `table.spec` and `files.rows`; item 73 names the unbound repository

**What.** Three sentences the code already met, written into the design (owner ruling 4 on reviews/2026-11-28-p7-core-reaudit.md n10): section 9's `table.spec` row lists `E6001` version not citable for a registered file with no version yet and for a tracked file (`table_spec.rs`); the read-interface row lists `E6001` for `files.rows` on a table with no parse spec (`table_of` in `ops/mod.rs`), which until now rested on `claim.add`'s Permission column; item 73 says a repository with no `.toulmin/project.json` is bound to no record, `E2004`, the message saying to run `tm init` (`project.rs`). The two `E6001` cases were the borderline uses the 2026-11-28 m1 and m2 entry reported and did not change; the `E2004` case was its third. No code change; the catalog is unchanged, so `docs/errors.md` is as it was, and section 9 and item 73 are in no `docs/spec/` file.

## 2026-11-30 P7 re-audit n11: the three unreachable guards stay as error returns, each with the check that makes it unreachable

**What.** Owner ruling 5 on reviews/2026-11-28-p7-core-reaudit.md n11 declines the proposed `unreachable!` or internal-error wording: the three guards for states the code cannot reach stay as the error returns they are, since an error fails more safely than a panic inside a locked command (a panic drops the `Locked` without the queued events' batch; item 75). Each now carries a comment naming the earlier check that makes it unreachable: `file_register.rs`'s `E3203` "a first version always exists" (`Version::next` is `None` only when the candidate has `previous`'s fingerprint, and `previous` is `None` there); `file_hash.rs`'s `E3203` "no version and no change" (the same rule, so `previous` is `Some` on the no-change branch); `apply.rs`'s `E8103` for an outcome `ReviewOutcome::parse` rejects (`ActionFile::from_json` accepted the item, and it admits only `REVIEW_OUTCOMES`, the same three values). Codes and messages are unchanged; no test changes.

## 2026-12-01 P7: the 60 s index rebuild budget is measured by the CI job; the host figure does not block P7

**What.** Owner ruling: the 60 s budget for a full rebuild at one million events (3.4; NFR Budgets) is measured by CI's `bench-index` job, as the design states: the Risks row says the folds "are measured in CI on a generated chain; the budget is a gate A exit criterion", the Verification Plan's index rebuild row says "CI on a generated chain; gate A exit criterion", and its budget table says "Under 60 s on the CI runner class named in the script", which `scripts/ci/bench-index.sh` names as GitHub-hosted `ubuntu-24.04`. The job has no `continue-on-error` and no `if`, and the script exits 1 above the limit, so a green job proves the budget was met. It passed on `p7-core` at f535ebc (run 46549957643). The owner's host VM, at the same commit, is over the budget; that figure does not block P7. Runbook section 6 gains a P8 row: `index-rebuild` prints the time of each phase (carrying `stat_cache` and `spans`, the record scan, the fold, the sync, the rename), `bench-index.sh` reuses a chain when `TM_BENCH_CHAIN` names a directory, and the per-event cost is reduced only if CI's margin under the budget falls below 25 percent; it is 54 percent now. No code change.

**Figures.** CI, `ubuntu-24.04`, 4 vCPU:

```
gen-chain: 1000000 events in 10001 batches, 7 segments, 536.8 s
index-rebuild: 1000000 events folded in 27.27s
bench-index: 1000000 events rebuilt in 27.35s (limit 60s)
```

The owner's host VM, same commit:

```
gen-chain: 1000000 events in 10001 batches, 7 segments, 2052.0 s
index-rebuild: 1000000 events folded in 62.75s
bench-index: 1000000 events rebuilt in 64.49s (limit 60s)
FAIL: over budget
```

The host is 2.4 times slower than CI on the rebuild.

**Pragmas in force.** The side-file connection (`index/mod.rs`, `rebuild_into_side_file`) replays with `PRAGMA journal_mode = MEMORY` and `PRAGMA synchronous = OFF`, set after the carry and restored to `DELETE` and `FULL` before the `fsync` (the 2026-11-28 host-run and m8 entries), and `tm-index` prepares statements through `prepare_cached`. So the cost is not per-batch sync and not statement parsing.

**Unmeasured.** The cause of the per-event cost, about 27 microseconds in CI and 63 on the host, is unmeasured: nothing times the phases apart. The candidates are the record scan's per-line parse and the fold's statements (four per `file.registered` event, in one transaction per main-chain batch). The P8 row's instrumentation is what measures it.

## 2026-12-01 P8: the rebuild's phases are measured apart (items 8 and 76; runbook section 6)

**What.** `index::rebuild_timed` returns the events folded and a `Phases` (carry, scan, fold, sync, rename); `rebuild` keeps its signature over it. The scan and the fold run in one pass that interleaves them, so they are measured apart by timing the record iterator's `next` against `apply_batch`, which the design (item 76 as edited in 50d3ecc) names as the way to read the per-event cost off. `examples/index-rebuild.rs` prints the total and then the phases; `scripts/ci/bench-index.sh` reuses the chain under `TM_BENCH_CHAIN` when the directory holds a `record.json`, generates into it otherwise, and leaves it. The per-event cost is not reduced: the runbook row's condition (CI's margin under 60 s below 25 percent) is not met.

**Unverified in the sandbox.** The phases test in `index/mod.rs` links DuckDB; `bench-index.sh` runs on the host.

## 2026-12-01 P8: the static view's gap decisions, made in code with the design edited first (97042f8, c1a967f, 50d3ecc)

**What.** Item 79 (`tm-core`'s `view/` and `ops/view_export.rs`) and the action file's cross-check (items 88 and 90) are built against the design as edited on 2026-12-01. Where 11.20 or section 10 said nothing, the code chose, each choice listed here (rule 2 of the P8 brief):
- Item 1's `askama`, `pulldown-cmark`, and `ammonia` enter `tm-core`'s dependencies; `pulldown-cmark` with its `html` feature on, since the workspace pin turns default features off and the feature is its HTML renderer. `Cargo.lock` gains 69 crates (the HTML parser behind `ammonia` and its Unicode tables among them) and `deny.toml`'s allow list is extended with every new lock name (the P0 rule).
- Which strings go through the Markdown sanitizer (11.20: "every owner- or agent-written string"): a claim's sentence and qualifiers, a file's title, description, and source, and a review's note are rendered as CommonMark and cleaned by `ammonia` with images removed (a page loads no external resource) and links given `rel="noopener noreferrer"`; every other value from the record or a registered file (cells, paths, reasons, descriptions of steps, handles) is HTML-escaped as text. A single paragraph loses its `<p>` where it is shown inline.
- A number longer than 20 characters is displayed in scientific notation with at most 15 significant digits, the positional text in the cell's `title`; `tm-data` carries the positional form (11.6, ruling 32).
- `claims.list`'s verdict summary gains `error` (the `claim.checked` body's `{"code","message"}` or `null`), so an index, report, or file page shows an error verdict's code (G1, 7.3) without the whole body; `claims.show` already carried it.
- The claim page's `claims.citing_rows` call names the recorded verdict's first `against` entry as the version and its `key_map` as the keys (11.17: the pair the key map is filed under), is skipped when the current revision has no verdict or a null `key_map` (an error verdict, a qualitative claim), and the page leaves the claim itself out of "other claims citing these rows".
- A `claims.evidence` that fails with a catalog error (a cited version whose bytes are not on disk and not kept, `E3203`) does not stop the export: the page says the evidence could not be recomputed and names the error, and its `tm-data` entry's `result` is `{"error": <the 11.12 error object>}`; a non-catalog error (I/O, SQLite) still stops it.
- `tm-data`'s `params` lists a query's optional parameters as explicit `null`s under their section 10 names (`claims.list` with no filter is `{"ref_prefix":null,...}`) and is `{}` for a query that takes none, so the G9 parity test reads the parameters used rather than inferring them.
- The exporter iterates the handles the index page's `files.list`, `claims.list`, and `reports.list` results returned, and hands a report page its path from that `reports.list`, so every page makes exactly the calls 11.20 lists for it and the exporter makes none of its own.
- `flags.html` groups by `kind` (flags before labels) and then by name; the index shows the flags and links to it for the labels.
- `view.export`'s `E8001` covers a `DIR` that exists and is not a directory, or holds any entry other than an `audit/` directory (11.20 as edited).
- `Error::Render` is the Core's variant for a template that does not render; it carries no catalog code.

**Unverified in the sandbox.** Every `tm-core` test binary links DuckDB: `cargo check -p tm-core --all-targets --locked` is the check that ran, with `cargo clippy -p tm-core --all-targets --locked -- -D warnings`. The view's tests (`view/mod.rs`, `view/actions.rs`, `ops/view_export.rs`: the page set, the per-page query lists, escaping, G1's "holds" rule, `E8001`) are the owner's to run on the host.

## 2026-12-02 P8: ammonia 4.2.4 to 4.2.5 for RUSTSEC-2026-0533 (owner ruling)

**What.** `cargo deny check` failed on RUSTSEC-2026-0533: `ammonia` 4.2.4, mutation XSS through MathML and SVG integration points, patched in 4.2.5. Owner ruling: upgrade, no ignore entry in `deny.toml`. Item 1 names `ammonia` without a version, so the pin is the workspace manifest's alone: `Cargo.toml` pins `=4.2.5` and `cargo update -p ammonia --precise 4.2.5` changed that one lock entry (version and checksum); its 46 dependencies are unchanged and no name enters `deny.toml`'s list. The static view's sanitizer (`view/mod.rs`) is unchanged in configuration and now built as `sanitizer()`, so a test can hold the configuration to what the advisory needs absent: none of `math`, `svg`, `title`, `textarea`, `xmp`, `iframe`, `noembed`, `noframes`, `plaintext`, `noscript`, `style`, or `script` is allowed, and a nested MathML and SVG input comes out with none of those elements and no event handler attribute.

**Why.** D14's `cargo-audit` and `cargo-deny` checks exist to make exactly this a build failure; the view feeds owner- and agent-written prose through this sanitizer (11.20), so the patched version is the one to ship, and an ignore entry would record a known hole in the one sanitizing step the pages have.

**Unverified in the sandbox.** The new test links DuckDB with the rest of `tm-core`'s test binary; `cargo check -p tm-core --all-targets --locked` and clippy ran. `cargo deny check` is not installed here.

## 2026-12-02 P8 review M1: a refused page query is a `{query, params, error}` entry; the section says it is not available

**What.** Owner ruling on the p8-view review's M1 (reviews/2026-12-02-p8-view-design-decisions.md): keep embedding a refused query, and define it. 11.20 now states the error form of a `tm-data` entry: when a query a page makes is refused with a catalog error, the entry is `{"query","params","error"}` with `error` the 11.12 error object and no `result`; the page section that needed the result shows the code and says the section is not available, never an empty section; the export goes on. Section 10 states that a refused query returns the 11.12 error object and nothing else, which the CLI prints as its `--json`, so the G9 parity test compares the two. In code, `view::Call::result` is `Result<Value, Value>` and `to_json` writes `result` or `error`; the claim page's Evidence section reads "This section is not available: `claims.evidence` was refused with `E3203` (...)" in place of the step tables, and the recorded verdict stays. This supersedes the 2026-12-01 gap-decision bullet that wrote the refusal as `result: {"error": ...}`.

**Why.** A refused query returned no result, so the old shape was the builder's and had no CLI value to compare with (the review's M1); the error object is what the query returned, and both sides now embed or print it.

**Unverified in the sandbox.** The new `view_export.rs` test (`a_refused_query_is_an_error_entry_and_an_unavailable_section`: the table's file deleted and the parse cache emptied, so `claims.evidence` is `E3203`) links DuckDB; `cargo check`, clippy, and `cargo fmt --check` ran.

## 2026-12-02 P8 review M3: an outcome span's class names its check; a checks cell leads with holds only when every check holds

**What.** Owner ruling on M3: each outcome span's class names its check as well as its outcome, and on the index a claim's cell neither leads with "holds" nor uses the holds color unless every check on the claim holds. 11.20 now says so; `view::outcome_html` takes the check name and writes `verdict evidence holds`, `verdict assertion fails`, `verdict assertion not-checkable`, `verdict evidence error`; `view::checks_html` builds the one cell the index, report, and file pages show, a check that does not hold first, as `<span class="checks all-hold">` only when every check holds (a qualitative claim's one check is its evidence), else `checks not-all-hold`, inside which `style.css` withholds the holds color. The report page's column is headed "Evidence", not "Verdict". The claim page's "Recomputed now" line shows the recomputed assertion check alone (an error run shows the assertion check as `error` with its code): the run's combined outcome was an overall verdict word, which 11.20 now forbids.

**Why.** On the accepted case (evidence holds, assertion fails) the index led with a green "holds", and item 82's `holds_scan.rs` could not pair a word with its check from the class alone (the review's M3).

**Unverified in the sandbox.** The `view/mod.rs` unit tests of the two functions and the `view_export.rs` page assertions link DuckDB; `cargo check`, clippy, and `cargo fmt --check` ran.

## 2026-12-02 P8 review M2: section 9's `view.export` row names the exporter's two Record calls

**What.** Owner ruling on M2: section 9's `view.export` row lists, beside the read interface, the two Record calls the exporter makes, `Record::head()` for the chain head the pages and the action file state, and the copy of the last audit's report files from the record's `audit/` directory into `DIR/audit/`; 11.20 says the view module itself reads only through the read interface and that the two calls are the exporter's. No code change: `ops/view_export.rs` already makes exactly these two calls and `view/` makes none.

**Why.** The row said the only library calls were the read interface, and the code made two more (the review's M2); the design now states what the code does, and the alternative (an `audit.last` that returns the report's source path) would have put a record-directory fact into a read-interface result.

## 2026-12-02 P8 review M4: the audit report is linked only when the export holds it

**What.** Owner ruling on M4: no dead link. 11.20's `audit.html` row now says the page links the report only when the export holds it (`DIR/audit/` already had the two files, or the export copied them from the record's `audit/`); otherwise, as after `tm audit --out OTHER`, the page shows the report hash, says the report is not in this export, and links nothing; the index's last-audit line follows the same rule. In code the exporter, which does the copy and makes the Record calls (M2), hands `pages::index` and `pages::audit_page` a predicate (`pages::InExport`: a relative path is in `DIR` or in the record), and `AuditView::href` is `None` when it says no; the view module still reads only through the read interface. `copy_audit_report` is unchanged: it copies when the record has the files and `DIR` lacks them. The alternative the review offered, `tm audit --out` also writing the record's copy, was not taken: `--out` exists to keep a report out of the record.

**Why.** After `tm audit --out OTHER` the record holds no copy, the copy step found nothing, and the page linked a file that was not there (the review's M4).

**Unverified in the sandbox.** The new test `the_audit_report_is_linked_only_when_the_export_holds_it` (an audit with `--out` elsewhere, then one to the record) links DuckDB; `cargo check`, clippy, and `cargo fmt --check` ran.

## 2026-12-02 P8 review M5: every block of the claim page is bounded by `view.rows_per_page`

**What.** Owner ruling on M5: restore the limit the P1 view check set (docs/design/view-read-interface-check.md, finding 1); no block on the claim page may grow with the final row count beyond it. Section 10 and 11.20 were written first. `claims.show` takes `limit` (default `view.rows_per_page`) and returns each verdict as `{"event","at","key_map_count","body"}`, the body's `key_map` cut to its first `limit` tuples and `key_map_count` its true length (`null` for a `null` map); `key_map_hash` stays, so the whole map is still named. `claims.citing_rows` takes `ref` and `limit` in place of a version and a key list and returns `{"ref","revision","version","rows","row_count","limit"}`: the first `limit` key tuples of the current verdict's key map that another claim's key map also holds, in key map order, each with the other claims (the claim itself and grouped claims left out, 11.17), and the true count; it reads `claim_keys` in one self-join. 11.20 states the bound: the step tables through `claims.evidence`'s `limit`, the key maps through `claims.show`'s, the citing rows through `claims.citing_rows`'s, each with its true count, so the CLI's `--json` for the same query and parameters stays equal to the page's block. The claim page passes `view.rows_per_page` as every `limit`, makes the `claims.citing_rows` call on every claim (a qualitative claim's result has `version` `null` and no rows), and names `tm claim citing-rows <ref> --json` as the way to read the rest. No `revision` parameter: `claim_keys` holds one key map per `(ref, version)` pair, the latest check's (11.17), so a superseded revision's key map could not be answered from it; the result names the revision it answers for. This supersedes the 2026-12-01 gap-decision bullet that passed the key map as the keys and skipped the call for a claim without one.

**The bound.** Stated in 11.20 (the sentence before the review tick boxes) and in section 10's `claims.show` and `claims.citing_rows` rows: `view.rows_per_page` (default 500) per block; the rows the assertion names beyond the cap are bounded by the assertion (at most two).

**Why.** `claims.show` embedded every verdict's whole key map, one tuple per final row, and the page repeated it as the `keys` parameter, so a claim over a large final table embedded it twice with no cap (the review's M5).

**Unverified in the sandbox.** The fixture gained a third claim (C3, holding over the same two rows as C2) so the citing rows are not empty; the new test `the_claim_page_blocks_are_bounded_by_the_limit` and the updated page-set test link DuckDB; `cargo check`, clippy, and `cargo fmt --check` ran.

## 2026-12-02 P8 review M6: `E8001` is one condition, the output path exists and is not an empty directory apart from `audit/`

**What.** Owner ruling on M6: reword the `E8001` catalog row and section 9's condition to one condition that covers both cases. The catalog row (`crates/tm-formats/src/catalog.rs`) reads "output path exists and is not an empty directory"; section 9's `view.export` Errors column reads "`E8001` output path exists and is not an empty directory: a file at the path, or a directory holding any entry other than an `audit/` directory (absent, or `audit/`-only, is accepted)"; `docs/errors.md` is regenerated from `build.rs`. `check_dir` is unchanged in behaviour: both of its returns were already this one condition. This supersedes the 2026-12-01 gap-decision bullet's two-case wording.

**Why.** Under the 2026-11-27 one-condition rule (11.12) "output directory not empty" named one case and the code used the code for two (the review's M6); the row now states the condition the code is used for.

**Verified.** `cargo test -p tm-formats --locked` (the catalog round-trip among them) and `python3 -I reference/formats/test_formats.py` pass; clippy and `cargo fmt --check` ran; `scripts/ci/spec-drift.sh` with `TM_ERRORS_OUT` runs at the end of this batch.

## 2026-12-02 P8 review M7: a sanitized link keeps only an `http`, `https`, or `mailto` URL

**What.** Owner ruling on M7: sanitized links keep only `http`, `https`, and `mailto` URLs; a relative, `data:`, or `javascript:` URL is dropped and the link text kept. 11.20 says so in one sentence; `view::sanitizer` sets `ammonia`'s `url_schemes` to the three and `url_relative` to `Deny`, under which a denied URL loses its `href` and the `<a>` keeps its text with no target (probed in a throwaway crate against ammonia 4.2.5 and pulldown-cmark 0.13.6 in the sandbox). The test `links_keep_only_http_https_and_mailto_urls` has one case per scheme the ruling names and one each for a protocol-relative, root-relative, plain relative, fragment, upper-case `javascript:`, and `ftp:` URL, and holds the scheme set to the three.

**Why.** The old configuration left relative URLs to ammonia's pass-through default, so `[x](//host/p)` survived as a navigating link, and the `data:` case the earlier ruling named was untested (the review's M7); no owner prose needs a relative link, since the pages' own links are the exporter's.

**Unverified in the sandbox.** The test links DuckDB with the rest of `tm-core`'s test binary; the behaviour it asserts was reproduced outside the crate with the same library versions.

## 2026-12-02 P8 review M8: `audit.html`'s block follows 11.20's escaping rule

**What.** Owner ruling on M8: `audit.html`'s embedded block follows the `tm-data` rule as this branch states it. Item 80 now says the block is the report object itself (not 11.20's list of calls), written under 11.20's escaping rule; `audit::html` writes it through `view::script_json` (every `<`, `>`, and `&` as a `\u` escape) in place of the P7 `</` to `<\/` replacement. A unit test (`the_audit_page_block_is_the_report_object_under_the_escaping_rule`) feeds a report whose message holds `</script><script>`, `&`, and `<!--`, and whose path holds markup, and checks the block has no raw character, decodes to the report, and the cells are escaped.

**Why.** The export copies `audit.html` into `DIR/audit/`, so one page of the export disagreed with the rule the branch states for every `tm-data` block (the review's M8); the layout stays the report object, which is what that page's data is.

**Unverified in the sandbox.** The test links DuckDB with `tm-core`'s test binary; clippy and `cargo fmt --check` ran.

## 2026-12-02 P8 review N2: the escaping test's fixture carries markup in a sentence, a column name, a review note, and a title

**What.** Owner ruling on N2: add markup to the fixture wherever the design allows that text, and assert each reaches every page escaped. The `view_export.rs` fixture now has a title and C1's sentence and review note holding a `<script>` element (owner prose, rendered as Markdown and sanitized, so the element is dropped and the rest, `<em>table</em>`, `<em>fine</em>`, stays), and a third table column named `note<b>` (a column name is text, escaped as `note&lt;b&gt;` in the step tables' heads and the parse spec's list). A column name with markup is a legal header: 11.7 and `tm-files`' parse put no rule on a header's characters beyond matching the spec, and the Checker double-quotes every identifier (`tm_duckdb::quote_ident`), so it is in. The test asserts the raw forms on none of the eight pages (`flags.html`, `audit.html`, and `claims/C3.html` now included in the sweep) and the escaped or sanitized forms where each value is shown. A `<b>` in a Markdown field would survive, since `b` is in ammonia's allow list, so the Markdown fields carry a script element instead and the plain-text column name carries `<b>`.

**Why.** Until item 82's scenario tests exist this test stands for 11.20's rule; it would not have caught raw markup in a sentence, a column name, a review note, or a title (the review's N2).

**Unverified in the sandbox.** The test links DuckDB; whether `note<b>` passes `table.spec` and the Checker is the host run's to confirm (the reasoning above is from reading `parse.rs` and `translate.rs`). Clippy and `cargo fmt --check` ran.

## 2026-12-02 P8 review N1: the report page renders both drift columns as sanitized Markdown

**What.** Owner ruling on the review's Nits as listed: N1, the report page rendered the recorded sentence as Markdown and the current text as escaped plain text, so the two columns a reader compares for drift rendered differently. 11.20's report row now says both are rendered as Markdown through the sanitizer; `SpanView::text_html` is `markdown_inline` of the scanned text.

**Why.** Both strings are owner-written; a `*X*` in one column beside a raw `*X*` in the other reads as drift that is not there.

**Unverified in the sandbox.** The page test links DuckDB; clippy and `cargo fmt --check` ran.

## 2026-12-02 P8 review N3: `bench-index.sh` checks a reused chain's size

**What.** N3: with `TM_BENCH_CHAIN` set, `bench-index.sh` reused whatever chain the directory held without checking that it holds `EVENTS` events. Item 8 now says the script fails when the folded count the runner prints differs from `EVENTS`; the script captures the runner's output (still shown, through `tee`), reads the count off its `index-rebuild: N events folded` line, and compares it when the variable is set. CI never sets the variable, so its result is unchanged.

**Why.** A host run against a smaller chain passed the budget trivially (the review's N3).

**Verified.** `bash -n` on the script and the `sed` extraction on a sample line; the script itself runs on the host.

## 2026-12-02 P8 review N4: the rebuild's phase timing is always on

**What.** N4, recorded as the review asks and with no code change: `index::fold_after` calls `fold_after_timed`, so every rebuild and every incremental `sync` takes two `Instant::now()` per event, and `bench-index.sh` measures the instrumentation with the rebuild. Against about 27 microseconds per event in CI the cost is noise [likely; a monotonic clock read is well under a microsecond]. The timing moves behind a flag only if the bench moves (the runbook row's condition: CI's margin under the 60 s budget below 25 percent).

## 2026-12-02 P8 review N5: ticks for earlier chain heads stay in the browser

**What.** N5: 11.20 gains the sentence that ticks made against an earlier chain head stay in the browser's local storage under that head until cleared there, and that an export at a new head neither reads nor removes them. No code change: `static/actions.js` keys ticks by `tm-actions:<chain_head>` and clears only the current head's key.

**Why.** The behaviour was unstated; a reviewer who exports twice should know the old ticks are still there and harmless.

## 2026-12-02 P8 review N6: an emphasized cell keeps the positional text

**What.** N6: a number longer than 20 characters was shown at 15 significant digits in every cell, emphasized assertion cells included. 11.20 now says an emphasized cell (one in a row or column the assertion names) keeps the positional text; `view::typed_cell` takes the cell's emphasis and `typed_table` passes it (the column's or the row's), so scientific notation stays for the other cells and `tm-data` carries the positional form as before (11.6; ruling 32).

**Why.** A reviewer comparing an emphasized cell with a 34-digit `expected` by eye saw a rounded value (the review's N6).

**Supersession (added 2026-12-02, the re-audit's N11).** This entry changes the 2026-12-01 gap-decision bullet on scientific notation ("A number longer than 20 characters is displayed in scientific notation with at most 15 significant digits, the positional text in the cell's `title`; `tm-data` carries the positional form (11.6, ruling 32)"): that bullet applied to every cell, and it now applies to every cell that is not emphasized; an emphasized cell keeps the positional text. The rest of the bullet (the 20-character threshold, the 15 significant digits, the positional text in `title`, `tm-data` positional) stands.

**Unverified in the sandbox.** The two unit tests link DuckDB with `tm-core`'s test binary; clippy and `cargo fmt --check` ran.

## 2026-12-02 P8 review N7: `params` holds every parameter, `null` when not given

**What.** N7: 11.20 said `params` holds "the parameters used"; the pages write every optional parameter as an explicit `null`. The sentence now reads "every parameter of the query under its section 10 name, `null` for one not given, and `{}` for a query that takes none", which is what the pages do; `view::Call::params`'s doc says the same. No code change. The 2026-12-01 gap-decision bullet on explicit nulls stands and is now the design's text.

**Why.** The G9 parity test reads the parameters off the entry; stating every parameter leaves it nothing to infer (the review's N7).

## 2026-12-02 P8 re-audit N8: `claims.citing_rows` does not apply to a grouped subject claim

**What.** Owner ruling on the re-audit's N8 (reviews/2026-12-02-p8-view-reaudit.md): a grouped subject claim's key map holds `by` tuples, not row keys, so they must not be matched against other claims' row keys. Section 10's `claims.citing_rows` row, written first, gains `applies`: `false` for a claim whose own current revision's steps hold a `group`, with `version` `null`, `rows` `[]`, and `row_count` 0, since the query does not apply to it; `true` for every other claim, one with no key map included. 11.20's claim row says the section states that the query does not apply to a grouped claim and never shows an empty list that would read as no other claim citing these rows. In code `read/claims.rs` applies `has_group` to the subject's current revision before the self-join and skips the join when it holds; `pages.rs` carries `citing_applies` and `claim.html` shows the not-applicable text in place of the list. The listing rule for the other claims (11.17) is unchanged.

**Why.** The join matched a grouped subject's `by` tuples against other claims' row keys for the same version, and section 10 called the result "rows another claim cites", which a `by` tuple is not (the re-audit's N8); an empty list would have read as a finding. This is the symmetric rule to 11.17's listing rule for the other claims. No 2026-12-01 gap-decision bullet is changed: the citing-rows bullet was superseded by M5's entry, and the grouped-subject case was not in it.

**Unverified in the sandbox.** The test `a_grouped_claim_gets_no_citing_rows_and_the_not_applicable_text` (a fourth claim grouping `F1@v1` by `gene_id`, so its `by` tuples equal C2's and C3's row keys) links DuckDB; `cargo check -p tm-core --all-targets --locked`, clippy, and `cargo fmt --check` ran.

## 2026-12-02 P8 re-audit N9: the index and file pages head the checks column "Checks"

**What.** Owner ruling on the re-audit's N9: `index.html` and `file.html` headed the one cell that lists a claim's checks "Verdict"; both now read "Checks", the cell's class. 11.20 names no heading, so no design edit; the page test asserts the heading on both pages and that neither has a column headed "Verdict". No `view_export` assertion matched the old heading.

**Why.** 11.20 says a claim has no overall verdict word (M3); a column headed "Verdict" named one over a cell that lists two checks (the re-audit's N9).

**Unverified in the sandbox.** The page test links DuckDB; `cargo check -p tm-core --all-targets --locked`, clippy, and `cargo fmt --check` ran.

## 2026-12-02 P8 re-audit N10: 11.20's one-cell sentence names the index and the file page, not the report page

**What.** Owner ruling on the re-audit's N10: 11.20's one-cell sentence listed "a report page" among the pages where one cell lists a claim's checks, but the report page shows the two checks in two columns, each headed with its check ("Evidence", "Assertion"). The sentence now names the index and a file page and says the report page uses two columns. The report page is unchanged; the owner's choice was the wording, not the one cell.

**Why.** The sentence and the page disagreed (the re-audit's N10); the report row's own text already said "evidence outcome, assertion outcome", and each column head names its check, so the M3 rule that no outcome word appears without its check holds there without the cell.

## 2026-12-02 P8 re-audit N12: item 83's `claim show`, `claim evidence`, and `claim citing-rows` need `--limit`; recorded for the CLI half

**What.** Owner ruling on the re-audit's N12: not built here, since it is the CLI half's (p8-cli). Section 6 of docs/design/runbook-to-p1.md gains one row: item 83's `claim show REF`, `claim evidence REF`, and `claim citing-rows REF` carry no `--limit`, while section 10 gives the three queries `limit` (default `view.rows_per_page`) and every claim page passes it as an explicit `params.limit` (11.20); the fix is `[--limit N]` on the three verbs, default `view.rows_per_page`, with the G9 parity test passing each `tm-data` entry's `params.limit`, so the test can run with a non-default `view.rows_per_page`. Item 83 is not edited in this branch; the row says it is edited when the verbs are built. No code change.

**Why.** The G9 parity test compares a page's block with the CLI's `--json` for the same query and parameters (11.20); without `--limit` the CLI could only reproduce a page exported under the default setting (the re-audit's N12).

## 2026-12-03 P8 (p8-cli): section 12 and item 83 gain the verbs and flags the read interface needs, written into the design first

**What.** Before any CLI code, section 12 and item 83 are edited for the choices the CLI could not be written without (rule 2 of the P8 brief), each a design edit and no code:
- `tm table` gains `describe` and `preview --steps FILE`, which item 83 already had and section 12 did not (runbook section 6, "Section 12 lacks `table describe` and `table preview --steps`").
- `tm report` gains `list`, `reports.list`: section 10 lists the query, the index page calls it (11.20), and G9 says every query in the list has a CLI subcommand, but neither section 12 nor item 83 gave it a verb, so the G9 parity test could not run over the index page's `reports.list` entry. The design did not decide this; it is decided here with the owner's standing rule (G9).
- `claim show`, `claim evidence`, and `claim citing-rows` take `--limit N`, default `view.rows_per_page` (the runbook section 6 row of 2026-12-02, N12, now done), and `claim list` and `file list` spell out their section 10 filters as flags.
- `file rows` (and `table preview` without `--steps`) takes `CITED...`: a version handle for a row range (`--start`, 0-based, default 0; `--limit`, default `view.rows_per_page`) or the 11.23 `cells` spelling for rows by key, every argument naming one version, with `--columns COL,...`. Section 10 gives `files.rows` "key values or row range, columns" and no spelling; reusing 11.23's `#<column>=<value>` form adds no second syntax for a key.
- `status --flags` takes `flags.list`'s two filters (`--name`, `--subject`) and, being a read-interface query, takes no lock and reads nothing in; section 12's row says so.
- A hidden `probe-child` verb is the rename probe's second process (item 74 said the `tm` binary acts as the probe child at P8 and named no verb).
- Item 83 states what `--json` prints for a read-interface verb: the query's result, equal to a page's `tm-data` entry for the same query and parameters (11.20, G9).

**Why.** Rule 1 of the brief: the design decides and code follows, so each gap is closed in the design before `tm-cli` exists. `files.bytes` (section 10, owner only) still has no verb: section 12 and item 83 name none, no page calls it, and adding one is not a gap the G9 parity test meets; reported, not built.

## 2026-12-03 P8 (p8-cli): `--cited-keys` is dropped; a `cells` citation with several tuples repeats `--cited`

**What.** 11.23's CLI spelling no longer mentions `--cited-keys`: a `cells` citation with more than one key tuple repeats `--cited HANDLE#<column>=<value>...` once per tuple, and no key-list file exists (`docs/spec/formats.md` mirrored). The runbook section 6 row ("`--cited-keys` is in 11.23 but not item 83, and its file format is undefined") is done by dropping it, the row's second option.

**Why.** Item 83 never listed the flag and nothing else named its format; defining one would add a fifth owner-written file format (steps, assertion, action file, checksum list) for a case the repeated form already covers, and the fixture's ten claims need at most one tuple. A claim over many rows is written with steps, whose key map names the rows (11.17), not with a hand-typed key list.

## 2026-12-03 P8 (p8-cli): three Core additions the CLI needed, made in code and logged here

**What.** `tm-core` gains three things item 83's CLI could not be written without, none of which changes a stored format or a section 9 or 10 result:
- `tm_core::api`, a module of re-exports (the handles and enumerations the operations and the read interface take, `Registration`, `Compared`, `ReviewOutcome`, `LockHolder`, `SourceKind`, `TypedValue`, `serde_json::Value`, and `tm_fsfacts::probes::rename_probe_child`), plus `Gate` beside `Code` at the crate root. Rule 4 of the P8 brief (4.2 rule 3) has `tm-cli` call no library but `tm-core` and `tm-owner-cap`; without the re-exports the CLI would name `tm-formats`, `tm-files`, `tm-claims`, `tm-record`, and `tm-fsfacts` to spell the Core's own argument types. Nothing is defined in the module.
- `read::files::rows_from_cli`: `files.rows` from item 83's `CITED...` spelling (a version handle for a row range, the 11.23 `cells` spelling for rows by key), parsed against the version's parse spec. The CLI holds no logic and reads no spec, so the spelling is the Core's to parse; mixing the two forms, or naming two versions, is `E6007` (the whole argument list is one malformed citation of one table's rows).
- `audit::Report.errors`: one `FormatError` per integrity finding (`E2101`, `E2102`, `E2103`, by `FindingKind::code`) and per hash mismatch (`E3401`, naming the path, the observed and expected fingerprints). Section 9's audit row lists these codes as what the audit reports, and the Verification Plan's error-code test requires every gate A code to be produced by a test; before this, no code constructed `E3401` or `E2101` at all, so the test could never pass. `audit.json`'s shape (item 80) is unchanged; the `tm audit` text prints the errors and its `--json` carries them beside the report.

**Why.** Rule 2 of the brief: a decision the design does not make is logged with the code. None reopens a settled decision; each is the smallest addition that lets the CLI stay thin (rule 4) and the error-code test be true.

**Unverified in the sandbox.** Every `tm-core` test binary links DuckDB; `cargo clippy -p tm-core -p tm-cli --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): the CLI's gap decisions, made in code (items 83 to 85)

**What.** `crates/tm-cli` (the `tm` binary) is built against the design as edited on 2026-12-03 (240037d, d06d103). Where item 83 said nothing, the code chose, each choice listed here (rule 2 of the P8 brief):
- Exit codes: 3 for `E2201` (the lock not acquired: a live holder outlived the wait), 4 for `E2101`, `E2102`, `E2103` and for a `tm audit` whose integrity list is not empty (the report is still written and printed), 2 for every usage fault clap or the verb finds (a `--since` that is neither `LAST` nor an event ID; a `--state` or `--kind` value outside its enumeration; a `table spec` whose format cannot be told), 1 for every other refusal. A refusal that is not a catalog error (I/O, SQLite, DuckDB, a template) also exits 1, prints its message on standard error, and prints nothing on standard output: item 83 lists five exit codes and the brief says every exit code comes from that list, so no sixth is added.
- `--json` on a refused command prints the 11.12 error object on standard output (section 10, for read verbs; applied to every verb so one rule holds) and the message on standard error. A read verb's `--json` is the query's result unchanged (item 83 as edited); an owner verb's `--json` is a small object naming what was written (handles, event IDs, the verdict without its key map, the flags), its shape the CLI's rendering and no record format.
- The lock: a command waits for a live holder as long as it lives, printing the holder and the time until a takeover is allowed on each poll (3.1's message), and takes over a stale one; `tm lock break` is the one command that gives up on a live holder (`E2201`, exit 3) after one takeover period.
- `tm apply`: the plan's lines go to standard error, the confirmation is a `y` or `yes` line read from standard input (so a test or a script pipes it), a declined confirmation applies nothing and exits 0 (a successful no-op; no catalog code names it), and an item that sets an override without `--yes-override` is a usage fault (exit 2), unreachable in gate A, whose only action is `claim.review`.
- `tm file keep` above `keep.warn_mib` asks on standard input before keeping the bytes (5.5's confirmation prompt) and, declined, keeps nothing and exits 0.
- `tm table spec`: the format is `--format` or the file's extension (`.tsv`, `.tab`; `.csv`; `.parquet`, `.pq`), else a usage fault; the delimiter is `--delimiter` or the format's usual one (tab, comma); `header` is true unless `--no-header`; `nan` and `inf` are `missing` unless given (11.6: a value only when the spec maps them so); `--missing COL:TOKENS` lists tokens for one column and `--missing TOKENS` for every column, the first `:` deciding which when its prefix names a column of `--types`; a `dec` column's `scale` is left to `table.spec`, which measures it (item 47).
- `tm doctor` exits 0 whatever it finds; its report says `ok` or `problems found` and lists each probe, so a script reads the result, not the exit code.
- `tm init` and `tm doctor` run item 30a's rename probe with `std::env::current_exe()` as the child, invoked as `tm probe-child` (item 83 as edited).
- The crate depends on `serde_json` beside `clap`, `mimalloc`, `tm-core`, and `tm-owner-cap`: the Core's results are `serde_json::Value`s and rendering them is the CLI's job; rule 4's "library" is the design's five libraries and shared crates, none of which the CLI names.
- `mimalloc` is the global allocator, as the P0 spike chose for the musl binary (NFR Portability).

**Why.** Rule 2 of the brief; each choice is the smallest that lets the command be used from a script (exit codes and `--json`) and from a terminal (prompts) without the CLI deciding anything the Core owns.

**Unverified in the sandbox.** `crates/tm-cli/tests/cli.rs` and `tests/error_codes.rs` link DuckDB through the binary; `cargo clippy -p tm-cli --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran. `cargo deny check` is not installed here; `deny.toml`'s allow list gains the 22 new lock names (the P0 rule).

## 2026-12-03 P8 (p8-cli): `fixtures/expected.json` is filled from the README's answers; its `verdict` is the two 7.3 outcomes

**What.** Item 82a leaves `expected.json`'s `verdict` member's form unstated (`{"claims":{"<n>":{"verdict","flags"}}}`). It is `{"evidence","assertion"}`, the two outcomes of the recorded `claim.checked` (`assertion` `null` for a qualitative claim, 7.2), and `flags` is the list of 5.6 names open on the claim after `tm claim add`: `promoted, not reviewed` on every claim and `assertion fails` on C2. The file is written from `fixtures/README.md`'s stated answers (nine hold, C2 fails), not from a test's output, as item 82a requires; `register_and_claim.rs` and `tests/cli.rs` assert that the fixture reproduces it. The README's paragraph on the file says so.

**Why.** A claim has two checks and no overall verdict word (11.20); a single `verdict` value would have had to be one of them or an invention.

## 2026-12-03 P8 (p8-cli): the licenses (item 97) are MIT for the code and CC0 1.0 for the specifications

**What.** `LICENSE` is the MIT License, copyright 2026 Timothy Stephens; `docs/spec/LICENSE` dedicates the four specifications to the public domain under CC0 1.0 Universal, by its short notice with the link to the legal code, and says the dedication covers `docs/spec/` alone. Item 97 says "permissive, code" and "public domain dedication" and names neither text; the two chosen are the common ones for each purpose and both are on `deny.toml`'s license allow list. The owner decides the texts; both files are one edit to replace.

**Why.** Item 97 is a P8 item and a repository without a license file ships nothing; the choice is recorded so the owner sees it was made here.

## 2026-12-03 P8 (p8-cli): `tm audit` reports a torn tail its own lock truncated under `E2101`

**What.** `audit::Report.errors` (the entry of 2026-12-03 above) also carries `E2101` when the audit's lock truncated a torn tail beyond `HEAD.offset` at acquisition (`Locked.read_in.torn_tail`, 3.1): the message names the segment, the offset, and the bytes dropped, and the chain carries `chain.torn_tail_truncated` as before. `verify` runs after the truncation, so without this the audit could never report the torn tail section 9's audit row and CUJ 8 say it reports, and no code anywhere constructed `E2101`, which the Verification Plan's error-code test requires of every gate A code. `audit.json` is unchanged; the scenario `audit_tampering::torn_tail_beyond_head_is_truncated_at_lock_time_and_recorded` asserts the code.

**Why.** 11.12's one-condition rule: `E2101`'s row is "torn tail", and a torn tail found and truncated by the audit's own lock is that condition, reported rather than refused, as 3.1 has it.

## 2026-12-03 P8 (p8-cli): `tm audit` verifies before the lock and stops with its report on any finding but a torn tail (owner ruling 1)

**What.** `audit::audit` runs `Record::verify` first, read-only and before `Core::lock`. A finding other than `torn_tail_beyond_head` ends the audit there: `audit.json` and `audit.html` are written with `integrity` naming each finding and its code (`E2101`, `E2102`, `E2103` by `FindingKind::code`; the entry gains `"code"`), `files`, `verdicts`, and `open` empty, `Report.event` is `None` (no `audit.completed`), `Report.errors` carries one error per finding, and `tm audit` exits 4 and says no lock was taken. With a clean record, or a torn tail alone, the audit takes the lock (which truncates the tail, 3.1), verifies again under it (a finding there stops it the same way, the lock released with its queued events as their own batch, item 75), and runs as before; the truncated tail is reported under `E2101` as the entry of 2026-12-03 above has it. Section 9's audit row, item 80, and item 82 were edited first (ab99a79). Every `audit_tampering.rs` case now asserts the report names it with its code, that `HEAD` is byte-for-byte as the tamper left it (a lock would rewrite its epoch), and that no event was recorded; `head_offset_mismatch` included; no case accepts a refusal. The CLI's exit 4 test asserts the report path exists and `event` is null.

**Why.** The previous build let `tm audit`'s own lock and index catch-up refuse with `E2103` before the report was written, so three item 41 cases were met by a refusal and `head_offset_mismatch` always was; CUJ 8 and the Verification Plan's record row want each case reported by name. Verification needs no lock (it reads committed bytes and `HEAD`), and writing `audit.completed` onto a record whose chain or kept objects failed verification would put an event on a record the audit has just declared untrusted. A torn tail is excluded because 3.1 defines it as uncommitted bytes the next lock truncates, which a concurrent writer can leave at any moment, so a read-only pass that stopped on it would refuse a healthy record.

**Unverified in the sandbox.** Every `tm-core` test binary links DuckDB; `cargo clippy -p tm-core -p tm-cli --all-targets --locked -- -D warnings`, `cargo check --workspace --all-targets --locked`, and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): no gate A code is exempt from the error-code diff; `E2003` and `E2008` are produced by tests (owner ruling 2)

**What.** The host's first run of the error-code diff named 25 of 58 gate A codes as never produced. The cause was not 25 gaps: `cargo test --workspace` stops at the first failing test binary, and the `tm-cli` and scenario failures left `tm-core`, `tm-files`, `tm-formats`, and `tm-record` unrun, so their codes never reached the log. The Verification Plan's Error codes row (9032fa3) and both `cargo test --workspace` steps of `ci.yml` now run with `--no-fail-fast`. Two codes had no test or CLI path at all: `E2003`, filesystem unsuitable, is produced by a `tm-core` unit test that runs item 74's `check_record_filesystem` with `false` as the rename probe's child, the probe's failure the row names; `E2008`, a record whose `format` is above this binary's, was already produced by `tm-record`'s and item 73's unit tests and gains a CLI test that raises `record.json`'s `format`, reads through `tm settings show`, and is refused on `tm settings set`. `error_codes.rs` holds no exemption list; the row says one would be read from the row itself were a code ever to need a CI job.

**Why.** Ruling 2: no code is exempt silently. `tm init` on the CI NFS loopback export would not produce `E2003`: NFSv4 supports exclusive create and a rename on one client is visible to that client's second process, so both probes pass there and the owner's first option (the NFS job's log) would have fed nothing; a unit test that makes the probe fail is the one producer that runs on every host.

**Unverified in the sandbox.** Both tests link DuckDB; `cargo clippy -p tm-core -p tm-cli --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): `settings.show` returns the effective value; the index page marks a defaulted one (owner ruling 1)

**What.** Section 10's `settings.show` row and 11.20's `index.html` row were edited first (0e237f1). `Settings::show` already returned the effective value (`Settings::get`: the stored value, else the 11.19 default, else `null`) with `set_by` `null` while unset; it is unchanged. The index page's rendering changes: a defaulted value is followed by ` (default)`, `unset` is shown only for a `null` value, a missing default reads `none` (it read `unset`), and the set-by cell is blank when no event set the key (it read `default`). The export test asserts the `settings.show` entry and both rendered rows (`view.rows_per_page`, `keep.budget_mib`); `settings_show_set_and_unset` asserts the default and a `null` `set_by` before the set, the set value and its event after, the default again after the unset, and `null` throughout for a key with no default. The CLI's `--json` is `settings_show` unchanged, so it still equals the page's `tm-data` entry.

**Why.** The P7 page code and the P8 CLI test both read a `null` `value` as "unset" while the Core returned the default; the design said neither. The owner ruled for the effective value: a reader of the index page wants the value in force, and `set_by` already tells whether an event set it.

**Unverified in the sandbox.** The export test and the CLI test link DuckDB; `cargo clippy -p tm-core -p tm-cli --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): `tm audit` opens without the index catch-up and resolves `--since` under the lock (owner ruling 2)

**What.** The path from `tm-cli`'s `main` to `audit::audit` was read: `commands::audit::run` → `commands::open` → `Core::open` → `Project::open` (reads `.toulmin/project.json`, the binding, and `record.json`, none of them the chain) → `Core::with_project` → `index::open` (`PRAGMA integrity_check`) → `index::sync(NotHeld)`, which reads `HEAD` and checks that the last folded event is still at its recorded position; a tamper that shifts offsets (a removed line, a changed length) fails that check and triggers a rebuild, which replays the chain, and the scan surfaces the short batch as `E2103`, so `Core::open` refused before the audit's verification. Section 9's audit row and item 80 were edited first (e6d1994). `Core::open_unsynced` skips that catch-up; `tm audit` (not `tm audit last`, a read of the index) opens with it, verifies, and, on a record that verified, takes the lock, which brings the index to the head (`Locked::new`), reloads the settings, and resolves `--since` there, so `E7201` is raised only on a record that verified and a stopped audit's report carries `since` `null`. The lock options (heartbeat, takeover) are read from the settings the index held before the lock, as every command reads them before it holds the lock. A CLI test removes a line from a segment, runs `tm audit --out DIR`, and asserts exit 4, the report under `DIR/audit/` naming `segment_line_removed` with `E2103` in the JSON and on the page, `files` and `verdicts` empty, `HEAD` and the segment byte-for-byte as the tamper left them.

**Why.** Ruling 2: nothing that needs a sound chain runs before the verification. Every other command wants the open-time catch-up (it serves reads from the index); the audit is the one command whose job is to say whether the chain is sound, so it must not depend on folding it first.

**Unverified in the sandbox.** The CLI test links DuckDB; `cargo clippy -p tm-core -p tm-cli --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): a setting reads as its effective value for every reader; after an unset exactly as never set (owner ruling, item 1)

**What.** Section 10's `settings.show` row and 11.19 were edited first (96fb058). `Settings::load` kept the row `settings.unset` leaves (11.17: `value` `NULL` beside the unset event) as a found key, so `Settings::get` returned `None` for it instead of falling through to the 11.19 default, and `set_by` returned the unset event; `settings.show` then read `value` `null` with `set_by` the unset event, which the host's `settings_show_set_and_unset` run showed. Every other reader of a setting goes through the typed accessors (`int`, `u64_or`, `bool_or`, `str`, `list`), and each carries a fallback equal to its row's 11.19 default (`rows_per_page` 500, `hashing.inline_threshold` 64, `hashing.threads` 1, `hashing.bandwidth_mib` 0, `hashing.trust_ctime` true, `lock.heartbeat_seconds` 5, `lock.takeover_seconds` 300, `checker.memory_limit_mib` 2048, `checker.call_seconds` 30, `manifest.ignore` and `harness.env_vars` their default lists), so after an unset each used the right value by that fallback and none failed; `keep.budget_mib` and `checker.temp_directory` have no default and read as unset either way. `load` now takes only rows that hold a typed value, so an unset key is absent from `Settings` and every reader, `settings.show` and `settings.changed`'s `previous` included, sees it as never set. A unit test loads a set row and an unset row from the `settings` table and asserts each reader; `view_export.rs` exports the view with `view.rows_per_page` at 1 and again after the unset and asserts the claim page's cap text and query limits, the index page's settings row, and the embedded `settings.show` entry read the default with no `set_by`.

**Why.** Ruling: after an unset the value is the 11.19 default and `set_by` is null, exactly as for a key never set, for every reader. The per-reader fallbacks hid the bug everywhere but `settings.show`; the one fix in the loader removes the dependence on them staying equal to the table.

**Unverified in the sandbox.** Both tests link DuckDB; `cargo clippy -p tm-core --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): the CLI audit test edits the table a claim cites by key; the fixture keeps no bytes (item 2)

**What.** `audit_reports_zero_differences_twice_and_audit_last_reads_it_back` edited `de.tsv` alone and looked for a verdict changed by data. No registered file of the fixture has kept bytes: `Project::fixture()` (and the scenarios' `Fx::with_claims`) runs no `tm file keep`, and `claim.add` keeps nothing (6.2: the first promotion citing a version, or `tm file keep`, keeps it). `de.tsv` (`F1@v1`) is cited whole by C1 to C6, with steps, and 7.3's whole-file cell for "disk differs" holds against the pinned version; the assertion is re-run on the pinned version, which the Checker reads from the parse cache (item 48, keyed by the version's fingerprint and the spec's; 11.17 and section 10 name the cache as what `claims.evidence` recomputes from, and item 80 names a changed parse cache as a `data changed` cause), so no verdict changes and the mismatch is reported under `E3401` with the six dependents. For a `cells` claim on a file whose bytes are not kept and whose disk content differs, 7.3's cell is `not checkable` plus the flag: the audit records `evidence` `not_checkable` (the re-hash at check time decides "disk differs"), the assertion still re-run on the pinned version from the parse cache, and the verdict change is reported with cause `data changed`; that is the design's cell, not an old verdict, so nothing in the code changed. The test now edits `de.tsv` and asserts no verdict change and the `E3401` with its dependents, then edits `samples.tsv` (`F2@v1`, cited by key by C10 and whole by C7) and asserts C10 alone changes, with cause `data changed`, `evidence` `holds` to `not_checkable`, and `assertion` `holds`, as the scenario `verdict_data_changed` does.

**Why.** Item 82 as edited (ab99a79) states both halves: a table cited whole changes no verdict and is reported under `E3401`; a table cited by key whose bytes are not kept is the path to `not_checkable` and `data changed`.

**Unverified in the sandbox.** The test links DuckDB; `cargo clippy -p tm-cli --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): `tm-files`' fixture test checks `expected.json`'s P8 shape instead of the P3 stub (item 4)

**What.** `fixture_specs_steps_assertions_and_citations_are_well_formed` asserted that each claim's entry in `fixtures/expected.json` is `null`, "a stub until P8". Item 82a says P3 writes the stub and P8 fills it from the README's answers, which this branch did (the entry of 2026-12-03 above, `fixtures/expected.json is filled from the README's answers`), so the fixture is as the design has it at P8 and the test's assertion was the P3 condition. The test now holds each entry to item 82a's shape: `verdict.evidence` an outcome, `verdict.assertion` `null` for a qualitative claim (read from the claim's `--kind`) and an outcome otherwise, `flags` a list of names with `promoted, not reviewed` among them. The fixture is unchanged and passes every other rule the test checks.

**Why.** The fixture must stay well formed under every rule the test checks, and the rule that stopped being true at P8 is the stub, which the design itself retires at P8.

**Unverified in the sandbox.** `crates/tm-files/tests/files.rs` links DuckDB through `tm-duckdb` (the parser); `cargo clippy -p tm-files --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): `E5001` is named in the Verification Plan's Error codes row as not produced by any test; `error_codes.rs` reads the name from the row (owner ruling, item 3)

**What.** The host's error-code diff named `E5001` as the one gate A code never produced. Every `E5001` site was read: `tm-checker`'s engine wrapper (every DuckDB failure: open, register, query with its `checker.call_seconds` interrupt, facts), the result readers (a column of the wrong type), `run.rs`'s guards (engine not open, a translator statement missing, `rank` or `join` or `group` returning a shape the translator never produces, an assertion with `steps` null and no `cells` citation), `table.rs` (a parse-cache batch lacking a spec column or holding the wrong Arrow type; Arrow refusing an encoded batch), and the assertion evaluators (an observed value that does not match the assertion's kind). No claim input makes the Checker itself fail deterministically: the SQL is the translator's over columns the Checker encoded, the time and memory limits are machine-dependent, and the parse cache is keyed by the spec whose columns it is checked against. The one input that reaches an `E5001` without an engine fault is a `quantitative` or `mixed` claim with an assertion, `steps` null, and no `cells` citation (`tm claim add --cited F1@v1 --assert count.json` without `--steps`), which `claim.add`'s kind check accepts and the Checker's `cells_rows` guard refuses with `E5001`, recorded as verdict `error`; 11.8 defines an assertion with `steps` null over its `cells` citation and names no refusal for its absence, so that is a malformed claim and not 7.3's "failure of the checker itself", no test produces the code through it, and the refusal it should meet (`E6002`'s row, a missing required choice, is the neighbour) is left for the owner. The Error codes row (e631686) names `E5001` after "Not produced by any test:" with the reason; `error_codes.rs` reads the codes of that sentence from the design file, fails if a named code is not a gate A catalog code, and excludes the named codes from the diff, holding no list of its own.

**Why.** Ruling: a code no input can reach without injecting a DuckDB fault is named in the row with its reason, read by the test from the row. Injecting an engine fault (a `temp_directory` that cannot be written only matters on a spill; a 1 s limit needs a query slower than DuckDB sorts the fixture) would test the injection, not the Checker.

**Unverified in the sandbox.** `error_codes.rs` links DuckDB through `tm-core`; `cargo clippy -p tm-cli --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): an assertion with `steps` null and no `cells` citation is refused at `claim.add` with `E6002` (owner ruling 1)

**What.** 7.2 and section 9's `claim.add` row were edited first (264f5e2): a `quantitative` or `mixed` claim with an assertion, `steps` null, and no `cells` citation has no table for the assertion to be checked over (11.8 defines a `steps`-null assertion over its `cells` citation) and is refused before any event is recorded, at `claim.add` and so at `claim.supersede`, which builds its replacement through the same function. The code is 11.12's one-condition rule applied to the catalog: `E6002`'s row (docs/errors.md, `crates/tm-formats/src/catalog.rs`) states "missing required choice", 11.8 uses it for "a required member that is absent", and section 9's row already used it for a kind that does not match its inputs; the table the assertion is over is a required choice between `--steps` and a `cells` citation, and it is missing, so no new code was added and docs/errors.md is unchanged. `build_content` in `claim_add.rs` refuses after the citations are parsed, with `field` `null` (11.12: a CLI argument) and a message naming `--steps` as the absent field and the cells spelling as the other choice. The Checker's `cells_rows` guard for the same shape stays. `claim_add_refusals_name_their_codes` asserts: a `quantitative` and a `mixed` claim with `--assert` and no `--steps` on a whole-file citation are refused with `E6002`, `field` `null`, the message naming `--steps`, and the record's `HEAD` unchanged; the same replacement through `claim supersede` is refused the same way with `HEAD` unchanged; a qualitative claim with no assertion is added; a claim with a `cells` citation and no steps is added and its `count` assertion holds over the one cited row.

**Why.** Ruling: the malformed claim is refused at `claim.add`, before any event, under the one-condition rule, with `E6002` if its row states the condition. The row's condition, a missing required choice, is this one.

**Unverified in the sandbox.** The tests link DuckDB; `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-03 P8 (p8-cli): a parse-cache file of another schema is an `E5001` verdict for a claim with steps and an `E3102` refusal for a `cells` claim (owner ruling 2)

**What.** The Verification Plan's Error codes row was edited first (3941b06). The Core's `table_of` (`ops/mod.rs`) loads item 48's cache by the version's and the spec's fingerprints and hands the batch on without a check against the spec; nothing validates the cache's content. Where the batch is first read against its spec decides the code: for a claim with `steps` (C1, de.tsv cited whole) the evidence check hashes the unchanged file and holds, `checker_run` passes the cached batch to the Checker, and `Table::from_arrow` (`tm-checker/src/table.rs`) fails on the first spec column the batch lacks with `E5001`, which `run` records as verdict `error` with the code in `error` and `assertion` `null`, committed as a `claim.checked`; for a `cells` claim (C10, samples.tsv cited by key) the 7.3 pinned test in `claim_check.rs` reads the same batch through `tm_files::parse::key_tuples` before the Checker runs, `typed_rows` fails with `E3102` on the missing column, and `tm claim check` fails with that code, recording nothing. The new CLI test replaces de.tsv's cache file with samples.tsv's (a well-formed Parquet table whose columns are `sample_id`, `condition`, `batch`) and asserts the `E5001` verdict for C1 and the second recorded verdict, then replaces samples.tsv's cache with de.tsv's and asserts the `E3102` refusal for C10 with no new verdict. With `E5001` produced, the row's "Not produced by any test" sentence names none, and the `E5001` reason states where the test produces it and the `cells` fact; `error_codes.rs` reads an empty set from the sentence and is unchanged.

**Why.** Ruling: write the test, report what happens, and move `E5001` out of the unproduced sentence if the Checker records it, or keep the test for the Core's code if the Core catches it first; both happen, by the claim's shape. The cache's validation was not changed. Against items 48 and 80: item 48 keys the cache by the two fingerprints and item 80 names a changed parse cache as a `data changed` cause, so a cache file that no longer holds what its key promises is met at use, by two codes for one condition depending on the citation type, and the Core cannot tell a corrupt cache from a Checker fault; that is reported, not changed.

**Predicted, not run.** The sandbox cannot link DuckDB, so the outcomes above are read from the code, not observed; the test asserts the prediction and the host run decides. `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran.

## 2026-12-04 P8 (p8-cli): the error-code diff is `#[ignore]`d and runs as its own CI step after the suites that write the log (owner ruling)

**What.** The Verification Plan's Error codes row was edited first (64a9c00). On the host, `cargo test --workspace --locked --no-fail-fast` with `TM_ERROR_LOG` set failed only in `every_gate_a_code_was_produced`, and the same test passed when run by itself afterwards, with 70 distinct codes in the log. The cause: `cargo test` runs the workspace's test binaries in package order, so `tm-cli`'s `error_codes` binary runs after `tm-checker`, `tm-claims`, and `tm-cli`'s own `cli` suite but before `tm-core`, `tm-duckdb`, `tm-files`, `tm-formats`, `tm-fsfacts`, `tm-index`, `tm-owner-cap`, and `tm-record`, whose unit and conformance tests had not yet appended their codes; the diff read a partial log. The test is now `#[ignore]`d with that reason in the attribute, so the workspace run passes whether or not the variable is set; run with `-- --ignored` it fails when `TM_ERROR_LOG` is unset, when the file does not read, when it is empty, and when a gate A code is missing (before, an unset variable was a quiet return and a missing file read as empty). The `error-codes` CI job sets `TM_ERROR_LOG` for the job, runs every suite as one step, and runs the ignored test as the next step in the same job, with no `continue-on-error` and no event condition; its P8 no-op guard (`exit 0` when `error_codes.rs` is absent) is gone, since the file exists and the guard would have skipped the gate.

**Why.** Ruling: the diff is not part of the workspace run; it is a real gate run after every step that writes the log.

**Unverified in the sandbox.** The test binary links DuckDB, so neither the ignored run nor the workspace run ran here; `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo fmt --all --check` ran. The CI job's two-step order is read from the workflow file, not from a run.

## 2026-12-07 P8 (p8-cli) review item 8: the parse cache's trust is fixed on its own branch before gate A acceptance (owner ruling 1)

**What.** The review (`reviews/2026-12-07-p8-cli-design-decisions.md`, M1 and item 8) found that the parse cache is trusted as the pinned table on every path that produces or shows a verdict, with no check against the spec, the pinned bytes, or a recorded hash. The owner chose the review's option 3, all three parts: a schema check at every cache load with a mismatch counted as a miss; the assertion not checkable whenever the pinned bytes are unavailable; `tm audit` re-parsing cited tables from the pinned bytes and reporting a differing cache under a new code. It is built on its own branch before gate A acceptance, not here. Runbook section 6 gains the row naming the review file and the ruling; the parse-cache test and the code it exercises are left as they are, and the entries of 2026-12-03 on item 2 and on the parse-cache ruling stand until that branch supersedes them.

**Why.** Ruling 1: the change is Core-side and alters no stored format, so it does not gate the merge; it gates acceptance, whose exercise is an owner entering claims on registered tables and seeing their verdicts.

## 2026-12-07 P8 (p8-cli) review m4: the harness-variable confirmation is gate B's; gate A prints the label (owner ruling 5)

**What.** D23 reads "a known harness variable triggers confirmation and a label" and assigns no gate. The confirmation's home in the design is the unisolated setup: 2.2's setup 3 ("asks for confirmation on owner actions when a known harness environment variable is set" is the last sentence of the unisolated paragraph), 5.3's row "Agent runs `tm` owner commands directly" (actor "Session, unisolated"), and the gate B design document's scope under Future Improvements ("unisolated sessions and the D23 labels"). Gate A's item 72 names the `src` facts and the label and not the prompt. So it belongs to gate B: item 83 says no owner verb asks and why, runbook section 6 gains the row, and nothing is built.

**Why.** Ruling 5: build it in gate A only if D23 assigns it there; D23 does not, and every sentence that places it puts it beside unisolated sessions, which gate A does not have.

## 2026-12-07 P8 (p8-cli) review n1: `tm-cli`'s README describes the error-code diff as it runs since 4f374a0

**What.** `crates/tm-cli/README.md` said `tests/error_codes.rs` "is skipped unless `TM_ERROR_LOG` is set"; since 4f374a0 it is `#[ignore]`d, fails when the variable is unset, and runs as CI's own step with `-- --ignored`. The README now says that.

**Why.** The sentence described the build before the owner's ruling of 2026-12-04.

## 2026-12-07 P8 (p8-cli) review n4: the override gate moves into the Core when gate B's `draft.promote` arrives

**What.** Runbook section 6 gains the row: `tm apply`'s `--yes-override` gate lives in `commands/apply.rs` and `ops::apply::commit` takes no flag, so another front end could commit an override item; unreachable in gate A, where no item sets an override; gate B moves the check into `ops::apply::commit` (4.2 rule 4) when `draft.promote` arrives. Nothing is built now.

**Why.** The review's n4; a runbook row records the rule 4 debt where the gate B work will find it.

## 2026-12-07 P8 (p8-cli) review m1: a stopped audit's report says which parts ran (owner ruling 2)

**What.** Item 80 was edited first (29fd39c). `audit.json` gains `ran`, `{"verification","rehash","rerun"}`: `verification` is `true` in every report, `rehash` and `rerun` only when the audit took the lock on a record that verified. In a stopped audit `files`, `verdicts`, and `open` are `null`, meaning not run, where before they were `[]` and `{"flags":[],"unreviewed":[]}`, the shape of a clean audit that found nothing; `audit.html` prints "not run: verification found N finding(s)" under Hash mismatches, Verdict changes, Open flags, and Unreviewed claims instead of "none", and its heading line says whether the re-hash and the re-run ran; the `tm audit` text says the same. `audit_names` in `audit_tampering.rs`, the CLI's removed-line test, and the exit 4 test assert the nulls, the `ran` object, and the page's not-run cell; a unit test renders a stopped and a clean report and asserts the page of each. The entry of 2026-12-03 "`tm audit` verifies before the lock and stops with its report on any finding but a torn tail" said the three were empty; this supersedes that sentence.

**Why.** Ruling 2: a reader of `audit.json` or the page must not be able to read a stopped audit as a clean one; only a non-empty `integrity` and an absent event said so before, and the page said "none" three times.

**Unverified in the sandbox.** The scenario and the CLI tests link DuckDB; the unit test is in `tm-core`'s library test binary, which links DuckDB too.

## 2026-12-07 P8 (p8-cli) review m2: `tm audit` reads its baselines from the chain by event ID (owner ruling 3)

**What.** Section 9's audit row and item 80 were edited first (3e2d65f). `recheck_verdicts` read the stored verdict from `verdicts.body` and the revision from `claim_revisions`, and `rehash_files` read the expected fingerprint from `file_versions`, so the one command whose job is validation compared against the index, which 5.3 says owner operations never trust. Now the index finds the candidates (the `claims` row, the `verdicts` row of its current revision, the `file_versions` row of the latest version) and the baseline is read from the chain through `index::read_event` (the `events` table's position, then the Record's read-by-position, which confirms the ID): the stored verdict from the `claim.checked` the index names, which must say it checks the current revision (`E2103` naming both otherwise), the revision's content from its `claim.added` or `claim.revised` through `Content::from_body`, the kind from the claim's `claim.added`, and each file's expected fingerprint from its `file.version_added` through `read_version`. The scenario `forged_index_rows_do_not_change_the_audit_result` forges `verdicts.body` (C1's evidence outcome) and `claim_revisions.assertion` (C2's) and asserts the audit completes with no verdict change and no mismatch. Pre-existing from P7's `audit.rs`; built now, not deferred.

**Why.** Ruling 3: the audit resolves its baseline from the chain by event ID, as section 9's resolve-by-ID rule says. Not changed here: `claim_check`'s evidence step reads each cited version's pinned fingerprint from `file_versions` (`cited_versions`, P7), so a forged fingerprint there shows as a changed verdict, reported and never read as clean; confirming cited versions on the chain in every check is the Core's check path, not the audit's baseline, and is left for the owner.

**Unverified in the sandbox.** The scenario links DuckDB.

## 2026-12-07 P8 (p8-cli) review m3: the table spec draft rule is the Core's (owner ruling 4)

**What.** Item 83 and section 9's `table.spec` row were edited first (0d06e7b). `tm table spec`'s draft rule (the format from the extension, `.tsv` and `.tab`, `.csv`, `.parquet` and `.pq`, the default delimiter per format, `header` unless `--no-header`, which column each `--missing` applies to, `nan` and `inf`) lived in `commands/table.rs`; it is a rule about 11.7's document and moves into the Core as `table_spec::draft` over a `Flags` struct holding the flags as parsed, with `table_spec::set_from_flags` running the draft and `set` as the one function the command calls. An extension that tells no format, or a `--types` entry without a colon, is the Core's `E3105`, invalid parse spec, whose message names `--format`; before, it was a usage fault the CLI chose (the entry of 2026-12-03 "the CLI's gap decisions", whose `tm table spec` bullet this supersedes). Two unit tests hold the rule and the refusals; the CLI test asserts `E3105` for `figure.pdf` without `--format`.

**Why.** Ruling 4 and 4.2 rule 3: the command parses, calls one Core function, and renders; a rule about a stored document is not the front end's.

**Unverified in the sandbox.** The unit tests are in `tm-core`'s library test binary and the CLI test links DuckDB.

## 2026-12-07 P8 (p8-cli) review m5: one rule for a malformed argument (owner ruling 6)

**What.** Item 83 was edited first (94879f6). The CLI constructed `E3007` for a non-handle (`file lineage X`, `claim list --cited X`) and `E6201` for a non-ref or a non-report-handle (`claim show X`, `claim list --report X`), while `--since nonsense`, `--state x`, and `--kind x` were usage faults. Now one rule: a value not of its form is a usage fault, exit 2, with no catalog code, met by `clap`'s value parsers in `main.rs` (`version_handle`, `claim_ref`, `report_handle`, `claim_state`, `claim_kind`, `since`, each over the Core's own `parse`), so the arguments arrive typed, and `version_arg`, `ref_arg`, the `--report` arm, the `--since` arm, and `claim list`'s `usage` are gone; a well-formed handle or ref that names nothing is the Core's `E3007` or `E6201`, and a well-formed `--since` ID that names no audit is `E7201`. `tm-cli` constructs no catalog error. A CLI test runs ten malformed arguments and asserts exit 2 with no error object and no code, and two well-formed unknown ones for the Core's codes. The entry of 2026-12-03 "the CLI's gap decisions" listed the usage faults the verbs found; its three CLI-side catalog constructions are gone.

**Why.** Ruling 6: a front end that picks a catalog code decides what 11.12 reserves for the catalog's condition ("unknown ref" is not "not a ref"), and `E3007` was not among `claims.list`'s codes.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-07 P8 (p8-cli) review m6: `tm doctor` exits with `E2003` when a check it refuses fails (owner ruling 7)

**What.** Section 9's doctor row was edited first (180b2d2); 2.3 and 3.4 keep "refuses". `doctor::Report::refusal` decides, in the Core: `E2003`, filesystem unsuitable, when the record directory is not writable or fails atomic exclusive create or the two-process rename-visibility probe (2.3), or when the index and stat cache directory in use is on a network filesystem or not writable (3.4); `ok()` is its absence and `to_json` carries it as `refusal`. A probe that did not run, a network filesystem for the record whose probes pass, and DuckDB not opening are warnings. `tm doctor` prints its full report, text or JSON (the text gains a `refused:` line), prints the refusal on standard error, and exits with that refusal's code, 1 (item 83); before, it exited 0 whatever it found (the entry of 2026-12-03 "the CLI's gap decisions", whose `tm doctor` bullet this supersedes). `E2003` is the code because its row's condition, filesystem unsuitable, is the condition on both paths, and 11.12's one-condition rule forbids a neighbour's; no code is added. `getting-started.md` says so. A unit test holds each refusal and each warning; a CLI test makes the record directory read-only and asserts exit 1, `refusal.code` `E2003` in the JSON, the code on standard error, and the full text report with its `refused:` line, stopping with a note when the process ignores directory modes (root).

**Why.** Ruling 7: a script and the smoke run read the result from the exit code, and 2.3 and 3.4 say the doctor refuses.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-07 P8 (p8-cli) review n2: three wording slips in the guides, and the unreachable `E2101` exit arm

**What.** Item 83 was edited first (1af5a80): exit 4 is `E2102`, `E2103`, or an audit whose `integrity` list is not empty, and `E2101` is reported under exit 0 and refuses nothing. `getting-started.md`'s exit table no longer lists a torn tail under exit 4 and says what happens to one; `claims.md` says a `float64` value enters the steps as the shortest decimal that reads back as the same double (11.6), not "exact decimals of the doubles read", and `getting-started.md`'s column-type section says the same; both guides name all six double functions (`log`, `log2`, `log10`, `exp`, `mean`, `median`). The `E2101` arm of `exit_code` in `main.rs` was dropped in 8a0b10a, where m5 changed that function's argument.

**Why.** The review's n2; each is the design's sentence, not the guide's.

## 2026-12-07 P8 (p8-cli) review n3: a steps-null assertion's `cells` citations name one version

**What.** 7.2 and section 9's `claim.add` row were edited first (44bc7e9; `docs/spec/claims.md` mirrors 7.2). With `steps` null the final table is one table (11.8: "its `cells` citation"), so `build_content` refuses a claim with an assertion, `steps` null, and `cells` citations on two versions with `E6002` and a message naming both versions, before any event, at `claim.add` and so at `claim.supersede`; the Checker's `cells_rows`, which took the first citation's table and ignored the other's keys, keeps its guard and is no longer reached by that shape. 11.8 itself is not edited: `docs/spec/checker.md` mirrors it and must not change on this branch, and 7.2 and section 9 carry the rule. `claim_add_refusals_name_their_codes` registers `samples.tsv` with its keyed spec and asserts the refusal, the message naming `F1@v1` and `F3@v1`, and `HEAD` unchanged.

**Why.** The review's n3: a silently chosen table is a decision the design did not make.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-07 P8 (p8-cli) review n5: an audit report edited in place is not served under its hash

**What.** `view.export` copied `<record>/audit/<hash>.json` and `.html` into the export without checking the content against the name. `report_file_verifies` reads the file (the JSON as the object, the HTML's `tm-data` block as the object, item 80) and requires `id_of` to equal `sha256:<stem>`; a file that fails is not copied, `Written.audit_skipped` names it (`tm view` prints a line per skipped file and `--json` lists them), and the pages' link rule uses the same predicate, so they say the report is not in this export rather than link a file the export lacks (11.20). The export test edits both files of a recorded report and asserts nothing is copied, both are skipped, and the audit page says the report is absent.

**Why.** The review's n5: one `id_of` before the copy; a derived report is served under its hash only while it is that report.

**Unverified in the sandbox.** The export test is in `tm-core`'s library test binary, which links DuckDB.

## 2026-12-07 P8 (p8-cli) review n6: the per-reader setting fallbacks are gone

**What.** After 836515e the effective value comes from `Settings::get`, which applies the 11.19 table, so the per-reader fallbacks (`u64_or("view.rows_per_page", 500)` and the rest) were dead for every key with a default and a second copy of the numbers. `u64_or` and `bool_or` are replaced by `u64_of` and `bool_of`, which read `get` and hold no number: a key with a default always reads it, and a key with no default reads 0 or `false` when unset (`keep.budget_mib` is read through `int`, which keeps its `None`). The unit test asserts that every typed reader (`rows_per_page`, `hash_settings`, `rehash_settings`, `lock_options`, `engine_settings`, `keep.warn_mib`) gives the `DEFS` default on empty settings. The entry of 2026-12-03 "a setting reads as its effective value for every reader" described the fallbacks; they no longer exist.

**Why.** The review's n6, its first option: drop them, so the table has no copy to drift from.

**Unverified in the sandbox.** The unit test is in `tm-core`'s library test binary, which links DuckDB.

## 2026-12-07 P8 (p8-cli) review n7: the CLI half of the G9 parity test meets a refused entry

**What.** The CLI half's `error` branch was written but the export it read had no refused entry. The comparison is now a function, `parity`, run twice: over the fixture's export, asserting no entry is refused, and over a second export made after `de.tsv` is removed and its parse-cache file dropped, asserting at least one refused entry and every one `E3203` (bytes missing; `claims.evidence` on C1 to C6), each compared with the verb's `--json` error object. The parse-cache lookup the cache test used is a shared helper, `cache_file`.

**Why.** The review's n7, its first option; the Core half already met the case and the CLI half now does too.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-07 P8 (p8-cli) review n8: `rows_from_spelling`, and `--start` or `--limit` beside the `cells` spelling is a usage fault

**What.** Item 83 was edited first (e8d91c8). `read::files::rows_from_cli` is `rows_from_spelling`, named after the 11.23 spelling it parses and not its first caller, since gate B's agent `query` passes the same spelling. `--start` and `--limit` were accepted and ignored beside the `cells` spelling; `file rows` and `table preview` now refuse them as a usage fault (exit 2, no code) through `commands::range_flags_with_keys`, a check the parser alone can make (a bare handle never holds a `#`), under item 83's one rule for a malformed argument. The CLI's malformed-argument test asserts both verbs.

**Why.** The review's n8: an ignored flag is a silent decision.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-07 P8 (p8-cli) review n9: every owner verb prints the `possibly agent-issued` note from one place

**What.** Item 83 was edited first (adac5ea). The note was printed by `file register`, `claim add`, and `status` and by no other owner verb, while the label is recorded on every one. `commands::owner_done` prints it first in the text output of every owner verb (`init`, `status`, `file register|hash|keep|removable|restore|rename|panels`, `table spec`, `claim add|check|review|update-text|retract|supersede`, `report add`, `apply`, `lock break`, `settings set|unset`), and `tm audit`, which builds its own outcome for exit 4, prints it the same way; the three explicit calls are gone, and no read verb prints it (`report check` and `view` are reads in section 9 and print none). A CLI test runs six owner verbs and six read verbs under `CLAUDECODE` and `AGENTBOX_AGENT` and asserts the note first in each owner verb's output and absent from each read verb's.

**Why.** The review's n9, its first option: 5.6's label is on owner actions, and item 72 says the harness name is shown at the time of the command.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-09 P8 follow-up (p8-followup) item 1: the CI workflow was invalid from 4f374a0, and CI was not green on p8-cli

**What.** 4f374a0 (2026-12-04, "the error-code diff is #[ignore]d and CI runs it as its own step") gave the `error-codes` job a job-level `env:` block with `TM_ERROR_LOG: ${{ runner.temp }}/tm-error-log`. The `runner` context is not available in a job's `env`, so GitHub rejects the whole file ("Invalid workflow file: .github/workflows/ci.yml (Line: 441, Col: 21): Unrecognized named-value: 'runner'") and starts no job of any kind on a commit that carries it. Every commit from 4f374a0 to the p8-cli merge c213594 carries it, which includes all 26 commits of the p8-cli review round (cd193ef..1224a69) and the merge itself. The p8-cli design review (`reviews/2026-12-07-p8-cli-design-decisions.md`, "CI green is recorded here as reported") and its re-audit (`reviews/2026-12-07-p8-cli-reaudit.md`, "the owner reports that the workspace tests, the error-code diff, clippy, and CI passed") both recorded CI as green on the owner's report. That was not so: per the owner, no CI job ran on any of the 30 commits from 4f374a0 to c213594 (`git rev-list --count 4f374a0^..c213594`; p8-cli's 35 earlier commits, after its merge base 6e38892 (2026-12-02) up to 4f374a0, carried a valid file, and whether CI ran on them depends on a pull request or a dispatch, not on the file), and neither the lint, test, error-code, smoke, nor any other job has yet run on the code merged in c213594. The fix: the job's `env:` block is gone, and its first step appends `TM_ERROR_LOG=$RUNNER_TEMP/tm-error-log` to `$GITHUB_ENV`, so the suite step and the diff step see the same path. Every other `${{ }}` expression in the file was checked against the contexts GitHub allows where it is used (job `name` and `runs-on`: `matrix`; step `run` and `with`: `matrix`, `steps`, `strategy`; step `if`: `steps`, `failure()`; job `if`: `github`); none other uses a context outside its place. actionlint was not installed in the sandbox and was not run.

**Why.** Owner's item 1 of the p8-followup brief. A review that records CI as reported must not turn into a record that CI passed; the first green CI run on this branch is the first real one for p8-cli's code.

**Unverified in the sandbox.** The workflow runs only on GitHub; the file parses as YAML here, and actionlint did not run.

## 2026-12-09 P8 follow-up (p8-followup) item 2, re-audit r1: `tm audit --since` is confirmed on the chain, and item 80 says what the audit reads from the index

**What.** Item 80, section 9's audit row, and runbook section 6 were edited first (96c024c). `since_audit` read the `audits` table only, so an ID the index held and the chain lacked passed, its `at` from the row decided the skip set, and the unconfirmed ID was written into `audit.completed.since`. Now the index only finds the candidate (`LAST` the newest `audits` row; an ID as given), and the audit reads the event by ID through `events` and `index::read_event` and refuses with `E7201` unless it is an `audit.completed` on the main chain; an ID absent from `events`, placed where the chain holds another event (`read_event`'s `E2103`, which on a record that has just verified under the lock can only be the index's error), or of another type is `E7201` naming the ID and why, and the skip time is the event's envelope `at`. A scenario test, `since_names_an_audit_the_index_alone_holds_is_e7201`, inserts an `audits` row for an ID on no chain, dated after the real audit, and asserts `E7201` for `--since <that id>` and for `--since LAST`, then that the real audit's ID is accepted and named in the report's `since`. Item 80's "so a forged index row changes no audit result" and the row's "is the baseline of nothing" are narrowed: the stored verdict, the revision, the kind, and the latest version's fingerprint come from the chain; the re-run's cited fingerprints and specs are the index's until the parse-cache branch (the new section 6 row, before gate A acceptance); `--since` trusts the stat cache by design. This corrects the m2 entry of 2026-12-07 above, whose "a forged fingerprint there shows as a changed verdict, reported and never read as clean" holds only for a file's latest version: a forged fingerprint on a cited version that is not the latest can make a changed verdict read as unchanged (`reviews/2026-12-07-p8-cli-reaudit.md`, m2). The second new section 6 row puts section 9's resolve-by-ID rule for `claim.check`, `claim.review`, `claim.update_text`, `claim.retract`, `claim.supersede`, `apply`, and the file operations at gate B. The scenario `forged_index_rows_do_not_change_the_audit_result` keeps its name; it forges only the rows the narrowed sentence still covers.

**Why.** Owner ruling on r1 (2026-12-09): the part of ruling m2 for this branch; the cited-version part is built with the parse cache.

**Unverified in the sandbox.** The scenario test links DuckDB.

## 2026-12-09 P8 follow-up (p8-followup) item 3, re-audit r2: `harness.env_vars` adds to the built-in harness list

**What.** 11.19 and item 83 were edited first (e0230c2) to agree with OQ7 ("extendable") and 5.5 ("Extra agent-harness variables"). `Settings::harness_env_vars` returned the stored list instead of the built-in one, so `tm settings set harness.env_vars FOO` stopped labeling every later command run under `AGENTBOX_SESSION` or `CLAUDECODE`. It now returns the built-in list, `AGENTBOX_SESSION` and `CLAUDECODE`, followed by each stored name not already in it: no value of the setting removes a built-in name, and an unset leaves the built-in list alone. The setting's stored value, its default (still the built-in list, what `settings show` reports when unset), and `settings set`'s replace of the stored list are unchanged. A unit test loads a stored `[TM_EXTRA_HARNESS, CLAUDECODE]` and asserts the detected list `[AGENTBOX_SESSION, CLAUDECODE, TM_EXTRA_HARNESS]`, then the built-in list alone after an unset; a CLI test sets `harness.env_vars` to `TM_EXTRA_HARNESS` and asserts the `possibly agent-issued` note first in an owner verb's output under each of `AGENTBOX_SESSION`, `CLAUDECODE`, and `TM_EXTRA_HARNESS`, and no note under none. The note is printed from the same `Source` whose `harness_env` every owner event records (item 72), so the test reads the label through the note.

**Why.** Owner ruling on r2 (2026-12-09): additive, so one `settings set` cannot unlabel agent-issued owner commands.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-09 P8 follow-up (p8-followup) t1: `main.rs`'s module doc no longer lists `E2101` under exit 4

**What.** `exit_code` lost its `E2101` arm in 8a0b10a (the entry "review n2" above), and item 83 says a torn tail is reported under exit 0; the module doc of `crates/tm-cli/src/main.rs` still listed `E2101` under exit 4. It now lists `E2102`, `E2103`, and an audit whose integrity list is not empty, and says `E2101` is reported under exit 0. Comment only.

**Why.** Re-audit t1.

## 2026-12-09 P8 follow-up (p8-followup) t2: D23's confirmation is in "Items held back from gate A"

**What.** The p8-cli review's m4 held D23's confirmation on owner actions back to gate B in item 83 and a runbook section 6 row (fd5092e), but the design's own list "Items held back from gate A", which the gate B document picks up, did not name it. Its Gate B line now ends with the confirmation, what gate A does instead, and pointers to item 83 and the runbook row. Design only; nothing built.

**Why.** Re-audit t2: the list is where the gate B document looks.

## 2026-12-09 P8 follow-up (p8-followup) t3: the doctor's index-not-writable refusal cites the doctor row, not 3.4

**What.** Section 9's doctor row was edited first (1cddb5e): 3.4 says the doctor refuses a network filesystem for the index and the stat cache, and says nothing of a directory that cannot be written. The refusal stays (an index directory that cannot be written cannot hold the index) and is now stated as the row's own rule. `doctor::Report::refusal`'s message for it no longer says "(3.4)": "is not writable, so it cannot hold the index (section 9's doctor row)". The unit test `a_refused_check_is_e2003_and_a_warning_is_not` asserts `E2003` for an index directory not writable, with a message that names the doctor row and not 3.4. This corrects the m6 entry of 2026-12-07, which attributed that check to 3.4.

**Why.** Re-audit t3: a refusal cites the rule that makes it.

**Unverified in the sandbox.** The unit test is in `tm-core`'s library test binary, which links DuckDB.

## 2026-12-09 P8 follow-up (p8-followup) t4: `file list --kind` and a colonless `--types` entry are usage faults

**What.** Item 83 was edited first (c1d6002). `file list --kind` was a plain string, so `--kind nonsense` returned `[]` with exit 0; it is now a `clap` value enum, `input|output`, mapped to the Core's `input` or `output`, and any other word is a usage fault, exit 2. Item 83 made a `--types` entry without a colon both `E3105` (the m3 text) and a usage fault (the m5 rule); the m5 rule wins, since the parser alone can tell an entry has no colon: `table spec`'s `--types` takes a value parser, `type_entry`, that rejects one with exit 2 and no catalog code. `table_spec::draft` keeps its `E3105` for a colonless entry, for a front end that is not the CLI, and its unit test is unchanged. The CLI's malformed-argument test adds both usage faults and asserts that `file list --kind input` still returns the `files.list` array. This corrects the m3 entry of 2026-12-07 for the CLI: a colonless `--types` entry no longer reaches the Core's `E3105` from `tm table spec`.

**Why.** Re-audit t4: item 83's one rule for a malformed argument, applied to the two gaps it found.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-09 P8 follow-up (p8-followup) t5: `tm doctor --json` on exit 1 prints its report, with the 11.12 object as its `refusal`

**What.** Section 9's doctor row now says what the m6 code already does: under `--json`, `tm doctor` exiting 1 prints its report on standard output, whose `refusal` member is the 11.12 error object (`null` when nothing is refused), and not the bare 11.12 object every other exit-1 verb prints. Design only; the CLI test of m6 already asserts `refusal.code` `E2003` in the JSON.

**Why.** Re-audit t5: the ruling "still prints its report" asked for this shape, and no design sentence said this verb differs.

## 2026-12-09 P8 follow-up (p8-followup) t6: a stop at the second verification carries `since` null

**What.** Item 80 says a stopped audit's report carries `since` `null`, since it skipped nothing. The stop before the lock did; the stop at the second verification, under the lock, passed the `--since` ID it had just resolved. It now passes `None`, so both stops write `since` `null`. No design edit (item 80 already says it) and no test: the path is reachable only by a tamper between the two verifications, which no test can place without a hook the Core does not have.

**Why.** Re-audit t6.

## 2026-12-09 P8 follow-up (p8-followup) t7: the audit summary names the last completed audit

**What.** Section 10's `audit.last` row and 11.20's `audit.html` and index rows were edited first (6756441). A stopped audit records no event, so `audit.last`, `tm audit last`, and both pages keep showing the previous completed audit, as item 80 intends; nothing at the point of reading said so. `audit.html` is now headed "Last completed audit" (its document title too) and says in one sentence that an audit that stopped on an integrity finding records no event and is not shown, its report being on disk only; the index page's audit line is headed "Last completed audit"; `tm audit last`'s help text and the `read::audit` module doc say the same. `tm audit last`'s output is unchanged: a read verb's text is its query result as pretty JSON and its `--json` is the query result (G9), so the word is in its help, not in its output. The export test asserts both headings and the sentence.

**Why.** Re-audit t7.

**Unverified in the sandbox.** The export test is in `tm-core`'s library test binary, which links DuckDB.

## 2026-12-09 P8 follow-up (p8-followup) t8: an audit page edited outside its `tm-data` block is not served under its hash

**What.** `report_file_verifies` (n5) checked only the object in an `audit/<hash>.html`'s `tm-data` block, so a page edited in its rendered tables kept passing and was copied into the export under its hash. For the `.html` it now also requires the file to equal `audit::html(&object, &hash)` byte for byte; the page is deterministic in the object (the workspace's `serde_json` keeps key order, and the `tm-data` block round-trips through `view::script_json`), so a page `tm audit` wrote passes and any other edit fails. The `.json` check is unchanged. The export test edits a heading of the record's page outside the block and asserts the page is skipped and not in the export while the untouched JSON is copied, then restores it before the n5 edits. A report page written by an earlier `tm` whose `audit::html` rendered differently is now skipped too, and the pages then say the report is not in this export (11.20).

**Why.** Re-audit t8: the n5 rule, applied to the whole page.

**Unverified in the sandbox.** The export test is in `tm-core`'s library test binary, which links DuckDB.

## 2026-12-10 P8 follow-up (p8-followup) c3: the CI phase guards are gone

**What.** Every job in `.github/workflows/ci.yml` now runs its work unconditionally. The first CI run on this code passed every job except `cargo deny`. Sixteen guards remained that could make a job, or a step, pass without doing its work. The input each one waited for is in the tree since P8 at the latest, so a guard could now fire only if that input were deleted, and then it would hide the failure. Each guard and its condition:

- `lint`: `exit 0` without `crates/`.
- `test`: `exit 0` without `crates/`.
- `conformance`, four steps:
  - formats: `exit 0` without `crates/tm-formats`.
  - the P1 ID checkpoint: `exit 0` without `reference/formats/test_formats.py`.
  - record: `exit 0` without `crates/tm-record`.
  - record regeneration: `exit 0` without `crates/tm-record/examples/gen-chain.rs`.
- `conformance`'s checker step: `exit 0` without `crates/tm-checker`.
- `python-crosscheck`'s formats step: `exit 0` without `reference/formats/test_formats.py`.
- `deny-audit`: a `ready` output, set only when `crates/` exists, gating all four of its steps.
- `musl-build`, `glibc-fallback`, and `smoke`: a `name` output, set only when `crates/tm-cli` exists, gating every later step. The guards are now plain `CLI_PKG` and `CLI_BIN` workflow variables.
- `coverage`: `exit 0` without `crates/tm-formats`, plus a loop that dropped any of `tm-formats`, `tm-record`, `tm-checker`, or `tm-claims` whose directory was absent. Now it is one `cargo llvm-cov` over the four.
- `insta`: `exit 0` without `crates/tm-checker`.
- `fuzz`: `exit 0` without `crates/tm-checker/fuzz`. The job's `schedule` or `workflow_dispatch` condition is its weekly timing (item 6), not a phase guard, and it stays.
- `nfs-lock`: `exit 0` without `crates/tm-record/src/lock_tests.rs`.
- `spec-drift`: `TM_ERRORS_OUT` exported and `tm-formats` built only when `crates/tm-formats` exists.

All are removed, as the `error-codes` guard was (2026-12-04 entry above), with no `continue-on-error` and no job skipped. The header comment now says no job carries a phase guard. `actionlint` 1.7.12, with `shellcheck` on the path, passes the file. The design needs no edit: item 6 lists the jobs, and P0's row says their no-ops last "until their phase".

The scripts the jobs call keep their own guards, which the header has always said they carry for hand runs: `check-owner-cap.sh` (without `crates/`), `spec-drift.sh` (without `docs/spec`), `bench-index.sh` (without `crates/tm-core/examples/index-rebuild.rs`), and `smoke.sh` (with no executable `tm` given, or without `fixtures/claims` and `fixtures/de.tsv`). None of them can fire in this workflow. Each input is in the tree, and `smoke`'s layout step fails before the script when a binary is missing. They are left for the owner to rule on.

**Why.** Item 3 of the follow-up brief. A guard that makes a job a no-op when a file is absent hides the job's failure once the file is expected (2026-11-23 P5 review follow-ups entry above).

## 2026-12-10 P8 follow-up (p8-followup) c1: serde_json 1.0.157 and serde 1.0.230, for three advisories and a yanked release

**What.** The first CI run on this code failed only in `cargo deny`: `serde_json` 1.0.154 matched RUSTSEC-2026-0649 (a `RawValue` deserialized from a map skips validation; patched in 1.0.157), RUSTSEC-2026-0650 (parsing a `Value` from untrusted input can overflow the stack; patched in 1.0.157), and RUSTSEC-2026-0659 (a `bool` map key can produce a non-UTF-8 error message; patched in 1.0.156), and `serde`, `serde_core`, and `serde_derive` 1.0.229 are yanked. Owner ruling: upgrade. Item 1's pins in `Cargo.toml` are now `serde = "=1.0.230"` (the first release after 1.0.229; none is yanked) and `serde_json = "=1.0.157"` (the lowest at or above 1.0.157). `cargo update --precise` moved exactly four lock entries: `serde` 1.0.229 to 1.0.230, `serde_core` 1.0.229 to 1.0.230, `serde_derive` 1.0.229 to 1.0.230, and `serde_json` 1.0.154 to 1.0.157. No other entry moved and no crate name was added, so `deny.toml`'s allow list is unchanged and it has no new ignore entry. The fuzz workspace (`crates/tm-checker/fuzz`, whose manifest says its versions are the root workspace's pins) has the same `serde_json` pin raised and the same four lock entries moved, and no others. The design names no version of these crates, so no design edit.

**Exposure.** RUSTSEC-2026-0649: none. No crate enables `serde_json`'s `raw_value` feature or names `RawValue`. RUSTSEC-2026-0659: none. Nothing derives `Deserialize`, and every JSON map in the workspace is `serde_json::Map<String, Value>`, with no map keyed by `bool`. RUSTSEC-2026-0650: chain lines, action files, the project file, the settings and lock small files, `tm claim add` input, and batch headers are all read by `tm_formats::canonical::parse`. That is Toulmin's own I-JSON parser, which caps nesting at 512 and never calls `serde_json`'s parser, so the advisory does not reach them. Gate A has no journals. `serde_json::from_str` runs in two places. (1) `view_export::report_file_verifies` reads the `.json` file or the `tm-data` block of the `.html` file under the record's `audit/` directory. Those files are outside the chain, and anyone who can write the record directory can edit them, so a crafted file could have crashed `tm view` there under 1.0.154; it could not have changed a result. (2) `tm-core` reads text columns of the index (parse specs, settings values, stat-cache snapshots, claim and audit columns), which Toulmin itself wrote from validated values. Only an edited index file reaches that path. The fuzz target `steps_json` also uses it, outside the product.

**Hashes.** Every hash and ID goes through `tm_formats::canonical`. It writes integers with Rust's own `u64` and `i64` formatting, escapes strings itself, and sorts members by UTF-16 code units itself. From `serde_json` it takes only the `Value`, `Map`, and `Number` types and `Number::as_u64` and `as_i64`. Object and batch fingerprints hash file or payload bytes. No hashed or canonical output depends on `serde_json`'s formatting. Non-hashed outputs do: `view::script_json` writes the `tm-data` blocks of the view pages and `audit/<hash>.html` with `serde_json`'s `Display` (compact, its own escapes, insertion order under `preserve_order`); `audit::html`'s table cells and the view pages' cells format a non-string value with `Value::to_string`; `tm-cli`'s text and `--json` output go through `to_string_pretty`; and `gen-chain` writes `expected.json` through `to_string_pretty`, which CI's record regeneration step compares byte for byte with `conformance/record/*/expected.json`, so a pretty-printer change fails CI rather than passing (review f6, 2026-12-10). Since t8, `report_file_verifies` compares an existing report page byte for byte with a fresh `audit::html`. Between 1.0.154 and 1.0.157, `src/ser.rs` and `src/map.rs` are unchanged, and `Value`'s `Display` changed only by buffering its writes in a 128-byte array, so the text is the same and a page written by the old `tm` still verifies. `cargo test -p tm-formats --locked` passed (44 unit, 3 conformance, 4 RFC 8785). `python3 -I reference/formats/test_formats.py` passed. The P1 checkpoint diff of the Rust and Python ID lists is identical for 350 cases. No case changed.

**Why.** CI's `cargo deny check` denies advisories and yanked versions, and the owner ruled for the upgrade over an ignore entry.

## 2026-12-10 P8 follow-up (p8-followup) c2: the forged-row scenario is named for what it forges; `tm doctor`'s module comment drops "2.3 or 3.4"

**What.** The scenario `forged_index_rows_do_not_change_the_audit_result` is now `forged_verdicts_and_claim_revisions_rows_do_not_change_the_audit_result`. This replaces the r1 entry's "keeps its name" above. The new name states the part of item 80's narrowed sentence that the scenario forges: a forged `verdicts` or `claim_revisions` row changes no audit result. Its doc comment gains one line saying what it does not cover: the cited versions' fingerprints and specs, due on the parse-cache branch. The third clause of the sentence, a forged fingerprint on a file's latest version, is in the sentence but not in this scenario. The re-audit (`reviews/2026-12-07-p8-cli-reaudit.md`, under r1) asked for it to be added, and this brief did not, so the name does not claim it and it is still untested. The test body is unchanged. `crates/tm-cli/src/commands/doctor.rs`'s module comment said the exit is 1 "when a check that 2.3 or 3.4 says the doctor refuses fails", which leaves out the refusal 3.4 does not state, an index directory that cannot be written (t3). It now says "when a check the doctor row refuses fails (the Core decides, `doctor::Report::refusal`)". That is section 9's doctor row, which names all three sources.

**Why.** The two things left alone in the r1 and t3 round.

**Unverified in the sandbox.** The scenario is in `tm-core`'s `scenarios` test binary, which links DuckDB.

## 2026-12-10 P8 follow-up (p8-followup) f1: item 80 says what a forged latest fingerprint does, and a scenario forges one

**What.** Item 80 and the parse-cache runbook row were edited first (22fe963). The r1 entry of 2026-12-09 above, and the clause of item 80 it narrowed, said "a forged fingerprint on a file's latest version changes no audit result". That is true of the re-hash, which reads the latest version through `read_version` and compares the disk with the chain's fingerprint, and false of the re-run, which reads every cited version's fingerprint from `file_versions`, the latest included: `facts` compares the disk with the row's fingerprint and `table_of` and `locate_bytes` key the cache and the bytes on it, so on a claim that cites that version the forgery shows as a changed verdict (cause `data changed`) or as `E3203`, never as clean. Item 80 now says both halves, and the second clause (a forged fingerprint on a cited version that is not the latest can make a changed verdict read as unchanged) stays. The scenario `forged_latest_fingerprint_leaves_the_rehash_alone_and_is_never_read_as_clean` forges `file_versions.fingerprint` of `F1@v1` twice: on the fixture with its five files and no claims, the audit completes with no mismatch, `files` `[]`, and no `E3401`; on the fixture with its ten claims, the audit returns `E3203` or a report whose changed verdicts are claims citing `F1@v1` with cause `data changed`, never a clean report. The two halves are split because the re-run follows the re-hash and an `E3203` returns before the report is written. The parse-cache runbook row names the scenario, so the second half is flipped to "no change" there. This corrects the r1 entry (2026-12-09, item 2) and closes what the c2 entry above left untested.

**Why.** Review f1 (`reviews/2026-12-10-p8-followup.md`); owner ruling 1 of 2026-12-10, as the review's builder prompt states it.

**Unverified in the sandbox.** The scenario is in `tm-core`'s `scenarios` test binary, which links DuckDB. Which of the two accepted outcomes the second half meets today is an inference from `table_of` and `locate_bytes` (`E3203`: the cache misses under the forged fingerprint, the disk does not match it, and the bytes are not kept). Host run of 2026-12-11: the scenario passed with the 12 others in `audit_tampering`; a passing run does not show which arm it took, so today's outcome stays unobserved.

## 2026-12-10 P8 follow-up (p8-followup) f2: no script under `scripts/ci/` passes as a no-op

**What.** The c3 entry above left the scripts' own guards for the owner's ruling; the ruling (2026-12-10) removes them. Every branch under `scripts/ci/` that exited 0 without doing its check, and what became of it:

- `smoke.sh`: no binary given, or the binary not executable, printed "no-op" and exited 0; a binary present on the bind mount but without its mode bit would have passed the smoke step without running `tm`. Now four checks, each exit 2 with a message on standard error: no binary given, the binary absent, the binary not executable where the script runs, the fixture lacking `claims/` or `de.tsv` (the fixture guard also exited 0). The header's "Until the tm binary exists the script is a no-op that passes" is gone.
- `spec-drift.sh`: without `docs/spec` it exited 0; without `docs/errors.md` the catalog comparison was skipped and the four spec comparisons alone decided the exit. Now a missing `docs/spec` is exit 1 and a missing `docs/errors.md` is a failure like a differing one, as is an unset `TM_ERRORS_OUT`.
- `check-owner-cap.sh`: without `crates/` it exited 0; now exit 1. Its check 3 prints "no binary crate other than tm-cli exists yet (gate A)" and exits with the status of checks 1 and 2; that stays, since item 8 says the set is empty in gate A and that part passes, and the exit carries the two checks that ran.
- `bench-index.sh`: without `crates/tm-core/examples/index-rebuild.rs` it exited 0; now exit 1. Without `TM_BENCH_CHAIN` the folded count is not compared with `EVENTS`; that stays, since the chain is then generated fresh at `EVENTS` and the budget check runs either way.
- `symbol-versions.sh`: none; a missing binary is exit 2 and a failed check exit 1.

The workflow's header comment no longer says the scripts keep their guards. The design needs no edit: item 8 describes what each script checks and names no no-op, and the P0 row's "no-ops until their phase" is the jobs' history, as the c3 entry says. Each new branch was run here: `smoke.sh` with no argument, a missing path, a non-executable file, and a missing fixture exits 2 with its message; `spec-drift.sh` with `docs/errors.md` moved aside exits 1 naming it. This replaces the c3 entry's last paragraph.

**Why.** Review f2 (`reviews/2026-12-10-p8-followup.md`); owner ruling 2 of 2026-12-10. A guard that makes a check a no-op when its input is absent hides the check's failure once the input is expected (2026-11-23 P5 review follow-ups entry above).

**Unverified in the sandbox.** actionlint is not installed here; the workflow file parses as YAML, and only its header comment changed. The smoke step itself runs only on GitHub. The host run of 2026-12-11 had no actionlint either; `bash -n` passed on every script there.

## 2026-12-10 P8 follow-up (p8-followup) f3: the export renders the audit page from the report JSON and copies no stored page

**What.** Section 9's `view.export` row and 11.20's prose and `audit.html` row were edited first (e3467d1). The export copied both report files from the record's `audit/` directory, each only while it verified: the JSON when its object hashed to its name (the n5 entry of 2026-12-07 above), the page when it also equaled `audit::html` of that object byte for byte (the t8 entry above), and the design said only that the files are copied "when they are there". Now `bring_audit_report` reads the record's `audit/<hash>.json` alone: when it hashes to its name, the JSON is copied into `DIR/audit/` and `DIR/audit/<hash>.html` is written beside it, rendered from that JSON by this binary's `audit::html`; when the JSON is absent or does not hash to its name, neither file is written, each is recorded in `Written.audit_skipped`, and the pages say the report is not in this export. No comparison with a stored page remains, and a stored page is never copied: `verified_report` replaces `report_file_verifies`, and the pages' link rule (`in_export`) asks the same question of the JSON. Files a `tm audit --out DIR` left in `DIR/audit/` are kept as before. The side effect t8 accepted, a page an earlier `tm` rendered differently being skipped, is gone: that page is replaced by this binary's render. The export test now asserts that the exported page equals `audit::html` of the exported JSON and the JSON is a copy of the record's; that a report whose stored page was edited outside its `tm-data` block, or removed, is still in the export with its page rendered from the JSON and without the edit; and that a report whose JSON was edited, or removed with its page left, is skipped with both files recorded, neither written, and the audit and index pages linking nothing. This corrects the t8 entry above and narrows the n5 entry of 2026-12-07 to the JSON.

**Why.** Review f3 (`reviews/2026-12-10-p8-followup.md`); owner ruling 3 of 2026-12-10: the JSON is the hashed object and the page is derived from it, so the export derives it.

**Unverified in the sandbox.** The export test is in `tm-core`'s library test binary, which links DuckDB. Host run of 2026-12-11: the eight `view_export` tests passed, this one included; `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo check --workspace --all-targets --locked`, `cargo test -p tm-cli`, and `scripts/ci/spec-drift.sh` against a fresh `TM_ERRORS_OUT` passed on the host the same day.

## 2026-12-10 P8 follow-up (p8-followup) f4: the skip note names the JSON's condition

**What.** `tm view`'s note for a skipped report file said "{rel} in the record no longer hashes to its name", and `Written.audit_skipped`'s doc said the same of the file's content; under f3 the one condition is the record's `audit/<hash>.json`, absent or not hashing to its name, and the page is never read. The note is now "not in the export: {rel}; the record's report JSON is absent or does not hash to its name; the pages say the report is not in this export", and the field's doc says the same. No test asserts the note's text. This corrects the wording the t8 and n5 entries' code carried, as review f4 found.

**Why.** Review f4 (`reviews/2026-12-10-p8-followup.md`); owner ruling 4 of 2026-12-10.

## 2026-12-10 P8 follow-up (p8-followup) f5: item 72 points at 11.19's always-applied list

**What.** Item 72 still called the built-in names "the `harness.env_vars` list (default `AGENTBOX_SESSION` and `CLAUDECODE` ...)", wording that reads as a default a `settings set` replaces. Since the r2 entry (2026-12-09, item 3) 11.19's paragraph makes the built-in list always applied and the setting additive. Item 72 now says "the built-in list, `AGENTBOX_SESSION` and `CLAUDECODE`, plus the names `harness.env_vars` adds (11.19)". Design only; the code already does this. This completes the r2 entry's design edit.

**Why.** Review f5 (`reviews/2026-12-10-p8-followup.md`); owner ruling 5 of 2026-12-10.

## 2026-12-10 P8 follow-up (p8-followup) f6: the c1 entry lists every non-hashed output that uses `serde_json`'s formatting

**What.** The c1 entry above said only the `tm-data` blocks use `serde_json`'s formatting. Its Hashes paragraph now also names `audit::html`'s table cells and the view pages' cells (`Value::to_string` for a non-string value), `tm-cli`'s text and `--json` output (`to_string_pretty`), and `gen-chain`'s `expected.json` (`to_string_pretty`), which CI's record regeneration step compares byte for byte with `conformance/record/*/expected.json`, so a change in the pretty-printer fails CI loudly. None is hashed; the entry's conclusion stands. This corrects the c1 entry above.

**Why.** Review f6 (`reviews/2026-12-10-p8-followup.md`); owner ruling 5 of 2026-12-10.

## 2026-12-10 P8 follow-up (p8-followup) f7: the remaining "last audit" wordings say "last completed audit"

**What.** The t7 entry above renamed the pages' headings and `tm audit last`'s help; three doc comments in `view/pages.rs` (`AuditView`, and the `audit` field of the index and audit page structs) and `docs/user/getting-started.md`'s section 6 still said "the last audit". They say "the last completed audit" now. Comments and a user doc only. This completes the t7 entry.

**Why.** Review f7 (`reviews/2026-12-10-p8-followup.md`); owner ruling 5 of 2026-12-10.

## 2026-12-10 P8 follow-up (p8-followup) f8: the item 1 entry names the commits the invalid workflow covered

**What.** The item 1 entry above said "no CI job ran on any content commit of p8-cli". The file was invalid from 4f374a0 to c213594 and no further: its sentence now says the 30 commits `4f374a0^..c213594`, and that p8-cli's earlier commits carried a valid file, so whether CI ran on them turns on a pull request or a dispatch, not the file. Counted here: 30 commits in that span, and 35 commits after the merge base of c213594's two parents, 6e38892 (2026-12-02; the first p8-cli commit is dated 2026-12-03), up to but not including 4f374a0; the review counted 36 from 2026-12-02, which this entry does not adopt, since the count here is `git rev-list`'s on this clone. This corrects the item 1 entry above.

**Why.** Review f8 (`reviews/2026-12-10-p8-followup.md`); owner ruling 5 of 2026-12-10.

## 2026-12-11 P8 follow-up addendum (p8-cache) f9: the export writes the verified report's canonical text and reads the record's JSON once

**What.** `bring_audit_report` (`ops/view_export.rs`) verified the record's `audit/<hash>.json` (`verified_report`: the file read, its object hashed to the name) and then copied the file with `std::fs::copy`, a second read, so a write between the two reads, or an edit that keeps the canonical object (whitespace, member order, `\u` escapes), put a JSON in the export that was not the text `tm audit` wrote, beside a page rendered from the verified object. The export now writes `tm_formats::canonical::canonical(&report)` plus a newline, the bytes `audit::write_report` writes, so the exported JSON is the verified object's text and nothing is read from the record's `audit/` a second time. In the normal case the bytes are identical to the record's file, and the export test keeps its "copy of the record's" assertion; it gains one case that reformats the record's JSON with whitespace (`serde_json::to_string_pretty`, which still hashes to the name) and asserts that the report is in the export and the exported JSON is the canonical text, not the reformatted file. No design edit: section 9's `view.export` row and 11.20 say the JSON is copied when its canonical object hashes to its name, and the canonical text of that object is what is written.

**Why.** Review f9 (`reviews/2026-12-10-p8-followup.md`, addendum of 2026-12-11); owner ruling of 2026-12-11, as the addendum's builder prompt states it.

**Unverified in the sandbox.** The export test is in `tm-core`'s library test binary, which links DuckDB.

## 2026-12-11 P8 follow-up addendum (p8-cache) f10: `check-owner-cap.sh`'s check 3 detects a binary crate by its `src/bin` directory too

**What.** Check 3 of `scripts/ci/check-owner-cap.sh` found a binary crate by `src/main.rs` or a `[[bin]]` table and would have missed a crate whose only binaries are under `src/bin/` (Cargo's autobins), so its kept "no binary crate other than `tm-cli` exists yet" branch was safe only while no crate had one. The test now also takes `[ -d "$dir/src/bin" ]`. No crate has such a directory today, so the script's result is unchanged; `bash -n` and the script itself ran here (check 3 still reports the gate A branch). This completes the f2 entry of 2026-12-10 above, which kept the branch.

**Why.** Review f10 (`reviews/2026-12-10-p8-followup.md`, addendum of 2026-12-11); owner ruling of 2026-12-11.

## 2026-12-11 P8 follow-up addendum (p8-cache) f11: the item 1 entry dates p8-cli's merge base 2026-12-02

**What.** The item 1 entry of 2026-12-09 above said p8-cli's 35 earlier commits ran "from its merge base on 2026-12-03"; the merge base of c213594's two parents is 6e38892, p8-view's merge on `main`, dated 2026-12-02 (`git log -1 6e38892`), and 2026-12-03 is the date of the first p8-cli commit, 4bd86ae. The sentence now reads "after its merge base 6e38892 (2026-12-02)". The f8 entry of 2026-12-10 above carried the same slip in its count sentence ("the merge base of c213594's two parents (2026-12-03)"); it now dates the base 2026-12-02 and the first p8-cli commit 2026-12-03. The counts (30 and 35) are unchanged. This corrects the item 1 entry and the f8 entry.

**Why.** Review f11 (`reviews/2026-12-10-p8-followup.md`, addendum of 2026-12-11); owner ruling of 2026-12-11.

## 2026-12-11 P8 follow-up addendum (p8-cache) f12: the forged-fingerprint scenario pins each half to one outcome and gains the qualitative-claim case

**What.** `forged_latest_fingerprint_leaves_the_rehash_alone_and_is_never_read_as_clean` accepted `E3203` or a changed verdict in its second half where the code took one arm (`E3203`), so the `Ok` arm's assertions never ran, and it had no case for a claim with no assertion check. It is now `forged_latest_fingerprint_changes_no_audit_result`, written in its final form for this branch (owner ruling of 2026-12-11): once the check path reads each cited version's fingerprint from the chain (Part 3 of this branch, the runbook's second parse-cache row), a forged `file_versions.fingerprint` changes no audit result, so every half asserts no change. Three halves, each pinned: the re-hash on `Fx::registered()` (no claims: `files` `[]`, no mismatch, no error); the re-run on the ten claims (every claim citing `F1@v1` has an assertion check: the audit completes, ten re-run, no verdict change, no error); and the re-run on `Fx::registered()` plus one qualitative claim citing `F1@v1` whole (no assertion check: the claim's evidence holds at add time, the audit re-runs the one claim, no verdict change, no error). The name no longer claims "never read as clean", since a clean result is now what the test demands. The runbook's second parse-cache row names the new name and says the scenario passes in that form once the row is built; the f1 entry of 2026-12-10 above described the old two-arm form, which this supersedes. Until Part 3 lands, the second and third halves fail against the code, which still reads the cited fingerprint from the index; the sandbox cannot run them either way.

**Why.** Review f12 (`reviews/2026-12-10-p8-followup.md`, addendum of 2026-12-11); owner ruling of 2026-12-11: write the scenario in its final form for this branch.

**Unverified in the sandbox.** The scenario is in `tm-core`'s `scenarios` test binary, which links DuckDB.

## 2026-12-11 P8 (p8-cache) item 8, part 2: the parse cache is a memo of the pinned table, checked at every load, never a verdict's only input, and verified by `tm audit` (owner ruling, 2026-12-07: the review's option 3, all three parts)

**What.** The design was edited first (item 48 states the trust model in one place; 5.3 gains the parse-cache row; 7.2, 7.3, section 9's `claim.add`, `claim.check`, `claim.update_text`, `audit`, and read-interface rows, section 10's `files.rows` and `claims.evidence`, 11.16's `claim.checked` row, 11.17, 11.20's claim page row, item 80, item 82, and the Verification Plan's Error codes row follow it; `docs/spec/claims.md` and `docs/spec/formats.md` mirror 7 and 11.16 and 11.17). The code then:

- (a) The schema check. `tm_files::parse::matches_spec` compares a batch's fields with `spec_schema` (names in spec order, item 47's Arrow types, nullable). `ops::table_of` takes the version's located bytes and reads the cache through `cached_table`, which returns a batch only when the file reads as Parquet and matches the spec; anything else is a miss, and `parse_pinned` parses the table from the bytes and rewrites the cache file. A bad cache therefore never reaches the Checker's `Table::from_arrow` or the Core's key test, so it never produces `E5001` or `E3102`. The Parquet round trip of item 47's schema was checked here outside the workspace with the pinned `arrow` and `parquet` 60.1.0: name, type, and nullable come back equal with no metadata, and `RecordBatch` equality holds for a full and an empty batch, so a valid cache is a hit and the audit's comparison has no false positive from the round trip.
- (b) No verdict without the bytes. `claim_check::cited_versions` locates each cited version once (`locate`: one hash of the disk file, the 7.3 facts, and `Bytes::OnDisk` when it matches, else the kept object, else `None`). `run_checker` runs the Checker only when every table the steps or the `cells` citations name has its bytes; otherwise `Checker::Unavailable` and `check` records `not_checkable_members`: `assertion` `{"outcome":"not_checkable","observed":null,"expected"}` with `expected` from `Assertion::expected_json` (new in `tm-formats`, used by the Checker's `run` too), and the other members as for a claim the Checker does not run. The 11.16 body check accepts `observed` `null` (`Form::Null(&Form::Observed)` in `events/claims.rs`); no body gains or loses a key, and the Python reference does not check `observed`'s form. This holds on every path item 8 lists: `claim.add`, `claim.check`, `claim.update_text`, `claim.supersede` (through `check`), the pinned key test (`cited_table`, `E3203` when the bytes are absent, unreachable since the 7.3 cell runs the test only where they are present), `tm audit`'s re-run (through `check`); `claims.evidence` is refused with `E3203` naming the versions (`Checker::Unavailable`), and `files.rows`, `checker.preview_steps`, and `claim.add`'s `E6003` key validation go through `pinned_table`, which locates the bytes first and refuses with `E3203` whatever the cache holds. The claim page shows the recorded assertion as `not checkable` through the existing `outcome_html`.
- (c) The audit. `audit::verify_parse_caches` runs after the re-hash and before the re-run: for every version in `claim_cites` with a spec and available pinned bytes, it parses the table from the bytes, compares it with the cached batch (`RecordBatch` equality), rewrites the cache, and when a cache file existed and differed or did not read, reports `E3402`, parse cache differs (the next free number in the `34xx` block; `docs/errors.md` regenerated), with the version as `subject` and a message naming the path and the claims citing it; an absent file is written without a report. The re-run then reads the bytes-derived cache, and `cause` is `cache differed` for a changed verdict on a claim citing such a version, before the engine and checker causes, so `data changed` means the data. `audit.json`'s shape is unchanged: the finding is in `Report.errors`, which `tm audit` prints and `--json` carries beside the report, as `E3401` is; the cache is derived and the audit leaves it equal to the bytes, so nothing persists for the report to record. Decided here without guidance; item 80 says so.
- `E5001` has no producing test again and is named in the Error codes row with its reason (every remaining site is an engine fault or an internal invariant); `E3402` is produced by the audit scenario. `error_codes.rs` is unchanged and reads the sentence.
- Tests whose expectation changed: `verdict_data_changed` and the CLI audit test asserted that after `de.tsv` was edited (cited whole by C1 to C6, not kept) no verdict changed, and that C10 alone changed after `samples.tsv` was edited, with assertion `holds`; now C1 to C6 change too (evidence `holds` with the flag, assertion `not_checkable`, cause `data changed`) and C10 changes on both checks (`not_checkable`, `not_checkable`), seven changes, and no `E3402` since no bytes were compared. The parse-cache CLI test asserted an `E5001` verdict for C1 and an `E3102` refusal for C10; it is `a_parse_cache_file_of_another_schema_is_a_miss_reparsed_from_the_pinned_bytes` and asserts the bytes' verdicts, no error verdict, and the cache files rewritten. `claim_pages` and `holds_scan` are unchanged and keep their goals: the fixture's bytes are present, and no outcome but `holds` is shown as holds.
- New tests: `with_the_pinned_bytes_unavailable_the_assertion_is_not_checkable_and_the_cache_is_not_read` (CLI: the file edited and its cache replaced; evidence per 7.3, assertion `not_checkable` with `observed` null and the recorded `expected`, the cache bytes untouched, `claim evidence` and `file rows` refused with `E3203`); `a_parse_cache_with_an_altered_value_is_reported_under_e3402_and_the_verdicts_come_from_the_bytes` (scenario: G10's fold change altered in the cache at the right schema; the audit reports `E3402` naming `F1@v1`, `de.tsv`, and C1 to C6, changes no verdict recorded over the bytes, rewrites the cache; with the claims added over the altered cache, C2 reads as holding, the audit reports it `fails` with cause `cache differed`, and a re-check then records the bytes' verdict); `a_claim_page_for_a_version_whose_bytes_are_gone_shows_the_assertion_as_not_checkable` (CLI: `de.tsv` deleted, the page's assertion span `not-checkable`, no holds or fails span, the Evidence section's `E3203`, and the `claims.show` entry equal to the verb's `--json`).
- `docs/user/claims.md` says when an assertion is `not checkable`; `docs/user/getting-started.md`'s audit section says what a table edited by hand does to the assertions and what the audit does with the cache. Neither guide described a verdict for a deleted or changed file before. The runbook's first parse-cache row is done.
- Cost: one hash of each cited version per check, as 7.3 already charged (the facts and the location share it), and one per `claims.evidence`, `files.rows`, and `checker.preview_steps` call; one parse per cited version per audit.

**Why.** Owner ruling of 2026-12-07 on review item 8 (`reviews/2026-12-07-p8-cli-design-decisions.md`): option 3, all three parts, before gate A acceptance. This supersedes the entries of 2026-12-03 on item 2 ("the CLI audit test edits the table a claim cites by key") and on the parse-cache ruling ("a parse-cache file of another schema is an `E5001` verdict ... and an `E3102` refusal"), and the item 8 entry of 2026-12-07 that deferred the work to this branch.

**Unverified in the sandbox.** Every test named above links DuckDB; the outcomes are read from the code and the host run decides. `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo check --workspace --all-targets --locked`, `cargo fmt --all --check`, `cargo test -p tm-formats --locked`, and spec-drift ran here.

## 2026-12-11 P8 (p8-cache) item 8, part 3: the check path reads each cited version's fingerprint and parse spec from the chain (re-audit r1; owner ruling, 2026-12-09)

**What.** Item 80 and section 9's audit row were edited first: the re-run, through the check path it shares with `claim.add`, `claim.check`, `claim.update_text`, and `claim.supersede`, reads each cited version's pinned fingerprint from its `file.version_added` and its parse spec from its `file.parse_spec_set`, both on the chain by event ID, so a forged `file_versions` fingerprint or `parse_specs` row changes no audit result and no verdict, on the latest version or any other; `--since`'s trust in the stat cache is the one index input that stays, by design. The code: `ops::pinned_version` (the index row's fingerprint replaced by the chain's through `read_version`; the kept state stays the index's) and `ops::spec_on_chain` (the `parse_specs` row's `event_id`, the event read through `index::read_event`, `E2103` when it is not a `file.parse_spec_set`); `claim_check::cited_versions` collects the candidates under one transaction and then resolves each on the chain before locating its bytes, so the 7.3 facts, the cache key, the located bytes, and `versions.parse_specs` are the chain's; `pinned_table` (`files.rows`, `checker.preview_steps`, `claim.add`'s key validation) and the audit's `verify_parse_caches` do the same. The scenario `forged_cited_fingerprint_and_spec_rows_do_not_change_the_audit_result` forges `F1@v1`'s `file_versions.fingerprint` and `F1`'s `parse_specs` spec and fingerprint on the ten-claim fixture and asserts a completed audit with ten re-runs, no verdict change, no mismatch, and no error (no `E3402`: the cache is keyed by the chain's fingerprints), then re-checks C2 and asserts the chain's verdict (`fails`) with the chain's spec fingerprint in `versions.parse_specs`. The f12 scenario, `forged_latest_fingerprint_changes_no_audit_result`, written in this final form on this branch, passes from this commit on. The runbook's second parse-cache row is done. This completes the r1 entry of 2026-12-09 (item 2) and the f1 entry of 2026-12-10, whose sentences on the re-run's index inputs no longer hold, and supersedes the m2 entry's "not changed here" paragraph of 2026-12-07.

**Why.** Owner ruling on r1 (2026-12-09): the cited-version part is built with the parse cache. Section 9's resolve-by-ID rule: the index finds candidates and the chain is the baseline; with part 2 making "the pinned bytes are available" the gate for every verdict, that gate must be decided against the chain's fingerprint, not a row anyone with the cache directory can edit.

**Unverified in the sandbox.** The scenarios link DuckDB.

## 2026-12-12 P8 (p8-cache) owner decisions A and B: `claim.add` keeps cited versions (built on its own branch); `tm status`'s second equivalence is decided only from pinned bytes (built here)

**What.** Two rulings on `reviews/2026-12-12-p8-cache.md`, recorded before the work they govern.

- **A. `claim.add` keeps cited versions.** An owner's `claim.add` is a first promotion: D4 ("bytes are copied on first citation by a promoted claim"), 6.2 ("Kept: first promotion citing it, or `tm file keep`"), and 7.1 ("owner claim: added (main chain) == promoted") read together say so. So `claim.add` keeps each cited version not yet kept, under `keep.budget_mib` (5.5, OQ5) and with the fingerprint-only choice 6.2 gives a promotion. The review's item 4 found the design inconsistent here: section 9's `claim.add` row lists no keep while `draft.promote`'s row does, CUJ 6's Then lists none, and `docs/user/getting-started.md` section 8 says the first promotion copies the cited version and an owner keeps a version "before that" by hand. Those three now disagree with D4, 6.2, and 7.1 and are edited when the keep is built. It is not built on p8-cache: it is built on its own branch before gate A acceptance, and `docs/design/runbook-to-p1.md` section 6 gains a row saying so and naming the three places. The review's option 2 (no keep at add; a note from `tm claim add` when a cited version is unkept) and option 3 (a setting, with option 2 as the default) were rejected: an owner who edits a cited table during the acceptance exercise would lose every assertion on it (7.2, item 48), which the keep prevents at the cost of one copy per cited version.
- **B. The second equivalence is decided only from pinned bytes.** `tm status`'s hand-edit path (review M1) decides whether a new version is the same table by key, and so `metadata_only`, only when the previous version's pinned bytes are available (kept, or on disk and matching the chain's fingerprint), parsed from those bytes under the parse spec and checked against it like every other reader (item 48 (a)); the parse cache alone never decides it. When the bytes are unavailable no label is written (the version is `content_changed`) and 5.6's `evidence moved` flag is raised as for any other new version. Built on this branch as M1 (the entry below).

**Why.** Owner rulings of 2026-12-12 on the two questions the review left to the owner (its verdict and item 4; M1's second half). For A, D4 via 7.1 is the design's own answer and the acceptance exercise is the reason to decide now. For B, 5.6's `evidence moved` row and section 8 rule 2 suppress the flag for a `metadata_only` version, so a label resting on the cache alone would let a cache with altered values hide a content change from the citing claims (the review's M1), the one thing item 48 (b) says the cache may never do.

## 2026-12-12 P8 (p8-cache) n1: 5.3's parse-cache row says "no verdict of holds or fails is recorded"

**What.** The row said "no verdict is recorded and no table is served unless the pinned bytes are available". A `claim.checked` with the assertion `not_checkable` is a recorded verdict (the glossary: holds, fails, not checkable, or error), and 7.2 says that is what is recorded when the bytes are unavailable. The row now says "no verdict of holds or fails is recorded". Design only.

**Why.** Review n1 (`reviews/2026-12-12-p8-cache.md`); owner ruling of 2026-12-12 on the six Nits.

## 2026-12-12 P8 (p8-cache) n2: 7.3 and item 80 state the hashes as they are

**What.** 7.3 said one hash of each cited version per `claim.add`, and item 80 said the audit "already reads each file once to re-hash it". The code hashes more: `claim_add::validate` locates each `cells` citation's pinned bytes through `pinned_table` to validate its keys, and `check`'s `locate` hashes every cited version again; `claim.supersede` runs the same `validate` and `check`; `tm audit` hashes a cited file in the re-hash, in `verify_parse_caches` (`pinned_bytes`), and once per citing claim in the re-run's `locate`. 7.3's cost sentence (mirrored in `docs/spec/claims.md`) and item 80 now say so. The review's other option, passing the located bytes from `validate` to `check` and from `verify_parse_caches` to the re-run, was not taken: the tables are small in gate A, the extra hashes buy a check path with one entry (`cited_versions`) that every caller shares, and the saving would need `check` to accept bytes it did not locate. Design only.

**Why.** Review n2 (`reviews/2026-12-12-p8-cache.md`); owner ruling of 2026-12-12 on the six Nits.

## 2026-12-12 P8 (p8-cache) n5: the guides say what an edit or a deletion without a keep does to a claim, and that `tm file keep` prevents it

**What.** `docs/user/getting-started.md` section 7 said what an edited, unkept table does to the assertions and not what prevents it; section 8 said nothing of the claims. Section 7 now names `tm file keep` before the edit as the prevention and says an in-place re-sort of a kept table is `metadata only` and flags nothing (item 48 (d), owner ruling B); section 8 gains a paragraph: until a version is kept, editing or deleting its file makes every citing claim's assertion `not checkable` and raises `evidence moved` until the bytes are restored or the claim is superseded by one citing the new version, and a `cells` citation's evidence check goes `not checkable` too. `docs/user/claims.md`'s verdict bullet says the page states the reason beside the word (n4) and adds the flag and its clearing. Neither guide names `tm claim accept`, which 5.6 lists as a clearing action: it is not a gate A verb (section 12, item 83), and a guide names only commands the reader has. Section 8's first sentence ("The first promotion of a claim copies the cited version; before that you can keep a version yourself") is left as it is: owner ruling A (above) changes it on the branch that builds the keep at `claim.add`.

**Why.** Review n5 (`reviews/2026-12-12-p8-cache.md`); owner ruling of 2026-12-12 on the six Nits.

## 2026-12-12 P8 (p8-cache) M1: `tm status`'s hand-edit path decides the second equivalence only from the previous version's pinned bytes, with the cached table checked against the spec at load (owner ruling B)

**What.** 5.6's `evidence moved` row, section 9's `status` row, item 45, and item 48 (its new (d)) were edited first (5a8dc9a). `ops/status.rs`'s `hand_edit` loaded the previous version's cached table with `parse_cache().load` under the index row's fingerprint and the index's spec, with no schema check and no test that the previous bytes were available, and handed it to `tm_files::version::equivalence` as the previous version's table; the `content_label` it wrote (`metadata_only` for the same table by key) is what 5.6's `evidence moved` row and section 8 rule 2 use to suppress the flag on every citing claim, so a chain event rested on the cache alone, on a path item 8 did not list. Now: the previous version's fingerprint is the chain's (`read_version`), the spec is the chain's (`spec_on_chain`), and the second equivalence is decided only when the previous version's pinned bytes are available, read through `kept_bytes` (the disk holds the candidate, which differs from the previous version by construction, so those bytes are the kept object or nowhere) and parsed through `table_of`, which checks the cached batch against the spec at load and re-parses a miss from the bytes, rewriting the cache (item 48 (a)); the candidate's table is parsed from the file on disk as before. With the bytes unavailable no table is compared: the version is `content_changed` (unless the decompressed fingerprints agree) and the flag follows. A table that does not parse under the spec, previous or candidate, gives no second equivalence, as the candidate's parse failure did before; other errors propagate. Every reader of the cache now goes through `cached_table`, the one `load` call in the workspace: `table_of` (the check path's `cited_table`, `pinned_table` for `files.rows`, `checker.preview_steps`, and `claim.add`'s key validation, and `hand_edit`) and the audit's `verify_parse_caches`. Three CLI tests: a kept table re-sorted in place is `metadata_only` and flags no citing claim; the same edit of a table never kept is `content_changed`, flags C1 to C6 `evidence moved`, and leaves the cache file unread; a cache of another schema under the kept previous version is a miss, re-parsed from the kept bytes and rewritten, and `tm status` refuses nothing.

**Why.** Review M1 (`reviews/2026-12-12-p8-cache.md`); owner ruling B of 2026-12-12 (the entry above): the label that suppresses `evidence moved` may not rest on the cache alone, the one thing item 48 (b) forbids.

**Unverified in the sandbox.** The three CLI tests link DuckDB.

## 2026-12-12 P8 (p8-cache) m1: item 80 names the index inputs that remain, and each chain event is bound to the row that names it

**What.** Item 80 and section 9's audit row were edited first (92f75e2). They said "one input still rests on the index by design" (`--since`) and "a forged `file_versions` or `parse_specs` row changes no result", which was wider than the code: the fingerprint and the spec are the chain's, but the kept state (`file_versions.kept_object`, `fingerprint_only`), `files.removable` and `retired`, each candidate row and its `event_id`, and the candidate sets are the index's. The design now lists them and says what a forgery there does, traced on the code: `not_checkable`, `E3203`, or `E2103`, never clean. Code: `read_version` refuses with `E2103` when the `file.version_added`'s `version` is not the row's handle, and `spec_on_chain` when the `file.parse_spec_set`'s `file` is not the file asked for, so an `event_id` pointing at another file's real event is refused rather than read as that file's fingerprint or spec (before, both accepted it, and the result was `not_checkable`, `E3203`, or a parser refusal). The check sits in `read_version`, so `pinned_version`, the audit's re-hash, `file.keep`, `file.hash`, and `tm status` all carry it. The scenario `a_file_versions_or_parse_specs_event_id_naming_another_files_event_is_e2103` rebinds F1's `parse_specs` row to F2's event and, on a fresh fixture, F1@v1's `file_versions` row to F2@v1's event, and asserts `E2103` from the audit and from `tm claim check C1` in each. This corrects the part 3 entry of 2026-12-11 above ("`--since`'s trust in the stat cache is the one index input that stays") and the part 2 entry's "unreachable" for the pinned key test's `E3203`, which a `kept_object` forged onto an unkept version reaches.

**Why.** Review m1 (`reviews/2026-12-12-p8-cache.md`); owner ruling 2 of 2026-12-12: narrow the sentence to what is true and add the binding checks.

**Unverified in the sandbox.** The scenario links DuckDB.

## 2026-12-12 P8 (p8-cache) n3: `tm audit` rewrites a cache file only when it differs

**What.** `verify_parse_caches` called `parse_pinned`, which stores the batch unconditionally, so every cache file was rewritten on every audit while item 80 says a cache "that differs ... is rewritten" and "a cache file that is absent is written". `parse_pinned_table` (`ops/mod.rs`) now parses without storing; `parse_pinned` is that plus the store, for `table_of`'s miss; and the audit stores only when the file was absent or the batch differs. The altered-value scenario asserts that the second audit, which finds the cache equal to the bytes, leaves the file's modification time where the first audit's rewrite put it.

**Why.** Review n3 (`reviews/2026-12-12-p8-cache.md`); owner ruling of 2026-12-12 on the six Nits.

**Unverified in the sandbox.** The scenario links DuckDB.

## 2026-12-12 P8 (p8-cache) m2: the audit's cache check takes its cited versions from the claims' content on the chain, not from `claim_cites`

**What.** Item 80 and section 9's audit row were edited first (218625b). `verify_parse_caches` took its version set and the citing refs from the index's `claim_cites`, while the re-run's tables came from each claim's content read from the chain, so a `claim_cites` row deleted, or absent after a fold that skipped it, left that version's cache unverified and `check` then read it as it was. `audit.rs` now resolves the re-run's candidates once (`rerun_candidates`: the `claims` row and the `verdicts` row of its current revision find the candidate; the stored verdict, the revision's content, and the kind are read from the chain, with the `E2103` revision check as before) and hands the list to both `verify_parse_caches`, whose set is the union of each claim's `content.cited` with the refs collected per version, and `recheck_verdicts`, so the two passes see one set and item 80's "the audit's verdicts come from the bytes" rests on no index row. The chain reads for the claims now happen before the cache check rather than during the re-run, so an `E2103` from a forged `verdicts` row surfaces before any cache is compared. `rehash_files`' `dependents` list still comes from `claim_cites`; the design says so (item 80: a deleted row under-reports `files[].dependents`). The scenario `a_claim_cites_row_removed_from_the_index_removes_no_version_from_the_audits_cache_check` deletes the six `claim_cites` rows of F1@v1, alters its cache at the right schema, and asserts the audit's `E3402` naming F1@v1 and C1 to C6, no verdict change, and the cache rewritten from the bytes.

**Why.** Review m2 (`reviews/2026-12-12-p8-cache.md`); owner ruling 3 of 2026-12-12.

**Unverified in the sandbox.** The scenario links DuckDB.

## 2026-12-12 P8 (p8-cache) m3: the Error codes row's exemptions are one bracketed list, parsed exactly, and a stale exemption fails the test

**What.** The Error codes row was edited first (1c58812). `error_codes.rs` read the exempt codes from the row "up to the end of that sentence" by `split('.')`, and the sentence's first period was inside "7.3", so the parser took "`E5001`, which 7" and exempted `E5001` alone, the intended result by accident; a rewording that moved the "7.3" would have exempted the `E3102` and `E3402` the same sentence names, silently. The row now reads "Not produced by any test: [`E5001`]." followed by prose it says is never parsed, and the test parses exactly the bracketed list after that marker: it fails when the marker or the closing bracket is missing (an empty `[]` is how the row exempts nothing), when an entry is not a backticked `E<nnnn>` code, when a named code is not a gate A catalog code (as before), and now when a named code is in the log, since a test produces it and the exemption is stale. What the test refuses that it accepted before: a row with no exemption list at all (before, an empty set), an unclosed or malformed list, and an exemption for a code the suites produced.

**Why.** Review m3 (`reviews/2026-12-12-p8-cache.md`); owner ruling 4 of 2026-12-12.

**Unverified in the sandbox.** Both tests are in `tm-cli`'s `error_codes` binary, which links DuckDB. The ignored diff needs a `TM_ERROR_LOG` the suites write and is CI's; the new `the_error_codes_row_names_a_parsable_exemption_list_of_gate_a_codes` runs in the workspace suite without the log, so a malformed list fails there first.

## 2026-12-12 P8 (p8-cache) n4: the claim page and `tm claim check` state the reason beside a not-checkable assertion and name `tm file keep`

**What.** 11.20's claim page row was edited first (dad1fa5). The page's assertion span and `tm claim check`'s text said "not checkable" with no reason, so a reader could not tell a reserved citation's `not checkable` from a bytes-gone one without the Evidence section's `E3203`. `view::pages::BYTES_UNAVAILABLE` is the clause, "the cited table's pinned bytes are unavailable; `tm file keep` keeps a version's bytes"; the claim page's verdict block shows it as the assertion text, where "observed ...; expected ..." stands otherwise, when the recorded assertion's outcome is `not_checkable` and its `observed` is `null` (11.16's form for a check the Checker did not run), and `verdict_text` (`tm-cli`'s `commands/mod.rs`) prints it in parentheses after the word in place of the observed and expected values. No format change: the span's class and text are unchanged, so `holds_scan` and the parity test are unaffected, and the index, report, and file pages' cells still show the word alone (11.20: one cell lists a claim's checks). The claim-page CLI test asserts the clause on the page and in the verb's text.

**Why.** Review n4 (`reviews/2026-12-12-p8-cache.md`); owner ruling of 2026-12-12 on the six Nits.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-12 P8 (p8-cache) n6: a conformance envelope case holds a `claim.checked` with `observed` `null`

**What.** No case under `conformance/formats/envelope/` held the valid 11.16 form part 2 added, an assertion `{"outcome":"not_checkable","observed":null,"expected":...}`; the only `observed` case was `bare_observed.invalid`. `claim.checked.observed_null.valid.json` is the `claim.checked.valid` line with that assertion, `steps` `[]`, `final_rows_hash`, `key_map`, and `key_map_hash` `null`, `sql` `""`, `error` `null`, and `versions.parse_specs` `{}`, the body `not_checkable_members` writes; its line and ID were produced by the Python reference (`ids.line_of`) and it is accepted by `tm-formats`' conformance test and by `reference/formats/test_formats.py`. New case only; no existing case changed, and `conformance/checker/` is untouched.

**Why.** Review n6 (`reviews/2026-12-12-p8-cache.md`); owner ruling of 2026-12-12 on the six Nits.

## 2026-12-14 P8 (p8-cache) m4: `tm status`'s hand-edit path parses the previous version's table from its kept bytes and never from the cache, rewriting the cache unreported

**What.** Item 48 (d) and section 9's `status` row were edited first (f96cba8). `ops/status.rs`'s `hand_edit` read the previous version's table through `table_of`, which serves the cached batch whenever it matches the spec and parses the kept bytes only on a miss, so a right-schema cache with altered values under a kept version decided the permanent `content_label` (5.3's window), the one reader whose consequence outlives the next `tm audit`: the audit reports such a cache under `E3402` and rewrites it but never revisits a label. `hand_edit` now calls `parse_pinned`, which parses the kept bytes and stores the batch, rewriting the cache, under the main-chain lock `status` holds for the whole scan; the cached batch is never read on this path. `tm status` does not compare the old cache with the parsed table and reports nothing: `E3402` stays the audit's alone, and a cache that differed before a hand edit is overwritten unreported. This corrects the M1 entry of 2026-12-12 above, whose "parsed through `table_of`, which checks the cached batch against the spec at load and re-parses a miss from the bytes" and title clause "with the cached table checked against the spec at load" no longer hold; item 45, 5.6's `evidence moved` row, and ruling B's "parsed from those bytes" (the A and B entry) were already exact; the A and B entry's clause "and checked against it like every other reader (item 48 (a))" described M1's load-time check of a cached batch and is superseded by this entry: the path loads nothing. The three CLI tests of 922a15a stand as written: the another-schema test asserts a rewrite, which `parse_pinned` does. The scenario `tm_status_decides_the_second_equivalence_from_the_kept_bytes_not_from_a_cache_equal_to_the_edit` keeps F1@v1, edits `de.tsv` so G10's fold change is -2.50, replaces F1@v1's cache with a right-schema batch equal to that edited table, and asserts that `tm status` labels F1@v2 `content_changed`, flags C1 to C6 `evidence moved`, and leaves F1@v1's cache holding -2.40 afterwards.

**Why.** Re-audit m4 (`reviews/2026-12-12-p8-cache-reaudit.md`); the owner's decision of 2026-12-12 that the second equivalence is decided only from pinned bytes. The kept bytes are in the record, a hand edit is an owner action, and the candidate is parsed from disk anyway, so the cache read bought one parse and cost the design's sentence. The review's other option, making the five sentences say the cached batch decides the label when it matches the spec and that a label written in the window is outside the audit's correction, was rejected by the ruling.

**Unverified in the sandbox.** The scenario and the three CLI tests link DuckDB.

## 2026-12-14 P8 (p8-cache) n7: with the bytes unavailable the version is `content changed` unless the decompressed content is the same

**What.** 5.6's `evidence moved` row and section 9's `status` row said that with the previous version's bytes unavailable the new version is `content changed` and the flag is raised as for any other new version; `docs/user/getting-started.md` section 8's paragraph said every edit without a keep flags. Item 45's third equivalence still holds there: a `.gz` or `.bgz` whose decompressed fingerprint, carried on the chain by `file.version_added`, equals the candidate's is `metadata_only`, decided from the chain and the disk, with no bytes and no cache, as item 45 and the M1 entry say. The two rows now carry the exception, and the guide's paragraph carries it in a parenthesis. Design and guide only.

**Why.** Re-audit n7 (`reviews/2026-12-12-p8-cache-reaudit.md`).

## 2026-12-14 P8 (p8-cache) n8: item 80 and the audit row separate a forged value from a deleted candidate row

**What.** Item 80 and section 9's `audit` row said "a forgery there moves a result to `not_checkable`, `E3203`, or `E2103`, never to clean" and then gave two examples that contradict it: a `verdicts` row deleted skips the claim (`rerun_candidates` continues past a claim with no current verdict, so it is counted in neither `verdicts_rerun` nor `verdicts_changed`), and a `claim_cites` row deleted under-reports `files[].dependents`; for that item the report reads as clean. Both now say that a forged value moves a result to `not_checkable`, `E3203`, or `E2103`, never to clean, and that a deleted candidate row drops its item from the audit silently, with the two examples and the counts, the p8-cli re-audit's standing observation. Design only; the m1 entry of 2026-12-12 above carries the old sentence.

**Why.** Re-audit n8 (`reviews/2026-12-12-p8-cache-reaudit.md`).

## 2026-12-14 P8 (p8-cache) n9: on the hand-edit path only a table that does not parse under the spec gives no second equivalence; every other error propagates out of `tm status`

**What.** `ops/status.rs`'s `parsed` treated `Error::Files(_) | Error::Format(_)` as "does not parse under the spec", and `Error::Files` wraps tm_files' `Format`, `Engine`, `Arrow`, and `Parquet` (tm-core's `From` maps `Io` and `Index` to `Error::Io` and `Error::Index`), so a cache write failure in the Parquet writer (the `Io` half already propagated), an engine fault, or an unreadable scratch file on this path became `content_changed` and the flag, while the M1 entry said other errors propagate. It now matches `Error::Files(tm_files::Error::Format(_))` alone, the parser's `E3101` to `E3103` (a text table DuckDB cannot read is `E3102`, a `Format`, so a malformed table still gives no second equivalence and no refusal); everything else propagates out of `tm status`, which writes no version for that file on that run. After m4 this covers a failed cache write inside `parse_pinned` too.

**Why.** Re-audit n9 (`reviews/2026-12-12-p8-cache-reaudit.md`). A label is permanent, so a transient fault must not write `content_changed`; the owner's run of `tm status` is refused with the fault and can be repeated. The review's other option, every `tm-files` error giving no second equivalence as the conservative side, was not taken for that reason.

**Unverified in the sandbox.** No test produces these faults; the path is read.

## 2026-12-14 P8 (p8-cache) owner ruling at the p8-cache merge: the n9 deferral and n10 to n13 are carried to p8-keep

**What.** The addendum of `reviews/2026-12-12-p8-cache-reaudit.md` (at 4c74c35) closed m4 and n7 to n9 as ruled and recorded one deferral under n9 (`crates/tm-files/src/parse.rs:150-155`: a DuckDB fault during the `read_csv` query is classed `E3102` and writes `content_changed`) and four new Nits, n10 to n13. The owner merged p8-cache as 2a1b39f and carried the deferral and the four Nits to the branch `p8-keep`, cut from that merge; the merge commit's message does not say so, and this entry does. n10 takes the reviewer's default: the Parquet half (a candidate under a Parquet spec that does not read as Parquet stops `tm status` where item 45 gives `content_changed`) is recorded with the n9 deferral as one p8-keep item, the parser classing a table that does not parse apart from a read that faulted, for both formats, and naming the path in the Parquet error; the status-local arm the addendum offered as the alternative is not taken. n11 to n13 are the wording corrections the addendum lists, made on p8-keep one commit each.

**Why.** Owner ruling at the merge, 2026-12-14. The deferral and the Nits are not visible from the merge commit or from the branch name, and the next reviewer reads the decisions log for what was carried.

## 2026-12-15 P8 (p8-keep) the parser tells a table that does not parse from a read that faulted, for both formats (the n9 deferral and n10)

**What.** Item 47 and section 9's `status` row were edited first (6e37600). `tm-files`' `parse.rs` mapped every `tm_duckdb::Error::Duckdb` from the `read_csv` query to `E3102` ("cannot read the text table"), so an I/O failure, an out-of-memory stop under `memory_limit`, or an internal fault during that read was a Format error, and `tm status`'s hand-edit path wrote a permanent `content_changed` for it (the n9 deferral); and `parquet_cells` returned the `parquet` crate's error for bytes that are not Parquet, which `tm status` propagated where item 45 gives `content_changed` (n10). Now `parse.rs` holds the rule in one place, `ReadKind`: a table that does not parse under the spec is `E3102` for both formats, the Parquet message naming the path; a fault (an I/O error, out of memory, an engine internal error, an interrupt) is never a Format error and propagates as `Error::Engine`, `Error::Parquet`, `Error::Arrow`, or `Error::Io`; an error whose kind cannot be determined is a fault. The `duckdb` binding carries a query failure as its message alone (`DuckDBFailure(state, message)`, the state being the generic failure code; `duckdb_result_error` gives the message and the binding does not read `duckdb_result_error_type`), so the DuckDB kind is classified by the message's `<Type> Error: ` prefix in `duckdb_kind`, over a table of the 41 exception types DuckDB's `ExceptionTypeToString` names: `Invalid Input` (what the CSV reader throws for bytes that are not the described table) and `Conversion` are the bytes'; every other type and a message with no known prefix are faults; the unit test `duckdb_kind_over_every_prefix` covers every entry. The Parquet kind is read from the crate's error variant in `parquet_kind` (`General`, `EOF`, `NeedMoreData`, `NeedMoreDataRange` are the bytes'; `External`, which wraps an I/O error, `NYI`, and `IndexOutOfBound` are faults), and an error the reader's row-group iterator hands over as text (an `ArrowError::ParquetError` wrapping the Parquet error's display) by the variants' display prefixes in `parquet_text_kind`, tested over each. `tm_files::Error::Parquet` becomes `Parquet { path, source }`, so a reader fault names the file (the table or the parse-cache file), and the parse cache's reader and writer map their errors through it; `E3102`'s row ("type parse failure") is read as the n9 entry read it for text, a table that does not parse under the spec, and no new code is used. One CLI test beside the three of 922a15a: de.tsv's parse-cache file, a Parquet table, registered as F6 under a parquet spec and cited by C11, then replaced by text bytes: `tm status` versions it `content_changed` and flags C11 `evidence moved`.

Callers of the parser and what a fault did before and does now (no caller changed): `tm status`'s hand-edit path, before: a text fault wrote `content_changed`, bytes that are not Parquet stopped the command; now: a fault stops the command, which writes no version for that file on that run, and non-Parquet bytes are `content_changed`. `claim.add` (the `E6003` key validation through `pinned_table`, and the check), `claim.check`, `claim.update_text`, `claim.supersede`, and `table.spec` (`complete_spec`): a parse error of either kind refused the operation before and refuses it now, nothing written; what changes is the code: a text fault was `E3102` and is now the engine's error (exit 1, no catalog code), and non-Parquet bytes were the reader's error and are now `E3102` naming the path. `tm audit` (`verify_parse_caches` and the re-run's `check`): a parse error of either kind propagates and ends the audit, before and now, the code changing the same way. The static view (`claims.evidence` on a claim page, `files.rows`, `checker.preview_steps`): a catalog error is the page's error entry and any other error stops the export (11.20), so a text fault that was an `E3102` entry on the page now stops the export, and non-Parquet bytes that stopped the export are now an `E3102` entry; the two CLI queries refuse with the swapped codes.

**Why.** Re-audit n9's deferral and n10 (`reviews/2026-12-12-p8-cache-reaudit.md`, "## Addendum"); owner ruling at the merge (the entry of 2026-12-14 above) and the rule of 2026-12-15: a label is permanent, so a read that could not be completed for a reason outside the bytes must never write one, and a file whose bytes are not its format is a changed file, not a fault. Classification by message prefix was the fallback the ruling allowed when the binding exposes no error type, kept in one function with a test over every prefix it knows. The status-local arm the addendum offered (classing the Parquet reader's errors as no second equivalence in `status.rs`) was rejected with n10's default: it would have re-admitted a fault inside the reader as `content_changed` for that format.

**Unverified in the sandbox.** The unit tests in `parse.rs` and the CLI test link DuckDB; the DuckDB and Parquet error texts come from the bundled sources read this session (`common/exception.cpp`, `common/error_data.cpp`; `parquet-60.1.0/src/errors.rs`, `arrow-schema-60.1.0/src/error.rs`), not from a run.

**Added 2026-12-16 (review m4).** The text half is pinned end to end: a CLI test registers de.tsv with one data line a field short, sees `tm table spec` refuse it with `E3102` whose message says "cannot read the text table", and, with the good table cited, sees `tm status` version the same edit `content_changed` and flag the claim; an `engine.upgrade` that moves the CSV reader's exception type fails this test. Should the host show a fault there instead of `E3102`, the prefix table in `duckdb_kind` is wrong and the code changes, not the test.

## 2026-12-15 P8 (p8-keep) `claim.add` and `claim.supersede` keep the cited versions not yet kept, through `tm file keep`'s path, in the claim's batch (owner ruling A, 2026-12-12)

**What.** The design was edited first: 6.2's "Set by" cell, 7.1, 5.4 (an "Add a claim" row, and the Supersede row), section 9's `claim.add` and `claim.supersede` rows, CUJ 6's Then, item 74, and 11.20's claim page row; then `docs/user/getting-started.md` (sections 4, 7, and 8), `docs/user/claims.md`, and the runbook's section 6 keep row, marked done. Now `claim_add::add` and `claim_supersede::supersede` keep each version in the claim's `cited` that is not yet kept, as a first promotion does (D4 via 7.1); every gate A owner operation that records a claim revision citing a version is one of these two or `claim.update_text` (`apply` carries `claim.review` only); `claim.update_text` restates a revision's `cited` unchanged and was first left out, which the review's m1 corrected: a revision cites the versions, so it keeps the same way (owner ruling, 2026-12-16; the m1 entry below). The keep is `file_attrs.rs`'s one path, split into the pieces `tm file keep` and the add share: `keep_transition` (6.3), `size_rules` (11.19: `keep.warn_mib`'s confirmation, `keep.budget_mib` with the budget counted over the index's kept bytes plus the versions one add keeps together), and `copy_and_mark` (11.21's copy and the `file.kept`); `plan_cited_keeps` decides before the lock, as `tm file keep` decides its confirmation, and `keep_planned` copies under it. The `file.kept` events carry reason `promotion` and come after `claim.added` and `claim.checked` in the batch (the claim's two IDs are previewed as the batch's first events; `claim.superseded` follows them), one batch for the whole operation. Refusals: `E3202` over the budget before any event or ref, the message naming `tm file keep <version> --fingerprint-only` and `tm settings set keep.budget_mib` (the same message `tm file keep` now gives); a cited version above `keep.warn_mib` without confirmation is `Outcome::NeedsConfirmation` from the Core, and the CLI asks the question `tm file keep` asks and calls again with `Args.keep_confirmed`, a decline adding nothing with exit 0 and the text naming `--fingerprint-only` and confirming, as `tm file keep`'s decline keeps nothing with exit 0 (no code exists for a decline, and none was invented); a file changed between the plan and the copy fails the copy's own hash, `E3203` from `Record::keep`, and the add writes nothing (the earlier copies of that add stay in the content-addressed store as unreferenced objects, as a `tm file keep` whose batch fails leaves its object; no event names them). Not refused and not kept: a version already kept, a fingerprint-only version (5.6: no upgrade; the claim carries `evidence not kept`), a version whose pinned bytes are unavailable (missing, or the file differing from the pinned fingerprint, hashed before the lock; the claim is recorded with 7.3's outcome), and a directory version (item 74: a manifest has no raw bytes; a decision of this entry, since the rulings did not name it). The keep happens whatever the verdict. `tm claim add` prints `kept F<n>@v<m> (N bytes compressed): the first claim citing it` per version and `--json` carries `kept`. The not-checkable reason beside an assertion (11.20, review n4) is now `view::pages::bytes_unavailable_reason`, computed from the `against` versions' kept state: a fingerprint-only version wants its bytes back at its path and `tm file keep` is not named for it (it is refused for one, 5.6), a kept version whose object is missing is `tm audit`'s finding, a version never kept wants its bytes back and `tm file keep` is named as what then keeps them, and with every version available now the clause says `tm claim check` runs the check again; `tm claim check`, `add`, and `update-text` print the same clause. What `tm file keep` does above the size threshold today (unchanged): the Core returns `Keep::NeedsConfirmation` with the size and `keep.warn_mib` before taking the lock, the CLI asks `[y/N]` on standard error and reads standard input, a `y` calls the Core again with `confirm_large`, and a decline prints "not confirmed; nothing kept (use --fingerprint-only ...)" with exit 0; `--fingerprint-only` skips the question and the budget.

Tests. CLI: the fixture's adds keep `F1@v1` to `F5@v1` (five objects), a second claim citing `F1@v1` keeps nothing, the first claim citing a new file keeps it in the add's output, and `tm claim check C1` holds from the kept bytes after `de.tsv` is deleted; a fingerprint-only `F1@v1` stays so through the adds, its claims carry `evidence not kept`, and with the file gone the outcome is 7.3's fingerprint-only column with the reason naming no `tm file keep`; `keep.budget_mib 1` against a 1.1 MB file refuses the add with `E3202` naming the two ways on, with `HEAD`'s `seq`, `batch`, and `last_id`, the claim list, the object store, and the next ref unchanged; a file edited between registration and the add is not kept and the claim is recorded (`holds`, `evidence moved`); `claim supersede` keeps the replacement's new cited version; a re-sort after an add is `metadata_only` with no `tm file keep` in the test (the first test of 922a15a, its keep line removed). Scenarios: each `file.kept` of the fixture shares its batch with the `claim.added` citing it, after it, once per version; two audits after the adds are clean (G13) and a kept object replaced is the third audit's `kept_byte_changed`. Existing tests that reached "bytes unavailable" by never keeping now reach it by fingerprint-only where the owner chose it (`Project::fixture_after`, `Fx::with_claims_after`, `project_after`): `a_re_sorted_unkept_table...` (renamed `..._fingerprint_only_table_...`), `audit_reports_zero_differences_twice_and_audit_last_reads_it_back`, `with_the_pinned_bytes_unavailable_the_assertion_is_not_checkable_and_the_cache_is_not_read`, `a_claim_page_for_a_version_whose_bytes_are_gone_shows_the_assertion_as_not_checkable` (whose text expectation changes under 11.20's edit: the reason names the fingerprint-only way back and no `tm file keep`), `static_view_parity_every_tm_data_entry_equals_the_verb_json`, the scenario `verdict_data_changed`, the scenario parity test, and `view_export.rs`'s `a_refused_query_is_an_error_entry_and_an_unavailable_section`; the explicit `tm file keep F1@v1` after the adds became `E3201` (already kept) in the two other tests of 922a15a (removed), in the scenario `tm_status_decides_the_second_equivalence_from_the_kept_bytes...` (removed, the kept state asserted), and in `flags.rs`'s `a_metadata_only_version_is_the_version_it_equals` (now asserted `E3201`); `file_rows_lineage_keep_removable_rename_panels_and_restore` keeps a file registered after the claims (`F6`) by hand and another (`F7`) as its fingerprint only, `F2@v1`'s owner keep being `E3201`. The kept-object removal stays in the tampering scenarios alone (`kept_byte_changed`, and the new G13 test's third audit).

**Why.** Owner ruling A of 2026-12-12 (the A and B entry above) and the rulings R1 to R6 of 2026-12-15: an owner claim's add is its first promotion (D4, 6.2, 7.1), so without the keep an owner who edited a cited table lost every assertion over it. One implementation (R2) because two keeps would drift on the budget and the size prompt. The keep after the check in the batch, not before: the check reads the disk bytes the keep copies, and a check that refuses leaves no copy behind. A directory version skipped rather than refused: refusing would make every directory version uncitable, which 6.3 does not say, and item 74 already reserves a directory's keep for a later gate.

**Unverified in the sandbox.** Every test named links DuckDB; the host runs them.

## 2026-12-15 P8 (p8-keep) host failures F1: the three keep tests were wrong, the code right

**What.** Three CLI tests of fa0c141 failed on the host. `claim_add_keeps_each_cited_version_once_and_a_check_holds_from_the_kept_bytes` and `claim_supersede_keeps_the_versions_its_replacement_cites` expected a sixth object after a claim kept `F6@v1`, and found five: the host's output shows the add kept `F6@v1` (`kept` names it, `compressed_size` 190, a `file.kept` event), so the keep happened as R1 says; the test's `F6` was a byte-identical copy of `de.tsv`, and 11.21's store is content-addressed, so `F6@v1`'s object is `F1@v1`'s and no file was added. The helper now registers de.tsv's table with one row more, whose bytes differ. `an_add_citing_a_version_whose_file_changed_since_registration_keeps_nothing_and_is_recorded` expected `evidence moved` among the add's own flags; the output shows `kept` empty and evidence `holds` (R4 as ruled) with only `promoted, not reviewed`: 7.3 says `evidence moved` is computed from the stat cache whatever the outcome (item 66), and an add scans nothing, so the flag appears once `tm status` scans the edit. The test now runs `tm status` and looks for the flag there. No code changed; no ruling's expectation changed.

**Why.** Owner's instruction of 2026-12-15 to work from the host's messages: each message showed behaviour within R1 to R6 and a test assumption outside the design (a content-addressed store; a scan-derived flag).

**Unverified in the sandbox.** The three tests link DuckDB.

## 2026-12-15 P8 (p8-keep) host failure F2: `docs/spec/claims.md` regenerated for 7.1's keep sentence

**What.** `scripts/ci/spec-drift.sh` failed on fa0c141: `docs/spec/claims.md` is a copy of design sections 7 and 11.22 (item 93), and 4b77667 added 7.1's sentence on the keep at `claim.add` without regenerating it. The file is regenerated the way the earlier spec commits made it, by copying the named sections of the design verbatim after the `design-sections` marker line, with no hand edit; the one line that differs is 7.1's. `formats.md` and `record.md` were not touched: their committed copies already match under the script's normalization.

**Why.** Item 93's rule that the spec files equal their design sections; the owner's F2 of 2026-12-15.

## 2026-12-15 P8 (p8-keep) D1: a size confirmation at a claim's first keep that is declined or cannot be asked refuses the add with `E3204`, nothing recorded

**What.** The design was edited first: section 9's `claim.add` row (its error list, which `claim.supersede`'s "As `claim.add`" inherits) and 5.5's keep row; the catalog gained `E3204`, "size confirmation at a claim's first keep declined or not asked; nothing recorded", the next free number in `E3202`'s block, and `docs/errors.md` was regenerated from `build.rs`; the guide's section 8 says a decline or no answer refuses the add. The code: `claim_add::size_confirmation_refused` builds the `E3204` error in the Core, its message naming the ways on (answer `y` at a terminal, `tm file keep <version> --fingerprint-only`, `tm settings set keep.warn_mib N`); the CLI's `add_confirming` returns it when the question `tm file keep` asks is declined, or cannot be answered because standard input ended or did not read, so the command exits 1 with the 11.12 object under `--json` and nothing was recorded (the Core had returned `Outcome::NeedsConfirmation` before taking the lock, allocating no ref and copying nothing). A `y` on standard input confirms whether or not standard input is a terminal: the ruling's test (b) pipes `y` and expects the add, so "cannot be asked" is read as "no answer could be read", and a `y` from a pipe is an answer, as it is for `tm file keep` today. The decisions entry of the keep (above) is superseded in its decline clause: R3's "or declined" no longer exits 0 with nothing added. `tm file keep`'s own decline is unchanged: exit 0, "not confirmed; nothing kept"; it confirms without a terminal the same way, by a `y` line on standard input (`confirmed` reads a line whatever standard input is). The CLI test sets `keep.warn_mib` to 1, registers a table above 1 MiB, and runs the add three times: standard input empty (`E3204`, exit 1, `HEAD`'s `seq`, `batch`, and `last_id`, the object store, and the claim list unchanged), `n` (`E3204`, unchanged), `y` (added as `C11`, the version kept, one object more).

**Why.** Owner ruling D1 of 2026-12-15. A decline that exits 0 looked like success to a script and recorded nothing; the catalog gains the one condition.

**Unverified in the sandbox.** The CLI test links DuckDB; the error-code diff sees `E3204` only when that test runs.

## 2026-12-15 P8 (p8-keep) D2: `E3102`'s row states the condition the code is used for, text and Parquet

**What.** The catalog row of `E3102` read "type parse failure"; the code is used for every way a table fails to parse under its spec (item 47): a cell that does not read as its column's type, a text table DuckDB cannot read as the described table, and bytes that are not Parquet. The row now reads "table does not parse under its spec: a cell not of its column's type, or bytes not of the spec's format (text or Parquet)", and `docs/errors.md` was regenerated from `build.rs`. It overlaps neither neighbour: `E3101` "duplicate key" is a table that parses and repeats a key tuple; `E3103` "unknown column" is a spec column the file's header or schema lacks. No conformance case or reference file pins the row's text (`conformance/`, `reference/`, and `docs/spec/` name the code only). Messages may change; codes never do (11.12).

**Why.** Owner ruling D2 of 2026-12-15, after the part 2 entry above used `E3102` for the Parquet case under the n9 entry's reading of the row.

## 2026-12-15 P8 (p8-keep) D3: a cited directory version is skipped by the keep, stated in 6.3 and section 9

**What.** 6.3 now says that a directory version is not kept in gate A (its manifest has no raw bytes for 11.21's store, item 74), that `tm file keep` refuses it with `E3201`, and that a claim's add skips it, not refused, the claim recorded with 7.3's outcome for the directory on disk; section 9's `claim.add` row says "skipped, not refused" at the same place. Today `tm file keep F<n>@v<m>` on a directory version is `E3201`, "is a directory version; a manifest has no raw bytes to keep" (item 74's rule, unchanged). A claim citing a directory version whole is checked against the directory on disk: `tm claim show` and the claim page report evidence `holds` while the directory's manifest fingerprint matches the pinned one (7.3's first column), `holds` with `evidence moved` when it differs, and `not checkable` when the directory is gone, the assertion "no system check" for a qualitative claim. Gate A can cite a directory (`tm file register <dir>` hashes a manifest, CUJ 1), so one CLI test registers a two-file directory as `F6`, adds a qualitative claim citing `F6@v1`, and sees no `file.kept` (the add reports nothing kept, the object store unchanged, `tm file show` kept `no`), `tm file keep F6@v1` refused with `E3201`, and the evidence `holds` in the add's verdict and in `tm claim show`.

**Why.** Owner ruling D3 of 2026-12-15: the skip was the part 3 entry's own decision and belonged in the design where the keep is described.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-16 P8 (p8-keep) review M1: the not-checkable reason is a pure function over the verdict and `files.show` entries; the view reads only through the read interface

**What.** 11.20's claim page row was edited first (22355c4). The first version of the reason beside a not-checkable assertion, `view::pages::bytes_unavailable_reason`, opened an index transaction and read `version_by_handle`, `file_by_handle`, and `Record::has_object` from inside `view/`, where 11.20 and section 9's `view.export` row say the view module reads only through the read interface: every value on a page is the result of a section 10 query, and the exporter's two Record calls are the only others. It broke the rule because the clause needed the kept state and the object's presence, and the page had neither at hand; the breach was invisible to the G9 parity scan, since the clause is in no `tm-data` entry. Now `read::claims::bytes_unavailable_reason(body, shows)` is a pure function of the `claim.checked` body and the `files.show` results for the files `read::claims::against_files` names (each once, in `against` order); the claim page fetches those with `files.show` and records each as a `tm-data` call, so the parity test compares them; the CLI's `claim add`, `check`, and `update-text` fetch the same entries through `files::files_show` and call the same function. The three clauses are unchanged in text for a fingerprint-only version ("is kept as its fingerprint only (the owner's choice): put its bytes back at <path>") and a version never kept ("is not kept: put its bytes back at <path>, and `tm file keep <v>` keeps them"); the kept version's clause is stated from the kept state alone, "<v> is kept; its object was not in the record at check time, which `tm audit` reports", with no object-presence read: a kept version whose object is present is never the reason for a not-run check, so the recorded verdict itself says the object was missing. Consequence: the fallback text ("at check time; `tm claim check` runs the check again") is now reached only when `against` yields no clause (no entry among the shows), not when a kept object has since been restored; the recorded verdict is the same verdict, and `tm claim check` makes a new one. The claim page test asserts the clause text unchanged and the `files.show` call recorded for `F1`; both parity tests assert C4's page records `files.show` for `F1` and `F3`.

**Why.** Review M1 (`reviews/2026-12-16-p8-keep.md`), blocking: 4.2's and 11.20's rule that the view is a renderer of read-interface results, so every page value is checkable against a verb. The alternative, a section 10 query for object presence, was not taken: the kept state suffices for the clause, and no page needs the presence.

**Unverified in the sandbox.** The claim page and parity tests link DuckDB.

**Added 2026-12-16 (host run F2).** The first pure rule gave every `against` version a clause from its `kept` state, so for the parity fixture's C4 (F1 kept with its object present, F3 kept as its fingerprint only and gone) it said F1's object was not in the record at check time, which was false. The body shows which version was unavailable only in part: `evidence.detail` carries one clause per citation that did not hold, `<i> <version>: <reason>` (7.3), and four of its reasons (`disk differs, bytes not kept`, `missing, not kept`, `removable and deleted, not kept`, `fingerprint only and missing`) say the bytes were; a kept version whose object is gone has its evidence hold (7.3's kept column) and the Checker's `Unavailable` list is recorded nowhere, so for it the body shows nothing, except that with one version in `against` the not-run assertion itself names it (7.2). 11.20's row was edited first (8f40bcb); `bytes_unavailable_reason` now gives a clause only to the versions the body shows (`shown_unavailable`), stays pure over the body and the `files.show` entries, and says `tm claim check` runs the check again when it shows none, as for two kept versions with one object gone, and as for a whole-file citation whose file differs with the bytes not kept (never kept, or fingerprint only), named by `steps.tables` beside another version: 7.3's whole-file cell holds in the disk-differs column, so the body shows it no more than the kept case, and there `tm audit` names nothing, the signals being m2's standard-error line and `evidence moved` after the next `tm status` (re-audit N2, 2026-12-18); and as for a steps table no `--cited` names (a join's right table, or the one table when the citations name another version), unavailable for any reason, which has no citation and so no `evidence.detail` clause (re-audit addendum 2, item 2, 2026-12-19). Not done, and the owner's call: recording the unavailable list in `claim.checked` would be a new stored value. Owner ruling O1 (2026-12-17): accepted for gate A with no new stored value; the runbook's section 6 row lists the format version a later gate may add so the reason can name any of the three unshown versions beside another cited version, and until then `tm audit` names the missing object in the first case and nothing in the second. The m3 entry's kept-object clause stands for a claim citing one version, which its G13 scenario is; beside another cited version that clause is no longer reachable, and the text says nothing of the version instead of something false.

**Added 2026-12-18 (re-audit W1).** The kept clause read "its object was not in the record at check time, which `tm audit` reports", false after a keep that follows the check (an R4 add, the file restored, `tm file keep`, no re-check: the kept state is read now, the verdict is from then, and no object is missing) and stale after a restored object (the m3 deviation); it now reads "{v} is kept; its bytes were not available at check time: run `tm claim check` again, and if the outcome is the same `tm audit` names a kept object that is missing", true in every case the kept state and the not-run verdict can combine. 11.20's row does not quote the clause, so no design edit; the string lives in `read::claims::bytes_unavailable_reason` alone, and the G13 scenario's expected text follows it.

**Added 2026-12-18 (re-audit addendum D1).** 11.20's claim page row was edited before W2: its Sections column gave the way back "for each cited version by its kept state" and named a kept version "whose object is missing from the record" as `tm audit`'s finding, both stale after F2 and W1; it now gives a clause to each version the verdict shows unavailable (the Queries column's rule), says a kept version's way back is `tm claim check` again with nothing said of the object, and names the directory clause beside the other three. The Queries column names both unshown cases (N2) and says the fallback is written only when no version gets a clause. 11.20 is in no `docs/spec/` copy.

**Added 2026-12-18 (re-audit addendum W2).** The kept clause is now "{v} is kept; its bytes were not available at check time: run `tm claim check` again". W1's conditional tail, "and if the outcome is the same `tm audit` names a kept object that is missing", was false where a detail-named version is kept after the check beside another cited table still unavailable at the re-check (the addendum's case 4: the outcome is the same, for the other table, and the audit names nothing); the W1 line's "true in every case" over-claimed by that case, and the doc comment's "said only of the one version `against` names" was wrong, since the detail path gives the clause too. The string and its doc comment in `read::claims::bytes_unavailable_reason` and the G13 scenario's expected text change; nothing else quoted the tail outside `reviews/` and the W1 line above.

## 2026-12-16 P8 (p8-keep) review n3: `files.show`'s version entry carries `directory`, and the reason names no `tm file keep` for a directory version

**What.** Section 10's `files.show` row was edited first (e350e55). Nothing in the version entry told a directory version from a file's (the index's `file_versions` row has no manifest column; the kind is `input` or `output`), so the entry gains `directory`, true when the version's `file.version_added` on the chain carries a manifest, read through `read_version` per version. The reason's never-kept clause skips such a version and says "<v> is a directory version: put it back at <path>", since `tm file keep` is refused for one (`E3201`, item 74). No stored format changes: the index is untouched and the member is computed from the chain at read time.

**Why.** Review n3: a mixed claim citing a directory whole beside a table whose bytes are unavailable named `tm file keep` for the directory, the slip the fingerprint-only clause was written to avoid.

## 2026-12-16 P8 (p8-keep) review m1: `claim.update_text` keeps the cited versions not yet kept (owner ruling: R1 covers it)

**What.** Section 9's `claim.update_text` row and the part 3 entry were edited first (81ddd8e). `claim.update_text` records a `claim.revised` that restates the revision's `cited`, a revision citing those versions (7.1), and kept nothing; after an R4 add (the file differed from the pinned fingerprint, so nothing was kept) whose file the owner then put back, the version stayed unkept until a supersede. Now `update_text` takes `plan_keeps` before the lock and `keep_planned` in its batch after `claim.revised` and `claim.checked`, the same order as `claim.add`'s batch, returns `Outcome::NeedsConfirmation` above `keep.warn_mib` without `keep_confirmed`, and the CLI applies the add's pattern (`confirm_keep`, shared with `add_confirming`: the question `tm file keep` asks, `E3204` on a decline or an unanswerable question); `E3202` refuses before the lock as for an add. `tm claim update-text` prints and reports (`--json` `kept`) the versions it kept. The CLI test: an R4 add citing `F6@v1`, the file put back, a span for the ref added to the report, `update-text` keeps `F6@v1` with one object more, and a second `update-text` keeps nothing. Call sites adapted to the outcome type: `correct_claim.rs` (two), `static_view_apply.rs` (one), no expectation changed.

**Why.** Review m1 and the owner's ruling of 2026-12-16: R1 names every gate A owner operation that records a revision citing a version, and `update_text` is one; the part 3 entry's "no third was found" rested on `cited` being unchanged, not on the versions being kept.

**Unverified in the sandbox.** The CLI test and the adapted scenarios link DuckDB.

## 2026-12-16 P8 (p8-keep) review m2: the `evidence moved` flag follows the next scan, and the operation that found the difference says so on standard error (owner ruling: both parts, no stat-cache write)

**What.** 7.3's reading paragraph was edited first (a280309): the flag follows the next scan, not the check that found the difference. `claim_check::Checked` carries `disk_differs`, the cited versions whose file on disk differed from the pinned fingerprint at check time, from the check's own hash (`locate`'s facts), recorded nowhere; the CLI's `claim add`, `claim supersede`, and `claim update-text` print one line per such version on standard error, "F6@v1: the file on disk differs from the pinned version; tm status will flag the citing claims", with standard output and `--json` unchanged. No stat-cache write from the operation: `tm status`'s `look` takes an unchanged snapshot with a cached fingerprint as unchanged, so a row written with the differing fingerprint would hide the hand edit from every later scan. The R4 test asserts the line on a second add over the same version and that the JSON carries nothing new. `tm claim check` is left as it was: the ruling names the add and the operations that share its path.

**Why.** Review m2 and the owner's ruling of 2026-12-16: the design's own cell promised the flag with the outcome while its reading paragraph made the flag scan-derived; the window stays, named, and the owner hears of it at the operation.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-16 P8 (p8-keep) review m3: tests reach 7.3's "Missing, not kept" column and the reason's kept-object clause

**What.** No design change. One CLI test: an R4 add of a qualitative claim citing `F6@v1` (the file edited after registration, nothing kept), the file deleted, then `tm claim check` records evidence `not_checkable` with the detail "missing, not kept" (7.3's third column) and no assertion check; a quantitative claim over a `cells` citation of the same version is refused `E3203` at add (the keys have no pinned table). In the G13 scenario, after the kept object is replaced and the third audit names it, the object and `de.tsv` are removed and `claim.check` on `C1` reaches 7.3's kept column with no bytes behind it: the assertion is not run, and `read::claims::bytes_unavailable_reason` over the verdict and `F1`'s `files.show` entry is the kept-object clause. One deviation from the review's wording: it asked for the "at check time; `tm claim check` runs the check again" clause once the bytes are restored and before the re-check; under M1's rule the function reads no object presence, so the recorded verdict's clause stays the kept-object one after the restore (asserted), and the re-check then holds with no reason (asserted). The fallback clause is reachable only when `against` yields no entry.

**Why.** Review m3: the fingerprint-only substitutions of part 3 left the third column and the reason's clauses to `tm-claims`' unit table alone; M1's rule decides the restored-bytes case.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-16 P8 (p8-keep) review n1: the table-level `E3102` names the path and no row or column

**What.** Section 9's `table.spec` row and item 47 were edited first: the row read "`E3102` type parse failure (row, column)", D2's old wording, and now states the two forms. `parse.rs` gains `e3102_table(path, why)`, the message `<path>: cannot read the text table: ...` or `<path>: cannot read the Parquet table: ...`, in place of the cell constructor's `row 0, column "table": ` prefix, which 11.12 reserves for a cell's 1-based data row and column. The code stays `E3102` (D2's row covers both forms); `field` stays `null`. No spec section or conformance case pins row and column as members of the error: 11.7 and item 92 bind `field` `null` and, for a cell, the row and column in the message; the table form is not a cell.

**Why.** Review n1: a table-level failure named a row and a column it does not have.

## 2026-12-16 P8 (p8-keep) review n2: the `E3204` ways on say a `y` line on standard input confirms, terminal or not

**What.** Section 9's `claim.add` row was edited first and notes that the confirmation also takes `Y`, `yes`, `YES`, and `Yes`, as `tm file keep`'s does; the `E3204` message and the guide's section 8 say "answer y (a `y` line on standard input confirms, terminal or not)" in place of "answer y at a terminal", which read as if a terminal were needed where D1 and its test have a piped `y` confirm.

**Why.** Review n2.

## 2026-12-16 P8 (p8-keep) review n5: an object copied for a batch that was not committed stays in the store, stated in 11.21

**What.** 11.21's Objects paragraph says that an object copied for a batch that was not committed (an `E3203` on a later copy of the same `claim.add`; a crash between a copy and the batch's `HEAD` rename) stays in the store, named by no event, harmless under content addressing, counted in no budget, reported by no audit in gate A, and not removed on error; the runbook's section 6 gains a row for a later gate's audit to list unreferenced objects. No code change: the alternative, `keep_planned` removing the objects it created on its own error, was not taken, since a content-addressed object may be the one a concurrent or later keep expects and a removal on an error path is the kind of write 3.1 keeps out of error handling.

**Why.** Review n5.

## 2026-12-16 P8 (p8-keep) host run F1: two `view_export` unit tests pinned the claim page's calls as they were before M1

**What.** No design change. The host run failed `the_export_writes_the_gate_a_page_set_from_the_read_interface` and `a_grouped_claim_gets_no_citing_rows_and_the_not_applicable_text` in `ops/view_export.rs`. Both tests were wrong, the code right: each pinned C2's or C4's `tm-data` calls as `[claims.show, claims.evidence, claims.citing_rows, claims.history, files.lineage]` (the second by index, `calls[2]` the citing-rows entry), and M1 (the entry above) has the page record one `files.show` per file the verdict's `against` names, where the page computes the reason, after `claims.evidence`; C2 and C4 both cite `F1@v1` alone, so the host's messages show one `files.show` for `F1` at index 2 and nothing else moved. The first test now expects `[claims.show, claims.evidence, files.show, claims.citing_rows, claims.history, files.lineage]` and that the `files.show` names `F1`; the second pins `calls[2]` as `files.show` and reads the citing-rows entry at `calls[3]`. 11.20 fixes the order as the order the page made the calls, so the position is the code's.

**Why.** The host run of 2026-12-16; the tests were not reached in the sandbox (they link DuckDB), and the M1 commit changed the CLI and scenario tests that assert the call but not these two.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-17 P8 (p8-keep) host run F1: the citing-rows assertions of a `view_export` unit test still read index 2

**What.** No design change. The host run failed `the_export_writes_the_gate_a_page_set_from_the_read_interface` at the assertion "claims.citing_rows takes the ref and the limit": left `{"file": "F1"}`, right `{"ref": "C2", "limit": 500}`. The assertion was wrong, the code right: the left value is the `files.show` call's params, which M1 (the entry of 2026-12-16) and 11.20's claim page row explain, one `files.show` per file the verdict's `against` names, and 043b41c moved `claims.citing_rows` to index 3 in the pinned call list but left the two assertions that read its params and result at index 2. Both now read index 3; nothing else in the test changed. **Added 2026-12-17 (third host failure, at C1's call list).** Each fix corrected one positional read and exposed the next; now both `view_export` tests find every call by query name through one helper, `call(calls, query, params)`, which panics with the recorded names when the call is absent, and each page keeps one assertion pinning the order of its query names as 11.20 fixes it; C1's pinned list gains `files.show`, which M1 explains, once per file of the recorded verdict's `against`, a qualitative claim's included.

**Why.** The host run of 2026-12-17; the test links DuckDB and was not reached in the sandbox, and 043b41c's review of the test stopped at the call list.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-18 P8 (p8-keep) re-audit N1: `docs/user/claims.md` states the reason's rule as built and the flag's timing

**What.** Docs only. The verdict bullet said the page "names the way back for each cited version by its kept state", the rule before F2, and that such a claim "also carries the `evidence moved` flag", m2's old promise. It now says a version is named only where the recorded verdict shows its bytes were unavailable (its evidence detail, or the one version cited), that an unshown version is not named and the text says `tm claim check` runs the check again, that a kept version's way back is `tm claim check` again (W1's wording), and that the flag follows the next `tm status` scan while the operation that found the difference says so on standard error (7.3).

**Why.** Re-audit N1 (`reviews/2026-12-16-p8-keep-reaudit.md`): the file was untouched by F2 and m2.

**Added 2026-12-18 (re-audit addendum B1).** The flag sentence said the operation that found the difference says so on standard error; `tm claim check` finds it and prints no line (the CLI calls `warn_disk_differs` for add, supersede, and update-text only, as 7.3's paragraph scopes it), so the sentence now names `tm claim add`, `supersede`, and `update-text` and says `tm claim check` does not.

**Added 2026-12-18 (re-audit addendum B4).** Both guides named a file that differed at add as the way an add keeps nothing; a file missing at add takes the same path (`plan_cited_keeps` skips a version with no bytes on disk, and `citable` reads no disk), so `docs/user/claims.md`'s list of ways to a not-run assertion and `docs/user/getting-started.md`'s update-text parenthetical now say "or was missing". Neither sentence ties the `evidence moved` flag to the missing file; the one guide sentence that did is B3's.

## 2026-12-18 P8 (p8-keep) re-audit N5: the guide names `tm claim update-text` among the operations that keep a cited version

**What.** Docs only. Section 8 of `docs/user/getting-started.md` named `tm claim add` and `tm claim supersede`; it now names `tm claim update-text` beside them, as the operation that keeps a cited version an earlier add could not because the file differed, once the file is back (m1).

**Why.** Re-audit N5: the sentence predates m1.

**Added 2026-12-18 (re-audit addendum L1).** The N5 edit left a 126-character line in section 8; it is wrapped, the text unchanged.

## 2026-12-18 P8 (p8-keep) re-audit N2: the second unshown case, a whole-file citation whose file differs with the bytes not kept

**What.** Docs only. The runbook's later-gate row (section 6) and the F2 paragraph under the M1 entry enumerated one version the `claim.checked` body does not show, a kept version whose object is gone; they now also name a whole-file citation whose file differs with the bytes not kept (never kept, or fingerprint only), which 7.3's whole-file cell holds in the disk-differs column, so beside another cited version it gets no clause either, and there `tm audit` names nothing: the signals are m2's standard-error line and `evidence moved` after the next `tm status`. The later gate's format version covers both.

**Why.** Re-audit N2: 11.20's "such as" covered the case; the two enumerations did not, and the row said `tm audit` names the missing object where none is missing.

## 2026-12-18 P8 (p8-keep) re-audit N3: `directory` is asserted in `tm file show --json`, and the directory clause by unit tests; a CLI test of the clause is owed

**What.** No design change. The CLI test `a_directory_version_shows_directory_true_in_file_show` (so named since 2026-12-20, review R1; it was `a_directory_version_shows_directory_true_and_the_reason_names_no_keep`) registers a directory and asserts `directory` true on its version entry and false on `F1@v1`'s; it asserts the member only. The reason's directory clause ("is a directory version: put it back at", no `tm file keep`) arises in gate A for a quantitative claim that cites a directory whole beside its steps table: the Checker is not run only when a `steps.tables` version has no bytes (7.2; `run_checker`), and a directory has no parse spec, so steps over it are refused (`E6002`, `Steps::check`), but kind is per claim and `claim.add` takes every `--cited` version into `cited` beside the steps tables, refusing none the steps do not read; with the steps table unavailable and the directory missing, the detail names the directory (`missing, not kept`) and the clause is given. Two unit tests of the function pin the clause: a missing directory beside a kept, unshown F1 (the directory clause alone, no `tm file keep`, F1 not named), the reachable shape; and a removable-and-deleted directory as the one cited version, a shape no claim reaches, since one cited directory with an assertion needs steps over it. A CLI test of the clause through that quantitative claim is owed at gate A acceptance (runbook section 6).

**Why.** Re-audit N3: n3 landed with no test of the member or the clause.

**Unverified in the sandbox.** The CLI test and the `tm-core` unit tests link DuckDB.

**Corrected 2026-12-18 (re-audit addendum N3c).** The entry and the CLI test's doc comment said the directory clause cannot arise in gate A, on the false link that a claim citing a directory whole is qualitative over it; both now say how it arises, and the runbook's section 6 lists the CLI test of the clause, and one of the never-kept route into 7.3's "Removable and deleted, not kept" column, as owed at gate A acceptance.

## 2026-12-18 P8 (p8-keep) re-audit N4: a CLI test reaches 7.3's "Removable and deleted, not kept" column

**What.** No design change. The column is reachable in gate A: `a_removable_and_deleted_version_is_not_checkable_with_its_7_3_detail` registers a sixth file, keeps it as its fingerprint only (so the citing add keeps nothing more, 5.6; this is the way a cited version stays without kept bytes after its add, 7.1), marks the file removable, adds a qualitative claim citing it whole (evidence holds), deletes the file, and asserts that `tm claim check` records evidence `not_checkable` with the detail `0 F6@v1: removable and deleted, not kept` (removable wins over fingerprint only, 7.3's reading paragraph) and no assertion check, and that after `tm status`'s scan the version carries the `expected-missing` label the cell names, which the scan derives from the stat cache for a removable file without kept bytes.

**Why.** Re-audit N4, pre-existing: the column and its label were reached by `tm-claims`' unit table alone.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-18 P8 (p8-keep) re-audit addendum B2 and B3: two pre-existing guide sentences the code does not bear out

**B2.** `docs/user/claims.md` said a cited version must be "registered and current"; citability is `ops::citable` (registered, not retired, the version exists) and section 9's `claim.add` row asks no more, a cited version that is not the latest carrying `evidence moved: newer version exists` instead of a refusal, so the guide now says "registered and not retired".

**B3.** `docs/user/getting-started.md` section 8 said an edited or deleted file's citing claims carry the `evidence moved` flag; the scan writes a deleted file's stat-cache row with no snapshot and the disk-differs flag is raised only from a snapshot (`read/flags.rs`), so the sentence is split: an edit gives the flag, a deletion loses the check and is listed by `tm status` as missing, labeled `expected-missing` when the file is marked removable (5.6).

## 2026-12-18 P8 (p8-keep) re-audit addendum 2: guide clauses the code does not bear out (B5 to B8)

**B6.** `docs/user/claims.md` named `tm file keep` as the way back for every version never kept; a directory version is never kept (item 74: `keep_transition` refuses one, and `plan_cited_keeps` skips one) and its clause in the not-checkable reason is "is a directory version: put it back at <path>" (`read/claims.rs`, `bytes_unavailable_reason`), so the guide names `tm file keep` for a file version never kept and the directory back at its path for a directory version.

**B8.** `docs/user/claims.md` said that beside a version the verdict does not show the text says `tm claim check` runs the check again; `bytes_unavailable_reason` (`read/claims.rs`) writes that fallback only when no version gets a clause, and beside a shown version names that one alone, so the guide says "when no version is named".

**B7.** `docs/user/getting-started.md` section 8 said every claim citing an unkept version loses its assertion check when the file is edited or deleted, and carries `evidence moved` until the bytes are restored; the Checker reads the steps tables only, or with no steps the `cells` citations' version (`table_names`, `run_checker`), so the sentence names every assertion checked over the version, the `cells` and `page` citations an edit makes `not checkable` and every citation a deletion does (`evidence_exists.rs`, `cell`), the `tm status --hash` a file above `hashing.inline_threshold` needs (plain `tm status` is `Unconfirmed` there, item 30), and supersede or retract as what clears the flag. With B5's getting-started half it says restoring the bytes brings the assertion check back and leaves the flag, since the scan records the edit as a new version that stays newer than the cited one (`hand_edit`, `stands_for`), so the guide differs from 5.6's clearing column until the owner rules (B5).

**B5.** `docs/user/claims.md` said restoring the bytes, or superseding the claim, clears `evidence moved`; the scan records the edit as a new version (`hand_edit`), whose reason on the flag is "newer version exists", and a restored file is one more version that leaves it (`stands_for`), while a supersede or a retract makes the claim final, which the flag skips (`evidence_moved`, `is_final`). The claims guide and runbook section 6's new row now state the code (B7's line covers the getting-started half), and both differ from 5.6's clearing column and the flag table's next, which offer restoring the bytes, until the owner rules, before the gate A acceptance sign-off.

## 2026-12-18 P8 (p8-keep) re-audit addendum 3: the add keeps no directory version (B9)

**B9.** `docs/user/claims.md` said adding a claim keeps the versions it cites, and since B6 names a directory version among them; `plan_cited_keeps` skips a directory version (`ops/file_attrs.rs`; the design's `claim.add` row: "skipped, not refused", item 74), so the guide says "a directory version excepted".

## 2026-12-18 P8 (p8-keep) re-audit addendum 4: the flag follows tm status --hash above the inline threshold, and a metadata-only version raises no flag (B1b, B10)

**B1b.** `docs/user/claims.md` said the `evidence moved` flag follows the next `tm status` scan; for a file above `hashing.inline_threshold` (64 MiB by default) plain `tm status` is item 30's `Scan` context, whose decision is `Unconfirmed` (`needs_rehash.rs`, `decide`): it lists the file as `possibly changed (unconfirmed)` and records no version, and `tm status --hash` records it (`ops/status.rs`, `look`, `status`), so the sentence names `tm status --hash` for such a file.

**B10.** The same sentence said the flag follows the scan whenever the file differs from the cited version; a scan that labels the new version `metadata only` (the same table by key, decided from the earlier version's kept bytes, or a `.gz` or `.bgz` with the same decompressed fingerprint; `hand_edit`, `equivalence`) raises no flag, since `stands_for` takes that version as the cited one and the stat cache then holds its fingerprint (`read/flags.rs`; the unit test `a_metadata_only_version_is_the_version_it_equals`), so the sentence states the exception, as `docs/user/getting-started.md` sections 7 and 8 do. The line the three commands print on standard error ("tm status will flag the citing claims", `commands/claim.rs`, `warn_disk_differs`) lacks both qualifiers; fixing it is a code change, on the guide audit's punch list (re-audit addendum 4, item 9).

## 2026-12-18 P8 (p8-keep) re-audit addendum 5: the runbook row takes the B5 condition (B11)

**B11.** Runbook section 6's row for 5.6's clearing column said every recorded edit makes the flag say a newer version exists, while a version the scan labels `metadata only` (a kept table re-sorted in place, or a `.gz` or `.bgz` whose decompressed content is unchanged) raises no flag (B10; `hand_edit`, `stands_for`, the unit test `a_metadata_only_version_is_the_version_it_equals`), so the row takes the condition the owner ruled for the claims guide's B5 sentence, "once the next scan has recorded the edit as a new version that is not `metadata only`"; B5's line under the addendum 2 entry ("the scan records the edit as a new version") reads with the same condition.

## 2026-12-19 P8 (p8-prep) owner decision of 2026-12-18: restoring the cited bytes clears `evidence moved`, as 5.6 says

**What.** Re-audit addendum 2's punch list, item 4, closed differently by this decision and the next entry. 5.6's clearing column for `evidence moved` names "restoring the bytes"; the code did not bear it out for the reason a gate A edit raises, since a scan records the restored file as one more version, which left the edit's version newer than the cited one (re-audit addendum 2, B5; runbook section 6). The owner decided on 2026-12-18 that restoring the bytes clears the flag. The rule, in `stands_for` (`crates/tm-core/src/read/flags.rs`), the one place `tm status --flags`, `tm claim show`, and the static view's `claims.show` and `flags.list` read the flag from: for a cited version v, "newer version exists" is raised only when, after the last version of the file whose fingerprint equals v's, some version is not `metadata_only` (or `carried_forward`) of it. A later version with v's fingerprint is v's bytes back; the `metadata_only` successors of that version stand for v as before. The "disk differs" reason is unchanged: it compares the stat cache's fingerprint with v's and those successors'. Final claims stay skipped. No design edit: 5.6 already names the clearing action. Runbook section 6's row is marked done; the claims guide's B5 sentence and the getting-started B7 sentence ("Restoring the bytes brings the assertion check back ... but not the flag ...") now state the rule, including that the restored bytes count once a scan records them (`tm status`, or `tm status --hash` above `hashing.inline_threshold`). Tests: the unit test `a_metadata_only_successor_of_the_restored_bytes_raises_no_newer_version` (`read/flags.rs`) and the CLI test `restoring_the_cited_bytes_clears_evidence_moved_and_a_second_edit_raises_it_again`, which reads the flag from `tm status --flags`, `tm claim show --json`, and the `claims.show` entry of the claim page's `tm-data`. No existing test's expectation changes: no test restored the bytes, and `stands_for_walks_past_equal_labels` uses distinct fingerprints, for which the walk is the old one.

**Why.** The owner's decision of 2026-12-18. The alternative the runbook row offered, dropping "restoring the bytes" from 5.6's column and the flag table's next, was not taken.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-19 P8 (p8-prep) the `evidence moved` flag's next names only what gate A can do

**What.** The `next` every flag carries (section 10's `flags.list`, the CLI's `(next: ...)`, the static view's flag lists) was 5.6's clearing column verbatim (`Name::clearing_action`), which for `evidence moved` names `tm claim accept` and a rerun, neither built in gate A. `tm_claims::flags::Name::next_command` now gives the next command: 5.6's clearing action, except for `evidence moved`, whose gate A next is "Restoring the cited bytes (recorded by the next `tm status`, with `--hash` above `hashing.inline_threshold`), a supersede, or a retract"; `read/flags.rs` builds every flag's `next` from it. `clearing_action` stays 5.6's column, kept for the later gates. The text is computed at read time and stored nowhere (the Claims fold's `flags` rows hold no next), so it varies by gate with the code and no stored value, with one exception: `tm audit` writes each open flag, its `next` included, into its report (`audit.rs`, the report's `open.flags`, from `Flag::to_json`), whose hash `audit.completed` records on the chain, so a report written before this branch carries 5.6's column as the next (added 2026-12-20, review m3). Each clause was read: the scan records the restored bytes as a version with the cited fingerprint, which clears the reason (`stands_for`, the entry above); `tm status` hashes a stat-changed file at or below `hashing.inline_threshold` and `tm status --hash` above it (`needs_rehash::decide`, `ops/status.rs` `look`); a supersede or a retract makes the claim final, which `evidence_moved` skips (`is_final`). Test: `gate_a_next_names_no_later_gate_command` (`tm-claims`). Runbook section 6's row says so.

**Why.** The owner's brief of 2026-12-19: in gate A the next names only what gate A can do. 5.6's column was not edited: it is the clearing action across the gates, and `tm claim accept` arrives in a later one.

## 2026-12-19 P8 (p8-prep) punch list item 1: the two owed CLI tests, the directory clause and the never-kept route into 7.3's removable column

**What.** Tests only, as the owner pre-ruled. `a_directory_cited_beside_an_unavailable_steps_table_is_put_back_at_its_path_and_never_kept`: F1@v1 kept as its fingerprint only before the claims, a directory registered as F6, a quantitative claim with claim 1's steps and assertion citing F1@v1 whole and F6@v1 (the steps table cited whole as well, so its evidence clause names it: a steps table no `--cited` names has none, item 2); with `de.tsv` and the directory removed, `tm claim check` records evidence `not_checkable` with the detail `0 F1@v1: fingerprint only and missing; 1 F6@v1: missing, not kept` and the assertion `not_checkable`, and its text and the claim page give the reason "...; F1@v1 is kept as its fingerprint only (the owner's choice): put its bytes back at de.tsv; F6@v1 is a directory version: put it back at raw", with no `tm file keep`. `a_never_kept_version_marked_removable_and_deleted_is_not_checkable_with_its_7_3_detail`: an add over a file that already differed (R4) leaves F6@v1 with kept state `no`; the file marked removable and deleted, `tm claim check` records evidence `not_checkable` with the detail `0 F6@v1: removable and deleted, not kept`. The doc comment of `a_directory_version_shows_directory_true_and_the_reason_names_no_keep` (since 2026-12-20 `a_directory_version_shows_directory_true_in_file_show`, review R1) said the CLI test of the clause was owed; it now names the new test (comment only; the test's name is item 3, not changed). Runbook section 6's row is marked done.

**Why.** Re-audit N3 and N4, addendum N3c, and addendum 2's punch list item 1, pre-ruled by the owner for this branch.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-19 P8 (p8-prep) punch list item 2: the third version the verdict does not show, a steps table no `--cited` names

**What.** Docs and a doc comment. 11.20's claim page row was edited first (a25bbd9): beside the kept version whose object is gone and the whole-file citation whose file differs with the bytes not kept, a steps table no `--cited` names (a join's right table, or the one table when the citations name another version) gets no clause in the not-checkable reason when its bytes are unavailable for any reason, missing included: `build_content` (`ops/claim_add.rs`) adds every `steps.tables` version to `cited`, so `against` names it, but no citation, so the evidence check gives it no `evidence.detail` clause (`claim_check.rs`, `evidence`), and with another version in `against` the one-version rule does not name it (`read/claims.rs`, `shown_unavailable`). Runbook section 6's row (which said "two cases") names three, the F2 paragraph under the 2026-12-16 M1 entry names it, and `shown_unavailable`'s doc comment, which named the kept case alone, names all three. The later gate's format version covers it.

**Why.** Re-audit addendum 2's punch list, item 2: a false statement by omission in four places.

## 2026-12-19 P8 (p8-prep) punch list item 8: a kept version whose object is gone is unshown for three reasons, not because its evidence holds

**What.** Doc comment and runbook. `shown_unavailable`'s doc comment gave "its evidence holds" as why a kept version whose object is gone is not shown; that is true of a whole-file citation (7.3's kept column, `evidence_exists.rs`), while a panel citation runs its label test and a `cells` or `page` citation's check is refused with `E3203` through `pinned_test` and records nothing (`claim_check.rs`). The comment, rewritten with item 2's edit as the addendum asks, now says each; runbook section 6's row, which said the cases "have their evidence hold", says the same.

**Why.** Re-audit addendum 3's punch list, item 8.

## 2026-12-19 P8 (p8-prep) punch list item 5: formatting

**What.** Cosmetic, the text unchanged word for word. The paragraph of `docs/user/getting-started.md` section 8 that held a 115-character and a 99-character line (the reviewer's `:350` and `:352`) is rewrapped to 72 columns; the 42-character doc-comment line of `bytes_unavailable_reason` (`read/claims.rs`, the reviewer's `:832`) and the two lines after it are rewrapped.

**Why.** Re-audit addendum 2's punch list, item 5.

## 2026-12-19 P8 (p8-prep) punch list item 6: the `E3203` of a version whose pinned bytes are unavailable states that version's kept state and what is at its path

**What.** `ops::bytes_missing` said "the bytes of <v> are not available: <path> does not match <fingerprint> and they are not kept" for every version it covers. That was false of a kept version whose object is gone (the case the item names: `tm claim check` on a `cells` or `page` citation of it, through `pinned_test`), of a fingerprint-only version (kept, as its fingerprint), of a missing file ("does not match"), and of a directory, which `pinned_bytes` never reads as one file (`tm file panels` on a directory version, or a page citation of one at `tm claim add`). It now takes the `Env` and says, for what is at the path: "<path> is a directory, which is never read as one file", "<path> on disk does not hash to <fingerprint>" (true also of a file the check could not hash, which `locate` takes as not matching), or "<path> is not on disk"; and for the 6.2 kept state (`VersionRow::kept`): "its kept object is not in the record" (a version kept with its bytes reaches the error only when `kept_bytes` found no object), "only its fingerprint is kept", or "its bytes are not kept". The code and the catalog row (`E3203` bytes missing) are unchanged. Callers: `locate_bytes` (so `tm file keep`, `files.rows`, `files.bytes`, `claims.evidence`, `checker.preview_steps`, `tm file panels`, and `tm claim add`'s key and page validation) and `claim_check`'s `cited_table` and page test. Test: `the_e3203_of_a_kept_version_whose_object_is_gone_says_so_and_what_is_on_disk` (the object removed, the file edited, then deleted). No existing test asserted the message.

**Why.** Re-audit addendum 2's punch list, item 6, pre-ruled: make the message true of each case it covers.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-19 P8 (p8-prep) punch list item 7: the claims guide says a `cells` citation of a kept version whose object is gone is refused, not `not checkable`

**What.** Docs only. `docs/user/claims.md`'s verdict bullet said "A `cells` citation's evidence check is `not checkable` as well" after a list that names "a kept object missing from the record". For that version, with its file missing or differing, the `cells` cell of 7.3 is a pinned test (the kept column, or "disk differs" with the bytes kept; `evidence_exists.rs`, `Base::Check`), `pinned_test` needs the table, `cited_table` finds no bytes, and the check is refused with `E3203` (`claim_check.rs`, `ops::bytes_missing`), recording nothing; a `page` citation takes the same path. The sentence now states the exception, after item 6's ruling, which kept the refusal and made its message true.

**Why.** Re-audit addendum 3's punch list, item 7.

## 2026-12-19 P8 (p8-prep) punch list items 9 and 14: the disk-differs line says only what the next scan does

**What.** `tm claim add`, `supersede`, and `update-text` printed, for each cited version whose file on disk differed from the pinned fingerprint at check time, "<v>: the file on disk differs from the pinned version; tm status will flag the citing claims". That promise was false above `hashing.inline_threshold` (plain `tm status` records no version there, B1b), for a version the scan labels `metadata only` (B10), and where the disk holds a later version already recorded as `metadata only` (item 14: no scan records anything and no flag follows). The owner's ruling: make the line true in every case, saying only what the next scan will do, never a flag; standard output and `--json` unchanged. `claim_check::Checked::disk_differs` now carries, per version, the file's latest version, whether the path is a directory, and `NextScan`, decided from the check's own hash, the index's latest version, and this host's stat cache row (read, never written: owner ruling m2), and `commands/claim.rs` prints one of three lines:
- the disk holds the latest version's bytes: "<v>: the file on disk differs from the pinned version; it holds <latest>, already recorded, so the next scan records no new version" (`Version::next` is `None` for the latest's fingerprint, whatever the stat test decides);
- a file whose bytes are not the latest's and whose stat cache row holds another fingerprint or none: "...; the next tm status records it as a new version, labeled metadata only if that scan finds its content unchanged from <latest> (for a file above hashing.inline_threshold, tm status --hash)". A row's fingerprint is the one its snapshot was confirmed against, so the bytes changed since, the stat test sees the changed ctime, and `look` hashes (`needs_rehash::decide`, `Scan` context `Unconfirmed` above the threshold, `Run` with `--hash`); `hand_edit` compares with the latest version and labels `metadata only` on item 45's second or third equivalence, else `content changed`. A metadata-only change is still a new version, with that label, so the line says "a new version" in both cases.
- otherwise the difference alone, "<v>: the file (or directory) on disk differs from the pinned version", where the next scan cannot be stated: a directory, since `Snapshot::take` stats the directory itself and an edit to a file inside leaves that stat unchanged; a file the check could not hash; and a file this host's stat cache confirmed with these very bytes while a later version was recorded through another index (two hosts, or two cache roots, over one record: each index has its own stat cache, 3.4), which the scan leaves unchanged. The clause is left out there rather than worded around.
One limit is the scan's own and applies to every statement of what `tm status` records: with `hashing.trust_ctime` off, an edit that keeps a file's size, mtime, and inode passes the stat test. The doc comments of `warn_disk_differs` and `add_confirming`, which had run together above the former, are separated. Tests: the R4 test's expected line changes (below); `the_disk_differs_line_says_only_what_the_next_scan_does` covers item 14's case (no flag follows after `tm status`) and a directory.

Existing test changed: `an_add_citing_a_version_whose_file_changed_since_registration_keeps_nothing_and_is_recorded` asserted the line "F6@v1: the file on disk differs from the pinned version; tm status will flag the citing claims"; under this ruling it asserts "F6@v1: the file on disk differs from the pinned version; the next tm status records it as a new version, labeled metadata only if that scan finds its content unchanged from F6@v1 (for a file above hashing.inline_threshold, tm status --hash)". Its other assertions (the JSON unchanged, the flag after `tm status`) stand.

**Why.** Re-audit addendum 4's item 9 and addendum 5's item 14, ruled by the owner for this branch.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-19 P8 (p8-prep) punch list item 10: getting-started names the four ways a version stays unkept

**What.** Docs only. `docs/user/getting-started.md` section 8 gave two reasons a version is not kept (no claim cites it yet; the owner kept only its fingerprint); `docs/user/claims.md` names two more, and the code bears out all four: `plan_cited_keeps` (`ops/file_attrs.rs`) skips a fingerprint-only version (no upgrade, 5.6), a directory version (item 74, D3), and a version whose bytes are not on disk matching it at the add, supersede, or update-text (R4, and a missing file, B4). The sentence lists the four and says the version is held nowhere outside the working copy, which is true also where the working copy no longer holds it.

**Why.** Re-audit addendum 4's punch list, item 10: a stale paraphrase.

## 2026-12-19 P8 (p8-prep) punch list item 11: the `possibly changed (unconfirmed)` flag's next names `tm status --hash` and why `--refresh` differs

**What.** The flag's next was 5.6's clearing column, "`tm status --refresh --hash`, or the next `tm run`"; `tm run` is gate C's, and the guides (B7) say `tm status --hash`. Both commands clear it: the unconfirmed file's stat cache row has a snapshot and no fingerprint, so `look` (`ops/status.rs`) takes no previous snapshot and `decide` (`needs_rehash.rs`) hashes it in the `Run` context that `--hash` selects, at any size; the scan then writes the row with its fingerprint and the flag, raised only for a row with a snapshot and no fingerprint (`read/flags.rs`, `stat_cache_flags`), is gone. `--refresh` ignores every row's snapshot, so `tm status --refresh --hash` hashes every registered file again. Gate A's next (`Name::next_command`, the mechanism of the `evidence moved` entry above) is now "`tm status --hash`, or `tm status --refresh --hash`, which hashes every registered file again"; 5.6's column stays as it is for the gates with `tm run`. The test `gate_a_next_names_no_later_gate_command` also refuses `tm run`.

**Why.** Re-audit addendum 4's punch list, item 11 ("pick one, or say why they differ"): no choice between the two is made; the next names both and says how they differ.

## 2026-12-19 P8 (p8-prep) punch list item 12: the flag's name in code inside a parenthesis

**What.** Cosmetic. `docs/user/getting-started.md` section 8 set `possibly changed (unconfirmed)` in plain text inside a parenthesis, so the name's own parenthesis nested in it; it is in code, as the paragraph sets `evidence moved`. The same commit corrects one word of the item 11 entry above ("drops" every row's snapshot: `--refresh` ignores the snapshots, `look` in `ops/status.rs`).

**Why.** Re-audit addendum 4's punch list, item 12.

## 2026-12-19 P8 (p8-prep) punch list item 13: the guides say which command records which label; `tm file hash --again`'s labels wait for a later gate

**What.** Docs only, as the owner ruled: no code change in gate A. `tm file hash F --again` records an edit as a new version at any size (`ops/file_hash.rs`; no stat test, no threshold) and passes no tables to `equivalence`, so it labels `metadata only` only on the third equivalence, a `.gz` or `.bgz` whose decompressed fingerprint is unchanged (`tm_files::version::equivalence`), and a re-sorted kept table is `content changed`, raising `evidence moved` on the claims citing the earlier version (`stands_for`), where `tm status` labels the same edit `metadata only` from the earlier version's kept bytes (`hand_edit`). `docs/user/getting-started.md` section 7 now says the `metadata only` label of a re-sort is the `tm status` that records it, and that `tm file hash F1 --again` labels a re-sort `content changed`; `docs/user/claims.md`'s verdict bullet says the same beside the scan that records the changed file. Runbook section 6 gains a row for a later gate: decide whether item 45 (three equivalences for every next version) or 5.6 (which names `tm status`) governs `file.hash --again`.

**Why.** Re-audit addendum 5's punch list, item 13, as ruled: the direction is conservative (a flag raised, never hidden).

## 2026-12-19 P8 (p8-prep) punch list item 16: the runbook row for 5.6's clearing column takes the section's cell style

**What.** Cosmetic. Runbook section 6's row for 5.6's clearing column ended its first two cells with a period and began its third with a lowercase "the"; no other row of the section does either. The periods are gone and the third cell begins "The owner rules". The text is otherwise unchanged; the row's done note is the Part 1 entry's.

**Why.** Re-audit addendum 5's punch list, item 16.

## 2026-12-19 P8 (p8-prep) guide audit: a CLI test runs `tm status --hash` and `tm status --refresh --hash`

**What.** Test only. Both guides say their commands are run against the fixture by the test suite, and both name `tm status --hash` (B1b, B7, Part 1's restore sentences), as now does the `possibly changed (unconfirmed)` flag's next with `tm status --refresh --hash` (item 11); no test ran either flag. `above_the_inline_threshold_tm_status_hash_records_what_plain_status_leaves_unconfirmed` sets `hashing.inline_threshold` to 1 MiB, registers a 1.1 MB table, cites it, appends a row: plain `tm status` records no version and lists the file unconfirmed, the flag carries gate A's next, and no `evidence moved` is raised; `tm status --hash` records F6@v2, the flag is gone, and the citing claim reads `evidence moved`; `tm status --refresh --hash` hashes all six registered files and records nothing.

**Why.** The guide audit (`docs/design/guide-audit-2026-12.md`): "every command here is run by the test suite" was unbacked for these two.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-19 P8 (p8-prep) guide audit: `docs/user/getting-started.md`, the false and unbacked statements

**What.** Docs only; every sentence of the guide was read against the code (the table is `docs/design/guide-audit-2026-12.md`). Fixed:
- The opening said every claim is linked to steps, rows, and "the recorded check that the sentence still holds"; a qualitative claim has no steps, and the checks are evidence exists and the assertion (`claim_check::check`), so it now says so.
- "Every command below is run ... by the test suite" was false for the section 8 block: `tm file keep F6 --fingerprint-only` right after `tm file keep F6@v1` is refused (`keep_transition`, the latest version already kept), and the test keeps a second file, F7, as its fingerprint only; the block and its sentence now use F7, and the opening says the claim covers the `tm` commands of the code blocks, run with the test's own paths and values.
- "copies into its record only the files that claims cite": `tm file keep` copies a version no claim cites (`file_attrs::keep`).
- "The only runtime dependency is `git` on the path": no gate A code runs `git` (`Command::new` is used for the doctor's `uname` and `getconf` and the CLI's own re-exec); `tm init` checks for `.git` (`project_init.rs`, `E2009`). Fixed the same way in `README.md`.
- "a file without them is refused with `E3002`": the CLI's `--title` and `--description` are required arguments, so leaving one out is a usage error, exit 2; `E3002` is an empty or blank one (`tm-files/src/identity.rs`).
- "The spec is frozen with the file, so every check reads the table the same way": a second `tm table spec` records a new `file.parse_spec_set`, which replaces the file's `parse_specs` row (`tm-files/src/fold.rs`) that later checks read (`spec_on_chain`).
- "one such value [1e-300] would set the whole column's scale to 300 places and the next smaller one would be refused": the value itself is refused, `E3102`, since its positional form has more than 38 decimal places (`parse_dec_written` with `DEC_DIGITS`, then "a scale above 38"; `tm-files/src/parse.rs`).
- The add "keeps the cited version's bytes ... when no earlier claim or `tm file keep` did", and section 8's "copies each cited version's bytes": `plan_cited_keeps` skips a fingerprint-only version, a directory version, and one whose bytes are not on disk; both now point at section 8's list.
- "A qualitative claim cites a whole file, a page, or a panel ...; a mixed claim cites cells by key and asserts on them without steps": nothing restricts a qualitative claim's citation kinds, and a mixed claim may have steps (`build_content`); both are now said of the fixture's claims.
- "every step's table with the cited rows highlighted": the page emphasizes rows and columns on the final step only (`view/pages.rs`; 11.20).
- "an edit that changes only the bytes (a re-sort in place) is labeled `metadata only`": `hand_edit` decides the second equivalence only for a table with a parse spec; and "a cited version is kept when the first claim citing it is added" now points at section 8's exceptions.
- "The report is written as `audit.json` and `audit.html`": `write_report` names the two files by the report's hash (`audit.rs`).

**Why.** Part 3 of the p8-prep brief: one full audit of what the owner reads during gate A acceptance.

## 2026-12-19 P8 (p8-prep) guide audit: `docs/user/claims.md`, the false and unbacked statements

**What.** Docs only; every sentence read against the code (`docs/design/guide-audit-2026-12.md`). Fixed:
- The opening said a claim is a sentence, versions, steps, and an assertion, and that the assertion check is a quantitative claim's; a qualitative claim has neither steps nor an assertion and a mixed claim has an assertion (`build_content`, `Kind::has_assertion_check`), so it now says so.
- "The span's text is the sentence Toulmin records": `tm claim add` records its `--sentence`, which drift compares with the span's text (11.22; `report_check::drifts`), and `tm claim update-text` records the span's text (`claim_update_text.rs`); the sentence now says that.
- "rounded to 15 significant digits so the result is the same on every machine": the glibc build takes `log` and `exp` from the host's maths library and may differ in the last digit (design, Risks and Portability; the getting-started guide's Install section says so), so the sentence names the static binary.
- The sentence naming `tm file hash F1 --again` (punch list item 13, 2299060) had been put between the standard-error sentence's subject and its "say so", which then pointed at it; the standard-error sentence now comes first and says what the line says (items 9 and 14: the difference, and what the next scan does where that can be said).
- A 91-character line in the numbers paragraph is rewrapped, the text unchanged.

**Why.** Part 3 of the p8-prep brief.

## 2026-12-19 P8 (p8-prep) guide audit: `README.md`, the statements gate A's code does not bear out

**What.** Docs only (`docs/design/guide-audit-2026-12.md`). The README describes V1; three of its sentences named, as Toulmin's, things gate A does not build: "the history of the analysis runs that made the file" (runs are gate C), the threat stance's "changes not carried downstream" and "a script edited until a claim passes" (staleness and code versions, gate C) and "isolation keeps agents out of the record, and unisolated work is labeled" (sessions, gate B); each now says the gate it arrives with, and the opening says this release is gate A, hand-written claims on registered tables (the Gate exit criteria table). "It is built first for reports drafted by sandboxed AI agents" says agent sessions arrive in gate B. "Links every claim to ... the declared query steps" now says when the claim has steps. "`git` on the path is the only runtime dependency": no gate A code runs `git`; `tm init` checks for `.git` (`project_init.rs`, `E2009`). The threat stance stays three sentences (item 96).

**Why.** Part 3 of the p8-prep brief.

## 2026-12-19 P8 (p8-prep) guide audit: `tm table spec`'s way on after an unavailable latest version is true in each case

**What.** `table_spec::set` replaced every `E3203` from reading the latest version with "<path> on disk differs from <v> and its bytes are not kept; run `tm status` to version the file first". That was false for a missing file (no scan versions a missing file; `tm status` lists it missing), for a kept version whose object is gone ("not kept"), for a directory, and above `hashing.inline_threshold` (plain `tm status` records no version there). The message is now `bytes_missing`'s (item 6: what is at the path and the version's kept state), and only when a file is on disk does it add the scan that versions it: "run `tm status` to version the file first (`tm status --hash` above `hashing.inline_threshold`)" when this host's stat cache row holds the latest version's fingerprint or none, since the bytes then changed after the row's snapshot was confirmed and the stat test sees it (item 30); "run `tm status --refresh --hash` to version the file first" when the row holds another fingerprint, which may be these very bytes recorded before a later version came through another index (two hosts or two cache roots over one record), which only `--refresh` hashes again. The code is unchanged (`E3203`); section 9's `table.spec` row names the main case and is not edited. Test: `table_spec_on_a_changed_unkept_file_names_the_scan_that_versions_it`.

**Why.** Part 3 of the p8-prep brief: the ways on in gate A error messages that name a command.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-19 P8 (p8-prep) guide audit: the audit table, `docs/design/guide-audit-2026-12.md`

**What.** The audit of Part 3, as a table: each statement of the two guides and the README, and each CLI text that tells the owner what to do next (the flag table's next commands for the names gate A raises, the standard-error line of `tm claim add`, `supersede`, and `update-text`, and the ways on in gate A error messages that name a command), with its location, its verdict (true, false, or unbacked), the code that decides it, and the commit that fixed it. Counts: 111 true, 18 false fixed, 7 unbacked fixed, none removed, one false and not fixed: `expected-missing`'s next, "Permanent", while the label is computed from the stat cache and goes when the file is back, which needs the owner's decision on its kind (5.6), stopped under the one-condition rule. The file also records that `fixtures/ACCEPTANCE.md` holds item 82a's checklist and that `docs/decisions/musl-spike.md` exists. Commit 6d94cf5, before this one, rewrapped three getting-started paragraphs the audit's edits left ragged, text unchanged.

**Why.** Part 3 of the p8-prep brief.

## 2026-12-19 P8 (p8-prep) `Name::next` is `Name::next_command`

**What.** The method c9e0dca added to `tm_claims::flags::Name` for the next command a flag carries is renamed `next_command`, so it does not read as `Iterator::next`; the two entries above that named it, runbook section 6's row, and the audit table follow. Behaviour unchanged.

**Why.** Naming, found in the branch's self-review.

## 2026-12-20 P8 (p8-prep) review M4: an errored check shows its assertion as `error` with its code on every reader

**What.** A check the Checker stops before the assertion (a step's `E5002`; an `E6004` once `tm table spec` sets a cited table's spec again so a step no longer validates) records `assertion` `null` beside `error` (`tm-checker/src/run.rs`, `failed(.., None)`), and the Claims fold stores `assertion_outcome` `NULL` for it. Every reader took the null as a claim with no assertion check: the claim page and `tm claim check`'s text showed "no system check" with the code on a separate line, the report page's assertion column showed "no system check", and the index and file cells read "evidence holds; assertion no system check" in the all-hold style. `read::claims::shown_assertion` now gives the shown outcome, the recorded one or `error` when the verdict's `error` member is set; `error` is `null` for a claim the Checker does not run (`not_run_members`), so `None` stays the qualitative claim's "no system check". The claim page (`verdict_view`), the report page, the cells (`verdict_html`, through `checks_html`), and the CLI's `verdict_text` read it, so the assertion is `error (<code>)` everywhere and the index and file cells are not-all-hold with the error listed first. No stored value changes: the index's `assertion_outcome` stays `NULL` and `--json` and `tm-data` carry the body as recorded. No design edit: 7.3 already says `error` is shown with its code, and 11.20's cell rule is all-hold only when every check holds. Tests: the unit test `an_errored_check_shows_its_assertion_as_error_and_no_assertion_shows_none` (`read/claims.rs`) and the CLI test `an_errored_check_shows_its_assertion_as_error_with_its_code_on_every_reader` (de.tsv's spec set again with `padj` a `str`; `tm claim check C1` text, the claim page, the report page, and the index cell). No existing test's expectation changes: the tests that assert "no system check" read qualitative claims.

**Why.** p8-prep review M4: claims.md's verdict bullet, README's "never as passed", and 11.20's cell rule were false for an errored check.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-20 P8 (p8-prep) review M7: `tm table spec` takes the format from the registered file's path, so a handle needs no `--format`

**What.** `draft_format` read the extension of the argument as typed, so `tm table spec F1 ...` without `--format` was `E3105` though F1 is `de.tsv`, against getting-started's "the format comes from the file's extension" and `--format`'s help "(default: from the file's extension)". Owner's choice (the reviewer's preference): `table_spec::set_from_flags` resolves the argument with `file_by_handle_or_path` first and drafts over the file's repository path; `draft` and `draft_format` are unchanged (they read the path they are given). An unknown file is now `E3007` before the draft is built, where an unknown path without an extension was `E3105`; with an extension or `--format` it was `E3007` already, at `set`. The guide's sentence and the help text are now true and are not edited. Test: `table_spec_by_handle_takes_the_format_from_the_files_path`. No existing test's expectation changes: the one unregistered-file case (`figure.pdf --format csv`, `E3007`) is unchanged.

**Why.** p8-prep review M7, owner's choice: resolve a handle to its path before `draft_format`.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-20 P8 (p8-prep) review M9: every writing command says who holds the lock while it waits

**What.** 3.1 says a command waiting for the lock prints the holder's host, process ID, and the time until a takeover is allowed; every writing command passed a no-op to `Core::lock`, and only `tm lock break` passed the CLI's `on_wait`. The Core now carries the front end's wait notice, `Core::on_wait` (a `fn(&LockHolder, Duration)`, a no-op unless set), and `Core::lock(cap)` hands it to the Record's lock; the closure parameter is gone. The CLI sets its `on_wait` in `open` and `open_unsynced` (so `tm audit` too), and `project_init::init` takes it as a parameter and sets it before its one lock, since it builds its own Core. `tm lock break` keeps passing `on_wait` to `ops::lock::break_lock` as before. The line is printed at each poll of the wait (once a second by default), as `tm lock break` already printed it. getting-started's "Every writing command takes a short lock" drops "short" and says that `tm audit` holds the lock while it re-hashes the files and re-runs the checks (`audit.rs`: the lock is taken after the first verification and released after the report is written). Test: `a_writing_command_that_finds_the_lock_held_waits_and_says_who_holds_it` (`tm settings set` and `tm audit` against a lock whose heartbeat changes, then is removed). No existing test's expectation changes; call sites follow the signatures: the five `fx.core.lock(&fx.cap, |_, _| {})` of `ops/locked_tests.rs` lose the closure, and `testutil.rs` and `tests/scenarios/common.rs` pass a no-op to `project_init::init`.

**Why.** p8-prep review M9, as the reviewer wrote it: code per 3.1, and the guide's "short" dropped with the audit's hold stated.

**Unverified in the sandbox.** The CLI test and the tm-core tests link DuckDB.

## 2026-12-20 P8 (p8-prep) review M14: `tm init --attach` refuses a directory without `.git` (`E2009`)

**What.** Section 9's `project.init` row puts "the project root is a git repository" in the permission, for `--attach` as for `--record`; `attach` had no check, so `tm init --attach` in a directory without `.git` wrote a project file there and added the directory to the binding. `attach` now checks first, before reading the record or writing anything, through the one helper `init` uses (`require_git_repository`, the message unchanged). getting-started's "it refuses a directory without `.git`, `E2009`" and README's "`tm init` wants a git repository" are now true of both forms and are not edited. Test: `init_attach_refuses_a_directory_without_git_and_writes_nothing` (`E2009`, exit 1, no `.toulmin/` written, the binding file unchanged). No existing test's expectation changes: `init_attach_binds_a_second_checkout_to_the_record` attaches a copy that carries `.git`.

**Why.** p8-prep review M14: code per section 9's row.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-20 P8 (p8-prep) review M16: `tm audit --since` skips only a file its stat cache row confirmed after that audit

**What.** `rehash_files` skipped every file whose stat cache row had `confirmed_at` at or after the `--since` audit, and `stat_cache::put` writes `confirmed_at` on every row, including the row a plain `tm status` writes for a file above `hashing.inline_threshold` it left `possibly changed (unconfirmed)` (a snapshot, no fingerprint) and for a missing file (no snapshot). So a file changed or deleted after the last audit, whose scan confirmed nothing, was neither re-hashed nor listed, against `--since`'s help ("skip re-hashing files confirmed at or after that audit") and 7.3 ("`tm audit --since` is the one check that trusts a confirmation, for the files it skips"). The skip now also needs the row to hold a snapshot and a fingerprint, the reviewer's condition; such a file is re-hashed (a mismatch reported under `E3401`) or, absent, listed with `observed` null. The help text and 7.3 are now true and are not edited. Test: `audit_since_rehashes_a_file_left_unconfirmed_and_lists_one_found_missing_after_the_audit` (a 1.1 MB table changed above a 1 MiB threshold and `counts.tsv` deleted after an audit; `tm audit --since LAST` lists both, and `tm audit last` counts one file re-hashed and one mismatch). No existing test's expectation changes: the `--since` audit of `audit_reports_zero_differences_twice_and_audit_last_reads_it_back` runs on rows the first audit confirmed.

**Why.** p8-prep review M16.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-20 P8 (p8-prep) review m5: tests for `tm table spec`'s other two cases and two clauses of the `E3203` message

**What.** Tests only. `table_spec_names_no_scan_for_a_missing_file_and_refresh_hash_after_another_indexs_version`: a registered table deleted is `E3203` "... is not on disk, and its bytes are not kept" with no scan named (`table_spec::set` adds the way on only for a file on disk); and a file whose stat cache row on this index holds F7@v1's fingerprint while a second index (a second `XDG_CACHE_HOME` over the one record, 3.4) recorded F7@v2 and the file changed again is `E3203` naming `tm status --refresh --hash` (`version_first`), which records F7@v3, after which the spec is set. `the_e3203_says_only_its_fingerprint_is_kept_and_a_directory_is_never_read_as_one_file`: `tm table preview` of a fingerprint-only version whose file was edited (`files.rows`, through `locate_bytes`) says "only its fingerprint is kept", and `tm file panels` on a directory version says "raw is a directory, which is never read as one file". No code changes; no existing test changes.

**Why.** p8-prep review m5. The regression tests the item also names for M1, M2, M4, and M16 are in those findings' commits.

**Unverified in the sandbox.** Both tests link DuckDB.

## 2026-12-20 P8 (p8-prep) review R2 (owner ruling): `expected-missing` is a flag that clears when the file is back on disk

**What.** 5.6 gave `expected-missing` the kind Label and the clearing action "Permanent", while `read/flags.rs` computes it at read time from the stat cache: a row with no snapshot (the file missing at the last scan), the file marked removable, and the latest version's bytes not kept; a `tm status` that finds the file back writes a snapshot, and the name is gone. The guide audit stopped on it (`docs/design/guide-audit-2026-12.md`, "Stopped, not fixed", option (b)). The owner ruled (b) with no stored value. In order: 5.6's row is now Flag with the clearing action "The file back on disk, at the next `tm status`"; item 66 lists it among the scan-derived flags, none stored, cleared when a `tm status` finds the file back; `tm_claims::flags` gives it kind `Flag` and that clearing action, and gate A's next (`Name::next_command`) is "The file back on disk, at the next `tm status`; the flag lasts while the file is missing" (removable is one-way, and a missing file's bytes cannot be kept, so nothing else clears it while the file is missing); `flags.list` and every reader now give its `kind` as `flag`. getting-started section 8 says it is a flag that lasts while the file is missing and goes at the first `tm status` that finds it back. The doc comments of `stat_cache_flags` and of 7.3's `Rule::expected_missing` say flag. Test: `expected_missing_is_a_flag_cleared_by_the_file_back_on_disk` (`tm-claims`). No existing test's expectation changes: `item_66_split` checks kinds for the fold and row sources only, and the CLI test that reads the name (`a_removable_and_deleted_version_is_not_checkable_with_its_7_3_detail`) asserts its subject, not its kind.

`audit.completed`'s `counts.open_flags` now counts `expected-missing`, so the `audit.completed` events recorded before this branch count differently; it is a change of a stored value's meaning, not of a stored format.

**Why.** Owner ruling R2 in the fix round for reviews/2026-12-20-p8-prep.md.

## 2026-12-20 P8 (p8-prep) review R3 (owner ruling): CUJ 1's parse spec is "recorded", not "frozen"

**What.** CUJ 1 said `samples.tsv`'s "frozen parse spec is recorded"; a second `tm table spec` records a new `file.parse_spec_set`, which replaces the file's `parse_specs` row that later checks read (`tm-files/src/fold.rs`, `spec_on_chain`), as getting-started says since the guide audit. CUJ 1 now says "its parse spec is recorded". The guide audit's "Found in passing" note left the word to the owner.

**Why.** Owner ruling R3 in the fix round for reviews/2026-12-20-p8-prep.md.

## 2026-12-20 P8 (p8-prep) review m2: 5.6's `evidence moved` row states the restore rule, and its clearing cell names a supersede and a retract

**What.** Design and code. 5.6's `evidence moved` row now states the owner's restore rule of 2026-12-18 (the Part 1 entry above; `stands_for` in `read/flags.rs`): a version recorded with the pinned fingerprint after a newer one is the pinned bytes back, the first reason is read from the last version holding the pinned fingerprint and raised only when a later version is not `metadata only` or `carried forward`, and the restored bytes count once a scan records them. Its clearing cell, "`tm claim accept`, a rerun, or restoring the bytes", omitted the supersede and the retract that gate A's next names and the code honours (`is_final`); it is now "`tm claim accept`, a rerun, restoring the bytes, a supersede, or a retract", and `Name::clearing_action` (5.6's column in code) follows. Gate A's next is unchanged.

Existing test changed: `gate_a_next_names_no_later_gate_command` (`tm-claims`) asserted `Name::EvidenceMoved.clearing_action()` equal to "`tm claim accept`, a rerun, or restoring the bytes"; run after the edit it failed on that line alone, and it now asserts the new column text. Run here: `cargo test -p tm-claims --lib`, 10 passed.

**Why.** p8-prep review m2.

## 2026-12-20 P8 (p8-prep) review m1: 11.20's claim page row says what 7.3 does with a kept version whose object is gone

**What.** Docs only. 11.20's `claims/<ref>.html` row gave "since 7.3 holds the first two" as why a kept version whose object is gone and a whole-file citation whose file differs with the bytes not kept get no clause beside another cited version. For the first, 7.3 holds a whole-file citation, a panel citation runs its label test, and a `cells` or `page` citation's check is refused with `E3203` (punch list item 8's correction, made in `shown_unavailable`'s doc comment and the runbook row on this branch but not in 11.20). The clause is now the reviewer's: "since 7.3 holds a whole-file citation of the first and refuses a `cells` or `page` citation of it, and holds the second".

**Why.** p8-prep review m1.

## 2026-12-20 P8 (p8-prep) review m4: 7.3 and two doc comments say what the standard-error line says, not that a flag follows

**What.** Design first, then doc comments; no behaviour change. 7.3's reading paragraph said the operation "says so on its standard error", and the doc comments of `claim_check::Checked::disk_differs` and of the CLI's `warn_disk_differs` gave the flag following the next scan as the line's reason ("so a front end says so"); since punch list items 9 and 14 (b643602) the line says only that the file differs and what the next scan does with it where that can be said, and never promises a flag. 7.3 (design, and its copy in docs/spec/claims.md, which spec-drift keeps equal) now says that, and both doc comments say the same.

**Why.** p8-prep review m4: stale paraphrases left by b643602, which no design edit preceded.

## 2026-12-20 P8 (p8-prep) review m6: item 15, the disk-differs reason reached only through a second index, and two checkouts on one machine

**What.** Design, runbook, and this entry; no code change. Re-audit addendum 5's item 15 found that `evidence moved`'s disk-differs reason (`read/flags.rs`, `evidence_moved`) has no path on one index: every fingerprint written into the stat cache, by `tm status` (a hashed file's latest or newly recorded version, a missing file's latest; an unconfirmed row gets none), `tm file register`, `tm file hash`, or an audit that matched (`audit.rs`, only on a match), is the file's latest version's or that of the version just recorded, a rename moves a row (`file_attrs.rs`), and with no newer version the latest stands for the pinned version (`stands_for`), so on one index the flag's one gate A reason is "newer version exists" ("upstream changed" is gate C's). The p8-prep review (Part 2, item 15) found the path through a second index over the one record: each index, `<cache root>/<project-id>/<hostname>/` (`project.rs`, `index/locate.rs`), has its own stat cache, and every command opens a Core that applies the chain's new events without a scan (`Core::open`); once host A records `F@v2`, host B's `tm status --flags`, `tm claim show`, or `tm view` reads a claim citing `F@v2` as "disk differs: <path> no longer matches F@v2 (now <v1's fingerprint>)" from B's row, until B's next scan. That is true of a separate working copy and false of a shared one for that window; after both hosts have scanned, each row holds what that host's disk held, and the flag is right. The owner accepts the window for gate A (fix-round ruling of 2026-12-20, m6 as the reviewer wrote it). 7.3's reading paragraph (design and docs/spec/claims.md) now says that on one index the reason is "newer version exists" and that "disk differs" comes through a second index, with the window; item 66's scan-derived list says which source each reason reads. Runbook section 6 gains a row for the review's O1: two checkouts on one machine and cache root share one index and one stat cache (no checkout in the index path; rows keyed by repository-relative path), so differing working copies alternate versions and the flag describes whichever scanned last; pre-existing, for gate A acceptance if the owner works that way, else a later gate.

**Why.** p8-prep review m6 and observation O1.

## 2026-12-20 P8 (p8-prep) review m7: section 9's `table.spec` row states the `E3203` cases and the scan that versions a changed file

**What.** Docs only. The row's `E3203` cell named one case of four ("the file on disk differs from the latest version and its bytes are not kept") and "(`tm status` versions it first)", false above `hashing.inline_threshold`. It now states the guide audit's rule as built (`table_spec::set`, `version_first`, `ops::bytes_missing`): the message says what is at the path and the version's kept state, and for a file on disk names `tm status` (`--hash` above the threshold) when this host's stat cache row holds the latest version's fingerprint or none, else `tm status --refresh --hash`; a directory or a missing file gets no scan named. The cases are tested by `table_spec_on_a_changed_unkept_file_names_the_scan_that_versions_it` and, for the missing file and `--refresh --hash`, by m5's test.

**Why.** p8-prep review m7.

## 2026-12-20 P8 (p8-prep) review m11: runbook section 6's F2 row takes B1b's and B10's conditions for `evidence moved`

**What.** Docs only. The row (edited on this branch for punch list items 2 and 8) said the signals for a whole-file citation whose file differs with the bytes not kept are the standard-error line and "`evidence moved` after the next `tm status`", false above `hashing.inline_threshold` (plain `tm status` records no version, re-audit addendum 4, B1b) and for a version the scan labels `metadata only` (B10). It now says the flag follows once a scan records the changed file as a new version that is not `metadata only`: the next `tm status`, or `tm status --hash` above the threshold.

**Why.** p8-prep review m11.

## 2026-12-20 P8 (p8-prep) review m3: the next-command entry names the one place a flag's next is stored

**What.** Docs only. The entry "the `evidence moved` flag's next names only what gate A can do" said the next is "computed at read time and stored nowhere". `tm audit` stores each open flag's `next` in its report (`audit.rs`, the `open` member built from `compute`, `Flag::to_json` in `read/mod.rs`), and the report's hash is on the chain in `audit.completed`, so a report written before this branch carries 5.6's text. The entry now says so; the report format is unchanged, and only the text inside reports written from now on differs.

**Why.** p8-prep review m3.

## 2026-12-20 P8 (p8-prep) review n1: the F2 paragraph's tail counts three unshown versions

**What.** Docs only. The tail of the "Added 2026-12-16 (host run F2)" paragraph under the p8-keep review M1 entry said the later format version would let the reason name "either unshown version"; the paragraph itself, after re-audit N2 and punch list item 2, names three (a kept version whose object is gone, a whole-file citation whose file differs with the bytes not kept, and a steps table no `--cited` names). It now says "any of the three unshown versions".

**Why.** p8-prep review n1.

## 2026-12-20 P8 (p8-prep) review n4: the Part 1 entry names punch list item 4

**What.** Docs only. Re-audit addendum 2's punch list item 4 (5.6's clearing column and the flag table's next offer "restoring the bytes", which did not clear the reason a gate A edit raises) was closed by the owner decision of 2026-12-18 and the next-command entry, neither of which named it. The decision's entry now opens by naming it.

**Why.** p8-prep review n4.

## 2026-12-20 P8 (p8-prep) review R1 (owner ruling): the N3 test is `a_directory_version_shows_directory_true_in_file_show`

**What.** Test name and docs; no assertion changes. The CLI test `a_directory_version_shows_directory_true_and_the_reason_names_no_keep` asserts `directory` in `tm file show --json` alone (re-audit addendum 2, item 3); it is renamed `a_directory_version_shows_directory_true_in_file_show`, its doc comment says it asserts the member alone, as the name says, and the re-audit N3 entry and the punch list item 1 entry, which name it, give the new name beside the old.

Existing test changed: `a_directory_version_shows_directory_true_and_the_reason_names_no_keep`, renamed as ruled; its body and expectations are unchanged.

**Why.** Owner ruling R1 in the fix round for reviews/2026-12-20-p8-prep.md.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-20 P8 (p8-prep) review n3: the R4 test's comment gives the line's content, not the flag, as what it says

**What.** Comment only. In `an_add_citing_a_version_whose_file_changed_since_registration_keeps_nothing_and_is_recorded`, the comment above the second add said the add prints the line "since the flag follows the next scan", the premise punch list items 9 and 14 replaced; it now says the line gives the difference and what the next scan does with it. The test's assertions are unchanged.

**Why.** p8-prep review n3.

## 2026-12-20 P8 (p8-prep) review M1: a directory version restored or edited in place is recorded by `tm status --refresh`, stated, with the gap in runbook section 6

**What.** `tm status` compares a directory version's own stat: `look` stats the path itself and the stat cache row's snapshot is the directory's (`Candidate::of_directory`), and a file rewritten in place inside the directory, with no entry added, removed, or renamed directly in it, leaves that stat unchanged, so `decide` gives `Unchanged`. Plain `tm status` therefore records neither an in-place edit nor an in-place restore of a directory: after an in-place restore the flag stays, and after a recorded restore an in-place edit stays hidden. `evidence moved`'s next, getting-started section 8, and claims.md's verdict bullet named `tm status` as what records the restore. Owner's choice (b), say it and record the gap: the next (`Name::next_command`) is now the reviewer's, "Restoring the cited bytes (recorded by the next `tm status`, with `--hash` above `hashing.inline_threshold`, or `tm status --refresh` for a directory whose files were rewritten in place), a supersede, or a retract"; both guides say that for a directory version `tm status` compares the directory's own stat, which changes when an entry is added, removed, or renamed directly in it, so a file rewritten in place inside it is recorded by `tm status --refresh`, not by plain `tm status` (`--refresh` passes no previous snapshot, so `decide` hashes the directory, whose own size is far under the threshold), and name `tm status --refresh` among the scans that record restored bytes. The wording says "not by plain `tm status`" rather than "only": `tm file hash --again` also records a new version. Runbook section 6 gains a row: the scan does not do items 28 and 30's directory test (each manifest entry's snapshot, decided from previous and current snapshots), to be fixed before gate C (owner ruling), after which the next, the guides, and the test drop `--refresh` for a directory. Test: `a_directory_restored_in_place_is_recorded_by_tm_status_refresh_alone` (a claim citing a directory; an in-place edit recorded by `tm status --refresh` and not plain `tm status`; the in-place restore not recorded by plain `tm status`, the flag still on; `tm status --refresh` records F1@v3 with F1@v1's manifest fingerprint and the flag is gone, read from `tm status --flags`). No existing test's expectation changes: `gate_a_next_names_no_later_gate_command` checks the next's opening words only.

**Why.** p8-prep review M1, owner's choice (b) with the reviewer's wording, the runbook row, and the test the item names.

**Unverified in the sandbox.** The CLI test links DuckDB.

## 2026-12-20 P8 (p8-prep) review M2: getting-started says a re-sort is `metadata only` only while the version before it has kept bytes

**What.** Guide and test; no code change. getting-started section 7 said a re-sort in place of a table with a parse spec "is labeled `metadata only` by the `tm status` that records it and flags no claim". `hand_edit` decides the same-table equivalence only from the latest version's kept bytes (`kept_bytes`), and a version a scan records is not kept (`tm-files/src/fold.rs`, `version_added`, `kept_object` NULL), not even a restored one whose bytes the record holds as the cited version's object; so a second re-sort, or a re-sort after the cited bytes were put back, is `content changed`, and `stands_for` raises `evidence moved` on the claims citing the earlier version (5.6, owner ruling B). Owner's choice (a): the sentence takes the reviewer's wording, with one clause qualified so it is true when the owner keeps the intermediate version: the later re-sort "follows a version `tm status` recorded, which is not kept unless a claim or `tm file keep` kept it". The paragraph is rewrapped; its other text is unchanged. Test: `a_second_re_sort_or_a_re_sort_after_a_restore_is_content_changed_and_flags_the_citing_claims`, with a helper `rotated` giving a third row order, since `re_sorted` applied twice gives back F1@v1's bytes, which is a restore and clears the flag: a first re-sort is F1@v2 `metadata only` with no flag, a second in another order is F1@v3 `content changed`, not kept, with C1 to C6 flagged; and after an edit and a restore (F1@v3), a re-sort is F1@v4 `content changed` with C1 to C6 flagged again. No existing test's expectation changes.

**Why.** p8-prep review M2, owner's choice (a), with the test the item names.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-20 P8 (p8-prep) review M3: `assertion fails`' next names a supersede and a retract, not a revision

**What.** Gate A's next for `assertion fails` was 5.6's clearing column, "A revision, a supersede, or a retract". Gate A's one revision is `tm claim update-text`, whose batch is `claim.revised` then `claim.checked` with the steps, assertion, and cited versions unchanged (`claim_update_text.rs`): the Claims fold clears the flag at the revision (`fold.rs`, `revised`) and raises it again at the check when the assertion still fails over the same pinned bytes (`checked`). Only `claim.retracted` and `claim.superseded` clear it for good (`fold.rs`). `Name::next_command` now gives the reviewer's text, "A supersede, or a retract (`tm claim update-text` re-checks the same assertion)"; 5.6's column stays as it is for the gates where a revision changes the assertion. getting-started section 5 and claims.md's Flags bullet say each flag is listed with "the action that clears it", not "the command".

Existing test changed, as the item rules: `gate_a_next_names_no_later_gate_command` (`tm-claims`) is extended to assert that `assertion fails`' next starts "A supersede, or a retract" and names no revision; its other assertions are unchanged.

**Why.** p8-prep review M3.

## 2026-12-20 P8 (p8-prep) review M5: the claim page names `--limit` in the command that reads every row

**What.** The claim page said `tm claim evidence C --json` and `tm claim citing-rows C --json` return the rest of the capped tables, while both default their `limit` to `view.rows_per_page` (section 10; `read/claims.rs`), the page's own cap, so they returned the rows already shown. Owner's choice: the page names `--limit`, with no section 10 change. The Evidence section now names `tm claim evidence <ref> --limit N --json`, N the largest true row count among the steps of the page's `claims.evidence` result (`largest_row_count`), and the citing-rows line, shown when capped, names `tm claim citing-rows <ref> --limit N --json` with N its true count; each "returns every row" ("returns them all" for the citing rows), which a limit of the largest count makes true. 11.20 names "`tm claim evidence --json`" and "`tm claim citing-rows <ref> --json`" as the way to read the rest; the page's command is that command with `--limit`, which 11.20 does not exclude, and 11.20 is not edited. Test: `the_claim_page_names_the_limit_that_returns_every_row` (`view.rows_per_page` 3; the page names `--limit 12` for claim 1, whose steps hold 12, 8, 8, and 5 rows, and that command returns every row of every step while the default returns 3; the citing-rows command, when shown, returns its stated count). No existing test's expectation changes: no test read the two commands.

**Why.** p8-prep review M5, owner's choice.

**Unverified in the sandbox.** The test links DuckDB.

## 2026-12-20 P8 (p8-prep) review M6: the guides say a `dec` column's scale is measured by `tm table spec` and stored with the spec

**What.** Docs only. Both guides said a `dec` column is read at "the largest number of decimal places seen". `complete_spec` (`tm-files/src/parse.rs`) measures the scale once, when `tm table spec` runs, from the version it reads, and stores it in the spec (`fixtures/specs/de.json`, `"scale": 4`); a later version holding a value that cannot be written at that scale without changing it is `E3102` "does not fit the spec's scale" (`typed_table`; trailing zeros fit, 11.7, ruling 39) until `tm table spec` runs again. getting-started's column-type bullet and claims.md's numbers paragraph now say so, the latter rewrapped.

**Why.** p8-prep review M6, as the reviewer wrote it, with the trailing-zeros case stated so the clause is true.

## 2026-12-20 P8 (p8-prep) review M8: the guides and `text drifted`'s next say every span with the ref is compared and `tm claim update-text` records the first

**What.** Two spans may carry one ref (`tm-claims/src/spans.rs`), and drift is computed for every stored span of every registered report (`report_check::drifts` with no report; `read/flags.rs`, `span_flags`), while `tm claim update-text` records the text of the first span with the ref in the claim's own report, in file order (`claim_update_text.rs`, `.find`). So a second span with other text, or a span in another report, keeps `text drifted` after `update-text`; getting-started section 5, claims.md's span section, and the flag's next ("`tm claim update-text`, or editing the span back") said `update-text` clears it. Owner's choice: state the behaviour, `update-text` unchanged. Gate A's next (`Name::next_command`) is now "`tm claim update-text`, which records the first span with the ref in the claim's report, or editing the span to match; each span with the ref is compared, so one with other text stays drifted until edited to match"; 5.6's column is unchanged. Both guides say every span carrying the ref, in every registered report, is compared, which span `update-text` records, and that a span with other text stays drifted until edited to match (claims.md gives the abstract-and-results case).

Existing test changed: `gate_a_next_names_no_later_gate_command` (`tm-claims`) asserted `text drifted`'s next equal to 5.6's clearing action; run after the edit it failed on that line alone, and it now asserts the next names the first span and says the others stay drifted. Run here: `cargo test -p tm-claims --lib`, 10 passed.

**Why.** p8-prep review M8, owner's choice.

## 2026-12-20 P8 (p8-prep) review M10: `tm report spans` shows the text as of the last rescan

**What.** Docs only. getting-started said `tm report spans T1` lists each span's "current text". `reports.spans` reads the stored spans (`read/reports.rs` through `report_check::drifts` and `stored_spans`), so after an edit to the report and before a rescan it shows the old text and no drift. The sentence now says the text is as of the last rescan, and names the commands that rescan the reports (`rescan` callers in `ops/`): `tm status`, `tm report check`, `tm report add`, and `tm claim add`, `supersede` (through `add_locked`), `update-text`, and `retract`. The reviewer's "or a claim command" was not used: `tm claim check` and `tm claim review` do not rescan.

**Why.** p8-prep review M10.

## 2026-12-20 P8 (p8-prep) review M11: the audit reports a hand edit by name only until `tm status` records it

**What.** Docs only. getting-started section 7 said a table edited by hand is reported by name. The audit's re-hash compares the disk with the file's latest version (`audit.rs`, `rehash_files`, the expected fingerprint read from that version's `file.version_added`): an edit no scan has recorded is a mismatch, reported under `E3401` with its path; once `tm status` has recorded it as a version, the disk matches that version and the audit names nothing, and an uncited or `metadata only` edit appears nowhere in the report. The sentence now says so, and that a recorded edit shows in `tm file versions` and as `evidence moved` on the claims citing the earlier version, on none when the new version is `metadata only` or no claim cites the earlier version. The paragraph is rewrapped.

**Why.** p8-prep review M11.

## 2026-12-20 P8 (p8-prep) review M12: the exit-code table says what exits 1 and 2

**What.** Docs only. getting-started's table said exit 1 is a catalog refusal whose code is printed, with the error object under `--json`, and exit 2 is "a missing or malformed argument". `main.rs` maps every error that is not `E2201` (3) or `E2102`/`E2103` (4) to 1 (`exit_code`), and prints the error object only for a catalog error (`as_format`), so an I/O, index, or engine error also exits 1, with its message and no code or object; and a value the command line accepts as a string and the Core refuses is exit 1, not 2: a malformed citation (`E6007`, `tm-formats` `citation.rs`) or a setting value outside its form (`E7002`). Exit 2 is clap's usage fault (a missing argument, or a value its parser refuses, `a_malformed_argument_is_a_usage_fault_and_an_unknown_one_a_catalog_refusal`) and the CLI's own `exit(2)` for arguments that do not go together (`--start` or `--limit` beside the 11.23 `cells` spelling; `tm apply`'s `--yes-override` gate, unreachable in gate A). The rows for 1 and 2 now say so.

**Why.** p8-prep review M12.

## 2026-12-20 P8 (p8-prep) review M13: the guides say the Evidence section shows the `E3203` refusal when a cited table's bytes are unavailable

**What.** Docs only. getting-started section 6 and claims.md's Evidence bullet said each claim page shows every step's table. With a cited table's pinned bytes unavailable (section 8's own case), `claims.evidence` is refused with `E3203` (`read/claims.rs`, the `Unavailable` arm) and the page's Evidence section says the query was refused with that code instead of showing the tables (`view/pages.rs`; 11.20's rule for a refused query; `a_claim_page_for_a_version_whose_bytes_are_gone_shows_the_assertion_as_not_checkable`). Both guides now say so.

**Why.** p8-prep review M13.

## 2026-12-20 P8 (p8-prep) review M15: `E2004` and `E2005` say to run `tm init` from the repository root

**What.** Commands find the project root upward (`find_repo_root`), but `tm init` binds its working directory (`commands/init.rs`), so from a subdirectory "run `tm init`" led to `E2009` and "run `tm init --attach ...`" bound the subdirectory and wrote a nested `.toulmin/project.json` (since M14, `E2009` too unless the subdirectory holds `.git`). Owner's choice: no root search; the three messages (`Project::open`: no project file, no binding, and a root the binding does not serve) now end "from the repository root". Codes unchanged; no test asserted the text (the `project.rs` unit tests and `init_attach_binds_a_second_checkout_to_the_record` assert the codes).

**Why.** p8-prep review M15, owner's choice.

## 2026-12-20 P8 (p8-prep) review M17: claims.md's kind table says a mixed claim without steps needs a `cells` citation

**What.** Docs only. The kind table's `mixed` row said "`--assert`, with or without `--steps`"; a claim with an assertion, no `--steps`, and no `cells` citation is refused with `E6002` whatever its kind (`claim_add.rs`, `build_content`; 7.2). The row now says "`--assert`, with `--steps` or, without them, a `cells` citation", as the `quantitative` row already does.

**Why.** p8-prep review M17.

## 2026-12-20 P8 (p8-prep) review M18: claims.md says other claims citing these rows are matched through key maps

**What.** Docs only. claims.md's bullet said the section lists the rows of this claim's final table "that another claim also cites". `claims.citing_rows` joins `claim_keys` (`read/claims.rs`), which the Claims fold fills from each check's `key_map` (`tm-claims/src/fold.rs`), so a claim with no assertion check, a qualitative claim citing `F1@v1#gene_id=G05` for one, has no key map and is never listed though it cites the row. The bullet now says the rows another claim's checked final table (its key map) also holds, and that a claim with no assertion check is never listed.

**Why.** p8-prep review M18.

## 2026-12-20 P8 (p8-prep) review M19: the add's kept line drops "the first claim citing it"

**What.** `tm claim add` and `supersede` printed "kept V (N bytes compressed): the first claim citing it" for each version they kept. An add that keeps V after an earlier claim could not (R4: the file differed at that add, `file_attrs.rs`; or the file was missing) is not the first claim citing V. Owner's choice: the clause is dropped; the line is "kept V (N bytes compressed)", and getting-started's example output follows. The JSON's `kept` entries are unchanged, and `update-text`'s line is not in the finding and is unchanged. No test asserted the clause (it appears only in failure messages of tests that read `kept`).

**Why.** p8-prep review M19, owner's choice.

## 2026-12-20 P8 (p8-prep) review M20: one clause each in the guides, the README, and four CLI texts

**What.** Each clause was read against the code first.
- (a) getting-started's `--json` paragraph named `rows` among the read commands whose JSON is "the same data the static view embeds"; no page calls `files.rows` or `checker.*` (`view/pages.rs`). It now says a read command's JSON is the query's result, and for the queries the pages call it is the data the pages embed.
- (b) The binding is under `$XDG_CONFIG_HOME/toulmin/projects/` when that variable is set and not empty, else `~/.config/toulmin/projects/` (`Dirs::from_env`); the guide now says so. Item 73's own `<config>` sentence states this rule, while its opening sentence, OQ6, and section 9's `project.init` row name `~/.config/toulmin/projects/` alone: the code follows item 73's `<config>` sentence, and the other three name only the default path. Recorded here as the deviation the review asked to record; those three design passages are not edited.
- (c) A file's source is optional (`--source`; `Identity::source` is an `Option`, null for four of the guide's five registrations).
- (d) An `int` or `dec` value wider than 38 digits passes `type_cell` and fails in `to_arrow` with "value wider than 38 digits", naming neither row nor column (`tm-formats/src/typed_value.rs`); the guide says so beside the row-and-column rule.
- (e) A computed `int` is exact up to 6,145 digits and never rounds (`tm-checker/src/eval.rs`, `int_fits`); only `dec` results round to 34 digits. Both guides now say so.
- (f) G11's `padj` is 0.0008 (`fixtures/de.tsv`), so the range is 0.0008 to 0.5.
- (g) getting-started's "since nothing holds the table the check ran over": the parse cache does hold it; the reason is now "since a check never reads a table without its pinned bytes" (`claim_check.rs`; item 48).
- (h) A bare column name must match `[A-Za-z_][A-Za-z0-9_]*` (`expr.rs`, the tokenizer), and `missing`, `true`, and `false` written bare are literals while `and`, `or`, and `not` are operators (the parser); claims.md now says names outside that pattern, and those six words, take backticks.
- (i) claims.md's "Every number is exact decimal arithmetic except" the log family: every `dec` result, a division's included (division always gives a `dec`), is rounded to 34 digits (`fix`, `dec_div`); it now says `int` arithmetic is exact and `dec` results round at 34 digits.
- (j) "a check that does not hold is listed first wherever the two are summarized": the report page has fixed Evidence and Assertion columns and the CLI prints evidence first; 11.20 puts the rule on a cell that lists both checks, the index and the file pages, and claims.md now says that.
- (k) README: `reference/` holds the checker and formats references (the record suite's cases are written by `tm-record`'s `gen-chain` example), and `fixtures/` is read by the CLI, Core, Files, and span tests and the smoke script, not by every suite (`tm-checker`'s tests and the conformance suites do not read it).
- (l) `claims.evidence`'s `E3203` said "(not kept, and the file on disk no longer matches or is gone)" of every unavailable version, a kept one whose object is gone included, item 6's falsity in the sibling message. It now states, for each version the Checker found unavailable, what is at its path and its kept state, with `ops::bytes_missing_text`, the text `bytes_missing` now builds its error from (punch list item 6). Code `E3203` unchanged; no test asserted the old message.
- (m) "No audit has run" (index page and `audit.html`) after audits that all stopped: `audit.last` reads `audit.completed` alone. Both now say "No completed audit".
- (n) The stopped audit's "no lock was taken" (the report page's summary in `audit::html`, and `tm audit`'s text) is false for the stop under the lock, after the second verification, which releases the lock with its queued events (`audit.rs`). The report records nothing that tells the two stops apart and its format is not changed, so the clause is dropped from both texts; "the re-hash and the re-run did not run" and "no audit.completed recorded" stay, and are true of both.

The paragraphs edited are rewrapped, claims.md's Verdict bullet whole, their other text unchanged. No existing test's expectation changes: the tests that read the audit page assert "the re-hash and the re-run did not run", which stays, and the tests whose messages say "no lock was taken" check `HEAD` themselves.

**Why.** p8-prep review M20.

**Unverified in the sandbox.** The code clauses (l), (m), and (n) are covered by no new test; the crates that hold them link DuckDB.

## 2026-12-20 P8 (p8-prep) review m8: the guides say what the tests run, show claims 2 to 6, and move the file before `tm file rename`

**What.** Docs only; no guide-runner test (owner's choice). getting-started's opening said every `tm` command in its code blocks is run by the test suite or the smoke script "so what you read here is what the binary does", and claims.md said every command it names is run by the test suite; 27 of getting-started's code-block commands run only with `--json` added (`Project::json`), so their text output is in no test, and several commands claims.md names run with other arguments. Both openings now say the commands are run against the fixture, many only with `--json` (claims.md: or with other arguments), so the suite checks their JSON and not the text. Section 4 showed C1's add and then the C7 block, which run in that order is `E6201` (the next ref is C2); it now shows the adds of claims 2 to 6, the arguments of `fixtures/claims/2` to `6/args.txt` (the ones `Project::fixture_after` runs), before the C7 block. Section 8's block ran `tm file rename F3 raw_counts.tsv`, which moves nothing on disk (`file_attrs::rename`: the owner renames the file, before or after), while the test moves the file first; the block now runs `mv counts.tsv raw_counts.tsv` before it, and a sentence after the block says why.

**Why.** p8-prep review m8, owner's choice: reword, show C2 to C6, move the file first.

## 2026-12-20 P8 (p8-prep) review m9: three README statements stated as what they are, or cut

**What.** Docs only. "Makes the right setup the default" named no mechanism and is cut from the threat stance, which stays three sentences (item 96). "An assertion loosened" is shown by an agent's revisions, which keep the ref as separate events the history lists (design 5.3's threat table, "Agent loosens an assertion", a session row); gate A has no agent revisions and no way to change an assertion but a supersede, so the README now says "from gate B an assertion loosened". "`docs/decisions.md` logs every deviation" was a process promise no code decides; it now says the file records the decisions and deviations made while building the design. Both paragraphs are rewrapped.

**Why.** p8-prep review m9.

## 2026-12-20 P8 (p8-prep) review m10: `audit.html` names no cause for a report not in the export, and `tm file restore`'s help names its gate

**What.** `audit.html` said a report not in the export "was written elsewhere with `tm audit --out`"; the export also leaves the link out when the record's report JSON is missing or does not hash to its name (`view_export.rs`), and 11.20 says only that the report is not in this export. The parenthesis is now "(the report is not in this export)". `tm file restore`'s help, "Restore a retired file", described a command every gate A call refuses: no file is retired before gate C (item 66), so `restore` is `E3201` for every file (`file_attrs::restore`; `tm-files` `Identity::restore`); the help now says so. No test reads either text.

**Why.** p8-prep review m10.

## 2026-12-20 P8 (p8-prep) review Part 3: the guide audit table carries the review's re-grade and each fixing commit

**What.** Docs only, last in the fix round. `docs/design/guide-audit-2026-12.md` gains a section on the re-grade after reviews/2026-12-20-p8-prep.md: the review differed from the table in 43 places (37 false, 6 unbacked) and the owner ruled the stopped row (R2). Each of the 41 rows those places fall in now gives the review's verdict, what the audit had, and the case in a few words, and its Commit cell adds the fixing commit with the finding; the 11 places outside the table are added as rows (two README statements not graded before, nine CLI texts found by the review). The stopped section is now "Stopped, then ruled" (R2), and the found-in-passing notes name R3 and m6. Counts after the re-grade: 79 true, 58 false fixed, 11 unbacked fixed, none stopped, 148 rows, 52 of them re-graded or added by the review; the audit's own counts are kept beside them. Locations stay as in the tree that added the file, which the review's line numbers match.

**Why.** The fix round's last step: every re-graded row carries its fixing commit.

## 2026-12-21 P8 (p8-prep) fix round 2 item 1 (R2, the rest of the ruling): 7.3's cells row reads `not checkable`, `expected-missing`

**What.** Design, its copy, and the R2 entry; no code change. 7.3's cells row read "`not checkable`, labeled `expected-missing`" in the "Removable and deleted, not kept" column; "labeled" is deleted, so the cell reads as the whole-file, page, and panel rows do, and docs/spec/claims.md copies 7.3 again (spec-drift). The R2 entry (2026-12-20) loses its sentence saying that 7.3's cells and docs/spec/claims.md still said "labeled `expected-missing`", which is no longer true.

**Why.** The confirmation pass of reviews/2026-12-20-p8-prep.md found R2 open in 7.3 and its copy; fix round 2, item 1, as the reviewer wrote it.

## 2026-12-21 P8 (p8-prep) fix round 2 item 2: three false clauses deleted, from getting-started section 7, 7.3's reading paragraph, and runbook section 6

**What.** Three deletions; each removes text and adds none, and no other word changes. Where a deleted clause followed a semicolon, the semicolon went with it and the sentence ends at the period that ended the clause.
- (a) M2, getting-started section 7: "; a second re-sort, or one after the cited bytes were put back, follows a version `tm status` recorded, which is not kept unless a claim or `tm file keep` kept it, so it is `content changed` and the claims citing the earlier version carry `evidence moved`" is deleted, so the sentence ends "... and flags no claim." It was false when a claim or `tm file keep` kept the intermediate version: `hand_edit` then parses those kept bytes (`status.rs`), and the next re-sort is `metadata only` and flags nothing. The paragraph's remaining lines are rewrapped. The test `a_second_re_sort_or_a_re_sort_after_a_restore_is_content_changed_and_flags_the_citing_claims`, which pins the unkept cases, is unchanged.
- (b) m6, 7.3's reading paragraph (design and docs/spec/claims.md, copied again): ": once the other index records a later version, a claim citing that version reads "disk differs" on this index, whose row still holds the fingerprint of the bytes it confirmed before, until this index's next scan; that is true of a separate working copy, whose disk does differ, and false of a shared one for that window" is deleted, and in the parenthesis after it "; the owner accepts the window for gate A, 2026-12-20". "Until this index's next scan" was false for a separate working copy: that scan finds the stat unchanged and writes nothing (`status.rs`), so the row keeps the old fingerprint and the claim keeps reading "disk differs", rightly. The one-index statement before it, which item 66 points to, stays.
- (c) m6 (review O1), runbook section 6's two-checkouts row: the sentence beginning "If the copies differ, each checkout's scan sees the other file's inode" is deleted. Above `hashing.inline_threshold` a plain `tm status` does not hash the file; it leaves it `possibly changed (unconfirmed)` (`needs_rehash.rs`). The wording was the reviewer's (O1).

The m6 entry (2026-12-20) keeps its "until B's next scan", followed by the separate copy's outcome; the confirmation pass did not count it as false (its A6), and it is not edited.

**Why.** The confirmation pass of reviews/2026-12-20-p8-prep.md found each clause false in a sentence the fix round edited; fix round 2, item 2, clause-level as the reviewer wrote it (owner ruling: the deletions are clause-level, not whole sentences).

## 2026-12-21 P8 (p8-prep) fix round 2 item 3 (M16): `tm audit --since` skips a file only when its row confirmed the latest version, and `tm file rename` keeps the row's confirmation time

**What.** The confirmation pass found two ways `tm audit --since` still skipped a file whose content changed after the audit it starts from, against 7.3 ("`tm audit --since` is the one check that trusts a confirmation, for the files it skips") and `--since`'s help. (a) `rehash_files` tested a snapshot, a fingerprint, and `confirmed_at` at or after that audit, never that the fingerprint is the latest version's: on a second index over the one record (a second host, or a second cache root, 3.4) a row confirmed after the audit against F@v1 stays so when the other index records F@v2, and with F@v1's bytes on this disk a full audit reports the mismatch under `E3401` while `--since` reported nothing. The skip now needs the row's fingerprint to equal the latest version's as read from the chain (`latest.fingerprint`, read just above), in place of any fingerprint; the snapshot and `confirmed_at` tests stay, and the doc comment states all three conditions. (b) `file_attrs::rename` moved the row with its snapshot and fingerprint but stamped `confirmed_at` with the rename's own time, which confirms nothing: a file whose row predates the last audit (an audit that skipped it), edited and then renamed before any scan, was skipped by the next `--since`. The moved row now keeps its own `confirmed_at` (a row without one, which `stat_cache::put` never writes, is not carried over, so the next scan hashes the file); 7.3's "a rename moves a row" stands, and the function's doc comment says the row moves with its confirmation time. The M16 entry (2026-12-20) loses its sentence saying the row's fingerprint is not compared with the latest version's. No stored format changes. Tests, each to fail with its half of the fix reverted: `audit_since_on_a_second_index_rehashes_a_file_whose_row_holds_an_earlier_versions_fingerprint` (a), and `audit_since_rehashes_a_file_edited_and_renamed_after_an_audit_that_skipped_it` (b), which sleeps 1.1 s between its first two audits because `at` has whole seconds (11.2) and the rows must be older than the second. No existing test's expectation changes.

**Why.** The confirmation pass of reviews/2026-12-20-p8-prep.md, M16 (blocks: a wrong code fix under the owner's rule); fix round 2, item 3, both halves with both tests (owner ruling). Half (b)'s cause is code the first round did not change; it is here because it breaks the same rule.

**Unverified in the sandbox.** Both tests link DuckDB; neither has run, with or without its half reverted.

## 2026-12-21 P8 (p8-prep) fix round 2 item 4: the guide audit table names fix round 2's commits

**What.** Docs only. In `docs/design/guide-audit-2026-12.md`, the `docs/user/getting-started.md:334` row's Commit cell adds 3081291 (item 2a, the re-sort clause deleted), and the `crates/tm-cli/src/main.rs:551` row's adds a38fe1e (item 3, M16). No verdict, count, or other row changes: both rows were already graded false and fixed.

**Why.** Fix round 2, item 4, as the reviewer wrote it.

## 2026-12-21 P8 (p8-prep) fix round 2 item 5 (owner): the R2 entry says `counts.open_flags` now counts `expected-missing`

**What.** Docs only. The R2 entry (2026-12-20) gains one line: `audit.completed`'s `counts.open_flags` now counts `expected-missing`, so audits recorded before this branch count differently; a change of a stored value's meaning, not of a stored format. The owner's wording said "audit reports written before this branch"; the count is carried by the `audit.completed` event (`audit.rs`, `counts`), not by `audit.json`, whose `open.flags` listed `expected-missing` before and after, so the line names the event.

**Why.** Owner's item 5 in fix round 2, after the confirmation pass of reviews/2026-12-20-p8-prep.md noted (Boundaries) that the R2 entry did not say so.

## 2026-12-21 P8 (p8-prep) `E2001`: a CLI test asserts both of `Record::create`'s refusals through `tm init --record`

**What.** CI's error-code job failed once on f2f410d with `E2001` never produced, and passed on a re-run. `E2001` is raised only in `Record::create` (`tm-record/src/layout.rs`: a root holding `record.json`, or a root that is not empty), which an owner reaches only through `tm init --record` (`project_init::init`); `append.rs:397` is the assertion line of the unit test `append_links_seals_and_fences`, inside `#[cfg(test)]`, not a raise site. That test was the one producer, and it produces and asserts `E2001` on every run, at its start. The one failure came from the log, not the producer (likely; the CI log was not read): `tm_formats::Error::new` appends `writeln!(f, "{code}")`, two writes (the code, then the newline), so a code another test thread writes between them joins the line (`E2101E2001`), which the diff does not read as `E2001`, and `E2001` had one line per run to lose; the same write pattern under eight threads in the sandbox tore about 7% of lines. New test `init_record_on_a_directory_holding_a_record_or_not_empty_is_e2001_and_writes_nothing` (owner ruling: a gate A code is produced by a test that asserts it, deterministically): both refusals through the CLI, each `E2001` with exit 1 and its own message, the directory's entries and bytes unchanged, and no project file, binding, or index written. The exemption list of the Error codes row is unchanged; `append_links_seals_and_fences` is unchanged. The torn line can still drop any code a run writes rarely; making each append one write is not done here.

**Why.** The owner's task after the failed error-code job, with the ruling above.

## 2026-12-22 P8 (p8-prep) error log: `Error::new` appends each code and its newline in one write (owner ruling)

**What.** `tm_formats::Error::new` appended to `$TM_ERROR_LOG` with `writeln!(f, "{code}")`, which std issues as two writes, the code and then the newline. A code another thread or process appended between the two joined the line, so the log held, for example, `E2101E2001` and then an empty line, and the error-code diff, which reads whole lines, read neither code. Reproduced in the sandbox twice: a standalone program with eight threads appending through the same `writeln!` to one file joined about 7% of 16,000 lines over three runs (`E2101E2001`, `E1002E2001` among them); and the new unit test below, run five times with `writeln!` restored, failed all five, with 219 to 888 of its 4,000 appends on lines that were not one code (`E1002E1003E1001`, empty lines). This is the likely cause of the one CI run with `E2001` unproduced (the 2026-12-21 `E2001` entry). Now `append_to_log` writes `format!("{code}\n")` with one `write_all` to the file opened for appending, so each code and its newline are one write; on a local filesystem appends do not interleave within one write. New test `concurrent_appends_to_the_error_log_keep_one_code_per_line` (eight threads, 500 appends each, every line one catalog code, 4,000 lines): 20 of 20 runs pass with the fix. It catches a two-write append with high probability, not on every run.

**Why.** The owner's ruling after the 2026-12-21 `E2001` entry: the log's lines are one code each, so a code a run produces once cannot be lost to a joined line.

## 2026-12-22 P8 (p8-prep) error-code diff: a log line that is not exactly one code fails the diff (owner ruling)

**What.** The design's Error codes row first: the ignored diff also fails when a line of the log is not exactly one code (`^E[0-9]{4}$`), and its message lists those lines. `error_codes.rs` collects every such line with its line number and fails on any before it reads the codes; it no longer trims lines or skips empty ones, since the one-write append (the entry above) writes neither. The predicate `is_one_code` is shared with the exemption-list parser, whose check it replaces with the same condition. `crates/tm-cli/README.md` and the test's module doc list the new failure. The catalog's one warning code, `W4302` (gate C), does not match the pattern; nothing constructs it today, and a gate that does will have to widen the pattern or keep warnings out of the log. Not run in the sandbox: `error_codes.rs` links DuckDB; its line check was run on its own, copied from the file, against whole, joined, empty, padded, and short lines.

**Why.** The owner's ruling: a joined line fails the diff instead of hiding the codes in it.

## 2026-12-22 full review row 4: a project ID not of item 73's form is refused with E2010 before it names a file

**What.** `tm-core`'s `is_project_id` accepts exactly item 73's form, `p-` and 16 lowercase hex digits (what `tm init` draws). `ProjectFile::read` and `Binding::read` refuse anything else with `E2010`, in the project file, as the ID asked for, and inside a binding; `tm init --attach` refuses a record whose `record.json` names another form, before writing anything. Before this, the only check was "non-empty", and the ID is joined into `<config>/projects/<id>.json` and `<cache root>/<id>/`: an absolute or `..` ID in a committed `.toulmin/project.json` pointed the binding at a file inside the repository, so a merged branch carrying that file, a binding and a forged `record.json` redirected every command to the forged record, which the threat table's row for an edited `.toulmin/project.json` says is prevented. `tm-record` does not check the form: its conformance records use a shorter ID, and the ID never names a path there.

**Why.** Full review of b64633c, row 4 (High). E2010 already covers a project file or binding "not of item 73's shape"; the shape now includes the ID's form. Rejected: validating only in `Dirs::binding_path` and `index_dir`, which return paths and cannot refuse.

## 2026-12-22 full review row 5: the cache root is the user's own 0700 directory, and every command that opens the index refuses one that is not with E2003

**What.** `tm_fsfacts::probes::private_directory` makes a cache root the user's own: created with mode 0700 when absent; when present it must be a directory owned by the user, or a symbolic link the user owns to one (a cache placed on another filesystem), and its group and other permission bits are cleared, which also tightens a `/tmp/toulmin-$UID` an older `tm` created with the umask's mode. Choosing the cache root (3.4's order) passes over a candidate that fails this; the last candidate, `/tmp/toulmin-$UID`, is still returned, and `Core::open` (every command that opens the index, `tm doctor` included) refuses it with `E2003`, saying to set `XDG_CACHE_HOME` to a directory of one's own. Before this the root was created with `create_dir_all` (the umask's mode, usually 0755) and an existing directory or link was used whoever owned it, so on a shared login node other users could read the index, the parsed tables and the scratch copies of kept bytes, or create `/tmp/toulmin-$UID` first and replace parse-cache files.

**Why.** Full review of b64633c, row 5 (High). The design's "Security and privacy" names "the owner's `0700` `/tmp/toulmin-$UID/`". `E2003` (filesystem unsuitable) is section 9's code for `project.init` and `doctor` only; raising it from every command's open is the deviation recorded here, chosen over a non-catalog I/O error so the refusal has a code and a `--json` object. Rejected: refusing every symbolic link, which would break a cache linked to a scratch filesystem; a user cannot create a link owned by someone else, so a link of the user's own is followed.

## 2026-12-23 full review row 2 (owner): parquet reads Snappy; `snap` joins the dependencies

**What.** Design item 1 first: `parquet` is listed as the cache writer and item 47's Parquet reader, with features `arrow`, `zstd` and `snap`. `Cargo.toml` adds `snap` to parquet's features; the lock gains one crate, `snap` 1.1.2 (pure Rust, BSD-3-Clause, no dependencies; its build script only generates lookup tables), added to deny.toml's `[bans]` allow list. Before this, parquet was built without the Snappy codec, so a table written by pandas, pyarrow, DuckDB or Spark (all Snappy by default) was refused with E3102 "cannot read the Parquet table", and `tm status` labelled such a file `content_changed` for good. Gzip, Brotli and LZ4 stay off, and a file in one of those is still refused with E3102.

**Why.** Full review of b64633c, row 2 (High); the owner chose enabling the codec over a clearer refusal (2026-12-23). Rejected: every codec; Gzip, Brotli and LZ4 Parquet files are uncommon for these tables, and each codec is one more dependency to choose.

## 2026-12-23 full review row 13: an expression holds at most 512 tokens and nests at most 64 levels (E6006), in Rust and in the Python reference

**What.** `tm_formats::expr::parse` refuses an expression of more than `MAX_TOKENS` = 512 tokens (checked after the tokens, before the parse) and nesting deeper than `MAX_NESTING` = 64 levels (parentheses, unary minus, `not`, and function-call arguments each count a level), both with `E6006` at the expression's pointer. `reference/checker/exprs.py` makes the same two refusals at the same points (reverted once under the `reference/` no-edit rule, then restored by the owner's ruling below, checker-diffs D24). Four cases under `conformance/formats/expr/` pin them: 64 nested parentheses (accepted), 65 nested parentheses, 65 unary minus signs, and 513 tokens (all E6006). Before this, the parser recursed once per nesting level with no limit, and a long chain such as `x or x or …`, parsed in a loop, built a tree that type checking, rendering and dropping walked recursively; 100,000 `-` or `(` overflowed the stack and aborted `tm`, and a stored steps file is validated again on every read. 11.18.1 stated no limit when this was written; the owner then ruled the limits into 11.18.1 (the entry "2026-12-23 full review: owner rulings on the open rows" below), so this is no longer a deviation.

**Why.** Full review of b64633c, row 13 (Medium). The token limit bounds the tree's depth, and so every recursion over it, for any input; the nesting limit bounds the parser's own recursion, which is several frames per level. The numbers were chosen to keep both sides inside the Python interpreter's default recursion limit and a 2 MiB test thread in a debug build, and leave room for about 128 comparisons joined by `or`. Rejected: a depth count carried through every parser function, which would allow longer flat chains at the cost of a much larger change on both sides; the 11.18.1 text, first left for the owner, now states both limits.

## 2026-12-23 full review: this branch's `reference/` edits are reverted (owner ruling)

**What.** The owner ruled that the `reference/` no-edit rule holds for the full review's fixes: every `reference/` change on `full-review-fixes` is reverted, and with it every conformance case that a CI Python check would fail without that change. Reverted: `reference/checker/ops.py` (row 8: a `group` `by` column named `member_count` or `member_keys_hash`), `reference/checker/exprs.py` (row 13: the 512-token and 64-level limits; row 49: a non-ASCII digit), `reference/checker/assertion.py` (row 68: a non-string `kind` or `op` as `E6004`), `reference/checker/tables.py` (rows 73, 85, 86, 87: strict CSV quoting, a fixed order for an absent spec member, a bounded `dec` exponent, `"spec": true`), `reference/formats/action_file.py` (row 65: `"note": null`; row 67: a trailing newline in a ref or ID) and `reference/formats/test_formats.py` (row 107: the listing test). Removed cases: `conformance/formats/steps/invalid/group_by_member_count.json`, `conformance/formats/assertions/schema/kind_not_a_string.json` and `op_not_a_string.json`, `conformance/formats/action_file/review_note_null.json` and `review_ref_trailing_newline.json`. Kept: the Rust half of row 13 and its four `conformance/formats/expr/` cases, and `expr/err_superscript_digit.json`; no CI Python step reads `conformance/formats/expr/`, and Rust passes all five. The rows stay open for a separate ruling each.

**Why.** The edits were made without a ruling: the session took the owner's "continue with the rest of the fixes" to cover the review rows whose fix named the Python side, and did not check the rule first. Each change remains a proposal in reviews/2026-12-22-full-review.md.

Superseded the same day: the owner ruled each row (the entry "2026-12-23 full review: owner rulings on the open rows" below), and every change here except row 73's is restored.

## 2026-12-23 full review row 33: deny.toml sets the `unmaintained` scope, and CI pins cargo-deny-action by commit

**What.** `deny.toml`'s `[advisories]` sets `unmaintained = "workspace"`: an unmaintained crate fails the check only when a workspace crate depends on it directly. `.github/workflows/ci.yml` pins `EmbarkStudios/cargo-deny-action` to commit `bb119f768ea239e765aeaef5769558d4f21213aa` (tag v2.1.5, cargo-deny 0.22.2) instead of the moving `v2` tag. Run here with cargo-deny 0.21.0, the check no longer reports RUSTSEC-2026-0374 (basic-toml, through askama) or RUSTSEC-2026-0543 (chrono, through arrow); bans, licenses and sources pass.

**Why.** Full review of b64633c, row 33: the gate's result depended on the installed cargo-deny, not on the repository. 0.22 changed the default scope to `workspace` (the 2026-11-23 RUSTSEC-2026-0595 entry), so CI passed and 0.21 failed on the same tree; the scope is now written down, and the action no longer moves under it. Rejected: ignoring the two advisories by ID, which would also silence them if a workspace crate came to depend on either directly.

## 2026-12-23 full review row 80: `files.list`'s text search is a case-insensitive substring match, not SQL `LIKE`

**What.** 11.17 says "`files.list` text search is `LIKE` over `title`, `description`, and `path`". `tm-core`'s `read::files::list` filters in Rust: the search text and the three fields, joined, are lowercased (Unicode) and the text must occur in them as a substring, so `%` and `_` match only themselves and non-ASCII letters match across case, where SQLite's `LIKE` treats `%` and `_` as wildcards and folds ASCII case only. The field's rustdoc said `LIKE`; it now says what the code does. The code is unchanged. The owner then ruled the design text changed (2026-12-23): 11.17 and `docs/spec/formats.md` now say "a case-insensitive substring match … (both sides lowercased per Unicode; `%` and `_` are ordinary characters)", so the code and the design agree.

**Why.** Full review of b64633c, row 80 (the doc). Recorded because the behaviour departs from 11.17's wording; whether the design text or the code should change is the owner's call. A literal substring is what someone searching for a title fragment expects, and needs no escaping of `%` or `_` in the CLI's `--text`.


## 2026-12-23 RUSTSEC-2026-0716: ammonia 4.2.5 to 4.2.7 (owner)

**What.** `Cargo.toml` pins `ammonia = "=4.2.7"`; Cargo.lock changes ammonia's version and nothing else (no crate added or removed, so deny.toml's ban list is unchanged). `cargo deny --locked check` passes again: advisories, bans, licenses and sources.

**Why.** RUSTSEC-2026-0716 (published 2026-12-22): ammonia up to 4.2.6 lets a `javascript:` URL through when the `math` and `set` tags and `set`'s `href` are allowed; 4.2.7 fixes it. Toulmin's sanitizer (`view::sanitizer`, ammonia's default list without `img`) allows neither tag, so it was not exposed, but the advisory failed the deny gate on every branch. The owner chose upgrading over an ignore entry (2026-12-23). Rejected: ignoring the advisory by ID, which would keep shipping an affected version.

## 2026-12-23 full review row 65: a review item's `"note": null` is E8103, in the Python reference as in Rust

**What.** 11.15 shows a `claim.review` item's `note` as an optional string and does not say whether `null` is allowed. `tm-formats` refused `"note": null` with `E8103` at `/items/<i>/note`; `reference/formats/action_file.py` read it as absent. The reference now refuses it too, and `conformance/formats/action_file/review_note_null.json` pins the refusal for both. The static view omits `note` when it is empty, so no file the view writes has a `null` note.

**Why.** Full review of b64633c, row 65: the two implementations split on an input no case reached. Refusing matches the item rule ("an item that is not a well-formed instance of its op is `E8103`") read strictly, the shape every other optional member of 11.15 follows (absent, or of its type), and both sides' own message, "`note` is a string". Rejected: accepting `null` as absent in Rust, which the `claim.reviewed` event's "`note` is a string or `null`" could suggest; that rule is the event body's, which `tm apply` writes, not the action file's.

## 2026-12-23 full review: owner rulings on the open rows (design first; ruling-specified exceptions to the `reference/` no-edit rule)

**What.** The owner ruled the full review's open rows on 2026-12-23. The design changed first, and both spec copies with it where they copy the section:

- 11.18.1 (row 37): whitespace between tokens is a space, tab, CR or LF; any other character the grammar does not derive outside a string or backtick name, a form feed or a non-ASCII digit included, is `E6006`. `tm-formats`' lexer no longer takes a form feed as whitespace (`is_ascii_whitespace` did); the Python reference already did not. Case: `conformance/formats/expr/err_form_feed.json`.
- 11.18.1 (row 13): an expression of more than 512 tokens or nested deeper than 64 levels is `E6006`, the token count checked before the parse. `reference/checker/exprs.py`'s two refusals are restored.
- 11.8 (row 48): at the top level of a steps document the checks run as required members (`steps`, `tables`, `from`, `ops`), then the first undefined member in 11.1's order, then the values. `tm-formats` already did this; `reference/checker/ops.py`'s `validate_shape` now does. Case: `conformance/formats/steps/invalid/top_level_undefined_before_bad_version.json` (E6002 at `/x`; the old Python gave `/steps`).
- 11.7 (row 88): the header's names are read in NFC, so a decomposed header matches a column named in NFC. `tm-files` already did this; `reference/checker/tables.py` now does. Case: `crates/tm-checker/tests/cases/header_decomposed_name` (the old Python gave `E3103`), counted in `big_int.rs`.
- 11.17 (row 80): the text search is a case-insensitive substring match, as the code does.

Ruling-specified exceptions to the `reference/` no-edit rule, restored from the commits the revert above undid, each with its case where it had one: row 8 (`ops.py`, a `group` by `member_count`; `steps/invalid/group_by_member_count.json`), row 49 (`exprs.py`, ASCII digits only), row 65 (`action_file.py`, `"note": null`; `action_file/review_note_null.json`), row 67 (`action_file.py`, `fullmatch`; `action_file/review_ref_trailing_newline.json`), row 68 (`assertion.py`, a non-string `kind` or `op` is E6004; `assertions/schema/kind_not_a_string.json`, `op_not_a_string.json`), rows 85, 86 and 87 (`tables.py`: absent spec members in 11.7's order and unknown ones in canonical order, a bounded `dec` exponent, `"spec": true` refused) and row 107 (`test_formats.py`'s listing test). The checker rows are entries D23 to D33 in `docs/decisions/checker-diffs.md`.

Not restored here: row 73 (`csv.reader(strict=True)`, so `"1"5` is E3102). The refusal was seen with DuckDB 1.2.0, not the bundled 2.0.0; the DuckDB 2.0.0 Python wheel stops with an illegal instruction in the sandbox, so the owner's condition (confirm with the bundled engine first) was not met that day. Restored on 2026-12-24 (the entry "2026-12-24 full review row 73" below).

**Why.** The owner's rulings of 2026-12-23 on the decision list (options A for rows 13, 37, 48, 80 and 88; "as recommended" for the reference rows, which made row 73 wait for the DuckDB 2.0 check). Rows 24, 27 and 15 are separate entries.


## 2026-12-23 full review row 24: a report page reads every claim, so a span citing another report's claim shows its verdict (owner)

**What.** 11.20 first: `reports/T<n>.html` reads `reports.spans` and `claims.list` unfiltered, where it read `claims.list` filtered to the report. `view::pages::report` passes the default filter. A span in one report that cites a claim added with another report now links to that claim's page and shows its evidence and assertion outcomes and flags; before, it showed "no verdict" and no link, though its drift state was right. The page's `tm-data` entry for `claims.list` is the unfiltered list, the same JSON `tm claim list --json` gives, so the G9 parity test still applies.

**Why.** Full review of b64633c, row 24; the owner chose this option (2026-12-23). Rejected: a `refs` filter on `claims.list` with a `--ref` flag on the CLI, which keeps pages compact but adds a query parameter and a flag; a link without a verdict, which leaves 11.20's "beside each span, that claim's evidence outcome…" unmet for those spans; and refusing cross-report citation, which changes what a span may cite. Cost: every report page embeds the whole claim list, small at gate A sizes.

## 2026-12-23 full review row 27: every report is scanned before a command records anything, and an error after a commit names what was recorded (owner)

**What.** `claim add`, `claim supersede`, `claim update-text`, `claim retract`, `report add` and `status` rescan every registered report after their commit, and a report that did not read (a byte that is not UTF-8, say) failed the command with exit 1 though its events were on the chain; a retry recorded a second claim. Each now calls `report_check::preflight` first, which scans every registered report (and, for `report add`, the new one) without writing: `claim add`, `supersede` and `update-text` at the start of the locked section, before the check runs or anything is kept; the others just before the commit. A report that does not read refuses the command with nothing recorded. Whatever still fails after a commit (the rescan in a race, flags, the stat cache, releasing the lock, and in `tm-cli` the reasons shown with a verdict) goes through `Error::after_commit`, whose message names what was recorded ("C5 was recorded (event …); then: …; do not run the command again"); a catalog error keeps its code and field, an I/O error its path. Exit codes and the JSON shapes are unchanged.

**Why.** Full review of b64633c, row 27; the owner chose this option (2026-12-23), keeping "a refused command wrote nothing" true, which is what a retry assumes. Rejected: turning post-commit failures into warnings with exit 0 and a `warnings` field, which changes the output contract of every writing command; a message-only change, which still has scripts retry. Cost: those commands read every report twice, and a broken report blocks them until it is fixed, as `tm report check` would show.

## 2026-12-23 full review row 15: CI runs the static view's review script in headless Chromium (owner)

**What.** Item 6 first: CI gains the job `static-view-actions`. It builds `tm` (debug), installs Playwright 1.65.2 for Python with Chromium, and runs `scripts/ci/static-view-actions.py target/debug/tm`, which makes a project from `fixtures/` (de.tsv registered, report.md added, one qualitative claim), exports the view, opens the claim's page in headless Chromium, ticks "confirm" and types a note, saves what the download button offers, checks it is exactly the 11.15 action file for that tick (chain head, export time and revision from the page's `tm-review` block), applies it with `tm apply` answered `y`, and checks the claim's review is on the chain with that note. The Rust tests of `view::actions` stay; they check the shape the script writes.

**Why.** Full review of b64633c, row 15: no test ran `actions.js`, so breaking it would break every exported `actions.json` with CI green. The owner chose a Chromium job over jsdom under Node (a simulated DOM), pinning the script's hash (which only forces a human to look) and leaving it (2026-12-23). It is a job of its own so the test job stays fast. Checked in the sandbox: the browser half, against a page made of the real form markup, `tm-review` block and `actions.js` under the same Playwright version, writes the expected file, which `reference/formats/action_file.py` reads; the whole script needs a built `tm`, which cannot link here, so its first full run is in CI.

## 2026-12-24 full review row 73: the bundled DuckDB refuses a field with text after its closing quote, so the Python reference reads CSV strictly (owner's condition met)

**What.** `reference/checker/tables.py`'s `read_table` runs `csv.reader` with `strict=True`; a `csv.Error` is `E3102` naming the line, so `"1"5` is an error, not the text `15`. A ruling-specified exception to the `reference/` no-edit rule (D29 in `docs/decisions/checker-diffs.md`). Case: `crates/tm-checker/tests/cases/quote_then_text`, run in Rust by `big_int.rs` and in Python by CI's checker loop.

**Why.** The owner's ruling of 2026-12-23 made the change conditional on the bundled 2.0.0 engine refusing the cell, to be confirmed with the DuckDB 2.0.0 Python wheel on the host. The wheel stops with an illegal instruction on the host too, so the confirmation came from the engine the checker ships instead: the cell run through `tm-checker`'s `refcheck` example (the bundled DuckDB, `read_csv_source`'s options) gives `E3102`, while the Python reference before the change gave `15`. The wheel is a stand-in for that engine, so the condition is met more directly than the ruling's command would have met it; the owner can reverse this if the route matters.

## 2026-12-24 reader items: the full review's "host DuckDB" questions settled against the bundled engine

**What.** The review's "Possible issues" section (reviews/2026-12-22-full-review.md) held five reader behaviours it could only guess at without the bundled DuckDB, which the sandbox can now run. Each was reproduced, and `tm-files` changes as follows.
- A header name the spec does not use that repeats, collides in letter case, or is empty (an R export's row-name column) was a `Binder Error` from `read_csv`'s `columns` map, an `Error::Engine` fault that stopped `tm status`. `read_csv_source` now names the fields `c0`, `c1`, … by position and `text_cells` selects each spec column by its header position, so only the spec's names matter. A spec column the header repeats read at its first position, which is what the Python reference did (`header.index`); since the ruling of 2026-12-25 (D34 in docs/decisions/checker-diffs.md) both sides refuse it with `E3103`.
- `DuckDB` globs every path it reads, a literal file of that name notwithstanding: `a?b.csv` read `axb.csv` as well and failed on the duplicate key. `glob_literal` escapes `*`, `?` and `[` as one-character bracket classes, the one escape its glob has (`]`, `{` and `\` are literal and stay).
- A gzip-compressed table failed on the raw header pass with "the header is not UTF-8", and a plain file under a `.gz` name was an `IO Error` fault, since `read_csv` decompresses by extension. Item 47 reads a file's bytes as the table and says nothing of compression, so a `.gz` or `.bgz` name is now `E3102` naming the path ("a compressed file is not read as a table; register the decompressed file"), before any read, and `read_csv` runs with `compression='none'` so the two passes read the same bytes. Reading compressed tables would be a feature, not a fix, and is not added.
- A `.gz` whose bytes are not gzip made `Candidate::of_file` fail with `Error::Io`, so one such file stopped registration or a scan. Item 45 gives a compressed candidate the fingerprint of its decompressed bytes for the third equivalence; a file with no decompressed bytes has none to compare, so `of_file` now records `decompressed: None` for it and the scan goes on with the bytes' fingerprint.
- A Parquet column the writer dictionary-encoded (pandas' categoricals) was `E3102` "Parquet column type Dictionary(Int32, Utf8) is not read". Item 47 reads Parquet columns through their Arrow types, and a dictionary is an encoding of its values' type, so `parquet_cells` casts it to that type first.
Beside these, `header_names` read the whole file to take its first line (a Low row); it reads to the first newline.

**Why.** Each reproduced with the bundled engine on 2026-12-24 (tm-files tests `header_oddities_glob_characters_and_compressed_names` and `a_dictionary_encoded_parquet_column_reads_as_its_values` pin them). Rejected: letting `DuckDB` name the columns and catching the binder error as `E3102`, which would still refuse a file the spec reads fine; passing the path through a `glob` function call, which `read_csv` does not take; reading compressed tables, a feature.

## 2026-12-24 release workflow: a read-only token outside the publish job, actions pinned by commit, licence notices shipped

**What.** `release.yml` had `permissions: contents: write` at the workflow level and left the token in every checkout; `softprops/action-gh-release@v2` was a mutable tag in the job that holds that token; nothing shipped the licence texts the binaries' dependencies require (BSD-3-Clause, MPL-2.0 among them). The workflow permission is `contents: read`, the publish job alone has `contents: write`, the build jobs check out with `persist-credentials: false`, and every action in `release.yml` and `ci.yml` is pinned to a commit with its version in a comment. A `notices` job runs `cargo about generate` over `about.toml` (the accepted licences, from `cargo deny list` on 2026-12-24: 0BSD, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, BSL-1.0, MIT, MPL-2.0, Unicode-3.0, Unlicense, Zlib) and `about.hbs` into `THIRD_PARTY_LICENSES.html`, attached to the release beside the binaries. Item 7 names them.

**Why.** The full review of 2026-12-22 ("Possible issues", Medium, 70 to 75). Not run here: `cargo install cargo-about` fails in the sandbox because the `untrusted` crate ships `mk/llvm-snapshot.gpg.key`, which the sandbox's secret-file mask refuses to unpack, so the notices job's first run is in CI (the workflow runs on a version tag or by hand); the owner can run `cargo about generate --locked --fail about.hbs` on the host first.

## 2026-12-24 reads under the lock: a writing command reads the state it decided on again after taking the lock

**What.** `claim.retract`, `claim.supersede`, `claim.update_text`, `claim.check` and `file.keep` read the claim's or version's row before the lock (to refuse early without taking it) and recorded under the lock on that read. `Locked::new` brings the index to the head, so another command's commit in between was in the index but never looked at: a retract and a supersede of one claim both succeeded, two keeps of one version both copied, a text update or re-check recorded against a revision that had moved. Each command now reads the row again under the lock (`claim_row_under_lock`, `open_claim_under_lock`, `revision_moved` in `ops/mod.rs`; `keep` re-reads through `version_by_handle` and runs `keep_transition` on the fresh row): a state that became final is `E6202` as it would have been before the lock, a keep already recorded is `E3201`, and a current revision that moved is `E6202` with a message that nothing was recorded and the command should be run again. `claim.check` re-reads the revision only; the design's `claim.check` row sets no state precondition, so a re-check of a retracted claim stays as it was. A review of the change (2026-12-24) found the same window in `claim.review` (the review named a revision read before the lock: `E6202` when it moved), `apply` (the plan is made, then the owner confirms, then the lock: each item's revision is read again under the lock and `E8101` as at planning), and `file.removable`, `file.restore` and `file.rename` (the transition ran on the identity read before the lock, so two marks both recorded and a rename could take a path registered in between: the identity, and the target path, are read again under the lock). `keep` runs the budget rule again under the lock over the kept bytes as they are; the size question is asked once, before it. The E6202 catalog text is now "claim retracted, superseded, or revised since the command read it"; the `claim.check` and `claim.review` rows of section 9 list it.

**Why.** The full review of 2026-12-22 ("Possible issues", Medium: reads before the lock, 70; `keep` on a pre-lock row, 65), reproduced in `tests/scenarios/two_writers.rs` with a second `Core` whose index catches up only on open and lock, as another process's does. Rejected: taking the lock first in each command, which would hold it through the span scan, the keep planning and the check (seconds on a large table) and lose the early refusals; a new error code for the moved revision, which would need a section 9 row and an `errors.md` line for a case the command only asks to be run again.

## 2026-12-24 three Medium items of the full review: chain order for "latest", a Checker engine closed to files, a size question naming every version

**What.**
- The index's "latest" verdict, review, revision, retraction and audit were ordered by the events' wall-clock `at` (`ORDER BY at, rowid`), so a clock set back, or two hosts' clocks apart, could make an older event the current one, and `claims.show`'s `current` was the last revision by `at` rather than the one the claims row names. Every such query orders by `rowid`, which the fold assigns in chain order (a rebuild replays the chain in order too), and `current` is the revision `claims.current_revision` names (`read/claims.rs`, `read/flags.rs`, `read/audit.rs`, `audit.rs`).
- The Checker's DuckDB connection could read files and URLs. `CheckEngine::open` now runs `SET enable_external_access = false` after reading the engine facts once (`duckdb_extensions()` lists the extension directory, which the closed engine cannot read; the facts are cached and `facts()` returns them). Probed against the bundled 2.0.0: a `read_csv` or `read_parquet` outside the engine's temp directory is "file system operations are disabled by configuration"; the temp directory stays readable, so spills under `memory_limit` still work (a 64 MiB sort over two million rows spilled and finished). `tm-files` keeps its open engine, since it reads the table files. Test `engine_access.rs`.
- A claim citing several versions above `keep.warn_mib` asked about the first and, on `y`, kept every one. `plan_cited_keeps` collects every version above the threshold; `KeepPlan::NeedsConfirmation` and the two `Outcome::NeedsConfirmation`s carry `versions: Vec<(VersionHandle, u64)>`; the CLI's question and the `E3204` message name them all, with a `--fingerprint-only` way on for each. CLI test `a_size_confirmation_names_every_version_above_the_threshold`. One order changes with it: the plan now walks every cited version before asking, so a budget overflow (`E3202`) over the whole set is refused before the question where it used to come after the `y`; the answer could not have changed it.

**Why.** The full review of 2026-12-22, "Possible issues" (Medium, 65 to 75). Rejected: `SET disabled_filesystems = 'LocalFileSystem'` for the Checker, which also blocks the temp directory, so a check larger than memory would fail instead of spilling; a new `at`-independent column, since `rowid` already is the fold order.

## 2026-12-24 four Medium items of the full review: a corrupt index only is recreated, kept objects stream into a scratch file that is removed, the doctor runs without its index, the export computes the flags once

**What.**
- `index::open` treated any error from `PRAGMA integrity_check` as corruption and deleted the database, with the stat cache and the spans in it. Only SQLite's `DatabaseCorrupt` and `NotADatabase` results (and an `integrity_check` that answers other than `ok`) recreate it; a busy, locked or unreadable database is the error it was.
- `bytes_file` read a kept object whole into memory and wrote it to `scratch/<fp>-<name>`, which nothing removed, and which two processes inflating one object would share. It streams the object (`Record::open_object` is a reader) into `scratch/<fp>-<pid>-<name>` and returns a `BytesPath` that derefs to the path and removes the file when dropped (a path on disk is returned as it is and never removed). `version_file`, `parse_pinned_table`, the page counter and `tm table spec` use it unchanged.
- `tm doctor` opened the Core, so an index directory that could not be created or opened printed the open's error instead of the report that probes that directory. `Core::open_for_doctor` falls back to an in-memory index (default settings) when `index::open` fails, and the CLI's doctor uses it; nothing else does.
- The export called `claims_show` per claim page, and `claims_show` computes every flag (`flags::compute`, a pass over the whole index) each time: quadratic in the project. `claims_show_with_flags` takes flags the caller computed; `claims_show` computes and delegates; the export computes them once and passes them to every claim page. The page's block is the same JSON.

**Why.** The full review of 2026-12-22, "Possible issues" (Medium, 55 to 75). Rejected: a per-Core flag cache invalidated on commit, more state for the same saving; keeping the scratch files for a later read, since the parse cache already holds the parsed table and the object store the bytes.

## 2026-12-24 record and fsfacts items of the full review: a newer record header opens, a takeover's epoch passes the displaced holder's, a FIFO is not opened, twin names are named

**What.**
- `RecordHeader::from_json` required exactly five members, so a `record.json` of a higher format with one more member was "not a record header" (`E2103`), where 11.3 says a higher format opens read-only. Format 1 keeps the exact five; a higher format needs the five present and may carry others, as `HEAD` already does.
- A holder killed after writing its lock file but before its lock-time `HEAD` write leaves `HEAD.epoch` below its own; the taker's epoch was `HEAD.epoch + 1`, the displaced holder's again, so a batch the displaced writer still produced would have passed the fence. The taker's epoch is above `HEAD`'s and the displaced holder's (the stale lock file is read before the holder is written). `lock_tests::a_takeover_epoch_passes_the_displaced_holders_epoch`.
- On a kernel without `statx`, `Snapshot::take` opened the path to stat through the descriptor, and `hash_file` opens every path: a FIFO at a registered path blocked `tm status` until a writer came. Both stat first and open only a regular file; `hash_file` refuses anything else (`Error::Io`, `InvalidInput`, "not a regular file").
- Two files in a registered directory whose names are one name in NFC and NFD became one manifest entry twice, which `file.version_added` refuses as a bare `E1002` on every scan. `Manifest::build` refuses first, with `E3003` naming both files and "rename one of them". `E3003`'s catalog text is "non-UTF-8 path", so this is a reuse: both are a path the manifest cannot carry as written, but a code of its own (an `E3008`, "entry names collide under normalization") would read better; the catalog (11.12) changes only by the owner's ruling, so the reuse stands until then (open question for the owner, 2026-12-24).

**Why.** The full review of 2026-12-22, "Possible issues" (Medium, 55 to 75). Not changed, with the reason: the torn-tail truncation (55) truncates to `HEAD.offset`, which is the committed boundary by 11.21, so a batch-boundary check would re-derive the same number; the stale-lock rename race (65) is the design's one-winner rename (3.1), and `two_waiters_split_rename_and_create` covers it; the O_EXCL probe on NFSv2 (70) and the Lustre clock skew (60) are environment checks `tm doctor` cannot run from one process, left as the design's Risks row says; the index rebuild renaming over a database another process holds open (55) leaves that process on the old inode until its next command, which re-opens and syncs, so it reads a consistent older index, never a torn one.

## 2026-12-24 review of 3c54afd: the doctor's unopenable index is a refusal, every export page shares one flag computation, a bad kept object is reported at its path

**What.** `Core::open_for_doctor` swallowed the index open error, so the doctor's report said the index location was fine while every other command failed on it: the Core now carries `index_open_error`, the report prints it, and it is the report's `E2003` refusal (exit 1). The report and file pages still computed every flag per `claims.list` call: `claims_list_with_flags` and `claims_list_json_with_flags` take the export's one computation, and the export computes it before the report loop. `bytes_file` named the scratch file for a read error on the kept object; reads are attributed to the object's path, writes to the scratch file. `apply::commit` refuses an item whose target is not a ref with `E8103` instead of skipping it. `keep` reads the file's identity again under the lock too, and the budget call's dead `return` is gone.

**Why.** A review of 3c54afd on 2026-12-24 (five findings, all taken).

## 2026-12-25 Low and Nit items of the full review, small crates and CI: one bandwidth cap per run, a bounded audit walk, pinned and hash-checked CI tools, a release gated on CI

**What.**
- `hashing.bandwidth_mib` is now the cap for the whole run: every thread of `hash_files` counts against one clock (`tm-fsfacts/src/hash.rs`, `Throttle`). It was applied per thread, so `threads` × the cap was the real rate. The design (11.19, item 27) says "MiB/s" with no "per thread"; the plain reading is the total. Each worker now keeps one read buffer, and a read interrupted by a signal is retried.
- `tm audit` walks at most one segment past the last segment file present, and a `HEAD.segment` beyond that is one `head_field_mismatch` finding (`tm-record/src/verify.rs`); every `head.segment + 1` saturates. A HEAD naming segment 2^64-1 made the walk push billions of "segment is missing" findings and the `+ 1` overflow in a debug build.
- A `main/lock` that is a dangling symbolic link is an I/O error, where the lock loop spun on it (the exclusive create failed, the read found nothing, and that branch neither slept nor counted against the wait).
- A new object shard's parent (`objects/`) is fsynced after the rename; a batch's header and event lines go to the segment in one write (the comment said so already).
- Integer forms in bodies and schemas stop at 2^53-1 (11.1), so an in-memory body above it fails at its pointer with the body's code instead of later at serialization with E1001. The E1001 message shows at most forty characters of a number token. `def_of` has a test that every `EventType` has its own definition (the fallback is unreachable). The 512-level nesting cap has tests at 512 and 513; stating it in the design and matching it in the Python reference (which stops near 1000, on `RecursionError`) needs a ruling. Found by the test: a debug build's parser overflows a 2 MiB thread stack before the cap (the test runs on an 8 MiB thread, the size `tm` gives its worker in `tm-cli/src/main.rs`); a release build's frames are smaller, and nothing measured the margin. A lower cap, or a parser that does not recurse, is for the owner.
- `tm-duckdb`: Arrow registrations are released after the `CREATE TABLE` copy; the call timer sleeps on a channel and wakes when the query returns (it polled every 10 ms, which every short query paid); results are read through `stream_arrow`, which reports a fetch error instead of panicking.
- The glob matcher of `manifest.ignore` is memoized on (token, position): a pattern of many `*` was exponential.
- Probes: a stat error on the rename probe's source is no longer "renamed away" (only NotFound is); `is_writable` is true only when the probe file was also removed; `random_hex` reads `/dev/urandom` before falling back to a time seed.
- `tm-core/src/project.rs` writes `project.json` and the binding through a fresh exclusive temporary name and removes it on error; the fixed `project.json.tmp` followed a planted symbolic link.
- CI: every `cargo install` is pinned (`CARGO_*_VERSION` in `ci.yml`); `cargo audit` also reads `crates/tm-checker/fuzz/Cargo.lock`, and `scripts/ci/check-fuzz-pins.py` holds the fuzz crate's pins equal to the root's; pip installs use `--require-hashes` with `scripts/ci/requirements-{zig,playwright}.txt`; the musl toolchain step is `scripts/ci/musl-cross.sh`, shared by both workflows; `release.yml` runs `ci.yml` (`workflow_call`) and `publish` needs it, so a tag on a commit CI never passed publishes nothing. The fuzz job does not run in the gate (`github.workflow == 'ci'`), since a release dry run is not the weekly fuzz run. `check-owner-cap.sh` no longer reads a grep error or a `cargo tree` failure as "OK".
- Tests: the fsfacts timing tests wait for the filesystem clock to move instead of sleeping 30 ms; `Snapshot::from_json` has a negative case per member; `tm-index` uses `tempfile`.
- Docs: the tm-cli README's "depends on no library crate", the tm-formats README's claim that `build.rs` writes `docs/errors.md`, getting-started's missing `git init`, `between` in `docs/user/claims.md` (for `value` and `count` only), the hostname directory in `locate.rs`'s doc (the spec and design text at `record.md` 3.4 and design 3.4 omit it too; that is a text change for the owner), `rename_visible`'s `None`.

**Why.** The full review of 2026-12-22, "Possible issues" (Low and Nit). Rejected: dropping the kept index tables on a schema change (the spec says they are never dropped; see the tm-core batch); a `clamp` in `tm-index` (the `u64` conversion saturates at `i64::MAX`, which is now stated; every bound value is far below it). Not changed, with the reason: far-future mtimes print five-digit years (`time.rs`), which `parse_rfc3339_seconds` then refuses; how to represent them is a spec question (11.2 `at` form); `lopdf` loading the whole PDF (`load_metadata` would trust the root `/Count` where `get_pages` walks the tree; a size cap or a streaming reader is a design choice); the zstd 0.13 and 0.14 pair (tm-record and parquet; a bump is a dependency change for the owner); askama's `config` feature (the templates' directory is item 79's).


## 2026-12-25 Low and Nit items of the full review, tm-files, tm-checker, tm-core and tm-cli: a header line capped, tables loaded once, a quiet closed pipe, an export that cleans up after itself

**What.**
- `tm-files`: a header line is read up to 1 MiB and a longer one (a binary, a one-line file) is `E3102` instead of being read whole; a draft parse spec's own `scale` is validated with the draft (`E3105` for `"4"`, `-1`, `2.5`, `39`) where `complete_spec` overwrote it with 0 before validation; the parse cache writes through a fresh exclusive temporary name and removes it on error; a BMP is recognized by its header (the two letters, the reserved zero bytes, a known DIB header size; `SNIFF_BYTES` is 18), since "BM" alone begins many a text file.
- `tm-checker`: an `observed.position` that is not `null` or an integer of at least 1 is `E5001`; `as_u64()` read it as absent and the rank quietly failed. The reference compares it; `docs/decisions/checker-diffs.md` D35 is open for a ruling.
- `tm-core`: a report is resolved by handle first, then by path (a report whose path is itself `T2` could be found by the handle's text); `Locked::commit` writes the lock's queued events with the first batch only (`batch::commit` and `preview_ids` take `include_queued`); `file panels` reads the first 18 bytes of the located version (`version_prefix`) instead of the whole file, and returns the resolved handle, which the CLI prints; `parse_pinned` and the status scan's hand-edit parse hash the file again after the parse and do not cache a table whose file changed between the hash and the parse (`E3203` for the pinned read); `report check` lists spans in handle order (`T2` before `T10`); a refused `tm init` removes the directories it created (`first_missing_ancestor`), and `tm init --attach` checks the binding before writing the project file; `claim add` validates every `cells` citation of one version against one table load, and a check's `Cited` holds its table once (`OnceCell`) for every citation and the Checker's run.
- Static view: Enter in the note field no longer submits the form (a GET that reloaded the page with the note in its URL; `scripts/ci/static-view-actions.py` presses Enter and checks the URL); "Clear every tick" asks first when there is something to clear; the note has no `maxlength` (nothing else limits it); `.missing` is `#595959` (7:1 on white, 5:1 on the row tints; it was 2.6:1 on the emphasized tint); the report and file pages show a flag's reason and next command beside the chip, not only in `title`; a render error names its page; the audit report's JSON is read and hashed once per export; a failed export removes what it wrote (the directory itself when the export created it), so the next `tm view` into it is not `E8001`; the chain head is read again after the last page and, when it moved, the pages are removed and written again (three attempts, then `Error::Render`: a catalog code for "the chain moved during the export" is for the owner).
- Index and directories: a relative `XDG_CACHE_HOME`, `XDG_CONFIG_HOME` or `TMPDIR` is ignored, as the base directory specification says (`project::absolute_dir`); an index file whose head row carries another schema version (or none this binary can read) has its rebuildable tables dropped before the schema statements run, so a changed table shape no longer fails `CREATE INDEX IF NOT EXISTS`, and the kept tables (`stat_cache`, `spans`) are carried into the rebuilt file by the columns the two shapes share. Two processes of different binaries on one index during an upgrade can still trip each other (the drop is outside the main lock), as the old failure did.
- `tm-cli`: standard output is written through `print_line`; a closed pipe (`tm ... | head`) is not reported and the command's own exit code stands, where `println!` panicked (exit 1 in a dev build, an abort in release); `--checksums` with `--defer-hash` is a usage fault (exit 2, clap's `conflicts_with`), where the list was silently ignored; `tm apply` on an empty plan says `"confirmed": null`; the doctor's glibc line reads "none (static musl binary)" on a musl build (which no longer runs `getconf`, whose answer would be the host's) and "unknown (getconf GNU_LIBC_VERSION failed)" otherwise (`Report.build`); the lock-wait test beats until `tm` says it is waiting, read from its standard error, instead of a fixed eight beats; the `index-rebuild` example removes its temporary directory.

**Why.** The full review of 2026-12-22, "Possible issues" (Low and Nit). Rejected: a Core-side refusal of `--checksums` with `--defer-hash` (it would need a catalog code; the CLI is the only caller, and design item 83's usage-fault list is the owner's to extend); dropping the kept index tables on a schema change (the spec says they are never dropped; they are carried by shared columns instead, and a row the new shape cannot take is lost rather than failing the rebuild forever). Not changed, with the reason: `--json` on an error without a catalog code prints nothing to standard output (the 11.12 object requires `code`; a shape for I/O, index and engine errors is a design change); `mean` through DuckDB's `avg` (design 11.18.2 says "`mean` in DuckDB"); the clap `ValueEnum` mirrors of tm-core enums (the thin CLI's own argument types; tm-core takes no clap dependency); `plan_cited_keeps` hashes a cited version once more in `claim add` (the keep plan does not share the check's `Cited` map; one hash per version); `lopdf` loading the whole PDF; the askama `config` feature (item 79 places the templates).


## 2026-12-25 review of 605bb96: the release downloads its own artifacts only, a lock another waiter just created is not a dangling link

**What.** With `ci.yml` running inside the release run, the publish job's `download-artifact` (no `name`, no `pattern`) would have merged ci.yml's `musl`, `glibc217` and smoke artifacts into `dist/` and attached a bare `tm` of unknown flavour to the release: it now takes `dist-*` only. `read_lock_raw`'s new check returned the dangling-link error for any name that existed after a NotFound read, which under contention is a regular lock another waiter created between the two calls; only a symbolic link is the error, and anything else is read again. Also from the review: `write_small` removes its temporary file only when it created it; a new `objects/` directory is fsynced along with the shard; the dangling-link test sits above the takeover test's doc comment, which it had displaced. The capped audit walk classifies a deleted tail of two or more segments differently (the first missing segment is `segment_line_removed` and the HEAD's reach is one `head_field_mismatch`, where the last segment was the `segment_line_removed` before); no conformance case covers that, and the new reading names the first segment the audit cannot find.

**Why.** A review of 605bb96 on 2026-12-25 (two findings taken as regressions, four nits taken, two left: `is_writable` leaving its probe file when the remove fails, which nothing can then remove; the timer test's 3 ms budget, thirty times a thread's spawn and join).

## 2026-12-25 review of 74d1f6c: a relative record path is removed too, a failed export lists its files first, carried index rows are skipped one at a time

**What.** `first_missing_ancestor` walked a relative `--record` path down to the empty path (the current directory), so the cleanup of a refused `tm init --record records` removed nothing; the path is made absolute first and the walk stops at an empty ancestor, and the test covers a relative path. `write_page` and `bring_audit_report` list a file before writing it, so a write that fails halfway leaves nothing for the next `tm view` to refuse (`E8001`). `carry_kept_tables` uses `INSERT OR IGNORE` and passes other errors up: one row the new shape refused undid the whole table's copy under the plain `INSERT`, and `let _` hid a busy or full disk. The re-hash after a parse treats a file gone or unreadable as changed (`E3203`, or no cached table for the status scan) instead of failing the command with an I/O error. The export's "moved" check also compares the index's folded head before and after the pages, since the pages read the index, which can lag the chain by a batch another writer appended and has not folded; the pages are one consistent index state labelled with the chain head. The header cap is checked after the line break is removed (a header of exactly 1 MiB passed the reader and failed the check). D35 names `0`, `-1` and `true` as well.

**Why.** A review of 74d1f6c on 2026-12-25 (one regression, four nits taken). Not changed: an empty `audit/` directory that existed before a failed export is removed with the files the export put in it (`check_dir` accepts a directory with or without it).


## 2026-12-25 rulings on the open reference items: UTF-8 first in 11.1, a header naming a column twice refused, a parse spec checked in listing order, a parser that does not recurse

**What.** The owner ruled on the items of the Low and Nit work that touched `reference/` or the design, as recommended in the report of 2026-12-25 (the risk weighed: every reference edit made to match Rust by the hand that wrote Rust turns the differential into a self-check).
- 11.1 says invalid UTF-8 is reported before any other fault (the bytes are decoded before they are parsed). Both implementations did this already; the code (`E1003`) was the same either way and only the message differed, so no code changed on either side.
- 11.7 says a header that has a spec column more than once is `E3103` at `/columns/<i>/name` (D34). `tm-formats`' `check_header` refuses it, so every `tm-files` parse does; the Python `tables.py` does the same. The alternative, writing "the first occurrence is read" and changing nothing, was rejected: a claim could validate against the wrong column silently.
- 11.7 says a parse spec is checked member by member in its listing order: presence, unknown members, then values; a column's members in the order `name`, `type`, `missing`, `scale`; `key`'s form, then its names against the columns; then `nan`, `inf`, `encoding` (D30 extended). `scale` is a known member of every column: required of a `dec` column, found absent at the presence step; present on another type, the violation reported at its own turn after `missing`, not an unknown member. The Python side reordered (it checked `encoding`, `nan` and `inf` before the columns); the Rust side changed for `scale`, which `schema::keys` had treated as an unknown member of a non-`dec` column and so reported before the column's `type`. Cases `conformance/formats/parse_spec/two_faults_columns_before_encoding.json`, `unknown_type_before_scale.json`, `key_form_before_names.json`, `header_duplicate_column.json`.
- 11.8's rule that a `tables` entry with no spec is `E6002` at `/tables/<name>` (D14, 2026-11-20) was applied only in `refcheck.py`, so `validate.py` raised a `KeyError` on such a case; the check moved to `ops.validate_against_specs`. Case `conformance/formats/steps/invalid/tables_entry_without_spec.json`.
- `validate.py` validates the `conformance/formats/parse_spec/` cases too (the spec, the `header` form, and the fingerprint of a valid spec), and the CI `python-crosscheck` job runs them: 22 cases that only the Rust harness had run are now cross-checked.
- D35 (an `observed.position` that is not an integer of at least 1) is closed with no reference change: no product path carries such a value; the Rust `E5001` stays as input validation of the eval entry point.
- The canonical JSON parser keeps its open containers on an explicit stack instead of recursing, so the 512-level cap, and not the thread's stack, bounds the depth that is read (a debug build overflowed the 2 MiB test thread before the cap). The cap is a Rust implementation limit still; it is not in 11.1 and the Python reference does not copy it (it stops near 1000 levels on `RecursionError`, with the same `E1003`). Making the reference match a Rust limit was rejected as the pattern the owner asked to avoid; a depth bound becomes a format rule only if the owner puts a number in 11.1.
- A checker case, `header_names_column_twice` (header `id,n,n`), written in `write_cases.py`; a snapshot for it under `crates/tm-checker/tests/snapshots/`.

**Why.** The owner asked whether each proposed `reference/` edit was a real need or a quick fix that belonged on the Rust side, and ruled as recommended: two needed no code (UTF-8 wording, D35), one was Rust's to fix first (the parser's stack), three followed a design sentence (D34, the check order, D14's `validate.py` gap).

**Process.** The Python changes were written from the spec sentences by an agent that was forbidden to read `crates/`; the reading it took on `scale` differed from Rust's and was settled in the design text (above), and its cases were then run by both harnesses. A reviewer that saw both sides found one of my cases unable to tell the orders apart (`key_form_before_names`, fixed: a name the columns lack before the repeat) and five latent differences not reached by any case, recorded as D36 to D40 in docs/decisions/checker-diffs.md for a ruling.

**Checked.** `cargo clippy --workspace --all-targets -D warnings`, `scripts/ci/spec-drift.sh`, `scripts/ci/check-owner-cap.sh`, `cargo deny check`; the workspace suites (401 passed, 0 failed, 3 ignored; `error_codes` with `--ignored`), among them `tm-formats` (the conformance runner over every `conformance/formats/` directory with the five new cases), `tm-files` (`header_oddities_glob_characters_and_compressed_names` now pins `E3103` for `id,n,n`) and `tm-checker` (the snapshot suite with the new snapshot); `reference/formats/test_formats.py` (6); `validate.py --check`: steps 45 of 45, assertions 37 of 37, parse specs 26 of 26; `refcheck.py --check`: 170 directories, 0 failed; `write_cases.py` regenerates byte-identically (137 cases, 28 eval expectations); `scripts/differential.sh 200 7`: no difference in any field; `scripts/ci/static-view-actions.py`.

## 2026-12-26 record safety after the naive-agent probe campaign: a HEAD.offset off a batch boundary is refused and not truncated, a lock moved aside fails its own commit, an empty batch header is not a header

**What.** The first round of the probe campaign (`reviews/2026-12-26-naive-probe-round-1.md`) reproduced two ways a locked command destroyed committed history, and found smaller gaps in the verifier and the lock. `tm-record` changes:
- `truncate_torn_tail` reads the plain open segment and requires the bytes up to `HEAD.offset` to frame exactly before it truncates; otherwise `E2103 head_offset_mismatch` at lock time, the segment untouched. Reproduced before the change: `HEAD.offset` five bytes into committed batch 3; `tm audit` reported `head_offset_mismatch`, `tm status` truncated batch 3 and appended batch 4 after the stump, and every later command failed `E2103 … not a batch header`. 3.1 says a `HEAD.offset` not at a batch boundary is corruption that nothing truncates; the 2026-12-24 "not changed" note (mine, not a ruling) that the check "would re-derive the same number" assumed `HEAD.offset` is right.
- `finish_lock` refuses a `HEAD.segment` past the segments present plus one (`E2103 head_field_mismatch`) before anything is written; the append's `resume_seal` walk over `1..HEAD.segment` ran under the lock with a live heartbeat for a `HEAD.segment` of 2^53-1, so no other writer could take over.
- 3.1's "the inode created with `O_EXCL` is the lock" is now checked: `finish_lock` checks `main/lock` is still its own inode after the lock-time HEAD write (a second breaker's rename can move a fresh lock aside between its creation and its holder write), and the append's step 3 checks it (`Lock::still_held`) beside the epoch re-read. A holder whose file was moved aside and replaced by a same-epoch copy now fails `E2102` instead of committing.
- The breaker removes, instead of renaming over `lock.stale`, a lock that names no holder when `lock.stale` already records one (a taker that died between its rename and its holder write), so the displaced holder is still recorded and its epoch passed.
- `BatchHeader::parse` refuses `n` 0 (11.3: a batch holds `n` events; the writer never writes an empty one); the verifier reported such a line as clean. A `len` short for its `n` stays the verifier's `segment_line_removed`, as the audit scenarios expect.
- The verifier reports `HEAD.epoch` below the last batch's epoch, a segment file beyond `HEAD.segment + 1`, and a kept object that cannot be opened or read, each as a finding (`head_field_mismatch`, `head_field_mismatch`, `kept_byte_changed` "cannot be read"); the last ended the audit with an I/O error.
- `write_small_json` (`record.json`, `HEAD.tmp`) creates its file exclusively and refuses a symbolic link at the path (`E2103`), as `project.rs` and `parse_cache.rs` already did.
- `verify` is split: `head_findings` holds the checks of HEAD against the walk.
- After the review of the change: the boundary check is a streaming walk of the header lines (one small read per batch, the payloads skipped), and runs on every lock, not only when a torn tail exists, so a segment cut to exactly a `HEAD.offset` inside a batch is refused too; the lock-time HEAD write and the batch write use `HEAD.tmp.<epoch>` so a deposed writer that wakes late and the live one never share a temporary, and the lock removes every `HEAD.tmp*` when taken; 11.21 step 3 states the inode check.

**Why.** Each is 3.1 or 11.3 as written; none changes the design. The boundary check costs one read of the open segment, only when a torn tail exists.

**Rejected.** A cheaper boundary check of the byte before `HEAD.offset` alone (`\n`): a cut inside a payload line's end would pass it. Treating a read error on a kept object as the audit's error: the audit is a report, and one object's state is one finding.

**Not changed, for the owner.** A `HEAD` rolled back to an earlier batch boundary makes committed batches a torn tail that the next lock (the audit's own included) truncates and records; the writer never leaves more than one frame beyond `HEAD.offset`, so a rule "never truncate more than one complete valid chain-continuing frame" would catch it, but 3.1 has no such rule. The racy-mtime rule (item 29) compares the current mtime with this scan's marker; racy-git's rule is that the stored snapshot is suspect when its mtime is at or after the marker of the scan that stored it. The probe's reading of item 29 is the latter; a same-granule same-size edit is never re-hashed on a coarse filesystem under the former. Waits on the reading.

**Checked.** See the round-1 report's status; `cargo clippy --workspace --all-targets -D warnings` and `cargo test -p tm-record` with six new tests (`a_head_offset_inside_a_batch_is_refused_at_lock_time`, `a_head_segment_beyond_the_files_is_refused_at_lock_time`, `a_lock_moved_aside_fails_its_own_commit`, `an_empty_lock_beside_a_recorded_stale_holder_keeps_the_record`, `a_head_epoch_below_the_last_batch_is_a_finding`, `a_stray_segment_beyond_head_plus_one_is_a_finding`, `an_unreadable_kept_object_is_a_finding_not_an_error`, `a_header_of_no_events_is_not_a_header`, `a_segment_ending_inside_a_batch_at_head_offset_is_refused`, `head_temporaries_are_removed_at_lock_time`).

## 2026-12-26 security findings of the probe campaign: a registered path is checked against the repository at every read, the lock file is opened without following a link or blocking, the action file is capped and its listing complete, the span scanner and the number parsers are bounded

**What.** The informed security hunt of the probe campaign (`reviews/2026-12-26-naive-probe-round-1.md`, "Security") reproduced sixteen findings; these change:
- `Project::abs_inside` resolves a registered path and refuses one that leaves the repository (`E3001`); a path that cannot be resolved is returned as is, for the read to report. Every read of a registered file's bytes (the status scan, `file hash`, keep, the claim checks, the report rescans, the audit) goes through it; `pinned_bytes` uses the option form and falls back to the kept copy, so a check over a kept version still runs when the working copy was swapped for a link. The boundary was checked at registration only, so a registered file swapped for a link to `/etc/hostname` was hashed, kept into the record and served by `tm file rows`. A link inside a registered directory to a file elsewhere stays as item 28 says (recorded with the directory's manifest); the owner may want to revisit that.
- `read_regular` opens `main/lock` (and `lock.stale`, read the same way at a takeover) with `O_NOFOLLOW | O_NONBLOCK` through `rustix::fs::OFlags`, requires a regular file, and reads at most 64 KiB: a FIFO at the name hung every writer, `tm lock status` and `tm lock break`; a link to `HEAD` was read as a holder. (The first version hard-coded the x86 flag values; the review found `O_NOFOLLOW` differs on arm64, which CI builds, and `rustix` was a dependency already.)
- `tm init --attach` refuses a record inside the repository (`E2002`, as `--record` did) and both `init` and `attach` refuse a repository or record path that is not UTF-8 (`E3003`) before writing, where the binding wrote the path lossily and left a half-initialized project; `attach` writes the binding before the project file so a refused binding write leaves nothing.
- The action file: `exported_at` is a time `YYYY-MM-DDTHH:MM:SSZ` (`E8103`; a crafted one carried terminal control sequences that erased the item listing the owner confirms); at most 1000 items (`E8103` at `/items`) and 4000 characters of `note` (`E8103` at the note); the file at most 8 MiB before parsing. 11.15 gives no caps; these are implementation limits a review round fits in (a 70 MB note became one 73 MB event and 20 000 items one batch, and every replay paid for them). Each item's line now shows the outcome and the first line of its note, and every line and the prompt pass through `apply::printable`, which escapes control characters and the bidi and line-separator characters that reorder or break a line: the listing is the safeguard 11.15 relies on. The file is read through a bounded reader (8 MiB plus one byte), not sized by `metadata` first.
- The export's `audit/` entry must be a directory itself (a link named `audit` was followed), and the audit's two files, and the export's copies of them, are written through `write_fresh` (exclusive create, a link refused), so a dangling link planted at a report's name is not written through.
- The report span scanner finds the next `]` and `}` once per line and, when a `[` fails at a close, resumes after that close (every `[` before it would find the same close and fail the same way), so the attributes are parsed once per `]`; it searched from every `[`, so a line of N unclosed brackets cost N²/2 (40 000 took 27 s on every `tm status`), and N `[` before one `]{...}` parsed the attributes N times.
- `parse_int_text` and `parse_dec_text` refuse more than `MAX_DIGITS` (6,400) digits on the text before the big-integer parse, which is super-linear (300 000 digits took 47 s); 11.6's largest value has 6,145 digits.
- `tm lock status` names a lock file that holds no holder instead of printing `held by :0 since  (heartbeat , epoch 0)`.
- The sealing temporary is created exclusively too (`create_fresh`).

**Why.** Each is a hole an agent with write access to the working tree, or a crafted file, could use against the owner's process; none changes a documented behaviour except the listing (more complete) and the caps.

**Rejected.** Refusing a symbolic link at a registered path outright (the resolved target inside the repository is read as before: a link to a sibling file is the owner's layout choice); escaping control characters in every CLI print (only the apply listing guards a commit; the rest is for a later pass, recorded in the round report).

**Not changed, for the owner.** Nested blockquotes in a sentence or span make `tm view`'s Markdown step quadratic (10 000 `>` took 65 s); a cap on block nesting or on sentence length at record time is a design choice. A symbolic link inside a registered directory is hashed as item 28 says (finding 15).

**Checked.** The round-2 chain: clippy, spec-drift, the suites of every changed crate, the conformance cases `conformance/formats/action_file/{exported_at_not_a_time,items_over_the_cap,note_over_the_cap}.json`, the unit tests `a_line_of_unclosed_brackets_scans_in_linear_time` and `digits_past_the_cap_are_refused_on_the_text`.

## 2026-12-26 bloat and performance after the probe campaign: the flags once per export, one query per current verdict, a shared read transaction helper, the sanitizer built once, dead items removed

**What.** The bloat and performance audit of the probe campaign (`reviews/2026-12-26-naive-probe-round-1.md`, "Bloat and performance") ranked ten items by gain per line; these change:
- `tm view` computes the flags once (`flags::compute`) and hands them to the index page and the flags page as it already did to the report, claim and file pages; the two pages each ran the whole pass again.
- `current_verdict` is one query (`WHERE ref = ? AND revision = ? ORDER BY rowid DESC LIMIT 1`) instead of reading and parsing every verdict body of the ref (the key maps included) to keep the last one; `claims.list`, `claims.show` and the audit call it once per claim.
- `Core::read(|tx| …)` runs a closure in a read transaction and rolls it back; the fifteen five-line blocks of that shape use it (the multi-statement read blocks are left as they are).
- `drifts` looks a ref's current sentence and state up once per ref, not once per span citing it.
- The ammonia sanitizer `Builder` is built once (`LazyLock`) instead of per sanitized string; its allow lists are static.
- Removed, nothing in the workspace named them: `audit::html_path_under`, `read::claims::is_claim_added`, `Locality::suitable`, `Core::with_source`, `ops::split`, `Source::plain`, `stat_cache::all`.
- Also in this change, from the record and security hunts: `hash_file` opens with `O_NONBLOCK` and checks the open descriptor instead of a `stat` before the open (the window in which a FIFO replaced a regular file blocked the hash); `write_small` syncs the directory after its rename (the binding and the project file were durable as bytes but not as names); a `manifest.ignore` pattern is folded to NFC like the entry names it is matched against.

**Why.** Each removes repeated work or a dead item without changing an output; the view export and `claims.list` were quadratic in the number of claims through the flags and the verdict bodies.

**Rejected.** Collapsing the one-variant `Actor` enum: it is 4.4's actor model, the session and viewer variants arrive with gates B and D, and a struct now would be rewritten then. Replacing `tm-cli`'s mirror enums with `value_parser` functions: `value_enum` lists the accepted values in `--help` and in the error for a wrong value for free. Collapsing `Error::Record` and `Error::Claims` into `Error::Format`: the variant names the refusing library in the error's `Display`, and the change touches every `match` on `Error` in `tm-cli`. Sharing `preflight`'s reads with the `rescan` after the commit: `preflight` exists to read the reports before the commit and `rescan` to record them after it; sharing would record pre-commit reads. One idempotence check per folded event instead of the Core's and each library fold's own: 11.17's fold contract makes each library fold idempotent on its own, which the libraries' tests hold them to. The `Sync` payloads (`events` folded) and `ReadIn.journal_lines`/`receipts`: unread today, two integers, named by the design (3.4, section 9); kept. `files_bytes`: a design-table query not yet exposed, for the owner.

**Not changed, for the owner.** `**` in a `manifest.ignore` pattern: item 28 defines `*` as a run without `/` and says nothing of `**`, so `**/*.tmp` matches at one depth only, where a user trained by `.gitignore` expects any depth; defining `**` is a design choice.

**Checked.** `cargo clippy -p tm-core -p tm-fsfacts --lib -D warnings`; the full chain with the round-2 tests (see the round-2 report).

## 2026-12-26 apply path after the informed hunt: a target retracted or superseded since the export is outdated, the report is hashed under the lock, the byte cap follows the item caps, a non-regular action file is refused

**What.** The apply-path hunt of the probe campaign (`.dev/probe/out/apply-hunt.md` while it exists; summarized in `reviews/2026-12-26-naive-probe-round-2.md`) reproduced eight findings; these change:
- An item whose claim has a `claim.retracted` or `claim.superseded` event after the file's `chain_head` is `E8101` ("was retracted since the export"), at planning and again under the lock. 11.15 refuses "an item whose target changed since `chain_head`"; the reviewer ticked an open claim, and `current_revision`, which the check compared, does not move on a retraction or a supersession. A claim already closed at the export is still reviewable, as the direct command allows any state (a review is a line, not a state).
- The `claim.reviewed` events are built under the lock, in `tm apply` and in `tm claim review`, so the `report_fingerprint` recorded is the report's when the event is written (5.4 "at review time"); the plan's events serve the listing only. `Item` carries the outcome, the note and the report path for that.
- The action file's byte cap is derived from the item and note caps (`MAX_ITEMS × (MAX_NOTE_CHARS × 4 + 1024)`, about 16 MiB): the fixed 8 MiB refused a file of 1000 items with 4000-character CJK notes, which both other caps admit and the view writes.
- The action file is opened through `tm_fsfacts::hash::open_regular` (`O_NONBLOCK`, regular file required), the opener `hash_file` now uses: a FIFO at the path hung `tm apply`.
- The `E8101` text says "never had the revision … the item names" when the item's revision was never the ref's, instead of "was revised since the export".
- Section 9's `apply` row lists `E6201` (an item naming a ref the chain does not hold), which the code returned already, and names retraction and supersession as target changes.

**Why.** Each is 11.15 or 5.4 as written. The derived byte cap keeps a bound (the formats caps are the real limits) without contradicting them.

**Rejected.** Printing the claim's state on the plan line instead of refusing: the owner would confirm a review of a closed claim they did not see closed; refusing and asking for a fresh export is 11.15's rule. Making the note cap a byte cap: the view counts characters, and a character cap is what a reviewer can reason about.

**Not changed, for the owner.** `E8104` resolves `chain_head` through the index's `events` table, and every owner operation reads `claims.current_revision` from the index; item 80 and 5.3 say owner operations never trust the index. Resolving through the record (`Record::find_by_id`, a chain scan) is a cost and consistency decision across all owner operations, not apply's alone. Under `--json`, a non-catalog error (`Error::Io`, such as a registered report file that is missing) prints a line on stderr and nothing on stdout; 11.12's object needs a code, and the catalog has none for an I/O failure: a code to add, or a `code: null` object, is the owner's call. Duplicate items in one file, and a file applied twice, each record every item as a new review event; no design rule asks for idempotence.

**Checked.** The round-2 chain (see the round-2 report).

## 2026-12-26 steps table names and header quotes after the SQL and index hunt: names the engine folds together are refused, a quote inside a header field is the character

**What.** The informed hunt over SQL quoting and the index fold (`.dev/probe/out/sql-index-hunt.md` while it exists; `reviews/2026-12-26-naive-probe-round-2.md`) reproduced two defects in the Rust side:
- `tm-checker` refuses a `tables` object whose names differ only in ASCII case (`E6002` at `/tables/<second name>`) before any statement runs, and the join's "already registered" check compares names as the engine does. DuckDB folds ASCII case in identifiers, quoted or not, so `CREATE OR REPLACE TABLE "input.L"` replaced `"input.l"`; a later join read the wrong table (a recorded wrong verdict) or indexed the Rust-side table with the other table's row numbers (a panic).
- `tm-files`' header splitter treats a `"` inside an unquoted field as the character: `a"b` in a header entered quoted mode for the rest of the line, so no later column could be named in a spec, while DuckDB reads the data rows and the reference checker reads the header (`csv.reader`) literally.

**Why.** Both are the Rust side disagreeing with the engine it records SQL for and with the reference checker; the header fix converges the two implementations, the name refusal is stricter than the reference (D41) and closes a panic and a wrong-verdict path.

**Rejected.** Registering the engine tables by position (`t0`, `t1`) so that any names work: it changes the recorded SQL of every claim (`"input.<name>"` is what the SQL header comments and the spec's reproduction rule name) and the reference's SQL with it; a ruling, not a fix. Refusing the pair in the reference too: `reference/` changes only by ruling (D41 asks for one).

**Not changed, for the owner.** A delimiter equal to `"` or a line break (both parse spec checks accept one character); a backtick in a derived column name; a non-NFC column name in a steps file; zero spans reported after the index is lost until a scan (3.4); the full takeover wait after a writer dies on the same host (OQ2).

**Checked.** `cargo clippy -p tm-files -p tm-checker --all-targets -D warnings`; the test `tables_whose_names_differ_only_in_case_are_refused` and the header splitter's new case; the full chain (round-2 report).

## 2026-12-26 kept objects compared with their address at every read, and a keep repairs the object at its address (naive-agent probe campaign, round 3)

**What.** The claims-lifecycle hunt (`.dev/probe/out/r3-claims-hunt.md` while it exists; `reviews/2026-12-26-naive-probe-round-3.md`) replaced F1@v1's kept object with a valid zstd stream of an altered table and, with the file off disk and the parse cache wiped, `tm claim check` recorded `assertion: fails` on the chain and `tm file rows` and `claim evidence` served the altered rows as the pinned table; `tm file keep` of a second file with the same content over a truncated object reported `kept: true, compressed_size: 0` and left the store broken. These change:
- `Record::object_bytes` and `Record::inflate_object` decompress a kept object through SHA-256 and compare the result with the address; a mismatch, or a stream that does not decode, is `E2103` ("kept object … holds bytes hashing to …; `tm audit` reports it as kept_byte_changed"), and the Core's `read_bytes` and `bytes_file` (every check, table read, and scratch copy) go through them. `open_object` stays for the signature sniff of a prefix, which cannot see the whole.
- `Record::keep` over an address that already holds an object decodes and hashes that object; intact, it stays as before; otherwise the verified temporary just written is renamed over it.
- `copy_and_mark`'s `E3203` (the file changed between the plan and the copy) names the version.
- `keep_planned` measures each planned keep against `keep.budget_mib` again under the lock, over the bytes kept by then, as `tm file keep` already did; two adds planned under the budget could together pass it.
- An empty `--qualifiers` is recorded as no qualifiers, not `""`.
- 11.21 Objects (design, `docs/spec/record.md` and `docs/spec/formats.md`, which both mirror it) states the read-time comparison and the replacement.

**Why.** 7.3: a `claim.checked` "rests on the bytes", and the record's copy was trusted strictly less than the working tree's, which every check hashes (7.3). The object is decompressed in full for every such read, so hashing it as it streams costs nothing more, and the one place the store can be wrong (5.3 "disk or filesystem corruption": detect) is caught where a verdict would be written, not only at the next audit.

**Rejected.** `E3203` ("bytes unavailable") for the mismatch: the bytes are present and wrong, the record is corrupt, and the audit's finding for the same object is `E2103`; one code for one fact. Replacing the object at every duplicate keep: an intact object is the common case and would churn the store; one decode decides. Verifying at `open_object` too: a prefix read cannot compare the whole, and its one caller only sniffs a signature.

**Not changed, for the owner.** A whole-file citation of a kept version whose object is gone (and whose file is gone) is recorded `evidence: holds` with the assertion `not_checkable`, while a `cells` citation of the same version is refused `E3203` (owner ruling F2, 2026-12-16, as the user guide states it): a refusal for every citation type, or a `not_checkable` detail "kept object missing"? `tm audit` lists nothing for a kept object missing from the store (`verify_objects` walks what is in the store; the kept state is in the index, which the audit reads only under the lock): a `kept_object_missing` finding under the lock, exit 4? `tm claim check` prints no "file on disk differs" line (ruling m2 names add, supersede, and revise only). A registered report whose file is missing is invisible to `report check`, `report list`, `report spans` and `status`, `claim add` on it succeeds, and `claim review` fails with a bare I/O error (5.4 needs the report's fingerprint). `claim review` and `claim check` on a retracted or superseded claim are recorded (section 9 names no `E6202` for them). A verdict `error` raises no flag (5.6 has `assertion fails` only). `claim update-text` with unchanged text records a revision, which outdates pending review exports. A page beyond the page count or a panel not registered is recorded `fails` at add while an absent key is `E6003` (7.3 says this of keys only).

**Checked.** `cargo test -p tm-record` (the two object tests), the `kept_object_integrity` scenarios, clippy over tm-record, tm-core and tm-cli with tests; the round-3 chain (see the round-3 report).

## 2026-12-26 a HEAD contradicting the last batch is refused at lock time (naive-agent probe campaign, round 3)

**What.** The batch-assembly hunt (`.dev/probe/out/r3-batch-hunt.md` while it exists; `reviews/2026-12-26-naive-probe-round-3.md`) edited one `HEAD` field at a time (`seq` ±1, `batch` ±1, `last_id` to the previous event, `epoch` below the last batch's): `tm audit` reported `head_field_mismatch` (exit 4, the record still repairable by rewriting HEAD from the bytes), then any locked command, `tm status` included, wrote a batch on top of the wrong HEAD, and every later audit reported `fork_prev_mismatch` inside HEAD's range for good. The lock now walks to the last committed batch before `HEAD` (the open segment's frames up to `HEAD.offset`, as the boundary check already did, plus one read of the last payload; or, at offset 0, the previous segment's last frame) and refuses with `E2103 … head_field_mismatch`, in the verifier's words, when `HEAD.last_id`, `seq` or `batch` disagree with it or `HEAD.epoch` is below the batch's; before the first batch, a HEAD that is not `seq` 0, `batch` 0 and the genesis is refused the same way. The check runs before the lock-time HEAD write, so HEAD is left as found.

**Why.** 3.1: anything inside HEAD's range that fails verification is corruption, "reported as a fork rather than written over"; `check_continues` checked the new batch against HEAD but nothing checked HEAD against the chain, and 561eb79 had added the same lock-time refusal for `HEAD.offset` alone. The cost is one payload read per lock on the common path.

**Rejected.** Checking in `append_locked` instead: `tm status` and `tm audit` take the lock without appending and would still have raised HEAD's epoch over a contradiction; and the lock already walks the frames for the boundary. Repairing HEAD from the bytes automatically: 3.1 reserves repair for the owner after an audit.

**Not changed, for the owner.** A `HEAD.segment` one past the segments present with `offset` 0, the previous segment plain and unsealed, is accepted by the lock and the verifier: the writer opens the next segment and the previous one is never packed (a layout the writer does not produce; refuse it, or report it?). A torn tail has no plausibility bound: a HEAD replaced by an older copy (a backup restore) makes the next lock truncate every committed batch after it as a torn tail, recorded as one, and the audit is then clean; the writer never leaves more than one whole batch past HEAD, so two or more whole, linked frames there can only be a HEAD rollback: refuse (`E2103`), or at least name the count of whole batches about to go? `tm lock break` over an empty lock file waits the full takeover period and prints the holder as `:0`. A stale `lock.stale` beside a stale `lock` records the second displaced holder only. An event of an unknown type on the main chain is counted nowhere in the audit. The segment limit is reachable through the API alone.

**Checked.** `cargo test -p tm-record` (the two new lock tests and the suite); clippy; the round-3 chain (see the round-3 report).

## 2026-12-28 `table spec` hashes the file again after the parse, and checksum list names are folded to NFC (naive-agent probe campaign, round 3, the tm-files hunt)

**What.** The tm-files hunt (`.dev/probe/out/r3-files-hunt.md` while it exists; `reviews/2026-12-26-naive-probe-round-3.md`) rewrote a 1.5 M-row table 1.5 s into `tm table spec` on it: the command succeeded, measured the `dec` scales on the new bytes, and stored the new table in the parse cache under the latest version's fingerprint, so `tm file rows F6@v1` with the pinned bytes back served a value those bytes never held, until an audit of a cited version. `table_spec::set` located the bytes by hash, parsed the file on disk, and stored the result without hashing again; `parse_pinned` already had the guard. The guard is now one function, `ops::still_pinned` (`E3203` "<path> changed while it was being read; run the command again"), behind `parse_pinned` and, for the file on disk, `table_spec::set`; a scratch copy of a kept object needs none. `checksum::compare` folds a listed name to NFC (less a leading `./`) before it is matched against the entry names, which are NFC (item 28), so a list written by `md5sum *` beside files whose names the filesystem stores decomposed names them as the manifest does; the `ChecksumLine::name` documentation said the name was "relative to the checksum file's directory", which item 50 does not say (a single file is one entry under its own name, a directory's entries under their manifest paths), and now says what is compared. `tm status --refresh`'s help says that an input above the inline threshold is left unconfirmed unless `--hash` is given too (item 30's letter for an entry with no previous snapshot, which the hunt found by running `--refresh` alone over untouched files). The runbook row on the directory stat test names the two further changes the hunt reproduced as invisible to plain `tm status`: an entry added or removed in a subdirectory, and a change of `manifest.ignore`.

**Why.** Item 48: the cache is keyed by the version's fingerprint and the spec's, so what is stored under them must be those bytes' table; the hunt landed a write in the window on a real table. Item 28 makes entry names NFC; a list is compared with them, so the same fold applies (as `manifest.ignore` patterns were folded on 2026-12-26).

**Rejected.** Hashing before and after inside `complete_spec` (tm-files): the fingerprint the result is stored under is the Core's. Accepting a listed name under the file's repository path as well as its own name (the hunt's L1): item 50's rule is the entry names, and the message names the listed name; a rule for lists written away from their files is the owner's.

**Not changed, as ruled.** The directory stat test (the hunt's H1: an entry rewritten in place, added or removed in a subdirectory, or excluded by a `manifest.ignore` change is invisible to plain `tm status` and `--hash`; `--refresh` records it): p8-prep review M1, owner's choice (b), 2026-12-20, to be fixed before gate C; the runbook row is extended, the guides' sentence holds as written. `tm file hash --again` deciding no second equivalence, so a re-sorted kept table is `content changed` from it and `metadata only` from `tm status` (the hunt's M2): punch list item 13, 2026-12-19, "no code change in gate A".

**Not changed, for the owner.** `tm status --refresh` alone leaves every untouched file above the threshold `possibly changed (unconfirmed)` with 5.6's reason "Stat changed on …", the row's confirmation discarded, until `--hash` (item 30's letter; the help now says so): should `--refresh` imply `--hash` for what it un-confirms, or the reason read "not confirmed on this host"? One registered path that refuses (a link out of the repository, a mode-000 file, a FIFO, a non-UTF-8 entry in a registered directory) ends `tm status` before the commit, so the other inputs' hand edits stay unrecorded (the hunt's M3; section 9's `status` row has errors "None", the function's documentation lists them, and the row's own text has a read fault propagate): skip and report the bad path, as a missing one is? A `--defer-hash` registration is outside the scan: not counted, its deletion never reported. A path can be both a report and a registered input, and `tm file rename` onto a report's path is accepted. Item 44 admits control characters, so a path holding a newline registers and prints on two lines. `--types` splits a `COL:TYPE` at the last colon and `--missing` at the first, so a column named `a:b` can take no missing tokens, and item 83 makes a `--missing` whose column names no `--types` column a silent every-column token (a typo of `padj` reaches `E3102` naming a row and column that look right). A registered identity through a symbolic link is the target's path (item 44's identity is the spelling on disk; `relative()` resolves every link). Deleting `index.sqlite` is the only manual rebuild and it drops the stat cache (the designed rebuild carries it). A directory or an unwritable cache directory at a parse-cache path refuses `file rows` instead of being a miss. Cost: a 10,000-entry directory is a 2.5 MB `file.version_added` line and 62 s per new version, 100,000 entries 27.5 MB and a 33 s `tm file show`; `tm table spec` over 1.5 M rows is 51 s in the typed conversion, not in DuckDB.

**Checked.** `cargo test -p tm-files checksum`, `cargo test -p tm-core --test scenarios pinned_bytes_recheck`; clippy; the round-3 chain (see the round-3 report).

## 2026-12-30 round 4 of the naive-agent probe campaign: the audit rebuilds an index that disagrees with a verified chain, the lock hashes the last batch, the lock settings are checked as a pair, a refused init leaves nothing, the scanner's memory, the user guides

**What.** Six agents probed the areas rounds 1 to 3 had not reached (`reviews/2026-12-29-naive-probe-round-4.md`; their reports under `.dev/probe/out/r4-*.md` while the checkout exists). The changes, each with a test:

- `tm audit` on an index that places an event wrongly or has lost its row (`E2103` "not on the chain" from a lookup, `E6001` for a spec every cited table has) rebuilds the index under the lock it holds and runs its checks once more; a second failure is reported as the index's. Before, a one-row loss in the derived index ended every later audit with `E2103`, exit 4, no report, a message blaming a chain that verified clean, and the owner had to find and delete `index.sqlite` by hand. 3.4 makes the rebuild the remedy for an index that disagrees with the chain; the audit knows the chain verifies, since it verified it just before. `tm audit --out DIR` at a path that cannot hold `audit/` fails before the lock, the re-hash and the re-run. A verifier finding's text no longer repeats the code (`E2103: segment_byte_changed: E2103: …`).
- The lock hashes the last committed batch's payload against its header's `h`, since `last_committed` reads that payload for the HEAD check anyway, and refuses `E2103` when it differs; before, a byte changed inside the last batch (audit exit 4) was built on by the next writing command. Earlier batches stay the verifier's: one pass over the whole chain per lock is the audit's cost, not every command's (for the owner: whether the lock should verify the whole open segment).
- `tm settings set` checks `lock.heartbeat_seconds` and `lock.takeover_seconds` as a pair, whichever is being set: a takeover period under twice the heartbeat interval is `E7002` naming both. Each key alone was in 11.19's bounds, and `heartbeat 60` with `takeover 30` let a second writer take over a live holder after one late beat: the holder's 75 s `file register` died with `E2102`, a `lock.taken_over` was recorded, nothing registered.
- `tm init --record` writes the project file inside the step that is undone on failure, and removes the binding when that write fails; a record directory the init populated is emptied again. Before, a read-only repository root left the record and the binding behind and the next init was `E2001`. The `E2011` message says how to start over when the record is gone (remove `.toulmin/project.json`); the `E2006` of an attach to a moved record says the bound path holds no record now and names the binding to remove.
- `tm doctor` reports a lock file that does not read as `lock: unreadable (…)` (JSON `lock_holder.unreadable`) instead of ending without its report.
- The span scanner keeps no table per byte of a line: the next `]` and `}` are found by two cursors that only move forward, the same linear time; a 50 MB one-line report took `tm status` to 1.7 GiB. `tm claim add`'s line says "span(s) with its ref in the registered reports" (it counted every report's spans and said "in the report"). `tm table spec` hashes the file again after the parse (round 3's guard, now at this second site). An unreadable checksum list is `E3006`, as the catalog says, not a bare I/O error.
- The guides: which verbs print JSON without `--json` and which print text; `E3001` and `E3201` at registration; the panels command replaces the list; `.tab` and `.pq`; a wrong `--format` shows as `E3103`; `--types` as the columns the spec covers; `E6001`/`E6005` on previews; the 38-digit `E3102` sentence corrected; a report path that is not a file is `E3001`; an orphan span; the view's directory rule (`audit/` allowed) and the `audit --out` caveat; the audit's hash in the file name; `E3201` on a second keep; `lock break` with no holder, the takeover bound and the pair rule, the displaced writer's `E2102`; `--flags` as a read of the last scan with exact `--name`/`--subject`; `--` before a negative value; `claims.md` on `table describe` of a non-JSON file (`E1003`).
- Tests from the coverage matrix (the test-writing agent's report, `.dev/probe/out/r4-test-additions.md`): the 7.3 `fails` cells through the CLI (page beyond the count, panel not registered, absent key `E6003`); the clearing of `evidence moved` by a supersede and a retract, of `text drifted` by editing the span back, of `expected-missing` by the file's return, of both `points at a … claim` flags by editing the span; `E6001` for `table spec` on a `--defer-hash` file, `E6201` for check/review/update-text/supersede/apply on an unknown ref, `E6202` for `update-text` on a superseded claim, `E3201` for a rename onto a registered path, `E3006` for a missing list; exit 4 for a HEAD contradicting the chain; `status --flags` compared with the locked list; three `is_err()`-only assertions now assert their codes.

**Why.** Each item is a behaviour the design states (3.4's rebuild, 3.1's takeover rule, section 9's all-or-nothing init, the doctor row's "full report first", the catalog's `E3006`) or a robustness fault with a plain cause (the scanner's tables, the duplicated code). The probes are listed in the review with what each knew.

**Rejected.** Verifying the whole open segment at lock time (M3 of the audit hunt): cost per command; the last batch is free. Re-attaching a moved record automatically when the bound path holds no record (M2 of the setup hunt): a temporarily unmounted record directory would look the same; the message names the recovery instead. Bounding `--out` only after the audit ran: the work was wasted. Adding `main/` to the doctor's probed directories: the report's `dirs` list is the doctor row's; for the owner.

**Not changed, as ruled.** `E2004` for a project file that names another project than the binding or the record (OQ6, 2026-11); `tm file hash --again` and the directory stat test (rounds 3's entries); `tm status --flags` as a read query that takes no lock and reads nothing in (item 83).

**Not changed, for the owner.** The index-trust theme of rounds 2 and 3 with the audit hunt's evidence: `tm claim check` recorded `holds` over a forged `claim_revisions.assertion`, `tm claim update-text` wrote the forged assertion onto the chain as the new revision, a forged `current_revision` let `claim review` and `tm apply` record a stale revision, `claim review` hashed a forged `reports.path`, a forged `lock.takeover_seconds` row was honoured; a forged `files.path` to a byte-identical copy hides a hand edit from the audit and from `tm status`; the audit never compares the index with the chain and no verb rebuilds it (a `tm index rebuild`?). A deleted kept object is no audit finding and `tm file keep` refuses to keep it again (`E3201 already kept`): a `kept_object_missing` finding, and a re-keep? The checker against the reference (`.dev/probe/out/r4-checker-diff.md`): `mean` is DuckDB's compensated sum on one side and the plain in-order double sum on the other, differing at the 15th digit in 306 of 1,000 groups of about 495 rows (11.18.2 states both; one must go); `datetime` cells outside the i64-nanosecond window (1677 to 2262) are `E3102` while 11.6 allows years 0001 to 9999 (the Arrow unit in `typed_value.rs` and `parse.rs`; microseconds would reach the range at a microsecond's precision); `-0` cells are `E3102` in Rust and 0 in the reference (the `v` form supports Rust); the reference hangs on a `dec` cell `0e999999999` and crashes on a huge exponent, and refuses 41 zeros at scale 0 (`reference/` changes only by ruling); line terminators, extra fields and whitespace around quotes are spec-silent and split; the Rust `refcheck` example reads with `serde_json`, so the differential never sees `E1001`/`E1003`. A report whose file is missing, renamed, a directory or no longer UTF-8: `claim review` and `update-text` end with a bare I/O error, the rescan silently drops its spans and every `text drifted` with them, one stray byte in any report blocks every writing command (a flag or a code, and a verb to re-point a handle?). `claim add --report T1` accepts a ref whose only span is in T2, flags drift from T2 and `update-text` refuses for T1: what does a claim's `report` bind? `update-text` records the raw span text (padding, tabs, NFD). Two checkouts attached to one record alternate `file.version_added` events at every `tm status` when their files differ, and two on one host share one stat cache (6.2 and 2.2 say nothing about two working trees). `tm audit` exits 0 on `E3401`, verdict changes and absent files; `--since LAST` without a scan between re-hashes nothing; `E3402` is not in `audit.json`; a missing `HEAD` ends the audit with no report; `at` is never checked for order. Item 73's canonical-JSON rule is not enforced on read; `settings.show` says `default: null` for the two derived defaults; `checker.memory_limit_mib` has no upper bound and a huge value disables the engine without a code; `XDG_CACHE_HOME` inside the repository is accepted; `lock status` shows no staleness; init/attach I/O failures carry no code; `harness.env_vars` accepts names that are not identifiers. Catalog wording: `E3002` "missing title" for a missing description, `E6301` for an unregistered report, `E3203` and `E2103` on internal guards, `E6002` where `E6004` is used for the same message; section 9 rows missing codes their verbs raise (`settings.unset` `E7001`, `file.hash` `E3203`, `file.register` `E3201`, `claim.check` `E6001`/`E6004`, `project.init` and `status` `E3003`).

**Checked.** The round-4 chain (see the review's status section).

## 2026-12-31 the action-file limits leave the conformance suite: `conformance/formats/` holds what 11.15 states, the implementation limits are `tm-formats` unit tests

**What.** The three cases round 2 added, `conformance/formats/action_file/{exported_at_not_a_time,items_over_the_cap,note_over_the_cap}.json`, are removed. `the_limits_are_e8103_at_their_member_and_the_bounds_are_accepted` in `crates/tm-formats/src/action_file.rs` pins the same three refusals (`E8103` at `/exported_at`, `/items`, `/items/0/note`) and the two accepted bounds (1000 items, a 4000-character note, counted in characters). `tm-formats` is unchanged in behaviour.

**Why.** CI's "conformance suites" and "Python formats and checker cross-checks" jobs failed on `reference/formats/test_formats.py`, which runs every `action_file/` case against the Python reference, and the reference implements 11.15, which gives no caps and no form for `exported_at` (the round-2 entry "2026-12-26 security findings of the probe campaign" says as much: "11.15 gives no caps; these are implementation limits"). A case in `conformance/formats/` is the contract both implementations meet; the round-2 chain ran the Rust side only, and the cases went in without the Python step. The 2026-12-23 ruling removed every case a CI Python check would fail without a `reference/` edit; this follows it.

**Rejected.** Editing `reference/formats/action_file.py` to hold the limits (the `reference/` no-edit rule, and the limits are the implementation's, not 11.15's). Dropping the limits from Rust (the round-2 hazards stand: a 70 MB note became one event, 20 000 items one batch, and a control sequence in `exported_at` rewrote the terminal listing).

**For the owner.** If the limits or the `exported_at` form should be the format's, 11.15 gains the sentence and the reference the check by ruling, and the cases return. The `exported_at` form is the closer call: formats.md's opening already states that times are RFC 3339 strings in UTC, so a reference that accepts any non-empty string is short of the spec there.

**Checked.** Every step of the two failed CI jobs as CI runs them, in the sandbox on 2026-12-31: `python3 -I reference/formats/test_formats.py`, the identical-IDs diff between `TM_FORMATS_IDS_OUT` from `cargo test -p tm-formats --test conformance` and from the Python tests, `refcheck.py --check` over the 170 case directories, the three `validate.py --check` sets, and `write_cases.py` regenerating `conformance/checker` byte-identically; `cargo clippy -p tm-formats --all-targets -D warnings` and `cargo test -p tm-formats` with the new test. The full chain of 2026-12-30 covers the rest of the tree, which this change does not touch.

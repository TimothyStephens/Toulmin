# Review: p7-core at 0bf47c6, design decisions of P7 (tm-core without the view)

Reviewer session, 2026-11-28. Scope: the ten commits dc8ce89..0bf47c6 on
`p7-core`: owner ruling 1 and the `test-support` feature (360075e,
21e1016); owner ruling 2's three `reference/` changes (03c3c05); the design
edits written before the code (4055a76, dbbdcb6); the Core (dcc47e4,
0767bba); the four codes and the count-free description (125fa03, 8967ef2);
the host's clippy list and the rebuild under budget (0bf47c6).

Read in full: `docs/design/toulmin_v1_design.md`, `docs/decisions.md`,
`docs/design/runbook-to-p1.md` section 6, `docs/errors.md`,
`docs/design/view-read-interface-check.md`, `reviews/2026-11-24-p7-context.md`,
every file under `crates/tm-core/src/`, the branch's diffs outside
`tm-core`, and the Record's `lock.rs`, `append.rs`, and `head.rs` where the
Core's write sequence rests on them.

Per the request I ran no test suite and built nothing; CI is taken as green.
What I ran was read-only: `git diff` and `git log`, greps, and two Python
probes of the three `reference/` changes (under `/tmp`, importing the
repository's modules with `python3 -I`).

**[Certain]** means I read it or ran it this session. **[likely]** means I
inferred it from code I read but did not run. Nothing in this review is
guessing.

Not reopened: anything recorded in `docs/decisions.md`,
`docs/design/decisions-p1.md`, `checker-spec-review.md`, or
`checker-diffs.md`.

## Verdict

**Merge.** Nothing blocks. Two Majors should land before P8 starts, since
P8's scenario tests (`correct_claim.rs`, `audit_tampering.rs`) will meet
both; eight Minors and seven Nits follow.

| # | Severity | Finding | Design | Commit |
| --- | --- | --- | --- | --- |
| M1 | Major | A locked command refused after acquisition writes no batch, so the `chain.torn_tail_truncated` or `lock.taken_over` the lock queued is never recorded; the truncation and the epoch increment already happened | 3.1 Torn tail and Takeover; 11.21; item 75 | dcc47e4 |
| M2 | Major | `evidence moved: newer version exists` is raised for any higher version number, a `metadata_only` version included, so a re-sorted registered table flags every citing claim with no clearing action in gate A | 5.6; 6.2; section 8 rule 2; D22; P3 review B1 (2026-11-12) | dcc47e4 |
| m1 | Minor | `E8101` is also returned for a `chain_head` that is not on the chain; its row states one condition, a target changed since export | 11.15; section 9 `apply` row; 3.2 | dcc47e4, 8967ef2 |
| m2 | Minor | Two more codes are returned for conditions their rows do not state: `E2004` (binding missing) for a malformed `project.json` or binding and for `tm init` on a repository that already has a project file; `E6001` (version not citable) for an unknown file or version in every `tm file` command and in `files.show`, `files.rows`, `files.lineage`, `files.bytes` | 11.12; section 9 `project.init` and read-interface rows; item 73 | dcc47e4 |
| m3 | Minor | `checker.describe_steps` renders `{key}` as the `from` table's key for every op; after a `group` the key is the `by` tuple, so a `sort` or `rank` after a `group` describes a tie-breaker the run would not | 11.18.4 `{key}`; 11.18.2 `group`, Key mapping; section 10; item 56 | 8967ef2 |
| m4 | Minor | `check-owner-cap.sh`'s `test-support` check scans `crates/*/Cargo.toml` only; a `features = ["test-support"]` on the root manifest's `[workspace.dependencies]` entry would reach every `tm-owner-cap.workspace = true` user, libraries and `tm` included, unnoticed | 4.2 rule 4; item 8; item 43 | 21e1016 |
| m5 | Minor | `login_node.pattern` is accepted as any non-empty string; 11.19 says gate A applies every row's validation, and its row says "valid regex" | 11.19; D24; item 1 | dcc47e4 |
| m6 | Minor | `AGENTBOX_AGENT`'s value is reported and not stored; item 72 still says "the label records `AGENTBOX_AGENT`'s value when set", and 11.2's `src` has no slot for it. The code chose 11.2; the design was not edited | item 72; 11.2; OQ7 | dcc47e4 |
| m7 | Minor | The action file is parsed and validated in `tm-core/src/ops/apply.rs`; the design puts the gate A half of `action_file.rs` in `tm-formats`, and the runbook row that noticed the missing item says it surfaces "at P8, writing `apply.rs`", but `apply.rs` was P7's | 11.11; 11.15; "Items held back from gate A", gate B; runbook section 6 | dcc47e4 |
| m8 | Minor | The rebuild replays with `journal_mode = MEMORY` and `synchronous = OFF` in the one database that also holds `stat_cache` and `spans`, the two tables a rebuild must never drop; a process crash mid-replay very likely corrupts the file and the next `open` recreates it empty | 3.4; 11.17 fold contract | 0bf47c6 |
| n1 | Nit | Unlisted decision: `table.spec` parses the latest version's bytes (on disk when they match, else the kept object) and is `E3203` when the disk differs and nothing is kept; stated in the module doc only | section 9 `table.spec` row; item 47 | dcc47e4 |
| n2 | Nit | Unlisted decision: `claim.add` adds the versions a `steps.tables` names to `cited` when `--cited` did not; consistent with 11.16's `against` ("the version handles the check read, each once"); not logged | section 9 `claim.add` row; 11.16 `claim.checked` | dcc47e4 |
| n3 | Nit | `tm audit`'s `files` list skips a registered file that is absent from disk (`counts.files_rehashed` and `mismatches` exclude it); the verdict comparison catches the cited ones, an uncited missing input is not reported | item 80; CUJ 8 | dcc47e4 |
| n4 | Nit | The Risks row for the rebuild budget says "folds are batched per segment"; 11.17 says one transaction per main-chain batch, which the code follows | Risks table; 11.17 | 0bf47c6 |
| n5 | Nit | `flags.list`'s `kind` parameter filters by the 5.6 name, while the returned `kind` member is `label` or `flag` (5.6's Kind column): one word, two meanings, which the P8 CLI and the G9 parity test will have to disambiguate | section 10 `flags.list`; 5.6 | dcc47e4 |
| n6 | Nit | The evidence-exists check re-hashes every cited version on every check (`claim.add`, `claim.check`, `claim.update_text`, and once per claim in `tm audit`), directory versions included; D19's tiers would consult the stat cache for the "disk differs" fact outside an audit | 7.3; D19; item 66 | dcc47e4 |
| n7 | Nit | `report.add` returns `E6601` (not a Markdown file) for a path under the repository that is not a file | section 9 `report.add` row | dcc47e4 |

### M1. A refused locked command loses the lock's queued events

[Certain] `Record::lock` (P2) truncates the torn tail and increments the
epoch in `HEAD` at acquisition (`crates/tm-record/src/lock.rs`,
`finish_lock`), and hands the Core the facts on the `Lock` value. The Core
writes them only through `Locked::commit` (`crates/tm-core/src/ops/mod.rs`),
as the first events of the command's batch, which is what 3.1 and item 75
ask. `Locked::commit` does commit a batch of the queued events alone when the
command has none (so `tm lock break` and an empty `tm status` record them).
But when a command is refused between `Core::lock` and `commit`, `Locked` is
dropped, the lock is released, and the next lock finds no torn tail: the
bytes are gone and nothing says so. The same for a takeover: the epoch moved,
no `lock.taken_over` exists.

Refusals after acquisition are ordinary: `file.register` hashes and compares
checksums inside the lock (`E3004`, `E3006`), `file.hash` applies its
transition and finds its bytes there (`E3005`, `E3203`), `claim.add` and
`claim.supersede` allocate and run both checks there (`E6201` for a wrong
`--ref`, `E2103`, every parser and `E3203` error of the Checker's inputs),
`claim.update_text` runs the check there, and `tm audit` re-runs every check
there.

3.1 says the next locked command "writes a `chain.torn_tail_truncated` event
first in its batch, so the fact is on the chain". A crash in the same window
loses it too, which the design's order already accepts; a refusal is the
Core's to handle. Fix: on any error path after `Core::lock`, commit the
queued events alone before releasing (what `break_lock` does with `&[]`),
or have `Core::lock` commit them as their own batch when the queue is not
empty. The first keeps "first in its batch" for the common case; both put
the fact on the chain.

### M2. `evidence moved` on a `metadata_only` version

[Certain] `read/flags.rs`, `evidence_moved`: for every live claim and every
cited version, `latest.handle.version > v.version` raises `evidence moved`
with "newer version exists", whatever the newer version's `content_label`.

The P3 review's B1 ruling (decisions.md, 2026-11-12) made a byte-different
but equivalent candidate a new version labeled `metadata_only` precisely so
that a re-sorted table or a recompressed `.gz` would not flag every citing
claim `evidence moved`; "the label, not the absence of a version, is what
stops the spread (D22)". 5.6 gives `metadata only` the reason "Snapshot or
bytes changed, content did not", and section 8 rule 2 counts such a version
"as the version it equals". With this code the flag the ruling removed comes
back one level up: `tm status` on a re-sorted registered table writes
`F7@v2` as `metadata_only` (item 77, `status.rs` `hand_edit`), and every
claim pinned to `F7@v1` is `evidence moved` with the clearing action `tm
claim accept`, which is gate C. In gate A nothing clears it.

The design does not state the interaction in so many words, which is why
this is a design edit first (rule 2 of the P7 brief): 5.6's `evidence moved`
row, or 6.2, should say that a version labeled `metadata_only` or
`carried_forward` is not a newer version for this flag (it is the version it
equals), and `evidence_moved` should walk the version chain past such
labels. A claim's re-check against the equivalent version (G10) gives the
same verdict, so nothing else changes.

### m1. `E8101`'s row states one condition

[Certain] `ops/apply.rs` `plan()` returns `E8101` when `chain_head` is not
in `events` ("export the view again") and when an item's revision is not the
claim's current one. The catalog row is "outdated action"; section 9 says
"(target changed since export)"; 11.15 "an item whose target changed since
`chain_head`"; 3.2 "`E8101` outdated target". One condition. A foreign or
forked `chain_head` is another: with it the Core cannot tell whether a target
changed. The owner's ruling of 2026-11-27 (a code is used only for the
condition its row states) applies; the builder reported it and left it,
rightly. Options for the ruling: (a) drop the check, since every item's
revision ID is a SHA-256 over a chain whose genesis holds the project ID, so
a foreign file fails the per-item check anyway and the message is the only
loss; (b) `E8104` "action file from another chain"; (c) widen `E8101`'s row
to both conditions. I would take (a): one fewer code, and the check adds no
safety.

### m2. Two more codes for conditions their rows do not state

[Certain] `project.rs`: `read_small`, `ProjectFile::read`, and
`Binding::read` return `E2004` ("binding missing") for a file that is
present but not canonical JSON or not of its shape; `project_init.rs` `init`
returns `E2004` when the repository already has a `.toulmin/project.json`.
OQ6 sanctions `E2004` for the ID disagreement only. [Certain]
`ops/mod.rs` `file_by_handle_or_path` returns `E6001` ("version not
citable") for a handle or path that names no file, and the version readers
return it for a `F<n>@v<m>` that does not exist; so `tm file show F99`,
`files.rows`, `files.lineage`, `files.bytes`, `file.keep`, `file.panels`,
and `table.spec` all answer an unknown file with "not citable". For
`claim.add`'s own uses (6.3) the code fits; for a read of an unknown handle
it does not, and the read-interface row lists no code for it at all.
Same ruling as the four codes of 125fa03; the owner names the codes.

### m3. `describe_steps` uses one key for every op

[Certain] `read/checker.rs` `describe_steps` computes `key` once, from the
`from` table's schema, and calls `describe_without_counts(op, &key)` for
every op. The run (`tm-checker/src/run.rs:334-337`) passes each step its
input table's key, `cur.key`, which a `group` replaces with its `by` tuple
(11.18.2 `group`: "The output key is the `by` tuple"). So for `group by
condition` then `sort by mean_x desc`, the run's description ends "ties
broken by condition" and `describe_steps` says "ties broken by gene_id".
Section 10 defines the count-free form as the run's sentence without its
count clause; this is a different sentence. `Steps::check` returns only the
final schema, so the fix is either to expose the per-step schemas from
`tm-formats` (`check` already computes them op by op) or to walk the ops in
`describe_steps` applying 11.18.2's key rule (`group` only; every other op
keeps its input key). A table with no spec in the index gives an empty
`{key}` and an invalid result; the description is still returned, which is
fine.

### m4. The `test-support` check does not read the root manifest

[Certain] `scripts/ci/check-owner-cap.sh` check 2 iterates
`crates/*/Cargo.toml`. Every crate takes `tm-owner-cap` with `workspace =
true`, so the one place a feature can be added for all of them at once is
the root `Cargo.toml`'s `[workspace.dependencies]` entry (today `{ path,
version }` only). A `features = ["test-support"]` there enables
`OwnerCap::for_tests()` in `tm-record`'s and `tm-core`'s library builds and
in `tm`, and check 2 passes. Check 3 catches `construct` through `cargo tree
-e features` on binary crates; `test-support` has no equivalent, and in gate
A there is no binary crate to run it on. Fix: scan the root manifest too
(refuse `test-support` anywhere in it, and `construct` outside `tm-cli`), or
run `cargo tree -e features -p tm-core` and `-p tm-record` and grep for `tm-owner-cap
feature "test-support"` in a non-test build. The workspace resolver is 3, so
dev-dependency features do not leak into the normal build [Certain,
`Cargo.toml:13`]; the gap is the manifest path only.

### m5. `login_node.pattern`

[Certain] `settings.rs` `Check::Regex` accepts any non-empty string. 11.19:
"Gate A implements the gate A rows; the others are accepted by `settings.set`
with validation from this table but read by nothing until their gate", and
the row's validation is "valid regex". The builder's reason (no regex crate
in item 1, D24) is sound, and the choice is logged, but it is a deviation
from 11.19 that the design does not record: either 11.19 says the regex
validation arrives with gate C's reader, or item 1 gains `regex` now. Gate C
would otherwise meet a stored `settings.changed` whose value its reader
refuses, with no code for that.

### m6. `AGENTBOX_AGENT`

[Certain] `actor.rs` returns `harness_name` with the detected source and
writes 11.2's three `src` facts. Item 72 reads "(the label records
`AGENTBOX_AGENT`'s value when set)". The two sentences conflict; 11.2 is a
frozen format and the builder chose it, which I would also choose. Rule 2 of
the brief wants item 72 edited to say the value is shown with the
`possibly agent-issued` label at the time of the command and not recorded
(the harness name is recorded per session by gate B's `session.confirmed`).
Nothing is foreclosed.

### m7. The action-file validator's home

[Certain] `ops/apply.rs` parses and validates the 11.15 file itself;
`tm-formats` holds `version::ACTIONS` and no validator. 11.11 lists the
action file among the versioned formats; the gate B held-back list names
"`action_file.rs` beyond `claim.review`", which presumes a gate A
`action_file.rs` in `tm-formats`; the runbook row ("The gate A half of
`action_file.rs` has no `tm-formats` item") expected to surface at P8 and
surfaced at P7, since item 74 gives `apply.rs` to P7. It is still open. Gate
D's `viewer.confirm_action` applies "the same checks as `tm apply`" (3.2), so
a shared validator is where both would meet. Not foreclosing; a move and a
runbook edit.

### m8. The rebuild's durability pragmas

[Certain] `index/mod.rs` `rebuild` runs the replay under `journal_mode =
MEMORY` and `synchronous = OFF`. SQLite documents that a process crash inside
a transaction under `MEMORY` journaling very likely corrupts the database
file. The file also holds `stat_cache` and `spans`, which 11.17 says a
rebuild never drops because they are not rebuildable from the chain; the
next `index::open` finds the integrity check failing and recreates the file
empty, so the stat cache (every confirmation on this node) is lost and
`tm status` re-hashes or marks unconfirmed every registered input.
`spans` is rescanned by the next `tm status`, so only the stat cache is at
stake, and a corrupt index already loses it today; the pragmas widen the
window to every rebuild. The design says nothing about the replay's
durability. Cheapest fix: replay into a fresh side file with the pragmas,
then copy `stat_cache` and `spans` across (or `ATTACH` and `INSERT ... SELECT`)
and rename over the old file; or record the trade-off in 3.4 and accept it.

## The twelve checks

### 1. Decisions made without guidance

The builder's list, each against the design and the gates:

- **Item 73's `project.json` and binding shapes, `$XDG_CONFIG_HOME`.**
  Consistent with OQ6 (project ID only in the repository, the record path
  and the roots served outside it, three-way ID check `E2004`, unbound root
  `E2005`); written into item 73 before the code (4055a76) [Certain]. Gate
  B's start message resolves the config directory per host (11.14), so the
  XDG form forecloses nothing; a session's clone carries `project.json` and
  no binding, which is the refusal 5.3's redirect row wants. [Certain]
- **Item 80's report paths, causes, integrity list.** Consistent with CUJ 8
  (torn tail, fork, corruption, and kept-object findings reported
  separately, as `integrity` holds item 38's `Finding`s by name) and with
  section 10's `audit.last` path, which resolves against `--out DIR` or
  `<record>/audit/` [Certain, `audit.rs`]. `cause` is computed as item 80
  says (engine version or build, then translator or rules, else data) and the
  comparison is on the four members item 80 names. A derived directory inside
  the record follows 3.4's `analyses/<handle>/latest.json` precedent.
- **`report.add`'s Markdown rule and idempotence.** `.md` or `.markdown`,
  case-insensitive on the last extension; a registered path writes nothing
  and returns its handle after the rescan [Certain]. Consistent with 11.16's
  `T<n>` allocation and CUJ 6. See n7.
- **`update-text` takes the first span in file order.** [Certain] 11.22
  records two spans with one ref; CUJ 5a names one sentence. Recorded in
  item 74. A second span that differs stays drifted, which is right per span.
- **`keep` refuses a directory version (`E3201`).** [Certain] 11.21's store
  is addressed by the fingerprint of raw bytes and a manifest has none; the
  refusal is the safe choice and item 74 now says so. Gate B's promotion of a
  claim citing a registered directory will meet it; the design itself has no
  way to keep a directory, so this is the design's gap recorded, not
  foreclosed.
- **The rename probe runs only with a caller-supplied child.** [Certain]
  Item 74 says so; `doctor::Report::ok` treats "not probed" as passing, so
  until P8 supplies the `tm` child, `tm doctor` cannot refuse a filesystem on
  rename visibility (2.3). Acceptable at this gate; P8 closes it.
- **`login_node.pattern` as any non-empty string.** See m5.
- **`AGENTBOX_AGENT` reported, not stored.** See m6.
- **`citing_rows` leaves out a grouped claim.** [Certain] `has_group` on the
  current revision's steps; 11.17 and section 10 were edited first.

Decisions the builder did not list, found in the code:

- `table.spec` parses the latest version's bytes, not the file on disk as
  such (n1). Consistent: the parse cache is keyed by file fingerprint and
  spec fingerprint (item 48), so the spec must be measured against a known
  version.
- `claim.add` adds the steps' tables to `cited` (n2). Consistent with
  11.16's `against`.
- `tm status` requires an `OwnerCap` where section 9's row says "Lock (for
  read-in)"; it writes `file.version_added`, so rule 4 requires it. Fine.
- `tm audit` is a locked command (it writes one event). Fine.
- `tm apply` checks `chain_head` against `events` (m1).
- `tm audit` skips files absent from disk (n3).
- `evidence moved` on any higher version number (M2).
- `files.show` returns `cited_by` per version beside `claims.list`'s filter;
  `claims.show` attaches span flags by matching the ref inside the reason
  text. Harmless; the second is fragile and P8's pages will decide.
- The batch order is torn tail, then takeover, then the command's events;
  3.1 fixes only the first. Fine.
- Refusal order inside `claim.add` before the lock: `E6001`, `E6003`,
  `E3302`, then the first 11.8 or 11.9 error. Logged on 2026-11-27; the
  design does not order `E6003` against the shape errors. Fine.

### 2. Error codes

[Certain] `E2009`: `tm init` on a root with no `.git`, the one condition
section 9 and the Assumptions table state. `E6202`: `update_text`, `retract`,
`supersede` on a claim whose state is final (item 70's two states); section
9's three rows say so. `E7201`: `--since LAST` before any audit, or an ID
that is not an `audit.completed`; `E72xx` opened for audit, which 11.12's
digit scheme leaves open and the decisions log records. `E8103`: an action
file that is I-JSON but not of 11.15's shape, or an item not a well-formed
`claim.review`; `E8102` kept for `draft.promote` and `run.approve` items.
Section 9, 11.15, 11.20, the catalog, and `docs/errors.md` all carry the
four (125fa03, 8967ef2), and `spec-drift` regenerated `formats.md`.

`E8101`: its row states one condition; the code returns it for two. See m1.
Other codes for unstated conditions: see m2 (and n7).

Codes that fit after reading: `E3201` for `register` on a registered path
(item 46), for `rename` onto a registered path, for `panels` on a file with
no version, for `keep` of a directory version (item 74); `E3203` for a path
not on disk and for the `table.spec` case; `E3001` for a path that does not
exist (item 44's "exists inside the project"); `E6201` for every use section
9 now lists; `E6301` for a claim whose report is not registered; `E2103` for
index rows that do not read, which item 64 already sanctions for the ref
mismatch; `E6005` at `/columns` in `files.rows`.

### 3. `describe_steps` and `preview_steps`

[Certain] `describe_without_counts` is the template's head closed with the
period; `describe` is the head, `; `, the count clause, and the period, and
the test `with_and_without_counts` holds both. `describe_steps` calls the
former, so no count that was not computed is shown, and returns `valid`,
`error`, and `descriptions` (section 10's "description and validation
result"). `preview_steps` returns `steps` (op, description with the counts
the run computed, columns, key, rows capped at `limit`, true `row_count`),
`error`, and `limit`; no `verdict`, no assertion outcome; the `count >= 0`
stand-in's result is dropped. The one defect is m3: `{key}` after a `group`.

### 4. Runbook section 6 rows assigned to P7

Every row marked Done is done as it says [Certain, design and code read]:
`view_export.rs` moved to item 79 and not built; `bench-index.sh` builds
`gen-chain` and `index-rebuild`; `claim add --report` takes a `T<n>` or a
path through `reports` (`report_by_handle_or_path`); `test-support` through
`[dev-dependencies]` (ruling 1); `files.restored` in 11.17 and the Files
fold; `spans` with `pos` in the key and `attributes` (`report_check.rs`
writes both); `--ref` an expectation (`E6201`); 11.16's not-run
`claim.checked` body (`not_run_members`: `assertion` null, `steps` `[]`, the
three hashes null, `sql` empty, `versions` from `tm-duckdb`'s facts); the
ref mismatch rebuilds once then `E2103` (`allocate`); the Claims fold clears
`promoted, not reviewed` on retract and supersede; a grouped claim left out
of `citing_rows`; the three `reference/` rows (ruling 2). The decimal-context
row was closed on `p7-context` before this branch.

One row surfaced early and is not done: the `action_file.rs` row (m7).

### 5. The three qualifications

- **`files.lineage` is a one-node stub.** Allowed: the gate A exit row
  ("the tree stub in gate A showing the registered input itself") and 11.20's
  claim page ("gate A: the registered input itself as the only node").
  [Certain]
- **The `metadata_only` hand edit needs a parse spec and a cached previous
  table.** The spec is item 45's own precondition for the second
  equivalence. The cache is the only source of the previous table once the
  hand edit overwrote the file, unless the version is kept, and the code does
  not inflate a kept object for it. The parse cache is node-local (3.4), so
  on a second login node the same edit is `content_changed`. The design
  allows a node-local degradation of this kind (the P3 entry of 2026-11-12
  accepted one for the decompressed fingerprint before M1 moved it into the
  body); the consequence is a `content_changed` label where `metadata_only`
  was due, and with M2 fixed that costs a flag that is true (the content did
  change by the only test available). Allowed at this gate; worth a sentence
  in item 45 or 77. [Certain, `status.rs` `hand_edit`]
- **The rebuild budget.** The 2026-11-27 entry rested the budget on
  per-call statement preparation; the host measured 67 s and 0bf47c6 moved
  to `prepare_cached` plus the replay pragmas, measured at 200,000 events
  outside the repository, "predicted, not observed" at a million. The budget
  is a gate A exit criterion and the P7 checkpoint; CI's `bench-index` job
  fails above 60 s, so a green CI on this branch is the observation. The
  design says nothing about statement preparation, so the cache is free;
  the pragmas are m8. The Risks row's "batched per segment" is n4.

### 6. The `OwnerCap` ruling

[Certain] 4.2 rule 4 and item 43 state the feature, its `[dev-dependencies]`
rule, and the CI check (360075e). `tm-core/Cargo.toml` takes `tm-owner-cap`
plain under `[dependencies]` and with `features = ["test-support"]` under
`[dev-dependencies]`; the workspace resolver is 3, so the feature reaches
test binaries only. `check-owner-cap.sh` check 2 fails a `test-support` under
`[dependencies]` or `[features]`; CI runs the script (`ci.yml:189-198`).
`new_for_cli` appears in `tm-owner-cap/src/lib.rs` and the script only;
`for_tests` appears in `tm-owner-cap` and one `tm-core` unit test. The gap
is m4.

### 7. The three `reference/` changes

[Certain] `git diff --name-status dc8ce89..HEAD -- reference` lists exactly
`refcheck.py`, `typed_values.py`, `canonical_json.py`; the diff is the
three changes and nothing else. Each is logged in the 2026-11-27 ruling-2
entry as a ruling-specified exception to the no-edit rule, with the runbook
rows marked Done (03c3c05). Probes: `canonical({"a": 10**5000})` raises
`E1001` with the number shortened to its first 20 characters and its length;
`json.loads` of 4,301 ones with `parse_int=_parse_int` raises `E1001`
without touching `int()`; `canonical({"a": 2**53})` still prints the number
in full; `_int_text(10**4500)` has 4,501 characters, so `str(Decimal(n))`
is positional; importing `typed_values` loads `_decimal` (libmpdec 2.5.1
here), and the `sys.exit` branch is the pure-Python case only.

### 8. Batch assembly and the write sequence

Walked against 11.21 and 3.1 [Certain where the Core is concerned; the
Record's steps are P2's and were reviewed then]:

- `Core::lock`: `Record::lock` (epoch to `HEAD` first, stale lock renamed
  aside, torn tail truncated), then `index::sync` ("another writer may have
  appended"), then read-in (gate A: the queue). A crash here: the truncation
  and the epoch increment are durable, the event is lost. A refusal here is
  M1.
- Command work under the lock (hashing, the Checker, parse-cache writes): a
  crash leaves no chain effect; a parse-cache entry is keyed by two
  fingerprints and harmless. The heartbeat thread keeps the lock live
  through a long step; a Checker call past `checker.call_seconds` is
  interrupted into an `error` verdict and still committed (7.3).
- `preview_ids` then `commit`: both build the batch from the same `HEAD`
  and `at` under the held lock, so the `claim.checked` names the revision ID
  that is written. `Batch::build` puts queued events first (3.1), the
  command's own after; `claim.added` before `claim.checked` (item 70's fold
  order) in `add_locked` and `update_text`.
- `append_locked`: fencing on `HEAD.epoch` and the open segment's length
  (`E2102`), `check_continues`, step 0 (finish a stopped seal, seal or roll),
  steps 1 and 2 (header and lines, one write each, `fsync`; the directory on
  a new segment), step 3 (`HEAD.tmp`, `fsync`, lock re-read, rename, directory
  `fsync`). A crash after step 2: a torn tail the next lock truncates and
  records. A crash after the rename: committed; the index is behind and the
  next command's `sync` folds the batch.
- `Locked::commit` then `index::sync`: one transaction per batch
  (`apply_batch`). A crash between: as above.
- Stat-cache writes (`register`, `hash`, `status`) after the commit, in
  their own transaction: a crash leaves the cache stale; the next scan
  re-hashes, finds the candidate equal to the new latest version, and writes
  no duplicate version.
- Span rescan (`status`, `claim.add`, `update_text`, `retract`,
  `report.add`): scan-derived; stale until the next rescan.
- Release: a crash before it leaves a lock file whose heartbeat stops; the
  next writer waits `lock.takeover_seconds`, takes over, and records
  `lock.taken_over` when its own command commits (M1 again if it does not).
- Takeover mid-batch: a writer paused before step 2 fails the epoch fence;
  paused between step 2 and the lock re-read, its bytes were truncated by the
  taker and the re-read stops it with `E2102`, `HEAD.tmp` removed; paused
  inside the one-syscall-pair window, 3.1's three outcomes apply, unchanged
  by P7. A paused writer's `Lock` drop removes the lock file only when it is
  still its own inode, so the taker's file is left alone.

### 9. The index

[Certain] `index/apply.rs`: the Core writes `head` (`write_head`, per
batch), `events` (last, after every fold's idempotence lookup),
`opaque_events`, `settings` (`fold_settings_changed`), and `audits`; the
Files and Claims folds are called per known event and write their own
tables. `fold_after` groups the scan by `batch` and `apply_batch` opens one
transaction per batch. `rebuild` drops every `CREATE TABLE` of `schema.sql`
except `stat_cache` and `spans` (`KEPT_ON_REBUILD`), recreates the schema
with `IF NOT EXISTS`, and replays `record.events()` from the first segment.
The incremental path (`sync` after a batch, `events_after(position)`) runs
the same `fold_after` and `apply_batch`, so the two results are the same
code over the same events; `sync` rebuilds when `head` is absent, carries
another `schema_version`, is ahead of the chain, or its `last_id` is not at
its recorded position. `schema.sql` is byte for byte 11.17's block (the unit
test asserts it). `stat_cache` and `spans` are written by the Core outside
the folds, as 11.17's prose assigns them.

### 10. The read interface

[Certain] Every gate A query of section 10 exists in `read/`: `files.list`
(filters level, kind, cited, retired, analysis, text; identity, title,
description, source, latest version, attributes, cited count, plus flags),
`files.show` (every version with fingerprints, labels and flags, parse spec,
panels), `files.lineage`, `files.rows` (keys or a position range, columns,
key order), `files.bytes`; `claims.list` (ref prefix, state, kind, cited
version, flag, report; `session` is gate B), `claims.show`, `claims.evidence`
(ref, limit), `claims.citing_rows`, `claims.history`; `reports.list`,
`reports.spans` (ordered by line then pos); `flags.list` (kind, subject);
`settings.show`; `audit.last` (counts, since, report_hash, path);
`checker.preview_steps`, `checker.describe_steps`. The gate B and C queries
(`analyses.*`, `runs.*`, `staleness.list`, `sessions.*`, `pending.list`) are
not built, as "Items held back from gate A" lists them.

Against `view-read-interface-check.md`: (1) `claims.evidence` takes `limit`
and returns each step's true row count; (2) a flag carries reason and `next`
in one shape everywhere (`read::Flag`), so `claims.show` can render clearing
actions; (3) the `tm-data` layout is P8's; (4) `claims.list` by report
returns verdict, assertion outcome, and flags for the report page, and
`claims.list` by cited version serves the file page; (5) `reports.spans` is
ordered; (6) `audit.last` returns the relative path. Every field 11.20's
Sections column needs is in the return of a query the page's Queries column
names.

### 11. Libraries never call each other; permissions only in the Core

[Certain] Manifests: `tm-checker` depends on `tm-duckdb` and `tm-formats`
(`tm-files` as a dev-dependency, logged in P4); `tm-claims` on `tm-formats`
and `tm-index`; `tm-files` on `tm-duckdb`, `tm-formats`, `tm-fsfacts`,
`tm-index`; `tm-record` on `tm-formats`, `tm-fsfacts`, `tm-owner-cap`. No
library names another. The Core passes Arrow tables from Files into the
Checker (`checker_run`), Checker results into Claims (`checked_event`), and
Files facts into the Claims 7.3 match (`evidence`). Every owner operation
takes `&OwnerCap` and the Record's `append` takes it; the libraries check
state transitions and schemas, not permissions.

### 12. Conformance, the view, the CLI

[Certain] `git diff --stat dc8ce89..HEAD -- conformance` is empty. There is
no `crates/tm-core/src/view/` and no `crates/tm-cli` (the workspace members
end at `tm-core`).

## Builder prompt

Ready to send:

> Follow-ups from reviews/2026-11-28-p7-core-design-decisions.md (merge;
> two Majors, eight Minors, seven Nits). Design first, code second, one
> decisions.md entry per item, in the same commit as its code.
>
> 1. M1: a locked command refused after `Core::lock` writes no batch, so a
>    `chain.torn_tail_truncated` or `lock.taken_over` the lock queued is
>    lost (3.1, item 75). On every error path after acquisition, commit the
>    queued events alone before releasing (as `break_lock` does with `&[]`),
>    or have `Core::lock` commit a non-empty queue as its own batch. Add a
>    unit test: a refused `file.register` after a torn tail still records
>    the truncation.
> 2. M2: `read/flags.rs` `evidence_moved` raises "newer version exists" for
>    a `metadata_only` version. Edit 5.6's `evidence moved` row (or 6.2) to
>    say a version labeled `metadata_only` or `carried_forward` is the
>    version it equals for this flag, then walk past such labels in the
>    code. Test: `tm status` on a re-sorted table versions it
>    `metadata_only` and raises no `evidence moved`.
> 3. m1 and m2 are rulings for the owner, not fixes: report (a) `E8101`
>    for a `chain_head` not on the chain, (b) `E2004` for a malformed
>    `project.json` or binding and for `tm init` on an initialized
>    repository, (c) `E6001` for an unknown file or version in reads and
>    `tm file` commands. Apply the ruling as 125fa03 did.
> 4. m3: `describe_steps` must pass each op its input table's key
>    (11.18.2: a `group` makes the key its `by` tuple; every other op keeps
>    it). Expose per-step schemas from `Steps::check` or walk the rule in
>    `read/checker.rs`; test a `group` then `sort`.
> 5. m4: `check-owner-cap.sh` check 2 also scans the root `Cargo.toml`
>    (refuse `test-support` anywhere in it) or runs `cargo tree -e features`
>    on `tm-core` and `tm-record` for `tm-owner-cap feature "test-support"`.
> 6. m5: 11.19 says gate A validates every row; `login_node.pattern` is not
>    validated. Either add `regex` to item 1 now and validate, or write into
>    11.19 that this row's validation arrives with gate C.
> 7. m6: edit item 72 to say `AGENTBOX_AGENT`'s value is shown with the
>    `possibly agent-issued` label at command time and not stored (11.2).
> 8. m7: move the action-file parse and shape checks to
>    `tm-formats/src/action_file.rs` (gate A half: `claim.review`), called
>    from `apply.rs`; mark the runbook row done and fix its "P8".
> 9. m8: either replay the rebuild into a side file and swap it in,
>    carrying `stat_cache` and `spans` across, or record in 3.4 that a
>    crash mid-rebuild loses the node's stat cache.
> 10. Nits: log the two unlisted decisions (`table.spec` parses the latest
>     version's bytes; `claim.add` adds the steps' tables to `cited`); say
>     in item 80 what `tm audit` reports for a registered file absent from
>     disk; make the Risks row read "one transaction per batch"; pick one
>     meaning for `kind` in `flags.list`; note that the evidence check
>     re-hashes cited versions and whether D19's stat cache should serve it
>     outside an audit; decide the code for `report add` on a path that is
>     not a file.
>
> Do not run `cargo test -p tm-core` in the sandbox (DuckDB); say what you
> could not run. Do not touch `conformance/`.

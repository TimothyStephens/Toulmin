# Re-audit: p7-core at b015d2f against reviews/2026-11-28-p7-core-design-decisions.md

Reviewer session, 2026-11-30. Scope: the 28 commits after the review,
`c6843a7..b015d2f` (b034a99 restores an earlier review file and is skipped):
fifteen design and decisions commits of 2026-11-28, eleven code commits of
2026-11-29, two clippy commits of 2026-11-30, and one Record change
(80c5f93) the review did not ask for.

Read in full: the review; `docs/decisions.md`'s fourteen new entries; the
design diff (3.1, 3.4, 4.2, 5.6, 7.3, section 9, section 10, 11.12, 11.15,
11.17, 11.19, the Risks table, items 8, 19a, 72, 73, 74, 75, 80); the
runbook rows; `docs/errors.md`; `crates/tm-core/src/ops/mod.rs`,
`ops/lock.rs`, `ops/read_in.rs`, `batch.rs`, `ops/locked_tests.rs`,
`testutil.rs`, `index/mod.rs`, `ops/apply.rs`, `read/flags.rs`,
`read/checker.rs`, `project.rs`; `crates/tm-formats/src/action_file.rs`;
the diffs of every other file the branch touched; the Record's `lock.rs`
diff and its `Drop`; `tm-index`'s `open`; the Checker's `run.rs` where the
key passes from op to op.

Per the request I ran nothing: no tests, no build, no bench. The owner
reports the workspace tests, clippy, the index bench under 60 s, and CI
green; that is recorded here **as reported by the owner**, not observed.
What I ran was `git log`, `git diff`, and greps.

**[Certain]** means I read it this session. **[likely]** means an inference
from code read and not run. Nothing here is guessing.

## Verdict

**Merge.** Every Major, Minor, and Nit of the review is closed, as proposed
or as the owner ruled. The walks the owner asked for found one new Minor
(m9: a failure between `Record::lock` and the `Locked` value still loses the
queue) and four Nits; none blocks. m9 is a reorder of three lines and
should land before P8's `audit_tampering.rs` meets it.

## Each finding

| # | Status | Evidence |
| --- | --- | --- |
| M1 | Closed as proposed | 9117b87 (3.1 Torn tail and Takeover; item 75); 9b82fd4: `Core::lock` takes `cap` (`ops/mod.rs:180-189`), `Locked::commit_queued_alone` (`:332-338`), `release` (`:345-351`), `Drop` (`:354-366`); three tests in `ops/locked_tests.rs` [Certain] |
| M2 | Closed as proposed | bdcbbba (5.6 `evidence moved` row); bdde15f: `stands_for` walks past `metadata_only` and `carried_forward` (`read/flags.rs:243-270`), `evidence_moved` uses the fingerprints it stands for (`:276-312`); the re-sort test and the pure walk test [Certain] |
| m1 | Closed differently: `E8104` | 80b4228 (section 9 `apply` row, 11.15, item 74; 11.12 gains the one-condition rule); 3ad6d0d: `apply.rs:156`; `catalog.rs:106`; `docs/errors.md:93` [Certain] |
| m2 | Closed differently: `E2010`, `E2011`, `E3007` | 80b4228 (section 9 `project.init`, `file.*`, `table.spec`, read-interface rows; item 73); 3ad6d0d: `project.rs:132,170,227` (`E2010`), `project_init.rs:108` (`E2011`), `ops/mod.rs:507`, `read/files.rs`, `file_attrs.rs:142`, `file_panels.rs:27`, `table_spec.rs` (`E3007`); `catalog.rs:35-36,47`; `errors.md` [Certain] |
| m3 | Closed as proposed | 2253bc2: `input_keys` (`read/checker.rs:101-115`), one key per op, `group` replaces it with `by`; the test's two sort sentences. The run agrees: only `group` sets a new key (`tm-checker/src/run.rs:521`); `select`, `rank`, `join` keep `cur.key` (`:422,446,479`) [Certain] |
| m4 | Closed as proposed | 8b6eb7d (4.2 rule 4; item 8); d9299b6: `check_manifests` takes the root `Cargo.toml`, refuses `test-support` anywhere in it, and tests itself against a negative copy [Certain] |
| m5 | Closed differently: D24 kept, 11.19 split | fb28c78: the row reads "non-empty string (gate A); a regular expression (gate C, whose reader checks it)", the sentence after the table says why, runbook section 6 gains the gate C row; `settings.rs` unchanged [Certain] |
| m6 | Closed as proposed | 8aeedbd: item 72 says the value is shown with the label and not recorded; gate B's `session.confirmed` records the harness name [Certain] |
| m7 | Closed differently: validator moved now, Python and conformance at P8 | ac3f0ad (item 19a; 11.15; item 74; runbook row Done at P7); f2281e7: `tm-formats/src/action_file.rs`, `apply.rs` calls `ActionFile::from_bytes` and passes its code through (`apply.rs:145`); 4f367e1 clippy [Certain] |
| m8 | Closed differently: side file with `stat_cache` and `spans` carried across | f7d481f, 5b31a0d (3.4; 11.17); 0fa3231: `rebuild_into_side_file` (`index/mod.rs:272-307`), `carry_kept_tables` through `ATTACH` (`:241-264`), `Index::path` in `tm-index`; one test [Certain] |
| n1 | Closed | 3c31c57 (section 9 `table.spec` row states the bytes and the `E3203` case); 3193c03 logs it [Certain] |
| n2 | Closed | 3c31c57 (section 9 `claim.add` row: `cited` plus every `steps.tables` version, each once); 3193c03 [Certain] |
| n3 | Closed | db69dc9 (item 80); 4090ab6: `audit.rs:295-306`, `observed` null, counted in neither count; one test [Certain] |
| n4 | Closed | 7b74e28: the Risks row reads "one transaction per main-chain batch (11.17)" [Certain] |
| n5 | Closed | 9157fe4 (section 10: parameter `name`, `kind` is `label` or `flag`); 19c2c4f: `flags_list(core, name, subject)` (`read/flags.rs:378`) [Certain] |
| n6 | Closed differently: the design now says why no cache | 8ac8a71: 7.3 and `docs/spec/claims.md` say disk differs for an outcome is decided by hashing at check time, never from the stat cache; no code change [Certain] |
| n7 | Closed | 3c31c57 (section 9 `report.add` row: `E3001` for a path that is not a file); f1d90fd: `report_add.rs:52-57` (`E3001` at `:54`); one test [Certain] |

## New findings

| # | Severity | Finding | Design | Commit |
| --- | --- | --- | --- | --- |
| m9 | Minor | `Locked::new` runs `index::sync` and `read_in` before the `Locked` value exists, so a failure of either after `Record::lock` drops the bare `Lock` and the queued events with it; item 75's "on every error path" is not yet true of these two | 3.1; item 75 | 9b82fd4 |
| n8 | Nit | A side file left by a crash (`index.sqlite.rebuild-<random>`) is never removed or reused: the next rebuild draws another suffix, and only the fold's error path removes its own; an error in `carry_kept_tables`, the closing pragmas, the fsync, or the rename leaves one too | 3.4 | 0fa3231 |
| n9 | Nit | 80c5f93 changes the Record's lock wait (the budget runs from the first read of the holder) with no `docs/decisions.md` entry; a P2 crate changed on a P7 branch for a CI flake. The change is sound [Certain, read]: one clock reading per poll, both the stale window and the wait budget from the first read, which 3.1's "between two reads" does not contradict | 3.1 | 80c5f93 |
| n10 | Nit | Two rows do not list a code the Core returns: `table.spec`'s row lists no `E6001` (version-less or tracked file), and the read-interface row lists no `E6001` for `files.rows` on a table with no parse spec; and nothing in item 73 or OQ6 says a repository with no `.toulmin/project.json` is `E2004` | section 9; item 73 | 3ad6d0d |
| n11 | Nit | Three guards return a catalog code for a state the code cannot reach (`E3203` at `file_register.rs:168` and `file_hash.rs:93`, `E8103` at `apply.rs:106`); a code is the contract with the user, and these are internal invariants | 11.12 | dcc47e4 |

### m9. The two `?` before the `Locked` exists

[Certain] `Core::lock` (`ops/mod.rs:180-189`) calls `Record::lock`, which
truncates the tail and increments the epoch, then `Locked::new`
(`:259-271`). `Locked::new` runs `index::sync(&mut core.index, ...)?` (`:260`) and
`read_in::read_in(core, &lock)?` (`:261`) and only then builds the `Locked`. On
either failure `lock: Lock` is dropped on the way out, `Lock`'s `Drop`
(`tm-record/src/lock.rs:277-282`) removes the lock file, and nothing commits
the queue. `read_in` fails only on an `E1002` the lock's own bodies never
produce, so the live case is `index::sync`: an index that does not open or
fold at that moment (3.4's integrity failure path rebuilds on open, so this
is an I/O or SQLite error during the fold). The loss is the same as a crash
in that window, which 3.1 accepts; but item 75 now promises "on every error
path", and this path is the Core's. Fix: build the `Locked` first
(`committed: false`) and run the two steps through it, so a failure drops a
`Locked` whose `Drop` appends the queue (`batch::commit` touches no index;
the `index::sync` inside `commit` would fail again and be swallowed, with
the batch already on the chain). Three lines; one test with an index made
read-only between `Fixture::init` and the lock.

### n8. Side files

[Certain] `rebuild_into_side_file` removes a side file only on the fold's
error (`index/mod.rs:284-288`); `carry_kept_tables(...)?`, the closing
`PRAGMA` batch, `fsync_path(&side)?`, and the rename's `?` return with it
in place, and a crash at any step leaves it. The random suffix (5b31a0d)
means the next run never touches it. Nothing in `tm doctor` or `open`
sweeps `index.sqlite.rebuild-*`. Harmless to correctness; the cache
directory grows by one index per failed rebuild. Fix: sweep the pattern in
`index::open` (no other process owns a side file whose rebuild is not
running, and a running one is a few seconds old), or a `tm doctor` line.

## The owner's checks

### M1. The walk

Every locked command follows one shape: `core.lock(cap, ..)?`, work,
`locked.commit(..)?`, after-commit writes, `locked.release()?` [Certain,
grep of the 25 call sites: `apply`, `audit`, `claim_add` (through
`add_locked`), `claim_check`, `claim_retract`, `claim_review`,
`claim_supersede`, `claim_update_text`, four in `file_attrs`, `file_hash`,
`file_panels`, `file_register`, `lock.break` (through `Locked::new`),
`project_init`, `report_add`, two in `settings_set`, `status`,
`table_spec`]. The paths:

1. **Inside `Core::lock`, after `Record::lock`.** `Locked::new`'s two `?`.
   The queue is lost: m9.
2. **Between `lock` and `commit`.** Every refusal is a `?` on a function
   whose `locked` is a local; the `Locked` drops, `Drop` sees `lock` present
   and no panic, and calls `commit_queued_alone`, which appends the queue as
   its own batch (`commit(&Actor::Owner(cap), &[])`). Covered, and
   `locked_tests.rs` exercises the `E3004` case after a torn tail and after
   a takeover.
3. **`commit` fails before the append** (`E1002` building the batch, the
   `E2102` fence, a `HEAD` read): `committed` stays false; `Drop` retries
   once, which meets the same condition; swallowed. Nothing is on the chain
   and the next lock finds nothing to say about the truncation (the bytes
   are gone). This equals a crash in that window.
4. **`commit` fails after the append** (`index::sync` at `:307`):
   `committed` is already true (`:306`), so `Drop` is a no-op; the batch is
   on the chain; the next command's `sync` folds it. Covered.
5. **After `commit`, before `release`** (stat-cache writes, span rescan): a
   `?` drops a `Locked` with `committed` true; no-op. Covered.
6. **`release` itself.** `commit_queued_alone()?` returns the append's error
   to the caller, who reports it; then `self` drops and, if the append had
   not set `committed`, `Drop` tries once more. If the Record returned an
   error after its rename of `HEAD` succeeded (a directory `fsync` failure,
   11.21 step 3), the retry would append the queue a second time. [likely];
   two `fsync` failures in a row on the record's directory; I would not
   change the code for it, but `release` could skip the retry by setting
   `committed` before the first attempt returns an error of that kind. Not
   pursued.

**When the drop's commit fails.** Swallowed (`let _ =`, `:364`). It is
reported nowhere: the user sees the command's own refusal only. The chain
is as the failed append left it: nothing (case 3), or a torn tail the next
lock truncates and queues again (a failure at 11.21 step 2). The decisions
entry says so; the design's 3.1 covers both states. A diagnostic would need
a channel the Core does not have; P8's CLI could print one if `release`
were the only exit, which it is not. Acceptable.

**During a panic.** `std::thread::panicking()` returns early (`:361`);
`Lock`'s `Drop` removes the lock file; the queue is lost. A panic in `tm`
is a crash for 3.1's purposes, and appending from a panicking thread would
risk a second panic in `Drop` (an abort). Right as written; item 75's
"every error path" could say "and not a panic, which is a crash" in six
words.

**Callers.** None lost the ability. Every caller already held a
`&OwnerCap`: `status` and `audit` take `cap` (section 9's `read_in` row:
"`OwnerCap` from the calling command"; `audit` writes one event);
`lock.break` builds its `Locked` through the same constructor with its
`cap`. The 25 sites changed from `core.lock(|_, _| {})` to `core.lock(cap,
|_, _| {})` and nothing else [Certain, diff].

### m8. The walk

`rebuild_into_side_file` (`index/mod.rs:272-307`), with the old file
`index.sqlite` open on `index` and idle (`sync` rolled back its transaction
before calling `rebuild`):

1. `side_path` draws a 12-hex suffix; `remove_db_files(&side)` is a no-op.
   Crash: nothing changed.
2. `Index::open(&side)` creates the side file; the schema; `carry_kept_tables`
   attaches the old file read-only and copies `stat_cache` and `spans` in one
   transaction under the default (DELETE) journal, synced. Crash: old file
   intact; side file left (n8).
3. `PRAGMA journal_mode = MEMORY; synchronous = OFF` on the side file only;
   `fold_after` replays from the first segment, one transaction per batch.
   Crash: old file intact; side file left, possibly corrupt, never opened by
   anyone. A fold error removes the side file and returns.
4. `synchronous = FULL; journal_mode = DELETE`; the block ends and `fresh`
   closes. `fsync_path(&side)` opens the file and `sync_all`s it, which
   flushes every dirty page of the inode. Crash before the fsync: old file
   intact, side file left.
5. The old file's `-journal`, `-wal`, `-shm` are removed. `Index::open`
   (`tm-index/src/lib.rs:169-180`) sets no journal mode, so the old file is
   in DELETE mode and, idle, has no companion; the removal is a no-op in
   practice and is right in order: a stale `-journal` beside the new file
   would be rolled into it by the next open, as the comment says. Crash in
   the two syscalls between step 5 and 6: old file intact.
6. `rename(side, path)`: atomic. Crash before: old; after: new.
7. `fsync_path(dir)` on the parent: the directory is synced after the
   rename, as 11.21 step 3 does for `HEAD` [Certain, `:302-304`]. 3.4's
   sentence says "syncs the file"; the code syncs both.
8. `*index = Index::open(path)?`: the old connection's unlinked inode is
   dropped and the new file is open. A failure here returns an error with
   the new index in place; the next command opens it.

The old index stays in place until step 6 at every step. A side file left by
a crash is neither removed nor reused (n8). The in-memory path
(`rebuild_in_place`) is unchanged and tests only. The test writes a
`stat_cache` row, a `spans` row, and a stale `files` row, rebuilds from an
empty record, and checks the first two survive, the third is gone, the
integrity check passes, no `rebuild` file remains, and `index.path()` is the
same path [Certain, read; not run].

### Codes

The builder's list (the 2026-11-28 m1 and m2 entry) was checked against the
code and the rows. The four new codes each have a catalog row, an
`errors.md` row, and a section 9 mention stating the condition [Certain]:
`E8104` (section 9 `apply`, 11.15, item 74), `E2010` and `E2011` (section 9
`project.init`, item 73), `E3007` (the five `file.*` rows and the
read-interface row). The three borderline uses:

- **`E2004` for no project file and no binding.** The catalog row is
  "binding missing". No binding with a project file present: the row's
  words exactly. No `.toulmin/project.json` (`project.rs:297-305`): a
  repository bound to no record, which the words cover and no sentence
  states; OQ6 names the ID disagreement, item 73 names the cross-check. The
  builder reported it. A clause in item 73 ("a repository with no project
  file is unbound: `E2004`, the message says `tm init`") closes it (n10).
- **`E6001` for `table.spec` on a version-less or tracked file, and for
  `files.rows` on a table with no parse spec.** The row is "version not
  citable" and 6.3 defines citable as registered, with a version, not
  retired; `citable()` (`ops/mod.rs:826-845`) returns `E6001` for the same
  two states by name, so the condition is the row's. What is missing is the
  listing: section 9's `table.spec` row and the read-interface row name no
  `E6001` (n10). For `files.rows` with no spec the entry rests on
  `claim.add`'s Permission column, which is another row; the read row
  should carry it.
- **The unreachable guards.** `file_register.rs:168` ("a first version
  always exists"), `file_hash.rs:93` ("no version and no change"),
  `apply.rs:106` (an outcome the validator accepted). No condition occurs,
  so no row can state one; the question is what a user would see if one
  did, and a catalog code promises a documented condition. An
  `unreachable!` with the reason, or `E2103`-style "internal" wording, is
  more honest (n11). Not a defect.

No other code in the diff returns for a condition its row does not state
[Certain, every `Code::E` in the diff read against the catalog].

### Design before code

[Certain, `git log --reverse`] Every design and decisions commit is dated
2026-11-28 and precedes its code commit of 2026-11-29: 9117b87 before
9b82fd4 (M1); bdcbbba before bdde15f (M2); 80b4228 before 3ad6d0d (codes);
8b6eb7d before d9299b6 (m4); ac3f0ad before f2281e7 (m7); f7d481f and
5b31a0d before 0fa3231 (m8); 3c31c57 before f1d90fd (n7) and 3193c03 (n1,
n2); db69dc9 before 4090ab6 (n3); 9157fe4 before 19c2c4f (n5); the m3 code
(2253bc2) needed no design edit (11.18.2 already said it); fb28c78,
8aeedbd, 7b74e28, 8ac8a71 are design-only. The one commit outside the list,
80c5f93, has no design dependency and no log entry (n9). `docs/spec/` was
regenerated in the same commits as the design (the `claims.md`,
`formats.md`, `record.md` hunks mirror 7.3, 11.12, 11.15, 11.17, 3.1, 3.4).

### Conformance, the view, the CLI

[Certain] `git diff --stat dc8ce89..HEAD -- conformance` is empty. There is
no `crates/tm-core/src/view/`, and the workspace's crates are the ten of
the review (`tm-checker` to `tm-record`), no `tm-cli`.

### Tests

Not run here, per the request. The owner reports: workspace tests, clippy,
the index bench under 60 s, and CI passed. Recorded as reported by the
owner. The decisions entries say which tests were written and not run in
the sandbox (every `tm-core` test binary links DuckDB) and that
`cargo test -p tm-index` and `-p tm-formats` ran there.

## Builder prompt

Ready to send:

> Follow-ups from reviews/2026-11-28-p7-core-reaudit.md (merge; one Minor,
> four Nits). Design first where a sentence is owed, one decisions.md
> entry per item, in the same commit as its code.
>
> 1. m9: `Locked::new` (`ops/mod.rs:259-271`) runs `index::sync` and
>    `read_in` before the `Locked` exists, so a failure of either after
>    `Record::lock` drops the bare `Lock` and loses the queued events. Build
>    the `Locked` first (`committed: false`) and run both steps through it,
>    so the error path drops a `Locked` whose `Drop` appends the queue.
>    Test: a torn tail, the index made unwritable after `Fixture::init`,
>    `Core::lock` fails, and `chain.torn_tail_truncated` is on the chain.
>    Add to item 75 that a panic is a crash and not an error path.
> 2. n8: a side file left by a crash or by an error before the fold is
>    never removed. Remove it on every error path of
>    `rebuild_into_side_file`, and sweep `index.sqlite.rebuild-*` in
>    `index::open` (or report them from `tm doctor`); say which in 3.4.
> 3. n9: log 80c5f93 (the lock's wait budget runs from the first read of
>    the holder) in decisions.md: what, why (the NFS CI failure), and that
>    3.1's two-reads rule is unchanged.
> 4. n10: list `E6001` in section 9's `table.spec` row (no version, or
>    tracked) and in the read-interface row (`files.rows` on a table with
>    no parse spec); add to item 73 that a repository with no
>    `.toulmin/project.json` is `E2004` with the `tm init` message.
> 5. n11: replace the three unreachable catalog codes
>    (`file_register.rs:168`, `file_hash.rs:93`, `apply.rs:106`) with
>    `unreachable!` carrying the reason, or an internal-error wording that
>    names no user condition; the owner picks.
>
> Do not run `cargo test -p tm-core` in the sandbox (DuckDB); say what you
> could not run. Do not touch `conformance/`.

## Addendum

Reviewer session, 2026-12-01. Scope: the eight commits after this re-audit,
`bdb98d6..HEAD` (aada50a to 6add0f2), against the owner's rulings on m9, n8,
n9, n10, n11, and the index bench. Per the request I ran no tests, no
build, and no bench; the owner reports the workspace tests, clippy, and CI
passed, and that is recorded here **as reported by the owner**. What I ran
was `git log`, `git show`, `git diff`, greps, and `scripts/ci/spec-drift.sh`
(a document check, not a test; see the spec line below).

- **m9, fixed as ruled.** [Certain] `Core::lock` (`ops/mod.rs:180-189`) is
  `record.lock(..)?` then `Locked::new(self, cap, lock)` with nothing between;
  `Locked::new` (`:262-282`) builds the `Locked` (`committed: false`, an
  empty `ReadIn`) as its first statement, and `index::sync` and `read_in`
  run through it, so each `?` drops a `Locked`, whose `Drop` (`:374-384`)
  calls `commit_queued_alone`; `lock.break` (`ops/lock.rs:29-31`) has only an
  infallible `taken_over().cloned()` between the Record's lock and the same
  constructor. Two tests in `locked_tests.rs:104-158` (index `head` dropped;
  a `#[cfg(test)]` read-in hook) count the event on the Record, not the
  index (`testutil.rs:63-71`), so the first test's broken index does not
  mask the result. Item 75 (aada50a) now names both steps and calls a panic a
  crash. Written, not run (DuckDB). One path remains, inside the Record, not
  the Core: n12 below.
- **n8, fixed as ruled.** [Certain] `rebuild_into_side_file`
  (`index/mod.rs:311-357`) sweeps `<index>.rebuild-*` only when its
  `MainLock` is `Held`; the three `Held` callers are `Locked::new`,
  `Locked::commit`, and `claim_add::allocate`, each on a `Locked` whose
  `lock` is `Some`, so the lock is held first; the `NotHeld` callers are
  `Core::with_project`, `project_init::attach`, and the bench example. Every
  failure before the rename, and a failed rename, remove the side file
  (`:321-348`). 3.4 and `docs/spec/record.md` (3f8d643) state it. Can the
  sweep delete a side file another live process is writing? Yes, in one
  case: another command's rebuild on open, outside the lock (3.4's
  integrity or missing-head case). The decisions entry (15abcee) says so and
  accepts it; the other rebuild fails at its `fsync_path(&side)` (the path is
  gone; the fd writes to an unlinked inode) with the old index intact, and
  that command reports an I/O error. 3.4 does not say this: n13 below.
- **n9, done as ruled.** [Certain] 6e972d7's entry says what 80c5f93 changed,
  why (the NFS `paused_holder_is_fenced_out_nfs` failure), and that 3.1's
  two-reads rule stands; the code it describes is what `lock.rs:388-440`
  does today (one `Instant::now()` per poll, `start` and `since` from the
  first read), and `LockOptions::wait`'s doc (`lock.rs:30-33`) says where the
  wait is measured from.
- **n10, done as ruled.** [Certain] 588234d: section 9's `table.spec` row and
  the read-interface row list `E6001` with the condition; item 73 says a
  repository with no `.toulmin/project.json` is `E2004` with the `tm init`
  message, which `project.rs:301` prints. Decisions entry present. The
  catalog and `docs/errors.md` are untouched in the range.
- **n11, declined as ruled.** [Certain] f535ebc: the three guards keep their
  codes; each comment names the earlier check, and the checks are as
  stated: `Version::next` (`tm-files/src/version.rs:297-308`) returns `None`
  only when `previous` is `Some`, so `file_register.rs` (`previous` is
  `None`) never sees it and `file_hash.rs`'s no-change branch always has
  `previous`; `REVIEW_OUTCOMES` (`action_file.rs:30`) and
  `ReviewOutcome::parse` (`tm-claims/src/reviews.rs:39-46`) are the same three
  strings. Decisions entry present.
- **Bench, the design.** [Certain] Five places: 3.4 (`:307`) states the
  budget and names no place; the Risks row (`:1273`) says "measured in CI on a
  generated chain"; the Verification Plan row (`:1399`) says "CI on a
  generated chain" with the target "on a laptop-class disk"; the budget
  table (`:1623`) says "on the CI runner class named in the script"; the P7
  phase row (`:1452`) names `scripts/ci/bench-index.sh`. Every place that
  names a method names CI, and the script names the runner class
  (`ubuntu-24.04`, 4 vCPU) and says the laptop-class disk is the reference
  the runner's SSD meets. The owner's reading is the design's. The host VM is
  not characterised in the entry (disk class, vCPU), so nothing says whether
  it is laptop-class; its generation ran 3.8 times slower than CI's and its
  rebuild 2.4 times, which fits a slower machine overall, not a slower disk
  alone. Not a design question for P7: the P8 row is where the figure goes.
- **Bench, the gate.** [Certain] The `bench-index` job (`ci.yml:333-342`) has
  no `continue-on-error` and no `if`; the script runs under
  `set -euo pipefail`, its only no-op guard is the example's absence (present
  since P7), and it exits 1 over the limit (`bench-index.sh:36-37`). One
  qualification: the workflow's triggers (`ci.yml:15-21`) are `push` to
  `main`, `pull_request` to `main`, the weekly schedule, and
  `workflow_dispatch`, so a push to `p7-core` runs no job; the run the entry
  cites (46549957643 at f535ebc) was therefore a dispatch or a pull request
  to `main`. I could not check which: no `gh` in the sandbox, and the remote
  is a local path. The job is a real gate on `main` and on every pull request
  into it; on a phase branch it runs only when asked.
- **Bench, the P8 row.** [Certain] `runbook-to-p1.md:157` names the five
  phases to time, the `TM_BENCH_CHAIN` directory reuse, the figures and
  their commit and run, and the threshold (reduce the cost only if CI's
  margin falls below 25 percent; 54 percent now, which the figures give:
  1 - 27.35/60). Enough to act on. The decisions entry (6add0f2) carries the
  same, both figure sets, the pragmas in force, and the unmeasured cause.
- **Design before code.** [Certain, `git log --reverse`] aada50a (item 75,
  20:18:57) before 40ed842 (20:20:19); 3f8d643 (3.4, 20:20:32) before
  15abcee (20:22:02). 588234d, 6e972d7, and 6add0f2 are documents only;
  f535ebc adds comments and a decisions entry and depends on no design edit.
- **Spec mirror.** [Certain] `scripts/ci/spec-drift.sh`: the four `docs/spec/`
  files match their sections (record.md carries the new 3.4 sentences). Its
  last check, `docs/errors.md` against the build's output, did not run here
  (it needs `TM_ERRORS_OUT` from a build); `docs/errors.md` is not in the
  range's diff.
- **Files touched since the re-audit.** [Certain, `git diff --stat
  bdb98d6..HEAD`] Fourteen, each explained by a ruling: `ops/mod.rs`,
  `ops/locked_tests.rs`, `ops/read_in.rs` (m9); `index/mod.rs` (m9's
  `pub(crate)` and n8); `examples/index-rebuild.rs`, `ops/claim_add.rs`,
  `ops/project_init.rs` (n8's `MainLock` argument, nothing else); `ops/apply.rs`,
  `ops/file_hash.rs`, `ops/file_register.rs` (n11 comments only);
  `docs/decisions.md` (six entries); `docs/design/toulmin_v1_design.md`
  (item 75, 3.4, section 9 rows, item 73); `docs/spec/record.md` (3.4 mirror);
  `docs/design/runbook-to-p1.md` (the P8 row). None unexplained.
- **Conformance.** [Certain] `git diff --stat dc8ce89..HEAD -- conformance`
  is empty.
- **Tests.** Not run here, per the request. The owner reports the workspace
  tests, clippy, and CI passed; recorded as reported by the owner. The m9
  and n8 tests are written and, per their decisions entries, not run in the
  sandbox (DuckDB); `cargo check --all-targets` and `cargo fmt --check` ran
  there.

### New, neither blocking

- **n12 (Nit).** [Certain] `Record::finish_lock` (`tm-record/src/lock.rs:
  524-549`) has one fallible step after the epoch write and the truncation:
  the heartbeat thread's `spawn(..).map_err(cleanup)?`. On that failure
  (`EAGAIN`: thread or memory limit) `cleanup` removes the lock file, no
  `Lock` and no `Locked` exists, and the truncation and the epoch increment
  are recorded by nothing. This is the one path left between the Record's
  truncation and a value whose drop commits the queue; it is in the Record,
  not the Core, and the m9 ruling did not reach it. Resource exhaustion at
  that instant is as rare as a crash and item 75's wording ("a panic is a
  crash") nearly covers it, but it is an error return, not a panic. Fix for
  P8, two choices: spawn the heartbeat thread before the `HEAD` write (the
  lock file already holds the holder, so the heartbeat may start; `cleanup`
  then also stops the thread), or add to 3.1 or item 75 that a failure to
  start the heartbeat is treated as a crash.
- **n13 (Nit).** [Certain] 3.4's new sentence gives the reason the open-time
  rebuild does not sweep ("another command may be writing one") but does not
  say that the locked sweep can still unlink the side file of an open-time
  rebuild in progress, or what follows (that rebuild fails at its sync with
  the old index intact; the command reports an I/O error; the next command
  rebuilds). The decisions entry says both. One clause in 3.4, mirrored into
  `docs/spec/record.md`.

### Verdict

**Merge.** m9, n8, n9, n10 are closed as ruled; n11 is declined as ruled with
the comments in place; the bench ruling matches the design's five sentences
and the CI job is an unconditional, failing gate within a workflow that runs
on `main` and on pull requests into it. The two new Nits (n12, n13) are a
Record-side path resource exhaustion alone reaches and one missing clause in
3.4; neither blocks.

### Builder prompt

Ready to send:

> Follow-ups from the 2026-12-01 addendum to
> reviews/2026-11-28-p7-core-reaudit.md (merge; two Nits). Design first,
> one decisions.md entry per item, in the same commit as its code.
>
> 1. n12: `Record::finish_lock` (`tm-record/src/lock.rs`) spawns the
>    heartbeat thread after the `HEAD` write and `truncate_torn_tail`; a
>    spawn failure runs `cleanup`, removes the lock file, and loses both
>    facts. Either spawn the thread before the `HEAD` write (and make
>    `cleanup` stop it), or add to 3.1 or item 75 that a failure to start
>    the heartbeat is a crash, not an error path. Owner picks.
> 2. n13: add to 3.4, mirrored in `docs/spec/record.md`, that a rebuild
>    under the lock can remove the side file of an open-time rebuild in
>    progress, which then fails at its sync with the old index intact and
>    is retried by the next command (the words of the 15abcee decisions
>    entry).
>
> Do not run `cargo test -p tm-core` in the sandbox (DuckDB); say what you
> could not run. Do not touch `conformance/`.

//! The index (item 76; 3.4; 11.17): one SQLite file per machine and
//! project, rebuildable from the main chain, never the source of truth.
//!
//! `mod.rs` opens the database, creates the 11.17 schema, and hands
//! `tm-index`'s `IndexTx` to the folds; `apply.rs` folds events (each
//! library's fold writes its own tables, the Core writes `head`, `events`,
//! `opaque_events`, `settings`, and `audits`); `locate.rs` resolves the
//! path (3.4), runs `PRAGMA integrity_check`, and decides when a rebuild
//! is due. A full rebuild replays from the first segment into a side file
//! that carries only `stat_cache` and `spans` across, then renames it over
//! the index (3.4).

pub mod apply;
pub mod locate;

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use tm_index::{Index, IndexTx, Param};
use tm_record::{Position, Record, StoredEvent};

use crate::{Code, Error, Result};

/// The 11.17 `schema.sql` text, byte for byte the design's code block.
pub const SCHEMA_SQL: &str = include_str!("schema.sql");

/// The stat cache table (3.4; 11.17's prose), in the same database and
/// never dropped.
pub const STAT_CACHE_SQL: &str = "CREATE TABLE IF NOT EXISTS stat_cache (path TEXT PRIMARY KEY, \
    snapshot TEXT, fingerprint TEXT, confirmed_at TEXT);";

/// The Core's index schema version (`head.schema_version`, 11.17).
pub const SCHEMA_VERSION: u64 = 1;

/// The tables a rebuild keeps (11.17).
pub const KEPT_ON_REBUILD: &[&str] = &["stat_cache", "spans"];

/// Whether the caller holds the main-chain lock (3.1). A rebuild under
/// the lock first removes the side files earlier runs left behind; one
/// outside it (`Core::open`) leaves them, since another command may be
/// writing one (3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainLock {
    /// The caller holds the main-chain lock.
    Held,
    /// The caller does not.
    NotHeld,
}

/// Every table 11.17 creates, in schema order.
#[must_use]
pub fn tables() -> Vec<String> {
    SCHEMA_SQL
        .split(';')
        .filter_map(|stmt| {
            let s = stmt.trim_start();
            s.strip_prefix("CREATE TABLE ")
                .and_then(|r| r.split_whitespace().next())
                .map(str::to_owned)
        })
        .collect()
}

/// `CREATE TABLE IF NOT EXISTS` for every statement of the schema, so the
/// kept tables survive a rebuild and a first open creates everything.
pub(crate) fn schema_if_not_exists() -> String {
    let mut out = String::new();
    for stmt in SCHEMA_SQL.split(';') {
        let s = stmt.trim();
        if s.is_empty() {
            continue;
        }
        let s = s
            .strip_prefix("CREATE TABLE ")
            .map(|r| format!("CREATE TABLE IF NOT EXISTS {r}"))
            .or_else(|| {
                s.strip_prefix("CREATE INDEX ")
                    .map(|r| format!("CREATE INDEX IF NOT EXISTS {r}"))
            })
            .unwrap_or_else(|| s.to_owned());
        out.push_str(&s);
        out.push_str(";\n");
    }
    out.push_str(STAT_CACHE_SQL);
    out.push('\n');
    out
}

/// Open (or create) the index at `path`, create any missing table, and
/// check its integrity; a database that fails the check is removed and
/// recreated empty, which the next [`sync`] fills (3.4).
///
/// # Errors
/// `Error::Index`; `Error::Io` when the directory cannot be created.
pub fn open(path: &Path) -> Result<Index> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    let index = Index::open(path)?;
    // Only a database SQLite calls corrupt (or not a database) is dropped
    // and recreated; a busy, locked or unreadable one is an error, since
    // recreating it would lose the stat cache and the spans for nothing.
    let ok = match index.integrity_ok() {
        Ok(ok) => ok,
        Err(tm_index::Error::SqliteFailure(e, _))
            if matches!(
                e.code,
                tm_index::ErrorCode::DatabaseCorrupt | tm_index::ErrorCode::NotADatabase
            ) =>
        {
            false
        }
        Err(e) => return Err(e.into()),
    };
    let mut index = if ok {
        index
    } else {
        drop(index);
        let _ = std::fs::remove_file(path);
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut side = path.as_os_str().to_owned();
            side.push(suffix);
            let _ = std::fs::remove_file(side);
        }
        Index::open(path)?
    };
    // A head row of another schema version (or a `head` this binary cannot
    // read) means the tables may have another shape, on which the schema's
    // `CREATE INDEX IF NOT EXISTS` could fail: every rebuildable table is
    // dropped first and `sync` rebuilds. The kept tables are carried by
    // column name (`carry_kept_tables`).
    if !same_schema_version(&mut index)? {
        let mut drops = String::new();
        for t in tables() {
            if !KEPT_ON_REBUILD.contains(&t.as_str()) {
                let _ = writeln!(drops, "DROP TABLE IF EXISTS {t};");
            }
        }
        index.execute_batch(&drops)?;
    }
    index.execute_batch(&schema_if_not_exists())?;
    Ok(index)
}

/// True when the index's `head` row carries this binary's schema version;
/// false when it carries another, or there is no readable head row (an
/// empty database, or a `head` table of another shape).
fn same_schema_version(index: &mut Index) -> Result<bool> {
    let mut tx = index.begin()?;
    let version = tx
        .query_rows("SELECT schema_version FROM head LIMIT 1", &[])
        .ok()
        .and_then(|rows| rows.first().and_then(|r| r.get(0).as_u64()));
    tx.rollback()?;
    Ok(version == Some(SCHEMA_VERSION))
}

/// An in-memory index with the schema (tests and read-only commands with
/// no cache directory).
///
/// # Errors
/// `Error::Index`.
pub fn in_memory() -> Result<Index> {
    let index = Index::in_memory()?;
    index.execute_batch(&schema_if_not_exists())?;
    Ok(index)
}

/// What [`sync`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sync {
    /// The index was already at the chain's head.
    Current,
    /// New batches were folded.
    CaughtUp {
        /// Events folded.
        events: u64,
    },
    /// The index was rebuilt from the first segment.
    Rebuilt {
        /// Events folded.
        events: u64,
    },
}

/// Bring the index to the record's head: fold the batches after the
/// recorded head, or rebuild when the recorded head is not on the chain,
/// is ahead of it, or carries another schema version (3.4).
///
/// # Errors
/// `Error::Index`; `Error::Record` for a chain that does not read.
pub fn sync(index: &mut Index, record: &Record, lock: MainLock) -> Result<Sync> {
    let head = {
        let mut tx = index.begin()?;
        let h = tx.head("main")?;
        tx.rollback()?;
        h
    };
    let record_head = record.head()?;
    let Some(h) = head else {
        return Ok(Sync::Rebuilt {
            events: rebuild(index, record, lock)?,
        });
    };
    if h.schema_version != SCHEMA_VERSION || h.seq > record_head.seq {
        return Ok(Sync::Rebuilt {
            events: rebuild(index, record, lock)?,
        });
    }
    if h.seq == record_head.seq && h.last_id == record_head.last_id.as_str() {
        // HEAD names the event the index folded last, and an ID commits to
        // the whole chain before it: current, with no segment read.
        return Ok(Sync::Current);
    }
    if h.seq == 0 {
        // Nothing folded yet, nothing to check.
        let n = fold_after(index, record, None)?;
        return Ok(if n == 0 {
            Sync::Current
        } else {
            Sync::CaughtUp { events: n }
        });
    }
    let position = Position {
        segment: h.segment.unwrap_or(1),
        offset: h.offset.unwrap_or(0),
    };
    let on_chain = record
        .read_at(position)
        .is_ok_and(|e| e.id().as_str() == h.last_id);
    if !on_chain {
        return Ok(Sync::Rebuilt {
            events: rebuild(index, record, lock)?,
        });
    }
    if h.seq == record_head.seq {
        return Ok(Sync::Current);
    }
    Ok(Sync::CaughtUp {
        events: fold_after(index, record, Some(position))?,
    })
}

/// The time each phase of a rebuild took (item 76; runbook section 6), so
/// the per-event cost can be read off: the scan and the fold run in one
/// pass that interleaves them, and are measured apart by timing the reads
/// and the statements separately.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Phases {
    /// Carrying `stat_cache` and `spans` into the side file (zero in place).
    pub carry: Duration,
    /// Reading the record: the scan's reads and line parses.
    pub scan: Duration,
    /// The folds: each batch's statements and its transaction.
    pub fold: Duration,
    /// Syncing the side file (zero in place).
    pub sync: Duration,
    /// Renaming the side file over the index and syncing the directory
    /// (zero in place).
    pub rename: Duration,
}

impl Phases {
    /// One line for a report: each phase in seconds.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "carry {:.2}s, scan {:.2}s, fold {:.2}s, sync {:.2}s, rename {:.2}s",
            self.carry.as_secs_f64(),
            self.scan.as_secs_f64(),
            self.fold.as_secs_f64(),
            self.sync.as_secs_f64(),
            self.rename.as_secs_f64()
        )
    }
}

/// What a timed rebuild did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rebuilt {
    /// Events folded.
    pub events: u64,
    /// The time of each phase.
    pub phases: Phases,
}

/// Rebuild the index from the first segment (3.4; 11.17). Returns the
/// number of events folded; [`rebuild_timed`] also returns the phase times.
///
/// An index on disk is never rebuilt in place: the replay goes into a side
/// file beside it (`index.sqlite.rebuild-<random>`) that carries
/// `stat_cache` and `spans` across from the old file, with the journal in
/// memory and `synchronous` off, since nothing reads the side file until it
/// is complete; the side file is then synced and renamed over the index, so
/// a crash at any point leaves the old index in place, and `index` is
/// reopened on the new file. A rebuild under the main-chain lock first
/// removes the side files earlier runs left behind, and a rebuild that
/// fails before its rename removes its own (3.4). An in-memory index
/// replays in place.
///
/// # Errors
/// `Error::Index`; `Error::Record`; `Error::Io` for the side file.
pub fn rebuild(index: &mut Index, record: &Record, lock: MainLock) -> Result<u64> {
    Ok(rebuild_timed(index, record, lock)?.events)
}

/// [`rebuild`], with the time of each phase (item 76).
///
/// # Errors
/// As [`rebuild`].
pub fn rebuild_timed(index: &mut Index, record: &Record, lock: MainLock) -> Result<Rebuilt> {
    let mut phases = Phases::default();
    let events = match index.path().map(Path::to_path_buf) {
        Some(path) => rebuild_into_side_file(index, &path, record, lock, &mut phases)?,
        None => rebuild_in_place(index, record, &mut phases)?,
    };
    Ok(Rebuilt { events, phases })
}

/// The in-memory case: drop every rebuildable table and replay.
fn rebuild_in_place(index: &mut Index, record: &Record, phases: &mut Phases) -> Result<u64> {
    let mut drops = String::new();
    for t in tables() {
        if !KEPT_ON_REBUILD.contains(&t.as_str()) {
            let _ = writeln!(drops, "DROP TABLE IF EXISTS {t};");
        }
    }
    index.execute_batch(&drops)?;
    index.execute_batch(&schema_if_not_exists())?;
    fold_after_timed(index, record, None, phases)
}

/// The side file's path: `<index>.rebuild-<random>`.
fn side_path(path: &Path) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(
        ".rebuild-{}",
        &tm_fsfacts::racy::random_hex()[..12]
    ));
    std::path::PathBuf::from(name)
}

/// Remove every `<index>.rebuild-*` beside `path` (3.4): the side files,
/// and their SQLite companions, that earlier runs left behind. Only under
/// the main-chain lock, so no locked rebuild is writing one; a failure to
/// read the directory or remove a file leaves it for the next rebuild.
fn remove_stale_side_files(path: &Path) {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let mut prefix = name.to_owned();
    prefix.push(".rebuild-");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .as_encoded_bytes()
            .starts_with(prefix.as_encoded_bytes())
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Remove a database file and SQLite's companions beside it.
fn remove_db_files(path: &Path) {
    let _ = std::fs::remove_file(path);
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut side = path.as_os_str().to_owned();
        side.push(suffix);
        let _ = std::fs::remove_file(side);
    }
}

/// Copy the kept tables (11.17: `stat_cache`, `spans`) from the old file
/// into `fresh`, through `ATTACH`; a table the old file lacks is skipped.
fn carry_kept_tables(fresh: &mut Index, old: &Path) -> Result<()> {
    let quoted = old.to_string_lossy().replace('\'', "''");
    fresh.execute_batch(&format!("ATTACH DATABASE '{quoted}' AS old;"))?;
    let copied = (|| -> Result<()> {
        let mut tx = fresh.begin()?;
        let present: Vec<String> = tx
            .query_rows(
                "SELECT name FROM old.sqlite_master WHERE type = 'table'",
                &[],
            )?
            .iter()
            .filter_map(|r| r.text(0).map(str::to_owned))
            .collect();
        for t in KEPT_ON_REBUILD {
            if !present.iter().any(|n| n == t) {
                continue;
            }
            // By the columns the two shapes share, so a kept table of an
            // older shape is carried as far as it can be; a row the new
            // shape cannot take (a NOT NULL column the old lacks, a key the
            // new shape refuses) is skipped rather than failing the rebuild
            // or losing the rest of the table.
            let columns = |tx: &mut IndexTx<'_>, schema: &str| -> Result<Vec<String>> {
                Ok(tx
                    .query_rows(&format!("PRAGMA {schema}.table_info({t})"), &[])?
                    .iter()
                    .filter_map(|r| r.text(1).map(str::to_owned))
                    .collect())
            };
            let old_cols = columns(&mut tx, "old")?;
            let shared: Vec<String> = columns(&mut tx, "main")?
                .into_iter()
                .filter(|c| old_cols.contains(c))
                .collect();
            if shared.is_empty() {
                continue;
            }
            let list = shared.join(", ");
            tx.execute(
                &format!("INSERT OR IGNORE INTO main.{t} ({list}) SELECT {list} FROM old.{t}"),
                &[],
            )?;
        }
        tx.commit()?;
        Ok(())
    })();
    fresh.execute_batch("DETACH DATABASE old;")?;
    copied
}

fn fsync_path(path: &Path) -> Result<()> {
    std::fs::File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(|e| Error::io(path, e))
}

fn rebuild_into_side_file(
    index: &mut Index,
    path: &Path,
    record: &Record,
    lock: MainLock,
    phases: &mut Phases,
) -> Result<u64> {
    if lock == MainLock::Held {
        remove_stale_side_files(path);
    }
    let side = side_path(path);
    remove_db_files(&side);
    // Every failure before the rename removes the side file; the old index
    // is intact throughout.
    let built = (|| -> Result<u64> {
        let mut fresh = Index::open(&side)?;
        fresh.execute_batch(&schema_if_not_exists())?;
        let started = Instant::now();
        carry_kept_tables(&mut fresh, path)?;
        phases.carry = started.elapsed();
        fresh.execute_batch("PRAGMA journal_mode = MEMORY; PRAGMA synchronous = OFF;")?;
        let folded = fold_after_timed(&mut fresh, record, None, phases)?;
        fresh.execute_batch("PRAGMA synchronous = FULL; PRAGMA journal_mode = DELETE;")?;
        Ok(folded)
    })();
    let built = built.and_then(|folded| {
        let started = Instant::now();
        let r = fsync_path(&side).map(|()| folded);
        phases.sync = started.elapsed();
        r
    });
    let folded = match built {
        Ok(n) => n,
        Err(e) => {
            remove_db_files(&side);
            return Err(e);
        }
    };
    // A hot journal of the old file would be rolled into the new one by the
    // next open; the old file is being replaced, companions included.
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut companion = path.as_os_str().to_owned();
        companion.push(suffix);
        let _ = std::fs::remove_file(companion);
    }
    let started = Instant::now();
    if let Err(e) = std::fs::rename(&side, path) {
        remove_db_files(&side);
        return Err(Error::io(&side, e));
    }
    if let Some(dir) = path.parent() {
        fsync_path(dir)?;
    }
    phases.rename = started.elapsed();
    // The old connection holds the unlinked inode; reopen on the new file.
    *index = Index::open(path)?;
    Ok(folded)
}

/// Fold every committed event after `after` (all of them for `None`),
/// one transaction per batch.
fn fold_after(index: &mut Index, record: &Record, after: Option<Position>) -> Result<u64> {
    fold_after_timed(index, record, after, &mut Phases::default())
}

/// [`fold_after`], adding the time of the record's reads to `phases.scan`
/// and the time of the folds to `phases.fold` (item 76).
fn fold_after_timed(
    index: &mut Index,
    record: &Record,
    after: Option<Position>,
    phases: &mut Phases,
) -> Result<u64> {
    let mut clock = Instant::now();
    let mut scan = match after {
        Some(p) => record.events_after(p)?,
        None => record.events()?,
    };
    let mut folded = 0u64;
    let mut batch: Vec<StoredEvent> = Vec::new();
    loop {
        let next = scan.next();
        phases.scan += clock.elapsed();
        clock = Instant::now();
        let Some(e) = next else { break };
        let e = e?;
        if batch.first().is_some_and(|f| f.batch != e.batch) {
            folded += apply_batch(index, &batch)?;
            batch.clear();
        }
        batch.push(e);
        phases.fold += clock.elapsed();
        clock = Instant::now();
    }
    if !batch.is_empty() {
        folded += apply_batch(index, &batch)?;
    }
    phases.fold += clock.elapsed();
    Ok(folded)
}

/// Fold one main-chain batch in one transaction (the 11.17 fold contract)
/// and move `head` to its last event.
///
/// # Errors
/// `Error::Index`; a fold's `E1002` on a line whose body does not
/// validate.
pub fn apply_batch(index: &mut Index, batch: &[StoredEvent]) -> Result<u64> {
    let Some(last) = batch.last() else {
        return Ok(0);
    };
    let mut tx = index.begin_write()?;
    let mut n = 0u64;
    for e in batch {
        if apply::fold_event(&mut tx, e)? {
            n += 1;
        }
    }
    write_head(&mut tx, last)?;
    tx.commit()?;
    Ok(n)
}

fn write_head(tx: &mut IndexTx<'_>, last: &StoredEvent) -> Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO head (chain, last_id, seq, segment, offset, batch, epoch, schema_version) \
         VALUES ('main', ?, ?, ?, ?, ?, ?, ?)",
        &[
            Param::from(last.id().as_str()),
            Param::from(last.seq),
            Param::from(last.position.segment),
            Param::from(last.position.offset),
            Param::from(last.batch),
            Param::from(last.epoch),
            Param::from(SCHEMA_VERSION),
        ],
    )?;
    Ok(())
}

/// Resolve an event ID to its position through the `events` table and
/// read it from the record (section 9's resolve-by-ID rule, item 37).
///
/// # Errors
/// `E2103` when the ID is not in the index, or the position does not hold
/// it; `Error::Index`.
pub fn read_event(tx: &mut IndexTx<'_>, record: &Record, id: &str) -> Result<StoredEvent> {
    let rows = tx.query_rows(
        "SELECT segment, offset FROM events WHERE id = ?",
        &[Param::from(id)],
    )?;
    let Some(row) = rows.first() else {
        return Err(Error::code(
            Code::E2103,
            format!("event {id} is not in the index; it is not on the chain"),
        ));
    };
    let position = Position {
        segment: row.get(0).as_u64().unwrap_or(1),
        offset: row.get(1).as_u64().unwrap_or(0),
    };
    let e = record.read_at(position)?;
    if e.id().as_str() != id {
        return Err(Error::code(
            Code::E2103,
            format!(
                "the index places {id} at segment {} offset {}, which holds {}",
                position.segment,
                position.offset,
                e.id()
            ),
        ));
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_is_the_design_block() {
        let design = std::fs::read_to_string(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/design/toulmin_v1_design.md"),
        )
        .unwrap();
        let start = design.find("#### 11.17 Index schema").unwrap();
        let rest = &design[start..];
        let sql = &rest[rest.find("```sql\n").unwrap() + 7..];
        assert_eq!(&sql[..sql.find("```").unwrap()], SCHEMA_SQL);
        let t = tables();
        assert!(t.contains(&"events".to_owned()) && t.contains(&"spans".to_owned()));
        let index = in_memory().unwrap();
        assert!(index.integrity_ok().unwrap());
    }

    /// m8 of the P7 core review: a rebuild on disk writes a side file,
    /// carries the kept tables across, and renames it over the index.
    #[test]
    fn a_rebuild_keeps_stat_cache_and_spans_and_leaves_no_side_file() {
        let tmp = tempfile::tempdir().unwrap();
        let record =
            Record::create(&tmp.path().join("record"), "p-1", "o-1", &crate::now_at()).unwrap();
        let path = tmp.path().join("cache").join("index.sqlite");
        let mut index = open(&path).unwrap();
        index
            .execute_batch(
                "INSERT INTO stat_cache (path, snapshot, fingerprint, confirmed_at) \
                 VALUES ('a.tsv', '{}', 'sha256:00', '2026-11-28T00:00:00Z'); \
                 INSERT INTO spans (report, ref, line, pos, sentence, inline_code, section_kind, attributes) \
                 VALUES ('T1', 'C1', 3, 0, 'A sentence', 0, NULL, '[]'); \
                 INSERT INTO files (file, kind, path, level) VALUES ('F9', 'input', 'stale.tsv', 'registered');",
            )
            .unwrap();
        let folded = rebuild(&mut index, &record, MainLock::Held).unwrap();
        assert_eq!(folded, 0, "an empty record folds nothing");
        let mut tx = index.begin().unwrap();
        let n = |tx: &mut IndexTx<'_>, sql: &str| {
            tx.query_rows(sql, &[]).unwrap()[0].get(0).as_u64().unwrap()
        };
        assert_eq!(n(&mut tx, "SELECT COUNT(*) FROM stat_cache"), 1);
        assert_eq!(n(&mut tx, "SELECT COUNT(*) FROM spans"), 1);
        assert_eq!(
            n(&mut tx, "SELECT COUNT(*) FROM files"),
            0,
            "rebuildable rows are gone"
        );
        tx.rollback().unwrap();
        assert!(index.integrity_ok().unwrap());
        assert_eq!(index.path(), Some(path.as_path()));
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains("rebuild"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        // A second open sees the new file.
        let again = open(&path).unwrap();
        assert!(again.integrity_ok().unwrap());
    }

    /// An index file of another schema version whose tables have another
    /// shape opens (the rebuildable tables are dropped first), `sync`
    /// rebuilds it, and a kept table of the old shape is carried by the
    /// columns the shapes share.
    #[test]
    fn another_schema_version_with_reshaped_tables_opens_and_rebuilds() {
        let tmp = tempfile::tempdir().unwrap();
        let record =
            Record::create(&tmp.path().join("record"), "p-1", "o-1", &crate::now_at()).unwrap();
        let path = tmp.path().join("cache").join("index.sqlite");
        let index = open(&path).unwrap();
        index
            .execute_batch(
                "DROP INDEX files_path; ALTER TABLE files RENAME COLUMN path TO location; \
                 ALTER TABLE spans ADD COLUMN extra TEXT; \
                 INSERT INTO spans (report, ref, line, pos, sentence, inline_code, section_kind, attributes, extra) \
                 VALUES ('T1', 'C1', 3, 0, 'A sentence', 0, NULL, '[]', 'old'); \
                 INSERT INTO head (chain, last_id, seq, segment, offset, batch, epoch, schema_version) \
                 VALUES ('main', 'sha256:00', 0, 1, 0, 0, 0, 999);",
            )
            .unwrap();
        drop(index);
        let mut index = open(&path).expect("another schema version opens");
        let synced = sync(&mut index, &record, MainLock::Held).unwrap();
        assert!(matches!(synced, Sync::Rebuilt { .. }), "{synced:?}");
        let mut tx = index.begin().unwrap();
        let spans = tx.query_rows("SELECT sentence FROM spans", &[]).unwrap();
        assert_eq!(
            spans.len(),
            1,
            "the kept row is carried by the shared columns"
        );
        assert_eq!(spans[0].text(0), Some("A sentence"));
        let cols = tx.query_rows("PRAGMA table_info(files)", &[]).unwrap();
        assert!(
            cols.iter().any(|r| r.text(1) == Some("path")),
            "files has this binary's shape again"
        );
        tx.rollback().unwrap();
    }

    /// Item 76 (P8): a timed rebuild reports its phases.
    #[test]
    fn a_timed_rebuild_reports_its_phases() {
        let tmp = tempfile::tempdir().unwrap();
        let record =
            Record::create(&tmp.path().join("record"), "p-1", "o-1", &crate::now_at()).unwrap();
        let mut index = in_memory().unwrap();
        let r = rebuild_timed(&mut index, &record, MainLock::NotHeld).unwrap();
        assert_eq!(r.events, 0);
        assert_eq!(
            r.phases.carry,
            Duration::ZERO,
            "nothing is carried in place"
        );
        let summary = r.phases.summary();
        for phase in ["carry", "scan", "fold", "sync", "rename"] {
            assert!(summary.contains(phase), "{summary}");
        }
        let path = tmp.path().join("cache").join("index.sqlite");
        let mut on_disk = open(&path).unwrap();
        let r = rebuild_timed(&mut on_disk, &record, MainLock::NotHeld).unwrap();
        assert_eq!(r.events, 0);
        assert!(r.phases.rename > Duration::ZERO || r.phases.sync > Duration::ZERO);
    }

    /// n8 of the P7 core re-audit: a rebuild under the lock removes the
    /// side files earlier runs left behind; one outside the lock leaves
    /// them.
    #[test]
    fn a_rebuild_under_the_lock_removes_stale_side_files() {
        let tmp = tempfile::tempdir().unwrap();
        let record =
            Record::create(&tmp.path().join("record"), "p-1", "o-1", &crate::now_at()).unwrap();
        let dir = tmp.path().join("cache");
        let path = dir.join("index.sqlite");
        let mut index = open(&path).unwrap();
        let stale = [
            dir.join("index.sqlite.rebuild-00000000dead"),
            dir.join("index.sqlite.rebuild-00000000dead-journal"),
        ];
        let other = dir.join("index.sqlite-other");
        for p in stale.iter().chain([&other]) {
            std::fs::write(p, b"left by a crash").unwrap();
        }
        rebuild(&mut index, &record, MainLock::NotHeld).unwrap();
        for p in &stale {
            assert!(
                p.exists(),
                "{}: left by a rebuild outside the lock",
                p.display()
            );
        }
        rebuild(&mut index, &record, MainLock::Held).unwrap();
        for p in &stale {
            assert!(!p.exists(), "{}: gone", p.display());
        }
        assert!(other.exists(), "only `.rebuild-*` is swept");
        assert!(index.integrity_ok().unwrap());
    }

    /// Full review row 16: each condition `sync` decides on, forced by
    /// editing the index's head row: no head, another schema version, a
    /// head ahead of the chain, and a head whose event is not at its
    /// position rebuild; a head equal to `HEAD` is current; a head on the
    /// chain but behind it catches up.
    #[test]
    fn sync_rebuilds_on_a_forged_head_and_catches_up_from_an_earlier_one() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("record");
        tm_record::gen_chain::bench(30, &dir);
        let record = Record::open(&dir).unwrap();
        let mut index = open(&tmp.path().join("cache").join("index.sqlite")).unwrap();
        let run = |index: &mut Index| sync(index, &record, MainLock::NotHeld).unwrap();
        assert_eq!(run(&mut index), Sync::Rebuilt { events: 30 }, "no head row");
        assert_eq!(run(&mut index), Sync::Current, "the head is HEAD");
        for (sql, why) in [
            (
                "UPDATE head SET schema_version = schema_version + 1 WHERE chain = 'main'",
                "another schema version",
            ),
            (
                "UPDATE head SET seq = seq + 1 WHERE chain = 'main'",
                "a head ahead of the chain",
            ),
            (
                "UPDATE head SET seq = seq - 1, last_id = 'sha256:' || printf('%064d', 0) \
                 WHERE chain = 'main'",
                "a head whose event is not at its position",
            ),
        ] {
            index.execute_batch(sql).unwrap();
            assert_eq!(run(&mut index), Sync::Rebuilt { events: 30 }, "{why}");
            assert_eq!(run(&mut index), Sync::Current, "{why}, then rebuilt");
        }
        index
            .execute_batch(
                "UPDATE head SET (last_id, seq, segment, offset) = \
                 (SELECT id, seq, segment, offset FROM events WHERE chain = 'main' \
                  ORDER BY seq DESC LIMIT 1 OFFSET 3) WHERE chain = 'main'",
            )
            .unwrap();
        let behind = run(&mut index);
        assert!(
            matches!(behind, Sync::CaughtUp { .. }),
            "a head three events behind catches up; got {behind:?}"
        );
        assert_eq!(run(&mut index), Sync::Current, "then current");
    }

    /// Full review row 16: an index file that fails SQLite's integrity
    /// check (here, not a database at all) is removed and recreated empty
    /// by `open`, with no head row, so the next `sync` rebuilds it.
    #[test]
    fn an_index_that_fails_its_integrity_check_is_recreated_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("cache").join("index.sqlite");
        let index = open(&path).unwrap();
        index
            .execute_batch(
                "INSERT INTO stat_cache (path, snapshot, fingerprint, confirmed_at) \
                 VALUES ('a.tsv', '{}', 'sha256:00', '2026-11-28T00:00:00Z');",
            )
            .unwrap();
        drop(index);
        std::fs::write(&path, vec![0xA5_u8; 8192]).unwrap();
        let mut index = open(&path).unwrap();
        assert!(index.integrity_ok().unwrap());
        let mut tx = index.begin().unwrap();
        assert!(tx.head("main").unwrap().is_none(), "no head row");
        let rows = tx
            .query_rows("SELECT COUNT(*) FROM stat_cache", &[])
            .unwrap();
        assert_eq!(rows[0].get(0).as_u64(), Some(0), "nothing survives");
        tx.rollback().unwrap();
    }
}

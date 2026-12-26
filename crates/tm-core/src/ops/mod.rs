//! The Core operations (section 9; item 74), one file per gate A row, and
//! the per-command context they share.
//!
//! [`Core`] is one command's view of a project: the open record, the index
//! brought to the chain's head, the resolved settings, and the detected
//! `src` facts. A locked command takes the lock through [`Core::lock`],
//! which runs read-in (gate A: the lock's own queued events), and commits
//! its events through [`Locked::commit`], which appends one batch and folds
//! it into the index. Every owner operation takes an `&OwnerCap` (rule 4).

pub mod apply;
pub mod audit;
pub mod claim_add;
pub mod claim_check;
pub mod claim_retract;
pub mod claim_review;
pub mod claim_supersede;
pub mod claim_update_text;
pub mod doctor;
pub mod file_attrs;
pub mod file_hash;
pub mod file_panels;
pub mod file_register;
pub mod lock;
#[cfg(test)]
mod locked_tests;
pub mod project_init;
pub mod read_in;
pub mod report_add;
pub mod report_check;
pub mod settings_set;
pub mod status;
pub mod table_spec;
pub mod view_export;

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use arrow::record_batch::RecordBatch;
use serde_json::Value;
use tm_files::parse_cache::ParseCache;
use tm_files::{Identity, Version};
use tm_formats::envelope::SourceKind;
use tm_formats::events::{Event, KnownEvent};
use tm_formats::id::{EventId, FileHandle, ReportHandle, VersionHandle};
use tm_formats::parse_spec::ParseSpec;
use tm_index::{Index, IndexTx, Param};
use tm_owner_cap::OwnerCap;
use tm_record::{Lock, LockHolder, Record};

use crate::actor::{Actor, Source};
use crate::batch::{self, Committed};
use crate::project::{Dirs, Project};
use crate::settings::Settings;
use crate::{Code, Error, Result, index};

/// One command's context.
pub struct Core {
    /// The project.
    pub project: Project,
    /// The index, at the chain's head when the command started.
    pub index: Index,
    /// The settings (11.19).
    pub settings: Settings,
    /// The D23 facts of this command.
    pub source: Source,
    /// The command's time, one `at` per batch (11.2).
    pub at: String,
    /// The working directory paths are given relative to, when not the
    /// repository root.
    pub cwd: Option<PathBuf>,
    /// Told who holds the main-chain lock and the time until a takeover is
    /// allowed, at each poll while [`Core::lock`] waits (3.1: a waiting
    /// command says who holds the lock). A no-op unless the front end sets
    /// it; the CLI sets its message at open.
    pub on_wait: fn(&LockHolder, Duration),
    /// Why the index could not be opened, when this Core runs on an
    /// in-memory one instead ([`Core::open_for_doctor`]); `None` otherwise.
    pub index_open_error: Option<String>,
}

impl Core {
    /// Open the project at `repo_root`, bring the index to the chain's
    /// head, load the settings, and detect the command's `src` facts.
    ///
    /// # Errors
    /// Item 73's codes; `E2003` when the cache root is not this user's own
    /// directory ([`Core::with_project`]); `Error::Index`; `Error::Record`.
    pub fn open(repo_root: &Path, dirs: Dirs, source: SourceKind) -> Result<Core> {
        let project = Project::open(repo_root, dirs)?;
        Core::with_project(project, source)
    }

    /// As [`Core::open`] without the open-time index catch-up (3.4), for
    /// `tm audit` (section 9's audit row; item 80): a rebuild replays the
    /// chain and would refuse a tampered one before the audit's own
    /// verification. The index is brought to the head by the lock, when
    /// the audit takes one; the settings read here are the index's as it
    /// stands ([`Core::reload_settings`] under the lock).
    ///
    /// # Errors
    /// Item 73's codes; `E2003` as for [`Core::open`]; `Error::Index`.
    pub fn open_unsynced(repo_root: &Path, dirs: Dirs, source: SourceKind) -> Result<Core> {
        let project = Project::open(repo_root, dirs)?;
        Core::with_project_synced(project, source, false)
    }

    /// As [`Core::open`] for an already resolved project. The cache root
    /// is made the user's own 0700 directory before the index is opened in
    /// it (the design's "Security and privacy").
    ///
    /// # Errors
    /// `E2003` when the cache root is not this user's own directory (or a
    /// link of this user's to one); `Error::Io` when it cannot be created
    /// or changed;
    /// `Error::Index`; `Error::Record`.
    pub fn with_project(project: Project, source: SourceKind) -> Result<Core> {
        Core::with_project_synced(project, source, true)
    }

    /// As [`Core::open_unsynced`] for `tm doctor` (section 9's doctor
    /// row): when the index cannot be opened (its directory unwritable,
    /// its file locked or unreadable), the Core runs on an in-memory
    /// index with default settings, so the doctor's report, which probes
    /// that directory, is printed instead of the open's error.
    ///
    /// # Errors
    /// Item 73's codes; `E2003`; `Error::Record`.
    pub fn open_for_doctor(repo_root: &Path, dirs: Dirs, source: SourceKind) -> Result<Core> {
        let project = Project::open(repo_root, dirs)?;
        Core::with_project_index(project, source, false, true)
    }

    fn with_project_synced(project: Project, source: SourceKind, sync: bool) -> Result<Core> {
        Core::with_project_index(project, source, sync, false)
    }

    fn with_project_index(
        project: Project,
        source: SourceKind,
        sync: bool,
        memory_on_failure: bool,
    ) -> Result<Core> {
        let root = &project.dirs.cache_root;
        match tm_fsfacts::probes::private_directory(root, crate::project::uid()) {
            Ok(None) => {}
            Ok(Some(why)) => {
                return Err(Error::code(
                    Code::E2003,
                    format!(
                        "the cache directory is not this user's own: {why}; set XDG_CACHE_HOME to a directory of your own"
                    ),
                ));
            }
            Err(e) => return Err(e.into()),
        }
        let mut index_open_error = None;
        let mut idx = match index::open(&project.index_path()) {
            Ok(idx) => idx,
            Err(e) if memory_on_failure => {
                index_open_error = Some(e.to_string());
                index::in_memory()?
            }
            Err(e) => return Err(e),
        };
        if sync {
            index::sync(&mut idx, &project.record, index::MainLock::NotHeld)?;
        }
        let settings = {
            let mut tx = idx.begin()?;
            let s = Settings::load(&mut tx)?;
            tx.rollback()?;
            s
        };
        let src = Source::detect(source, &settings.harness_env_vars());
        Ok(Core {
            project,
            index: idx,
            settings,
            source: src,
            at: crate::now_at(),
            cwd: None,
            on_wait: |_, _| {},
            index_open_error,
        })
    }

    /// Use a detected source other than the process's (tests, `tm apply`).
    #[must_use]
    pub fn with_source(mut self, source: Source) -> Core {
        self.source = source;
        self
    }

    /// The record.
    #[must_use]
    pub fn record(&self) -> &Record {
        &self.project.record
    }

    /// A read transaction over the index.
    ///
    /// # Errors
    /// `Error::Index`.
    pub fn tx(&mut self) -> Result<IndexTx<'_>> {
        Ok(self.index.begin()?)
    }

    /// Re-read the settings after a `settings.changed` was folded, or after
    /// a lock brought the index to the head for a Core opened with
    /// [`Core::open_unsynced`].
    ///
    /// # Errors
    /// `Error::Index`.
    pub fn reload_settings(&mut self) -> Result<()> {
        let mut tx = self.index.begin()?;
        self.settings = Settings::load(&mut tx)?;
        tx.rollback()?;
        Ok(())
    }

    /// The parse cache beside the index (item 48; item 76).
    #[must_use]
    pub fn parse_cache(&self) -> ParseCache {
        self.env().parse_cache()
    }

    /// The engine settings (11.19), the parse cache directory as the
    /// default temp directory.
    #[must_use]
    pub fn engine_settings(&self) -> tm_duckdb::EngineSettings {
        self.env().engine_settings()
    }

    /// The project and settings without the index: what the byte and
    /// table helpers need, usable while a transaction borrows the index.
    #[must_use]
    pub fn env(&self) -> Env<'_> {
        Env {
            project: &self.project,
            settings: &self.settings,
        }
    }

    /// The repository-relative form of a path the command was given.
    ///
    /// # Errors
    /// `E3001`.
    pub fn relative(&self, path: &Path) -> Result<String> {
        self.project.relative(path, self.cwd.as_deref())
    }

    /// Take the main-chain lock (3.1) with the settings' heartbeat and
    /// takeover, waiting for a live holder ([`Core::on_wait`] is told who
    /// holds it and the time until a takeover is allowed), and run read-in.
    /// `cap` is the command's capability: the [`Locked`] it returns writes
    /// the lock's queued events with it when the command is refused (item
    /// 75).
    ///
    /// # Errors
    /// `E2201`, `E2102`, `E2103`, `E2008`, `Error::Io` from the Record;
    /// `Error::Index` from the index catch-up; `E1002` from read-in.
    pub fn lock<'a>(&'a mut self, cap: &'a OwnerCap) -> Result<Locked<'a>> {
        let opts = self.settings.lock_options();
        let lock = self.project.record.lock(&opts, self.on_wait)?;
        Locked::new(self, cap, lock)
    }
}

/// The project and settings of a command, apart from its index, so a
/// helper can read bytes and tables while a transaction holds the index.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    /// The project.
    pub project: &'a Project,
    /// The settings.
    pub settings: &'a Settings,
}

impl Env<'_> {
    /// The parse cache beside the index (item 48; item 76).
    #[must_use]
    pub fn parse_cache(&self) -> ParseCache {
        ParseCache::new(self.project.parse_cache_dir())
    }

    /// The engine settings (11.19), the parse cache directory as the
    /// default temp directory.
    #[must_use]
    pub fn engine_settings(&self) -> tm_duckdb::EngineSettings {
        let dir = self.project.parse_cache_dir();
        let _ = std::fs::create_dir_all(&dir);
        self.settings.engine_settings(&dir)
    }
}

/// Split a command into its environment and its index, so a transaction
/// over the index and the byte helpers can be used together.
#[must_use]
pub fn split(core: &mut Core) -> (Env<'_>, &mut Index) {
    (
        Env {
            project: &core.project,
            settings: &core.settings,
        },
        &mut core.index,
    )
}

/// A command holding the lock.
///
/// The lock's queued events (a `chain.torn_tail_truncated`, a
/// `lock.taken_over`; 3.1) go first in the command's batch. A command that
/// writes no batch, because it was refused after acquisition or had nothing
/// to write, still puts them on the chain: [`Locked::release`] commits them
/// alone when nothing was committed, and so does dropping a `Locked` on an
/// error path, as `tm lock break` writes them (item 75).
pub struct Locked<'a> {
    /// The context.
    pub core: &'a mut Core,
    /// What read-in produced (gate A: nothing beyond the lock's queue).
    pub read_in: read_in::ReadIn,
    /// The lock; `None` once released.
    lock: Option<Lock>,
    /// The command's capability, for the queued events' own batch.
    cap: &'a OwnerCap,
    /// A batch was appended under this lock (so the queued events are on
    /// the chain), or there was nothing queued to write.
    committed: bool,
}

impl<'a> Locked<'a> {
    /// Hold `lock` for `cap`'s command, bring the index to the head
    /// (another writer may have appended before the lock was ours), and run
    /// read-in. The `Locked` exists before either step runs, so a failure
    /// of either drops a `Locked`, whose `Drop` commits the lock's queued
    /// events, and not a bare `Lock` (item 75; re-audit m9).
    ///
    /// # Errors
    /// `Error::Index`; `Error::Record`; `E1002` from read-in.
    pub(crate) fn new(core: &'a mut Core, cap: &'a OwnerCap, lock: Lock) -> Result<Locked<'a>> {
        let mut locked = Locked {
            core,
            read_in: read_in::ReadIn::default(),
            lock: Some(lock),
            cap,
            committed: false,
        };
        index::sync(
            &mut locked.core.index,
            &locked.core.project.record,
            index::MainLock::Held,
        )?;
        let Some(lock) = locked.lock.as_ref() else {
            unreachable!("the lock is taken only by `release`")
        };
        let queued = read_in::read_in(&mut *locked.core, lock)?;
        locked.read_in = queued;
        Ok(locked)
    }

    /// The lock.
    #[must_use]
    pub fn lock(&self) -> &Lock {
        self.lock
            .as_ref()
            .unwrap_or_else(|| unreachable!("the lock is taken only by `release`"))
    }

    /// Append `events` as one batch (the lock's queued events first) and
    /// fold it into the index. With nothing to write (no events, nothing
    /// queued) nothing is appended.
    ///
    /// # Errors
    /// The Record's append errors; `Error::Index`.
    pub fn commit(&mut self, actor: &Actor<'_>, events: &[KnownEvent]) -> Result<Committed> {
        let record = &self.core.project.record;
        // The queued events go with the first batch under this lock only.
        let include_queued = !self.committed;
        if events.is_empty() && (!include_queued || batch::queued(self.lock())?.is_empty()) {
            self.committed = true;
            return Ok(Committed {
                ids: Vec::new(),
                queued: 0,
                head: record.head()?,
            });
        }
        let owner_id = record.header().owner_id.clone();
        let committed = batch::commit(
            record,
            actor.cap(),
            self.lock(),
            &self.core.at,
            &actor.envelope_actor(&owner_id),
            &self.core.source.envelope_source(),
            events,
            include_queued,
        )?;
        // The batch is on the chain whatever the index does next.
        self.committed = true;
        index::sync(
            &mut self.core.index,
            &self.core.project.record,
            index::MainLock::Held,
        )?;
        Ok(committed)
    }

    /// The IDs [`Locked::commit`] would give `events` now (item 75): a
    /// `claim.checked` names its revision's ID before both are written.
    ///
    /// # Errors
    /// `E1002` from the envelope writer.
    pub fn preview_ids(&self, actor: &Actor<'_>, events: &[KnownEvent]) -> Result<Vec<EventId>> {
        let record = &self.core.project.record;
        let owner_id = record.header().owner_id.clone();
        batch::preview_ids(
            record,
            self.lock(),
            &self.core.at,
            &actor.envelope_actor(&owner_id),
            &self.core.source.envelope_source(),
            events,
            !self.committed,
        )
    }

    /// The lock's queued events as a batch of their own (3.1; item 75),
    /// when no batch was committed under this lock. A no-op when nothing
    /// is queued.
    fn commit_queued_alone(&mut self) -> Result<()> {
        if !self.committed {
            let actor = Actor::Owner(self.cap);
            self.commit(&actor, &[])?;
        }
        Ok(())
    }

    /// Release the lock, after putting the lock's queued events on the
    /// chain when no batch was committed under it.
    ///
    /// # Errors
    /// The Record's append errors; `Error::Index`; `Error::Io`.
    pub fn release(mut self) -> Result<()> {
        self.commit_queued_alone()?;
        if let Some(lock) = self.lock.take() {
            lock.release()?;
        }
        Ok(())
    }
}

impl Drop for Locked<'_> {
    /// A command refused after acquisition drops its `Locked` on the error
    /// path: the lock's queued events are committed alone before the lock
    /// goes (3.1; item 75). A failure here cannot be reported from a drop;
    /// the next locked command finds the chain as the failed append left
    /// it, which 3.1 already covers.
    fn drop(&mut self) {
        if self.lock.is_none() || std::thread::panicking() {
            return;
        }
        let _ = self.commit_queued_alone();
    }
}

// ----------------------------------------------------------- index readers

/// A `files` row (11.17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRow {
    /// The identity.
    pub identity: Identity,
    /// `files.restored`.
    pub restored: bool,
    /// The `file.registered` event, if registered.
    pub registered_event: Option<String>,
}

/// A `file_versions` row (11.17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRow {
    /// `F<n>@v<m>`.
    pub handle: VersionHandle,
    /// The fingerprint.
    pub fingerprint: EventId,
    /// `origin_kind`.
    pub origin_kind: String,
    /// `origin_run`.
    pub origin_run: Option<String>,
    /// `content_label`.
    pub content_label: Option<String>,
    /// `size`.
    pub size: u64,
    /// `kept_object`.
    pub kept_object: Option<String>,
    /// `fingerprint_only`.
    pub fingerprint_only: bool,
    /// `decompressed_fingerprint`.
    pub decompressed_fingerprint: Option<String>,
    /// The `file.version_added` event.
    pub event_id: String,
}

impl VersionRow {
    /// Bytes are kept (`file.kept` without `fingerprint_only`).
    #[must_use]
    pub fn bytes_kept(&self) -> bool {
        self.kept_object.is_some() && !self.fingerprint_only
    }

    /// The 6.2 kept state.
    #[must_use]
    pub fn kept(&self) -> tm_files::Kept {
        match (&self.kept_object, self.fingerprint_only) {
            (None, _) => tm_files::Kept::No,
            (Some(_), true) => tm_files::Kept::FingerprintOnly,
            (Some(_), false) => tm_files::Kept::Bytes,
        }
    }
}

const FILE_COLUMNS: &str = "file, kind, path, title, description, source, level, retired, restored, removable, agent_denied, registered_event";

fn file_row(r: &tm_index::Row) -> Option<FileRow> {
    let text = |i: usize| r.text(i).map(str::to_owned);
    let flag = |i: usize| r.int(i).unwrap_or(0) != 0;
    Some(FileRow {
        identity: Identity {
            file: FileHandle::parse(r.text(0)?)?,
            kind: match r.text(1)? {
                "input" => tm_files::Kind::Input,
                _ => return None,
            },
            path: text(2)?,
            title: text(3),
            description: text(4),
            source: text(5),
            level: match r.text(6)? {
                "registered" => tm_files::Level::Registered,
                _ => tm_files::Level::Tracked,
            },
            retired: flag(7),
            removable: flag(9),
            agent_denied: flag(10),
        },
        restored: flag(8),
        registered_event: text(11),
    })
}

/// Every `files` row, by handle number.
///
/// # Errors
/// `Error::Index`.
pub fn files(tx: &mut IndexTx<'_>) -> Result<Vec<FileRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {FILE_COLUMNS} FROM files ORDER BY CAST(substr(file, 2) AS INTEGER)"),
        &[],
    )?;
    Ok(rows.iter().filter_map(file_row).collect())
}

/// The `files` row for a handle.
///
/// # Errors
/// `Error::Index`.
pub fn file_by_handle(tx: &mut IndexTx<'_>, file: FileHandle) -> Result<Option<FileRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {FILE_COLUMNS} FROM files WHERE file = ?"),
        &[Param::from(file.to_string())],
    )?;
    Ok(rows.first().and_then(file_row))
}

/// The `files` row for a repository-relative path.
///
/// # Errors
/// `Error::Index`.
pub fn file_by_path(tx: &mut IndexTx<'_>, path: &str) -> Result<Option<FileRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {FILE_COLUMNS} FROM files WHERE path = ?"),
        &[Param::from(path)],
    )?;
    Ok(rows.first().and_then(file_row))
}

/// Resolve `F<n>` or a path to its `files` row.
///
/// # Errors
/// `E3007` when neither names a registered file; `Error::Index`.
pub fn file_by_handle_or_path(core: &mut Core, text: &str) -> Result<FileRow> {
    let rel = match FileHandle::parse(text) {
        Some(_) => None,
        None => core.relative(Path::new(text)).ok(),
    };
    let mut tx = core.tx()?;
    let row = match FileHandle::parse(text) {
        Some(h) => file_by_handle(&mut tx, h)?,
        None => match rel {
            Some(r) => file_by_path(&mut tx, &r)?,
            None => file_by_path(&mut tx, text)?,
        },
    };
    tx.rollback()?;
    row.ok_or_else(|| Error::code(Code::E3007, format!("{text} is not a registered file")))
}

const VERSION_COLUMNS: &str = "version, fingerprint, origin_kind, origin_run, content_label, size, kept_object, fingerprint_only, decompressed_fingerprint, event_id";

fn version_row(r: &tm_index::Row) -> Option<VersionRow> {
    let text = |i: usize| r.text(i).map(str::to_owned);
    Some(VersionRow {
        handle: VersionHandle::parse(r.text(0)?)?,
        fingerprint: EventId::parse(r.text(1)?)?,
        origin_kind: text(2)?,
        origin_run: text(3),
        content_label: text(4),
        size: r.get(5).as_u64().unwrap_or(0),
        kept_object: text(6),
        fingerprint_only: r.int(7).unwrap_or(0) != 0,
        decompressed_fingerprint: text(8),
        event_id: text(9)?,
    })
}

/// The versions of a file, by number.
///
/// # Errors
/// `Error::Index`.
pub fn versions_of(tx: &mut IndexTx<'_>, file: FileHandle) -> Result<Vec<VersionRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {VERSION_COLUMNS} FROM file_versions WHERE file = ? ORDER BY n"),
        &[Param::from(file.to_string())],
    )?;
    Ok(rows.iter().filter_map(version_row).collect())
}

/// One version's row.
///
/// # Errors
/// `Error::Index`.
pub fn version_by_handle(
    tx: &mut IndexTx<'_>,
    version: &VersionHandle,
) -> Result<Option<VersionRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {VERSION_COLUMNS} FROM file_versions WHERE version = ?"),
        &[Param::from(version.to_string())],
    )?;
    Ok(rows.first().and_then(version_row))
}

/// The latest version of a file.
///
/// # Errors
/// `Error::Index`.
pub fn latest_version(tx: &mut IndexTx<'_>, file: FileHandle) -> Result<Option<VersionRow>> {
    Ok(versions_of(tx, file)?.pop())
}

/// A file's parse spec and its fingerprint.
///
/// # Errors
/// `Error::Index`; `E3105` for a stored spec that does not read (never
/// from a chain the writer validated).
pub fn spec_of(tx: &mut IndexTx<'_>, file: FileHandle) -> Result<Option<(ParseSpec, EventId)>> {
    let rows = tx.query_rows(
        "SELECT spec, spec_fingerprint FROM parse_specs WHERE file = ?",
        &[Param::from(file.to_string())],
    )?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    let v: Value = serde_json::from_str(r.text(0).unwrap_or("null"))
        .map_err(|e| Error::code(Code::E3105, format!("stored spec: {e}")))?;
    let spec = ParseSpec::from_json(&v)?;
    let fp = EventId::parse(r.text(1).unwrap_or_default())
        .ok_or_else(|| Error::code(Code::E3105, "stored spec fingerprint"))?;
    Ok(Some((spec, fp)))
}

/// The panel names registered on a version.
///
/// # Errors
/// `Error::Index`.
pub fn panels_of(tx: &mut IndexTx<'_>, version: &VersionHandle) -> Result<Vec<String>> {
    let rows = tx.query_rows(
        "SELECT name FROM panels WHERE version = ? ORDER BY name",
        &[Param::from(version.to_string())],
    )?;
    Ok(rows
        .iter()
        .filter_map(|r| r.text(0).map(str::to_owned))
        .collect())
}

/// The next `F<n>`: one above the highest registered (11.16).
///
/// # Errors
/// `Error::Index`.
pub fn next_file_handle(tx: &mut IndexTx<'_>) -> Result<FileHandle> {
    let rows = tx.query_rows("SELECT file FROM files", &[])?;
    let max = rows
        .iter()
        .filter_map(|r| r.text(0).and_then(FileHandle::parse))
        .map(|h| h.0)
        .max()
        .unwrap_or(0);
    Ok(FileHandle(max + 1))
}

/// The next `T<n>` (11.16: the next number after the highest registered
/// report).
///
/// # Errors
/// `Error::Index`.
pub fn next_report_handle(tx: &mut IndexTx<'_>) -> Result<ReportHandle> {
    let rows = tx.query_rows("SELECT report FROM reports", &[])?;
    let max = rows
        .iter()
        .filter_map(|r| r.text(0).and_then(ReportHandle::parse))
        .map(|h| h.0)
        .max()
        .unwrap_or(0);
    Ok(ReportHandle(max + 1))
}

/// A `reports` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportRow {
    /// `T<n>`.
    pub report: ReportHandle,
    /// The repository-relative path.
    pub path: String,
    /// The `report.registered` event.
    pub event_id: String,
}

/// Every registered report, by number.
///
/// # Errors
/// `Error::Index`.
pub fn reports(tx: &mut IndexTx<'_>) -> Result<Vec<ReportRow>> {
    let rows = tx.query_rows(
        "SELECT report, path, event_id FROM reports ORDER BY CAST(substr(report, 2) AS INTEGER)",
        &[],
    )?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            Some(ReportRow {
                report: ReportHandle::parse(r.text(0)?)?,
                path: r.text(1)?.to_owned(),
                event_id: r.text(2)?.to_owned(),
            })
        })
        .collect())
}

/// Resolve a `T<n>` or a repository-relative path to its report (section
/// 9's `claim.add` row, item 74).
///
/// # Errors
/// `E6201` when none matches; `Error::Index`.
pub fn report_by_handle_or_path(core: &mut Core, text: &str) -> Result<ReportRow> {
    let rel = core.relative(Path::new(text)).ok();
    let mut tx = core.tx()?;
    let mut all = reports(&mut tx)?;
    tx.rollback()?;
    // A handle first, then a path: a report whose path is itself `T2`
    // would otherwise be found by the handle's text in handle order.
    let handle = ReportHandle::parse(text);
    let by_handle = handle.and_then(|h| all.iter().position(|r| r.report == h));
    let at = by_handle.or_else(|| {
        all.iter()
            .position(|r| rel.as_deref() == Some(r.path.as_str()) || r.path == text)
    });
    at.map(|i| all.swap_remove(i)).ok_or_else(|| {
        Error::code(
            Code::E6201,
            format!("{text} is not a registered report (`tm report add`)"),
        )
    })
}

// ------------------------------------------------------- version contents

/// Rebuild a version from its `file.version_added` event, resolved by ID
/// through the index (section 9's resolve-by-ID rule). The event is bound
/// to the row that names it: its `version` must be the row's handle, so a
/// `file_versions.event_id` pointing at another version's real event is
/// refused rather than read as this version's fingerprint (item 80).
///
/// # Errors
/// `E2103` when the event is not on the chain or is another version's;
/// `E1002` for a body that does not read; `Error::Index`.
pub fn read_version(core: &mut Core, row: &VersionRow) -> Result<Version> {
    let mut tx = core.index.begin()?;
    let stored = index::read_event(&mut tx, &core.project.record, &row.event_id)?;
    tx.rollback()?;
    let body = match &stored.line.event {
        Event::Known(k) => Value::Object(k.body().clone()),
        Event::Opaque(_) => {
            return Err(Error::code(
                Code::E2103,
                format!("{} is opaque; it is not a file.version_added", row.event_id),
            ));
        }
    };
    let mut v = Version::from_added(&body)?;
    if v.handle != row.handle {
        return Err(Error::code(
            Code::E2103,
            format!(
                "{} is the file.version_added of {}, but the index's file_versions row of {} names it",
                row.event_id, v.handle, row.handle
            ),
        ));
    }
    v.kept = row.kept();
    Ok(v)
}

/// A version's row with its pinned fingerprint read from the chain
/// (section 9's resolve-by-ID rule; item 80): the index's `file_versions`
/// row finds the candidate, and the `file.version_added` it names gives
/// the fingerprint, so a forged index fingerprint reaches no check, no
/// cache key, and no audit result. The row's kept state stays the index's.
///
/// # Errors
/// As [`read_version`].
pub fn pinned_version(core: &mut Core, row: &VersionRow) -> Result<VersionRow> {
    let v = read_version(core, row)?;
    let mut out = row.clone();
    out.fingerprint = v.fingerprint;
    Ok(out)
}

/// A file's parse spec and its fingerprint read from the chain: the
/// index's `parse_specs` row names the `file.parse_spec_set`, and the
/// event's body is the spec (section 9's resolve-by-ID rule; item 80), so
/// a forged `parse_specs` spec changes no check and no cache key. The
/// event is bound to the file asked for: its `file` must be `file`, so a
/// `parse_specs.event_id` pointing at another file's real event is refused
/// rather than read as this file's spec.
///
/// # Errors
/// `E2103` when the event is not on the chain, is not a
/// `file.parse_spec_set`, or is another file's; `E3105` for a spec that
/// does not read; `Error::Index`.
pub fn spec_on_chain(core: &mut Core, file: FileHandle) -> Result<Option<(ParseSpec, EventId)>> {
    let mut tx = core.index.begin()?;
    let rows = tx.query_rows(
        "SELECT event_id FROM parse_specs WHERE file = ?",
        &[Param::from(file.to_string())],
    )?;
    let Some(event_id) = rows.first().and_then(|r| r.text(0).map(str::to_owned)) else {
        tx.rollback()?;
        return Ok(None);
    };
    let stored = index::read_event(&mut tx, &core.project.record, &event_id)?;
    tx.rollback()?;
    let body = match &stored.line.event {
        Event::Known(k) if k.ty() == tm_formats::events::EventType::FileParseSpecSet => k.body(),
        _ => {
            return Err(Error::code(
                Code::E2103,
                format!(
                    "{event_id} is not a file.parse_spec_set; the index's parse_specs row of {file} names it"
                ),
            ));
        }
    };
    if body.get("file").and_then(Value::as_str) != Some(file.to_string().as_str()) {
        return Err(Error::code(
            Code::E2103,
            format!(
                "{event_id} is the file.parse_spec_set of {}, but the index's parse_specs row of {file} names it",
                body.get("file")
                    .and_then(Value::as_str)
                    .unwrap_or("no file")
            ),
        ));
    }
    let spec = ParseSpec::from_json(body.get("spec").unwrap_or(&Value::Null))?;
    let fp = body
        .get("spec_fingerprint")
        .and_then(Value::as_str)
        .and_then(EventId::parse)
        .ok_or_else(|| Error::code(Code::E3105, "stored spec fingerprint"))?;
    Ok(Some((spec, fp)))
}

/// Where a version's bytes are now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bytes {
    /// On disk at the path, matching the pinned fingerprint.
    OnDisk(PathBuf),
    /// Kept in the record's object store.
    Kept(EventId),
}

/// Where a version's pinned bytes are now (6.3's "bytes guaranteed
/// available"): the file on disk when its fingerprint matches (hashed
/// now), else the kept object, else `None`.
///
/// A path that resolves outside the repository is not read (its bytes
/// are not the version's); the kept copy serves, if any.
///
/// # Errors
/// `Error::Io` when the file on disk does not read.
pub fn pinned_bytes(env: Env<'_>, identity: &Identity, row: &VersionRow) -> Result<Option<Bytes>> {
    let Some(path) = env.project.abs_if_inside(&identity.path) else {
        return Ok(kept_bytes(env, row));
    };
    if path.is_file() {
        let hashed = tm_fsfacts::hash::hash_file(&path, &env.settings.hash_settings())?;
        if hashed.fingerprint == row.fingerprint {
            return Ok(Some(Bytes::OnDisk(path)));
        }
    }
    Ok(kept_bytes(env, row))
}

/// The kept object of a version, when its bytes are kept and the object
/// is in the record.
#[must_use]
pub fn kept_bytes(env: Env<'_>, row: &VersionRow) -> Option<Bytes> {
    (row.bytes_kept() && env.project.record.has_object(&row.fingerprint))
        .then(|| Bytes::Kept(row.fingerprint.clone()))
}

/// `claim_ref`'s row read under the lock, whose index catch-up brought in
/// what other commands recorded since this one's read before the lock:
/// `E6201` when there is no such claim. A writing command reads the state
/// it decided on again through this, since another command may have
/// recorded between its first read and its lock (full review of
/// 2026-12-22, "Possible issues"; see docs/decisions.md, "2026-12-24
/// reads under the lock").
///
/// # Errors
/// `E6201`; `Error::Index`.
pub fn claim_row_under_lock(
    locked: &mut Locked<'_>,
    claim_ref: tm_formats::id::ClaimRef,
) -> Result<crate::read::claims::ClaimRow> {
    let mut tx = locked.core.tx()?;
    let row = crate::read::claims::claim_row(&mut tx, claim_ref)?;
    tx.rollback()?;
    row.ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))
}

/// [`claim_row_under_lock`] for a command that needs the claim open:
/// `E6202` when it is retracted or superseded, naming the state.
///
/// # Errors
/// `E6201`, `E6202`; `Error::Index`.
pub fn open_claim_under_lock(
    locked: &mut Locked<'_>,
    claim_ref: tm_formats::id::ClaimRef,
) -> Result<crate::read::claims::ClaimRow> {
    let row = claim_row_under_lock(locked, claim_ref)?;
    if row.state.is_final() {
        return Err(Error::code(
            Code::E6202,
            format!(
                "{claim_ref} is already {} (recorded by another command since this one read it)",
                row.state.as_str()
            ),
        ));
    }
    Ok(row)
}

/// `E6202` for a claim whose current revision changed between a command's
/// read before the lock and its read under it: what the command prepared
/// rests on the earlier revision, so it is not recorded, and the message
/// says to run the command again.
#[must_use]
pub fn revision_moved(claim_ref: tm_formats::id::ClaimRef, before: &str, now: &str) -> Error {
    Error::code(
        Code::E6202,
        format!(
            "{claim_ref} was revised by another command while this one prepared (revision {before} is now {now}); nothing was recorded: run the command again"
        ),
    )
}

/// The `E3203` of a version whose pinned bytes are unavailable, with
/// [`bytes_missing_text`]'s message.
#[must_use]
pub fn bytes_missing(env: Env<'_>, identity: &Identity, row: &VersionRow) -> Error {
    Error::Format(
        crate::FormatError::new(Code::E3203, bytes_missing_text(env, identity, row))
            .with_subject(row.handle.to_string()),
    )
}

/// What `E3203` says of one version whose pinned bytes are unavailable:
/// "the bytes of <v> are not available: <disk>, and <kept>", what is at
/// its path now and its 6.2 kept state, each as it is for that version (a
/// version kept with its bytes reaches here only when its object is not
/// in the record, [`kept_bytes`]; a directory is never read as one file,
/// [`pinned_bytes`], and never kept, item 74).
#[must_use]
pub fn bytes_missing_text(env: Env<'_>, identity: &Identity, row: &VersionRow) -> String {
    let abs = match env.project.abs_inside(&identity.path) {
        Ok(abs) => abs,
        Err(e) => {
            return format!("{} is not read: {e}", identity.path);
        }
    };
    let disk = if abs.is_dir() {
        format!(
            "{} is a directory, which is never read as one file",
            identity.path
        )
    } else if abs.exists() {
        format!(
            "{} on disk does not hash to {}",
            identity.path, row.fingerprint
        )
    } else {
        format!("{} is not on disk", identity.path)
    };
    let kept = match row.kept() {
        tm_files::Kept::Bytes => "its kept object is not in the record",
        tm_files::Kept::FingerprintOnly => "only its fingerprint is kept",
        tm_files::Kept::No => "its bytes are not kept",
    };
    format!(
        "the bytes of {} are not available: {disk}, and {kept}",
        row.handle
    )
}

/// Locate a version's bytes: the file on disk when its fingerprint matches
/// (hashed now), else the kept object, else `E3203`.
///
/// # Errors
/// `E3203` when neither is available; `Error::Io`.
pub fn locate_bytes(env: Env<'_>, identity: &Identity, row: &VersionRow) -> Result<Bytes> {
    pinned_bytes(env, identity, row)?.ok_or_else(|| bytes_missing(env, identity, row))
}

/// The bytes at a located place.
///
/// # Errors
/// `Error::Io`; `Error::Record` for a kept object that does not read.
pub fn read_bytes(env: Env<'_>, bytes: &Bytes) -> Result<Vec<u8>> {
    match bytes {
        Bytes::OnDisk(p) => crate::read_file(p),
        Bytes::Kept(fp) => {
            let mut r = env.project.record.open_object(fp)?;
            let mut out = Vec::new();
            r.read_to_end(&mut out)
                .map_err(|e| Error::io(env.project.record.object_path(fp), e))?;
            Ok(out)
        }
    }
}

/// Read a version's bytes (`files.bytes`).
///
/// # Errors
/// As [`locate_bytes`]; `Error::Record` for a kept object that does not
/// read.
pub fn version_bytes(env: Env<'_>, identity: &Identity, row: &VersionRow) -> Result<Vec<u8>> {
    read_bytes(env, &locate_bytes(env, identity, row)?)
}

/// The first `n` bytes of a version's pinned bytes, for a signature sniff:
/// the location is still proved by its hash ([`locate_bytes`]), but the
/// bytes themselves are not read whole.
///
/// # Errors
/// As [`version_bytes`].
pub fn version_prefix(
    env: Env<'_>,
    identity: &Identity,
    row: &VersionRow,
    n: usize,
) -> Result<Vec<u8>> {
    let limit = u64::try_from(n).unwrap_or(u64::MAX);
    let mut out = Vec::with_capacity(n);
    match locate_bytes(env, identity, row)? {
        Bytes::OnDisk(p) => {
            let file = std::fs::File::open(&p).map_err(|e| Error::io(&p, e))?;
            file.take(limit)
                .read_to_end(&mut out)
                .map_err(|e| Error::io(&p, e))?;
        }
        Bytes::Kept(fp) => {
            let r = env.project.record.open_object(&fp)?;
            r.take(limit)
                .read_to_end(&mut out)
                .map_err(|e| Error::io(env.project.record.object_path(&fp), e))?;
        }
    }
    Ok(out)
}

/// A path a reader can open: the file on disk itself, or a kept object
/// inflated into a scratch file that is removed when this is dropped.
/// Derefs to the path.
#[derive(Debug)]
pub struct BytesPath {
    path: PathBuf,
    scratch: bool,
}

impl std::ops::Deref for BytesPath {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for BytesPath {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl Drop for BytesPath {
    fn drop(&mut self) {
        if self.scratch {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Located bytes as a file on disk: the path itself when the bytes are on
/// disk, else the kept object inflated by streaming into a file under
/// `scratch` named for this process (for readers that take a path: the
/// table parser, the page counter), removed when the result is dropped.
///
/// # Errors
/// `Error::Record` for a kept object that does not open; `Error::Io`.
pub fn bytes_file(
    env: Env<'_>,
    identity: &Identity,
    bytes: &Bytes,
    scratch: &Path,
) -> Result<BytesPath> {
    match bytes {
        Bytes::OnDisk(p) => Ok(BytesPath {
            path: p.clone(),
            scratch: false,
        }),
        Bytes::Kept(fp) => {
            std::fs::create_dir_all(scratch).map_err(|e| Error::io(scratch, e))?;
            let name = Path::new(&identity.path)
                .file_name()
                .map_or_else(|| "bytes".to_owned(), |n| n.to_string_lossy().into_owned());
            // The process ID keeps two commands inflating one object apart,
            // since each removes its own file when done.
            let out = scratch.join(format!(
                "{}-{}-{name}",
                &fp.as_str()[7..23],
                std::process::id()
            ));
            let result = BytesPath {
                path: out,
                scratch: true,
            };
            let mut reader = env.project.record.open_object(fp)?;
            let mut file =
                std::fs::File::create(&result.path).map_err(|e| Error::io(&result.path, e))?;
            // Read errors are the object's (a truncated or corrupt kept
            // object), write errors the scratch file's.
            let object = env.project.record.object_path(fp);
            let mut buf = vec![0u8; 1 << 16];
            loop {
                let n = reader.read(&mut buf).map_err(|e| Error::io(&object, e))?;
                if n == 0 {
                    break;
                }
                std::io::Write::write_all(&mut file, &buf[..n])
                    .map_err(|e| Error::io(&result.path, e))?;
            }
            Ok(result)
        }
    }
}

/// A version's bytes as a file on disk (see [`bytes_file`]).
///
/// # Errors
/// As [`locate_bytes`] and [`bytes_file`].
pub fn version_file(
    env: Env<'_>,
    identity: &Identity,
    row: &VersionRow,
    scratch: &Path,
) -> Result<BytesPath> {
    bytes_file(env, identity, &locate_bytes(env, identity, row)?, scratch)
}

/// The `E6001` of a table without a parse spec.
#[must_use]
pub fn no_spec(identity: &Identity) -> Error {
    Error::code(
        Code::E6001,
        format!("{} has no parse spec (`tm table spec`)", identity.path),
    )
}

/// A cached batch when the cache holds one that reads and matches the
/// spec; `None` is a miss (item 48's trust model: a file that is absent,
/// does not read as Parquet, or holds a batch of another schema).
///
/// # Errors
/// `Error::Io` other than a missing file.
pub fn cached_table(
    env: Env<'_>,
    row: &VersionRow,
    spec: &ParseSpec,
    spec_fp: &EventId,
) -> Result<Option<RecordBatch>> {
    match env.parse_cache().load(&row.fingerprint, spec_fp) {
        Ok(Some(batch)) if tm_files::parse::matches_spec(&batch, spec) => Ok(Some(batch)),
        Ok(_) | Err(tm_files::Error::Parquet { .. } | tm_files::Error::Arrow(_)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Parse a version's pinned table from its located bytes (item 48),
/// without touching the cache.
///
/// # Errors
/// The parser's codes; as [`bytes_file`].
pub fn parse_pinned_table(
    env: Env<'_>,
    identity: &Identity,
    bytes: &Bytes,
    spec: &ParseSpec,
) -> Result<RecordBatch> {
    let scratch = env.project.parse_cache_dir().join("scratch");
    let path = bytes_file(env, identity, bytes, &scratch)?;
    Ok(tm_files::parse::parse(&path, spec, &env.engine_settings())?)
}

/// Parse a version's pinned table from its located bytes and store it in
/// the cache (item 48).
///
/// # Errors
/// As [`parse_pinned_table`]; the cache's write errors.
pub fn parse_pinned(
    env: Env<'_>,
    identity: &Identity,
    row: &VersionRow,
    bytes: &Bytes,
    spec: &ParseSpec,
    spec_fp: &EventId,
) -> Result<RecordBatch> {
    let batch = parse_pinned_table(env, identity, bytes, spec)?;
    // The file was hashed before the parse: one rewritten between the two
    // would otherwise be cached under the fingerprint of the bytes it
    // replaced. Hashing again costs far less than the parse did.
    if let Bytes::OnDisk(path) = bytes {
        // A file gone or unreadable since the parse has changed too.
        let same = tm_fsfacts::hash::hash_file(path, &env.settings.hash_settings())
            .is_ok_and(|now| now.fingerprint == row.fingerprint);
        if !same {
            return Err(Error::code(
                Code::E3203,
                format!(
                    "{} changed while it was being read; run the command again",
                    identity.path
                ),
            ));
        }
    }
    env.parse_cache().store(&row.fingerprint, spec_fp, &batch)?;
    Ok(batch)
}

/// A cited table as Arrow under its spec, from its located pinned bytes
/// (item 48's trust model): the cached batch when the cache holds one
/// that matches the spec, else parsed from the bytes and stored, the
/// cache file rewritten. The caller located the bytes ([`pinned_bytes`]),
/// so the cache is never read for a version whose pinned bytes are
/// unavailable.
///
/// # Errors
/// The parser's codes; as [`parse_pinned`].
pub fn table_of(
    env: Env<'_>,
    identity: &Identity,
    row: &VersionRow,
    bytes: &Bytes,
    spec: &ParseSpec,
    spec_fp: &EventId,
) -> Result<RecordBatch> {
    if let Some(batch) = cached_table(env, row, spec, spec_fp)? {
        return Ok(batch);
    }
    parse_pinned(env, identity, row, bytes, spec, spec_fp)
}

/// [`table_of`] with its spec, for a reader that has not located the
/// bytes: the fingerprint and the spec are read from the chain
/// ([`pinned_version`], [`spec_on_chain`]), and the result is `E3203` when
/// the version's pinned bytes are unavailable, whatever the cache holds
/// (item 48's trust model; section 10's `files.rows`, `claims.evidence`,
/// and `checker.preview_steps`).
///
/// # Errors
/// `E6001` when the file has no parse spec; `E3203`; as [`table_of`] and
/// [`spec_on_chain`].
pub fn pinned_table(
    core: &mut Core,
    identity: &Identity,
    row: &VersionRow,
) -> Result<(RecordBatch, ParseSpec, EventId)> {
    let row = pinned_version(core, row)?;
    let (spec, spec_fp) = spec_on_chain(core, identity.file)?.ok_or_else(|| no_spec(identity))?;
    let env = core.env();
    let bytes = locate_bytes(env, identity, &row)?;
    let batch = table_of(env, identity, &row, &bytes, &spec, &spec_fp)?;
    Ok((batch, spec, spec_fp))
}

/// A registered version's citability (6.3): registered, with this version,
/// not retired.
///
/// # Errors
/// `E6001` otherwise; `Error::Index`.
pub fn citable(tx: &mut IndexTx<'_>, version: &VersionHandle) -> Result<(FileRow, VersionRow)> {
    let file = file_by_handle(tx, version.file)?
        .ok_or_else(|| Error::code(Code::E6001, format!("{version}: no file {}", version.file)))?;
    if file.identity.level != tm_files::Level::Registered {
        return Err(Error::code(
            Code::E6001,
            format!("{version} is tracked, not registered"),
        ));
    }
    if file.identity.retired {
        return Err(Error::code(Code::E6001, format!("{version} is retired")));
    }
    let row = version_by_handle(tx, version)?
        .ok_or_else(|| Error::code(Code::E6001, format!("{version} does not exist")))?;
    Ok((file, row))
}

/// The capability a Core function was given, as the actor.
#[must_use]
pub fn owner(cap: &OwnerCap) -> Actor<'_> {
    Actor::Owner(cap)
}

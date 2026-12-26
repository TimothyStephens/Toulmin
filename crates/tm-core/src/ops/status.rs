//! `status` (section 9; item 74; item 77): take the lock, read in, scan
//! the registered inputs against the node-local stat cache, version a hand
//! edit as `changed outside a run` (6.2, CUJ 7), rescan the spans, and
//! list the open flags with their next commands.

use arrow::array::RecordBatch;
use serde_json::{Value, json};
use tm_files::{Origin, Version};
use tm_formats::id::{EventId, VersionHandle};
use tm_fsfacts::needs_rehash::{Context, Decision, decide};
use tm_fsfacts::racy::{Marker, is_racy};
use tm_fsfacts::snapshot::Snapshot;
use tm_owner_cap::OwnerCap;

use crate::ops::file_register::candidate;
use crate::ops::read_in::ReadIn;
use crate::ops::report_check::{preflight, rescan};
use crate::ops::{
    Core, FileRow, Locked, files, kept_bytes, latest_version, owner, parse_pinned, read_version,
    spec_on_chain,
};
use crate::read::Flag;
use crate::read::flags::compute;
use crate::{Error, Result, stat_cache};

/// What the disk scan found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Registered inputs looked at.
    pub scanned: u64,
    /// Files hashed.
    pub hashed: u64,
    /// New versions written, `changed outside a run`.
    pub new_versions: Vec<VersionHandle>,
    /// Paths whose stat changed above the inline threshold, left
    /// unconfirmed.
    pub unconfirmed: Vec<String>,
    /// Paths not on disk.
    pub missing: Vec<String>,
}

/// `tm status`'s result.
#[derive(Debug, Clone)]
pub struct Status {
    /// What read-in did.
    pub read_in: ReadIn,
    /// The scan.
    pub scan: Scan,
    /// Spans found across the registered reports.
    pub spans: usize,
    /// The open flags and labels.
    pub flags: Vec<Flag>,
    /// The events written (read-in's and the scan's).
    pub events: Vec<EventId>,
}

impl Status {
    /// The `--json` rendering.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "read_in": {
                "torn_tail": self.read_in.torn_tail.map(|t| t.body()),
                "taken_over": self.read_in.taken_over.as_ref().map(tm_record::LockHolder::to_json),
            },
            "scan": {
                "scanned": self.scan.scanned,
                "hashed": self.scan.hashed,
                "new_versions": self.scan.new_versions.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "unconfirmed": self.scan.unconfirmed,
                "missing": self.scan.missing,
            },
            "spans": self.spans,
            "flags": self.flags.iter().map(Flag::to_json).collect::<Vec<_>>(),
            "events": self.events.iter().map(|e| e.as_str().to_owned()).collect::<Vec<_>>(),
        })
    }
}

/// One scanned path's outcome.
enum Found {
    Unchanged,
    Hashed(tm_files::Candidate),
    Unconfirmed(Snapshot),
    Missing,
}

fn look(
    locked: &mut Locked<'_>,
    f: &FileRow,
    marker: &Marker,
    context: Context,
    refresh: bool,
) -> Result<Found> {
    let abs = locked.core.project.abs_inside(&f.identity.path)?;
    let current = match Snapshot::take(&abs) {
        Ok(s) => s,
        Err(tm_fsfacts::Error::Io { source, .. })
            if source.kind() == std::io::ErrorKind::NotFound =>
        {
            return Ok(Found::Missing);
        }
        Err(e) => return Err(e.into()),
    };
    let previous = if refresh {
        None
    } else {
        let mut tx = locked.core.tx()?;
        let e = stat_cache::get(&mut tx, &f.identity.path)?;
        tx.rollback()?;
        e.and_then(|e| e.fingerprint.and(e.snapshot))
    };
    let settings = locked.core.settings.rehash_settings();
    let racy = is_racy(&current, marker);
    Ok(
        match decide(previous.as_ref(), &current, racy, &settings, context) {
            Decision::Unchanged => Found::Unchanged,
            Decision::HashNow => Found::Hashed(candidate(locked.core.env(), &abs)?),
            Decision::Unconfirmed => Found::Unconfirmed(current),
        },
    )
}

/// A table for the second equivalence: `None` when it does not parse under
/// the spec (the parser's `E3101` to `E3103`; the equivalence then does not
/// hold, as before). Any other failure propagates, a cache write failure,
/// an engine fault, or an unreadable scratch file among them: the label is
/// permanent, so a transient fault must not write `content_changed`.
fn parsed(table: Result<RecordBatch>) -> Result<Option<RecordBatch>> {
    match table {
        Ok(batch) => Ok(Some(batch)),
        Err(Error::Files(tm_files::Error::Format(_))) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The `changed outside a run` version for a candidate that differs from
/// the latest version, with the three equivalences (item 45). The second,
/// same table by key, is decided only from the previous version's pinned
/// bytes (item 48 (d); owner ruling B, 2026-12-12): the disk holds the
/// candidate, which differs, so those bytes are the kept object or
/// nowhere, and they are parsed, never the cached table, which
/// `parse_pinned` rewrites from them under the lock without a comparison
/// or a report (`E3402` is the audit's alone). Without them the version
/// is `content_changed` and 5.6's `evidence moved` flag follows.
fn hand_edit(
    locked: &mut Locked<'_>,
    f: &FileRow,
    previous: &super::VersionRow,
    cand: &tm_files::Candidate,
    abs: &std::path::Path,
) -> Result<Option<(Version, tm_formats::events::KnownEvent)>> {
    let file = f.identity.file;
    let prev = read_version(locked.core, previous)?;
    if prev.fingerprint == cand.fingerprint {
        return Ok(None);
    }
    let mut tables = None;
    if cand.manifest.is_none()
        && let Some((spec, spec_fp)) = spec_on_chain(locked.core, file)?
    {
        let pinned = super::VersionRow {
            fingerprint: prev.fingerprint.clone(),
            ..previous.clone()
        };
        let env = locked.core.env();
        if let Some(bytes) = kept_bytes(env, &pinned)
            && let Some(prev_batch) = parsed(parse_pinned(
                env,
                &f.identity,
                &pinned,
                &bytes,
                &spec,
                &spec_fp,
            ))?
            && let Some(new_batch) = parsed(
                tm_files::parse::parse(abs, &spec, &env.engine_settings()).map_err(Error::from),
            )?
        {
            // The candidate was hashed before this parse; a file rewritten
            // in between is not that candidate, so its table is neither
            // cached under the candidate's fingerprint nor compared.
            let same = tm_fsfacts::hash::hash_file(abs, &env.settings.hash_settings())
                .is_ok_and(|still| still.fingerprint == cand.fingerprint);
            if same {
                env.parse_cache()
                    .store(&cand.fingerprint, &spec_fp, &new_batch)?;
                tables = Some((prev_batch, new_batch, spec));
            }
        }
    }
    let eq =
        tm_files::version::equivalence(&prev, cand, tables.as_ref().map(|(p, c, s)| (p, c, s)))?;
    Ok(Version::next(
        file,
        Some(&prev),
        cand,
        Origin::ChangedOutsideRun,
        eq,
    )?)
}

/// `tm status [--refresh] [--hash]`: `--refresh` ignores the stat cache's
/// snapshots; `--hash` hashes stat-changed files above the inline
/// threshold too (the `Run` context of item 30).
///
/// # Errors
/// The lock's and the append's; `E3001` for a registered path that resolves
/// outside the repository; `Error::Io` for a path that stats but does
/// not read, and `Error::Io` for a registered report that does not read, found before anything is recorded; `Error::Index`. An error after the commit names
/// how many events were recorded.
pub fn status(core: &mut Core, cap: &OwnerCap, refresh: bool, hash: bool) -> Result<Status> {
    let mut locked = core.lock(cap)?;
    let read_in = locked.read_in.clone();
    let context = if hash { Context::Run } else { Context::Scan };
    let rows = {
        let mut tx = locked.core.tx()?;
        let r = files(&mut tx)?;
        tx.rollback()?;
        r
    };
    let marker = Marker::touch(&locked.core.project.repo_root)?;
    let mut scan = Scan::default();
    let mut events = Vec::new();
    let mut cache_writes: Vec<(String, Option<Snapshot>, Option<EventId>)> = Vec::new();
    for f in &rows {
        if f.identity.level != tm_files::Level::Registered {
            continue;
        }
        let latest = {
            let mut tx = locked.core.tx()?;
            let l = latest_version(&mut tx, f.identity.file)?;
            tx.rollback()?;
            l
        };
        let Some(latest) = latest else {
            continue;
        };
        scan.scanned += 1;
        match look(&mut locked, f, &marker, context, refresh)? {
            Found::Unchanged => {}
            Found::Missing => {
                scan.missing.push(f.identity.path.clone());
                cache_writes.push((
                    f.identity.path.clone(),
                    None,
                    Some(latest.fingerprint.clone()),
                ));
            }
            Found::Unconfirmed(snapshot) => {
                scan.unconfirmed.push(f.identity.path.clone());
                cache_writes.push((f.identity.path.clone(), Some(snapshot), None));
            }
            Found::Hashed(cand) => {
                scan.hashed += 1;
                let abs = locked.core.project.abs_inside(&f.identity.path)?;
                match hand_edit(&mut locked, f, &latest, &cand, &abs)? {
                    Some((v, ev)) => {
                        scan.new_versions.push(v.handle);
                        cache_writes.push((
                            f.identity.path.clone(),
                            Some(cand.snapshot),
                            Some(v.fingerprint),
                        ));
                        events.push(ev);
                    }
                    None => cache_writes.push((
                        f.identity.path.clone(),
                        Some(cand.snapshot),
                        Some(latest.fingerprint.clone()),
                    )),
                }
            }
        }
    }
    // Every report must scan before the file events are recorded (full
    // review row 27): the rescan below runs after the commit.
    preflight(locked.core, None)?;
    let committed = locked.commit(&owner(cap), &events)?;
    let done = format!("{} event(s) were recorded", committed.ids.len());
    let after = |e: Error| {
        if committed.ids.is_empty() {
            e
        } else {
            e.after_commit(&done)
        }
    };
    let at = locked.core.at.clone();
    let cached: Result<()> = (|| {
        let mut tx = locked.core.tx()?;
        for (path, snapshot, fp) in &cache_writes {
            stat_cache::put(&mut tx, path, *snapshot, fp.as_ref(), &at)?;
        }
        tx.commit()?;
        Ok(())
    })();
    cached.map_err(after)?;
    let spans = rescan(locked.core).map_err(after)?.len();
    let flags = compute(locked.core).map_err(after)?;
    locked.release().map_err(after)?;
    Ok(Status {
        read_in,
        scan,
        spans,
        flags,
        events: committed.ids,
    })
}

//! `file.keep`, `file.removable`, `file.restore`, `file.rename` (section 9;
//! section 6; item 74), each a 6.3 transition Files checks. The keep is
//! one path for `tm file keep` and for `claim.add`'s keep of its cited
//! versions (7.1: an owner claim's add is its first promotion; D4): the
//! size rules of 11.19 in [`size_rules`], the copy in [`copy_and_mark`].

use std::path::{Path, PathBuf};

use tm_files::version::KeepReason;
use tm_files::{Identity, State, Version};
use tm_formats::events::KnownEvent;
use tm_formats::id::{EventId, FileHandle, VersionHandle};
use tm_owner_cap::OwnerCap;

use crate::ops::{
    Bytes, Core, FileRow, Locked, VersionRow, file_by_handle, file_by_handle_or_path,
    latest_version, locate_bytes, owner, pinned_bytes, read_version, version_by_handle,
};
use crate::{Code, Error, Result, stat_cache};

/// What `file.keep` decided or did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keep {
    /// The version is above `keep.warn_mib` and `confirm_large` was not
    /// given: nothing written; the CLI asks and calls again.
    NeedsConfirmation {
        /// The version's size in bytes.
        size: u64,
        /// The threshold in MiB.
        warn_mib: u64,
    },
    /// Kept.
    Kept {
        /// The version after the keep.
        version: Box<Version>,
        /// Compressed size in the object store (0 for fingerprint only).
        compressed_size: u64,
        /// The `file.kept` event.
        event: EventId,
    },
}

/// The 6.3 transition of a keep, checked before any bytes move: the
/// identity's state with `row` as its latest version, after `keep`.
///
/// # Errors
/// `E3201` when 6.3 does not allow it (not registered, already kept, a
/// directory version).
fn keep_transition(
    identity: &Identity,
    row: &VersionRow,
    v: &Version,
    fingerprint_only: bool,
) -> Result<State> {
    if v.manifest.is_some() {
        return Err(Error::code(
            Code::E3201,
            format!(
                "cannot keep this file: {} is a directory version; a manifest has no raw bytes to keep",
                row.handle
            ),
        ));
    }
    let mut state = identity.state();
    state.latest = Some(row.kept());
    state.apply(tm_files::Action::Keep { fingerprint_only })?;
    Ok(state)
}

/// 11.19's size rules of keeping `size` bytes as `handle`, shared by
/// `tm file keep` and `claim.add`'s keep (section 9's rows): above
/// `keep.warn_mib` without `confirm_large` the keep needs the owner's
/// confirmation (nothing is written; the CLI asks); over `keep.budget_mib`,
/// counted over the index's kept bytes plus `pending` (the bytes an
/// operation has already decided to keep), it is `E3202`, the message
/// naming the two ways on. A fingerprint-only keep has no size.
///
/// # Errors
/// `E3202`; `Error::Index`.
fn size_rules(
    core: &mut Core,
    handle: VersionHandle,
    size: u64,
    fingerprint_only: bool,
    confirm_large: bool,
    pending: u64,
) -> Result<Option<Keep>> {
    if fingerprint_only {
        return Ok(None);
    }
    let warn_mib = core.settings.u64_of("keep.warn_mib");
    if !confirm_large && size > warn_mib.saturating_mul(1_048_576) {
        return Ok(Some(Keep::NeedsConfirmation { size, warn_mib }));
    }
    if let Some(budget) = core.settings.int("keep.budget_mib") {
        let kept: u64 = {
            let mut tx = core.tx()?;
            let rows = tx.query_rows(
                "SELECT size FROM file_versions WHERE kept_object IS NOT NULL AND fingerprint_only = 0",
                &[],
            )?;
            tx.rollback()?;
            rows.iter().filter_map(|r| r.get(0).as_u64()).sum()
        };
        let budget_bytes = u64::try_from(budget).unwrap_or(0).saturating_mul(1_048_576);
        let total = kept.saturating_add(pending).saturating_add(size);
        if total > budget_bytes {
            return Err(Error::code(
                Code::E3202,
                format!(
                    "keeping {handle} ({size} bytes) would put the kept bytes at {total} over the budget of {budget} MiB: keep the version as its fingerprint only (`tm file keep {handle} --fingerprint-only`), or raise the budget (`tm settings set keep.budget_mib N`)"
                ),
            ));
        }
    }
    Ok(None)
}

/// Copy a version's bytes from `path` into the object store (11.21: hashed
/// as they stream, `E3203` when they no longer hash to the pinned
/// fingerprint) and build its `file.kept`; `compressed_size` 0 and no copy
/// for a fingerprint-only keep.
///
/// # Errors
/// `E3203`; `E2008`; `Error::Io`; `E3201` from the transition.
fn copy_and_mark(
    locked: &mut Locked<'_>,
    row: &VersionRow,
    v: &Version,
    state: State,
    path: Option<&Path>,
    reason: KeepReason,
) -> Result<(Version, KnownEvent, u64)> {
    let compressed_size = match path {
        None => 0,
        Some(path) => {
            let mut f = std::fs::File::open(path).map_err(|e| Error::io(path, e))?;
            locked
                .core
                .project
                .record
                .keep(&mut f, &row.fingerprint)
                .map_err(|e| match e.catalog_code() {
                    // The copy's own hash check: the file changed between
                    // the plan and the copy.
                    Some(Code::E3203) => Error::code(
                        Code::E3203,
                        format!(
                            "the bytes of {} changed since the command read them ({e}): run the command again",
                            row.handle
                        ),
                    ),
                    _ => e.into(),
                })?
                .compressed_size
        }
    };
    let (after, ev) = v.kept(
        state,
        &row.fingerprint,
        compressed_size,
        reason,
        path.is_none(),
    )?;
    Ok((after, ev, compressed_size))
}

/// `tm file keep HANDLE [--fingerprint-only]` (D4; 5.5; 11.21 Objects).
/// `version` is `F<n>@v<m>` or `F<n>` (its latest version).
///
/// # Errors
/// `E3201` invalid transition (not registered, already kept, a directory
/// version), checked before the lock and again on the row read under it;
/// `E3202` above `keep.budget_mib`; `E3203` bytes missing; the lock's and
/// the append's.
pub fn keep(
    core: &mut Core,
    cap: &OwnerCap,
    version: &str,
    fingerprint_only: bool,
    confirm_large: bool,
) -> Result<Keep> {
    let (identity, row) = resolve_version(core, version, "keep this file")?;
    let v = read_version(core, &row)?;
    // The transition and the size rules are checked before any bytes move
    // (and the transition again on the row read under the lock, below).
    keep_transition(&identity, &row, &v, fingerprint_only)?;
    if let Some(needs) = size_rules(core, row.handle, v.size, fingerprint_only, confirm_large, 0)? {
        return Ok(needs);
    }
    let mut locked = core.lock(cap)?;
    // The row again under the lock, whose index catch-up brought in what
    // other commands recorded since the read above: a keep of this version
    // there is E3201 here, not a second copy or a downgrade of its state
    // (full review of 2026-12-22, "Possible issues").
    let row = {
        let mut tx = locked.core.tx()?;
        let fresh = version_by_handle(&mut tx, &row.handle)?;
        tx.rollback()?;
        fresh.ok_or_else(|| {
            Error::code(
                Code::E3201,
                format!(
                    "cannot keep this file: {} is no longer a version",
                    row.handle
                ),
            )
        })?
    };
    let identity = identity_under_lock(&mut locked, row.handle.file)?.identity;
    let v = read_version(locked.core, &row)?;
    let state = keep_transition(&identity, &row, &v, fingerprint_only)?;
    // The budget again, over the kept bytes as they are now; the size
    // question was asked before the lock and is not asked twice
    // (`confirm_large` true gives no `NeedsConfirmation`).
    size_rules(locked.core, row.handle, v.size, fingerprint_only, true, 0)?;
    let path = if fingerprint_only {
        None
    } else {
        match locate_bytes(locked.core.env(), &identity, &row)? {
            Bytes::OnDisk(path) => Some(path),
            Bytes::Kept(_) => {
                return Err(Error::code(
                    Code::E3201,
                    format!("cannot keep this file: {} is already kept", row.handle),
                ));
            }
        }
    };
    let (after, ev, compressed_size) = copy_and_mark(
        &mut locked,
        &row,
        &v,
        state,
        path.as_deref(),
        KeepReason::Owner,
    )?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    Ok(Keep::Kept {
        version: Box::new(after),
        compressed_size,
        event: committed.own()[0].clone(),
    })
}

/// One cited version `claim.add` will keep: decided before the lock by
/// [`plan_cited_keeps`], copied under it by [`keep_planned`].
#[derive(Debug, Clone)]
pub struct PlannedKeep {
    row: VersionRow,
    version: Version,
    state: State,
    path: PathBuf,
}

/// What [`plan_cited_keeps`] decided.
#[derive(Debug, Clone)]
pub enum KeepPlan {
    /// A cited version is above `keep.warn_mib` and the owner has not
    /// confirmed: nothing is written; the CLI asks and calls again.
    NeedsConfirmation {
        /// Every cited version above the threshold, in `cited` order, each
        /// with its size in bytes: the one confirmation covers them all.
        versions: Vec<(VersionHandle, u64)>,
        /// The threshold in MiB.
        warn_mib: u64,
    },
    /// The versions to keep, in `cited` order; empty when every cited
    /// version is kept already or cannot be kept.
    Ready(Vec<PlannedKeep>),
}

/// A kept cited version, as `claim.add` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptCited {
    /// The version.
    pub version: VersionHandle,
    /// Bytes in the object store.
    pub compressed_size: u64,
    /// The `file.kept` event.
    pub event: EventId,
}

/// Decide which of an add's cited versions it keeps (section 9's
/// `claim.add` row; 7.1; D4), before the lock, as `tm file keep` decides
/// its confirmation: each version in `cited` whose bytes are not kept
/// and are on disk matching the pinned fingerprint (hashed now) is
/// planned, under the 6.3 transition and 11.19's size rules with the
/// budget counted over the versions planned together. A version already
/// kept, or kept as its fingerprint only (5.6: no upgrade), a version
/// whose pinned bytes are unavailable (missing, or differing from the
/// pinned fingerprint: the claim is recorded with 7.3's outcome), and a
/// directory version (item 74: no raw bytes) are not kept and refuse
/// nothing.
///
/// # Errors
/// `E3202` over `keep.budget_mib`; `E6001` for a version that is not
/// registered; `Error::Io`; `Error::Index`.
pub fn plan_cited_keeps(
    core: &mut Core,
    cited: &[VersionHandle],
    confirm_large: bool,
) -> Result<KeepPlan> {
    let mut planned = Vec::new();
    let mut pending = 0u64;
    let mut large: Vec<(VersionHandle, u64)> = Vec::new();
    let mut threshold = 0u64;
    for handle in cited {
        let (file, row) = core.read(|tx| super::citable(tx, handle))?;
        if row.kept() != tm_files::Kept::No {
            continue;
        }
        let v = read_version(core, &row)?;
        if v.manifest.is_some() {
            continue;
        }
        let pinned = VersionRow {
            fingerprint: v.fingerprint.clone(),
            ..row.clone()
        };
        let Some(Bytes::OnDisk(path)) = pinned_bytes(core.env(), &file.identity, &pinned)? else {
            continue;
        };
        let state = keep_transition(&file.identity, &pinned, &v, false)?;
        // Every version above the threshold is collected, so the one
        // question the CLI asks names all the yes will keep.
        if let Some(Keep::NeedsConfirmation { size, warn_mib }) =
            size_rules(core, pinned.handle, v.size, false, confirm_large, pending)?
        {
            large.push((pinned.handle, size));
            threshold = warn_mib;
        }
        pending = pending.saturating_add(v.size);
        planned.push(PlannedKeep {
            row: pinned,
            version: v,
            state,
            path,
        });
    }
    if !large.is_empty() {
        return Ok(KeepPlan::NeedsConfirmation {
            versions: large,
            warn_mib: threshold,
        });
    }
    Ok(KeepPlan::Ready(planned))
}

/// Copy each planned version into the object store under the lock and
/// build its `file.kept` (reason `promotion`), for the caller's batch. A
/// version another writer kept since the plan is skipped; a file that
/// changed since the plan fails the copy's own hash with `E3203`, and the
/// caller writes nothing; so does a copy that would pass `keep.budget_mib`
/// over the bytes kept by the time of the lock.
///
/// # Errors
/// `E3202`; `E3203`; `E2008`; `Error::Io`; `Error::Index`.
pub fn keep_planned(
    locked: &mut Locked<'_>,
    planned: Vec<PlannedKeep>,
) -> Result<Vec<(VersionHandle, u64, KnownEvent)>> {
    let mut out = Vec::with_capacity(planned.len());
    let mut pending = 0u64;
    for k in planned {
        let now = locked
            .core
            .read(|tx| version_by_handle(tx, &k.row.handle))?;
        if now.is_none_or(|r| r.kept() != tm_files::Kept::No) {
            continue;
        }
        // The budget again, over the kept bytes as they are under the lock
        // (another command may have kept since the plan), as `keep` does.
        size_rules(
            locked.core,
            k.row.handle,
            k.version.size,
            false,
            true,
            pending,
        )?;
        pending = pending.saturating_add(k.version.size);
        let (_, ev, compressed_size) = copy_and_mark(
            locked,
            &k.row,
            &k.version,
            k.state,
            Some(k.path.as_path()),
            KeepReason::Promotion,
        )?;
        out.push((k.row.handle, compressed_size, ev));
    }
    Ok(out)
}

/// A version handle, or a file handle or path meaning its latest version.
/// `what` completes the refusal for a file with no version ("cannot
/// {what}: … has no version yet").
///
/// # Errors
/// `E3007` unknown file or version; `E3201` no version yet.
pub(super) fn resolve_version(
    core: &mut Core,
    text: &str,
    what: &str,
) -> Result<(Identity, super::VersionRow)> {
    if let Some(h) = VersionHandle::parse(text) {
        let row = file_by_handle_or_path(core, &h.file.to_string())?;
        let mut tx = core.tx()?;
        let v = version_by_handle(&mut tx, &h)?;
        tx.rollback()?;
        let v = v.ok_or_else(|| Error::code(Code::E3007, format!("{text} does not exist")))?;
        return Ok((row.identity, v));
    }
    let row = file_by_handle_or_path(core, text)?;
    let mut tx = core.tx()?;
    let v = latest_version(&mut tx, row.identity.file)?;
    tx.rollback()?;
    let v = v.ok_or_else(|| {
        Error::code(
            Code::E3201,
            format!("cannot {what}: {text} has no version yet"),
        )
    })?;
    Ok((row.identity, v))
}

/// `tm file removable HANDLE`.
///
/// # Errors
/// `E3201` already removable; `E3007` unknown file; the lock's and the
/// append's.
pub fn removable(
    core: &mut Core,
    cap: &OwnerCap,
    handle_or_path: &str,
) -> Result<(Identity, EventId)> {
    let row = file_by_handle_or_path(core, handle_or_path)?;
    row.identity.mark_removable()?;
    let mut locked = core.lock(cap)?;
    let row = identity_under_lock(&mut locked, row.identity.file)?;
    let (identity, ev) = row.identity.mark_removable()?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    Ok((identity, committed.own()[0].clone()))
}

/// The file's row read again under the lock, whose index catch-up brought
/// in what other commands recorded since this one's read: the transition
/// is decided on this row, so two commands marking one file both passing
/// their pre-lock check cannot both record (`E3007` when the file is
/// gone).
fn identity_under_lock(locked: &mut Locked<'_>, file: FileHandle) -> Result<FileRow> {
    let mut tx = locked.core.tx()?;
    let row = file_by_handle(&mut tx, file)?;
    tx.rollback()?;
    row.ok_or_else(|| Error::code(Code::E3007, format!("no file {file}")))
}

/// `tm file restore HANDLE` (gate A reaches only its `E3201` refusal, since
/// nothing retires a file before gate C).
///
/// # Errors
/// `E3201` not retired; `E3007` unknown file; the lock's and the append's.
pub fn restore(
    core: &mut Core,
    cap: &OwnerCap,
    handle_or_path: &str,
) -> Result<(Identity, EventId)> {
    let row = file_by_handle_or_path(core, handle_or_path)?;
    row.identity.restore()?;
    let mut locked = core.lock(cap)?;
    let row = identity_under_lock(&mut locked, row.identity.file)?;
    let (identity, ev) = row.identity.restore()?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    Ok((identity, committed.own()[0].clone()))
}

/// `tm file rename FROM TO`: an explicit command that keeps versions
/// (6.3). The file is renamed on disk by the owner, before or after; the
/// stat cache row moves with it, with its snapshot, its fingerprint, and
/// its confirmation time: the rename confirms nothing.
///
/// # Errors
/// `E3201` for an output or a retired identity; `E3001` for a path of the
/// wrong form or outside the project; `E3007` unknown file; the lock's and
/// the append's.
pub fn rename(
    core: &mut Core,
    cap: &OwnerCap,
    from: &str,
    to: &std::path::Path,
) -> Result<(Identity, EventId)> {
    let row = file_by_handle_or_path(core, from)?;
    let to_rel = core.relative(to)?;
    {
        let mut tx = core.tx()?;
        if super::file_by_path(&mut tx, &to_rel)?.is_some() {
            return Err(Error::code(
                Code::E3201,
                format!("cannot rename this file: {to_rel} is already registered"),
            ));
        }
        tx.rollback()?;
    }
    row.identity.rename(&to_rel)?;
    let mut locked = core.lock(cap)?;
    let row = identity_under_lock(&mut locked, row.identity.file)?;
    {
        let mut tx = locked.core.tx()?;
        let taken = super::file_by_path(&mut tx, &to_rel)?.is_some();
        tx.rollback()?;
        if taken {
            return Err(Error::code(
                Code::E3201,
                format!("cannot rename this file: {to_rel} is already registered"),
            ));
        }
    }
    let (identity, ev) = row.identity.rename(&to_rel)?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    let mut tx = locked.core.tx()?;
    if let Some(old) = stat_cache::get(&mut tx, &row.identity.path)? {
        stat_cache::remove(&mut tx, &row.identity.path)?;
        if let Some(confirmed_at) = &old.confirmed_at {
            stat_cache::put(
                &mut tx,
                &to_rel,
                old.snapshot,
                old.fingerprint.as_ref(),
                confirmed_at,
            )?;
        }
    }
    tx.commit()?;
    locked.release()?;
    Ok((identity, committed.own()[0].clone()))
}

//! `file.panels` (section 9; item 49; item 74): the panel names of an image
//! version, replacing the list.

use tm_formats::id::{EventId, VersionHandle};
use tm_owner_cap::OwnerCap;

use crate::Result;
use crate::ops::{Core, owner, version_prefix};

/// `tm file panels HANDLE NAME...` (`F<n>@v<m>` or `F<n>` for its latest
/// version).
///
/// # Errors
/// `E3301` not an image; `E3201` no version; `E1002` an empty name;
/// `E3007` unknown file or version; `E3203` bytes not available; the lock's and the
/// append's. Returns the resolved version handle (the argument may have
/// been a path or an `F<n>`) and the event.
pub fn set(
    core: &mut Core,
    cap: &OwnerCap,
    version: &str,
    names: &[String],
) -> Result<(VersionHandle, EventId)> {
    let (identity, row) =
        super::file_attrs::resolve_version(core, version, "set panels on this file")?;
    let head = version_prefix(core.env(), &identity, &row, tm_files::image::SNIFF_BYTES)?;
    let is_image = tm_files::image::is_image_bytes(&head);
    let mut state = identity.state();
    state.latest = Some(row.kept());
    let ev = tm_files::image::set_panels(state, &row.handle, is_image, names)?;
    let mut locked = core.lock(cap)?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    Ok((row.handle, committed.own()[0].clone()))
}

//! `file.panels` (section 9; item 49; item 74): the panel names of an image
//! version, replacing the list.

use tm_formats::id::EventId;
use tm_owner_cap::OwnerCap;

use crate::Result;
use crate::ops::{Core, owner, version_bytes};

/// `tm file panels HANDLE NAME...` (`F<n>@v<m>` or `F<n>` for its latest
/// version).
///
/// # Errors
/// `E3301` not an image; `E3201` no version; `E1002` an empty name;
/// `E3007` unknown file or version; `E3203` bytes not available; the lock's and the
/// append's.
pub fn set(core: &mut Core, cap: &OwnerCap, version: &str, names: &[String]) -> Result<EventId> {
    let (identity, row) =
        super::file_attrs::resolve_version(core, version, "set panels on this file")?;
    let bytes = version_bytes(core.env(), &identity, &row)?;
    let is_image = tm_files::image::is_image_bytes(&bytes[..bytes.len().min(16)]);
    let mut state = identity.state();
    state.latest = Some(row.kept());
    let ev = tm_files::image::set_panels(state, &row.handle, is_image, names)?;
    let mut locked = core.lock(cap)?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    Ok(committed.own()[0].clone())
}

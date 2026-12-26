//! `claim.retract` (section 9; CUJ 5b; item 74): withdraw a claim with a
//! reason; it stays visible with the `retracted` label.

use tm_claims::claim::retracted_event;
use tm_formats::id::{ClaimRef, EventId};
use tm_owner_cap::OwnerCap;

use crate::ops::report_check::{preflight, rescan};
use crate::ops::{Core, open_claim_under_lock, owner};
use crate::read::claims::claim_row;
use crate::{Code, Error, Result};

/// `tm claim retract REF --reason R`.
///
/// # Errors
/// `E6201` unknown ref; `E6202` a claim already retracted or superseded,
/// read before the lock and again under it; `E1002` an empty reason; `Error::Io` for a registered report that does not read, found before anything is recorded; the lock's and the append's. An error
/// after the commit names the retraction recorded.
pub fn retract(
    core: &mut Core,
    cap: &OwnerCap,
    claim_ref: ClaimRef,
    reason: &str,
) -> Result<EventId> {
    let mut tx = core.tx()?;
    let row = claim_row(&mut tx, claim_ref)?
        .ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))?;
    tx.rollback()?;
    if row.state.is_final() {
        return Err(Error::code(
            Code::E6202,
            format!("{claim_ref} is already {}", row.state.as_str()),
        ));
    }
    let ev = retracted_event(claim_ref, reason)?;
    let mut locked = core.lock(cap)?;
    open_claim_under_lock(&mut locked, claim_ref)?;
    preflight(locked.core, None)?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    let event = committed.own()[0].clone();
    let done = format!("{claim_ref} was retracted (event {event})");
    rescan(locked.core).map_err(|e| e.after_commit(&done))?;
    locked.release().map_err(|e| e.after_commit(&done))?;
    Ok(event)
}

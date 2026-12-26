//! `claim.review` (section 9; 5.4; item 74): a human line of evidence on a
//! claim's current revision, with the registered report's fingerprint at
//! review time; it never changes a verdict.

use tm_claims::reviews::{Review, ReviewOutcome};
use tm_formats::id::{ClaimRef, EventId};
use tm_owner_cap::OwnerCap;

use crate::ops::claim_check::report_fingerprint;
use crate::ops::{Core, owner, reports};
use crate::read::claims::claim_row;
use crate::{Code, Error, Result};

/// `tm claim review REF --outcome confirmed|disputed|question [--note N]`.
///
/// # Errors
/// `E6201` unknown ref; `E6202` when another command revised the claim
/// between this one's read and its lock (nothing recorded; run again);
/// `Error::Io` when the report file does not read; the lock's and the
/// append's.
pub fn review(
    core: &mut Core,
    cap: &OwnerCap,
    claim_ref: ClaimRef,
    outcome: ReviewOutcome,
    note: Option<String>,
) -> Result<EventId> {
    let (row, report_path) = {
        let mut tx = core.tx()?;
        let row = claim_row(&mut tx, claim_ref)?
            .ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))?;
        let path = reports(&mut tx)?
            .into_iter()
            .find(|r| Some(r.report) == row.report)
            .map(|r| r.path);
        tx.rollback()?;
        (row, path)
    };
    let revision = EventId::parse(&row.current_revision)
        .ok_or_else(|| Error::code(Code::E2103, "claims.current_revision is not an ID"))?;
    let mut locked = core.lock(cap)?;
    // The review names the revision read above; another command may have
    // revised the claim since.
    let now = crate::ops::claim_row_under_lock(&mut locked, claim_ref)?;
    if now.current_revision != row.current_revision {
        return Err(crate::ops::revision_moved(
            claim_ref,
            &row.current_revision,
            &now.current_revision,
        ));
    }
    // The report is hashed under the lock: the fingerprint recorded is the
    // report's at review time (5.4).
    let fp = match report_path {
        Some(p) => report_fingerprint(locked.core, &p)?,
        None => tm_fsfacts::hash::fingerprint_of(b""),
    };
    let ev = Review {
        claim_ref,
        revision,
        outcome,
        note,
        report_fingerprint: fp,
    }
    .event(Some(now.state))?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    Ok(committed.own()[0].clone())
}

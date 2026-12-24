//! `claim.update_text` (section 9; CUJ 5a; item 74): record the sentence
//! the report now holds for the ref (its first span in file order), re-run
//! both checks, keep each cited version not yet kept as `claim.add` does
//! (R1: the revision cites the versions), and so clear `text drifted`.

use tm_claims::claim::revised_event;
use tm_formats::id::{ClaimRef, EventId, VersionHandle};
use tm_owner_cap::OwnerCap;

use crate::ops::claim_add::plan_keeps;
use crate::ops::claim_check::{Checked, check};
use crate::ops::file_attrs::{KeptCited, keep_planned};
use crate::ops::report_check::{rescan, spans_of_report};
use crate::ops::{Core, open_claim_under_lock, owner, reports, revision_moved};
use crate::read::claims::{claim_row, revision_content};
use crate::{Code, Error, Result};

/// What `claim.update_text` did.
#[derive(Debug, Clone)]
pub struct Updated {
    /// The new sentence.
    pub sentence: String,
    /// The `claim.revised` event.
    pub revised: EventId,
    /// The `claim.checked` event.
    pub checked_event: EventId,
    /// The check.
    pub check: Checked,
    /// The cited versions this revision kept (reason `promotion`), as
    /// `claim.add` reports them; empty when every cited version was kept
    /// already or could not be kept.
    pub kept: Vec<KeptCited>,
}

/// What `claim.update_text` decided: as `claim.add`'s outcome.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// The text was updated.
    Updated(Box<Updated>),
    /// A cited version is above `keep.warn_mib` and `keep_confirmed` was
    /// not given: nothing written; the CLI asks and calls again, and a
    /// decline or a question that cannot be asked is `E3204`
    /// (`claim_add::size_confirmation_refused`).
    NeedsConfirmation {
        /// The version.
        version: VersionHandle,
        /// Its size in bytes.
        size: u64,
        /// The threshold in MiB.
        warn_mib: u64,
    },
}

impl Outcome {
    /// The update, when one happened.
    #[must_use]
    pub fn into_updated(self) -> Option<Updated> {
        match self {
            Outcome::Updated(u) => Some(*u),
            Outcome::NeedsConfirmation { .. } => None,
        }
    }
}

/// `tm claim update-text REF`: the revision, its check, and the keep of
/// each cited version not yet kept (section 9's row; R1). `keep_confirmed`
/// is the owner's answer to the size confirmation, as `claim.add`'s.
///
/// # Errors
/// `E6201` unknown ref; `E6202` a retracted or superseded claim, read
/// before the lock and again under it, or one another command revised
/// between the two reads (nothing recorded; run again); `E6301`
/// no span for the ref in the registered report; the check's codes;
/// `E3202` and the keep's `E3203`; `Error::Io` for a registered report that does not read, found before anything is recorded; the lock's and the append's.
/// An error after the commit names the revision recorded.
pub fn update_text(
    core: &mut Core,
    cap: &OwnerCap,
    claim_ref: ClaimRef,
    keep_confirmed: bool,
) -> Result<Outcome> {
    let (row, content, report_path) = {
        let mut tx = core.tx()?;
        let row = claim_row(&mut tx, claim_ref)?
            .ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))?;
        let content = revision_content(&mut tx, &row.current_revision)?;
        let path = reports(&mut tx)?
            .into_iter()
            .find(|r| Some(r.report) == row.report)
            .map(|r| r.path);
        tx.rollback()?;
        (row, content, path)
    };
    if row.state.is_final() {
        return Err(Error::code(
            Code::E6202,
            format!(
                "{claim_ref} is {}; its text is not updated",
                row.state.as_str()
            ),
        ));
    }
    let report_path = report_path.ok_or_else(|| {
        Error::code(
            Code::E6301,
            format!("{claim_ref}'s report is not registered"),
        )
    })?;
    let spans = spans_of_report(core, &report_path)?;
    let span = spans
        .into_iter()
        .find(|s| s.claim_ref == claim_ref)
        .ok_or_else(|| {
            Error::code(
                Code::E6301,
                format!("{report_path} has no span with ref={claim_ref}"),
            )
        })?;
    let mut next = content;
    next.sentence = span.text;
    let keeps = match plan_keeps(core, &next, keep_confirmed)? {
        Ok(k) => k,
        Err(crate::ops::claim_add::Outcome::NeedsConfirmation {
            version,
            size,
            warn_mib,
        }) => {
            return Ok(Outcome::NeedsConfirmation {
                version,
                size,
                warn_mib,
            });
        }
        Err(crate::ops::claim_add::Outcome::Added(_)) => {
            unreachable!("plan_keeps carries only a confirmation")
        }
    };
    let revised = revised_event(claim_ref, &next)?;
    let mut locked = core.lock(cap)?;
    // Every report must scan before anything is checked, kept or recorded
    // (full review row 27): the rescan after the commit reads them all.
    crate::ops::report_check::preflight(locked.core, None)?;
    // The text and the keeps above rest on the revision read before the
    // lock; another command may have retracted, superseded or revised the
    // claim since.
    let now = open_claim_under_lock(&mut locked, claim_ref)?;
    if now.current_revision != row.current_revision {
        return Err(revision_moved(
            claim_ref,
            &row.current_revision,
            &now.current_revision,
        ));
    }
    let actor = owner(cap);
    let ids = locked.preview_ids(&actor, std::slice::from_ref(&revised))?;
    let limit = locked.core.settings.rows_per_page();
    let checked = check(locked.core, claim_ref, &ids[0], row.kind, &next, limit)?;
    // The batch order of claim.add: the revision, its check, the keeps.
    let kept_now = keep_planned(&mut locked, keeps)?;
    let mut events = vec![revised, checked.event.clone()];
    events.extend(kept_now.iter().map(|(_, _, ev)| ev.clone()));
    let committed = locked.commit(&actor, &events)?;
    let own = committed.own();
    let done = format!("{claim_ref} was revised (event {})", own[0]);
    let kept = kept_now
        .iter()
        .enumerate()
        .map(|(i, (version, compressed_size, _))| KeptCited {
            version: *version,
            compressed_size: *compressed_size,
            event: own[2 + i].clone(),
        })
        .collect();
    rescan(locked.core).map_err(|e| e.after_commit(&done))?;
    locked.release().map_err(|e| e.after_commit(&done))?;
    Ok(Outcome::Updated(Box::new(Updated {
        sentence: next.sentence,
        revised: own[0].clone(),
        checked_event: own[1].clone(),
        check: checked,
        kept,
    })))
}

//! `tm claim ...` (section 9's `claim.add`, `claim.check`, `claim.review`,
//! `claim.update_text`, `claim.retract`, `claim.supersede`; section 10's
//! `claims.list`, `claims.show`, `claims.evidence`, `claims.history`,
//! `claims.citing_rows`).

use std::fmt::Write as _;

use serde_json::{Value, json};
use tm_core::api::{Kind, ReviewOutcome, VersionHandle};
use tm_core::ops::{
    claim_add, claim_check, claim_retract, claim_review, claim_supersede, claim_update_text,
};
use tm_core::read::Flag;
use tm_core::read::claims::{
    ListFilter, against_files, bytes_unavailable_reason, claims_citing_rows, claims_evidence,
    claims_history, claims_list_json, claims_show,
};
use tm_core::read::files::files_show;
use tm_owner_cap::OwnerCap;

use super::{Run, confirmed, flags_text, open, owner_done, query, verdict_json, verdict_text};
use crate::{ClaimAddArgs, ClaimCmd, KindArg, OutcomeArg};

fn add_args(a: &ClaimAddArgs) -> claim_add::Args {
    claim_add::Args {
        report: a.report.clone(),
        expected_ref: a.r#ref,
        sentence: a.sentence.clone(),
        cited: a.cited.clone(),
        steps_file: a.steps.clone(),
        assert_file: a.assert_file.clone(),
        kind: match a.kind {
            KindArg::Quantitative => Kind::Quantitative,
            KindArg::Qualitative => Kind::Qualitative,
            KindArg::Mixed => Kind::Mixed,
        },
        // An empty `--qualifiers` is no qualifiers: one spelling of
        // "none" in the recorded body.
        qualifiers: a.qualifiers.clone().filter(|q| !q.is_empty()),
        keep_confirmed: false,
    }
}

/// The reason beside a not-checkable assertion, as the claim page states
/// it (11.20): `files.show` for each file the verdict's `against` names,
/// handed to the read interface's pure function.
fn unavailable_reason(
    core: &mut tm_core::Core,
    body: &serde_json::Map<String, Value>,
) -> tm_core::Result<Option<String>> {
    let mut shows = Vec::new();
    for file in against_files(body) {
        shows.push(files_show(core, &file.to_string())?);
    }
    Ok(bytes_unavailable_reason(body, &shows))
}

/// The standard-error line for one cited version whose file on disk
/// differed from the pinned version at check time (7.3, owner ruling m2):
/// the difference, and what the next scan does with it where that can be
/// said ([`claim_check::NextScan`]), never a flag (owner ruling on punch
/// list items 9 and 14, 2026-12-19).
fn disk_differs_line(d: &claim_check::DiskDiffers) -> String {
    let what = if d.directory { "directory" } else { "file" };
    let head = format!(
        "{}: the {what} on disk differs from the pinned version",
        d.version
    );
    match d.next_scan {
        claim_check::NextScan::NoNewVersion => format!(
            "{head}; it holds {}, already recorded, so the next scan records no new version",
            d.latest
        ),
        claim_check::NextScan::NewVersion => format!(
            "{head}; the next tm status records it as a new version, labeled metadata only if that scan finds its content unchanged from {} (for a file above hashing.inline_threshold, tm status --hash)",
            d.latest
        ),
        claim_check::NextScan::Unstated => head,
    }
}

/// 7.3 (owner ruling m2, 2026-12-16): one line on standard error for each
/// cited version whose file on disk differed from the pinned version at
/// check time ([`disk_differs_line`]): the difference, and what the next
/// scan does with it where that can be said, never a flag (owner ruling on
/// punch list items 9 and 14, 2026-12-19); standard output and `--json`
/// are unchanged.
fn warn_disk_differs(checked: &claim_check::Checked) {
    for d in &checked.disk_differs {
        eprintln!("{}", disk_differs_line(d));
    }
}

/// Ask the size confirmation `tm file keep` asks for keeping `version`
/// with a claim; `E3204` when it is declined or cannot be answered (D1).
fn confirm_keep(versions: &[(VersionHandle, u64)], warn_mib: u64) -> tm_core::Result<()> {
    let question = if versions.len() == 1 {
        format!(
            "{} is above keep.warn_mib ({warn_mib} MiB); keep its bytes with the claim?",
            claim_add::versions_text(versions)
        )
    } else {
        format!(
            "{} are above keep.warn_mib ({warn_mib} MiB); keep the bytes of all {} with the claim?",
            claim_add::versions_text(versions),
            versions.len()
        )
    };
    if confirmed(&question) {
        Ok(())
    } else {
        Err(claim_add::size_confirmation_refused(versions, warn_mib))
    }
}

/// Run an add or a supersede, asking the confirmation `tm file keep` asks
/// when a cited version is above `keep.warn_mib` (section 9's `claim.add`
/// row): a `y` on standard input confirms; a decline, or a question that
/// cannot be asked (standard input ended or did not read), is `E3204`,
/// nothing recorded (owner ruling D1). `tm file keep`'s own decline is
/// unchanged.
fn add_confirming(
    core: &mut tm_core::Core,
    mut args: claim_add::Args,
    run: impl Fn(&mut tm_core::Core, &claim_add::Args) -> tm_core::Result<claim_add::Outcome>,
) -> Run {
    let mut outcome = run(core, &args)?;
    if let claim_add::Outcome::NeedsConfirmation { versions, warn_mib } = &outcome {
        confirm_keep(versions, *warn_mib)?;
        args.keep_confirmed = true;
        outcome = run(core, &args)?;
    }
    match outcome {
        claim_add::Outcome::Added(a) => {
            warn_disk_differs(&a.check);
            // The claim is on the chain: a failure from here on says so.
            let unavailable = unavailable_reason(core, a.check.event.body())
                .map_err(|e| e.after_commit(&claim_add::recorded(a.claim_ref, &a.event)))?;
            added(core, &a, unavailable.as_deref())
        }
        claim_add::Outcome::NeedsConfirmation { versions, warn_mib } => {
            Err(claim_add::size_confirmation_refused(&versions, warn_mib))
        }
    }
}

/// What an add or a supersede prints: the ref, the two events, the
/// versions kept, the verdict, the flags, the spans found.
fn added(core: &tm_core::Core, added: &claim_add::Added, unavailable: Option<&str>) -> Run {
    let body = added.check.event.body();
    let flags: Vec<Value> = added.flags.iter().map(Flag::to_json).collect();
    let mut text = String::new();
    let _ = writeln!(
        text,
        "{} added ({} span(s) with its ref in the registered reports)",
        added.claim_ref, added.spans
    );
    for k in &added.kept {
        let _ = writeln!(
            text,
            "kept {} ({} bytes compressed)",
            k.version, k.compressed_size
        );
    }
    text.push_str(&verdict_text(body, unavailable));
    text.push_str(&flags_text(&flags));
    owner_done(
        core,
        json!({
            "ref": added.claim_ref.to_string(),
            "event": added.event.as_str(),
            "checked_event": added.checked_event.as_str(),
            "kept": added.kept.iter().map(|k| json!({
                "version": k.version.to_string(),
                "compressed_size": k.compressed_size,
                "event": k.event.as_str(),
            })).collect::<Vec<_>>(),
            "verdict": verdict_json(body),
            "flags": flags,
            "spans": added.spans,
        }),
        text.trim_end().to_owned(),
    )
}

#[allow(clippy::too_many_lines, reason = "one arm per verb of the object")]
pub fn run(cap: &OwnerCap, cmd: ClaimCmd) -> Run {
    let mut core = open()?;
    match cmd {
        ClaimCmd::Add(a) => add_confirming(&mut core, add_args(&a), |core, args| {
            claim_add::add(core, cap, args)
        }),
        ClaimCmd::Supersede { old, add } => {
            add_confirming(&mut core, add_args(&add), |core, args| {
                claim_supersede::supersede(core, cap, old, args)
            })
        }
        ClaimCmd::Show {
            r#ref: claim_ref,
            limit,
        } => query(claims_show(&mut core, claim_ref, limit)?),
        ClaimCmd::Evidence {
            r#ref: claim_ref,
            limit,
        } => query(claims_evidence(&mut core, claim_ref, limit)?),
        ClaimCmd::CitingRows {
            r#ref: claim_ref,
            limit,
        } => query(claims_citing_rows(&mut core, claim_ref, limit)?),
        ClaimCmd::History { r#ref: claim_ref } => query(claims_history(&mut core, claim_ref)?),
        ClaimCmd::List {
            ref_prefix,
            state,
            kind,
            cited,
            flag,
            report,
        } => query(claims_list_json(
            &mut core,
            &ListFilter {
                ref_prefix,
                state,
                kind,
                cited,
                flag,
                report,
            },
        )?),
        ClaimCmd::Check { r#ref: claim_ref } => {
            let r = claim_check::recheck(&mut core, cap, claim_ref)?;
            let body = r.checked.event.body();
            let unavailable = unavailable_reason(&mut core, body).map_err(|e| {
                e.after_commit(&format!(
                    "{claim_ref}'s check was recorded (event {})",
                    r.event
                ))
            })?;
            let mut text = format!("{claim_ref} checked again ({})\n", r.event);
            text.push_str(&verdict_text(body, unavailable.as_deref()));
            owner_done(
                &core,
                json!({"ref": claim_ref.to_string(), "checked_event": r.event.as_str(), "verdict": verdict_json(body)}),
                text.trim_end().to_owned(),
            )
        }
        ClaimCmd::Review {
            r#ref: claim_ref,
            outcome,
            note,
        } => {
            let outcome = match outcome {
                OutcomeArg::Confirmed => ReviewOutcome::Confirmed,
                OutcomeArg::Disputed => ReviewOutcome::Disputed,
                OutcomeArg::Question => ReviewOutcome::Question,
            };
            let ev = claim_review::review(&mut core, cap, claim_ref, outcome, note.clone())?;
            owner_done(
                &core,
                json!({"ref": claim_ref.to_string(), "outcome": outcome.as_str(), "note": note, "event": ev.as_str()}),
                format!("{claim_ref} reviewed: {}", outcome.as_str()),
            )
        }
        ClaimCmd::UpdateText { r#ref: claim_ref } => {
            // The add's confirmation pattern (D1): ask once, call again.
            let mut outcome = claim_update_text::update_text(&mut core, cap, claim_ref, false)?;
            if let claim_update_text::Outcome::NeedsConfirmation { versions, warn_mib } = &outcome {
                confirm_keep(versions, *warn_mib)?;
                outcome = claim_update_text::update_text(&mut core, cap, claim_ref, true)?;
            }
            let u = match outcome {
                claim_update_text::Outcome::Updated(u) => *u,
                claim_update_text::Outcome::NeedsConfirmation { versions, warn_mib } => {
                    return Err(claim_add::size_confirmation_refused(&versions, warn_mib));
                }
            };
            warn_disk_differs(&u.check);
            let body = u.check.event.body();
            let unavailable = unavailable_reason(&mut core, body).map_err(|e| {
                e.after_commit(&format!("{claim_ref} was revised (event {})", u.revised))
            })?;
            let mut text = format!("{claim_ref} revised: sentence is now {:?}\n", u.sentence);
            for k in &u.kept {
                let _ = writeln!(
                    text,
                    "kept {} ({} bytes compressed): the first revision citing it with its bytes at hand",
                    k.version, k.compressed_size
                );
            }
            text.push_str(&verdict_text(body, unavailable.as_deref()));
            owner_done(
                &core,
                json!({
                    "ref": claim_ref.to_string(),
                    "sentence": u.sentence,
                    "revised": u.revised.as_str(),
                    "checked_event": u.checked_event.as_str(),
                    "kept": u.kept.iter().map(|k| json!({
                        "version": k.version.to_string(),
                        "compressed_size": k.compressed_size,
                        "event": k.event.as_str(),
                    })).collect::<Vec<_>>(),
                    "verdict": verdict_json(body),
                }),
                text.trim_end().to_owned(),
            )
        }
        ClaimCmd::Retract {
            r#ref: claim_ref,
            reason,
        } => {
            let ev = claim_retract::retract(&mut core, cap, claim_ref, &reason)?;
            owner_done(
                &core,
                json!({"ref": claim_ref.to_string(), "reason": reason, "event": ev.as_str()}),
                format!("{claim_ref} retracted: {reason}"),
            )
        }
    }
}

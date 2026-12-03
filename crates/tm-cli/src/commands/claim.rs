//! `tm claim ...` (section 9's `claim.add`, `claim.check`, `claim.review`,
//! `claim.update_text`, `claim.retract`, `claim.supersede`; section 10's
//! `claims.list`, `claims.show`, `claims.evidence`, `claims.history`,
//! `claims.citing_rows`).

use std::fmt::Write as _;

use serde_json::{Value, json};
use tm_core::api::{ClaimRef, Kind, ReportHandle, ReviewOutcome, State};
use tm_core::ops::{
    claim_add, claim_check, claim_retract, claim_review, claim_supersede, claim_update_text,
};
use tm_core::read::Flag;
use tm_core::read::claims::{
    ListFilter, claims_citing_rows, claims_evidence, claims_history, claims_list_json, claims_show,
};
use tm_core::{Code, Error, FormatError};
use tm_owner_cap::OwnerCap;

use super::{Run, done, flags_text, harness_note, open, query, verdict_json, verdict_text};
use crate::{ClaimAddArgs, ClaimCmd, KindArg, OutcomeArg};

/// A ref argument, `E6201` when the text is not one.
pub fn ref_arg(text: &str) -> Result<ClaimRef, Error> {
    ClaimRef::parse(text).ok_or_else(|| {
        Error::Format(FormatError::new(
            Code::E6201,
            format!("{text:?} is not a claim ref (C<n> or S<n>.<m>)"),
        ))
    })
}

fn add_args(a: &ClaimAddArgs) -> Result<claim_add::Args, Error> {
    let expected_ref = match &a.r#ref {
        Some(r) => Some(ref_arg(r)?),
        None => None,
    };
    Ok(claim_add::Args {
        report: a.report.clone(),
        expected_ref,
        sentence: a.sentence.clone(),
        cited: a.cited.clone(),
        steps_file: a.steps.clone(),
        assert_file: a.assert_file.clone(),
        kind: match a.kind {
            KindArg::Quantitative => Kind::Quantitative,
            KindArg::Qualitative => Kind::Qualitative,
            KindArg::Mixed => Kind::Mixed,
        },
        qualifiers: a.qualifiers.clone(),
    })
}

/// What an add or a supersede prints: the ref, the two events, the
/// verdict, the flags, the spans found.
fn added(core: &tm_core::Core, added: &claim_add::Added) -> Run {
    let body = added.check.event.body();
    let flags: Vec<Value> = added.flags.iter().map(Flag::to_json).collect();
    let mut text = harness_note(core);
    let _ = writeln!(
        text,
        "{} added ({} spans in the report)",
        added.claim_ref, added.spans
    );
    text.push_str(&verdict_text(body));
    text.push_str(&flags_text(&flags));
    done(
        json!({
            "ref": added.claim_ref.to_string(),
            "event": added.event.as_str(),
            "checked_event": added.checked_event.as_str(),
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
        ClaimCmd::Add(a) => {
            let args = add_args(&a)?;
            let r = claim_add::add(&mut core, cap, &args)?;
            added(&core, &r)
        }
        ClaimCmd::Supersede { old, add } => {
            let args = add_args(&add)?;
            let r = claim_supersede::supersede(&mut core, cap, ref_arg(&old)?, &args)?;
            added(&core, &r)
        }
        ClaimCmd::Show {
            r#ref: claim_ref,
            limit,
        } => query(claims_show(&mut core, ref_arg(&claim_ref)?, limit)?),
        ClaimCmd::Evidence {
            r#ref: claim_ref,
            limit,
        } => query(claims_evidence(&mut core, ref_arg(&claim_ref)?, limit)?),
        ClaimCmd::CitingRows {
            r#ref: claim_ref,
            limit,
        } => query(claims_citing_rows(&mut core, ref_arg(&claim_ref)?, limit)?),
        ClaimCmd::History { r#ref: claim_ref } => {
            query(claims_history(&mut core, ref_arg(&claim_ref)?)?)
        }
        ClaimCmd::List {
            ref_prefix,
            state,
            kind,
            cited,
            flag,
            report,
        } => {
            let filter = ListFilter {
                ref_prefix,
                state: state.map(|s| {
                    State::parse(&s).unwrap_or_else(|| {
                        usage(&format!(
                            "--state takes added, reviewed, retracted, or superseded, not {s:?}"
                        ))
                    })
                }),
                kind: kind.map(|k| {
                    Kind::parse(&k).unwrap_or_else(|| {
                        usage(&format!(
                            "--kind takes quantitative, qualitative, or mixed, not {k:?}"
                        ))
                    })
                }),
                cited: match cited {
                    Some(c) => Some(super::file::version_arg(&c)?),
                    None => None,
                },
                flag,
                report: match report {
                    Some(r) => Some(ReportHandle::parse(&r).ok_or_else(|| {
                        Error::Format(FormatError::new(
                            Code::E6201,
                            format!("{r:?} is not a report handle T<n>"),
                        ))
                    })?),
                    None => None,
                },
            };
            query(claims_list_json(&mut core, &filter)?)
        }
        ClaimCmd::Check { r#ref: claim_ref } => {
            let r = claim_check::recheck(&mut core, cap, ref_arg(&claim_ref)?)?;
            let body = r.checked.event.body();
            let mut text = format!("{claim_ref} checked again ({})\n", r.event);
            text.push_str(&verdict_text(body));
            done(
                json!({"ref": claim_ref, "checked_event": r.event.as_str(), "verdict": verdict_json(body)}),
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
            let ev =
                claim_review::review(&mut core, cap, ref_arg(&claim_ref)?, outcome, note.clone())?;
            done(
                json!({"ref": claim_ref, "outcome": outcome.as_str(), "note": note, "event": ev.as_str()}),
                format!("{claim_ref} reviewed: {}", outcome.as_str()),
            )
        }
        ClaimCmd::UpdateText { r#ref: claim_ref } => {
            let u = claim_update_text::update_text(&mut core, cap, ref_arg(&claim_ref)?)?;
            let body = u.check.event.body();
            let mut text = format!("{claim_ref} revised: sentence is now {:?}\n", u.sentence);
            text.push_str(&verdict_text(body));
            done(
                json!({
                    "ref": claim_ref,
                    "sentence": u.sentence,
                    "revised": u.revised.as_str(),
                    "checked_event": u.checked_event.as_str(),
                    "verdict": verdict_json(body),
                }),
                text.trim_end().to_owned(),
            )
        }
        ClaimCmd::Retract {
            r#ref: claim_ref,
            reason,
        } => {
            let ev = claim_retract::retract(&mut core, cap, ref_arg(&claim_ref)?, &reason)?;
            done(
                json!({"ref": claim_ref, "reason": reason, "event": ev.as_str()}),
                format!("{claim_ref} retracted: {reason}"),
            )
        }
    }
}

/// A flag value clap accepted but the Core's enumeration does not: a usage
/// fault, exit 2.
fn usage(msg: &str) -> ! {
    eprintln!("tm claim list: {msg}");
    std::process::exit(2);
}

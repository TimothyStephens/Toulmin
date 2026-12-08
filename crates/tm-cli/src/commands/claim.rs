//! `tm claim ...` (section 9's `claim.add`, `claim.check`, `claim.review`,
//! `claim.update_text`, `claim.retract`, `claim.supersede`; section 10's
//! `claims.list`, `claims.show`, `claims.evidence`, `claims.history`,
//! `claims.citing_rows`).

use std::fmt::Write as _;

use serde_json::{Value, json};
use tm_core::api::{Kind, ReviewOutcome};
use tm_core::ops::{
    claim_add, claim_check, claim_retract, claim_review, claim_supersede, claim_update_text,
};
use tm_core::read::Flag;
use tm_core::read::claims::{
    ListFilter, claims_citing_rows, claims_evidence, claims_history, claims_list_json, claims_show,
};
use tm_owner_cap::OwnerCap;

use super::{Run, flags_text, open, owner_done, query, verdict_json, verdict_text};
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
        qualifiers: a.qualifiers.clone(),
    }
}

/// What an add or a supersede prints: the ref, the two events, the
/// verdict, the flags, the spans found.
fn added(core: &tm_core::Core, added: &claim_add::Added) -> Run {
    let body = added.check.event.body();
    let flags: Vec<Value> = added.flags.iter().map(Flag::to_json).collect();
    let mut text = String::new();
    let _ = writeln!(
        text,
        "{} added ({} spans in the report)",
        added.claim_ref, added.spans
    );
    text.push_str(&verdict_text(body));
    text.push_str(&flags_text(&flags));
    owner_done(
        core,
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
            let r = claim_add::add(&mut core, cap, &add_args(&a))?;
            added(&core, &r)
        }
        ClaimCmd::Supersede { old, add } => {
            let r = claim_supersede::supersede(&mut core, cap, old, &add_args(&add))?;
            added(&core, &r)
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
            let mut text = format!("{claim_ref} checked again ({})\n", r.event);
            text.push_str(&verdict_text(body));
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
            let u = claim_update_text::update_text(&mut core, cap, claim_ref)?;
            let body = u.check.event.body();
            let mut text = format!("{claim_ref} revised: sentence is now {:?}\n", u.sentence);
            text.push_str(&verdict_text(body));
            owner_done(
                &core,
                json!({
                    "ref": claim_ref.to_string(),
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
            let ev = claim_retract::retract(&mut core, cap, claim_ref, &reason)?;
            owner_done(
                &core,
                json!({"ref": claim_ref.to_string(), "reason": reason, "event": ev.as_str()}),
                format!("{claim_ref} retracted: {reason}"),
            )
        }
    }
}

//! `tm apply` and the target that changed since the export (11.15; 5.4;
//! apply-path hunt of the probe campaign, round 2): a claim retracted or
//! superseded after the file's `chain_head` is `E8101`, like one revised;
//! a claim already closed at the export is reviewable, as the direct
//! command allows; and the `report_fingerprint` a review records is the
//! report's when the event is written, not when the plan was made.

use tm_core::Code;
use tm_core::api::ClaimRef;
use tm_core::ops::{apply, claim_retract};
use tm_core::read::claims::claims_show;
use tm_core::view::actions::Export;

use crate::common::Fx;

fn r(s: &str) -> ClaimRef {
    ClaimRef::parse(s).unwrap()
}

/// An action file ticking `claim_ref` confirmed at its current revision,
/// against the chain's head now.
fn tick(fx: &mut Fx, claim_ref: &str, name: &str) -> std::path::PathBuf {
    let show = claims_show(&mut fx.core, r(claim_ref), None).unwrap();
    let head = fx.core.record().head().unwrap();
    let export = Export {
        chain_head: head.last_id.as_str().to_owned(),
        exported_at: fx.core.at.clone(),
    };
    let file = export.action_file(&[(
        claim_ref,
        show["current_revision"].as_str().unwrap(),
        "confirmed",
        Some("ticked in the view"),
    )]);
    let path = fx.tmp.path().join(name);
    std::fs::write(&path, file.to_string()).unwrap();
    path
}

/// A retraction after the export makes the item outdated; one before the
/// export does not.
#[test]
fn a_claim_retracted_since_the_export_is_an_outdated_action() {
    let mut fx = Fx::with_claims();
    let path = tick(&mut fx, "C3", "before.json");
    claim_retract::retract(&mut fx.core, &fx.cap, r("C3"), "withdrawn after the export").unwrap();
    let e = apply::plan(&mut fx.core, &path).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E8101), "{e}");
    assert!(
        e.to_string().contains("retracted since the export"),
        "the refusal names the change: {e}"
    );

    // The reviewer saw the claim closed: a review is a line, not a state.
    let path = tick(&mut fx, "C3", "after.json");
    let plan =
        apply::plan(&mut fx.core, &path).expect("a closed claim at the export is reviewable");
    apply::commit(&mut fx.core, &fx.cap, &plan).unwrap();
    let show = claims_show(&mut fx.core, r("C3"), None).unwrap();
    assert_eq!(show["state"], "retracted", "{show}");
    assert_eq!(show["reviews"].as_array().map(Vec::len), Some(1), "{show}");
}

/// A retraction between the plan and the owner's confirmation is caught
/// under the lock, and nothing is recorded.
#[test]
fn a_claim_retracted_after_the_plan_is_refused_under_the_lock() {
    let mut fx = Fx::with_claims();
    let path = tick(&mut fx, "C4", "plan.json");
    let plan = apply::plan(&mut fx.core, &path).unwrap();
    claim_retract::retract(&mut fx.core, &fx.cap, r("C4"), "withdrawn at the prompt").unwrap();
    let e = apply::commit(&mut fx.core, &fx.cap, &plan).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E8101), "{e}");
    assert!(e.to_string().contains("nothing was recorded"), "{e}");
    let show = claims_show(&mut fx.core, r("C4"), None).unwrap();
    assert_eq!(show["reviews"].as_array().map(Vec::len), Some(0), "{show}");
}

/// The fingerprint recorded is the report's at commit time.
#[test]
fn a_review_records_the_report_as_it_is_when_the_event_is_written() {
    let mut fx = Fx::with_claims();
    let path = tick(&mut fx, "C5", "ticks.json");
    let plan = apply::plan(&mut fx.core, &path).unwrap();
    let report = fx.repo.join("report.md");
    let mut text = std::fs::read_to_string(&report).unwrap();
    text.push_str("\nA closing paragraph added while the owner read the plan.\n");
    std::fs::write(&report, &text).unwrap();
    let now = tm_fsfacts::hash::fingerprint_of(text.as_bytes());
    apply::commit(&mut fx.core, &fx.cap, &plan).unwrap();
    let event = fx
        .core
        .project
        .record
        .events_of_type("claim.reviewed")
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let body = &event.line.envelope["body"];
    assert_eq!(
        body["report_fingerprint"].as_str(),
        Some(now.as_str()),
        "the fingerprint is the report's at the write, not at the plan: {body}"
    );
    assert_ne!(
        plan.items[0].event.body()["report_fingerprint"].as_str(),
        Some(now.as_str()),
        "the plan's own event named the earlier report"
    );
}

//! CUJ 5 (a to c, owner claims): a typo fixed in the report and
//! `tm claim update-text` clears the drift; a wrong claim retracted stays
//! visible with the `retracted` label and its span is flagged; a claim
//! superseded by a more careful one gets the `superseded` label and the new
//! ref points back at it. Nothing is overwritten.

use tm_claims::drift::Drift;
use tm_core::Code;
use tm_core::api::ClaimRef;
use tm_core::ops::{claim_retract, claim_supersede, claim_update_text, report_check};
use tm_core::read::claims::claims_show;
use tm_core::read::flags::flags_list;

use crate::common::Fx;

fn r(s: &str) -> ClaimRef {
    ClaimRef::parse(s).unwrap()
}

#[test]
fn update_text_clears_the_drift_and_keeps_the_history() {
    let mut fx = Fx::with_claims();
    let report = std::fs::read_to_string(fx.repo.join("report.md")).unwrap();
    std::fs::write(
        fx.repo.join("report.md"),
        report.replace(
            "[Eight genes are upregulated]",
            "[Eight genes are up-regulated]",
        ),
    )
    .unwrap();
    let drifts = report_check::check(&mut fx.core, Some("T1")).unwrap();
    let c3 = drifts.iter().find(|d| d.span.claim_ref == r("C3")).unwrap();
    assert_eq!(c3.drift, Some(Drift::Drifted), "C3's span drifted");
    let drifted = flags_list(&mut fx.core, Some("text drifted"), None).unwrap();
    assert_eq!(
        drifted.len(),
        1,
        "exactly one span is flagged text drifted; got {:?}",
        drifted.iter().map(|f| &f.subject).collect::<Vec<_>>()
    );
    // 5.6: `text drifted` is a flag on the claim (G11: `tm status` flags
    // that claim); the reason names the span.
    assert_eq!(
        (
            drifted[0].subject_kind.as_str(),
            drifted[0].subject.as_str()
        ),
        ("claim", "C3"),
        "looked for the flag on claim C3; got {:?}",
        drifted[0]
    );
    assert!(
        drifted[0].reason.contains("T1:"),
        "the reason names the span (T1:<line>:<pos>); got {}",
        drifted[0].reason
    );
    let updated = claim_update_text::update_text(&mut fx.core, &fx.cap, r("C3"), false)
        .unwrap()
        .into_updated()
        .expect("no keep asked for confirmation");
    assert_eq!(updated.sentence, "Eight genes are up-regulated");
    assert_eq!(
        updated.check.event.body()["assertion"]["outcome"],
        "holds",
        "both checks re-run; the group count still holds"
    );
    let drifted = flags_list(&mut fx.core, Some("text drifted"), None).unwrap();
    assert!(
        drifted.is_empty(),
        "the drift is cleared; got {:?}",
        drifted.iter().map(|f| &f.subject).collect::<Vec<_>>()
    );
    let show = claims_show(&mut fx.core, r("C3"), None).unwrap();
    let revisions = show["revisions"].as_array().unwrap();
    assert_eq!(
        revisions.len(),
        2,
        "the earlier sentence stays in the history; {show}"
    );
    assert_eq!(
        revisions[0]["content"]["sentence"], "Eight genes are upregulated",
        "{show}"
    );
    assert_eq!(
        show["current"]["sentence"], "Eight genes are up-regulated",
        "{show}"
    );
    assert_eq!(
        show["verdicts"].as_array().unwrap().len(),
        2,
        "a verdict per revision; {show}"
    );
}

#[test]
fn retract_keeps_the_claim_visible_and_flags_its_span() {
    let mut fx = Fx::with_claims();
    let ev = claim_retract::retract(
        &mut fx.core,
        &fx.cap,
        r("C9"),
        "wrong contrast; C1 and C2 cover it",
    )
    .unwrap();
    assert!(ev.as_str().starts_with("sha256:"));
    let show = claims_show(&mut fx.core, r("C9"), None).unwrap();
    assert_eq!(show["state"], "retracted", "{show}");
    let labels: Vec<&str> = show["flags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert!(
        labels.contains(&"retracted"),
        "looked for the retracted label; got {labels:?}"
    );
    assert!(
        labels.contains(&"points at a retracted claim"),
        "looked for the span flag; got {labels:?}"
    );
    assert!(
        !labels.contains(&"promoted, not reviewed"),
        "a retract clears promoted, not reviewed (5.6); got {labels:?}"
    );
    // The reason names C1 and C2; C9's span flag stays C9's.
    for other in ["C1", "C2"] {
        let show = claims_show(&mut fx.core, r(other), None).unwrap();
        let names: Vec<&str> = show["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap())
            .collect();
        assert!(
            !names.contains(&"points at a retracted claim"),
            "{other} shows no flag of C9's span; got {names:?}"
        );
    }
    let e = claim_retract::retract(&mut fx.core, &fx.cap, r("C9"), "again").unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E6202),
        "a second retract is E6202; got {e}"
    );
    let e = claim_update_text::update_text(&mut fx.core, &fx.cap, r("C9"), false).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E6202),
        "update-text on a retracted claim is E6202; got {e}"
    );
}

#[test]
fn supersede_creates_a_new_ref_that_points_back() {
    let mut fx = Fx::with_claims();
    let mut args = fx.claim_args(6);
    args.expected_ref = Some(r("C11"));
    args.sentence = "Exactly three genes pass padj below 0.01".into();
    let added = claim_supersede::supersede(&mut fx.core, &fx.cap, r("C6"), &args)
        .unwrap()
        .into_added()
        .expect("no keep asked for confirmation");
    assert_eq!(added.claim_ref, r("C11"), "the next C<n>");
    assert_eq!(added.check.event.body()["assertion"]["outcome"], "holds");
    let old = claims_show(&mut fx.core, r("C6"), None).unwrap();
    assert_eq!(old["state"], "superseded", "{old}");
    assert_eq!(old["superseded_by"], "C11", "{old}");
    let new = claims_show(&mut fx.core, r("C11"), None).unwrap();
    assert_eq!(new["supersedes"], "C6", "{new}");
    let span_flags = flags_list(&mut fx.core, Some("points at a superseded claim"), None).unwrap();
    assert_eq!(
        span_flags.len(),
        1,
        "C6's span still carries ref=C6; got {span_flags:?}"
    );
    assert!(
        span_flags[0].reason.contains("C11"),
        "the flag names the replacement; got {}",
        span_flags[0].reason
    );
    let e = claim_supersede::supersede(&mut fx.core, &fx.cap, r("C6"), &args).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E6202),
        "C6 is already superseded; got {e}"
    );
}

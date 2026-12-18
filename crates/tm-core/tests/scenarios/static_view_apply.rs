//! The review round trip (CUJ 4, gate A's part): the owner exports the
//! view, ticks "confirm" on a claim page, saves the action file the page's
//! script assembles, and runs `tm apply`, which prints one line per item,
//! asks for confirmation, and commits each review with `source:
//! static-view`; an action file whose target was revised since the export
//! is refused with `E8101`, one from another chain with `E8104`.

use tm_core::Code;
use tm_core::api::ClaimRef;
use tm_core::ops::{apply, claim_update_text};
use tm_core::read::claims::claims_show;
use tm_core::view::actions::Export;

use crate::common::Fx;

fn tm_review(html: &str) -> serde_json::Value {
    let marker = "id=\"tm-review\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = start + html[start..].find("</script>").unwrap();
    serde_json::from_str(&html[start..end]).unwrap()
}

#[test]
fn a_review_ticked_in_the_static_view_lands_on_the_chain_through_apply() {
    let mut fx = Fx::with_claims();
    let out = fx.export("review");
    let c1 = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
    let c2 = std::fs::read_to_string(out.join("claims/C2.html")).unwrap();
    let r1 = tm_review(&c1);
    let r2 = tm_review(&c2);
    assert_eq!(
        r1["chain_head"], r2["chain_head"],
        "one export, one chain head"
    );
    let export = Export {
        chain_head: r1["chain_head"].as_str().unwrap().to_owned(),
        exported_at: r1["exported_at"].as_str().unwrap().to_owned(),
    };
    let file = export.action_file(&[
        (
            "C1",
            r1["revision"].as_str().unwrap(),
            "confirmed",
            Some("re-derived by hand"),
        ),
        (
            "C2",
            r2["revision"].as_str().unwrap(),
            "disputed",
            Some("the paper overstates it"),
        ),
    ]);
    Export::validate(&file).expect("the assembled file passes tm-formats' validator (item 19a)");
    let path = out.join("actions.json");
    std::fs::write(&path, file.to_string()).unwrap();

    let plan = apply::plan(&mut fx.core, &path).expect("tm apply reads the plan");
    let lines = plan.lines();
    assert_eq!(lines.len(), 2, "one line per item; got {lines:?}");
    assert!(
        lines[0].starts_with("claim.review C1 @ sha256:"),
        "the line names the target and revision; got {}",
        lines[0]
    );
    assert!(!plan.needs_override(), "a review sets no override");
    let ids =
        apply::commit(&mut fx.core, &fx.cap, &plan).expect("tm apply commits after confirmation");
    assert_eq!(ids.len(), 2, "two claim.reviewed events; got {ids:?}");
    let show = claims_show(&mut fx.core, ClaimRef::parse("C1").unwrap(), None).unwrap();
    assert_eq!(show["state"], "reviewed", "{show}");
    assert_eq!(show["reviews"][0]["outcome"], "confirmed", "{show}");
    assert_eq!(show["reviews"][0]["note"], "re-derived by hand", "{show}");
    let show2 = claims_show(&mut fx.core, ClaimRef::parse("C2").unwrap(), None).unwrap();
    assert_eq!(show2["reviews"][0]["outcome"], "disputed", "{show2}");
    // The events carry source static-view (5.4's apply row).
    let event = fx
        .core
        .project
        .record
        .events_of_type("claim.reviewed")
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let line = &event.line.envelope;
    assert_eq!(
        line["src"]["source"], "static-view",
        "a review from the view is marked so; {line}"
    );

    // Revised since the export: E8101 names the item.
    let report = std::fs::read_to_string(fx.repo.join("report.md")).unwrap();
    std::fs::write(
        fx.repo.join("report.md"),
        report.replace(
            "[G05 has the fifth highest fold change among significant genes]",
            "[G05 has the fifth-highest fold change among significant genes]",
        ),
    )
    .unwrap();
    claim_update_text::update_text(&mut fx.core, &fx.cap, ClaimRef::parse("C1").unwrap(), false)
        .unwrap();
    let e = apply::plan(&mut fx.core, &path).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E8101),
        "looked for E8101 outdated action; got {e}"
    );
    // Another chain's head: E8104.
    let mut other = file.clone();
    other["chain_head"] = serde_json::Value::String(format!("sha256:{}", "0".repeat(64)));
    std::fs::write(out.join("other.json"), other.to_string()).unwrap();
    let e = apply::plan(&mut fx.core, &out.join("other.json")).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E8104),
        "looked for E8104; got {e}"
    );
    // A held-back op: E8102.
    let held = serde_json::json!({"actions": 1, "exported_at": export.exported_at, "chain_head": export.chain_head,
        "items": [{"op": "run.approve", "code_version": "x"}]});
    std::fs::write(out.join("held.json"), held.to_string()).unwrap();
    let e = apply::plan(&mut fx.core, &out.join("held.json")).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E8102),
        "looked for E8102; got {e}"
    );
}

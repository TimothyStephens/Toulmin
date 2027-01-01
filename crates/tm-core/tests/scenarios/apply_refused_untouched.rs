//! A refused `tm apply` leaves the chain and the Core as they were (item
//! 74; naive-agent probe campaign, round 2): a plan refused before the
//! lock (`E8104`, another chain's head) touches nothing, a plan refused
//! under the lock (`E8101`, a target revised since the plan) appends no
//! batch, and either way the Core's source label is `cli` again, so a
//! later event of the same Core carries `src.source: cli`, not
//! `static-view`.

use serde_json::Value;
use tm_claims::reviews::ReviewOutcome;
use tm_core::Code;
use tm_core::api::ClaimRef;
use tm_core::ops::{apply, claim_review, claim_update_text};
use tm_core::read::claims::claims_show;
use tm_core::view::actions::Export;
use tm_formats::envelope::SourceKind;
use tm_record::{Head, segment};

use crate::common::Fx;

fn r(s: &str) -> ClaimRef {
    ClaimRef::parse(s).unwrap()
}

/// `HEAD` and the open segment's bytes.
fn chain(fx: &Fx) -> (Head, Vec<u8>) {
    let record = fx.core.record();
    let head = record.head().unwrap();
    let bytes = std::fs::read(segment::plain_path(&record.main_dir(), head.segment)).unwrap();
    (head, bytes)
}

/// `head` with the one field a lock moves without a batch zeroed.
fn without_epoch(head: &Head) -> Head {
    Head {
        epoch: 0,
        ..head.clone()
    }
}

/// A refused apply, before or under the lock, appends nothing and leaves
/// the Core writing later events as `cli`.
#[test]
fn a_refused_apply_leaves_the_chain_head_and_the_source_label_as_they_were() {
    let mut fx = Fx::with_claims();
    assert_eq!(fx.core.source.source, SourceKind::Cli);
    let show = claims_show(&mut fx.core, r("C3"), None).unwrap();
    let head = fx.core.record().head().unwrap();
    let export = Export {
        chain_head: head.last_id.as_str().to_owned(),
        exported_at: fx.core.at.clone(),
    };
    let file = export.action_file(&[(
        "C3",
        show["current_revision"].as_str().unwrap(),
        "confirmed",
        Some("checked before the revision"),
    )]);
    let path = fx.tmp.path().join("actions.json");
    std::fs::write(&path, file.to_string()).unwrap();
    let plan = apply::plan(&mut fx.core, &path).expect("the plan reads against the current head");

    // Refused before the lock: another chain's head.
    let mut other = file.clone();
    other["chain_head"] = Value::String(format!("sha256:{}", "0".repeat(64)));
    let other_path = fx.tmp.path().join("other.json");
    std::fs::write(&other_path, other.to_string()).unwrap();
    let (head_before, bytes_before) = chain(&fx);
    let e = apply::plan(&mut fx.core, &other_path).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E8104),
        "looked for E8104; got {e}"
    );
    let (head_after, bytes_after) = chain(&fx);
    assert_eq!(
        head_before, head_after,
        "a plan refused before the lock moves nothing in HEAD"
    );
    assert!(
        bytes_before == bytes_after,
        "a plan refused before the lock writes no byte to the open segment"
    );
    assert_eq!(fx.core.source.source, SourceKind::Cli);

    // Refused under the lock: C3 is revised after the plan was made.
    let report = std::fs::read_to_string(fx.repo.join("report.md")).unwrap();
    std::fs::write(
        fx.repo.join("report.md"),
        report.replace(
            "[Eight genes are upregulated]",
            "[Eight genes are up-regulated]",
        ),
    )
    .unwrap();
    claim_update_text::update_text(&mut fx.core, &fx.cap, r("C3"), false)
        .unwrap()
        .into_updated()
        .expect("no confirmation asked");
    let (head_before, bytes_before) = chain(&fx);
    let e = apply::commit(&mut fx.core, &fx.cap, &plan).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E8101),
        "looked for E8101 outdated action; got {e}"
    );
    let (head_after, bytes_after) = chain(&fx);
    assert_eq!(
        head_after.epoch,
        head_before.epoch + 1,
        "the refused apply took the lock once; before {head_before:?}, after {head_after:?}"
    );
    assert_eq!(
        without_epoch(&head_before),
        without_epoch(&head_after),
        "a plan refused under the lock appends no batch"
    );
    assert!(
        bytes_before == bytes_after,
        "a plan refused under the lock writes no byte to the open segment"
    );
    assert_eq!(
        fx.core.source.source,
        SourceKind::Cli,
        "the refused apply restored the Core's source label"
    );
    let reviewed = fx
        .core
        .project
        .record
        .events_of_type("claim.reviewed")
        .unwrap()
        .count();
    assert_eq!(reviewed, 0, "nothing of the refused apply is on the chain");

    // A later event of the same Core is the owner's own command.
    claim_review::review(
        &mut fx.core,
        &fx.cap,
        r("C3"),
        ReviewOutcome::Confirmed,
        Some("re-derived after the revision".to_owned()),
    )
    .expect("tm claim review after the refused apply");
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
        line["src"]["source"], "cli",
        "a review by the CLI after a refused apply is marked cli, not static-view; {line}"
    );
    let show = claims_show(&mut fx.core, r("C3"), None).unwrap();
    assert_eq!(show["reviews"].as_array().unwrap().len(), 1, "{show}");
    assert_eq!(show["reviews"][0]["outcome"], "confirmed", "{show}");
    assert_eq!(
        show["reviews"][0]["revision"], show["current_revision"],
        "the review is of the revision the apply did not know; {show}"
    );
}

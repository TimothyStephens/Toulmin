//! Two commands on one project, the second having read its state before
//! the first committed (two processes, or two `Core`s with their own
//! index here): what a writing command decided on before the lock is read
//! again under it, after the lock's index catch-up (full review of
//! 2026-12-22, "Possible issues": claim state and revision read before
//! the lock; `keep` deciding on a pre-lock row).

use std::path::Path;

use tm_claims::claim::State;
use tm_claims::reviews::ReviewOutcome;
use tm_core::Code;
use tm_core::api::ClaimRef;
use tm_core::ops::{
    apply, claim_check, claim_retract, claim_review, claim_supersede, claim_update_text, file_attrs,
};
use tm_core::read::claims::{claim_row, claims_show};
use tm_core::view::actions::Export;
use tm_core::{Core, Dirs};
use tm_formats::envelope::SourceKind;

use crate::common::Fx;

fn r(s: &str) -> ClaimRef {
    ClaimRef::parse(s).unwrap()
}

/// A second `Core` on the fixture's project with the fixture's config
/// (the project binding) and its own cache root, so its index is a copy
/// that catches up only when it opens or takes the lock, as another
/// process's would.
fn other(fx: &Fx) -> (tempfile::TempDir, Core) {
    let cache = tempfile::tempdir().unwrap();
    let dirs = Dirs {
        cache_root: cache.path().join("cache"),
        ..Dirs::under(fx.tmp.path())
    };
    let core = Core::open(&fx.repo, dirs, SourceKind::Cli).unwrap();
    (cache, core)
}

fn state(core: &mut Core, claim_ref: ClaimRef) -> State {
    let mut tx = core.tx().unwrap();
    let row = claim_row(&mut tx, claim_ref).unwrap().unwrap();
    tx.rollback().unwrap();
    row.state
}

#[test]
fn a_claim_retracted_by_another_command_is_e6202_under_the_lock() {
    let mut fx = Fx::with_claims();
    let (_d1, mut supersede) = other(&fx);
    let (_d2, mut update) = other(&fx);
    let (_d3, mut retract) = other(&fx);
    claim_retract::retract(&mut fx.core, &fx.cap, r("C9"), "wrong contrast").unwrap();
    for core in [&mut supersede, &mut update, &mut retract] {
        assert_eq!(
            state(core, r("C9")),
            State::Added,
            "the other index is behind"
        );
    }
    let e = claim_supersede::supersede(&mut supersede, &fx.cap, r("C9"), &fx.claim_args(9))
        .unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E6202), "supersede: {e}");
    let e = claim_update_text::update_text(&mut update, &fx.cap, r("C9"), false).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E6202), "update-text: {e}");
    let e = claim_retract::retract(&mut retract, &fx.cap, r("C9"), "again").unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E6202), "retract: {e}");
    // Each failed command caught its index up under the lock.
    for core in [&mut supersede, &mut update, &mut retract] {
        assert_eq!(state(core, r("C9")), State::Retracted);
    }
    // C9 carries the one retraction and no supersession.
    let show = claims_show(&mut fx.core, r("C9"), None).unwrap();
    assert_eq!(show["state"], "retracted", "{show}");
    assert_eq!(show["superseded_by"], serde_json::Value::Null, "{show}");
}

#[test]
fn a_claim_revised_by_another_command_is_e6202_under_the_lock() {
    let mut fx = Fx::with_claims();
    let (_d1, mut update) = other(&fx);
    let (_d2, mut recheck) = other(&fx);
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
    // The other two prepared against the first revision: the same new
    // text (the report is shared) and a check of the old revision.
    let e = claim_update_text::update_text(&mut update, &fx.cap, r("C3"), false).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E6202), "update-text: {e}");
    assert!(e.to_string().contains("run the command again"), "{e}");
    let e = claim_check::recheck(&mut recheck, &fx.cap, r("C3")).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E6202), "recheck: {e}");
    let show = claims_show(&mut fx.core, r("C3"), None).unwrap();
    assert_eq!(show["revisions"].as_array().unwrap().len(), 2, "{show}");
    assert_eq!(show["verdicts"].as_array().unwrap().len(), 2, "{show}");
}

#[test]
fn a_version_kept_by_another_command_is_e3201_under_the_lock() {
    let mut fx = Fx::registered();
    let (_d, mut late) = other(&fx);
    let first = file_attrs::keep(&mut fx.core, &fx.cap, "F4@v1", false, false).unwrap();
    assert!(
        matches!(first, file_attrs::Keep::Kept { .. }),
        "the first keep records"
    );
    let e = file_attrs::keep(&mut late, &fx.cap, "F4@v1", false, false).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E3201), "{e}");
    assert!(e.to_string().contains("already kept"), "{e}");
}

#[test]
fn a_review_or_an_apply_against_a_revision_that_moved_is_refused_under_the_lock() {
    let mut fx = Fx::with_claims();
    let (_d1, mut review) = other(&fx);
    let (_d2, mut apply_core) = other(&fx);
    // The plan is made on the stale Core before the first writer revises C3.
    let show = claims_show(&mut apply_core, r("C3"), None).unwrap();
    let head = apply_core.record().head().unwrap();
    let export = Export {
        chain_head: head.last_id.as_str().to_owned(),
        exported_at: apply_core.at.clone(),
    };
    let file = export.action_file(&[(
        "C3",
        show["current_revision"].as_str().unwrap(),
        "confirmed",
        Some("checked before the revision"),
    )]);
    let path = fx.tmp.path().join("actions.json");
    std::fs::write(&path, file.to_string()).unwrap();
    let plan = apply::plan(&mut apply_core, &path).unwrap();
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
    let e = claim_review::review(
        &mut review,
        &fx.cap,
        r("C3"),
        ReviewOutcome::Confirmed,
        None,
    )
    .unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E6202), "review: {e}");
    let e = apply::commit(&mut apply_core, &fx.cap, &plan).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E8101), "apply: {e}");
    let show = claims_show(&mut fx.core, r("C3"), None).unwrap();
    assert_eq!(show["reviews"].as_array().unwrap().len(), 0, "{show}");
}

#[test]
fn a_file_marked_or_renamed_by_another_command_is_refused_under_the_lock() {
    let mut fx = Fx::registered();
    let (_d1, mut mark) = other(&fx);
    let (_d2, mut rename) = other(&fx);
    file_attrs::removable(&mut fx.core, &fx.cap, "F4").unwrap();
    let e = file_attrs::removable(&mut mark, &fx.cap, "F4").unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E3201), "second removable: {e}");
    // F5 takes the path the stale command wants to rename F4 to.
    file_attrs::rename(&mut fx.core, &fx.cap, "F5", Path::new("figure-1.png")).unwrap();
    let e = file_attrs::rename(&mut rename, &fx.cap, "F4", Path::new("figure-1.png")).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E3201),
        "rename onto a taken path: {e}"
    );
    assert!(e.to_string().contains("already registered"), "{e}");
    let events = fx
        .core
        .project
        .record
        .events_of_type("file.marked_removable")
        .unwrap()
        .count();
    assert_eq!(events, 1, "one mark on the chain");
}

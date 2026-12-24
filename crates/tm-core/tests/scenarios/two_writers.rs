//! Two commands on one project, the second having read its state before
//! the first committed (two processes, or two `Core`s with their own
//! index here): what a writing command decided on before the lock is read
//! again under it, after the lock's index catch-up (full review of
//! 2026-12-22, "Possible issues": claim state and revision read before
//! the lock; `keep` deciding on a pre-lock row).

use tm_claims::claim::State;
use tm_core::Code;
use tm_core::api::ClaimRef;
use tm_core::ops::{claim_check, claim_retract, claim_supersede, claim_update_text, file_attrs};
use tm_core::read::claims::claim_row;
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
    let show = tm_core::read::claims::claims_show(&mut fx.core, r("C9"), None).unwrap();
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
    let show = tm_core::read::claims::claims_show(&mut fx.core, r("C3"), None).unwrap();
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

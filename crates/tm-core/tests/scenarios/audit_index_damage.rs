//! The audit over a damaged index (item 80: the owner's trust anchor;
//! 3.4: an index that disagrees with the chain is rebuilt): a row the
//! index lost or misplaced is not reported as corruption of a chain that
//! verifies, and `--out` is checked before the work.

use tm_core::audit::{self, Args};

use crate::common::Fx;

fn completed(fx: &Fx) -> usize {
    fx.core
        .project
        .record
        .events_of_type("audit.completed")
        .unwrap()
        .count()
}

/// An `events` row deleted from the index: the audit rebuilds the index
/// under its lock, completes, and records `audit.completed`; before, it
/// ended with `E2103` "not on the chain", exit 4, no report, at every
/// later audit too.
#[test]
fn an_events_row_lost_by_the_index_is_rebuilt_by_the_audit() {
    let mut fx = Fx::with_claims();
    let before = completed(&fx);
    {
        let mut tx = fx.core.index.begin().unwrap();
        let n = tx
            .execute(
                "DELETE FROM events WHERE id = (SELECT id FROM events WHERE type = 'claim.checked' ORDER BY seq LIMIT 1)",
                &[],
            )
            .unwrap();
        tx.commit().unwrap();
        assert_eq!(n, 1, "one claim.checked row deleted from the index");
    }
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default())
        .unwrap_or_else(|e| panic!("looked for a completed audit over the rebuilt index; got {e}"));
    assert!(
        report.findings.is_empty(),
        "the chain verifies: {:?}",
        report.findings
    );
    assert!(report.event.is_some(), "audit.completed recorded");
    assert_eq!(completed(&fx), before + 1, "one audit.completed added");
    assert_eq!(report.counts.verdicts_changed, 0, "{:?}", report.counts);
    let again = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert!(again.event.is_some(), "the next audit completes too");
}

/// `--out` at a regular file is refused before the lock is taken, the
/// files re-hashed or the checks re-run: no lock file, no event.
#[test]
fn an_out_path_that_is_a_file_is_refused_before_the_work() {
    let mut fx = Fx::with_claims();
    let out = fx.repo.join("not-a-dir");
    std::fs::write(&out, b"x").unwrap();
    let before = fx
        .core
        .project
        .record
        .events_of_type("audit.completed")
        .unwrap()
        .count();
    let e = audit::audit(
        &mut fx.core,
        &fx.cap,
        &Args {
            out: Some(out.clone()),
            ..Args::default()
        },
    )
    .unwrap_err();
    assert!(e.catalog_code().is_none(), "an I/O error with no code: {e}");
    assert!(
        e.to_string().contains("not-a-dir"),
        "the message names the path: {e}"
    );
    assert_eq!(
        fx.core
            .project
            .record
            .events_of_type("audit.completed")
            .unwrap()
            .count(),
        before,
        "nothing recorded"
    );
    assert!(
        !fx.core.project.record.main_dir().join("lock").exists(),
        "no lock was taken"
    );
}

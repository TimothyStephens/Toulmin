//! The index rebuild on a chain from `gen-chain.rs` completes, folds every
//! event, and scales linearly: the time for 2,000 events is within a
//! small factor of the time for 1,000, and within a per-event bound a
//! debug build meets; the 60 s million-event budget itself is
//! `scripts/ci/bench-index.sh`'s (item 82).

use std::path::Path;
use std::time::Duration;

use tm_core::index::{self, MainLock, Rebuilt};

/// Generate a chain of `events` under `dir` and rebuild an index from it;
/// the rebuild's report.
fn rebuild_generated(dir: &Path, events: u64) -> Rebuilt {
    let record_dir = dir.join("record");
    tm_record::gen_chain::bench(events, &record_dir);
    let record = tm_record::Record::open(&record_dir).expect("open the generated record");
    let mut idx = index::open(&dir.join("index.sqlite")).expect("open the index");
    let rebuilt = index::rebuild_timed(&mut idx, &record, MainLock::NotHeld).expect("rebuild");
    assert_eq!(
        rebuilt.events, events,
        "looked for every generated event folded; got {}",
        rebuilt.events
    );
    let mut tx = idx.begin().unwrap();
    let head = tx
        .head("main")
        .unwrap()
        .expect("the index records the chain head");
    tx.rollback().unwrap();
    assert_eq!(
        head.seq,
        record.head().unwrap().seq,
        "the index head is the chain head"
    );
    rebuilt
}

/// The phases a rebuild spends its time in, summed.
fn total(r: &Rebuilt) -> Duration {
    r.phases.carry + r.phases.scan + r.phases.fold + r.phases.sync + r.phases.rename
}

#[test]
fn the_index_rebuilds_from_a_generated_chain_in_linear_time() {
    let tmp = tempfile::tempdir().unwrap();
    let small = rebuild_generated(&tmp.path().join("small"), 1_000);
    let large = rebuild_generated(&tmp.path().join("large"), 2_000);
    let (t_small, t_large) = (total(&small), total(&large));
    // Five seconds per thousand events is an order of magnitude above a
    // debug build's cost and three orders below a quadratic fold's.
    assert!(
        t_large < Duration::from_secs(10),
        "two thousand events rebuild within 10 s; took {}",
        large.phases.summary()
    );
    // A fold quadratic in the chain length would take four times as long
    // on twice the events; a linear one about twice. The denominator has a
    // floor so a sub-millisecond small rebuild does not make noise a
    // failure.
    let floor = Duration::from_millis(200);
    let ratio = t_large.as_secs_f64() / t_small.max(floor).as_secs_f64();
    assert!(
        ratio < 4.0,
        "twice the events take less than four times as long; 1,000 events: {}; 2,000 events: {}; ratio {ratio:.2}",
        small.phases.summary(),
        large.phases.summary()
    );
}

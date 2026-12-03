//! The index rebuild on a chain from `gen-chain.rs` completes and folds
//! every event; the 60 s budget itself is `scripts/ci/bench-index.sh`'s
//! (item 82).

use tm_core::index::{self, MainLock};

#[test]
fn the_index_rebuilds_from_a_generated_chain() {
    let tmp = tempfile::tempdir().unwrap();
    let record_dir = tmp.path().join("record");
    tm_record::gen_chain::bench(2_000, &record_dir);
    let record = tm_record::Record::open(&record_dir).expect("open the generated record");
    let mut idx = index::open(&tmp.path().join("index.sqlite")).expect("open the index");
    let rebuilt = index::rebuild_timed(&mut idx, &record, MainLock::NotHeld).expect("rebuild");
    assert_eq!(
        rebuilt.events, 2_000,
        "looked for every generated event folded; got {}",
        rebuilt.events
    );
    let total =
        rebuilt.phases.carry + rebuilt.phases.scan + rebuilt.phases.fold + rebuilt.phases.sync;
    assert!(
        total.as_secs() < 60,
        "two thousand events rebuild well inside the million-event budget; took {}",
        rebuilt.phases.summary()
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
}

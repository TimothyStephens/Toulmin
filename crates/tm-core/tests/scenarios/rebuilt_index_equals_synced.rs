//! The index the lock kept in step with the chain, batch by batch, reads
//! the same as one rebuilt from the segments (3.4; 11.17), on a chain
//! whose segments were sealed under it: the writer's segment limit is
//! lowered before the claims are added, so their batches seal segments
//! (11.21), and both the incremental sync and the rebuild read packed
//! segments.

use serde_json::{Value, json};
use tm_core::api::ClaimRef;
use tm_core::index::{self, MainLock};
use tm_core::read::Flag;
use tm_core::read::claims::{self, claims_list_json, claims_show};
use tm_core::read::files::{self, files_list, files_show};
use tm_core::read::flags::flags_list;
use tm_core::read::reports::{reports_list, reports_spans};
use tm_record::{Record, segment};

use crate::common::{Fx, excerpt};

/// Small enough that a claim's batch (its `claim.added` and
/// `claim.checked`) seals the open segment; 11.3's default is 64 MiB.
const SEGMENT_LIMIT: u64 = 4096;

/// Every gate A read over the project, as `--json` renders it.
fn reads(fx: &mut Fx) -> Value {
    let mut shown_files = Vec::new();
    for file in ["F1", "F2", "F3", "F4", "F5"] {
        shown_files.push(files_show(&mut fx.core, file).unwrap());
    }
    let mut shown_claims = Vec::new();
    for n in 1..=10 {
        let claim_ref = ClaimRef::parse(&format!("C{n}")).unwrap();
        shown_claims.push(claims_show(&mut fx.core, claim_ref, None).unwrap());
    }
    let flags: Vec<Value> = flags_list(&mut fx.core, None, None)
        .unwrap()
        .iter()
        .map(Flag::to_json)
        .collect();
    json!({
        "claims.list": claims_list_json(&mut fx.core, &claims::ListFilter::default()).unwrap(),
        "claims.show": shown_claims,
        "files.list": files_list(&mut fx.core, &files::ListFilter::default()).unwrap(),
        "files.show": shown_files,
        "flags.list": flags,
        "reports.list": reports_list(&mut fx.core).unwrap(),
        "reports.spans": reports_spans(&mut fx.core, "T1").unwrap(),
    })
}

/// Every read interface result is the same before and after `index
/// rebuild` on a chain with sealed segments.
#[test]
fn the_synced_index_reads_as_the_rebuilt_one_across_sealed_segments() {
    let mut fx = Fx::with_claims_after(|fx| {
        let root = fx.core.project.record.root().to_path_buf();
        fx.core.project.record = Record::open(&root)
            .expect("reopen the record")
            .with_segment_limit(SEGMENT_LIMIT);
    });
    let record_head = fx.core.record().head().unwrap();
    assert!(
        record_head.segment >= 2,
        "looked for sealed segments under the lowered limit; HEAD is at segment {}",
        record_head.segment
    );
    let main = fx.core.record().main_dir();
    assert!(
        segment::packed_path(&main, 1).is_file() && !segment::plain_path(&main, 1).is_file(),
        "segment 1 is packed and its plain file removed (11.21 Sealing)"
    );
    let synced = reads(&mut fx);

    let folded = index::rebuild(
        &mut fx.core.index,
        &fx.core.project.record,
        MainLock::NotHeld,
    )
    .expect("tm index rebuild");
    assert_eq!(
        folded, record_head.seq,
        "the rebuild folded every event on the chain"
    );
    let mut tx = fx.core.tx().unwrap();
    let index_head = tx
        .head("main")
        .unwrap()
        .expect("the rebuilt index records the chain head");
    tx.rollback().unwrap();
    assert_eq!(
        index_head.seq, record_head.seq,
        "the rebuilt index is at the chain's head"
    );

    let rebuilt = reads(&mut fx);
    for (query, before) in synced.as_object().unwrap() {
        let after = &rebuilt[query];
        assert!(
            before == after,
            "{query} reads differently after the rebuild;\n synced:  {}\n rebuilt: {}",
            excerpt(&before.to_string()),
            excerpt(&after.to_string())
        );
    }
    assert_eq!(synced, rebuilt, "every read is identical");
}

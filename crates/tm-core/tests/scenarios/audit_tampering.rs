//! G13's tampering half: every item 41 case plus `verdict_data_changed`,
//! each named by the record's verification and then by `tm audit`'s report
//! where the audit can run. Three cases (a removed line, a changed byte, a
//! changed batch hash) shift or break the committed bytes the index was
//! built from, so `tm audit`'s own lock and index catch-up may refuse with
//! an integrity code (`E2103`) before the report is written; `head_offset_mismatch`
//! is always refused at the lock (3.1). A torn tail beyond `HEAD.offset` is
//! truncated at lock time and recorded as `chain.torn_tail_truncated`
//! (3.1), so the audit that follows reports a clean record and the chain
//! carries the truncation.

use serde_json::json;
use tm_core::Code;
use tm_core::audit::{self, Args};
use tm_core::ops::{file_attrs, settings_set};
use tm_formats::envelope::{Actor, ActorKind, Source, SourceKind};
use tm_formats::events::{EventType, KnownEvent};
use tm_formats::id::EventId;
use tm_record::segment::{self, BatchHeader, payload_hash};
use tm_record::{Batch, Head, Record};

use crate::common::Fx;

/// A project with three batches: `tm init`, then two `tm settings set`.
fn three_batches() -> Fx {
    let mut fx = Fx::init();
    settings_set::set(&mut fx.core, &fx.cap, "view.rows_per_page", &["7".into()]).unwrap();
    settings_set::set(&mut fx.core, &fx.cap, "view.rows_per_page", &["8".into()]).unwrap();
    assert_eq!(
        fx.core.project.record.head().unwrap().batch,
        3,
        "three batches"
    );
    fx
}

fn open_segment(record: &Record) -> (std::path::PathBuf, Vec<u8>, Head) {
    let head = Head::read(&record.main_dir()).unwrap();
    let path = segment::plain_path(&record.main_dir(), head.segment);
    let bytes = std::fs::read(&path).unwrap();
    (path, bytes, head)
}

/// Replace batch `b` of the open segment with `new`, shifting what follows;
/// `HEAD.offset` follows the new length and `fix_head` may change the rest.
fn replace_batch(record: &Record, b: u64, new: &[u8], fix_head: impl FnOnce(&mut Head)) {
    let (path, bytes, mut head) = open_segment(record);
    let frames: Vec<_> = segment::frames(&bytes, 0, head.offset)
        .map(|f| f.unwrap())
        .collect();
    let f = frames
        .iter()
        .find(|f| f.header.b == b)
        .expect("batch present");
    let (start, end) = (
        usize::try_from(f.header_offset).unwrap(),
        usize::try_from(f.end).unwrap(),
    );
    let mut out = bytes[..start].to_vec();
    out.extend_from_slice(new);
    out.extend_from_slice(&bytes[end..]);
    std::fs::write(&path, &out).unwrap();
    head.offset = out.len() as u64;
    fix_head(&mut head);
    head.write(&record.main_dir()).unwrap();
}

fn frame_bytes(header: &BatchHeader, payload: &[u8]) -> Vec<u8> {
    let mut v = header.line().into_bytes();
    v.extend_from_slice(payload);
    v
}

/// The names `Record::verify` reports.
fn findings(record: &Record) -> Vec<String> {
    record
        .verify()
        .unwrap()
        .iter()
        .map(|f| f.kind.name().to_owned())
        .collect()
}

/// `tm audit` after a tamper: the report names the finding, or the lock and
/// the index catch-up refuse with an integrity code before the report.
fn audit_names_or_refuses(fx: &mut Fx, name: &str) {
    match audit::audit(&mut fx.core, &fx.cap, &Args::default()) {
        Ok(report) => {
            let names: Vec<&str> = report.findings.iter().map(|f| f.kind.name()).collect();
            assert!(
                names.contains(&name),
                "looked for {name} in tm audit's integrity findings; got {names:?}"
            );
            assert!(
                report.json["integrity"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|f| f["finding"] == name),
                "looked for {name} in audit.json's integrity list; got {}",
                report.json["integrity"]
            );
            assert!(
                report.errors.iter().all(|e| matches!(
                    e.code,
                    Code::E2101 | Code::E2102 | Code::E2103 | Code::E3401
                )),
                "every reported error is an integrity or hash-mismatch code; got {:?}",
                report.errors
            );
        }
        Err(e) => {
            let code = e.catalog_code();
            assert!(
                matches!(code, Some(Code::E2101 | Code::E2102 | Code::E2103)),
                "looked for an integrity refusal (E2101, E2102, E2103) from tm audit after {name}; got {e}"
            );
        }
    }
}

#[test]
fn segment_line_removed() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let (_, bytes, head) = open_segment(record);
    let f = segment::frames(&bytes, 0, head.offset)
        .map(|f| f.unwrap())
        .find(|f| f.header.b == 2)
        .unwrap();
    let lines = segment::split_lines(f.payload).unwrap();
    assert_eq!(lines.len(), 1, "a settings set is one event");
    let header = BatchHeader {
        len: 0,
        ..f.header.clone()
    };
    replace_batch(record, 2, &frame_bytes(&header, b""), |_| {});
    assert_eq!(
        findings(record),
        ["segment_line_removed"],
        "the record names the case"
    );
    audit_names_or_refuses(&mut fx, "segment_line_removed");
}

#[test]
fn segment_byte_changed() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let (_, bytes, head) = open_segment(record);
    let f = segment::frames(&bytes, 0, head.offset)
        .map(|f| f.unwrap())
        .find(|f| f.header.b == 2)
        .unwrap();
    let text = String::from_utf8(f.payload.to_vec()).unwrap();
    let changed = text.replacen("\"at\":\"20", "\"at\":\"21", 1);
    assert_ne!(changed, text, "the year was found");
    replace_batch(
        record,
        2,
        &frame_bytes(&f.header, changed.as_bytes()),
        |_| {},
    );
    assert_eq!(
        findings(record),
        ["segment_byte_changed"],
        "the record names the case"
    );
    audit_names_or_refuses(&mut fx, "segment_byte_changed");
}

#[test]
fn batch_hash_mismatch() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let (_, bytes, head) = open_segment(record);
    let f = segment::frames(&bytes, 0, head.offset)
        .map(|f| f.unwrap())
        .find(|f| f.header.b == 2)
        .unwrap();
    let mut hex = f.header.h.as_str().to_owned();
    let last = hex.pop().unwrap();
    hex.push(if last == '0' { '1' } else { '0' });
    let header = BatchHeader {
        h: EventId::parse(&hex).unwrap(),
        ..f.header.clone()
    };
    replace_batch(record, 2, &frame_bytes(&header, f.payload), |_| {});
    assert_eq!(
        findings(record),
        ["batch_hash_mismatch"],
        "the record names the case"
    );
    audit_names_or_refuses(&mut fx, "batch_hash_mismatch");
}

#[test]
fn fork_prev_mismatch() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let (_, bytes, head) = open_segment(record);
    let f = segment::frames(&bytes, 0, head.offset)
        .map(|f| f.unwrap())
        .find(|f| f.header.b == 3)
        .unwrap();
    assert_eq!(f.header.n, 1, "the last batch is one settings.changed");
    // Batch 3 rewritten consistently, but its event's prev is the genesis
    // string: a fork.
    let forged_head = Head {
        seq: head.seq - f.header.n,
        last_id: record.genesis(),
        batch: 2,
        ..head.clone()
    };
    let actor = Actor {
        kind: ActorKind::Owner,
        id: record.header().owner_id.clone(),
    };
    let src = Source {
        source: SourceKind::Cli,
        tty: false,
        harness_env: false,
        confirmed_by: None,
    };
    let event = KnownEvent::new(
        EventType::SettingsChanged,
        &json!({"key": "view.rows_per_page", "value": {"t": "int", "v": "9"}, "previous": {"t": "int", "v": "7"}}),
    )
    .unwrap();
    let batch = Batch::build(
        &forged_head,
        f.header.epoch,
        "2026-12-03T00:00:00Z",
        &actor,
        Some(&src),
        &[event],
    )
    .unwrap();
    let last = batch.ids().last().unwrap().clone();
    let new = frame_bytes(&batch.header(), batch.payload());
    replace_batch(record, 3, &new, |h| h.last_id = last);
    assert_eq!(
        findings(record),
        ["fork_prev_mismatch"],
        "the record names the case"
    );
    audit_names_or_refuses(&mut fx, "fork_prev_mismatch");
}

#[test]
fn torn_tail_beyond_head_is_truncated_at_lock_time_and_recorded() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let (path, _, _) = open_segment(record);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    let torn = BatchHeader {
        b: 4,
        n: 2,
        len: 500,
        h: payload_hash(b"x"),
        epoch: 3,
    };
    std::io::Write::write_all(&mut f, torn.line().as_bytes()).unwrap();
    std::io::Write::write_all(&mut f, b"{\"env\":1,\"type\":\"se").unwrap();
    drop(f);
    assert_eq!(
        findings(record),
        ["torn_tail_beyond_head"],
        "the record names the case before any lock"
    );
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default())
        .expect("the audit's lock truncates the tail (3.1)");
    assert!(
        report.findings.is_empty(),
        "after the truncation the chain verifies clean; got {:?}",
        report.findings
    );
    let truncations = fx
        .core
        .project
        .record
        .events_of_type("chain.torn_tail_truncated")
        .unwrap()
        .count();
    assert_eq!(truncations, 1, "the truncation is on the chain (3.1)");
    let (_, bytes, head) = open_segment(&fx.core.project.record);
    assert!(
        bytes.len() as u64 >= head.offset,
        "HEAD.offset is within the segment"
    );
}

#[test]
fn head_offset_mismatch_is_refused_at_the_lock() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let mut head = Head::read(&record.main_dir()).unwrap();
    head.offset += 5;
    head.write(&record.main_dir()).unwrap();
    assert_eq!(
        findings(record),
        ["head_offset_mismatch"],
        "the record names the case"
    );
    let e = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E2103),
        "a HEAD.offset beyond the segment is corruption at the lock (3.1); got {e}"
    );
}

#[test]
fn packed_segment_corrupt() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let main = record.main_dir();
    // Seal the one segment (the plain file goes; HEAD.segment stays 1,
    // packed-only, which the writer rolls past, 11.21) and flip a byte in
    // the middle of the packed copy.
    segment::seal(&main, 1).unwrap();
    assert!(!segment::plain_path(&main, 1).exists() && segment::packed_path(&main, 1).exists());
    let path = segment::packed_path(&main, 1);
    let mut c = std::fs::read(&path).unwrap();
    let mid = c.len() / 2;
    c[mid] ^= 0x55;
    std::fs::write(&path, &c).unwrap();
    assert_eq!(
        findings(record),
        ["packed_segment_corrupt"],
        "the record names the case"
    );
    audit_names_or_refuses(&mut fx, "packed_segment_corrupt");
}

#[test]
fn head_field_mismatch() {
    let mut fx = three_batches();
    let record = &fx.core.project.record;
    let mut head = Head::read(&record.main_dir()).unwrap();
    head.seq += 1;
    head.write(&record.main_dir()).unwrap();
    assert_eq!(
        findings(record),
        ["head_field_mismatch"],
        "the record names the case"
    );
    audit_names_or_refuses(&mut fx, "head_field_mismatch");
}

#[test]
fn kept_byte_changed() {
    let mut fx = Fx::registered();
    file_attrs::keep(&mut fx.core, &fx.cap, "F2@v1", false, true).unwrap();
    file_attrs::keep(&mut fx.core, &fx.cap, "F3@v1", false, true).unwrap();
    let record = &fx.core.project.record;
    let mut fp = |h: &str| -> EventId {
        let mut tx = fx.core.index.begin().unwrap();
        let v = tm_core::ops::version_by_handle(
            &mut tx,
            &tm_core::api::VersionHandle::parse(h).unwrap(),
        )
        .unwrap()
        .unwrap();
        tx.rollback().unwrap();
        v.fingerprint
    };
    let (a, b) = (fp("F2@v1"), fp("F3@v1"));
    // Object A's file replaced by object B's compressed bytes: A's address
    // no longer hashes to its content.
    std::fs::copy(record.object_path(&b), record.object_path(&a)).unwrap();
    assert_eq!(
        findings(record),
        ["kept_byte_changed"],
        "the record names the case"
    );
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default())
        .expect("the chain is intact, the audit runs");
    let names: Vec<&str> = report.findings.iter().map(|f| f.kind.name()).collect();
    assert_eq!(
        names,
        ["kept_byte_changed"],
        "tm audit reports the case by name"
    );
    assert_eq!(
        report.json["integrity"][0]["object"],
        a.as_str(),
        "the finding names the object; {}",
        report.json["integrity"]
    );
    assert!(
        report.errors.iter().any(|e| e.code == Code::E2103),
        "a changed kept object is corruption, E2103; got {:?}",
        report.errors
    );
}

#[test]
fn verdict_data_changed() {
    let mut fx = Fx::with_claims();
    let clean = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert_eq!(clean.counts.verdicts_changed, 0, "{:?}", clean.counts);
    // Two tables edited by hand, neither version's bytes kept.
    //
    // de.tsv (F1@v1) is cited whole by C1 to C6, with steps: 7.3's
    // whole-file row holds against the pinned version whatever disk holds,
    // and the Checker reads the pinned bytes from the parse cache (item
    // 48), so no verdict changes; the re-hash reports the mismatch under
    // E3401 with the six citing claims as its dependents (item 80).
    let de = std::fs::read_to_string(fx.repo.join("de.tsv")).unwrap();
    let edited = de.replace("G10\t-2.40", "G10\t-2.50");
    assert_ne!(edited, de, "G10's row was found");
    std::fs::write(fx.repo.join("de.tsv"), edited).unwrap();
    // samples.tsv (F2@v1) is cited by key by C10 (`(treated, 2)`) and
    // whole by C7: 7.3's cells row with disk differing and the bytes not
    // kept is `not checkable`, so C10's verdict changes with cause `data
    // changed` (item 80); C7's whole-file citation still holds.
    let samples = std::fs::read_to_string(fx.repo.join("samples.tsv")).unwrap();
    let edited = samples.replace("S5\ttreated\t2", "S9\ttreated\t2");
    assert_ne!(edited, samples, "the (treated, 2) row was found");
    std::fs::write(fx.repo.join("samples.tsv"), edited).unwrap();

    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert_eq!(
        report.counts.mismatches, 2,
        "de.tsv and samples.tsv re-hash differently; {:?}",
        report.counts
    );
    let mismatched: Vec<&str> = report.json["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        mismatched,
        ["de.tsv", "samples.tsv"],
        "{}",
        report.json["files"]
    );
    let dependents: Vec<&str> = report.json["files"][0]["dependents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d.as_str().unwrap())
        .collect();
    assert_eq!(
        dependents,
        ["C1", "C2", "C3", "C4", "C5", "C6"],
        "the claims citing F1@v1 are its dependents; got {}",
        report.json["files"][0]["dependents"]
    );
    let e3401: Vec<&str> = report
        .errors
        .iter()
        .filter(|e| e.code == Code::E3401)
        .filter_map(|e| e.subject.as_deref())
        .collect();
    assert_eq!(
        e3401,
        ["de.tsv", "samples.tsv"],
        "each hash mismatch is reported as E3401 naming its path; got {:?}",
        report.errors
    );
    let changed = report.json["verdicts"].as_array().unwrap();
    let refs: Vec<&str> = changed.iter().map(|v| v["ref"].as_str().unwrap()).collect();
    assert_eq!(
        refs,
        ["C10"],
        "looked for C10 alone among the changed verdicts (the whole-file citations rest on the pinned version); got {changed:?}"
    );
    let c10 = &changed[0];
    assert_eq!(
        c10["cause"], "data changed",
        "the cause names the data, not the engine; {c10}"
    );
    assert_eq!(
        c10["stored"]["evidence"], "holds",
        "the stored verdict held; {c10}"
    );
    assert_eq!(
        c10["observed"]["evidence"], "not_checkable",
        "disk differs and the bytes are not kept (7.3); {c10}"
    );
    assert_eq!(
        c10["observed"]["assertion"], "holds",
        "the assertion is checked on the pinned bytes and still holds; {c10}"
    );
    assert_eq!(
        report.counts.verdicts_changed, 1,
        "{:?}",
        report.counts
    );
    assert_eq!(
        report.counts.verdicts_rerun, 10,
        "every claim was re-checked; {:?}",
        report.counts
    );
    assert!(
        report.findings.is_empty(),
        "the chain itself is intact; got {:?}",
        report.findings
    );
    assert_eq!(
        report.json["integrity"],
        json!([]),
        "no integrity finding on an intact chain; {}",
        report.json["integrity"]
    );
}

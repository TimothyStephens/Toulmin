//! G13's tampering half: every item 41 case plus `verdict_data_changed`,
//! each named by the record's verification and then by `tm audit`'s
//! report, with its code (item 80). The audit verifies before it takes
//! the lock, so no case is met by a refusal: the report is written, no
//! lock is taken (`HEAD` is untouched, its epoch included), and no
//! `audit.completed` is recorded. The one exception is a torn tail beyond
//! `HEAD.offset`, which is uncommitted bytes, not tampering: the lock
//! truncates it and records `chain.torn_tail_truncated` (3.1), the audit
//! that follows verifies clean, and the truncation is reported under
//! `E2101`.

use std::path::PathBuf;
use std::sync::Arc;

use arrow::array::{Array, AsArray, Decimal128Array, RecordBatch};
use arrow::datatypes::Decimal128Type;
use serde_json::json;
use tm_core::Code;
use tm_core::api::{ClaimRef, VersionHandle};
use tm_core::audit::{self, Args};
use tm_core::ops::{claim_add, file_attrs, settings_set, status};
use tm_core::read::claims::{ListFilter, claims_list_json};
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

/// `tm audit` after a tamper (item 80): the report names the finding with
/// its code in `findings`, in `audit.json`'s `integrity`, on the page, and
/// in `errors`; `files`, `verdicts`, and `open` are null (not run); no lock was
/// taken (`HEAD` is byte-for-byte what the tamper left) and no
/// `audit.completed` was recorded.
fn audit_names(fx: &mut Fx, name: &str) -> audit::Report {
    let main = fx.core.project.record.main_dir();
    let head_before = std::fs::read(main.join("HEAD")).unwrap();
    let kind = tm_record::FindingKind::ALL
        .iter()
        .copied()
        .find(|k| k.name() == name)
        .unwrap_or_else(|| panic!("{name} is not an item 41 finding"));
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
        panic!("tm audit after {name} writes its report and is not refused; got {e}")
    });
    let names: Vec<&str> = report.findings.iter().map(|f| f.kind.name()).collect();
    assert!(
        names.contains(&name),
        "looked for {name} in tm audit's integrity findings; got {names:?}"
    );
    let entries = report.json["integrity"].as_array().unwrap();
    assert!(
        entries
            .iter()
            .any(|f| f["finding"] == name && f["code"] == kind.code().as_str()),
        "looked for {name} with code {} in audit.json's integrity list; got {}",
        kind.code(),
        report.json["integrity"]
    );
    assert!(
        report.errors.iter().any(|e| e.code == kind.code()),
        "looked for {} among the reported errors after {name}; got {:?}",
        kind.code(),
        report.errors
    );
    assert!(
        report.errors.iter().all(|e| matches!(
            e.code,
            Code::E2101 | Code::E2102 | Code::E2103 | Code::E3401
        )),
        "every reported error is an integrity or hash-mismatch code; got {:?}",
        report.errors
    );
    assert!(
        report.event.is_none(),
        "no audit.completed is recorded on a tampered record; got {:?}",
        report.event
    );
    // Item 80 (review m1): the parts that did not run are null, never
    // `[]`, and the report says which ran.
    for k in ["files", "verdicts", "open"] {
        assert!(
            report.json[k].is_null(),
            "looked for {k} null (not run) in the stopped audit's report; got {}",
            report.json[k]
        );
    }
    assert_eq!(
        report.json["ran"],
        json!({"verification": true, "rehash": false, "rerun": false}),
        "looked for ran naming verification alone; got {}",
        report.json["ran"]
    );
    assert!(
        report.json_path.is_file() && report.html_path.is_file(),
        "the two report files are written: {} {}",
        report.json_path.display(),
        report.html_path.display()
    );
    let page = std::fs::read_to_string(&report.html_path).unwrap();
    assert!(
        page.contains(name) && page.contains(kind.code().as_str()),
        "the page names {name} and {}; page opens: {}",
        kind.code(),
        crate::common::excerpt(&page)
    );
    let not_run = format!(
        "not run: verification found {} finding(s)",
        report.findings.len()
    );
    assert!(
        page.contains(&not_run) && page.contains("the re-hash and the re-run did not run"),
        "looked for {not_run:?} and the heading line on the stopped audit's page; page opens: {}",
        crate::common::excerpt(&page)
    );
    let head_after = std::fs::read(main.join("HEAD")).unwrap();
    assert_eq!(
        head_before, head_after,
        "no lock was taken: HEAD is as the tamper left it (a lock rewrites its epoch)"
    );
    report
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
    audit_names(&mut fx, "segment_line_removed");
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
    audit_names(&mut fx, "segment_byte_changed");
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
    audit_names(&mut fx, "batch_hash_mismatch");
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
    audit_names(&mut fx, "fork_prev_mismatch");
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
    assert!(
        report.event.is_some(),
        "the audit ran to its audit.completed; {:?}",
        report.event
    );
    let e2101: Vec<&str> = report
        .errors
        .iter()
        .filter(|e| e.code == Code::E2101)
        .map(|e| e.message.as_str())
        .collect();
    assert_eq!(
        e2101.len(),
        1,
        "the truncated tail is reported once under E2101; got {:?}",
        report.errors
    );
    assert!(
        e2101[0].contains("truncated"),
        "the E2101 message says the tail was truncated; got {}",
        e2101[0]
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
fn head_offset_mismatch() {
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
    // Verification runs before the lock, so the report names the case
    // instead of the lock refusing it (3.1; item 80).
    audit_names(&mut fx, "head_offset_mismatch");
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
    audit_names(&mut fx, "packed_segment_corrupt");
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
    audit_names(&mut fx, "head_field_mismatch");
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
    let report = audit_names(&mut fx, "kept_byte_changed");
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

/// Section 9's resolve-by-ID rule applied to `tm audit` (item 80; 5.3's
/// index row; p8-cli review m2): the index finds the candidates and the
/// baselines are read from the chain, so a forged `verdicts.body` row and
/// a forged `claim_revisions` row change no audit result. The index's
/// head stays on the chain, so no rebuild undoes the forgery.
/// Not covered: the cited versions' fingerprints and specs, due on the parse-cache branch.
#[test]
fn forged_verdicts_and_claim_revisions_rows_do_not_change_the_audit_result() {
    let mut fx = Fx::with_claims();
    let clean = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert_eq!(clean.counts.verdicts_changed, 0, "{:?}", clean.counts);
    let forged = {
        let mut tx = fx.core.tx().unwrap();
        let rows = tx
            .query_rows("SELECT body FROM verdicts WHERE ref = 'C1'", &[])
            .unwrap();
        // The rows come in no stated order: the one to forge is found by
        // its content.
        let body = rows
            .iter()
            .filter_map(|r| r.text(0))
            .find(|b| b.contains("\"outcome\":\"holds\""))
            .unwrap_or_else(|| {
                panic!(
                    "looked for C1's stored evidence outcome holds in an index row; got {} rows",
                    rows.len()
                )
            })
            .to_owned();
        let forged_body = body.replacen("\"outcome\":\"holds\"", "\"outcome\":\"fails\"", 1);
        let n = tx
            .execute(
                "UPDATE verdicts SET body = ? WHERE ref = 'C1'",
                &[tm_index::Param::from(forged_body.as_str())],
            )
            .unwrap();
        // C2's assertion fails on the chain; the forged row asserts a count
        // of 0, which a re-run from that row would meet differently.
        let m = tx
            .execute(
                "UPDATE claim_revisions SET assertion = ? WHERE ref = 'C2'",
                &[tm_index::Param::from(
                    r#"{"assert":1,"kind":"count","op":"eq","expected":{"t":"int","v":"0"}}"#,
                )],
            )
            .unwrap();
        tx.commit().unwrap();
        (n, m, rows.len())
    };
    assert_eq!(
        (forged.0, forged.1),
        (forged.2, 1),
        "every verdicts row of C1 and C2's one claim_revisions row forged; got (verdicts updated, revisions updated, verdicts rows) {forged:?}"
    );
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert!(
        report.event.is_some() && report.findings.is_empty(),
        "the chain is sound, so the audit completes; got findings {:?}",
        report.findings
    );
    assert_eq!(
        report.counts.verdicts_rerun, 10,
        "every claim is re-run; {:?}",
        report.counts
    );
    assert_eq!(
        (report.counts.verdicts_changed, &report.json["verdicts"]),
        (0, &json!([])),
        "looked for no verdict change: the stored verdict and the revision come from the chain, not from the forged index rows; got {}",
        report.json["verdicts"]
    );
    assert_eq!(
        report.counts.mismatches, 0,
        "no file changed; {:?}",
        report.counts
    );
}

/// Forge `file_versions.fingerprint` of a version's row in the index and
/// return the fingerprint the row held.
fn forge_fingerprint(fx: &mut Fx, version: &str, forged: &EventId) -> String {
    let mut tx = fx.core.tx().unwrap();
    let rows = tx
        .query_rows(
            "SELECT fingerprint FROM file_versions WHERE version = ?",
            &[tm_index::Param::from(version)],
        )
        .unwrap();
    let real = rows
        .first()
        .and_then(|r| r.text(0))
        .unwrap_or_else(|| panic!("looked for {version}'s file_versions row; got none"))
        .to_owned();
    assert_ne!(
        real,
        forged.as_str(),
        "the forged fingerprint differs from the chain's"
    );
    let n = tx
        .execute(
            "UPDATE file_versions SET fingerprint = ? WHERE version = ?",
            &[
                tm_index::Param::from(forged.as_str()),
                tm_index::Param::from(version),
            ],
        )
        .unwrap();
    tx.commit().unwrap();
    assert_eq!(
        n, 1,
        "looked for one file_versions row of {version} forged; got {n}"
    );
    real
}

/// Item 80 (review f1 and f12 of `reviews/2026-12-10-p8-followup.md`;
/// owner rulings of 2026-12-10 and 2026-12-11): the audit reads each
/// version's fingerprint from the chain, in the re-hash through
/// `read_version` and in the re-run through the check path's chain reads
/// (the parse-cache branch, runbook section 6), so a forged
/// `file_versions.fingerprint` on a file's latest version changes no audit
/// result: it neither hides a changed file nor makes an unchanged file a
/// mismatch, and a claim that cites the version re-runs against the
/// chain's fingerprint and changes no verdict. Three halves, each pinned
/// to one outcome: the re-hash on a project with no claims, the re-run on
/// the fixture's ten claims (every claim citing `F1@v1` has an assertion
/// check), and the re-run on one qualitative claim citing `F1@v1` (no
/// assertion check, so the evidence check alone decides).
#[test]
fn forged_latest_fingerprint_changes_no_audit_result() {
    let forged = EventId::parse(&format!("sha256:{}", "cd".repeat(32))).unwrap();
    let no_change = |report: &audit::Report, real: &str, what: &str| {
        assert!(
            report.event.is_some() && report.findings.is_empty(),
            "{what}: the chain is sound, so the audit completes; got findings {:?}",
            report.findings
        );
        assert_eq!(
            (report.counts.mismatches, &report.json["files"]),
            (0, &json!([])),
            "{what}: looked for no hash mismatch (the re-hash compares disk with the chain's fingerprint {real}, not with the forged row {forged}); got {}",
            report.json["files"]
        );
        assert_eq!(
            (report.counts.verdicts_changed, &report.json["verdicts"]),
            (0, &json!([])),
            "{what}: looked for no verdict change (the re-run reads the cited fingerprint {real} from the chain, not the forged row {forged}); got {}",
            report.json["verdicts"]
        );
        assert!(
            report.errors.is_empty(),
            "{what}: looked for no reported error after a forged fingerprint on an unchanged file; got {:?}",
            report.errors
        );
    };

    // The re-hash half: five files registered, none cited.
    let mut fx = Fx::registered();
    let real = forge_fingerprint(&mut fx, "F1@v1", &forged);
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
        panic!("looked for the audit to complete on a sound chain with no claims; got {e}")
    });
    assert_eq!(
        report.counts.files_rehashed, 5,
        "every registered file on disk is re-hashed, the fixture's five; got {:?}",
        report.counts
    );
    no_change(&report, &real, "re-hash, no claims");

    // The re-run half with assertion checks: F1@v1 is cited by C1 to C6,
    // each with steps and an assertion, so the check path looks the bytes
    // and the parse cache up under the fingerprint it reads.
    let mut fx = Fx::with_claims();
    let clean = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert_eq!(
        clean.counts.verdicts_changed, 0,
        "the audit before the forgery is clean; {:?}",
        clean.counts
    );
    let real = forge_fingerprint(&mut fx, "F1@v1", &forged);
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
        panic!(
            "looked for the audit to complete after F1@v1's index fingerprint was forged to {forged} (the check path reads {real} from the chain); got {e}"
        )
    });
    assert_eq!(
        report.counts.verdicts_rerun, 10,
        "every claim is re-run; {:?}",
        report.counts
    );
    no_change(&report, &real, "re-run, ten claims");

    // The re-run half without an assertion check: one qualitative claim
    // citing F1@v1 whole, so only 7.3's evidence check reads the
    // fingerprint (the disk still matches the chain's).
    let mut fx = Fx::registered();
    let mut args = fx.claim_args(7);
    args.expected_ref = None;
    args.cited = vec!["F1@v1".to_owned()];
    args.sentence = "Differential expression was measured per gene".to_owned();
    let added = claim_add::add(&mut fx.core, &fx.cap, &args)
        .unwrap_or_else(|e| panic!("looked for a qualitative claim citing F1@v1 added; got {e}"))
        .into_added()
        .expect("no keep asked for confirmation");
    assert_eq!(
        added
            .check
            .event
            .get("evidence")
            .and_then(|e| e.get("outcome")),
        Some(&json!("holds")),
        "looked for the qualitative claim's evidence to hold at add time; got {:?}",
        added.check.event.body()
    );
    let real = forge_fingerprint(&mut fx, "F1@v1", &forged);
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
        panic!(
            "looked for the audit to complete on one qualitative claim after the forgery; got {e}"
        )
    });
    assert_eq!(
        report.counts.verdicts_rerun, 1,
        "the one claim is re-run; {:?}",
        report.counts
    );
    no_change(&report, &real, "re-run, one qualitative claim");
}

/// Item 80 (the parse-cache branch's second runbook row; owner ruling,
/// 2026-12-09): the check path reads each cited version's fingerprint
/// from its `file.version_added` and its parse spec from its
/// `file.parse_spec_set`, on the chain by event ID, so a forged
/// `file_versions.fingerprint` and a forged `parse_specs` row (its spec
/// and fingerprint) change no audit result and no verdict: the audit
/// completes clean, with no `E3402` (the cache is keyed by the chain's
/// fingerprints and matches the chain's spec), and a re-check after the
/// forgery records the chain's spec fingerprint in `versions.parse_specs`.
#[test]
fn forged_cited_fingerprint_and_spec_rows_do_not_change_the_audit_result() {
    let mut fx = Fx::with_claims();
    let clean = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert_eq!(clean.counts.verdicts_changed, 0, "{:?}", clean.counts);
    let forged = EventId::parse(&format!("sha256:{}", "cd".repeat(32))).unwrap();
    let real = forge_fingerprint(&mut fx, "F1@v1", &forged);
    let real_spec_fp = {
        let mut tx = fx.core.tx().unwrap();
        let rows = tx
            .query_rows(
                "SELECT spec, spec_fingerprint FROM parse_specs WHERE file = 'F1'",
                &[],
            )
            .unwrap();
        let r = rows.first().expect("F1's parse_specs row");
        let (spec, fp) = (r.text(0).unwrap().to_owned(), r.text(1).unwrap().to_owned());
        assert!(
            spec.contains("\"scale\":2"),
            "looked for log2FoldChange's scale 2 in the stored spec; got {spec}"
        );
        // A spec of another shape (log2FoldChange at scale 3) under a
        // fingerprint on no chain.
        let forged_spec = spec.replacen("\"scale\":2", "\"scale\":3", 1);
        let n = tx
            .execute(
                "UPDATE parse_specs SET spec = ?, spec_fingerprint = ? WHERE file = 'F1'",
                &[
                    tm_index::Param::from(forged_spec.as_str()),
                    tm_index::Param::from(format!("sha256:{}", "ef".repeat(32)).as_str()),
                ],
            )
            .unwrap();
        tx.commit().unwrap();
        assert_eq!(n, 1, "looked for one parse_specs row of F1 forged; got {n}");
        fp
    };
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
        panic!("looked for the audit to complete after F1@v1's fingerprint and F1's spec row were forged; got {e}")
    });
    assert!(
        report.event.is_some() && report.findings.is_empty(),
        "the chain is sound, so the audit completes; got findings {:?}",
        report.findings
    );
    assert_eq!(
        (
            report.counts.verdicts_rerun,
            report.counts.verdicts_changed,
            &report.json["verdicts"]
        ),
        (10, 0, &json!([])),
        "looked for every claim re-run and no verdict change: the fingerprint {real} and the spec {real_spec_fp} come from the chain, not the forged rows; got {}",
        report.json["verdicts"]
    );
    assert_eq!(
        (report.counts.mismatches, &report.json["files"]),
        (0, &json!([])),
        "looked for no hash mismatch; got {}",
        report.json["files"]
    );
    assert!(
        report.errors.is_empty(),
        "looked for no reported error (no E3402: the cache is keyed by the chain's fingerprints and matches the chain's spec); got {:?}",
        report.errors
    );
    // A claim check shares the path: the recorded verdict names the
    // chain's spec fingerprint and is the chain's verdict.
    let rechecked =
        tm_core::ops::claim_check::recheck(&mut fx.core, &fx.cap, ClaimRef::parse("C2").unwrap())
            .unwrap_or_else(|e| panic!("looked for C2 re-checked after the forgery; got {e}"));
    let body = rechecked.checked.event.body();
    assert_eq!(
        body["assertion"]["outcome"],
        json!("fails"),
        "C2's assertion fails over the chain's table (the fixture's one failing claim); got {body:?}"
    );
    assert_eq!(
        body["versions"]["parse_specs"]["F1@v1"],
        json!(real_spec_fp),
        "the recorded spec fingerprint is the chain's, not the forged row's; got {body:?}"
    );
}

/// Item 80's binding of each chain event to the row that names it (review
/// m1, 2026-12-12): a `parse_specs.event_id` or `file_versions.event_id`
/// pointing at another file's real event is `E2103` from a claim check,
/// rather than read as this file's spec or fingerprint; the audit, whose
/// chain verified clean, takes the same `E2103` as the index's, rebuilds
/// it under its lock and completes (decisions, 2026-12-30), after which
/// the check runs. Two halves on fresh fixtures: F1's `parse_specs` row
/// made to name F2's `file.parse_spec_set`, and F1@v1's `file_versions`
/// row made to name F2@v1's `file.version_added`.
#[test]
fn a_file_versions_or_parse_specs_event_id_naming_another_files_event_is_e2103_at_the_check_and_rebuilt_by_the_audit()
 {
    fn rebind(fx: &mut Fx, update: &str, what: &str) {
        let mut tx = fx.core.tx().unwrap();
        let n = tx.execute(update, &[]).unwrap();
        tx.commit().unwrap();
        assert_eq!(n, 1, "looked for one {what} row rebound; got {n}");
    }
    fn expect_e2103(fx: &mut Fx, what: &str) {
        match tm_core::ops::claim_check::recheck(
            &mut fx.core,
            &fx.cap,
            ClaimRef::parse("C1").unwrap(),
        ) {
            Ok(r) => panic!(
                "{what}: looked for E2103 from the re-check of C1 (it cites F1@v1); got a verdict {:?}",
                r.checked.event.body()
            ),
            Err(e) => assert_eq!(
                e.catalog_code(),
                Some(Code::E2103),
                "{what}: looked for E2103 from the re-check of C1, the event being another file's; got {e}"
            ),
        }
        let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
            panic!("{what}: looked for the audit to rebuild the index and complete; got {e}")
        });
        assert_eq!(
            (report.counts.verdicts_changed, report.counts.mismatches),
            (0, 0),
            "{what}: the chain's verdicts and bytes stand; got {:?}",
            report.counts
        );
        assert!(report.event.is_some(), "{what}: audit.completed recorded");
        let rechecked = tm_core::ops::claim_check::recheck(
            &mut fx.core,
            &fx.cap,
            ClaimRef::parse("C1").unwrap(),
        )
        .unwrap_or_else(|e| {
            panic!("{what}: looked for C1 re-checked over the rebuilt index; got {e}")
        });
        assert_eq!(
            rechecked.checked.event.body()["assertion"]["outcome"],
            json!("holds"),
            "{what}: C1 holds over the chain's spec and bytes"
        );
    }

    let mut fx = Fx::with_claims();
    rebind(
        &mut fx,
        "UPDATE parse_specs SET event_id = (SELECT event_id FROM parse_specs WHERE file = 'F2') WHERE file = 'F1'",
        "parse_specs",
    );
    expect_e2103(
        &mut fx,
        "F1's parse_specs row naming F2's file.parse_spec_set",
    );

    let mut fx = Fx::with_claims();
    rebind(
        &mut fx,
        "UPDATE file_versions SET event_id = (SELECT event_id FROM file_versions WHERE version = 'F2@v1') WHERE version = 'F1@v1'",
        "file_versions",
    );
    expect_e2103(
        &mut fx,
        "F1@v1's file_versions row naming F2@v1's file.version_added",
    );
}

/// Item 80 (review m2, 2026-12-12): the audit's parse-cache check takes
/// its set of cited versions from each claim's content on the chain, as
/// the re-run reads it, not from `claim_cites`. With every `claim_cites`
/// row of `F1@v1` deleted and its cache altered at the right schema, the
/// audit still reports `E3402` naming the version and the six citing
/// claims, rewrites the cache from the bytes, and changes no verdict (the
/// stored verdicts came from the bytes, and so do the audit's).
#[test]
fn a_claim_cites_row_removed_from_the_index_removes_no_version_from_the_audits_cache_check() {
    let mut fx = Fx::with_claims();
    {
        let mut tx = fx.core.tx().unwrap();
        let n = tx
            .execute("DELETE FROM claim_cites WHERE version = 'F1@v1'", &[])
            .unwrap();
        tx.commit().unwrap();
        assert_eq!(
            n, 6,
            "looked for the six claim_cites rows of F1@v1 deleted; got {n}"
        );
    }
    let (row, spec_fp, path) = parse_cache_of(&mut fx, "F1@v1");
    let cache = fx.core.parse_cache();
    let true_batch = cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap();
    cache
        .store(
            &row.fingerprint,
            &spec_fp,
            &with_g10_fold_change(&true_batch, -250),
        )
        .unwrap();
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
        panic!("looked for the audit to complete with F1@v1's claim_cites rows gone; got {e}")
    });
    let found: Vec<&tm_core::FormatError> = report
        .errors
        .iter()
        .filter(|e| e.code == Code::E3402)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "looked for one E3402 on F1@v1 with no claim_cites row naming it (the set comes from the claims' content on the chain); got {:?}",
        report.errors
    );
    assert_eq!(
        found[0].subject.as_deref(),
        Some("F1@v1"),
        "the E3402 names the version; got {:?}",
        found[0]
    );
    for r in ["C1", "C2", "C3", "C4", "C5", "C6"] {
        assert!(
            found[0].message.contains(r),
            "the E3402 names the citing claims from the chain's content ({r} among them), not from claim_cites; got {}",
            found[0].message
        );
    }
    assert_eq!(
        (
            report.counts.verdicts_rerun,
            report.counts.verdicts_changed,
            &report.json["verdicts"]
        ),
        (10, 0, &json!([])),
        "looked for every claim re-run over the bytes and no verdict change; got {}",
        report.json["verdicts"]
    );
    assert_eq!(
        g10_fold_change(&cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap()),
        -240,
        "looked for the cache at {} rewritten from the pinned bytes",
        path.display()
    );
}

/// Item 48 (d) and 5.6's `evidence moved` row (re-audit m4, 2026-12-12;
/// owner ruling B): `tm status` decides the second equivalence from the
/// previous version's kept bytes and never from its cache. With `F1@v1`
/// kept, `de.tsv` edited so G10's fold change is -2.50, and `F1@v1`'s
/// cache replaced by a right-schema batch equal to that edited table, a
/// read of the cache would find the two tables the same by key and label
/// `F1@v2` `metadata_only`, hiding the edit from the citing claims. The
/// label is `content_changed`, C1 to C6 are flagged `evidence moved`, and
/// the cache holds -2.40 afterwards, rewritten from the kept bytes.
#[test]
fn tm_status_decides_the_second_equivalence_from_the_kept_bytes_not_from_a_cache_equal_to_the_edit()
{
    let mut fx = Fx::with_claims();
    let (row, spec_fp, path) = parse_cache_of(&mut fx, "F1@v1");
    assert!(
        row.bytes_kept(),
        "looked for F1@v1 kept by the first claim citing it (7.1; an owner claim's add is its first promotion); got {row:?}"
    );
    let cache = fx.core.parse_cache();
    let true_batch = cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap();
    assert_eq!(
        g10_fold_change(&true_batch),
        -240,
        "the fixture's G10 fold change at scale 2"
    );
    cache
        .store(
            &row.fingerprint,
            &spec_fp,
            &with_g10_fold_change(&true_batch, -250),
        )
        .unwrap();
    let de = fx.repo.join("de.tsv");
    let text = std::fs::read_to_string(&de).unwrap();
    assert!(
        text.contains("G10\t-2.40\t"),
        "the fixture holds G10's row with -2.40; got {text}"
    );
    std::fs::write(&de, text.replacen("G10\t-2.40\t", "G10\t-2.50\t", 1)).unwrap();
    let st = status::status(&mut fx.core, &fx.cap, false, false)
        .unwrap_or_else(|e| panic!("looked for tm status to version the edit of de.tsv; got {e}"));
    let new_versions: Vec<String> = st
        .scan
        .new_versions
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        new_versions,
        vec!["F1@v2"],
        "looked for de.tsv's edit versioned as F1@v2 changed outside a run; got {:?}",
        st.scan
    );
    let v2 = {
        let mut tx = fx.core.tx().unwrap();
        let v = tm_core::ops::version_by_handle(&mut tx, &VersionHandle::parse("F1@v2").unwrap())
            .unwrap()
            .expect("F1@v2's file_versions row");
        tx.rollback().unwrap();
        v
    };
    assert_eq!(
        v2.content_label.as_deref(),
        Some("content_changed"),
        "looked for F1@v2 labeled content_changed, decided from F1@v1's kept bytes (-2.40) against the disk (-2.50), the cache equal to the edit never read; got {:?}",
        v2.content_label
    );
    let mut moved: Vec<&str> = st
        .flags
        .iter()
        .filter(|f| f.name == "evidence moved")
        .map(|f| f.subject.as_str())
        .collect();
    moved.sort_unstable();
    moved.dedup();
    assert_eq!(
        moved,
        ["C1", "C2", "C3", "C4", "C5", "C6"],
        "looked for evidence moved on every claim citing F1@v1 (a newer version exists); got {moved:?}"
    );
    assert_eq!(
        g10_fold_change(&cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap()),
        -240,
        "looked for F1@v1's cache at {} rewritten from the kept bytes by tm status; it still holds the edited value",
        path.display()
    );
}

/// Item 80's `--since` confirmation (re-audit r1; owner ruling,
/// 2026-12-09): the index finds the candidate and the chain confirms it.
/// An `audits` row forged for an ID that is on no chain is refused with
/// `E7201`, whether `--since` names it or `LAST` finds it as the newest
/// row, and the real audit's ID is still accepted.
#[test]
fn since_names_an_audit_the_index_alone_holds_is_e7201() {
    let mut fx = Fx::with_claims();
    let real = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    let real_id = real
        .event
        .clone()
        .expect("the clean audit records an audit.completed");
    let forged = EventId::parse(&format!("sha256:{}", "ab".repeat(32))).unwrap();
    {
        let mut tx = fx.core.tx().unwrap();
        let n = tx
            .execute(
                "INSERT INTO audits (event_id, at, since, report_hash, counts) VALUES (?, ?, NULL, ?, ?)",
                &[
                    tm_index::Param::from(forged.as_str()),
                    tm_index::Param::from("2999-01-01T00:00:00Z"),
                    tm_index::Param::from(real_id.as_str()),
                    tm_index::Param::from(r#"{"files_rehashed":0,"mismatches":0,"open_flags":0,"verdicts_changed":0,"verdicts_rerun":0}"#),
                ],
            )
            .unwrap();
        tx.commit().unwrap();
        assert_eq!(n, 1, "looked for one forged audits row inserted; got {n}");
    }
    for (label, since) in [
        ("--since <forged id>", audit::Since::Event(forged.clone())),
        ("--since LAST", audit::Since::Last),
    ] {
        let args = Args {
            since: Some(since),
            out: None,
        };
        match audit::audit(&mut fx.core, &fx.cap, &args) {
            Ok(r) => panic!(
                "{label}: looked for E7201 for an audit the index alone holds; got a report with since {} and event {:?}",
                r.json["since"], r.event
            ),
            Err(e) => assert_eq!(
                e.catalog_code(),
                Some(Code::E7201),
                "{label}: looked for E7201 for {forged}, an audits row with no event on the chain; got {e}"
            ),
        }
    }
    let args = Args {
        since: Some(audit::Since::Event(real_id.clone())),
        out: None,
    };
    let confirmed = audit::audit(&mut fx.core, &fx.cap, &args).unwrap_or_else(|e| {
        panic!("looked for --since {real_id}, an audit.completed on the chain, accepted; got {e}")
    });
    assert_eq!(
        confirmed.json["since"].as_str(),
        Some(real_id.as_str()),
        "looked for the report's since to name the confirmed audit {real_id}; got {}",
        confirmed.json["since"]
    );
}

#[test]
fn verdict_data_changed() {
    // The owner kept F1@v1 and F2@v1 as their fingerprints only before the
    // claims, so the adds kept no bytes for them (5.6: no upgrade) and the
    // two tables are the 7.3 columns without pinned bytes.
    let mut fx = Fx::with_claims_after(|fx| {
        for v in ["F1@v1", "F2@v1"] {
            file_attrs::keep(&mut fx.core, &fx.cap, v, true, false).unwrap();
        }
    });
    let clean = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert_eq!(clean.counts.verdicts_changed, 0, "{:?}", clean.counts);
    // Two tables edited by hand, neither version's bytes kept.
    //
    // de.tsv (F1@v1) is cited whole by C1 to C6, with steps: 7.3's
    // whole-file row holds against the pinned version whatever disk holds,
    // but the pinned bytes are gone, so the Checker is not run and each
    // assertion is `not_checkable` (7.2; item 48's trust model: the parse
    // cache is not a substitute for the bytes); six verdicts change with
    // cause `data changed`, and the re-hash reports the mismatch under
    // E3401 with the six citing claims as its dependents (item 80).
    let de = std::fs::read_to_string(fx.repo.join("de.tsv")).unwrap();
    let edited = de.replace("G10\t-2.40", "G10\t-2.50");
    assert_ne!(edited, de, "G10's row was found");
    std::fs::write(fx.repo.join("de.tsv"), edited).unwrap();
    // samples.tsv (F2@v1) is cited by key by C10 (`(treated, 2)`) and
    // whole by C7: 7.3's cells row with disk differing and the bytes not
    // kept is `not checkable`, so C10's verdict changes with cause `data
    // changed` (item 80), its assertion not checkable too; C7,
    // qualitative, keeps evidence holds on its whole-file citation.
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
        ["C1", "C2", "C3", "C4", "C5", "C6", "C10"],
        "looked for the six claims citing F1@v1 and C10 among the changed verdicts (every assertion over a table whose pinned bytes are gone is not checkable, 7.2); got {changed:?}"
    );
    for v in changed.iter().filter(|v| v["ref"] != "C10") {
        assert_eq!(
            (
                &v["cause"],
                &v["observed"]["evidence"],
                &v["observed"]["assertion"]
            ),
            (
                &json!("data changed"),
                &json!("holds"),
                &json!("not_checkable")
            ),
            "a whole-file citation keeps evidence holds with the flag (7.3) while the assertion is not checkable (7.2); {v}"
        );
        assert!(
            matches!(v["stored"]["assertion"].as_str(), Some("holds" | "fails")),
            "the stored assertion was checked over the bytes; {v}"
        );
    }
    let c10 = changed.iter().find(|v| v["ref"] == "C10").unwrap();
    assert_eq!(
        c10["cause"], "data changed",
        "the cause names the data, not the engine; {c10}"
    );
    assert_eq!(
        (&c10["stored"]["evidence"], &c10["stored"]["assertion"]),
        (&json!("holds"), &json!("holds")),
        "the stored verdict held on both checks; {c10}"
    );
    assert_eq!(
        (&c10["observed"]["evidence"], &c10["observed"]["assertion"]),
        (&json!("not_checkable"), &json!("not_checkable")),
        "disk differs and the bytes are not kept: both checks not checkable (7.3, 7.2); {c10}"
    );
    assert!(
        !report.errors.iter().any(|e| e.code == Code::E3402),
        "looked for no E3402: no parse cache was compared, the bytes being gone; got {:?}",
        report.errors
    );
    assert_eq!(report.counts.verdicts_changed, 7, "{:?}", report.counts);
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

/// The parse-cache file of a version, with its row and spec fingerprint.
fn parse_cache_of(fx: &mut Fx, version: &str) -> (tm_core::ops::VersionRow, EventId, PathBuf) {
    let handle = VersionHandle::parse(version).unwrap();
    let mut tx = fx.core.tx().unwrap();
    let row = tm_core::ops::version_by_handle(&mut tx, &handle)
        .unwrap()
        .unwrap_or_else(|| panic!("looked for {version}'s file_versions row; got none"));
    let (_, spec_fp) = tm_core::ops::spec_of(&mut tx, handle.file)
        .unwrap()
        .unwrap_or_else(|| panic!("looked for {version}'s parse spec; got none"));
    tx.rollback().unwrap();
    let path = fx.core.parse_cache().path(&row.fingerprint, &spec_fp);
    (row, spec_fp, path)
}

/// `de.tsv`'s cached table with G10's `log2FoldChange` set to `value`
/// (scale 2), the schema untouched: a cache of the right schema and one
/// altered value, which only a comparison with the bytes can tell.
fn with_g10_fold_change(batch: &RecordBatch, value: i128) -> RecordBatch {
    let genes = batch.column(0).as_string::<i32>();
    let g10 = (0..genes.len())
        .find(|&i| genes.value(i) == "G10")
        .expect("G10's row");
    let fold = batch.column(1).as_primitive::<Decimal128Type>();
    let altered: Decimal128Array = fold
        .iter()
        .enumerate()
        .map(|(i, v)| if i == g10 { Some(value) } else { v })
        .collect::<Decimal128Array>()
        .with_precision_and_scale(fold.precision(), fold.scale())
        .unwrap();
    let mut columns = batch.columns().to_vec();
    columns[1] = Arc::new(altered);
    RecordBatch::try_new(batch.schema(), columns).unwrap()
}

fn g10_fold_change(batch: &RecordBatch) -> i128 {
    let genes = batch.column(0).as_string::<i32>();
    let g10 = (0..genes.len())
        .find(|&i| genes.value(i) == "G10")
        .expect("G10's row");
    batch.column(1).as_primitive::<Decimal128Type>().value(g10)
}

/// Item 48's trust model, part (c) (owner ruling, 2026-12-07; built
/// 2026-12-11): a parse-cache file of the right schema with one altered
/// value passes the load-time schema check, so only `tm audit`'s
/// comparison with the pinned bytes can find it. The audit parses each
/// cited table from the bytes, reports a cache that differs under `E3402`
/// naming the version and the claims citing it, rewrites it, and takes its
/// verdicts from the bytes. First half: the stored verdicts came from the
/// true bytes, so none changes. Second half: the claims were added over the
/// altered cache (C2's failing assertion read as holding), so the audit
/// reports C2 changed with cause `cache differed`, and a re-check after it
/// records the bytes' verdict.
#[test]
fn a_parse_cache_with_an_altered_value_is_reported_under_e3402_and_the_verdicts_come_from_the_bytes()
 {
    fn e3402(report: &audit::Report) -> Vec<&tm_core::FormatError> {
        report
            .errors
            .iter()
            .filter(|e| e.code == Code::E3402)
            .collect()
    }

    // First half: verdicts recorded over the true table, then the cache
    // altered.
    let mut fx = Fx::with_claims();
    let (row, spec_fp, path) = parse_cache_of(&mut fx, "F1@v1");
    let cache = fx.core.parse_cache();
    let true_batch = cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap();
    assert_eq!(
        g10_fold_change(&true_batch),
        -240,
        "the fixture's G10 fold change at scale 2"
    );
    let altered = with_g10_fold_change(&true_batch, -250);
    cache.store(&row.fingerprint, &spec_fp, &altered).unwrap();
    assert_eq!(
        g10_fold_change(&cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap()),
        -250,
        "the altered value is in the cache file at {}",
        path.display()
    );
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert!(
        report.event.is_some() && report.findings.is_empty(),
        "the chain is sound, so the audit completes; got findings {:?}",
        report.findings
    );
    let found = e3402(&report);
    assert_eq!(
        found.len(),
        1,
        "looked for one E3402 naming F1@v1's cache; got {:?}",
        report.errors
    );
    assert_eq!(
        found[0].subject.as_deref(),
        Some("F1@v1"),
        "the E3402 names the version as its subject; got {:?}",
        found[0]
    );
    for r in ["C1", "C2", "C3", "C4", "C5", "C6"] {
        assert!(
            found[0].message.contains(r),
            "the E3402 names the claims citing F1@v1 ({r} among them); got {}",
            found[0].message
        );
    }
    assert!(
        found[0].message.contains("de.tsv"),
        "the E3402 names the file; got {}",
        found[0].message
    );
    assert_eq!(
        (report.counts.verdicts_changed, &report.json["verdicts"]),
        (0, &json!([])),
        "looked for no verdict change: the stored verdicts came from the bytes and so do the audit's; got {}",
        report.json["verdicts"]
    );
    assert_eq!(
        (report.counts.mismatches, report.counts.verdicts_rerun),
        (0, 10),
        "the file on disk is unchanged and every claim is re-run; {:?}",
        report.counts
    );
    assert_eq!(
        g10_fold_change(&cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap()),
        -240,
        "looked for the cache file rewritten from the pinned bytes after the audit"
    );
    let written_at = std::fs::metadata(&path).unwrap().modified().unwrap();
    let again = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert!(
        e3402(&again).is_empty() && again.counts.verdicts_changed == 0,
        "looked for a clean second audit once the cache equals the bytes; got {:?} and {:?}",
        again.errors,
        again.counts
    );
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        written_at,
        "looked for the cache file at {} left as it was by an audit that found it equal to the bytes (item 80: rewritten only when it differs); its modification time moved",
        path.display()
    );

    // Second half: the cache altered before the claims are added, so the
    // stored verdicts rest on it. C2 asserts G10's fold change is -2.50
    // within 0.01: it fails over the bytes (-2.40) and holds over the
    // altered cache.
    let mut fx = Fx::registered();
    let (row, spec_fp, _) = parse_cache_of(&mut fx, "F1@v1");
    let cache = fx.core.parse_cache();
    let true_batch = cache.load(&row.fingerprint, &spec_fp).unwrap().unwrap();
    cache
        .store(
            &row.fingerprint,
            &spec_fp,
            &with_g10_fold_change(&true_batch, -250),
        )
        .unwrap();
    for n in 1..=10 {
        let args = fx.claim_args(n);
        claim_add::add(&mut fx.core, &fx.cap, &args)
            .unwrap_or_else(|e| panic!("claim {n}: {e}"))
            .into_added()
            .unwrap_or_else(|| panic!("claim {n}: a keep asked for confirmation"));
    }
    let list = claims_list_json(&mut fx.core, &ListFilter::default()).unwrap();
    let c2 = list
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["ref"] == "C2")
        .unwrap();
    assert_eq!(
        c2["verdict"]["assertion"], "holds",
        "between audits a cache of the right schema is read as the pinned table (5.3's parse-cache row): C2 holds over the altered value; got {c2}"
    );
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    let found = e3402(&report);
    assert_eq!(
        found.len(),
        1,
        "looked for one E3402 naming F1@v1's cache; got {:?}",
        report.errors
    );
    let changed = report.json["verdicts"].as_array().unwrap();
    let c2 = changed
        .iter()
        .find(|v| v["ref"] == "C2")
        .unwrap_or_else(|| panic!("looked for C2 among the changed verdicts; got {changed:?}"));
    assert_eq!(
        (
            &c2["stored"]["assertion"],
            &c2["observed"]["assertion"],
            &c2["cause"]
        ),
        (&json!("holds"), &json!("fails"), &json!("cache differed")),
        "the audit's verdict is the bytes' (fails) against the stored one from the altered cache (holds), with cause `cache differed`; got {c2}"
    );
    for v in changed {
        assert!(
            ["C1", "C2", "C3", "C4", "C5", "C6"].contains(&v["ref"].as_str().unwrap())
                && v["cause"] == "cache differed",
            "every changed verdict cites F1@v1 and is caused by the cache; got {v}"
        );
    }
    // The owner re-checks the moved claims; the next audit is clean.
    for v in changed {
        let claim_ref = ClaimRef::parse(v["ref"].as_str().unwrap()).unwrap();
        tm_core::ops::claim_check::recheck(&mut fx.core, &fx.cap, claim_ref).unwrap();
    }
    let again = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert!(
        e3402(&again).is_empty() && again.counts.verdicts_changed == 0,
        "looked for a clean audit after the re-checks; got {:?} and {:?}",
        again.errors,
        again.counts
    );
    let list = claims_list_json(&mut fx.core, &ListFilter::default()).unwrap();
    let c2 = list
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["ref"] == "C2")
        .unwrap();
    assert_eq!(
        c2["verdict"]["assertion"], "fails",
        "the re-check recorded the bytes' verdict; got {c2}"
    );
}

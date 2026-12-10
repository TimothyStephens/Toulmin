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

/// `tm audit` after a tamper (item 80): the report names the finding with
/// its code in `findings`, in `audit.json`'s `integrity`, on the page, and
/// in `errors`; `files`, `verdicts`, and `open` are empty; no lock was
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
        let body = rows
            .iter()
            .filter_map(|r| r.text(0))
            .next_back()
            .unwrap()
            .to_owned();
        assert!(
            body.contains("\"outcome\":\"holds\""),
            "looked for C1's stored evidence outcome holds in the index row; got {body}"
        );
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
        (n, m)
    };
    assert!(
        forged.0 >= 1 && forged.1 >= 1,
        "looked for C1's verdicts rows and C2's claim_revisions row forged; got {forged:?}"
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
    assert_eq!(n, 1, "looked for one file_versions row of {version} forged; got {n}");
    real
}

/// Item 80 (review f1 of `reviews/2026-12-10-p8-followup.md`; owner
/// ruling, 2026-12-10): the re-hash compares the disk with the chain's
/// fingerprint (`rehash_files` reads the latest version through
/// `read_version`), so a forged `file_versions.fingerprint` on a file's
/// latest version neither hides a changed file nor makes an unchanged file
/// a mismatch. The re-run still reads each cited version's fingerprint from
/// the index, so on a claim that cites that version the forgery shows as a
/// changed verdict (cause `data changed`) or as `E3203` from `table_of`,
/// never as clean. The re-run runs after the re-hash and an `E3203` returns
/// before the report is written, so the re-hash half is asserted on a
/// project with no claims and the re-run half on the fixture's ten.
///
/// The parse-cache runbook row (`docs/design/runbook-to-p1.md`, section 6)
/// names this scenario: when the re-run reads the cited fingerprints from
/// the chain, the second half flips to no verdict change and no error.
#[test]
fn forged_latest_fingerprint_leaves_the_rehash_alone_and_is_never_read_as_clean() {
    let forged = EventId::parse(&format!("sha256:{}", "cd".repeat(32))).unwrap();

    // The re-hash half: five files registered, none cited.
    let mut fx = Fx::registered();
    let real = forge_fingerprint(&mut fx, "F1@v1", &forged);
    let report = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap_or_else(|e| {
        panic!("looked for the audit to complete on a sound chain with no claims; got {e}")
    });
    assert!(
        report.event.is_some() && report.findings.is_empty(),
        "the chain is sound, so the audit completes; got findings {:?}",
        report.findings
    );
    assert!(
        report.counts.files_rehashed >= 1,
        "looked for de.tsv among the files re-hashed; got {:?}",
        report.counts
    );
    assert_eq!(
        (report.counts.mismatches, &report.json["files"]),
        (0, &json!([])),
        "looked for no hash mismatch: the re-hash compares disk with the chain's fingerprint {real}, not with the forged row {forged}; got {}",
        report.json["files"]
    );
    assert!(
        !report
            .errors
            .iter()
            .any(|e| e.code == Code::E3401),
        "looked for no E3401 after a forged fingerprint on an unchanged file; got {:?}",
        report.errors
    );

    // The re-run half: F1@v1 is cited by C1 to C6, each with steps and an
    // assertion, so `table_of` looks the bytes up under the forged
    // fingerprint. The parse-cache runbook row flips this half to "no
    // verdict change" when the cited fingerprints come from the chain.
    let mut fx = Fx::with_claims();
    let clean = audit::audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
    assert_eq!(
        clean.counts.verdicts_changed, 0,
        "the audit before the forgery is clean; {:?}",
        clean.counts
    );
    let real = forge_fingerprint(&mut fx, "F1@v1", &forged);
    let citing = ["C1", "C2", "C3", "C4", "C5", "C6"];
    match audit::audit(&mut fx.core, &fx.cap, &Args::default()) {
        Ok(report) => {
            assert_eq!(
                (report.counts.mismatches, &report.json["files"]),
                (0, &json!([])),
                "looked for no hash mismatch (the re-hash reads the chain's {real}); got {}",
                report.json["files"]
            );
            let changed = report.json["verdicts"].as_array().unwrap();
            let refs: Vec<&str> = changed.iter().map(|v| v["ref"].as_str().unwrap()).collect();
            assert!(
                !refs.is_empty() && refs.iter().all(|r| citing.contains(r)),
                "looked for a changed verdict on claims citing F1@v1 ({citing:?}), never a clean re-run under the forged fingerprint {forged}; got {changed:?}"
            );
            for v in changed {
                assert_eq!(
                    v["cause"], "data changed",
                    "looked for cause `data changed` on a verdict moved by the forged fingerprint; got {v}"
                );
            }
        }
        Err(e) => assert_eq!(
            e.catalog_code(),
            Some(Code::E3203),
            "looked for E3203 (the bytes of F1@v1 looked up under the forged fingerprint {forged} are not available) or a changed verdict, never a clean report; got {e}"
        ),
    }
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
    assert_eq!(report.counts.verdicts_changed, 1, "{:?}", report.counts);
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

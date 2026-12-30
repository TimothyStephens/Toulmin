//! Item 42: two processes contend; a paused holder is fenced out after a
//! simulated takeover; the same two cases on an NFS mount when
//! `TM_NFS_DIR` names one (`cargo test -p tm-record --lib -- --ignored nfs`).
//! A module of the crate, so the appends go through the crate-private path
//! and no test holds an `OwnerCap` (rule 4).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test harness: panics report setup failures"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::head::Head;
use crate::segment;
use crate::{Batch, Code, LockOptions, Record, TornTail};
use serde_json::json;
use tm_formats::envelope::{Actor, ActorKind, Source, SourceKind};
use tm_formats::events::{EventType, KnownEvent};

const AT: &str = "2026-11-11T12:00:00Z";

fn opts(takeover_ms: u64, wait_ms: Option<u64>) -> LockOptions {
    LockOptions {
        heartbeat: Duration::from_millis(100),
        takeover: Duration::from_millis(takeover_ms),
        wait: wait_ms.map(Duration::from_millis),
        poll: Duration::from_millis(20),
        host: None,
    }
}

fn event(i: u64) -> KnownEvent {
    KnownEvent::new(
        EventType::SettingsChanged,
        &json!({"key": "view.rows_per_page", "value": {"t": "int", "v": i.to_string()}, "previous": null}),
    )
    .expect("event")
}

fn batch(lock: &crate::Lock, i: u64) -> Batch {
    let actor = Actor {
        kind: ActorKind::Owner,
        id: "tim".into(),
    };
    let src = Source {
        source: SourceKind::Cli,
        tty: false,
        harness_env: false,
        confirmed_by: None,
    };
    let mut events = Vec::new();
    if let Some(t) = lock.torn_tail() {
        events.push(KnownEvent::new(EventType::ChainTornTailTruncated, &t.body()).expect("torn"));
    }
    if let Some(b) = lock.taken_over_body() {
        events.push(KnownEvent::new(EventType::LockTakenOver, &b).expect("takeover"));
    }
    events.push(event(i));
    Batch::build(
        lock.head_at_lock(),
        lock.epoch(),
        AT,
        &actor,
        Some(&src),
        &events,
    )
    .expect("batch")
}

fn new_record(dir: &Path) -> Record {
    Record::create(dir, "p-lock-test", "o-1", AT).expect("create")
}

/// The child process: hold the lock for `TM_LOCK_HOLD_MS`, heartbeating,
/// then release. Signals readiness by creating `<dir>/held`.
#[test]
fn child_holder() {
    let Some(dir) = std::env::var_os("TM_LOCK_CHILD_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let hold: u64 = std::env::var("TM_LOCK_HOLD_MS")
        .expect("hold")
        .parse()
        .expect("ms");
    let record = Record::open(&dir).expect("open");
    let lock = record
        .lock(&opts(2000, Some(2000)), |_, _| {})
        .expect("child lock");
    std::fs::write(dir.join("held"), b"1").expect("held marker");
    std::thread::sleep(Duration::from_millis(hold));
    let head = record
        .append_locked(&lock, &batch(&lock, 1))
        .expect("child append");
    std::fs::write(dir.join("appended"), head.seq.to_string()).expect("appended marker");
    lock.release().expect("release");
}

fn spawn_child(dir: &Path, hold_ms: u64) -> std::process::Child {
    Command::new(std::env::current_exe().expect("exe"))
        .args([
            "--exact",
            "lock_tests::child_holder",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("TM_LOCK_CHILD_DIR", dir)
        .env("TM_LOCK_HOLD_MS", hold_ms.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn child")
}

fn wait_for(path: &Path, limit: Duration) {
    let start = Instant::now();
    while !path.exists() {
        assert!(start.elapsed() < limit, "{} never appeared", path.display());
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn two_processes_contend(dir: &Path) {
    let record = new_record(dir);
    let mut child = spawn_child(dir, 1200);
    wait_for(&dir.join("held"), Duration::from_secs(30));
    // A live holder: waiting out `wait` fails with E2201 and the holder is
    // reported on each poll with the time until takeover.
    let mut polls = 0;
    let err = record
        .lock(&opts(5000, Some(400)), |holder, remaining| {
            polls += 1;
            assert_eq!(holder.pid, u64::from(child.id()));
            assert!(remaining <= Duration::from_millis(5000));
        })
        .expect_err("live holder keeps the lock");
    assert_eq!(err.catalog_code(), Some(Code::E2201));
    assert!(polls > 0);
    assert!(record.lock_status().expect("status").is_some());
    // When the child releases, the lock is taken without a takeover.
    let lock = record
        .lock(&opts(5000, Some(10_000)), |_, _| {})
        .expect("lock after release");
    assert!(lock.taken_over().is_none());
    assert!(child.wait().expect("child exit").success());
    wait_for(&dir.join("appended"), Duration::from_secs(5));
    assert_eq!(
        lock.head_at_lock().seq,
        1,
        "the child's batch is on the chain"
    );
    assert_eq!(lock.epoch(), 2);
    record
        .append_locked(&lock, &batch(&lock, 2))
        .expect("append");
    lock.release().expect("release");
    assert!(record.lock_status().expect("status").is_none());
    assert_eq!(record.events().expect("scan").count(), 2);
    assert_eq!(record.verify().expect("verify"), vec![]);
}

fn paused_holder_is_fenced_out(dir: &Path) {
    let record = new_record(dir);
    let mut paused = record
        .lock(&opts(300, Some(1000)), |_, _| {})
        .expect("first lock");
    assert_eq!(paused.epoch(), 1);
    // Simulate the pause: the holder stops heartbeating (a stopped process)
    // while a second handle waits out the takeover timeout and takes over.
    paused.suspend_heartbeat();
    let other = Record::open(dir).expect("open");
    let mut saw_holder = false;
    let taker = other
        .break_lock(&opts(300, None), |holder, _| {
            saw_holder |= holder.pid == u64::from(std::process::id());
        })
        .expect("takeover");
    assert!(saw_holder, "the stale holder was reported while waiting");
    assert_eq!(taker.taken_over().map(|h| h.epoch), Some(1));
    assert!(
        !dir.join("main").join("lock.stale").exists(),
        "the stale file renamed aside is removed once the taker's lock exists"
    );
    assert_eq!(taker.epoch(), 2);
    other
        .append_locked(&taker, &batch(&taker, 1))
        .expect("append after takeover");
    // The paused writer wakes and tries to append with its epoch-1 lock and
    // a batch built on the HEAD it saw: the fencing re-read refuses it.
    let stale_head = crate::Head {
        epoch: 1,
        ..crate::Head::initial(record.genesis())
    };
    let old_batch =
        Batch::build(&stale_head, 1, AT, &actor(), Some(&src()), &[event(9)]).expect("batch");
    let err = record
        .append_locked(&paused, &old_batch)
        .expect_err("fenced out");
    assert_eq!(err.catalog_code(), Some(Code::E2102), "{err}");
    // Releasing the paused lock must not remove the new holder's file.
    paused.release().expect("release paused");
    assert!(
        record.lock_status().expect("status").is_some(),
        "the taker's lock file survives"
    );
    taker.release().expect("release");
    assert!(record.lock_status().expect("status").is_none());
    let events: Vec<_> = record
        .events()
        .expect("scan")
        .map(|e| e.expect("event"))
        .collect();
    assert_eq!(events.len(), 2, "takeover event plus one");
    assert_eq!(events[0].type_name(), "lock.taken_over");
    assert_eq!(record.verify().expect("verify"), vec![]);
}

fn actor() -> Actor {
    Actor {
        kind: ActorKind::Owner,
        id: "tim".into(),
    }
}

fn src() -> Source {
    Source {
        source: SourceKind::Cli,
        tty: false,
        harness_env: false,
        confirmed_by: None,
    }
}

/// One batch under a fresh lock, as the Core does per command.
fn append_one(record: &Record, i: u64) -> Head {
    let lock = record
        .lock(&opts(300, Some(1000)), |_, _| {})
        .expect("lock");
    let head = record
        .append_locked(&lock, &batch(&lock, i))
        .expect("append");
    lock.release().expect("release");
    head
}

/// 3.1: a sealing completed, then the writer died before its batch's HEAD
/// rename. The lock succeeds, the orphan segment is removed and recorded,
/// and the next append rolls to the next segment without sealing again.
fn crash_after_seal(dir: &Path) {
    let record = new_record(dir).with_segment_limit(1200);
    let main = record.main_dir();
    let mut before = Head::read(&main).expect("HEAD");
    let mut i = 1;
    loop {
        let head = append_one(&record, i);
        if head.segment > before.segment {
            break;
        }
        before = head;
        i += 1;
    }
    // Put HEAD back to the state before the batch that rolled; the epoch is
    // the one the dying writer held.
    let now = Head::read(&main).expect("HEAD");
    Head {
        epoch: now.epoch,
        ..before.clone()
    }
    .write(&main)
    .expect("HEAD rewritten");
    let sealed = before.segment;
    assert_eq!(
        segment::forms(&main, sealed),
        (false, true),
        "HEAD.segment packed-only"
    );
    assert_eq!(
        segment::forms(&main, sealed + 1),
        (true, false),
        "orphan plain segment"
    );
    let orphan_len = segment::plain_len(&main, sealed + 1).expect("len");
    assert!(orphan_len > 0);
    let names: Vec<String> = record
        .verify()
        .expect("verify")
        .iter()
        .map(|f| f.kind.name().to_owned())
        .collect();
    assert_eq!(names, ["torn_tail_beyond_head"], "audit names the state");

    let lock = record
        .lock(&opts(300, Some(1000)), |_, _| {})
        .expect("the lock succeeds after a crash between the seal and the HEAD rename");
    assert_eq!(
        lock.torn_tail(),
        Some(TornTail {
            segment: sealed + 1,
            offset: 0,
            bytes: orphan_len
        })
    );
    assert_eq!(
        segment::forms(&main, sealed + 1),
        (false, false),
        "the orphan is gone"
    );
    let b = batch(&lock, 99);
    let head = record.append_locked(&lock, &b).expect("append rolls");
    assert_eq!(head.segment, sealed + 1);
    assert_eq!(head.offset, b.framed_len());
    assert_eq!(
        segment::forms(&main, sealed),
        (false, true),
        "not sealed again"
    );
    lock.release().expect("release");
    assert_eq!(record.verify().expect("verify"), vec![]);
    let truncations = record
        .events()
        .expect("scan")
        .map(|e| e.expect("event"))
        .filter(|e| e.type_name() == "chain.torn_tail_truncated")
        .count();
    assert_eq!(truncations, 1);
}

/// 3.1 Takeover with two waiters: the handle that renamed the stale lock
/// aside loses the `O_EXCL` create to another handle, which never renamed
/// anything. The displaced holder is still recorded, once, read from
/// `lock.stale` by the handle that won the create.
fn two_waiters_split_rename_and_create(dir: &Path) {
    let record = new_record(dir);
    let main = record.main_dir();
    let mut paused = record
        .lock(&opts(300, Some(1000)), |_, _| {})
        .expect("first lock");
    assert_eq!(paused.epoch(), 1);
    paused.suspend_heartbeat();
    // Waiter W2 saw the heartbeat go stale and won the rename, then stalled
    // before its create: exactly what Record::lock does, driven by hand.
    std::fs::rename(main.join("lock"), main.join("lock.stale")).expect("rename aside");
    // Waiter W3 reaches the create first, with nothing at main/lock.
    let w3 = Record::open(dir).expect("open");
    let taker = w3
        .lock(&opts(300, Some(1000)), |_, _| {})
        .expect("W3 takes the lock");
    assert_eq!(
        taker.taken_over().map(|h| h.epoch),
        Some(1),
        "the displaced holder is read from lock.stale"
    );
    assert_eq!(taker.epoch(), 2);
    assert!(!main.join("lock.stale").exists());
    w3.append_locked(&taker, &batch(&taker, 1))
        .expect("append with the takeover event");
    // W2 resumes: a live lock exists, so its pending takeover is cancelled
    // and it waits like any other waiter.
    let w2 = Record::open(dir).expect("open");
    let err = w2
        .lock(&opts(5000, Some(300)), |_, _| {})
        .expect_err("W3 holds the lock");
    assert_eq!(err.catalog_code(), Some(Code::E2201));
    taker.release().expect("release");
    let later = w2
        .lock(&opts(300, Some(1000)), |_, _| {})
        .expect("W2 locks after W3");
    assert!(later.taken_over().is_none(), "no second takeover record");
    assert_eq!(later.epoch(), 3);
    w2.append_locked(&later, &batch(&later, 2)).expect("append");
    later.release().expect("release");
    paused.release().expect("release paused");
    assert!(record.lock_status().expect("status").is_none());
    let takeovers: Vec<_> = record
        .events()
        .expect("scan")
        .map(|e| e.expect("event"))
        .filter(|e| e.type_name() == "lock.taken_over")
        .collect();
    assert_eq!(takeovers.len(), 1, "exactly one lock.taken_over");
    let body = &takeovers[0].line.envelope["body"];
    assert_eq!(body["previous"]["epoch"], 1, "{body}");
    assert_eq!(body["epoch"], 2, "{body}");
    assert_eq!(record.verify().expect("verify"), vec![]);
}

#[test]
fn two_waiters_split_rename_and_create_local() {
    let dir = tempfile::tempdir().expect("tmp");
    two_waiters_split_rename_and_create(dir.path());
}

#[test]
fn crash_after_seal_local() {
    let dir = tempfile::tempdir().expect("tmp");
    crash_after_seal(dir.path());
}

#[test]
fn two_processes_contend_local() {
    let dir = tempfile::tempdir().expect("tmp");
    two_processes_contend(dir.path());
}

/// A lock file a killed writer left empty is broken after the takeover
/// timeout like any stale lock, but names no holder, so the acquisition
/// records no takeover and the next batch commits (3.1).
#[test]
fn an_empty_stale_lock_is_broken_without_a_takeover_record() {
    let dir = tempfile::tempdir().expect("tmp");
    let record = new_record(dir.path());
    std::fs::write(dir.path().join("main").join("lock"), b"").expect("empty lock");
    let lock = record
        .lock(&opts(200, Some(2000)), |_, _| {})
        .expect("takeover");
    assert!(
        lock.taken_over().is_none() && lock.taken_over_body().is_none(),
        "an empty lock file names no displaced holder"
    );
    record
        .append_locked(&lock, &batch(&lock, 1))
        .expect("append after breaking the empty lock");
    lock.release().expect("release");
    let types: Vec<String> = record
        .events()
        .expect("scan")
        .map(|e| e.expect("event").type_name().to_owned())
        .collect();
    assert_eq!(
        types,
        vec!["settings.changed".to_owned()],
        "no lock.taken_over"
    );
}

#[test]
fn paused_holder_is_fenced_out_local() {
    let dir = tempfile::tempdir().expect("tmp");
    paused_holder_is_fenced_out(dir.path());
}

fn nfs_dir() -> PathBuf {
    let base = std::env::var_os("TM_NFS_DIR")
        .expect("TM_NFS_DIR names an NFS mount for the ignored nfs cases");
    let dir = PathBuf::from(base).join(format!("tm-lock-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("mkdir on nfs");
    dir
}

#[test]
#[ignore = "needs TM_NFS_DIR on the CI NFS loopback mount"]
fn two_processes_contend_nfs() {
    two_processes_contend(&nfs_dir().join("contend"));
}

#[test]
#[ignore = "needs TM_NFS_DIR on the CI NFS loopback mount"]
fn paused_holder_is_fenced_out_nfs() {
    paused_holder_is_fenced_out(&nfs_dir().join("fenced"));
}

/// A `main/lock` that is a symbolic link to nothing: the exclusive create
/// fails on it and a read finds nothing, so the lock reports it instead
/// of spinning.
#[test]
fn a_dangling_lock_symlink_is_an_error_not_a_spin() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let main = dir.path().join("main");
    std::os::unix::fs::symlink("nowhere", main.join("lock")).unwrap();
    let started = Instant::now();
    let r = record.lock(&opts(300, Some(5000)), |_, _| {});
    assert!(
        matches!(r, Err(crate::Error::Io { .. })),
        "wanted an I/O error on the link; got {r:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

/// A holder killed after writing its lock file but before its lock-time
/// HEAD write leaves HEAD's epoch below its own; the taker's epoch is
/// above both, so a batch the displaced holder still writes cannot share
/// it (full review of 2026-12-22, "Possible issues": epoch reused when a
/// paused holder is taken over).
#[test]
fn a_takeover_epoch_passes_the_displaced_holders_epoch() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let main = dir.path().join("main");
    let displaced = crate::LockHolder {
        host: "elsewhere".to_owned(),
        pid: 4242,
        started: "2026-12-24T00:00:00Z".to_owned(),
        heartbeat: "2026-12-24T00:00:00Z".to_owned(),
        epoch: 7,
    };
    let mut text = tm_formats::canonical::canonical(&displaced.to_json()).expect("canonical");
    text.push('\n');
    std::fs::write(main.join("lock"), text).expect("stale lock file");
    let taker = record
        .break_lock(&opts(300, None), |_, _| {})
        .expect("takeover of a holder HEAD never saw");
    assert_eq!(taker.taken_over().map(|h| h.epoch), Some(7));
    assert_eq!(taker.epoch(), 8, "above HEAD's 0 and the displaced 7");
}

/// 3.1: a `HEAD.offset` inside a committed batch is corruption and nothing
/// truncates it; the lock refuses instead of cutting the batch in two.
#[test]
fn a_head_offset_inside_a_batch_is_refused_at_lock_time() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    append_one(&record, 1);
    let head = append_one(&record, 2);
    let main = record.main_dir();
    let seg = segment::plain_path(&main, head.segment);
    let len = std::fs::metadata(&seg).unwrap().len();
    Head {
        offset: head.offset - 5,
        ..head
    }
    .write(&main)
    .unwrap();
    let Err(e) = record.lock(&opts(300, Some(500)), |_, _| {}) else {
        panic!("the lock was granted")
    };
    assert_eq!(e.catalog_code(), Some(Code::E2103));
    assert!(e.to_string().contains("head_offset_mismatch"), "{e}");
    assert_eq!(
        std::fs::metadata(&seg).unwrap().len(),
        len,
        "nothing was truncated"
    );
    assert!(!main.join("lock").exists(), "the lock file was cleaned up");
}

/// 3.1: a HEAD whose `seq`, `batch`, `last_id` or `epoch` contradicts the
/// last batch before it is corruption (`head_field_mismatch`), refused at
/// lock time before a batch built on it would fork the chain; the true
/// HEAD put back, the record locks and appends.
#[test]
fn a_head_contradicting_the_last_batch_is_refused_at_lock_time() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let first = append_one(&record, 1);
    let head = append_one(&record, 2);
    let main = record.main_dir();
    let seg = segment::plain_path(&main, head.segment);
    let bytes = std::fs::read(&seg).unwrap();
    let edits = [
        (
            Head {
                seq: head.seq + 1,
                ..head.clone()
            },
            "HEAD.seq",
        ),
        (
            Head {
                seq: head.seq - 1,
                ..head.clone()
            },
            "HEAD.seq",
        ),
        (
            Head {
                batch: head.batch - 1,
                ..head.clone()
            },
            "HEAD.batch",
        ),
        (
            Head {
                batch: head.batch + 1,
                ..head.clone()
            },
            "HEAD.batch",
        ),
        (
            Head {
                last_id: first.last_id.clone(),
                ..head.clone()
            },
            "HEAD.last_id",
        ),
        (
            Head {
                epoch: 0,
                ..head.clone()
            },
            "HEAD.epoch",
        ),
    ];
    for (edited, what) in edits {
        edited.write(&main).unwrap();
        let Err(e) = record.lock(&opts(300, Some(500)), |_, _| {}) else {
            panic!("the lock was granted over a wrong {what}")
        };
        assert_eq!(e.catalog_code(), Some(Code::E2103), "{what}: {e}");
        let text = e.to_string();
        assert!(
            text.contains(what) && text.contains("head_field_mismatch"),
            "{what}: {e}"
        );
        assert_eq!(
            std::fs::read(&seg).unwrap(),
            bytes,
            "{what}: nothing was written"
        );
        assert_eq!(
            Head::read(&main).unwrap(),
            edited,
            "{what}: HEAD was left as found"
        );
        assert!(
            !main.join("lock").exists(),
            "{what}: the lock file was cleaned up"
        );
    }
    head.write(&main).unwrap();
    let after = append_one(&record, 3);
    assert_eq!(after.seq, head.seq + 1);
    assert_eq!(
        record.verify().unwrap(),
        Vec::new(),
        "the chain verifies clean"
    );
}

/// A byte changed inside the last committed batch is refused at lock time
/// (`E2103`, the payload against its header's `h`), since the lock reads
/// that payload anyway; a byte changed in an earlier batch is the
/// verifier's finding (`segment_byte_changed` at the line, or
/// `batch_hash_mismatch`) and not the lock's. The bytes put back, the
/// record appends.
#[test]
fn a_byte_changed_inside_the_last_batch_is_refused_at_lock_time() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let first = append_one(&record, 1);
    let head = append_one(&record, 2);
    let main = record.main_dir();
    let seg = segment::plain_path(&main, head.segment);
    let bytes = std::fs::read(&seg).unwrap();
    // The last line is the last event: its third-to-last byte is inside
    // the JSON, before the closing `}` and the newline.
    let mut edited = bytes.clone();
    let k = edited.len() - 3;
    edited[k] = if edited[k] == b'X' { b'Y' } else { b'X' };
    std::fs::write(&seg, &edited).unwrap();
    let Err(e) = record.lock(&opts(300, Some(500)), |_, _| {}) else {
        panic!("the lock was granted over an edited last batch")
    };
    assert_eq!(e.catalog_code(), Some(Code::E2103), "{e}");
    assert!(e.to_string().contains("does not hash to its header"), "{e}");
    assert_eq!(std::fs::read(&seg).unwrap(), edited, "nothing was written");
    assert!(!main.join("lock").exists(), "the lock file was cleaned up");
    std::fs::write(&seg, &bytes).unwrap();
    let after = append_one(&record, 3);
    assert_eq!(after.seq, head.seq + 1);
    assert_eq!(
        record.verify().unwrap(),
        Vec::new(),
        "the chain verifies clean"
    );
    // An earlier batch edited: not the lock's check. The first batch's
    // last byte inside its JSON lies at `first`'s offset minus 3.
    let mut earlier = std::fs::read(&seg).unwrap();
    let j = usize::try_from(first.offset).unwrap() - 3;
    earlier[j] = if earlier[j] == b'X' { b'Y' } else { b'X' };
    std::fs::write(&seg, &earlier).unwrap();
    append_one(&record, 4);
    let findings = record.verify().unwrap();
    assert!(
        findings.iter().any(|f| matches!(
            f.kind,
            crate::FindingKind::SegmentByteChanged | crate::FindingKind::BatchHashMismatch
        )),
        "the verifier, not the lock, finds a byte changed in an earlier batch: {findings:?}"
    );
}

/// A fresh record's HEAD claiming a committed event is refused the same
/// way: before the first batch, HEAD is `seq` 0, `batch` 0 and the genesis.
#[test]
fn a_fresh_head_claiming_a_committed_event_is_refused_at_lock_time() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let main = record.main_dir();
    let head = record.head().unwrap();
    Head {
        seq: 1,
        ..head.clone()
    }
    .write(&main)
    .unwrap();
    let Err(e) = record.lock(&opts(300, Some(500)), |_, _| {}) else {
        panic!("the lock was granted")
    };
    assert_eq!(e.catalog_code(), Some(Code::E2103), "{e}");
    assert!(e.to_string().contains("head_field_mismatch"), "{e}");
    head.write(&main).unwrap();
    append_one(&record, 1);
    assert_eq!(
        record.verify().unwrap(),
        Vec::new(),
        "the chain verifies clean"
    );
}

/// A `HEAD.segment` past the segments present is refused at lock time
/// (`head_field_mismatch`), before the append would walk to it.
#[test]
fn a_head_segment_beyond_the_files_is_refused_at_lock_time() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let main = record.main_dir();
    let head = record.head().unwrap();
    Head {
        segment: (1 << 53) - 1,
        offset: 0,
        ..head
    }
    .write(&main)
    .unwrap();
    let started = Instant::now();
    let Err(e) = record.lock(&opts(300, Some(500)), |_, _| {}) else {
        panic!("the lock was granted")
    };
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(e.catalog_code(), Some(Code::E2103));
    assert!(e.to_string().contains("head_field_mismatch"), "{e}");
    assert!(!main.join("lock").exists());
}

/// 3.1: the inode created with `O_EXCL` is the lock. A holder whose file
/// was moved aside and replaced by a copy (same epoch) fails its own
/// commit instead of writing under a lock it no longer holds.
#[test]
fn a_lock_moved_aside_fails_its_own_commit() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let main = record.main_dir();
    let before = record.head().unwrap();
    let mut lock = record.lock(&opts(300, Some(500)), |_, _| {}).unwrap();
    let b = batch(&lock, 1);
    // No heartbeat rewrite while the file is copied: a torn copy would
    // parse as epoch 0 and fail the epoch re-read instead of the inode check.
    lock.suspend_heartbeat();
    std::fs::rename(main.join("lock"), main.join("lock.moved")).unwrap();
    std::fs::copy(main.join("lock.moved"), main.join("lock")).unwrap();
    let Err(e) = record.append_locked(&lock, &b) else {
        panic!("the append was accepted")
    };
    assert_eq!(e.catalog_code(), Some(Code::E2102));
    let after = record.head().unwrap();
    assert_eq!(
        (after.batch, after.seq),
        (before.batch, before.seq),
        "nothing committed"
    );
    drop(lock);
    assert!(
        main.join("lock").exists(),
        "the other file at the path is left alone"
    );
}

/// A taker that died between renaming a stale holder aside and writing
/// its own holder leaves an empty lock beside `lock.stale`. The next
/// waiter removes the empty file instead of renaming it over the record,
/// so the displaced holder is still recorded and its epoch passed.
#[test]
fn an_empty_lock_beside_a_recorded_stale_holder_keeps_the_record() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let main = record.main_dir();
    let ghost = crate::lock::LockHolder {
        host: "ghost".into(),
        pid: 4242,
        started: AT.into(),
        heartbeat: AT.into(),
        epoch: 7,
    };
    let mut text = tm_formats::canonical::canonical(&ghost.to_json()).unwrap();
    text.push('\n');
    std::fs::write(main.join("lock.stale"), text).unwrap();
    std::fs::write(main.join("lock"), b"").unwrap();
    let lock = record.lock(&opts(50, Some(3000)), |_, _| {}).unwrap();
    assert_eq!(lock.epoch(), 8, "above the displaced holder's epoch");
    let displaced = lock.taken_over().expect("the displaced holder is recorded");
    assert_eq!((displaced.host.as_str(), displaced.pid), ("ghost", 4242));
    assert!(!main.join("lock.stale").exists());
}

/// 3.1: the boundary check runs on every lock, not only when a torn tail
/// exists: a segment cut to exactly a `HEAD.offset` inside a batch is
/// refused too.
#[test]
fn a_segment_ending_inside_a_batch_at_head_offset_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    append_one(&record, 1);
    let head = append_one(&record, 2);
    let main = record.main_dir();
    let seg = segment::plain_path(&main, head.segment);
    let cut = head.offset - 5;
    std::fs::OpenOptions::new()
        .write(true)
        .open(&seg)
        .unwrap()
        .set_len(cut)
        .unwrap();
    Head {
        offset: cut,
        ..head
    }
    .write(&main)
    .unwrap();
    let Err(e) = record.lock(&opts(300, Some(500)), |_, _| {}) else {
        panic!("the lock was granted")
    };
    assert_eq!(e.catalog_code(), Some(Code::E2103));
    assert!(e.to_string().contains("head_offset_mismatch"), "{e}");
}

/// A `HEAD.tmp*` left by a crash is removed when the lock is taken.
#[test]
fn head_temporaries_are_removed_at_lock_time() {
    let dir = tempfile::tempdir().unwrap();
    let record = new_record(dir.path());
    let main = record.main_dir();
    std::fs::write(main.join("HEAD.tmp"), b"{").unwrap();
    std::fs::write(main.join("HEAD.tmp.7"), b"{").unwrap();
    let lock = record.lock(&opts(300, Some(500)), |_, _| {}).unwrap();
    assert!(!main.join("HEAD.tmp").exists());
    assert!(!main.join("HEAD.tmp.7").exists());
    lock.release().unwrap();
}

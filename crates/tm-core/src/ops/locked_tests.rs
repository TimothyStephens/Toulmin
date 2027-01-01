//! M1 of the P7 core review (3.1; item 75): a locked command refused after
//! acquisition still puts the lock's queued events on the chain. A refused
//! `file.register` after a torn tail records `chain.torn_tail_truncated`;
//! a refused command after a takeover records `lock.taken_over`. Re-audit
//! m9: so does a failure inside `Core::lock` itself, of the index catch-up
//! or of read-in.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test harness: panics report setup failures"
)]

use tm_files::Registration;

use crate::Code;
use crate::ops::file_register::{self, Args};
use crate::testutil::{Fixture, checksum_list, code_of, wrong_checksum_line};

fn register_refused(fx: &mut Fixture) {
    fx.write("data.tsv", "a\tb\n1\t2\n");
    let list = checksum_list(fx.tmp.path(), &wrong_checksum_line("data.tsv"));
    let args = Args {
        path: std::path::Path::new("data.tsv"),
        registration: Registration {
            title: "Data".into(),
            description: "A table".into(),
            source: None,
        },
        checksums: Some(&list),
        defer_hash: false,
    };
    // The checksum comparison runs inside the lock (section 9's
    // `file.register` row), so this refusal is on an error path after
    // `Core::lock`.
    let e = file_register::register(&mut fx.core, &fx.cap, &args).unwrap_err();
    assert_eq!(code_of(&e), Some(Code::E3004), "{e}");
    assert_eq!(
        fx.count_events("file.registered"),
        0,
        "nothing of the command's own"
    );
}

#[test]
fn a_refused_register_records_the_torn_tail() {
    let mut fx = Fixture::init();
    let head_before = fx.core.project.record.head().unwrap();
    fx.tear_tail(b"{\"torn\":true}\n");
    register_refused(&mut fx);
    assert_eq!(fx.count_events("chain.torn_tail_truncated"), 1);
    let head = fx.core.project.record.head().unwrap();
    assert_eq!(head.seq, head_before.seq + 1, "one batch of one event");
    assert!(
        fx.core.project.record.verify().unwrap().is_empty(),
        "the chain verifies clean after the truncation and the record of it"
    );
    // The next lock finds no torn tail and writes no second record.
    let locked = fx.core.lock(&fx.cap).unwrap();
    assert!(locked.read_in.torn_tail.is_none());
    locked.release().unwrap();
    assert_eq!(fx.count_events("chain.torn_tail_truncated"), 1);
}

#[test]
fn a_refused_command_after_a_takeover_records_it() {
    let mut fx = Fixture::init();
    fx.force_setting("lock.takeover_seconds", "{\"t\":\"int\",\"v\":\"1\"}")
        .unwrap();
    let opts = fx.core.settings.lock_options();
    assert_eq!(opts.takeover.as_secs(), 1);
    // A holder that stops heartbeating: what a dead process looks like.
    let mut paused = fx.core.project.record.lock(&opts, |_, _| {}).unwrap();
    paused.suspend_heartbeat();
    register_refused(&mut fx);
    assert_eq!(fx.count_events("lock.taken_over"), 1);
    assert_eq!(fx.count_events("file.registered"), 0);
    drop(paused);
    // The taker's record names the displaced holder.
    let e = fx
        .core
        .project
        .record
        .events_of_type("lock.taken_over")
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let previous = &e.line.envelope["body"]["previous"];
    assert!(previous.is_object(), "{previous}");
}

#[test]
fn a_release_without_a_commit_records_the_queue() {
    // `report.add` on a registered path commits nothing; the queued events
    // still reach the chain through `release`.
    let mut fx = Fixture::init();
    fx.tear_tail(b"garbage\n");
    let locked = fx.core.lock(&fx.cap).unwrap();
    assert!(locked.read_in.torn_tail.is_some());
    locked.release().unwrap();
    assert_eq!(fx.count_events("chain.torn_tail_truncated"), 1);
}

/// The chain after a `Core::lock` that failed inside the Core, after the
/// Record truncated a torn tail: the truncation is recorded once, and the
/// next lock has nothing to add.
fn lock_failed_after_a_torn_tail(fx: &mut Fixture, e: &crate::Error) {
    assert_eq!(fx.count_events("chain.torn_tail_truncated"), 1, "{e}");
    assert!(
        fx.core.project.record.verify().unwrap().is_empty(),
        "the chain verifies clean"
    );
    let locked = fx.core.lock(&fx.cap).unwrap();
    assert!(locked.read_in.torn_tail.is_none());
    locked.release().unwrap();
    assert_eq!(fx.count_events("chain.torn_tail_truncated"), 1);
}

#[test]
fn a_failing_index_sync_inside_lock_records_the_torn_tail() {
    let mut fx = Fixture::init();
    fx.tear_tail(b"{\"torn\":true}\n");
    // `index::sync` reads `head` first; without the table it fails, after
    // the Record has truncated the tail and before read-in.
    fx.core.index.execute_batch("DROP TABLE head;").unwrap();
    let e = fx.core.lock(&fx.cap).err().expect("`Core::lock` fails");
    assert!(matches!(e, crate::Error::Index(_)), "{e}");
    assert!(
        !fx.core.project.record.main_dir().join("lock").exists(),
        "the lock is released"
    );
    // The next lock rebuilds the index (3.4) and finds the chain whole.
    fx.core
        .index
        .execute_batch(&crate::index::schema_if_not_exists())
        .unwrap();
    lock_failed_after_a_torn_tail(&mut fx, &e);
}

#[test]
fn a_failing_read_in_inside_lock_records_the_torn_tail() {
    let mut fx = Fixture::init();
    fx.tear_tail(b"garbage\n");
    crate::ops::read_in::fail::next();
    let e = fx.core.lock(&fx.cap).err().expect("`Core::lock` fails");
    assert_eq!(code_of(&e), Some(Code::E1002), "{e}");
    assert!(!fx.core.project.record.main_dir().join("lock").exists());
    lock_failed_after_a_torn_tail(&mut fx, &e);
}

/// Two commits under one lock write the lock's queued event once: the
/// second batch carries the command's events only.
#[test]
fn a_second_commit_under_the_same_lock_does_not_repeat_the_queued_events() {
    use tm_formats::events::{EventType, KnownEvent};

    let mut fx = Fixture::init();
    fx.tear_tail(b"{\"torn\":true}\n");
    let setting = |n: u64| {
        KnownEvent::new(
            EventType::SettingsChanged,
            &serde_json::json!({"key": "view.rows_per_page", "value": {"t": "int", "v": n.to_string()}, "previous": null}),
        )
        .unwrap()
    };
    let mut locked = fx.core.lock(&fx.cap).unwrap();
    let first = locked
        .commit(&crate::ops::owner(&fx.cap), &[setting(3)])
        .unwrap();
    assert_eq!(first.queued, 1, "the torn tail's record goes first");
    let second = locked
        .commit(&crate::ops::owner(&fx.cap), &[setting(4)])
        .unwrap();
    assert_eq!(second.queued, 0, "{second:?}");
    assert_eq!(second.ids.len(), 1);
    locked.release().unwrap();
    assert_eq!(fx.count_events("chain.torn_tail_truncated"), 1);
    assert_eq!(fx.count_events("settings.changed"), 2);
}

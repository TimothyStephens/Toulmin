//! The main-chain lock's heartbeat as a second writer sees it (3.1; item
//! 42): `tm lock break` against a holder whose heartbeat still changes is
//! `E2201`, and against a holder whose heartbeat lapsed it takes the lock
//! over, records `lock.taken_over`, and the displaced holder's own commit
//! is refused as a fork (`E2102`). The holder's heartbeat period is set
//! through `settings.set`; the breaker's takeover period is shortened
//! below 11.19's 30 s floor in its own index alone, as the crate's unit
//! tests do (`testutil::force_setting`), so neither test waits the floor.

use std::time::{Duration, Instant};

use serde_json::json;
use tm_core::Code;
use tm_core::ops::{lock, owner, settings_set};
use tm_core::{Core, Dirs};
use tm_formats::envelope::SourceKind;
use tm_formats::events::{EventType, KnownEvent};
use tm_index::Param;

use crate::common::Fx;

/// A second `Core` on the fixture's project with its own cache root, as
/// another process's would be.
fn other(fx: &Fx) -> (tempfile::TempDir, Core) {
    let cache = tempfile::tempdir().unwrap();
    let dirs = Dirs {
        cache_root: cache.path().join("cache"),
        ..Dirs::under(fx.tmp.path())
    };
    let core = Core::open(&fx.repo, dirs, SourceKind::Cli).unwrap();
    (cache, core)
}

/// `lock.heartbeat_seconds` through `settings.set` (within 11.19's range).
fn set_heartbeat(fx: &mut Fx, seconds: u64) {
    settings_set::set(
        &mut fx.core,
        &fx.cap,
        "lock.heartbeat_seconds",
        &[seconds.to_string()],
    )
    .unwrap();
    assert_eq!(
        fx.core.settings.lock_options().heartbeat,
        Duration::from_secs(seconds)
    );
}

/// `lock.takeover_seconds` written into `core`'s index alone, bypassing
/// `settings.set`'s 30 s floor (11.19), as the crate's unit tests do.
fn force_takeover(core: &mut Core, seconds: u64) {
    let mut tx = core.tx().unwrap();
    tx.execute(
        "INSERT OR REPLACE INTO settings (key, value, event_id) VALUES (?, ?, 'test')",
        &[
            Param::from("lock.takeover_seconds"),
            Param::from(format!("{{\"t\":\"int\",\"v\":\"{seconds}\"}}")),
        ],
    )
    .unwrap();
    tx.commit().unwrap();
    core.reload_settings().unwrap();
    assert_eq!(
        core.settings.lock_options().takeover,
        Duration::from_secs(seconds)
    );
}

/// A `settings.changed` for the holder to commit under its lock.
fn rows_per_page(n: u64) -> KnownEvent {
    KnownEvent::new(
        EventType::SettingsChanged,
        &json!({"key": "view.rows_per_page", "value": {"t": "int", "v": n.to_string()}, "previous": null}),
    )
    .unwrap()
}

fn count(fx: &Fx, event_type: &str) -> usize {
    fx.core
        .project
        .record
        .events_of_type(event_type)
        .unwrap()
        .count()
}

/// A break against a holder whose heartbeat still changes is `E2201`
/// after one takeover period, and the holder's commit then lands.
#[test]
fn a_break_against_a_live_heartbeat_is_e2201_after_one_takeover_period() {
    let mut fx = Fx::init();
    set_heartbeat(&mut fx, 1);
    let (_cache, mut breaker) = other(&fx);
    force_takeover(&mut breaker, 3);
    let mut holder = fx.core.lock(&fx.cap).unwrap();
    let started = Instant::now();
    let mut polls = 0;
    let e = lock::break_lock(&mut breaker, &fx.cap, |_, _| polls += 1).unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E2201),
        "looked for E2201 heartbeat still changing; got {e}"
    );
    assert!(
        e.to_string().contains("heartbeat still changing"),
        "the message says why: {e}"
    );
    assert!(
        polls >= 1,
        "the waiting command was told who holds the lock; polls = {polls}"
    );
    let waited = started.elapsed();
    assert!(
        waited < Duration::from_secs(20),
        "the break gave up after the shortened takeover period, not 11.19's floor; waited {waited:?}"
    );
    let committed = holder
        .commit(&owner(&fx.cap), &[rows_per_page(3)])
        .expect("the holder still holds the lock after the refused break");
    assert_eq!(committed.own().len(), 1, "{committed:?}");
    holder.release().unwrap();
    assert_eq!(count(&fx, "lock.taken_over"), 0, "nothing was taken over");
    assert!(
        fx.core.project.record.verify().unwrap().is_empty(),
        "the chain verifies clean"
    );
}

/// A holder whose heartbeat lapsed is taken over after the takeover
/// period, the takeover is on the chain, and the holder's later commit is
/// refused as a fork with `E2102`.
#[test]
fn a_writer_whose_heartbeat_lapsed_is_taken_over_and_its_commit_is_refused() {
    let mut fx = Fx::init();
    // A heartbeat period well past the taker's takeover period: to the
    // taker, the holder's heartbeat has lapsed.
    set_heartbeat(&mut fx, 30);
    let (_cache, mut taker) = other(&fx);
    force_takeover(&mut taker, 3);
    let mut paused = fx.core.lock(&fx.cap).unwrap();
    let paused_epoch = paused.lock().epoch();
    let started = Instant::now();
    let displaced = lock::break_lock(&mut taker, &fx.cap, |_, _| {})
        .expect("the break takes over a lapsed heartbeat")
        .expect("the break displaced a holder");
    assert_eq!(
        displaced.epoch, paused_epoch,
        "the displaced holder is the paused writer; {displaced:?}"
    );
    let waited = started.elapsed();
    assert!(
        waited < Duration::from_secs(20),
        "the takeover came after the shortened period, not 11.19's floor; waited {waited:?}"
    );
    let e = paused
        .commit(&owner(&fx.cap), &[rows_per_page(3)])
        .unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E2102),
        "looked for E2102 fork; got {e}"
    );
    assert!(
        e.to_string().contains("another writer took the lock"),
        "the message names the takeover: {e}"
    );
    drop(paused);
    assert_eq!(
        count(&fx, "lock.taken_over"),
        1,
        "the takeover is on the chain"
    );
    assert_eq!(
        count(&fx, "settings.changed"),
        1,
        "the paused writer's event is not on the chain; only the heartbeat setting is"
    );
    let taken_over = fx
        .core
        .project
        .record
        .events_of_type("lock.taken_over")
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let body = &taken_over.line.envelope["body"];
    assert_eq!(
        body["previous"]["epoch"].as_u64(),
        Some(paused_epoch),
        "the record names the displaced holder; {body}"
    );
    assert!(
        body["epoch"].as_u64().is_some_and(|e| e > paused_epoch),
        "the taker's epoch is above the displaced holder's; {body}"
    );
    assert!(
        fx.core.project.record.verify().unwrap().is_empty(),
        "the chain verifies clean after the takeover"
    );
    // The paused writer's Core locks again as the next holder.
    let again = fx.core.lock(&fx.cap).unwrap();
    assert!(
        again.lock().epoch() > paused_epoch + 1,
        "the next lock's epoch is above the taker's"
    );
    again.release().unwrap();
}

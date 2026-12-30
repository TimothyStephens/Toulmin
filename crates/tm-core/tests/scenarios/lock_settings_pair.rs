//! `lock.takeover_seconds` and `lock.heartbeat_seconds` are checked as a
//! pair at `tm settings set` (3.1: a takeover reads the heartbeat; 11.19
//! bounds each key alone): a takeover period under twice the heartbeat
//! interval is `E7002`, whichever key is being set, and nothing is recorded.

use tm_core::Code;
use tm_core::ops::settings_set;

use crate::common::Fx;

fn set(fx: &mut Fx, key: &str, value: &str) -> Result<(), tm_core::Error> {
    settings_set::set(&mut fx.core, &fx.cap, key, &[value.to_owned()]).map(|_| ())
}

#[test]
fn a_takeover_under_twice_the_heartbeat_is_refused_whichever_key_is_set() {
    let mut fx = Fx::init();
    set(&mut fx, "lock.heartbeat_seconds", "60").unwrap();
    let changed = fx
        .core
        .project
        .record
        .events_of_type("settings.changed")
        .unwrap()
        .count();
    // Both values inside 11.19's bounds; together they let a live holder
    // be taken over after one late beat.
    let e = set(&mut fx, "lock.takeover_seconds", "30").unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E7002), "{e}");
    let text = e.to_string();
    assert!(
        text.contains("lock.takeover_seconds 30") && text.contains("lock.heartbeat_seconds 60"),
        "both keys and values named: {e}"
    );
    assert_eq!(
        fx.core.settings.lock_options().takeover.as_secs(),
        300,
        "the takeover period stays at its default"
    );
    assert_eq!(
        fx.core
            .project
            .record
            .events_of_type("settings.changed")
            .unwrap()
            .count(),
        changed,
        "nothing recorded for the refused set"
    );
    set(&mut fx, "lock.takeover_seconds", "120").unwrap();
    let e = set(&mut fx, "lock.heartbeat_seconds", "61").unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E7002), "above the bound: {e}");
    set(&mut fx, "lock.heartbeat_seconds", "60").unwrap();
    let e = set(&mut fx, "lock.takeover_seconds", "100").unwrap_err();
    assert!(
        e.to_string().contains("less than twice"),
        "the other way round: {e}"
    );
    settings_set::unset(&mut fx.core, &fx.cap, "lock.heartbeat_seconds").unwrap();
    set(&mut fx, "lock.takeover_seconds", "30").unwrap();
    assert_eq!(fx.core.settings.lock_options().takeover.as_secs(), 30);
}

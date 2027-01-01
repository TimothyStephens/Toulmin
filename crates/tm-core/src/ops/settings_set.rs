//! `settings.set` and `settings.unset` (section 9; 11.19; item 74);
//! `settings.show` is `crate::read::settings::settings_show`.

use serde_json::{Value, json};
use tm_formats::events::{EventType, KnownEvent};
use tm_formats::typed_value::TypedValue;
use tm_owner_cap::OwnerCap;

use crate::ops::{Core, owner};
use crate::settings;
use crate::{Code, Error, Result};

/// The `settings.changed` event for `key` going from the current value to
/// `value` (`None` for an unset). Called under the lock, after the settings
/// are reloaded, so `previous` is the value a set committed while this one
/// waited, not the value this process opened with.
fn changed(core: &Core, key: &str, value: Option<&TypedValue>) -> Result<KnownEvent> {
    let previous = core
        .settings
        .set_by(key)
        .and_then(|_| core.settings.get(key));
    Ok(KnownEvent::new(
        EventType::SettingsChanged,
        &json!({
            "key": key,
            "value": value.map_or(Value::Null, TypedValue::to_json),
            "previous": previous.map_or(Value::Null, |v| v.to_json()),
        }),
    )?)
}

/// 3.1's takeover rule reads the heartbeat: a lock whose bytes have not
/// changed for `lock.takeover_seconds` is taken over, and a holder beats
/// every `lock.heartbeat_seconds`, so a takeover period under twice the
/// heartbeat interval displaces a live holder after one late beat. Both
/// keys are in 11.19's bounds alone; the pair is checked here, against the
/// other key's value at the time, whichever of the two is being set.
///
/// # Errors
/// `E7002` naming both keys and values.
fn check_lock_pair(core: &Core, key: &str, value: &TypedValue) -> Result<()> {
    if key != "lock.heartbeat_seconds" && key != "lock.takeover_seconds" {
        return Ok(());
    }
    let TypedValue::Int(n) = value else {
        return Ok(());
    };
    let Some(n) = i64::try_from(n.clone())
        .ok()
        .and_then(|i| u64::try_from(i).ok())
    else {
        return Ok(());
    };
    let opts = core.settings.lock_options();
    let (mut heartbeat, mut takeover) = (opts.heartbeat.as_secs(), opts.takeover.as_secs());
    if key == "lock.heartbeat_seconds" {
        heartbeat = n;
    } else {
        takeover = n;
    }
    if takeover < heartbeat.saturating_mul(2) {
        return Err(Error::code(
            Code::E7002,
            format!(
                "{key}: lock.takeover_seconds {takeover} is less than twice lock.heartbeat_seconds {heartbeat}; a live holder's heartbeat could be taken over"
            ),
        ));
    }
    Ok(())
}

/// `tm settings set KEY VALUE...` (list-valued keys take repeated values
/// and replace the whole list).
///
/// # Errors
/// `E7001` unknown key; `E7002` bad value, or `lock.takeover_seconds` under
/// twice `lock.heartbeat_seconds` with the other key as set; the lock's and
/// the append's.
pub fn set(core: &mut Core, cap: &OwnerCap, key: &str, values: &[String]) -> Result<TypedValue> {
    let value = settings::parse_value(key, values)?;
    let mut locked = core.lock(cap)?;
    locked.core.reload_settings()?;
    check_lock_pair(locked.core, key, &value)?;
    let ev = changed(locked.core, key, Some(&value))?;
    locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    core.reload_settings()?;
    Ok(value)
}

/// `tm settings unset KEY`: back to the default.
///
/// # Errors
/// `E7001` unknown key; the lock's and the append's.
pub fn unset(core: &mut Core, cap: &OwnerCap, key: &str) -> Result<()> {
    settings::def(key)?;
    let mut locked = core.lock(cap)?;
    locked.core.reload_settings()?;
    let ev = changed(locked.core, key, None)?;
    locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    core.reload_settings()
}

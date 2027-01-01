//! `tm lock status|break` (section 9's `lock.status` and `lock.break`).

use serde_json::{Value, json};
use tm_core::ops::lock;
use tm_owner_cap::OwnerCap;

use super::{Run, done, on_wait, open, owner_done};
use crate::LockCmd;

pub fn run(cap: &OwnerCap, cmd: LockCmd) -> Run {
    let mut core = open()?;
    match cmd {
        LockCmd::Status => {
            let holder = lock::status(&core)?;
            let text = match &holder {
                Some(h) if h.epoch == 0 => {
                    "a lock file is present but names no holder (empty or malformed); a waiter takes it over after the takeover period".to_owned()
                }
                Some(h) => format!(
                    "held by {}:{} since {} (heartbeat {}, epoch {})",
                    h.host, h.pid, h.started, h.heartbeat, h.epoch
                ),
                None => "not held".to_owned(),
            };
            done(holder.map_or(Value::Null, |h| h.to_json()), text)
        }
        LockCmd::Break => {
            let displaced = lock::break_lock(&mut core, cap, on_wait)?;
            let text = match &displaced {
                Some(h) => format!(
                    "lock taken over from {}:{} (epoch {})",
                    h.host, h.pid, h.epoch
                ),
                None => "no lock was held; nothing to break".to_owned(),
            };
            owner_done(
                &core,
                json!({"taken_over": displaced.map(|h| h.to_json())}),
                text,
            )
        }
    }
}

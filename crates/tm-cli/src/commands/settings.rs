//! `tm settings show|set KEY VALUE...|unset KEY` (section 9's
//! `settings.set`, `settings.show`, `settings.unset`; 11.19).

use std::fmt::Write as _;

use serde_json::json;
use tm_core::ops::settings_set;
use tm_core::read::settings::settings_show;
use tm_owner_cap::OwnerCap;

use super::{Run, done, open, owner_done, str_of};
use crate::SettingsCmd;

pub fn run(cap: &OwnerCap, cmd: SettingsCmd) -> Run {
    let mut core = open()?;
    match cmd {
        SettingsCmd::Show => {
            let v = settings_show(&core);
            let mut text = String::new();
            if let Some(rows) = v.as_array() {
                for r in rows {
                    let value = r.get("value").cloned().unwrap_or_default();
                    let default = r.get("default").cloned().unwrap_or_default();
                    let _ = writeln!(
                        text,
                        "{} = {} (default {}; set by {}; gate {})",
                        str_of(r, "key"),
                        value,
                        default,
                        str_of(r, "set_by"),
                        str_of(r, "gate")
                    );
                }
            }
            done(v, text.trim_end().to_owned())
        }
        SettingsCmd::Set { key, values } => {
            let v = settings_set::set(&mut core, cap, &key, &values)?;
            let j = v.to_json();
            owner_done(
                &core,
                json!({"key": key, "value": j}),
                format!("{key} = {j}"),
            )
        }
        SettingsCmd::Unset { key } => {
            settings_set::unset(&mut core, cap, &key)?;
            owner_done(
                &core,
                json!({"key": key, "value": null}),
                format!("{key} unset"),
            )
        }
    }
}

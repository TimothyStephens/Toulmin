//! `tm init --record PATH | --attach PATH` (section 9's `project.init`).

use std::process::Command;

use serde_json::json;
use tm_core::ops::project_init;
use tm_core::{Dirs, Error};
use tm_owner_cap::OwnerCap;

use super::{Run, cwd, on_wait, owner_done};
use crate::InitArgs;

/// The rename probe's child: this binary, as `tm probe-child` (item 74).
pub fn probe_command() -> Result<Command, Error> {
    let exe = std::env::current_exe().map_err(|e| Error::Io {
        path: "tm".into(),
        source: e,
    })?;
    let mut cmd = Command::new(exe);
    cmd.arg("probe-child");
    Ok(cmd)
}

pub fn run(cap: &OwnerCap, args: &InitArgs) -> Run {
    let root = cwd()?;
    let dirs = Dirs::from_env();
    let (core, init) = match (&args.record, &args.attach) {
        (Some(record), None) => {
            let mut probe = probe_command()?;
            project_init::init(cap, &root, record, dirs, Some(&mut probe), on_wait)?
        }
        (None, Some(record)) => project_init::attach(cap, &root, record, dirs)?,
        _ => unreachable!("clap requires exactly one of --record and --attach"),
    };
    let text = match &init.created_event {
        Some(ev) => format!(
            "initialized project {} with its record at {} (project.created {ev})",
            init.project_id,
            init.record.display()
        ),
        None => format!(
            "attached {} to the record at {}",
            core.project.repo_root.display(),
            init.record.display()
        ),
    };
    owner_done(
        &core,
        json!({
            "project_id": init.project_id,
            "record": init.record.to_string_lossy(),
            "repo_root": core.project.repo_root.to_string_lossy(),
            "created_event": init.created_event,
            "rename_probe": init.rename_probe,
        }),
        text,
    )
}

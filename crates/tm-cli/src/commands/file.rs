//! `tm file ...` (section 9's `file.register`, `file.hash`, `file.keep`,
//! `file.removable`, `file.restore`, `file.rename`, `file.panels`; section
//! 10's `files.list`, `files.show`, `files.rows`, `files.lineage`).

use std::fmt::Write as _;
use std::path::Path;

use serde_json::{Value, json};
use tm_core::api::{Compared, EventId, Level, Registration, VersionHandle};
use tm_core::ops::{file_attrs, file_hash, file_panels, file_register};
use tm_core::read::files::{self, ListFilter};
use tm_core::{Code, Error, FormatError};
use tm_owner_cap::OwnerCap;

use super::{Run, confirmed, done, harness_note, open, query};
use crate::{FileCmd, LevelArg};

/// A version handle argument, `E3007` when the text is not one.
pub fn version_arg(text: &str) -> Result<VersionHandle, Error> {
    VersionHandle::parse(text).ok_or_else(|| {
        Error::Format(FormatError::new(
            Code::E3007,
            format!("{text:?} is not a version handle F<n>@v<m>"),
        ))
    })
}

fn version_json(v: &tm_core::ops::file_register::Registered) -> Value {
    match &v.version {
        Some(ver) => json!({
            "version": ver.handle.to_string(),
            "fingerprint": ver.fingerprint.as_str(),
            "size": ver.size,
            "decompressed_fingerprint": ver.decompressed.as_ref().map(|d| d.as_str().to_owned()),
        }),
        None => Value::Null,
    }
}

fn checksum_json(c: Option<&Compared>) -> Value {
    c.map_or(Value::Null, |c| {
        json!({"algorithm": c.algorithm.as_str(), "matched": c.matched, "mismatches": c.mismatches})
    })
}

#[allow(clippy::too_many_lines, reason = "one arm per verb of the object")]
pub fn run(cap: &OwnerCap, cmd: FileCmd) -> Run {
    let mut core = open()?;
    match cmd {
        FileCmd::Register {
            path,
            title,
            description,
            source,
            checksums,
            defer_hash,
        } => {
            let r = file_register::register(
                &mut core,
                cap,
                &file_register::Args {
                    path: &path,
                    registration: Registration {
                        title,
                        description,
                        source,
                    },
                    checksums: checksums.as_deref(),
                    defer_hash,
                },
            )?;
            let mut text = harness_note(&core);
            let _ = write!(text, "{} {} registered", r.identity.file, r.identity.path);
            match &r.version {
                Some(v) => {
                    let _ = write!(
                        text,
                        "; version {} {} ({} bytes)",
                        v.handle, v.fingerprint, v.size
                    );
                }
                None => text.push_str("; hashing deferred (`tm file hash`)"),
            }
            if let Some(c) = &r.checksum {
                let _ = write!(
                    text,
                    "; {} checksums {}",
                    c.algorithm.as_str(),
                    if c.matched { "matched" } else { "mismatched" }
                );
            }
            done(
                json!({
                    "file": r.identity.file.to_string(),
                    "path": r.identity.path,
                    "version": version_json(&r),
                    "checksum": checksum_json(r.checksum.as_ref()),
                    "events": r.events.iter().map(EventId::as_str).collect::<Vec<_>>(),
                }),
                text,
            )
        }
        FileCmd::Hash {
            handle,
            again,
            checksums,
        } => {
            let h = file_hash::hash(&mut core, cap, &handle, again, checksums.as_deref())?;
            let text = match &h.version {
                Some(v) => format!("version {} {} ({} bytes)", v.handle, v.fingerprint, v.size),
                None => {
                    format!("{handle}: the bytes are those of the latest version; no version added")
                }
            };
            done(
                json!({
                    "version": h.version.as_ref().map(|v| json!({
                        "version": v.handle.to_string(),
                        "fingerprint": v.fingerprint.as_str(),
                        "size": v.size,
                    })),
                    "checksum": checksum_json(h.checksum.as_ref()),
                    "events": h.events.iter().map(EventId::as_str).collect::<Vec<_>>(),
                }),
                text,
            )
        }
        FileCmd::Show { handle } | FileCmd::Versions { handle } => {
            query(files::files_show(&mut core, &handle)?)
        }
        FileCmd::List {
            level,
            kind,
            cited,
            retired,
            analysis,
            text,
        } => query(files::files_list(
            &mut core,
            &ListFilter {
                level: level.map(|l| match l {
                    LevelArg::Tracked => Level::Tracked,
                    LevelArg::Registered => Level::Registered,
                }),
                kind,
                cited,
                retired,
                analysis,
                text,
            },
        )?),
        FileCmd::Rows {
            cited,
            start,
            limit,
            columns,
        } => query(files::rows_from_cli(
            &mut core,
            &cited,
            start,
            limit,
            columns.as_deref(),
        )?),
        FileCmd::Lineage { handle, depth } => {
            let v = version_arg(&handle)?;
            query(files::files_lineage(&mut core, &v, depth)?)
        }
        FileCmd::Keep {
            handle,
            fingerprint_only,
        } => {
            let mut kept = file_attrs::keep(&mut core, cap, &handle, fingerprint_only, false)?;
            if let file_attrs::Keep::NeedsConfirmation { size, warn_mib } = &kept {
                let ok = confirmed(&format!(
                    "{handle} is {size} bytes, above keep.warn_mib ({warn_mib} MiB); keep its bytes?"
                ));
                if !ok {
                    return done(
                        json!({"kept": false, "size": size, "warn_mib": warn_mib}),
                        "not confirmed; nothing kept (use --fingerprint-only to keep the fingerprint alone)",
                    );
                }
                kept = file_attrs::keep(&mut core, cap, &handle, fingerprint_only, true)?;
            }
            match kept {
                file_attrs::Keep::Kept {
                    version,
                    compressed_size,
                    event,
                } => done(
                    json!({
                        "kept": true,
                        "version": version.handle.to_string(),
                        "fingerprint_only": fingerprint_only,
                        "compressed_size": compressed_size,
                        "event": event.as_str(),
                    }),
                    if fingerprint_only {
                        format!("{} kept as its fingerprint only", version.handle)
                    } else {
                        format!(
                            "{} kept ({compressed_size} bytes compressed)",
                            version.handle
                        )
                    },
                ),
                file_attrs::Keep::NeedsConfirmation { .. } => {
                    done(json!({"kept": false}), "not kept")
                }
            }
        }
        FileCmd::Removable { handle } => {
            let (id, ev) = file_attrs::removable(&mut core, cap, &handle)?;
            done(
                json!({"file": id.file.to_string(), "path": id.path, "event": ev.as_str()}),
                format!("{} {} marked removable", id.file, id.path),
            )
        }
        FileCmd::Restore { handle } => {
            let (id, ev) = file_attrs::restore(&mut core, cap, &handle)?;
            done(
                json!({"file": id.file.to_string(), "path": id.path, "event": ev.as_str()}),
                format!("{} {} restored", id.file, id.path),
            )
        }
        FileCmd::Rename { from, to } => {
            let (id, ev) = file_attrs::rename(&mut core, cap, &from, Path::new(&to))?;
            done(
                json!({"file": id.file.to_string(), "path": id.path, "event": ev.as_str()}),
                format!("{} renamed to {}", id.file, id.path),
            )
        }
        FileCmd::Panels { handle, names } => {
            let ev = file_panels::set(&mut core, cap, &handle, &names)?;
            done(
                json!({"version": handle, "panels": names, "event": ev.as_str()}),
                format!("panels {} set on {handle}", names.join(", ")),
            )
        }
    }
}

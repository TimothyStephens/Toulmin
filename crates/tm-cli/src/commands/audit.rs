//! `tm audit [--since LAST] [--out DIR]` and `tm audit last` (section 9's
//! `audit`; item 80; section 10's `audit.last`).

use std::fmt::Write as _;

use serde_json::{Value, json};
use tm_core::api::EventId;
use tm_core::audit::{self, Since};
use tm_core::read::audit::audit_last;
use tm_owner_cap::OwnerCap;

use super::{Outcome, Output, Run, open, open_unsynced, query, str_of};
use crate::{AuditArgs, AuditSub};

pub fn run(cap: &OwnerCap, args: &AuditArgs) -> Run {
    if matches!(args.sub, Some(AuditSub::Last)) {
        let mut core = open()?;
        return query(audit_last(&mut core)?);
    }
    // The audit verifies before anything that needs a sound chain runs
    // (section 9's audit row), so the open-time index catch-up is skipped;
    // the lock brings the index to the head on a record that verified.
    let mut core = open_unsynced()?;
    let since = match args.since.as_deref() {
        None => None,
        Some("LAST") => Some(Since::Last),
        Some(text) => {
            if let Some(id) = EventId::parse(text) {
                Some(Since::Event(id))
            } else {
                // Not a value the operation can look up at all: a usage
                // fault (exit 2), not E7201, which is for a well-formed
                // name that is not an audit.completed on the chain.
                eprintln!("tm audit: --since takes LAST or an event ID (sha256:...), not {text:?}");
                std::process::exit(2);
            }
        }
    };
    let report = audit::audit(
        &mut core,
        cap,
        &audit::Args {
            since,
            out: args.out.clone(),
        },
    )?;
    let mut text = String::new();
    match &report.event {
        Some(event) => {
            let _ = writeln!(text, "audit {} ({event})", report.report_hash);
            let _ = writeln!(
                text,
                "files re-hashed {}, mismatches {}; verdicts re-run {}, changed {}; open flags {}",
                report.counts.files_rehashed,
                report.counts.mismatches,
                report.counts.verdicts_rerun,
                report.counts.verdicts_changed,
                report.counts.open_flags
            );
        }
        None => {
            let _ = writeln!(
                text,
                "audit {}: verification found {} finding(s); the re-hash and the re-run did not run, no lock taken, no audit.completed recorded",
                report.report_hash,
                report.findings.len()
            );
        }
    }
    for e in &report.errors {
        let _ = writeln!(text, "{e}");
    }
    for v in report.json["verdicts"].as_array().into_iter().flatten() {
        let _ = writeln!(
            text,
            "verdict changed: {} ({})",
            str_of(v, "ref"),
            str_of(v, "cause")
        );
    }
    for f in report.json["files"].as_array().into_iter().flatten() {
        let _ = writeln!(
            text,
            "file: {} expected {} observed {}",
            str_of(f, "path"),
            str_of(f, "expected"),
            str_of(f, "observed")
        );
    }
    let _ = write!(
        text,
        "report written to {} and {}",
        report.json_path.display(),
        report.html_path.display()
    );
    let exit = if report.findings.is_empty() { 0 } else { 4 };
    Ok(Outcome {
        output: Output {
            json: json!({
                "report_hash": report.report_hash.as_str(),
                "event": report.event.as_ref().map(EventId::as_str),
                "json_path": report.json_path.to_string_lossy(),
                "html_path": report.html_path.to_string_lossy(),
                "integrity": report.findings.iter().map(|f| Value::String(f.kind.name().to_owned())).collect::<Vec<_>>(),
                "errors": report.errors.iter().map(tm_core::FormatError::to_json).collect::<Vec<_>>(),
                "report": report.json,
            }),
            text,
        },
        exit,
    })
}

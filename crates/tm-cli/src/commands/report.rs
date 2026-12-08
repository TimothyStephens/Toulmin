//! `tm report add|list|spans|check` (section 9's `report.add` and
//! `report.check`; section 10's `reports.list` and `reports.spans`).

use std::fmt::Write as _;

use serde_json::{Value, json};
use tm_core::ops::report_add;
use tm_core::ops::report_check::{self, SpanDrift};
use tm_core::read::reports::{reports_list, reports_spans};
use tm_owner_cap::OwnerCap;

use super::{Run, done, open, owner_done, query, str_of};
use crate::ReportCmd;

pub fn run(cap: &OwnerCap, cmd: ReportCmd) -> Run {
    let mut core = open()?;
    match cmd {
        ReportCmd::Add { path } => {
            let r = report_add::add(&mut core, cap, &path)?;
            let text = format!(
                "{} {} {} ({} spans)",
                r.report,
                r.path,
                if r.registered {
                    "registered"
                } else {
                    "was already registered; rescanned"
                },
                r.spans
            );
            owner_done(
                &core,
                json!({"report": r.report.to_string(), "path": r.path, "registered": r.registered, "spans": r.spans}),
                text,
            )
        }
        ReportCmd::List => query(reports_list(&mut core)?),
        ReportCmd::Spans { report } => query(reports_spans(&mut core, &report)?),
        ReportCmd::Check { report } => {
            let drifts = report_check::check(&mut core, report.as_deref())?;
            let json: Vec<Value> = drifts.iter().map(SpanDrift::to_json).collect();
            let mut text = String::new();
            for d in &json {
                let _ = writeln!(
                    text,
                    "{} line {} {}: {}",
                    str_of(d, "report"),
                    d.get("line").and_then(Value::as_u64).unwrap_or(0),
                    str_of(d, "ref"),
                    match d.get("drift") {
                        Some(Value::String(s)) => s.replace('_', " "),
                        _ => "unknown ref".to_owned(),
                    }
                );
            }
            done(Value::Array(json), text.trim_end().to_owned())
        }
    }
}

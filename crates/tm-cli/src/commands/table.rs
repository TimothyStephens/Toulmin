//! `tm table spec|preview|describe` (section 9's `table.spec`; section 10's
//! `files.rows`, `checker.preview_steps`, `checker.describe_steps`).
//!
//! `table spec` hands item 83's flags to the Core's
//! `table_spec::set_from_flags`, which builds the 11.7 draft by item 83's
//! rule (the format from the extension, the delimiter, `header`, the
//! `--missing` distribution) and sets it; the command parses, calls that
//! one function, and renders.

use std::fmt::Write as _;

use serde_json::{Value, json};
use tm_core::ops::{claim_add, table_spec};
use tm_core::read::checker::{describe_steps, preview_steps};
use tm_core::read::files::rows_from_spelling;
use tm_owner_cap::OwnerCap;

use super::{Run, open, owner_done, query, str_of};
use crate::{FormatArg, SpecialArg, TableCmd};

impl FormatArg {
    fn as_str(self) -> &'static str {
        match self {
            FormatArg::Csv => "csv",
            FormatArg::Tsv => "tsv",
            FormatArg::Parquet => "parquet",
        }
    }
}

impl SpecialArg {
    fn as_str(self) -> &'static str {
        match self {
            SpecialArg::Missing => "missing",
            SpecialArg::Value => "value",
        }
    }
}

pub fn run(cap: &OwnerCap, cmd: TableCmd) -> Run {
    // Usage errors exit 2 before the project is opened, so a bad flag is
    // not reported as a missing project (exit 1).
    if let TableCmd::Preview {
        cited,
        start,
        limit,
        steps: None,
        ..
    } = &cmd
    {
        super::range_flags_with_keys("table preview", cited, *start, *limit);
    }
    let mut core = open()?;
    match cmd {
        TableCmd::Spec {
            path,
            key,
            types,
            missing,
            nan,
            inf,
            no_header,
            delimiter,
            format,
        } => {
            let set = table_spec::set_from_flags(
                &mut core,
                cap,
                &table_spec::Flags {
                    path: &path,
                    key: &key,
                    types: &types,
                    missing: &missing,
                    nan: nan.map(SpecialArg::as_str),
                    inf: inf.map(SpecialArg::as_str),
                    no_header,
                    delimiter,
                    format: format.map(FormatArg::as_str),
                },
            )?;
            let spec = set.spec.to_json();
            let mut text = format!(
                "parse spec set on {path}: {} rows parsed, key {}; fingerprint {}",
                set.rows,
                key.join(", "),
                set.spec_fingerprint
            );
            if let Some(cols) = spec.get("columns").and_then(Value::as_array) {
                for c in cols {
                    let _ = write!(text, "\n  {} {}", str_of(c, "name"), str_of(c, "type"));
                    if let Some(s) = c.get("scale").and_then(Value::as_u64) {
                        let _ = write!(text, " scale {s}");
                    }
                }
            }
            owner_done(
                &core,
                json!({
                    "spec": spec,
                    "spec_fingerprint": set.spec_fingerprint.as_str(),
                    "rows": set.rows,
                    "event": set.event.as_str(),
                }),
                text,
            )
        }
        TableCmd::Preview {
            cited,
            start,
            limit,
            columns,
            steps,
        } => {
            if let Some(file) = steps {
                let steps = claim_add::read_json_file(&file)?;
                query(preview_steps(&mut core, &steps, limit)?)
            } else {
                query(rows_from_spelling(
                    &mut core,
                    &cited,
                    start,
                    limit,
                    columns.as_deref(),
                )?)
            }
        }
        TableCmd::Describe { steps } => {
            let steps = claim_add::read_json_file(&steps)?;
            query(describe_steps(&mut core, &steps)?)
        }
    }
}

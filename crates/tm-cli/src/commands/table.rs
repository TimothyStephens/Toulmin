//! `tm table spec|preview|describe` (section 9's `table.spec`; section 10's
//! `files.rows`, `checker.preview_steps`, `checker.describe_steps`).
//!
//! `table spec` turns item 83's flags into the 11.7 draft the Core
//! completes: the format from `--format` or the file's extension, the
//! delimiter from `--delimiter` or the format's usual one, `header` unless
//! `--no-header`, the columns from `--types` in order, each column's
//! `missing` list from the `--missing` arguments that name it or name no
//! column, `nan` and `inf` `missing` unless given, and `encoding` `utf-8`.

use std::fmt::Write as _;

use serde_json::{Value, json};
use tm_core::ops::{claim_add, table_spec};
use tm_core::read::checker::{describe_steps, preview_steps};
use tm_core::read::files::rows_from_cli;
use tm_owner_cap::OwnerCap;

use super::{Run, done, open, query, str_of};
use crate::{FormatArg, SpecialArg, TableCmd};

/// Build the 11.7 draft from the flags. `None` when the format cannot be
/// told from the extension and `--format` was not given (a usage fault).
#[allow(clippy::too_many_arguments, reason = "one per flag of the verb")]
pub fn draft(
    path: &str,
    key: &[String],
    types: &[String],
    missing: &[String],
    nan: Option<SpecialArg>,
    inf: Option<SpecialArg>,
    no_header: bool,
    delimiter: Option<char>,
    format: Option<FormatArg>,
) -> Result<Value, String> {
    let format = if let Some(f) = format {
        f
    } else {
        let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        match ext.as_deref() {
            Some("tsv" | "tab") => FormatArg::Tsv,
            Some("csv") => FormatArg::Csv,
            Some("parquet" | "pq") => FormatArg::Parquet,
            _ => {
                return Err(format!(
                    "cannot tell the format of {path} from its extension; pass --format csv|tsv|parquet"
                ));
            }
        }
    };
    let columns: Vec<(String, String)> = types
        .iter()
        .map(|t| {
            t.rsplit_once(':')
                .map(|(c, ty)| (c.to_owned(), ty.to_owned()))
                .ok_or_else(|| format!("--types takes COL:TYPE entries; {t:?} has no colon"))
        })
        .collect::<Result<_, _>>()?;
    let mut missing_for: Vec<Vec<String>> = vec![Vec::new(); columns.len()];
    for m in missing {
        let per_column = m.split_once(':').and_then(|(col, toks)| {
            columns
                .iter()
                .position(|(c, _)| c == col)
                .map(|i| (i, toks))
        });
        match per_column {
            Some((i, toks)) => missing_for[i].extend(toks.split(',').map(str::to_owned)),
            None => {
                for list in &mut missing_for {
                    list.extend(m.split(',').map(str::to_owned));
                }
            }
        }
    }
    let special = |s: Option<SpecialArg>| match s {
        Some(SpecialArg::Value) => "value",
        _ => "missing",
    };
    let (format_name, delimiter_json, header_json) = match format {
        FormatArg::Parquet => ("parquet", Value::Null, Value::Null),
        FormatArg::Csv => (
            "csv",
            Value::String(delimiter.unwrap_or(',').to_string()),
            Value::Bool(!no_header),
        ),
        FormatArg::Tsv => (
            "tsv",
            Value::String(delimiter.unwrap_or('\t').to_string()),
            Value::Bool(!no_header),
        ),
    };
    Ok(json!({
        "spec": 1,
        "format": format_name,
        "delimiter": delimiter_json,
        "header": header_json,
        "columns": columns.iter().zip(&missing_for).map(|((name, ty), miss)| json!({
            "name": name, "type": ty, "missing": miss,
        })).collect::<Vec<_>>(),
        "key": key,
        "nan": special(nan),
        "inf": special(inf),
        "encoding": "utf-8",
    }))
}

pub fn run(cap: &OwnerCap, cmd: TableCmd) -> Run {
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
            let draft = match draft(
                &path, &key, &types, &missing, nan, inf, no_header, delimiter, format,
            ) {
                Ok(d) => d,
                Err(msg) => {
                    eprintln!("tm table spec: {msg}");
                    std::process::exit(2);
                }
            };
            let set = table_spec::set(&mut core, cap, &path, &draft)?;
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
            done(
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
        } => match steps {
            Some(file) => {
                let steps = claim_add::read_json_file(&file)?;
                query(preview_steps(&mut core, &steps, limit)?)
            }
            None => query(rows_from_cli(
                &mut core,
                &cited,
                start,
                limit,
                columns.as_deref(),
            )?),
        },
        TableCmd::Describe { steps } => {
            let steps = claim_add::read_json_file(&steps)?;
            query(describe_steps(&mut core, &steps)?)
        }
    }
}

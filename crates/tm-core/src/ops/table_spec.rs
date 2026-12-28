//! `table.spec` (section 9; 11.7; item 47; item 74): complete the owner's
//! draft spec against the file, check the key, write the parse cache, and
//! record `file.parse_spec_set`.
//!
//! The file parsed is the latest version's bytes: the file on disk when it
//! still matches that version's fingerprint, else the kept object; when
//! neither is there it is `E3203`, and when a file on disk differs, the
//! message adds the scan that versions it (item 74, P7). A file on disk is
//! hashed again after the parse, as `parse_pinned` does: the spec and the
//! cached table are stored under the version's fingerprint, so bytes
//! rewritten during the parse are refused (`E3203`), not recorded.

use serde_json::{Value, json};
use tm_formats::events::{EventType, KnownEvent};
use tm_formats::id::EventId;
use tm_formats::parse_spec::ParseSpec;
use tm_owner_cap::OwnerCap;

use crate::ops::{Core, file_by_handle_or_path, latest_version, owner, still_pinned, version_file};
use crate::{Code, Error, Result, stat_cache};

/// Item 83's `table spec` flags, as the command parsed them and nothing
/// more: the Core turns them into the 11.7 draft ([`draft`]), since the
/// rule is about 11.7's document and the CLI holds no logic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flags<'a> {
    /// `PATH`: the file, as a handle or a repository path; the extension
    /// of the path tells the format when `format` is `None`
    /// ([`set_from_flags`] resolves a handle to its file's path first).
    pub path: &'a str,
    /// `--key COL[,COL]`.
    pub key: &'a [String],
    /// `--types COL:TYPE,...`, in file order.
    pub types: &'a [String],
    /// Each `--missing [COL:]TOKENS`.
    pub missing: &'a [String],
    /// `--nan missing|value`.
    pub nan: Option<&'a str>,
    /// `--inf missing|value`.
    pub inf: Option<&'a str>,
    /// `--no-header`.
    pub no_header: bool,
    /// `--delimiter C`.
    pub delimiter: Option<char>,
    /// `--format csv|tsv|parquet`.
    pub format: Option<&'a str>,
}

/// The format from `--format`, else from the extension (item 83).
fn draft_format(flags: &Flags<'_>) -> Result<&'static str> {
    match flags.format {
        Some("csv") => return Ok("csv"),
        Some("tsv") => return Ok("tsv"),
        Some("parquet") => return Ok("parquet"),
        Some(other) => {
            return Err(Error::code(
                Code::E3105,
                format!("--format takes csv, tsv, or parquet, not {other:?}"),
            ));
        }
        None => {}
    }
    let ext = flags
        .path
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("tsv" | "tab") => Ok("tsv"),
        Some("csv") => Ok("csv"),
        Some("parquet" | "pq") => Ok("parquet"),
        _ => Err(Error::code(
            Code::E3105,
            format!(
                "cannot tell the format of {} from its extension (.tsv, .tab, .csv, .parquet, .pq); pass --format csv|tsv|parquet",
                flags.path
            ),
        )),
    }
}

/// `--nan` or `--inf`: `missing` unless `value` is given.
fn draft_special(flag: &str, given: Option<&str>) -> Result<&'static str> {
    match given {
        None | Some("missing") => Ok("missing"),
        Some("value") => Ok("value"),
        Some(other) => Err(Error::code(
            Code::E3105,
            format!("{flag} takes missing or value, not {other:?}"),
        )),
    }
}

/// The 11.7 draft from item 83's flags (its rule, stated there): the
/// format is `format`, else the file's extension, case-insensitive, `.tsv`
/// and `.tab` for `tsv`, `.csv` for `csv`, `.parquet` and `.pq` for
/// `parquet`; the delimiter is `delimiter`, else the format's usual one,
/// tab or comma, and `null` for `parquet`, as is `header`; `header` is true
/// unless `no_header`; the columns are `types` in order, each `COL:TYPE`;
/// a `missing` entry whose text before the first `:` names a column lists
/// that column's tokens, any other lists every column's; `nan` and `inf`
/// are `missing` unless given; `encoding` is `utf-8`. A `dec` column's
/// `scale` is left to [`set`], which measures it (item 47).
///
/// # Errors
/// `E3105` invalid parse spec: no format from `format` or the extension
/// (the message names `--format`), a `types` entry without a colon, or a
/// `format`, `nan`, or `inf` word outside its set.
pub fn draft(flags: &Flags<'_>) -> Result<Value> {
    let format = draft_format(flags)?;
    let nan = draft_special("--nan", flags.nan)?;
    let inf = draft_special("--inf", flags.inf)?;
    let columns: Vec<(&str, &str)> = flags
        .types
        .iter()
        .map(|t| {
            t.rsplit_once(':').ok_or_else(|| {
                Error::code(
                    Code::E3105,
                    format!("--types takes COL:TYPE entries; {t:?} has no colon"),
                )
            })
        })
        .collect::<Result<_>>()?;
    let mut missing_for: Vec<Vec<&str>> = vec![Vec::new(); columns.len()];
    for m in flags.missing {
        let per_column = m.split_once(':').and_then(|(col, toks)| {
            columns
                .iter()
                .position(|(c, _)| *c == col)
                .map(|i| (i, toks))
        });
        match per_column {
            Some((i, toks)) => missing_for[i].extend(toks.split(',')),
            None => {
                for list in &mut missing_for {
                    list.extend(m.split(','));
                }
            }
        }
    }
    let (delimiter, header) = match format {
        "parquet" => (Value::Null, Value::Null),
        "csv" => (
            Value::String(flags.delimiter.unwrap_or(',').to_string()),
            Value::Bool(!flags.no_header),
        ),
        _ => (
            Value::String(flags.delimiter.unwrap_or('\t').to_string()),
            Value::Bool(!flags.no_header),
        ),
    };
    Ok(json!({
        "spec": 1,
        "format": format,
        "delimiter": delimiter,
        "header": header,
        "columns": columns.iter().zip(&missing_for).map(|((name, ty), miss)| json!({
            "name": name, "type": ty, "missing": miss,
        })).collect::<Vec<_>>(),
        "key": flags.key,
        "nan": nan,
        "inf": inf,
        "encoding": "utf-8",
    }))
}

/// `tm table spec` from its flags: [`draft`] over the registered file's
/// path, so a handle (`F1`) takes the format from its file's extension as
/// the path does, then [`set`] on `flags.path`; the one Core function the
/// command calls (item 83).
///
/// # Errors
/// `E3007` unknown file; [`draft`]'s `E3105`; [`set`]'s codes.
pub fn set_from_flags(core: &mut Core, cap: &OwnerCap, flags: &Flags<'_>) -> Result<SpecSet> {
    let path = file_by_handle_or_path(core, flags.path)?.identity.path;
    let d = draft(&Flags {
        path: &path,
        ..flags.clone()
    })?;
    set(core, cap, flags.path, &d)
}

/// What `table.spec` did.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecSet {
    /// The completed spec.
    pub spec: ParseSpec,
    /// Its fingerprint.
    pub spec_fingerprint: EventId,
    /// Rows parsed.
    pub rows: u64,
    /// The event ID.
    pub event: EventId,
}

/// The way on when the latest version's bytes are unavailable and a file
/// on disk differs from it: a scan records the disk as a new version.
/// This host's stat cache row holds the fingerprint its snapshot was
/// confirmed against; when that is the latest version's, or there is none,
/// the bytes changed since and `tm status`'s stat test finds it (item 30;
/// `--hash` above `hashing.inline_threshold`); another fingerprint may be
/// these very bytes, recorded before a later version came through another
/// index, which only `--refresh` hashes again.
///
/// # Errors
/// `Error::Index`.
fn version_first(
    core: &mut Core,
    identity: &tm_files::Identity,
    latest: &crate::ops::VersionRow,
) -> Result<&'static str> {
    let mut tx = core.tx()?;
    let cached = stat_cache::get(&mut tx, &identity.path)?.and_then(|e| e.fingerprint);
    tx.rollback()?;
    Ok(if cached.is_none_or(|fp| fp == latest.fingerprint) {
        "run `tm status` to version the file first (`tm status --hash` above `hashing.inline_threshold`)"
    } else {
        "run `tm status --refresh --hash` to version the file first"
    })
}

/// `tm table spec PATH|HANDLE` with the draft spec as JSON (the CLI builds
/// it from `--key`, `--types`, `--missing`, ...).
///
/// # Errors
/// `E3101` duplicate key; `E3102` type parse failure; `E3103` unknown
/// column; `E3104` unsupported encoding; `E3105` invalid parse spec;
/// `E3007` unknown file; `E6001` not registered or no version; `E3203`
/// bytes not available, or the file on disk rewritten during the parse; the
/// lock's and the append's.
pub fn set(
    core: &mut Core,
    cap: &OwnerCap,
    handle_or_path: &str,
    draft: &Value,
) -> Result<SpecSet> {
    let row = file_by_handle_or_path(core, handle_or_path)?;
    let identity = row.identity.clone();
    let latest = {
        let mut tx = core.tx()?;
        let l = latest_version(&mut tx, identity.file)?;
        tx.rollback()?;
        l
    }
    .ok_or_else(|| {
        Error::code(
            Code::E6001,
            format!("{} has no version yet (`tm file hash`)", identity.path),
        )
    })?;
    if identity.level != tm_files::Level::Registered {
        return Err(Error::code(
            Code::E6001,
            format!("{} is not registered", identity.path),
        ));
    }
    let scratch = core.project.parse_cache_dir().join("scratch");
    let path = match version_file(core.env(), &identity, &latest, &scratch) {
        Ok(path) => path,
        Err(Error::Format(mut f))
            if f.code == Code::E3203 && core.project.abs(&identity.path).is_file() =>
        {
            f.message = format!(
                "{}; {}",
                f.message,
                version_first(core, &identity, &latest)?
            );
            return Err(Error::Format(f));
        }
        Err(e) => return Err(e),
    };
    let table = tm_files::parse::complete_spec(&path, draft, &core.engine_settings())?;
    if !path.is_scratch() {
        still_pinned(core.env(), &path, &latest.fingerprint, &identity.path)?;
    }
    let fp = table.spec.fingerprint();
    core.parse_cache()
        .store(&latest.fingerprint, &fp, &table.batch)?;
    let ev = KnownEvent::new(
        EventType::FileParseSpecSet,
        &json!({
            "file": identity.file.to_string(),
            "spec": table.spec.to_json(),
            "spec_fingerprint": fp.as_str(),
        }),
    )?;
    let mut locked = core.lock(cap)?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    Ok(SpecSet {
        spec: table.spec,
        spec_fingerprint: fp,
        rows: table.batch.num_rows() as u64,
        event: committed.own()[0].clone(),
    })
}

#[cfg(test)]
mod draft_tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| (*s).to_owned()).collect()
    }

    /// Item 83's draft rule (review m3): the format from the extension,
    /// case-insensitive, the format's usual delimiter, `header` unless
    /// `--no-header`, and `--missing` split between one column and all.
    #[test]
    fn the_draft_follows_item_83s_rule() {
        let key = strings(&["gene_id"]);
        let types = strings(&["gene_id:str", "padj:dec", "base:dec"]);
        let missing = strings(&["padj:NA,nan", "-"]);
        let d = draft(&Flags {
            path: "data/DE.TSV",
            key: &key,
            types: &types,
            missing: &missing,
            ..Flags::default()
        })
        .unwrap();
        assert_eq!(d["format"], "tsv", "looked for tsv from .TSV; got {d}");
        assert_eq!(d["delimiter"], "\t", "tab is tsv's usual delimiter; {d}");
        assert_eq!(d["header"], true, "looked for header true; got {d}");
        assert_eq!(d["nan"], "missing", "looked for nan missing; got {d}");
        assert_eq!(
            d["columns"][1]["missing"],
            json!(["NA", "nan", "-"]),
            "padj takes its own tokens and the every-column ones; got {d}"
        );
        assert_eq!(
            d["columns"][0]["missing"],
            json!(["-"]),
            "gene_id takes the every-column tokens alone; got {d}"
        );
        let d = draft(&Flags {
            path: "x.pq",
            key: &key,
            types: &types,
            no_header: true,
            ..Flags::default()
        })
        .unwrap();
        assert_eq!(
            (&d["format"], &d["delimiter"], &d["header"]),
            (&json!("parquet"), &Value::Null, &Value::Null),
            "parquet from .pq has no delimiter and no header; got {d}"
        );
        let d = draft(&Flags {
            path: "x.dat",
            key: &key,
            types: &types,
            delimiter: Some(';'),
            format: Some("csv"),
            nan: Some("value"),
            ..Flags::default()
        })
        .unwrap();
        assert_eq!(
            (&d["format"], &d["delimiter"], &d["nan"]),
            (&json!("csv"), &json!(";"), &json!("value")),
            "--format, --delimiter, and --nan as given; got {d}"
        );
    }

    /// The refusals are the Core's `E3105`, invalid parse spec: an
    /// extension that tells no format (the message names `--format`) and a
    /// `--types` entry without a colon.
    #[test]
    fn an_untellable_format_and_a_colonless_type_are_e3105() {
        let key = strings(&["x"]);
        let types = strings(&["x:str"]);
        let e = draft(&Flags {
            path: "figure.pdf",
            key: &key,
            types: &types,
            ..Flags::default()
        })
        .unwrap_err();
        assert_eq!(
            e.catalog_code(),
            Some(Code::E3105),
            "looked for E3105 for .pdf without --format; got {e}"
        );
        assert!(
            e.to_string().contains("--format"),
            "looked for --format in the message; got {e}"
        );
        let bad = strings(&["x"]);
        let e = draft(&Flags {
            path: "x.csv",
            key: &key,
            types: &bad,
            ..Flags::default()
        })
        .unwrap_err();
        assert_eq!(
            e.catalog_code(),
            Some(Code::E3105),
            "looked for E3105 for a --types entry without a colon; got {e}"
        );
    }
}

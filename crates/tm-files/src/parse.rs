//! Table parsing (item 47; 11.6; 11.7): CSV and TSV through `DuckDB`'s
//! `read_csv` with every guess off and every column read as text, Parquet
//! through the `parquet` Arrow reader; each cell then becomes a typed value
//! under the spec and the columns become Arrow arrays of item 47's types.
//! `E3101` for a duplicate key, `E3102` for a cell that does not read as
//! its column's type, `E3103` for a spec column the file lacks or whose
//! header names it twice. A table
//! that does not parse under the spec is told from a read that faulted
//! (item 47): the first is `E3102`, the second propagates as the engine's,
//! the Parquet reader's, or Arrow's error, classified by [`ReadKind`].

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::BufRead as _;
use std::io::Read as _;
use std::path::Path;
use std::sync::Arc;

use arrow::array::{Array, ArrayRef, AsArray, RecordBatch};
use arrow::datatypes::{self as dt, DataType, Field, Schema, TimeUnit};
use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::BigInt;
use parquet::errors::ParquetError;
use serde_json::Value;
use tm_duckdb::EngineSettings;
use tm_formats::parse_spec::{Column, Format, ParseSpec};
use tm_formats::typed_value::{
    Date, DateTime, SpecType, TypedValue, arrow_type, dec_from_f64_shortest, dec_text, from_arrow,
    parse_dec_written, to_arrow,
};

use crate::{Code, Error, Result};

/// A parsed table with the spec it was parsed under.
#[derive(Debug, Clone)]
pub struct Table {
    /// Columns in spec order, item 47's Arrow types.
    pub batch: RecordBatch,
    /// The spec, scales included.
    pub spec: ParseSpec,
}

/// One cell before typing.
#[derive(Debug, Clone, PartialEq)]
enum Cell {
    /// Text from a CSV or TSV field, or a Parquet string column.
    Text(String),
    /// A typed value from a typed Parquet column.
    Value(TypedValue),
}

fn e3102(row: usize, column: &str, why: impl std::fmt::Display) -> Error {
    Error::code(Code::E3102, format!("row {row}, column {column:?}: {why}"))
}

/// The table-level `E3102` (item 47): the bytes at `path` do not read as a
/// table of the spec's format, so no row or column is named.
fn e3102_table(path: &Path, why: impl std::fmt::Display) -> Error {
    Error::code(Code::E3102, format!("{}: {why}", path.display()))
}

// ------------------------------------------------------------ read kinds

/// What a failed read of a table file means (item 47): the bytes do not
/// parse under the spec, which is the parser's `E3102`, or the read could
/// not be completed for a reason outside the bytes (an I/O error, out of
/// memory, an engine internal error, an interrupt), which is never a
/// Format error and propagates. An error whose kind cannot be determined
/// is a fault, so no transient failure writes a permanent label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadKind {
    /// The bytes are not a table of the spec's format.
    DoesNotParse,
    /// The read failed for a reason outside the bytes.
    Fault,
}

/// `DuckDB`'s exception types as its messages name them (`<Type> Error:
/// <text>`, `ExceptionTypeToString` in `common/exception.cpp`), each with
/// its kind. The `duckdb` binding carries a query failure as this message
/// alone (the state code is the generic failure), so the prefix is the
/// only kind the engine exposes. `Invalid Input` is what the CSV reader
/// throws for bytes that are not the table the spec describes, and
/// `Conversion` is a value that does not convert; every other type is
/// outside the bytes or undetermined.
const DUCKDB_EXCEPTION_TYPES: [(&str, ReadKind); 41] = [
    ("Invalid", ReadKind::Fault),
    ("Out of Range", ReadKind::Fault),
    ("Conversion", ReadKind::DoesNotParse),
    ("Unknown Type", ReadKind::Fault),
    ("Decimal", ReadKind::Fault),
    ("Mismatch Type", ReadKind::Fault),
    ("Divide by Zero", ReadKind::Fault),
    ("Object Size", ReadKind::Fault),
    ("Invalid type", ReadKind::Fault),
    ("Serialization", ReadKind::Fault),
    ("TransactionContext", ReadKind::Fault),
    ("Not implemented", ReadKind::Fault),
    ("Expression", ReadKind::Fault),
    ("Catalog", ReadKind::Fault),
    ("Parser", ReadKind::Fault),
    ("Binder", ReadKind::Fault),
    ("Planner", ReadKind::Fault),
    ("Scheduler", ReadKind::Fault),
    ("Executor", ReadKind::Fault),
    ("Constraint", ReadKind::Fault),
    ("Index", ReadKind::Fault),
    ("Stat", ReadKind::Fault),
    ("Connection", ReadKind::Fault),
    ("Syntax", ReadKind::Fault),
    ("Settings", ReadKind::Fault),
    ("Optimizer", ReadKind::Fault),
    ("NullPointer", ReadKind::Fault),
    ("IO", ReadKind::Fault),
    ("INTERRUPT", ReadKind::Fault),
    ("FATAL", ReadKind::Fault),
    ("INTERNAL", ReadKind::Fault),
    ("Invalid Input", ReadKind::DoesNotParse),
    ("Out of Memory", ReadKind::Fault),
    ("Permission", ReadKind::Fault),
    ("Parameter Not Resolved", ReadKind::Fault),
    ("Parameter Not Allowed", ReadKind::Fault),
    ("Dependency", ReadKind::Fault),
    ("Missing Extension", ReadKind::Fault),
    ("HTTP", ReadKind::Fault),
    ("Extension Autoloading", ReadKind::Fault),
    ("Sequence", ReadKind::Fault),
];

/// The kind of a `DuckDB` query failure, from its message's error-type
/// prefix: the longest `<Type> Error: ` prefix the table knows decides
/// (`Invalid Input` before `Invalid`); a message with no known prefix,
/// the bare `Error: ` of `DuckDB`'s unknown type included, is a fault.
#[must_use]
pub fn duckdb_kind(message: &str) -> ReadKind {
    DUCKDB_EXCEPTION_TYPES
        .iter()
        .filter(|(name, _)| message.starts_with(&format!("{name} Error: ")))
        .max_by_key(|(name, _)| name.len())
        .map_or(ReadKind::Fault, |(_, kind)| *kind)
}

/// The kind of a Parquet reader failure, from the `parquet` crate's error
/// variant: a corrupt or absent footer, a truncated file, and a read that
/// needs more bytes than the file holds are the bytes' (`General`, `EOF`,
/// `NeedMoreData`, `NeedMoreDataRange`); `External` wraps an I/O error,
/// `NYI` is the reader's limit, and `IndexOutOfBound` is the caller's, so
/// those are faults; an Arrow error the reader hands over as text is
/// classed by [`parquet_text_kind`].
#[must_use]
pub fn parquet_kind(e: &ParquetError) -> ReadKind {
    match e {
        ParquetError::General(_)
        | ParquetError::EOF(_)
        | ParquetError::NeedMoreData(_)
        | ParquetError::NeedMoreDataRange(_) => ReadKind::DoesNotParse,
        ParquetError::ArrowError(text) => parquet_text_kind(text),
        ParquetError::External(_) | ParquetError::NYI(_) | ParquetError::IndexOutOfBound(..) => {
            ReadKind::Fault
        }
        _ => ReadKind::Fault,
    }
}

/// The display prefixes of the `parquet` crate's error variants, each with
/// its kind (as [`parquet_kind`] gives the variant), for an error that
/// reached us as text: the reader's row-group iterator wraps a Parquet
/// error's display in `ArrowError::ParquetError`, whose own display
/// prefixes it with `Parquet argument error: `.
const PARQUET_DISPLAY_PREFIXES: [(&str, ReadKind); 8] = [
    ("Parquet error: ", ReadKind::DoesNotParse),
    ("EOF: ", ReadKind::DoesNotParse),
    ("NeedMoreData: ", ReadKind::DoesNotParse),
    ("NeedMoreDataRange: ", ReadKind::DoesNotParse),
    ("NYI: ", ReadKind::Fault),
    ("External: ", ReadKind::Fault),
    ("Index ", ReadKind::Fault),
    ("Arrow: ", ReadKind::Fault),
];

/// The `ArrowError::ParquetError` display prefix.
const ARROW_PARQUET_PREFIX: &str = "Parquet argument error: ";

/// The kind of a Parquet reader failure that arrived as text (see
/// [`PARQUET_DISPLAY_PREFIXES`]); any other text, an Arrow I/O or
/// external error among it, is a fault.
#[must_use]
pub fn parquet_text_kind(text: &str) -> ReadKind {
    let inner = text.strip_prefix(ARROW_PARQUET_PREFIX).unwrap_or(text);
    PARQUET_DISPLAY_PREFIXES
        .iter()
        .find(|(prefix, _)| inner.starts_with(prefix))
        .map_or(ReadKind::Fault, |(_, kind)| *kind)
}

// ------------------------------------------------------------ CSV and TSV

/// A SQL string literal in `DuckDB`'s escape form.
fn sql_str(s: &str) -> String {
    let mut out = String::from("E'");
    for c in s.chars() {
        match c {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// Split one header line into RFC 4180 fields. A `"` opens a quoted field
/// only at the field's start; inside an unquoted field it is the
/// character, as `DuckDB` and the reference checker read it.
fn split_fields(line: &str, delim: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' && cur.is_empty() {
            quoted = true;
        } else if c == delim {
            fields.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    fields.push(cur);
    fields
}

/// The most bytes a header line may have: past this a file with no line
/// break (a binary, a one-line file) is refused instead of read whole.
const MAX_HEADER_BYTES: u64 = 1 << 20;

/// The file's header names (the first line split on the delimiter), or the
/// spec's column names in order when the file has no header.
fn header_names(path: &Path, spec: &ParseSpec) -> Result<Vec<String>> {
    if spec.header != Some(true) {
        return Ok(spec.columns.iter().map(|c| c.name.clone()).collect());
    }
    let file = std::fs::File::open(path).map_err(|e| Error::io(path, e))?;
    let mut bytes = Vec::new();
    std::io::BufReader::new(file.take(MAX_HEADER_BYTES + 1))
        .read_until(b'\n', &mut bytes)
        .map_err(|e| Error::io(path, e))?;
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    if bytes.len() as u64 > MAX_HEADER_BYTES {
        return Err(e3102(
            0,
            "header",
            format!("the header line is longer than {MAX_HEADER_BYTES} bytes"),
        ));
    }
    let line = std::str::from_utf8(&bytes)
        .map_err(|_| e3102(0, "header", "the header is not UTF-8"))?
        .trim_end_matches('\r');
    let line = line.strip_prefix('\u{feff}').unwrap_or(line);
    Ok(split_fields(line, spec.delimiter.unwrap_or(','))
        .into_iter()
        .map(|f| tm_formats::sort_order::nfc(&f))
        .collect())
}

/// `path` as `DuckDB` reads it literally: its reader globs every path
/// (`*`, `?` and `[` are patterns even when a file of that name exists, so
/// `a?b.csv` would read `axb.csv` too), and a bracket class is the one
/// escape it has. A path holding a backslash is passed as it is: the
/// reader opens such a path literally, and every escape of it fails
/// (probed against the bundled engine, 2026-12-24).
fn glob_literal(path: &Path) -> String {
    let text = path.to_string_lossy();
    if text.contains('\\') {
        return text.into_owned();
    }
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '*' | '?' | '[' => {
                out.push('[');
                out.push(c);
                out.push(']');
            }
            c => out.push(c),
        }
    }
    out
}

/// The `read_csv` call for `path`: `columns` names the file's fields
/// `c0`, `c1`, … by position, so a header with repeated, case-colliding or
/// empty names (which `DuckDB` would refuse as a binder error) reads, and
/// the caller selects the spec's columns by their header positions;
/// `compression='none'` reads the bytes as the header pass did.
fn read_csv_source(path: &Path, spec: &ParseSpec, width: usize) -> String {
    let columns: Vec<String> = (0..width).map(|i| format!("'c{i}': 'VARCHAR'")).collect();
    format!(
        "read_csv({}, header={}, delim={}, quote='\"', escape='\"', all_varchar=true, auto_detect=false, \
         ignore_errors=false, null_padding=false, allow_quoted_nulls=false, compression='none', \
         columns={{{}}})",
        sql_str(&glob_literal(path)),
        spec.header.unwrap_or(false),
        sql_str(&spec.delimiter.unwrap_or(',').to_string()),
        columns.join(", ")
    )
}

/// Every spec column of a text table as rows of cells.
fn text_cells(path: &Path, spec: &ParseSpec, settings: &EngineSettings) -> Result<Vec<Vec<Cell>>> {
    // Item 47 reads the file's bytes as the table; a compressed file's
    // bytes are not one. See docs/decisions.md, "2026-12-24 reader items".
    if crate::version::is_compressed_name(path) {
        return Err(e3102_table(
            path,
            "a compressed file is not read as a table; register the decompressed file",
        ));
    }
    let names = header_names(path, spec)?;
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    spec.check_header(&refs)?;
    let engine = tm_duckdb::open(settings.clone())?;
    // Each spec column at its position in the header; `check_header` has
    // refused a header that names one twice (11.7).
    let selected: Vec<String> = spec
        .columns
        .iter()
        .map(|c| {
            let at = names.iter().position(|n| *n == c.name).unwrap_or_default();
            format!("c{at}")
        })
        .collect();
    let sql = format!(
        "SELECT {} FROM {}",
        selected.join(", "),
        read_csv_source(path, spec, names.len())
    );
    // A table DuckDB cannot read is E3102; a fault inside the read (an
    // I/O error, out of memory, an interrupt, an internal error) is the
    // engine's error and propagates (item 47).
    let batch = engine.query(&sql).map_err(|e| match e {
        tm_duckdb::Error::Duckdb(d) if duckdb_kind(&d.to_string()) == ReadKind::DoesNotParse => {
            e3102_table(path, format!("cannot read the text table: {d}"))
        }
        other => Error::Engine(other),
    })?;
    let mut columns: Vec<Vec<Option<String>>> = Vec::with_capacity(batch.num_columns());
    for col in batch.columns() {
        let col = arrow::compute::cast(col, &DataType::Utf8)?;
        let strings = col.as_string::<i32>();
        columns.push(
            (0..strings.len())
                .map(|i| strings.is_valid(i).then(|| strings.value(i).to_owned()))
                .collect(),
        );
    }
    // In a one-column file DuckDB reads an empty line as a NULL row (its
    // null string is empty: `StringValueResult::EmptyLine`), where 11.7
    // skips a blank line; with quoted nulls off, a NULL there can only be
    // such a line. An empty field of a wider file stays the empty text.
    let one_column = names.len() == 1;
    let rows = batch.num_rows();
    Ok((0..rows)
        .filter(|&r| !(one_column && columns.first().is_some_and(|c| c[r].is_none())))
        .map(|r| {
            columns
                .iter()
                .map(|c| Cell::Text(c[r].clone().unwrap_or_default()))
                .collect()
        })
        .collect())
}

// ------------------------------------------------------------ Parquet

fn parquet_cell(array: &ArrayRef, row: usize, column: &str, row_no: usize) -> Result<Cell> {
    if array.is_null(row) {
        return Ok(Cell::Value(TypedValue::Missing));
    }
    let float = |x: f64| -> Cell {
        if x.is_nan() {
            Cell::Value(TypedValue::Nan)
        } else if x.is_infinite() {
            Cell::Value(TypedValue::Inf(x > 0.0))
        } else {
            dec_from_f64_shortest(x).map_or(Cell::Value(TypedValue::Missing), |d| {
                Cell::Value(TypedValue::Dec(d))
            })
        }
    };
    let int = |n: i128| Cell::Value(TypedValue::Int(BigInt::from(n)));
    Ok(match array.data_type() {
        DataType::Utf8 => Cell::Text(array.as_string::<i32>().value(row).to_owned()),
        DataType::LargeUtf8 => Cell::Text(array.as_string::<i64>().value(row).to_owned()),
        DataType::Utf8View => Cell::Text(array.as_string_view().value(row).to_owned()),
        DataType::Boolean => Cell::Value(TypedValue::Bool(array.as_boolean().value(row))),
        DataType::Int8 => int(i128::from(array.as_primitive::<dt::Int8Type>().value(row))),
        DataType::Int16 => int(i128::from(array.as_primitive::<dt::Int16Type>().value(row))),
        DataType::Int32 => int(i128::from(array.as_primitive::<dt::Int32Type>().value(row))),
        DataType::Int64 => int(i128::from(array.as_primitive::<dt::Int64Type>().value(row))),
        DataType::UInt8 => int(i128::from(array.as_primitive::<dt::UInt8Type>().value(row))),
        DataType::UInt16 => int(i128::from(
            array.as_primitive::<dt::UInt16Type>().value(row),
        )),
        DataType::UInt32 => int(i128::from(
            array.as_primitive::<dt::UInt32Type>().value(row),
        )),
        DataType::UInt64 => int(i128::from(
            array.as_primitive::<dt::UInt64Type>().value(row),
        )),
        DataType::Float32 => float(f64::from(
            array.as_primitive::<dt::Float32Type>().value(row),
        )),
        DataType::Float64 => float(array.as_primitive::<dt::Float64Type>().value(row)),
        DataType::Decimal128(_, s) => Cell::Value(TypedValue::Dec(BigDecimal::new(
            BigInt::from(array.as_primitive::<dt::Decimal128Type>().value(row)),
            i64::from(*s),
        ))),
        DataType::Date32 => {
            let days = i64::from(array.as_primitive::<dt::Date32Type>().value(row));
            Cell::Value(TypedValue::Date(
                Date::from_days(days).ok_or_else(|| e3102(row_no, column, "date out of range"))?,
            ))
        }
        DataType::Date64 => {
            let ms = array.as_primitive::<dt::Date64Type>().value(row);
            Cell::Value(TypedValue::Date(
                Date::from_days(ms.div_euclid(86_400_000))
                    .ok_or_else(|| e3102(row_no, column, "date out of range"))?,
            ))
        }
        DataType::Timestamp(unit, _) => {
            let raw = match unit {
                TimeUnit::Second => array
                    .as_primitive::<dt::TimestampSecondType>()
                    .value(row)
                    .checked_mul(1_000_000_000),
                TimeUnit::Millisecond => array
                    .as_primitive::<dt::TimestampMillisecondType>()
                    .value(row)
                    .checked_mul(1_000_000),
                TimeUnit::Microsecond => array
                    .as_primitive::<dt::TimestampMicrosecondType>()
                    .value(row)
                    .checked_mul(1_000),
                TimeUnit::Nanosecond => Some(
                    array
                        .as_primitive::<dt::TimestampNanosecondType>()
                        .value(row),
                ),
            };
            let nanos = raw.ok_or_else(|| e3102(row_no, column, "timestamp out of range"))?;
            Cell::Value(TypedValue::DateTime(
                DateTime::from_epoch_nanos(nanos)
                    .ok_or_else(|| e3102(row_no, column, "timestamp out of range"))?,
            ))
        }
        other => {
            return Err(e3102(
                row_no,
                column,
                format!("Parquet column type {other} is not read (item 47)"),
            ));
        }
    })
}

/// Every spec column of a Parquet file as rows of cells.
fn parquet_cells(path: &Path, spec: &ParseSpec) -> Result<Vec<Vec<Cell>>> {
    let file = std::fs::File::open(path).map_err(|e| Error::io(path, e))?;
    // Bytes that are not Parquet are E3102 naming the path; a fault inside
    // the reader keeps its own error, which names the path too (item 47).
    let batch = crate::parse_cache::read_parquet(file, path).map_err(|e| match &e {
        Error::Parquet { source, .. } if parquet_kind(source) == ReadKind::DoesNotParse => {
            e3102_table(path, format!("cannot read the Parquet table: {source}"))
        }
        _ => e,
    })?;
    let schema = batch.schema();
    let owned: Vec<String> = schema.fields().iter().map(|f| f.name().clone()).collect();
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    spec.check_header(&refs)?;
    let arrays: Vec<ArrayRef> = spec
        .columns
        .iter()
        .map(|c| {
            let array = batch.column_by_name(&c.name).ok_or_else(|| {
                Error::at(
                    Code::E3103,
                    "/columns",
                    format!("column {:?} is not in the file", c.name),
                )
            })?;
            // A dictionary-encoded column (pandas' categoricals, Arrow
            // writers' string dictionaries) is its values' type (item 47).
            match array.data_type() {
                DataType::Dictionary(_, values) => Ok(arrow::compute::cast(array, values)?),
                _ => Ok(Arc::clone(array)),
            }
        })
        .collect::<Result<_>>()?;
    let mut rows = Vec::with_capacity(batch.num_rows());
    for r in 0..batch.num_rows() {
        let mut row = Vec::with_capacity(arrays.len());
        for (a, c) in arrays.iter().zip(&spec.columns) {
            row.push(parquet_cell(a, r, &c.name, r + 1)?);
        }
        rows.push(row);
    }
    Ok(rows)
}

fn cells(path: &Path, spec: &ParseSpec, settings: &EngineSettings) -> Result<Vec<Vec<Cell>>> {
    match spec.format {
        Format::Csv | Format::Tsv => text_cells(path, spec, settings),
        Format::Parquet => parquet_cells(path, spec),
    }
}

// ------------------------------------------------------------ typing

fn special_token(token: &str) -> Option<TypedValue> {
    match token.to_ascii_lowercase().as_str() {
        "nan" => Some(TypedValue::Nan),
        "inf" | "+inf" | "infinity" | "+infinity" => Some(TypedValue::Inf(true)),
        "-inf" | "-infinity" => Some(TypedValue::Inf(false)),
        _ => None,
    }
}

/// The digits a `DECIMAL(38, s)` column holds (11.6), the bound on an
/// exponent cell's positional form.
const DEC_DIGITS: u32 = 38;

/// Fraction digits of a decimal text (`0` without a point).
fn fraction_len(text: &str) -> usize {
    text.split_once('.').map_or(0, |(_, f)| f.len())
}

/// A NaN or an infinity as the spec's `nan` or `inf` says: missing, or the
/// value itself.
fn special_as(sp: TypedValue, spec: &ParseSpec) -> TypedValue {
    let policy = if matches!(sp, TypedValue::Nan) {
        spec.nan
    } else {
        spec.inf
    };
    match policy {
        tm_formats::parse_spec::SpecialAs::Missing => TypedValue::Missing,
        tm_formats::parse_spec::SpecialAs::Value => sp,
    }
}

fn type_cell(cell: &Cell, column: &Column, spec: &ParseSpec, row: usize) -> Result<TypedValue> {
    let t = column.ty;
    let text = match cell {
        Cell::Value(TypedValue::Missing) => return Ok(TypedValue::Missing),
        // A typed Parquet cell: accept it when it fits the column's type.
        Cell::Value(v) => {
            return match (t, v) {
                (SpecType::Int, TypedValue::Int(_))
                | (SpecType::Str, TypedValue::Str(_))
                | (SpecType::Bool, TypedValue::Bool(_))
                | (SpecType::Date, TypedValue::Date(_))
                | (SpecType::DateTime, TypedValue::DateTime(_))
                | (SpecType::Dec | SpecType::Float64, TypedValue::Dec(_)) => Ok(v.clone()),
                (SpecType::Dec | SpecType::Float64, TypedValue::Int(n)) => {
                    Ok(TypedValue::Dec(BigDecimal::from(n.clone())))
                }
                // Writers store integer columns as DECIMAL(p, 0), as this
                // crate's own cache does: an integral decimal is an int.
                (SpecType::Int, TypedValue::Dec(d)) if d.is_integer() => Ok(TypedValue::Int(
                    d.with_scale(0).into_bigint_and_exponent().0,
                )),
                // Item 47: a typed cell is checked as its text is, so a
                // NaN or an infinity follows the spec's `nan` or `inf`.
                (SpecType::Float64, TypedValue::Nan | TypedValue::Inf(_)) => {
                    Ok(special_as(v.clone(), spec))
                }
                _ => Err(e3102(
                    row,
                    &column.name,
                    format!("a {} value in a {} column", v.tag().as_str(), t.as_str()),
                )),
            };
        }
        Cell::Text(s) => s.as_str(),
    };
    if column.missing.iter().any(|m| m == text) {
        return Ok(TypedValue::Missing);
    }
    // In a str column every token is text, `nan` included (11.7; ruling 46).
    if let Some(sp) = special_token(text).filter(|_| t != SpecType::Str) {
        if t != SpecType::Float64 {
            return Err(e3102(
                row,
                &column.name,
                format!(
                    "{text:?} in a {} column; declare float64 or list it under missing",
                    t.as_str()
                ),
            ));
        }
        return Ok(special_as(sp, spec));
    }
    if t == SpecType::Float64 {
        // Read as written, no trimming (11.7, ruling D11 of 2026-11-20).
        let x: f64 = text
            .parse()
            .map_err(|_| e3102(row, &column.name, format!("{text:?} is not a float64")))?;
        if !x.is_finite() {
            return Err(e3102(row, &column.name, format!("{text:?} is not finite")));
        }
        return dec_from_f64_shortest(x)
            .map(TypedValue::Dec)
            .ok_or_else(|| e3102(row, &column.name, format!("{text:?} is not a float64")));
    }
    if t == SpecType::Dec {
        // A dec cell may carry an exponent; it is converted to positional
        // form before the column-scale rule (11.6, 11.7; ruling 32).
        return parse_dec_written(text, DEC_DIGITS)
            .map(TypedValue::Dec)
            .ok_or_else(|| e3102(row, &column.name, format!("{text:?} is not dec")));
    }
    TypedValue::from_text(text, t)
        .ok_or_else(|| e3102(row, &column.name, format!("{text:?} is not {}", t.as_str())))
}

/// Type every cell. Takes the cells by value so each row's text is freed
/// as soon as it is typed, and the two copies of the table do not
/// coexist whole.
fn typed_table(rows: Vec<Vec<Cell>>, spec: &ParseSpec) -> Result<Vec<Vec<TypedValue>>> {
    let mut out = Vec::with_capacity(rows.len());
    for (i, row) in rows.into_iter().enumerate() {
        let mut typed = Vec::with_capacity(row.len());
        for (cell, column) in row.iter().zip(&spec.columns) {
            let mut v = type_cell(cell, column, spec, i + 1)?;
            if let (SpecType::Dec, TypedValue::Dec(d), Some(scale)) = (column.ty, &v, column.scale)
            {
                // E3102 only when writing the value at the column's scale
                // would change it; extra trailing zeros fit (11.7, ruling 39).
                let at_scale = d.with_scale(i64::from(scale));
                if at_scale != *d {
                    return Err(e3102(
                        i + 1,
                        &column.name,
                        format!(
                            "{} does not fit the spec's scale {scale} without changing its value",
                            dec_text(d)
                        ),
                    ));
                }
                v = TypedValue::Dec(at_scale);
            }
            if matches!(column.ty, SpecType::Int | SpecType::Dec) && wider_than_decimal128(&v) {
                return Err(e3102(
                    i + 1,
                    &column.name,
                    "the value is wider than 38 digits at the column's scale",
                ));
            }
            typed.push(v);
        }
        out.push(typed);
    }
    Ok(out)
}

/// Whether an `int`, or a `dec` already at its column's scale, has more
/// than 38 digits, so it is no `Decimal128(38, s)` (item 47). Checked per
/// cell, so the refusal names the row and column (11.7).
fn wider_than_decimal128(v: &TypedValue) -> bool {
    let n = match v {
        TypedValue::Int(n) => n.clone(),
        TypedValue::Dec(d) => d.as_bigint_and_exponent().0,
        _ => return false,
    };
    // 10^38 needs 127 bits, so anything shorter fits without the text.
    n.bits() >= 127 && n.magnitude().to_string().len() > 38
}

/// The positions of the key columns in spec order.
#[must_use]
pub fn key_indexes(spec: &ParseSpec) -> Vec<usize> {
    spec.key
        .iter()
        .filter_map(|k| spec.columns.iter().position(|c| &c.name == k))
        .collect()
}

/// A row's key tuple as canonical JSON (the `claim_keys.key_tuple` form).
#[must_use]
pub fn key_tuple_json(row: &[TypedValue], key_indexes: &[usize]) -> String {
    let list: Vec<Value> = key_indexes.iter().map(|i| row[*i].to_json()).collect();
    tm_formats::canonical::canonical(&Value::Array(list)).unwrap_or_default()
}

fn check_keys(rows: &[Vec<TypedValue>], spec: &ParseSpec) -> Result<Vec<Vec<TypedValue>>> {
    let idx = key_indexes(spec);
    let mut seen: HashMap<String, usize> = HashMap::with_capacity(rows.len());
    let mut keys = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let key: Vec<TypedValue> = idx.iter().map(|k| row[*k].clone()).collect();
        if key.iter().any(|v| {
            matches!(
                v,
                TypedValue::Missing | TypedValue::Nan | TypedValue::Inf(_)
            )
        }) {
            return Err(e3102(i + 1, &spec.key.join(","), "a key value is missing"));
        }
        let json = key_tuple_json(row, &idx);
        if let Some(first) = seen.insert(json.clone(), i + 1) {
            return Err(Error::code(
                Code::E3101,
                format!("duplicate key {json} at rows {first} and {}", i + 1),
            ));
        }
        keys.push(key);
    }
    Ok(keys)
}

/// The Arrow schema a parsed table has under `spec` (item 47): one
/// nullable field per spec column, in spec order, of item 47's type.
#[must_use]
pub fn spec_schema(spec: &ParseSpec) -> Schema {
    Schema::new(
        spec.columns
            .iter()
            .map(|c| Field::new(c.name.clone(), arrow_type(c.ty, c.scale.unwrap_or(0)), true))
            .collect::<Vec<_>>(),
    )
}

/// Whether `batch` is a table parsed under `spec`: the same column names
/// in spec order and item 47's Arrow types (item 48's trust model: a parse
/// cache batch is checked against the spec at every load, and one that
/// does not match is a miss). Field metadata is not compared.
#[must_use]
pub fn matches_spec(batch: &RecordBatch, spec: &ParseSpec) -> bool {
    let expected = spec_schema(spec);
    let got = batch.schema();
    got.fields().len() == expected.fields().len()
        && got
            .fields()
            .iter()
            .zip(expected.fields().iter())
            .all(|(g, e)| {
                g.name() == e.name()
                    && g.data_type() == e.data_type()
                    && g.is_nullable() == e.is_nullable()
            })
}

/// The typed rows as item 47's Arrow columns. The values are moved, not
/// copied, into one vector per column, and each column's vector is freed
/// once its Arrow array is built.
fn batch_of(rows: Vec<Vec<TypedValue>>, spec: &ParseSpec) -> Result<RecordBatch> {
    let mut columns: Vec<Vec<TypedValue>> = spec
        .columns
        .iter()
        .map(|_| Vec::with_capacity(rows.len()))
        .collect();
    for row in rows {
        for (column, v) in columns.iter_mut().zip(row) {
            column.push(v);
        }
    }
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(spec.columns.len());
    for (values, c) in columns.into_iter().zip(&spec.columns) {
        arrays.push(to_arrow(&values, c.ty, c.scale.unwrap_or(0))?);
    }
    Ok(RecordBatch::try_new(Arc::new(spec_schema(spec)), arrays)?)
}

/// Parse `path` under `spec`: the table as item 47's Arrow types, columns
/// in spec order, after the key uniqueness check.
///
/// # Errors
/// `E3101` for a duplicate key (naming the tuple and both rows); `E3102`
/// for a cell that does not read as its column's type (naming row and
/// column), for a text table `DuckDB` cannot read, and for bytes that are
/// not Parquet (naming the path); `E3103` for a spec column the file
/// lacks or whose header names it twice. A read that faulted (item 47,
/// [`ReadKind::Fault`]) propagates as `Error::Engine`, `Error::Parquet`
/// (naming the path), `Error::Arrow`, or `Error::Io`.
pub fn parse(path: &Path, spec: &ParseSpec, settings: &EngineSettings) -> Result<RecordBatch> {
    let raw = cells(path, spec, settings)?;
    let rows = typed_table(raw, spec)?;
    check_keys(&rows, spec)?;
    batch_of(rows, spec)
}

/// Complete an owner's draft spec for `path` (`tm table spec`, item 47):
/// every `dec` column gets `scale`, the larger of the draft's (when it
/// gives one) and the largest fraction length seen over the column; the
/// result is validated and the file is parsed once to check the header,
/// the types, and the key.
///
/// # Errors
/// `E3105` and the other 11.7 codes for the draft; [`parse`]'s codes for
/// the file.
pub fn complete_spec(path: &Path, draft: &Value, settings: &EngineSettings) -> Result<Table> {
    // A provisional spec with scale 0 wherever a dec column lacks one, so
    // the draft validates and the cells can be read. A scale the draft
    // states stays, so a malformed one is the draft's fault (E3105).
    let mut provisional = draft.clone();
    let dec_columns: Vec<usize> = provisional
        .get("columns")
        .and_then(Value::as_array)
        .map(|cols| {
            cols.iter()
                .enumerate()
                .filter(|(_, c)| c.get("type").and_then(Value::as_str) == Some("dec"))
                .map(|(i, _)| i)
                .collect()
        })
        .unwrap_or_default();
    for &i in &dec_columns {
        if let Some(c) = provisional["columns"][i].as_object_mut() {
            c.entry("scale").or_insert_with(|| Value::from(0));
        }
    }
    let spec0 = ParseSpec::from_json(&provisional)?;
    let raw = cells(path, &spec0, settings)?;
    // The largest fraction length per dec column.
    let mut completed = draft.clone();
    for &i in &dec_columns {
        let column = &spec0.columns[i];
        let reserved = draft["columns"][i]["scale"]
            .as_u64()
            .and_then(|s| usize::try_from(s).ok())
            .unwrap_or(0);
        let mut scale = reserved;
        for (r, row) in raw.iter().enumerate() {
            let text = match &row[i] {
                Cell::Text(s) => {
                    if column.missing.iter().any(|m| m == s) {
                        continue;
                    }
                    s.clone()
                }
                Cell::Value(TypedValue::Dec(d)) => dec_text(d),
                Cell::Value(TypedValue::Int(n)) => n.to_string(),
                Cell::Value(TypedValue::Missing) => continue,
                Cell::Value(v) => {
                    return Err(e3102(
                        r + 1,
                        &column.name,
                        format!("a {:?} value in a dec column", v.tag()),
                    ));
                }
            };
            // The scale of the positional form, an exponent converted first
            // (11.7; ruling 32).
            let Some(d) = parse_dec_written(&text, DEC_DIGITS) else {
                return Err(e3102(r + 1, &column.name, format!("{text:?} is not dec")));
            };
            scale = scale.max(fraction_len(&dec_text(&d)));
        }
        if scale > 38 {
            return Err(e3102(0, &column.name, "a scale above 38"));
        }
        if let Some(c) = completed["columns"][i].as_object_mut() {
            c.insert("scale".into(), Value::from(scale));
        }
    }
    let spec = ParseSpec::from_json(&completed)?;
    let rows = typed_table(raw, &spec)?;
    check_keys(&rows, &spec)?;
    let batch = batch_of(rows, &spec)?;
    Ok(Table { batch, spec })
}

/// The rows of a parsed batch as typed values, columns in spec order.
///
/// # Errors
/// `E3102` if the batch is not of the spec's item 47 types.
pub fn typed_rows(batch: &RecordBatch, spec: &ParseSpec) -> Result<Vec<Vec<TypedValue>>> {
    if batch.num_rows() == 0 {
        return Ok(Vec::new());
    }
    // Each column is looked up by name once, not once per cell.
    let arrays = spec
        .columns
        .iter()
        .map(|c| {
            batch.column_by_name(&c.name).ok_or_else(|| {
                Error::code(
                    Code::E3102,
                    format!("column {:?} is not in the batch", c.name),
                )
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut rows = Vec::with_capacity(batch.num_rows());
    for r in 0..batch.num_rows() {
        let mut row = Vec::with_capacity(spec.columns.len());
        for (c, array) in spec.columns.iter().zip(&arrays) {
            row.push(from_arrow(array.as_ref(), r, c.ty)?);
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The key tuples of a parsed batch, one per row in row order.
///
/// # Errors
/// As [`typed_rows`].
pub fn key_tuples(batch: &RecordBatch, spec: &ParseSpec) -> Result<Vec<Vec<TypedValue>>> {
    let idx = key_indexes(spec);
    Ok(typed_rows(batch, spec)?
        .into_iter()
        .map(|row| idx.iter().map(|i| row[*i].clone()).collect())
        .collect())
}

/// A one-line summary of a batch for messages and tests: `rows x columns`.
#[must_use]
pub fn shape(batch: &RecordBatch) -> String {
    let mut s = String::new();
    let _ = write!(s, "{} x {}", batch.num_rows(), batch.num_columns());
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_fields_and_sql_literals() {
        assert_eq!(split_fields("a,b,c", ','), ["a", "b", "c"]);
        assert_eq!(
            split_fields("\"x,y\",\"q\"\"r\",", ','),
            ["x,y", "q\"r", ""]
        );
        assert_eq!(split_fields("a\tb", '\t'), ["a", "b"]);
        assert_eq!(
            split_fields("id\ta\"b\tc", '\t'),
            ["id", "a\"b", "c"],
            "a quote inside a field is the character"
        );
        assert_eq!(sql_str("it's\t"), "E'it\\'s\\t'");
        assert_eq!(fraction_len("1.250"), 3);
        assert_eq!(fraction_len("12"), 0);
        assert_eq!(special_token("NaN"), Some(TypedValue::Nan));
        assert_eq!(special_token("-Inf"), Some(TypedValue::Inf(false)));
        assert_eq!(special_token("info"), None);
    }

    /// Every `DuckDB` exception type the table knows, with the `<Type>
    /// Error: ` form the engine's messages take: the two that describe the
    /// bytes are parse failures, every other is a fault, the longest prefix
    /// wins (`Invalid Input` over `Invalid`), and a message with no known
    /// prefix, the bare `Error: ` of the unknown type and the binding's own
    /// state-code text among them, is a fault.
    #[test]
    fn duckdb_kind_over_every_prefix() {
        for (name, kind) in DUCKDB_EXCEPTION_TYPES {
            let message = format!("{name} Error: something happened");
            assert_eq!(duckdb_kind(&message), kind, "{message}");
            let expected = matches!(name, "Invalid Input" | "Conversion");
            assert_eq!(kind == ReadKind::DoesNotParse, expected, "{name}");
        }
        assert_eq!(
            duckdb_kind("Invalid Input Error: CSV Error on Line: 3"),
            ReadKind::DoesNotParse
        );
        assert_eq!(
            duckdb_kind("Invalid Error: x"),
            ReadKind::Fault,
            "the shorter type stands on its own"
        );
        for faulty in [
            "IO Error: Could not read from file",
            "Out of Memory Error: failed to allocate",
            "INTERRUPT Error: Interrupted!",
            "INTERNAL Error: assertion",
            "FATAL Error: database invalidated",
            "Error: no type",
            "Error code 1: Unknown error",
            "Invalid Input: no Error word",
            "invalid input error: lower case",
            "",
        ] {
            assert_eq!(duckdb_kind(faulty), ReadKind::Fault, "{faulty:?}");
        }
    }

    /// The `parquet` crate's variants, each constructed: the footer and
    /// truncation errors are the bytes', `External` (an I/O error), `NYI`,
    /// and the caller's index are faults, and the Arrow-wrapped text is
    /// classed by its prefix.
    #[test]
    fn parquet_kind_over_every_variant_and_display_prefix() {
        assert_eq!(
            parquet_kind(&ParquetError::General(
                "Invalid Parquet file. Corrupt footer".into()
            )),
            ReadKind::DoesNotParse
        );
        assert_eq!(
            parquet_kind(&ParquetError::EOF(
                "file size of 4 is less than footer".into()
            )),
            ReadKind::DoesNotParse
        );
        assert_eq!(
            parquet_kind(&ParquetError::NeedMoreData(8)),
            ReadKind::DoesNotParse
        );
        assert_eq!(
            parquet_kind(&ParquetError::NeedMoreDataRange(0..8)),
            ReadKind::DoesNotParse
        );
        let io = std::io::Error::other("disk gone");
        assert_eq!(
            parquet_kind(&ParquetError::from(io)),
            ReadKind::Fault,
            "an I/O error inside the reader is External"
        );
        assert_eq!(
            parquet_kind(&ParquetError::NYI("encoding".into())),
            ReadKind::Fault
        );
        assert_eq!(
            parquet_kind(&ParquetError::IndexOutOfBound(3, 2)),
            ReadKind::Fault
        );
        for (prefix, kind) in PARQUET_DISPLAY_PREFIXES {
            let bare = format!("{prefix}detail");
            assert_eq!(parquet_text_kind(&bare), kind, "{bare}");
            let wrapped = format!("{ARROW_PARQUET_PREFIX}{prefix}detail");
            assert_eq!(parquet_text_kind(&wrapped), kind, "{wrapped}");
            assert_eq!(
                parquet_kind(&ParquetError::ArrowError(wrapped.clone())),
                kind,
                "{wrapped}"
            );
        }
        for faulty in [
            "Io error: read failed",
            "External error: boom",
            "Schema error: mismatch",
            "Parquet argument error: Io error: read failed",
            "",
        ] {
            assert_eq!(parquet_text_kind(faulty), ReadKind::Fault, "{faulty:?}");
            assert_eq!(
                parquet_kind(&ParquetError::ArrowError(faulty.into())),
                ReadKind::Fault,
                "{faulty:?}"
            );
        }
        // The display of each variant is the prefix the text table names,
        // so an error the iterator turned into text is classed as its
        // variant would be.
        for (e, kind) in [
            (ParquetError::General("x".into()), ReadKind::DoesNotParse),
            (ParquetError::EOF("x".into()), ReadKind::DoesNotParse),
            (ParquetError::NeedMoreData(1), ReadKind::DoesNotParse),
            (
                ParquetError::NeedMoreDataRange(0..1),
                ReadKind::DoesNotParse,
            ),
            (ParquetError::NYI("x".into()), ReadKind::Fault),
            (
                ParquetError::External(Box::new(std::io::Error::other("x"))),
                ReadKind::Fault,
            ),
            (ParquetError::IndexOutOfBound(1, 0), ReadKind::Fault),
            (ParquetError::ArrowError("x".into()), ReadKind::Fault),
        ] {
            let text = format!("{ARROW_PARQUET_PREFIX}{e}");
            assert_eq!(parquet_text_kind(&text), kind, "{text}");
            assert_eq!(parquet_kind(&e), kind, "{e}");
        }
    }
}

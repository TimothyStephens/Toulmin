"""Parse specs (checker.md 11.7) and text tables read under them.

A `Table` has `columns` (list of (name, type) with type one of the 11.6
column types; a `float64` column is `dec`), `key` (list of column names),
and `rows` (list of dict name -> Value). Rows are in key order (11.18.2
Initial order) once `in_key_order` has run.
"""

import csv
import io
import math
import re
from decimal import Decimal

from errors import CheckError
from typed_values import (
    DEC_RE,
    INT_RE,
    MISSING,
    Value,
    dec_from_double_shortest,
    nfc,
    quantize_exact,
    to_positional,
    valid_date,
    valid_datetime,
)

SPEC_TYPES = ("int", "dec", "str", "bool", "date", "datetime", "float64")
# In 11.7's order, which is the order an absent member is reported in; a
# set here would report a different one from run to run (string hashing is
# randomized per process).
SPEC_KEYS = ("spec", "format", "delimiter", "header", "columns", "key", "nan", "inf", "encoding")
COLUMN_KEYS = ("name", "type", "missing", "scale")
CELL_DEC_RE = re.compile(DEC_RE.pattern + r"([eE][+-]?[0-9]+)?")
FLOAT_RE = re.compile(r"[+-]?([0-9]+(\.[0-9]*)?|\.[0-9]+)([eE][+-]?[0-9]+)?")
NAN_TOKENS = {"nan"}
INF_TOKENS = {"inf": "+", "+inf": "+", "-inf": "-", "infinity": "+", "+infinity": "+", "-infinity": "-"}


class Table:
    def __init__(self, columns, key, rows):
        self.columns = columns  # list of (name, type)
        self.key = key
        self.rows = rows

    @property
    def names(self):
        return [n for n, _ in self.columns]

    @property
    def schema(self):
        return dict(self.columns)

    def key_tuple(self, row):
        return [row[k] for k in self.key]


# --- parse spec -------------------------------------------------------------


def _schema_error(code, field, msg):
    return CheckError(code, msg, field)


def _utf16(name):
    """Sort key: canonical JSON's member order, by UTF-16 code units (11.1),
    the order tm-formats reports the first unknown member in."""
    return name.encode("utf-16-be")


def check_spec(spec):
    """Validate a parse spec's shape (11.7): E3105 for a schema violation,
    E3103 for a key naming no column, E3104 for an encoding other than
    utf-8. Returns the spec.

    11.7's order: every member present (the first absent one in listing
    order), no member unknown (the first in canonical order), then each
    value in listing order; each column the same way with its members in
    the order name, type, missing, scale; then key (its form, then each
    name against the columns), then nan, inf, encoding. The first fault
    met is the one reported."""
    if not isinstance(spec, dict):
        raise _schema_error("E3105", "", "parse spec is not an object")
    for k in SPEC_KEYS:
        if k not in spec:
            raise _schema_error("E3105", "/" + k, f"{k} is required")
    extra = [k for k in spec if k not in SPEC_KEYS]
    if extra:
        raise _schema_error("E3105", "/" + min(extra, key=_utf16), "unknown member")
    # `True == 1` in Python, so the type is checked first.
    if not isinstance(spec["spec"], int) or isinstance(spec["spec"], bool) or spec["spec"] != 1:
        raise _schema_error("E3105", "/spec", "unknown spec version")
    fmt = spec["format"]
    if fmt not in ("csv", "tsv", "parquet"):
        raise _schema_error("E3105", "/format", "format is csv, tsv, or parquet")
    if fmt == "parquet":
        if spec["delimiter"] is not None:
            raise _schema_error("E3105", "/delimiter", "parquet takes a null delimiter")
        if spec["header"] is not None:
            raise _schema_error("E3105", "/header", "parquet takes a null header")
    else:
        if not isinstance(spec["delimiter"], str) or len(spec["delimiter"]) != 1:
            raise _schema_error("E3105", "/delimiter", "delimiter is a one-character string")
        if not isinstance(spec["header"], bool):
            raise _schema_error("E3105", "/header", "header is a boolean")
    cols = spec["columns"]
    if not isinstance(cols, list) or not cols:
        raise _schema_error("E3105", "/columns", "columns is a non-empty list")
    names = []
    for i, c in enumerate(cols):
        _check_column(c, f"/columns/{i}", names)
        names.append(c["name"])
    key = spec["key"]
    if not isinstance(key, list) or not key:
        raise _schema_error("E3105", "/key", "key is a non-empty list")
    for i, k in enumerate(key):
        if not isinstance(k, str) or k in key[:i]:
            raise _schema_error("E3105", f"/key/{i}", "key names are distinct strings")
    for i, k in enumerate(key):
        if k not in names:
            raise _schema_error("E3103", f"/key/{i}", f"key column {k!r} is not a column")
    for k in ("nan", "inf"):
        if spec[k] not in ("missing", "value"):
            raise _schema_error("E3105", "/" + k, f"{k} is missing or value")
    if spec["encoding"] != "utf-8":
        raise _schema_error("E3104", "/encoding", "only utf-8 is accepted")
    return spec


def _check_column(c, f, earlier_names):
    """One column object at pointer `f`, checked the way the spec is:
    members present, none unknown, then each value in order."""
    if not isinstance(c, dict):
        raise _schema_error("E3105", f, "column is an object")
    for k in ("name", "type", "missing"):
        if k not in c:
            raise _schema_error("E3105", f"{f}/{k}", f"{k} is required")
    if c["type"] == "dec" and "scale" not in c:
        raise _schema_error("E3105", f"{f}/scale", "a dec column carries scale")
    extra = [k for k in c if k not in COLUMN_KEYS]
    if extra:
        raise _schema_error("E3105", f"{f}/{min(extra, key=_utf16)}", "unknown member")
    if not isinstance(c["name"], str) or not c["name"]:
        raise _schema_error("E3105", f"{f}/name", "name is a non-empty string")
    if c["name"] in earlier_names:
        raise _schema_error("E3105", f"{f}/name", "column names are distinct")
    if c["type"] not in SPEC_TYPES:
        raise _schema_error("E3105", f"{f}/type", "unknown column type")
    if not isinstance(c["missing"], list) or not all(isinstance(m, str) for m in c["missing"]):
        raise _schema_error("E3105", f"{f}/missing", "missing is a list of strings")
    if c["type"] == "dec":
        s = c["scale"]
        if not isinstance(s, int) or isinstance(s, bool) or s < 0 or s > 38:
            raise _schema_error("E3105", f"{f}/scale", "scale is an integer from 0 to 38")
    elif "scale" in c:
        raise _schema_error("E3105", f"{f}/scale", "only a dec column carries scale")


def spec_columns(spec):
    """(name, type) per column with float64 read as dec (11.18.2 Types)."""
    return [(c["name"], "dec" if c["type"] == "float64" else c["type"]) for c in spec["columns"]]


# --- cells ------------------------------------------------------------------


def parse_cell(text, column, spec, where):
    """One cell under its column's spec. `where` names the row and column
    for the E3102 message; a data cell has `field` null (11.7)."""
    if text in column["missing"]:
        return MISSING
    t = column["type"]

    def fail(msg):
        return CheckError("E3102", f"{where}: {msg}", None)

    if t == "str":
        return Value("str", nfc(text))
    if t == "int":
        if not INT_RE.fullmatch(text):
            raise fail(f"{text!r} is not an int")
        # 11.7: an int cell is Decimal128(38,0) (item 47); only a computed
        # int is of arbitrary size (ruling D20). The width is tested on the
        # text, which INT_RE keeps free of leading zeros, before int(): a
        # cell over CPython's 4,300-digit int-string limit would otherwise
        # raise ValueError instead of E3102.
        if len(text.lstrip("-")) > 38:
            raise fail(f"{text!r} is wider than 38 digits")
        return Value("int", int(text))
    if t == "dec":
        if not CELL_DEC_RE.fullmatch(text):
            raise fail(f"{text!r} is not a dec")
        d = Decimal(text)
        # Bound the positional form before writing it out: `1e999999999`
        # would otherwise be a billion zeros. Past 38 digits on either side
        # of the point it cannot be a DECIMAL(38, s) cell, as in tm-files;
        # zero is `0` before the point at any exponent.
        _, digits, exp = d.as_tuple()
        if -exp > 38 or (not d.is_zero() and len(digits) + exp > 38):
            raise fail(f"{text!r} needs more than 38 digits")
        d = to_positional(d)
        q, changed = quantize_exact(d, column["scale"])
        if changed:
            raise fail(f"{text!r} changes when written at scale {column['scale']}")
        if len(q.as_tuple().digits) > 38:
            raise fail(f"{text!r} needs more than 38 digits at scale {column['scale']}")
        return Value("dec", q)
    if t == "float64":
        low = text.lower()
        if low in NAN_TOKENS:
            return Value("nan") if spec["nan"] == "value" else MISSING
        if low in INF_TOKENS:
            return Value("inf", None, INF_TOKENS[low]) if spec["inf"] == "value" else MISSING
        if not FLOAT_RE.fullmatch(text):
            raise fail(f"{text!r} is not a number")
        x = float(text)
        if math.isinf(x):
            raise fail(f"{text!r} overflows a double")
        return Value("dec", dec_from_double_shortest(x))
    if t == "bool":
        if text == "true":
            return Value("bool", True)
        if text == "false":
            return Value("bool", False)
        raise fail(f"{text!r} is not a bool")
    if t == "date":
        if not valid_date(text):
            raise fail(f"{text!r} is not a date")
        return Value("date", text)
    if t == "datetime":
        if not valid_datetime(text):
            raise fail(f"{text!r} is not a datetime")
        return Value("datetime", text)
    raise fail(f"unknown column type {t}")


# --- files ------------------------------------------------------------------


def check_header(header, spec):
    """Locate each spec column in a file's header line (11.7): a column the
    header does not have, or has more than once, is E3103 at
    `/columns/<i>/name`. Returns {column name: position in the header}."""
    # 11.7: the header's names are read in NFC, so a header written
    # decomposed matches a column named in NFC.
    header = [nfc(h) for h in header]
    index = {}
    for i, c in enumerate(spec["columns"]):
        n = c["name"]
        found = [j for j, h in enumerate(header) if h == n]
        if not found:
            raise CheckError("E3103", f"column {n!r} is not in the file header", f"/columns/{i}/name")
        if len(found) > 1:
            raise CheckError("E3103", f"column {n!r} appears twice in the file header", f"/columns/{i}/name")
        index[n] = found[0]
    return index


def read_table(data, spec):
    """Read a csv or tsv file's bytes under `spec`. Returns a Table with
    rows in file order; call `in_key_order` for the initial order."""
    check_spec(spec)
    if spec["format"] == "parquet":
        raise CheckError("E3105", "parquet is not readable by the reference checker", "/format")
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError as e:
        raise CheckError("E3102", f"file is not UTF-8: {e}", None) from None
    if text.startswith("﻿"):
        text = text[1:]
    # strict: a field such as `"1"5` (text after a closing quote) is an
    # error, as DuckDB's reader makes it, not the text `15` (D29).
    reader = csv.reader(io.StringIO(text, newline=""), delimiter=spec["delimiter"], strict=True)
    try:
        records = list(reader)
    except csv.Error as e:
        raise CheckError("E3102", f"line {reader.line_num}: {e}", None) from None
    columns = spec["columns"]
    if spec["header"]:
        if not records:
            raise CheckError("E3103", "file has no header", None)
        index = check_header(records[0], spec)
        records = records[1:]
    else:
        index = {c["name"]: i for i, c in enumerate(columns)}
    rows = []
    for r, record in enumerate(records, start=1):
        if not record:
            continue
        row = {}
        for c in columns:
            i = index[c["name"]]
            if i >= len(record):
                raise CheckError("E3102", f"row {r}: column {c['name']!r} has no cell", None)
            row[c["name"]] = parse_cell(record[i], c, spec, f"row {r}, column {c['name']!r}")
        for k in spec["key"]:
            if row[k].absent:
                raise CheckError("E3102", f"row {r}: key column {k!r} is {row[k].t}", None)
        rows.append(row)
    table = Table(spec_columns(spec), list(spec["key"]), rows)
    check_key_unique(table)
    return table


def check_key_unique(table):
    from typed_values import identity

    seen = set()
    for row in table.rows:
        k = tuple(identity(v) for v in table.key_tuple(row))
        if k in seen:
            raise CheckError("E3101", "duplicate key", None)
        seen.add(k)


def in_key_order(table):
    """Rows ascending by each key column, a missing component first."""
    from ops import sort_rows

    table.rows = sort_rows(table.rows, [], "first", table.key)
    return table

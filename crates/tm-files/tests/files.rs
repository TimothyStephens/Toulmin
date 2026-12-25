//! Item 52, on `fixtures/` (item 82a): registration; a spec with each
//! type; a duplicate key; each equivalence rule; each allowed and refused
//! 6.3 transition; both checksum forms; page counts and panels; the parse
//! cache; the fold. The fixture's specs, steps, assertions, and citations
//! are also checked against `tm-formats`, so the ten claims are well formed
//! before P8 runs them, and `expected.json`'s entry per claim has item
//! 82a's shape.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    reason = "a test harness: panics report setup failures"
)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use arrow::datatypes::{DataType, TimeUnit};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};
use tm_duckdb::EngineSettings;
use tm_files::attributes::{Action, Kept, State};
use tm_files::checksum::{Algorithm, Entry, compare, md5_hex, parse_checksums};
use tm_files::identity::{Identity, Level, Registration, check_input_path};
use tm_files::parse::{complete_spec, key_tuples, parse, typed_rows};
use tm_files::parse_cache::ParseCache;
use tm_files::version::{
    Candidate, ContentLabel, Equivalence, KeepReason, Origin, Version, decompressed_fingerprint,
    equivalence, same_table_by_key,
};
use tm_files::{Code, Error};
use tm_formats::assertion::Assertion;
use tm_formats::citation::Citation;
use tm_formats::envelope::{self, Actor, ActorKind, Line, Source, SourceKind};
use tm_formats::events::{EventType, KnownEvent};
use tm_formats::id::{EventId, FileHandle, VersionHandle, genesis};
use tm_formats::parse_spec::ParseSpec;
use tm_formats::steps::{Steps, TableSchema};
use tm_formats::typed_value::TypedValue;
use tm_fsfacts::hash::HashSettings;
use tm_index::{Index, Param};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).expect("read")).expect("json")
}

fn spec(name: &str) -> ParseSpec {
    ParseSpec::from_json(&read_json(
        &fixtures().join("specs").join(format!("{name}.json")),
    ))
    .expect("spec")
}

fn settings(dir: &Path) -> EngineSettings {
    EngineSettings {
        memory_limit_mib: 256,
        temp_directory: dir.to_string_lossy().into_owned(),
        call_seconds: 30,
    }
}

fn registration(title: &str) -> Registration {
    Registration {
        title: title.into(),
        description: "a fixture file".into(),
        source: Some("invented".into()),
    }
}

fn dec(s: &str) -> TypedValue {
    TypedValue::from_text(s, tm_formats::typed_value::SpecType::Dec).unwrap()
}

fn s(v: &str) -> TypedValue {
    TypedValue::str_nfc(v)
}

// ------------------------------------------------------------------ fixture

#[test]
fn fixture_specs_steps_assertions_and_citations_are_well_formed() {
    let root = fixtures();
    let specs: BTreeMap<&str, ParseSpec> = [
        ("de", spec("de")),
        ("samples", spec("samples")),
        ("counts", spec("counts")),
    ]
    .into_iter()
    .collect();
    let by_handle: BTreeMap<&str, &ParseSpec> = [
        ("F1", &specs["de"]),
        ("F2", &specs["samples"]),
        ("F3", &specs["counts"]),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        specs["samples"].key,
        ["condition", "batch"],
        "claim 10's composite key"
    );
    let expected = read_json(&root.join("expected.json"));
    for n in 1..=10 {
        let dir = root.join("claims").join(n.to_string());
        let args: Vec<String> = fs::read_to_string(dir.join("args.txt"))
            .expect("args.txt")
            .lines()
            .map(str::to_owned)
            .collect();
        assert_eq!(args[0], "--report", "claim {n}");
        assert!(args.contains(&"--kind".to_owned()), "claim {n}");
        // `expected.json` (item 82a; filled at P8 from the README's answers,
        // never from a test's output): `{"verdict": {"evidence",
        // "assertion"}, "flags"}`, the two 7.3 outcomes of the recorded
        // check, `assertion` null for a qualitative claim (7.2: no system
        // check beyond evidence), and the 5.6 flag names open after
        // `tm claim add`, every claim `promoted, not reviewed` until a
        // review. The scenario and CLI tests assert the fixture reproduces
        // it; this test holds it to that shape.
        let kind = args
            .windows(2)
            .find(|w| w[0] == "--kind")
            .map(|w| w[1].as_str())
            .expect("--kind");
        let entry = &expected["claims"][n.to_string()];
        let outcome = |v: &Value| {
            matches!(
                v.as_str(),
                Some("holds" | "fails" | "not_checkable" | "error")
            )
        };
        assert!(
            outcome(&entry["verdict"]["evidence"]),
            "claim {n}: an evidence outcome; got {entry}"
        );
        if kind == "qualitative" {
            assert!(
                entry["verdict"]["assertion"].is_null(),
                "claim {n}: a qualitative claim has no assertion outcome; got {entry}"
            );
        } else {
            assert!(
                outcome(&entry["verdict"]["assertion"]),
                "claim {n}: a {kind} claim has an assertion outcome; got {entry}"
            );
        }
        let flags = entry["flags"]
            .as_array()
            .unwrap_or_else(|| panic!("claim {n}: flags is a list; got {entry}"));
        assert!(
            flags.iter().all(Value::is_string)
                && flags.iter().any(|f| f == "promoted, not reviewed"),
            "claim {n}: flag names, `promoted, not reviewed` among them; got {entry}"
        );
        // Citations parse with the cited table's spec.
        let cited: Vec<&String> = args
            .windows(2)
            .filter(|w| w[0] == "--cited")
            .map(|w| &w[1])
            .collect();
        assert!(!cited.is_empty(), "claim {n} cites something");
        let mut table_schema: Option<TableSchema> = None;
        for c in &cited {
            let handle = c.split('#').next().unwrap().split('@').next().unwrap();
            let sp = by_handle.get(handle).copied();
            let citation =
                Citation::parse_cli(c, sp).unwrap_or_else(|e| panic!("claim {n}: {c}: {e}"));
            if let Citation::Cells { .. } = citation {
                table_schema = Some(TableSchema::from_spec(
                    sp.expect("a spec for a cells citation"),
                ));
            }
        }
        // Steps check against the cited specs and give the final schema.
        let steps_path = dir.join("steps.json");
        if steps_path.exists() {
            let steps = Steps::from_json(&read_json(&steps_path))
                .unwrap_or_else(|e| panic!("claim {n}: {e}"));
            let schemas: BTreeMap<String, TableSchema> = steps
                .tables
                .iter()
                .map(|(name, h)| {
                    let sp = by_handle[format!("F{}", h.file.0).as_str()];
                    (name.clone(), TableSchema::from_spec(sp))
                })
                .collect();
            table_schema = Some(
                steps
                    .check(&schemas)
                    .unwrap_or_else(|e| panic!("claim {n}: {e}")),
            );
        }
        let assert_path = dir.join("assert.json");
        if assert_path.exists() {
            let a = Assertion::from_json(&read_json(&assert_path))
                .unwrap_or_else(|e| panic!("claim {n}: {e}"));
            let schema = table_schema
                .as_ref()
                .unwrap_or_else(|| panic!("claim {n}: an assertion needs a final table"));
            a.check(schema).unwrap_or_else(|e| panic!("claim {n}: {e}"));
        } else {
            assert!(
                !steps_path.exists(),
                "claim {n}: steps without an assertion"
            );
        }
    }
    // Ten spans, C1 to C10, in the report.
    let report = fs::read_to_string(root.join("report.md")).unwrap();
    for n in 1..=10 {
        assert!(
            report.contains(&format!("{{.claim ref=C{n}}}")),
            "span C{n}"
        );
    }
}

#[test]
fn registration_on_fixtures() {
    let files = [
        "de.tsv",
        "samples.tsv",
        "counts.tsv",
        "figure.pdf",
        "figure.png",
    ];
    for (i, name) in files.iter().enumerate() {
        let (id, ev) =
            Identity::register(FileHandle(i as u64 + 1), name, &registration(name)).unwrap();
        assert_eq!(id.level, Level::Registered);
        assert_eq!(ev.ty(), EventType::FileRegistered);
        assert_eq!(ev.get("path"), Some(&json!(name)));
        assert_eq!(ev.get("kind"), Some(&json!("input")));
        let again = Identity::from_registered(&Value::Object(ev.body().clone())).unwrap();
        assert_eq!(again.path, id.path);
    }
    let code = |r: Result<(Identity, KnownEvent), Error>| r.unwrap_err().catalog_code();
    assert_eq!(
        code(Identity::register(
            FileHandle(9),
            "x.tsv",
            &Registration {
                title: " ".into(),
                ..registration("t")
            }
        )),
        Some(Code::E3002)
    );
    assert_eq!(
        code(Identity::register(
            FileHandle(9),
            "x.tsv",
            &Registration {
                description: String::new(),
                ..registration("t")
            }
        )),
        Some(Code::E3002)
    );
    for bad in ["/abs/x.tsv", "", "a//b", "./x", "a/../b", "dir\\x"] {
        assert_eq!(
            check_input_path(bad).unwrap_err().catalog_code(),
            Some(Code::E3001),
            "{bad:?}"
        );
    }
    // Item 44 and decisions 2026-11-12: a path not in NFC is refused, not
    // rewritten, so the identity is the spelling on disk.
    assert_eq!(
        check_input_path("data/caf\u{65}\u{301}.tsv")
            .unwrap_err()
            .catalog_code(),
        Some(Code::E3001),
        "NFD"
    );
    assert_eq!(
        check_input_path("data/caf\u{e9}.tsv").unwrap(),
        "data/caf\u{e9}.tsv",
        "NFC"
    );
    // Rename, removable, restore produce their events through the 6.3 machine.
    let (id, _) = Identity::register(FileHandle(1), "de.tsv", &registration("de")).unwrap();
    let (renamed, ev) = id.rename("tables/de.tsv").unwrap();
    assert_eq!(renamed.path, "tables/de.tsv");
    assert_eq!(ev.get("from"), Some(&json!("de.tsv")));
    let (removable, ev) = renamed.mark_removable().unwrap();
    assert!(removable.removable);
    assert_eq!(ev.ty(), EventType::FileMarkedRemovable);
    assert_eq!(
        removable.mark_removable().unwrap_err().catalog_code(),
        Some(Code::E3201)
    );
    assert_eq!(
        removable.restore().unwrap_err().catalog_code(),
        Some(Code::E3201)
    );
    let retired = Identity {
        retired: true,
        ..removable.clone()
    };
    assert_eq!(
        retired.rename("z").unwrap_err().catalog_code(),
        Some(Code::E3201)
    );
    let (restored, ev) = retired.restore().unwrap();
    assert!(!restored.retired);
    assert_eq!(ev.ty(), EventType::FileRestored);
}

#[test]
fn fixture_tables_parse_with_item_47_types_and_unique_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let root = fixtures();
    let de = parse(&root.join("de.tsv"), &spec("de"), &st).unwrap();
    assert_eq!(de.num_rows(), 12);
    let types: Vec<DataType> = de
        .schema()
        .fields()
        .iter()
        .map(|f| f.data_type().clone())
        .collect();
    assert_eq!(
        types,
        [
            DataType::Utf8,
            DataType::Decimal128(38, 2),
            DataType::Decimal128(38, 4),
            DataType::Decimal128(38, 1)
        ]
    );
    let rows = typed_rows(&de, &spec("de")).unwrap();
    assert_eq!(rows[9][0], s("G10"));
    assert_eq!(rows[9][1], dec("-2.40"));
    assert_eq!(rows[11][2], TypedValue::Missing, "NA reads as missing");
    assert_eq!(rows[0][3], dec("150.5"));
    let samples = parse(&root.join("samples.tsv"), &spec("samples"), &st).unwrap();
    assert_eq!(samples.num_rows(), 6);
    let keys = key_tuples(&samples, &spec("samples")).unwrap();
    assert_eq!(
        keys[4],
        [
            s("treated"),
            TypedValue::from_text("2", tm_formats::typed_value::SpecType::Int).unwrap()
        ]
    );
    let counts = parse(&root.join("counts.tsv"), &spec("counts"), &st).unwrap();
    assert_eq!(counts.num_rows(), 12);
    assert_eq!(
        counts.schema().field(1).data_type(),
        &DataType::Decimal128(38, 0)
    );

    // table.spec: a draft without scales gets the largest scale seen, and
    // the completed spec is the committed one.
    let mut draft = read_json(&root.join("specs/de.json"));
    for c in draft["columns"].as_array_mut().unwrap() {
        c.as_object_mut().unwrap().remove("scale");
    }
    let table = complete_spec(&root.join("de.tsv"), &draft, &st).unwrap();
    assert_eq!(table.spec.fingerprint(), spec("de").fingerprint());
    assert_eq!(table.batch.num_rows(), 12);
    // A draft that reserves a wider scale keeps it; a narrower one is widened.
    draft["columns"][1]["scale"] = json!(4);
    draft["columns"][2]["scale"] = json!(1);
    let reserved = complete_spec(&root.join("de.tsv"), &draft, &st).unwrap();
    assert_eq!(
        reserved.spec.column("log2FoldChange").unwrap().scale,
        Some(4)
    );
    assert_eq!(
        reserved.spec.column("padj").unwrap().scale,
        Some(4),
        "the data's 4 beats the draft's 1"
    );
    assert_ne!(reserved.spec.fingerprint(), spec("de").fingerprint());
    // A malformed draft scale is the draft's fault, not silently dropped.
    for bad in [json!("4"), json!(-1), json!(2.5), json!(39)] {
        draft["columns"][1]["scale"] = bad.clone();
        assert_eq!(
            complete_spec(&root.join("de.tsv"), &draft, &st)
                .unwrap_err()
                .catalog_code(),
            Some(Code::E3105),
            "draft scale {bad}"
        );
    }
    draft["columns"][1]["scale"] = json!(4);
}

#[test]
fn a_spec_with_each_type_and_the_parse_failures() {
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let path = tmp.path().join("every.csv");
    fs::write(
        &path,
        "name,n,d,f,b,day,at\n\
         \"a,b\",42,1.50,1e-05,true,2026-11-09,2026-11-09T14:02:11Z\n\
         \"q\"\"r\",NA,-0.5,NaN,false,2026-01-01,2026-01-01T00:00:00.5Z\n\
         ,0,7,inf,true,2000-02-29,1999-12-31T23:59:59Z\n",
    )
    .unwrap();
    let mut every = json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "name", "type": "str", "missing": []},
            {"name": "n", "type": "int", "missing": ["NA"]},
            {"name": "d", "type": "dec", "missing": []},
            {"name": "f", "type": "float64", "missing": []},
            {"name": "b", "type": "bool", "missing": []},
            {"name": "day", "type": "date", "missing": []},
            {"name": "at", "type": "datetime", "missing": []}
        ],
        "key": ["name"], "nan": "value", "inf": "missing", "encoding": "utf-8"
    });
    let table = complete_spec(&path, &every, &st).unwrap();
    assert_eq!(table.spec.column("d").unwrap().scale, Some(2));
    let types: Vec<DataType> = table
        .batch
        .schema()
        .fields()
        .iter()
        .map(|f| f.data_type().clone())
        .collect();
    assert_eq!(
        types,
        [
            DataType::Utf8,
            DataType::Decimal128(38, 0),
            DataType::Decimal128(38, 2),
            DataType::Float64,
            DataType::Boolean,
            DataType::Date32,
            DataType::Timestamp(TimeUnit::Nanosecond, Some("UTC".into())),
        ]
    );
    let rows = typed_rows(&table.batch, &table.spec).unwrap();
    assert_eq!(rows[0][0], s("a,b"));
    assert_eq!(rows[1][0], s("q\"r"));
    assert_eq!(rows[2][0], s(""), "an empty field is the empty token");
    assert_eq!(rows[1][1], TypedValue::Missing);
    assert_eq!(
        rows[0][3],
        dec("0.00001"),
        "float64 is read as an IEEE double, shortest round trip"
    );
    assert_eq!(rows[1][3], TypedValue::Nan, "nan: value");
    assert_eq!(rows[2][3], TypedValue::Missing, "inf: missing");
    assert_eq!(rows[1][6].to_json()["v"], "2026-01-01T00:00:00.5Z");

    let code = |r: Result<arrow::array::RecordBatch, Error>| r.unwrap_err();
    // A cell that does not read as its type names row and column.
    fs::write(tmp.path().join("bad.csv"), "k,n\na,1\nb,x\n").unwrap();
    let spec_kn = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [{"name": "k", "type": "str", "missing": []}, {"name": "n", "type": "int", "missing": []}],
        "key": ["k"], "nan": "missing", "inf": "missing", "encoding": "utf-8"
    }))
    .unwrap();
    let e = code(parse(&tmp.path().join("bad.csv"), &spec_kn, &st));
    assert_eq!(e.catalog_code(), Some(Code::E3102));
    assert!(
        e.to_string().contains("row 2") && e.to_string().contains("\"n\""),
        "{e}"
    );
    // An integer wider than 38 digits, named by row and column (11.7).
    fs::write(
        tmp.path().join("wide.csv"),
        "k,n\na,1\nb,123456789012345678901234567890123456789\n",
    )
    .unwrap();
    let e = code(parse(&tmp.path().join("wide.csv"), &spec_kn, &st));
    assert_eq!(e.catalog_code(), Some(Code::E3102));
    assert!(
        e.to_string().contains("row 2") && e.to_string().contains("\"n\""),
        "{e}"
    );
    // nan in a non-float64 column.
    fs::write(tmp.path().join("nan.csv"), "k,n\na,NaN\n").unwrap();
    assert_eq!(
        code(parse(&tmp.path().join("nan.csv"), &spec_kn, &st)).catalog_code(),
        Some(Code::E3102)
    );
    // A spec column the header lacks.
    fs::write(tmp.path().join("short.csv"), "k\na\n").unwrap();
    assert_eq!(
        code(parse(&tmp.path().join("short.csv"), &spec_kn, &st)).catalog_code(),
        Some(Code::E3103)
    );
    // A spec column the header names twice (11.7): neither can be meant.
    fs::write(tmp.path().join("twice.csv"), "k,n,n\na,1,2\n").unwrap();
    let e = code(parse(&tmp.path().join("twice.csv"), &spec_kn, &st));
    assert_eq!(e.catalog_code(), Some(Code::E3103));
    assert!(e.to_string().contains("more than once"), "{e}");
    // A longer fraction than the spec's scale on a later version.
    fs::write(
        tmp.path().join("scale.csv"),
        "name,n,d,f,b,day,at\nz,1,1.234,1,true,2026-11-09,2026-11-09T14:02:11Z\n",
    )
    .unwrap();
    every["columns"][2]["scale"] = json!(2);
    let fixed = ParseSpec::from_json(&every).unwrap();
    assert_eq!(
        code(parse(&tmp.path().join("scale.csv"), &fixed, &st)).catalog_code(),
        Some(Code::E3102)
    );
    // No header: columns are positional.
    fs::write(tmp.path().join("nohead.tsv"), "a\t1\nb\t2\n").unwrap();
    let nohead = ParseSpec::from_json(&json!({
        "spec": 1, "format": "tsv", "delimiter": "\t", "header": false,
        "columns": [{"name": "k", "type": "str", "missing": []}, {"name": "n", "type": "int", "missing": []}],
        "key": ["k"], "nan": "missing", "inf": "missing", "encoding": "utf-8"
    }))
    .unwrap();
    assert_eq!(
        parse(&tmp.path().join("nohead.tsv"), &nohead, &st)
            .unwrap()
            .num_rows(),
        2
    );
}

#[test]
fn exponent_cells_in_dec_and_float64_columns() {
    // Ruling 32 (11.6, 11.7): a dec cell with an exponent is converted to
    // positional form before the column-scale rule; a float64 cell is read
    // as an IEEE double and stored shortest round trip, positional.
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let path = tmp.path().join("exp.csv");
    fs::write(&path, "k,d,f\na,3.2e-15,1.5E+300\nb,1.50e-2,2\n").unwrap();
    let draft = json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "d", "type": "dec", "missing": []},
            {"name": "f", "type": "float64", "missing": []}
        ],
        "key": ["k"], "nan": "missing", "inf": "missing", "encoding": "utf-8"
    });
    let table = complete_spec(&path, &draft, &st).unwrap();
    assert_eq!(
        table.spec.column("d").unwrap().scale,
        Some(16),
        "3.2e-15 is 0.0000000000000032, scale 16"
    );
    let rows = typed_rows(&table.batch, &table.spec).unwrap();
    assert_eq!(rows[0][1].to_json()["v"], "0.0000000000000032");
    assert_eq!(
        rows[1][1].to_json()["v"],
        "0.0150000000000000",
        "1.50e-2 is 0.0150 (scale 4), then written at the column's scale 16"
    );
    assert_eq!(
        rows[0][2].to_json()["v"],
        format!("15{}", "0".repeat(299)),
        "1.5E+300 in positional notation"
    );
    // The same file under the completed spec parses to the same rows.
    let again = parse(&path, &table.spec, &st).unwrap();
    assert_eq!(typed_rows(&again, &table.spec).unwrap(), rows);
    // A later version whose exponent cell needs a larger scale is E3102.
    fs::write(tmp.path().join("finer.csv"), "k,d,f\nc,1e-17,1\n").unwrap();
    assert_eq!(
        parse(&tmp.path().join("finer.csv"), &table.spec, &st)
            .unwrap_err()
            .catalog_code(),
        Some(Code::E3102)
    );
    // An int column takes no exponent.
    fs::write(tmp.path().join("int.csv"), "k,n\na,1e3\n").unwrap();
    let spec_kn = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [{"name": "k", "type": "str", "missing": []}, {"name": "n", "type": "int", "missing": []}],
        "key": ["k"], "nan": "missing", "inf": "missing", "encoding": "utf-8"
    }))
    .unwrap();
    assert_eq!(
        parse(&tmp.path().join("int.csv"), &spec_kn, &st)
            .unwrap_err()
            .catalog_code(),
        Some(Code::E3102)
    );
}

#[test]
fn a_float64_text_that_overflows_a_double_is_e3102() {
    // Ruling 53 (11.7, item 47): a finite number whose double overflows is
    // E3102; only the declared infinity tokens produce infinity.
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let spec = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "f", "type": "float64", "missing": []}
        ],
        "key": ["k"], "nan": "value", "inf": "value", "encoding": "utf-8"
    }))
    .unwrap();
    for text in ["1e400", "-1e400", "1.5E+309"] {
        let path = tmp.path().join("over.csv");
        fs::write(&path, format!("k,f\na,{text}\n")).unwrap();
        let err = parse(&path, &spec, &st).unwrap_err();
        assert_eq!(err.catalog_code(), Some(Code::E3102), "{text}");
        // Ruling 54 (11.7, 11.12): a cell is not a JSON member, so field is
        // null; the message names the 1-based row and the column.
        let Error::Format(e) = err else {
            panic!("{text}: not a catalog error")
        };
        assert_eq!(e.field, None, "{text}");
        assert!(e.message.contains("row 1, column \"f\""), "{}", e.message);
    }
    // The inf tokens are still values under "inf": "value", and the largest
    // finite double still reads.
    let path = tmp.path().join("inf.csv");
    fs::write(&path, "k,f\na,inf\nb,-Infinity\nc,1.7976931348623157e308\n").unwrap();
    let batch = parse(&path, &spec, &st).unwrap();
    let rows = typed_rows(&batch, &spec).unwrap();
    assert_eq!(rows[0][1], TypedValue::Inf(true));
    assert_eq!(rows[1][1], TypedValue::Inf(false));
    assert!(matches!(rows[2][1], TypedValue::Dec(_)));
}

#[test]
fn a_padded_cell_is_e3102_in_every_column_type() {
    // Ruling D11 of 2026-11-20 (11.7): a cell is read as written, with no
    // trimming in any column type, so a padded numeric cell is E3102; a
    // padded str cell keeps its spaces.
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let spec = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "i", "type": "int", "missing": []},
            {"name": "d", "type": "dec", "scale": 2, "missing": []},
            {"name": "f", "type": "float64", "missing": []}
        ],
        "key": ["k"], "nan": "value", "inf": "value", "encoding": "utf-8"
    }))
    .unwrap();
    for (name, line) in [
        ("int", "a, 1,1.50,2.5"),
        ("dec", "a,1, 1.50,2.5"),
        ("float64", "a,1,1.50, 2.5"),
        ("float64 trailing", "a,1,1.50,2.5 "),
    ] {
        let path = tmp.path().join("pad.csv");
        fs::write(&path, format!("k,i,d,f\n{line}\n")).unwrap();
        let err = parse(&path, &spec, &st).unwrap_err();
        assert_eq!(err.catalog_code(), Some(Code::E3102), "{name}");
    }
    let path = tmp.path().join("str.csv");
    fs::write(&path, "k,i,d,f\n a ,1,1.50,2.5\n").unwrap();
    let batch = parse(&path, &spec, &st).unwrap();
    let rows = typed_rows(&batch, &spec).unwrap();
    assert_eq!(rows[0][0], s(" a "));
}

#[test]
fn a_blank_line_in_a_table_file_is_skipped() {
    // Ruling D18 of 2026-11-20 (11.7): a blank line between two rows and
    // one at the end of the file are skipped, not rows.
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let spec = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "i", "type": "int", "missing": []}
        ],
        "key": ["k"], "nan": "value", "inf": "value", "encoding": "utf-8"
    }))
    .unwrap();
    let path = tmp.path().join("blank.csv");
    fs::write(&path, "k,i\na,1\n\nb,2\n\n").unwrap();
    let batch = parse(&path, &spec, &st).unwrap();
    let rows = typed_rows(&batch, &spec).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0][0], s("a"));
    assert_eq!(rows[1][0], s("b"));
    // A one-column file too: DuckDB reads its empty line as a NULL row,
    // which is skipped; a quoted empty field is the empty text, a row.
    let one = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [{"name": "k", "type": "str", "missing": []}],
        "key": ["k"], "nan": "value", "inf": "value", "encoding": "utf-8"
    }))
    .unwrap();
    let path = tmp.path().join("one.csv");
    fs::write(&path, "k\na\n\nb\n\"\"\n\n").unwrap();
    let rows = typed_rows(&parse(&path, &one, &st).unwrap(), &one).unwrap();
    assert_eq!(
        rows.iter().map(|r| r[0].clone()).collect::<Vec<_>>(),
        vec![s("a"), s("b"), s("")]
    );
}

#[test]
fn a_dec_cell_fits_its_scale_unless_its_value_changes() {
    // Ruling 39 (11.7, item 47): extra trailing zeros are not a change.
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let spec3 = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "d", "type": "dec", "missing": [], "scale": 3}
        ],
        "key": ["k"], "nan": "missing", "inf": "missing", "encoding": "utf-8"
    }))
    .unwrap();
    let path = tmp.path().join("zeros.csv");
    fs::write(&path, "k,d\na,1.0e-3\nb,0.0010\nc,0.001\n").unwrap();
    let rows = typed_rows(&parse(&path, &spec3, &st).unwrap(), &spec3).unwrap();
    for row in &rows {
        assert_eq!(row[1].to_json()["v"], "0.001", "written at scale 3");
    }
    let bad = tmp.path().join("bad.csv");
    fs::write(&bad, "k,d\na,0.0011\n").unwrap();
    let e = parse(&bad, &spec3, &st).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E3102), "{e}");
}

#[test]
fn nan_and_inf_tokens_in_a_str_column_are_text() {
    // Ruling 46 (11.7, item 47): the nan and inf token rule does not apply
    // to str columns; it still refuses them in an int column.
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let path = tmp.path().join("str.csv");
    fs::write(&path, "k,s,n\na,nan,1\nb,-Inf,2\nc,NaN,3\n").unwrap();
    let spec = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "s", "type": "str", "missing": []},
            {"name": "n", "type": "int", "missing": []}
        ],
        "key": ["k"], "nan": "value", "inf": "value", "encoding": "utf-8"
    }))
    .unwrap();
    let rows = typed_rows(&parse(&path, &spec, &st).unwrap(), &spec).unwrap();
    assert_eq!(rows[0][1], s("nan"));
    assert_eq!(rows[1][1], s("-Inf"));
    assert_eq!(rows[2][1], s("NaN"));
    // A str key may read nan too.
    fs::write(&path, "k,s,n\nnan,x,1\n").unwrap();
    let rows = typed_rows(&parse(&path, &spec, &st).unwrap(), &spec).unwrap();
    assert_eq!(rows[0][0], s("nan"));
    fs::write(&path, "k,s,n\na,x,nan\n").unwrap();
    assert_eq!(
        parse(&path, &spec, &st).unwrap_err().catalog_code(),
        Some(Code::E3102)
    );
}

#[test]
fn a_duplicate_key_is_e3101_with_the_values() {
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let path = tmp.path().join("dup.tsv");
    fs::write(
        &path,
        "sample_id\tcondition\tbatch\nS1\tcontrol\t1\nS2\tcontrol\t2\nS9\tcontrol\t1\n",
    )
    .unwrap();
    let e = parse(&path, &spec("samples"), &st).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E3101));
    let msg = e.to_string();
    assert!(
        msg.contains("control") && msg.contains("rows 1 and 3"),
        "{msg}"
    );
}

#[test]
fn each_equivalence_rule() {
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let root = fixtures();
    let hs = HashSettings::default();
    let de_path = root.join("de.tsv");
    let de_spec = spec("de");
    let first = Candidate::of_file(&de_path, &hs).unwrap();
    let (v1, ev) = Version::next(
        FileHandle(1),
        None,
        &first,
        Origin::Registered,
        Equivalence::Different,
    )
    .unwrap()
    .unwrap();
    assert_eq!(ev.get("content_label"), Some(&Value::Null));
    assert_eq!(ev.get("manifest"), Some(&Value::Null));
    assert_eq!(ev.get("decompressed_fingerprint"), Some(&Value::Null));
    assert_eq!(ev.tv(), 2, "Files writes tv 2");
    assert_eq!(v1.handle, VersionHandle::parse("F1@v1").unwrap());
    let table1 = parse(&de_path, &de_spec, &st).unwrap();

    // Same bytes: a copy.
    let copy = tmp.path().join("copy.tsv");
    fs::copy(&de_path, &copy).unwrap();
    let c = Candidate::of_file(&copy, &hs).unwrap();
    assert_eq!(equivalence(&v1, &c, None).unwrap(), Equivalence::SameBytes);
    assert!(
        Version::next(
            FileHandle(1),
            Some(&v1),
            &c,
            Origin::ChangedOutsideRun,
            Equivalence::SameBytes
        )
        .unwrap()
        .is_none(),
        "the copy adds no version"
    );

    // Same table by key: rows shuffled, one value respelled (1.9 for 1.90).
    let text = fs::read_to_string(&de_path).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    let header = lines.remove(0);
    lines.reverse();
    let shuffled = tmp.path().join("shuffled.tsv");
    let body: String = lines
        .iter()
        .map(|l| l.replace("\t1.90\t", "\t1.9\t") + "\n")
        .collect();
    fs::write(&shuffled, format!("{header}\n{body}")).unwrap();
    let c = Candidate::of_file(&shuffled, &hs).unwrap();
    let table2 = parse(&shuffled, &de_spec, &st).unwrap();
    assert!(same_table_by_key(&table1, &table2, &de_spec).unwrap());
    assert_eq!(
        equivalence(&v1, &c, Some((&table1, &table2, &de_spec))).unwrap(),
        Equivalence::SameTableByKey
    );
    let (v_sorted, ev) = Version::next(
        FileHandle(1),
        Some(&v1),
        &c,
        Origin::ChangedOutsideRun,
        Equivalence::SameTableByKey,
    )
    .unwrap()
    .unwrap();
    assert_eq!(v_sorted.handle.version, 2, "the re-sort is a version");
    assert_eq!(v_sorted.content_label, Some(ContentLabel::MetadataOnly));
    assert_eq!(ev.get("content_label"), Some(&json!("metadata_only")));

    // Different: one value changed; a new version, labeled content_changed.
    let edited = tmp.path().join("edited.tsv");
    fs::write(&edited, text.replace("\t-2.40\t", "\t-2.50\t")).unwrap();
    let c = Candidate::of_file(&edited, &hs).unwrap();
    let table3 = parse(&edited, &de_spec, &st).unwrap();
    assert!(!same_table_by_key(&table1, &table3, &de_spec).unwrap());
    assert_eq!(
        equivalence(&v1, &c, Some((&table1, &table3, &de_spec))).unwrap(),
        Equivalence::Different
    );
    let (v2, ev) = Version::next(
        FileHandle(1),
        Some(&v1),
        &c,
        Origin::ChangedOutsideRun,
        Equivalence::Different,
    )
    .unwrap()
    .unwrap();
    assert_eq!(v2.handle.version, 2);
    assert_eq!(v2.content_label, Some(ContentLabel::ContentChanged));
    assert_eq!(ev.get("origin").unwrap()["kind"], "changed_outside_run");
    let back = Version::from_added(&Value::Object(ev.body().clone())).unwrap();
    assert_eq!(back.fingerprint, v2.fingerprint);

    // Same decompressed content: a .gz and a two-member .bgz of the same
    // bytes share a decompressed fingerprint, which is the plain file's.
    let members = |parts: &[&[u8]]| -> Vec<u8> {
        let mut out = Vec::new();
        for p in parts {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(p).unwrap();
            out.extend(enc.finish().unwrap());
        }
        out
    };
    let bytes = text.as_bytes();
    let gz = tmp.path().join("de.tsv.gz");
    fs::write(&gz, members(&[bytes])).unwrap();
    let bgz = tmp.path().join("de.tsv.bgz");
    fs::write(&bgz, members(&[&bytes[..200], &bytes[200..]])).unwrap();
    assert_ne!(fs::read(&gz).unwrap(), fs::read(&bgz).unwrap());
    let one_member = Candidate::of_file(&gz, &hs).unwrap();
    let two_members = Candidate::of_file(&bgz, &hs).unwrap();
    assert_eq!(
        one_member.decompressed.as_ref(),
        Some(&first.fingerprint),
        "the plain file's fingerprint"
    );
    assert_eq!(one_member.decompressed, two_members.decompressed);
    assert_ne!(one_member.fingerprint, two_members.fingerprint);
    let (v_gz, _) = Version::next(
        FileHandle(7),
        None,
        &one_member,
        Origin::Registered,
        Equivalence::Different,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        equivalence(&v_gz, &two_members, None).unwrap(),
        Equivalence::SameDecompressed
    );
    assert_eq!(
        decompressed_fingerprint(&bgz, &hs).unwrap(),
        first.fingerprint
    );
    let (v_re, ev) = Version::next(
        FileHandle(7),
        Some(&v_gz),
        &two_members,
        Origin::ChangedOutsideRun,
        Equivalence::SameDecompressed,
    )
    .unwrap()
    .unwrap();
    assert_eq!(v_re.handle.version, 2, "the recompression is a version");
    assert_eq!(v_re.content_label, Some(ContentLabel::MetadataOnly));
    assert_eq!(
        ev.get("decompressed_fingerprint"),
        Some(&json!(first.fingerprint.as_str())),
        "tv 2 carries the digest"
    );
    let back = Version::from_added(&Value::Object(ev.body().clone())).unwrap();
    assert_eq!(back.decompressed.as_ref(), Some(&first.fingerprint));
    let mut tv1 = Value::Object(ev.body().clone());
    tv1.as_object_mut()
        .unwrap()
        .remove("decompressed_fingerprint");
    assert!(
        Version::from_added(&tv1).unwrap().decompressed.is_none(),
        "a tv 1 body reads"
    );
    assert!(
        matches!(
            decompressed_fingerprint(&de_path, &hs),
            Err(Error::Io { .. })
        ),
        "not gzip"
    );

    // Keeping goes through 6.3.
    let state = State {
        level: Level::Registered,
        is_input: true,
        retired: false,
        removable: false,
        latest: Some(Kept::No),
    };
    let object = v2.fingerprint.clone();
    let (kept, ev) = v2
        .kept(state, &object, 100, KeepReason::Owner, false)
        .unwrap();
    assert_eq!(kept.kept, Kept::Bytes);
    assert_eq!(ev.get("reason"), Some(&json!("owner")));
    let state_kept = State {
        latest: Some(Kept::Bytes),
        ..state
    };
    assert_eq!(
        kept.kept(state_kept, &object, 100, KeepReason::Promotion, false)
            .unwrap_err()
            .catalog_code(),
        Some(Code::E3201)
    );
    let tracked = State {
        level: Level::Tracked,
        ..state
    };
    assert_eq!(
        v2.kept(tracked, &object, 100, KeepReason::Promotion, false)
            .unwrap_err()
            .catalog_code(),
        Some(Code::E3201)
    );
    let _ = tracked.apply(Action::Register).unwrap();
}

/// A directory version from `tm-fsfacts` validates: the manifest
/// fingerprint `tm-formats` checks is 11.16's as amended (decision 10's
/// 2026-11-11 note).
#[test]
fn a_directory_version_from_fsfacts_validates() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("raw");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.fastq"), b"@r1\nACGT\n+\nIIII\n").unwrap();
    fs::write(dir.join("b.fastq"), b"@r2\nTTTT\n+\nIIII\n").unwrap();
    let c = Candidate::of_directory(&dir, &[], &HashSettings::default()).unwrap();
    let (v, ev) = Version::next(
        FileHandle(9),
        None,
        &c,
        Origin::Registered,
        Equivalence::Different,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        ev.get("manifest").unwrap()["fingerprint"],
        c.fingerprint.as_str()
    );
    assert_eq!(
        ev.get("manifest").unwrap()["entries"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(v.size, 32);
    let back = Version::from_added(&Value::Object(ev.body().clone())).unwrap();
    assert_eq!(back.manifest, c.manifest);
}

#[test]
fn parse_cache_round_trips_and_parquet_parses() {
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let root = fixtures();
    let de_spec = spec("de");
    let table = parse(&root.join("de.tsv"), &de_spec, &st).unwrap();
    let cache = ParseCache::new(tmp.path().join("cache"));
    let file_fp = Candidate::of_file(&root.join("de.tsv"), &HashSettings::default())
        .unwrap()
        .fingerprint;
    assert!(
        cache
            .load(&file_fp, &de_spec.fingerprint())
            .unwrap()
            .is_none()
    );
    let path = cache
        .store(&file_fp, &de_spec.fingerprint(), &table)
        .unwrap();
    assert!(path.ends_with(format!("{}.parquet", &de_spec.fingerprint().as_str()[7..])));
    let back = cache
        .load(&file_fp, &de_spec.fingerprint())
        .unwrap()
        .unwrap();
    assert_eq!(
        back.schema(),
        table.schema(),
        "the stored schema restores item 47's types"
    );
    assert!(same_table_by_key(&table, &back, &de_spec).unwrap());
    // The cached file is itself a Parquet table a parquet spec reads.
    let mut pq = read_json(&root.join("specs/de.json"));
    pq["format"] = json!("parquet");
    pq["delimiter"] = Value::Null;
    pq["header"] = Value::Null;
    let pq_spec = ParseSpec::from_json(&pq).unwrap();
    let again = parse(&path, &pq_spec, &st).unwrap();
    assert_eq!(
        typed_rows(&again, &pq_spec).unwrap(),
        typed_rows(&table, &de_spec).unwrap()
    );
}

/// A Parquet table compressed with Snappy, the default codec of pandas,
/// pyarrow, `DuckDB` and Spark, parses under a parquet spec to the same
/// rows as the table it was written from.
#[test]
fn a_snappy_parquet_table_parses() {
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let root = fixtures();
    let de_spec = spec("de");
    let table = parse(&root.join("de.tsv"), &de_spec, &st).unwrap();
    let path = tmp.path().join("de.snappy.parquet");
    let props = parquet::file::properties::WriterProperties::builder()
        .set_compression(parquet::basic::Compression::SNAPPY)
        .build();
    let file = fs::File::create(&path).unwrap();
    let mut writer =
        parquet::arrow::ArrowWriter::try_new(file, table.schema(), Some(props)).unwrap();
    writer.write(&table).unwrap();
    writer.close().unwrap();
    let reader =
        parquet::file::serialized_reader::SerializedFileReader::new(fs::File::open(&path).unwrap())
            .unwrap();
    let codec = parquet::file::reader::FileReader::metadata(&reader)
        .row_group(0)
        .column(0)
        .compression();
    assert_eq!(codec, parquet::basic::Compression::SNAPPY);
    let mut pq = read_json(&root.join("specs/de.json"));
    pq["format"] = json!("parquet");
    pq["delimiter"] = Value::Null;
    pq["header"] = Value::Null;
    let pq_spec = ParseSpec::from_json(&pq).unwrap();
    let back = parse(&path, &pq_spec, &st).unwrap();
    assert_eq!(
        typed_rows(&back, &pq_spec).unwrap(),
        typed_rows(&table, &de_spec).unwrap()
    );
}

/// Typed Parquet cells are checked as text is (item 47): a Float64 NaN
/// follows the spec's `nan` (here missing) and an infinity its `inf` (here
/// the value), as the tokens `nan` and `inf` would; an integer column the
/// writer stored as DECIMAL(18, 0) reads as `int`.
#[test]
fn typed_parquet_nan_inf_and_scale_zero_decimals_follow_the_spec() {
    use arrow::array::{ArrayRef, Decimal128Array, Float64Array, StringArray};
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let n = Decimal128Array::from(vec![7_i128, 9, 11])
        .with_precision_and_scale(18, 0)
        .unwrap();
    let batch = arrow::record_batch::RecordBatch::try_from_iter([
        (
            "k",
            std::sync::Arc::new(StringArray::from(vec!["a", "b", "c"])) as ArrayRef,
        ),
        (
            "f",
            std::sync::Arc::new(Float64Array::from(vec![f64::NAN, f64::INFINITY, 1.5])) as ArrayRef,
        ),
        ("n", std::sync::Arc::new(n) as ArrayRef),
    ])
    .unwrap();
    let path = tmp.path().join("typed.parquet");
    let mut writer = parquet::arrow::ArrowWriter::try_new(
        fs::File::create(&path).unwrap(),
        batch.schema(),
        None,
    )
    .unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let spec = ParseSpec::from_json(&json!({
        "spec": 1,
        "format": "parquet",
        "delimiter": null,
        "header": null,
        "nan": "missing",
        "inf": "value",
        "encoding": "utf-8",
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "f", "type": "float64", "missing": []},
            {"name": "n", "type": "int", "missing": []}
        ],
        "key": ["k"]
    }))
    .unwrap();
    let table = parse(&path, &spec, &st).unwrap();
    let rows = typed_rows(&table, &spec).unwrap();
    assert_eq!(rows[0][1], TypedValue::Missing, "NaN under nan: missing");
    assert_eq!(rows[1][1], TypedValue::Inf(true), "+inf under inf: value");
    let ints: Vec<String> = rows.iter().map(|r| format!("{:?}", r[2])).collect();
    assert_eq!(
        rows.iter().map(|r| r[2].tag()).collect::<Vec<_>>(),
        vec![tm_formats::typed_value::Tag::Int; 3],
        "a DECIMAL(18, 0) column reads as int; got {ints:?}"
    );
}

/// Full review row 9: a Parquet table of every typed column item 47 reads
/// (Int64, Boolean, Date32, a UTC microsecond timestamp, Utf8), each with
/// a null, reads as the spec's types, a null as `missing`.
#[test]
fn typed_parquet_columns_of_every_type_read_with_nulls_as_missing() {
    use arrow::array::{
        ArrayRef, BooleanArray, Date32Array, Int64Array, StringArray, TimestampMicrosecondArray,
    };
    use tm_formats::typed_value::{Date, DateTime};
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let col = |a: ArrayRef| a;
    let batch = arrow::record_batch::RecordBatch::try_from_iter([
        (
            "k",
            col(std::sync::Arc::new(StringArray::from(vec!["a", "b", "c"]))),
        ),
        (
            "i",
            col(std::sync::Arc::new(Int64Array::from(vec![
                Some(-7),
                None,
                Some(9),
            ]))),
        ),
        (
            "b",
            col(std::sync::Arc::new(BooleanArray::from(vec![
                Some(true),
                Some(false),
                None,
            ]))),
        ),
        (
            "d",
            col(std::sync::Arc::new(Date32Array::from(vec![
                Some(0),
                None,
                Some(19_700),
            ]))),
        ),
        (
            "t",
            col(std::sync::Arc::new(
                TimestampMicrosecondArray::from(vec![None, Some(1_500_000), Some(0)])
                    .with_timezone("UTC"),
            )),
        ),
        (
            "s",
            col(std::sync::Arc::new(StringArray::from(vec![
                Some("x"),
                Some(""),
                None,
            ]))),
        ),
    ])
    .unwrap();
    let path = tmp.path().join("all.parquet");
    let mut writer = parquet::arrow::ArrowWriter::try_new(
        fs::File::create(&path).unwrap(),
        batch.schema(),
        None,
    )
    .unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let spec = ParseSpec::from_json(&json!({
        "spec": 1, "format": "parquet", "delimiter": null, "header": null,
        "nan": "missing", "inf": "missing", "encoding": "utf-8",
        "columns": [
            {"name": "k", "type": "str", "missing": []},
            {"name": "i", "type": "int", "missing": []},
            {"name": "b", "type": "bool", "missing": []},
            {"name": "d", "type": "date", "missing": []},
            {"name": "t", "type": "datetime", "missing": []},
            {"name": "s", "type": "str", "missing": []}
        ],
        "key": ["k"]
    }))
    .unwrap();
    let rows = typed_rows(&parse(&path, &spec, &st).unwrap(), &spec).unwrap();
    let int = |n: i64| TypedValue::Int(n.into());
    let date = |days: i64| TypedValue::Date(Date::from_days(days).unwrap());
    let instant = |nanos: i64| TypedValue::DateTime(DateTime::from_epoch_nanos(nanos).unwrap());
    let text = |t: &str| TypedValue::Str(t.to_owned());
    let missing = TypedValue::Missing;
    assert_eq!(
        rows,
        vec![
            vec![
                text("a"),
                int(-7),
                TypedValue::Bool(true),
                date(0),
                missing.clone(),
                text("x")
            ],
            vec![
                text("b"),
                missing.clone(),
                TypedValue::Bool(false),
                missing.clone(),
                instant(1_500_000_000),
                text("")
            ],
            vec![
                text("c"),
                int(9),
                missing.clone(),
                date(19_700),
                instant(0),
                missing
            ],
        ]
    );
}

#[test]
fn pdf_pages_image_panels_and_the_e3301_refusal() {
    let root = fixtures();
    assert_eq!(
        tm_files::pdf::page_count(&root.join("figure.pdf")).unwrap(),
        2
    );
    assert_eq!(
        tm_files::pdf::page_count(&root.join("de.tsv"))
            .unwrap_err()
            .catalog_code(),
        Some(Code::E3302)
    );
    assert!(tm_files::image::is_image(&root.join("figure.png")).unwrap());
    assert!(!tm_files::image::is_image(&root.join("de.tsv")).unwrap());
    assert!(!tm_files::image::is_image(&root.join("figure.pdf")).unwrap());
    let state = State {
        level: Level::Registered,
        is_input: true,
        retired: false,
        removable: false,
        latest: Some(Kept::No),
    };
    let v = VersionHandle::parse("F5@v1").unwrap();
    let ev = tm_files::image::set_panels(state, &v, true, &["A".into(), "B".into()]).unwrap();
    assert_eq!(ev.get("panels"), Some(&json!(["A", "B"])));
    assert_eq!(
        tm_files::image::set_panels(state, &v, false, &["A".into()])
            .unwrap_err()
            .catalog_code(),
        Some(Code::E3301)
    );
    assert_eq!(
        tm_files::image::set_panels(
            State {
                latest: None,
                ..state
            },
            &v,
            true,
            &["A".into()]
        )
        .unwrap_err()
        .catalog_code(),
        Some(Code::E3201)
    );
}

#[test]
fn both_checksum_forms_on_the_fixture_tables() {
    let root = fixtures();
    let hs = HashSettings::default();
    let entries: Vec<Entry> = ["de.tsv", "samples.tsv", "counts.tsv"]
        .iter()
        .map(|n| Entry {
            name: (*n).to_owned(),
            path: root.join(n),
            fingerprint: Candidate::of_file(&root.join(n), &hs).unwrap().fingerprint,
        })
        .collect();
    let hex = |fp: &EventId| fp.as_str()[7..].to_owned();
    let mut gnu = String::new();
    for e in &entries {
        let _ = writeln!(gnu, "{}  {}", hex(&e.fingerprint), e.name);
    }
    let lines = parse_checksums(&gnu).unwrap();
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().all(|l| l.algorithm == Algorithm::Sha256));
    let c = compare(&lines, &entries).unwrap();
    assert!(c.matched, "{c:?}");
    let ev = c
        .event(FileHandle(1), &VersionHandle::parse("F1@v1").unwrap())
        .unwrap();
    assert_eq!(ev.get("algorithm"), Some(&json!("sha256")));
    let mut bsd = String::new();
    for e in &entries {
        let _ = writeln!(bsd, "SHA256 ({}) = {}", e.name, hex(&e.fingerprint));
    }
    let c2 = compare(&parse_checksums(&bsd).unwrap(), &entries).unwrap();
    assert!(c2.matched);
    // One wrong digest and one unknown name are the mismatches.
    let mut wrong = gnu.replace(&hex(&entries[0].fingerprint), &"0".repeat(64));
    let _ = writeln!(wrong, "{}  missing.tsv", "1".repeat(64));
    let c3 = compare(&parse_checksums(&wrong).unwrap(), &entries).unwrap();
    assert_eq!(c3.mismatches, ["de.tsv", "missing.tsv"]);
    assert_eq!(c3.refusal().unwrap().catalog_code(), Some(Code::E3004));
    // An md5sum list with one wrong digest reports that path.
    let mut md5_list = String::new();
    for (i, e) in entries.iter().enumerate() {
        let digest = if i == 1 {
            "0".repeat(32)
        } else {
            md5_hex(&e.path).unwrap()
        };
        let _ = writeln!(md5_list, "{digest}  {}", e.name);
    }
    let md5 = parse_checksums(&md5_list).unwrap();
    assert!(md5.iter().all(|l| l.algorithm == Algorithm::Md5));
    // Mixed algorithms are refused at the first line of the other one,
    // numbered as in the file (the comment and blank line count).
    let mixed = format!(
        "# provider list\n\n{}  {}\n{}  {}\n",
        hex(&entries[0].fingerprint),
        entries[0].name,
        md5_hex(&entries[1].path).unwrap(),
        entries[1].name
    );
    let err = compare(&parse_checksums(&mixed).unwrap(), &entries).unwrap_err();
    assert_eq!(err.catalog_code(), Some(Code::E3006));
    assert!(err.to_string().contains("line 4"), "{err}");
    let c4 = compare(&md5, &entries).unwrap();
    assert_eq!(c4.algorithm, Algorithm::Md5);
    assert_eq!(c4.mismatches, ["samples.tsv"]);
    assert_eq!(
        c4.event(FileHandle(2), &VersionHandle::parse("F2@v1").unwrap())
            .unwrap()
            .get("algorithm"),
        Some(&json!("md5"))
    );
}

// ------------------------------------------------------------------ fold

const SCHEMA_11_17: &str = "
CREATE TABLE events (id TEXT PRIMARY KEY, chain TEXT NOT NULL, seq INTEGER NOT NULL, type TEXT NOT NULL,
  segment INTEGER NOT NULL, offset INTEGER NOT NULL, at TEXT NOT NULL);
CREATE TABLE files (file TEXT PRIMARY KEY, kind TEXT NOT NULL, path TEXT NOT NULL, title TEXT, description TEXT,
  source TEXT, level TEXT NOT NULL, retired INTEGER NOT NULL DEFAULT 0, restored INTEGER NOT NULL DEFAULT 0,
  removable INTEGER NOT NULL DEFAULT 0, agent_denied INTEGER NOT NULL DEFAULT 0, registered_event TEXT);
CREATE INDEX files_path ON files(path);
CREATE TABLE file_versions (version TEXT PRIMARY KEY, file TEXT NOT NULL, n INTEGER NOT NULL, fingerprint TEXT NOT NULL,
  origin_kind TEXT NOT NULL, origin_run TEXT, content_label TEXT, size INTEGER, kept_object TEXT,
  fingerprint_only INTEGER NOT NULL DEFAULT 0, decompressed_fingerprint TEXT, event_id TEXT NOT NULL);
CREATE INDEX file_versions_file ON file_versions(file, n);
CREATE TABLE parse_specs (file TEXT PRIMARY KEY, spec TEXT NOT NULL, spec_fingerprint TEXT NOT NULL, event_id TEXT NOT NULL);
CREATE TABLE panels (version TEXT NOT NULL, name TEXT NOT NULL, PRIMARY KEY (version, name));
";

fn line(seq: u64, prev: &EventId, ev: &KnownEvent) -> Line {
    let head = envelope::Head {
        chain: "main".into(),
        seq,
        prev: prev.clone(),
        at: "2026-11-12T12:00:00Z".into(),
        actor: Actor {
            kind: ActorKind::Owner,
            id: "tim".into(),
        },
        src: Some(Source {
            source: SourceKind::Cli,
            tty: true,
            harness_env: false,
            confirmed_by: None,
        }),
        batch: Some(1),
        epoch: Some(1),
    };
    let (text, _) = envelope::write_line(&head, ev).unwrap();
    envelope::read_line(&text).unwrap()
}

#[test]
fn the_fold_writes_the_four_tables_and_is_idempotent() {
    let root = fixtures();
    let hs = HashSettings::default();
    // The events of a small history over the fixture files.
    let (de, reg) = Identity::register(FileHandle(1), "de.tsv", &registration("DE table")).unwrap();
    let cand = Candidate::of_file(&root.join("de.tsv"), &hs).unwrap();
    let (v1, added) = Version::next(
        FileHandle(1),
        None,
        &cand,
        Origin::Registered,
        Equivalence::Different,
    )
    .unwrap()
    .unwrap();
    let de_spec = spec("de");
    let spec_set = KnownEvent::new(
        EventType::FileParseSpecSet,
        &json!({"file": "F1", "spec": de_spec.to_json(), "spec_fingerprint": de_spec.fingerprint().as_str()}),
    )
    .unwrap();
    let state = State {
        level: Level::Registered,
        is_input: true,
        retired: false,
        removable: false,
        latest: Some(Kept::No),
    };
    let (_, kept) = v1
        .kept(state, &v1.fingerprint, 321, KeepReason::Owner, true)
        .unwrap();
    let (_, renamed) = de.rename("tables/de.tsv").unwrap();
    let (_, removable) = de.mark_removable().unwrap();
    let (_, restored) = Identity {
        retired: true,
        ..de.clone()
    }
    .restore()
    .unwrap();
    let (_, png) =
        Identity::register(FileHandle(5), "figure.png", &registration("Figure")).unwrap();
    let pcand = Candidate::of_file(&root.join("figure.png"), &hs).unwrap();
    let (_, padded) = Version::next(
        FileHandle(5),
        None,
        &pcand,
        Origin::Registered,
        Equivalence::Different,
    )
    .unwrap()
    .unwrap();
    let panels = tm_files::image::set_panels(
        state,
        &VersionHandle::parse("F5@v1").unwrap(),
        true,
        &["A".into(), "B".into()],
    )
    .unwrap();
    let panels2 = tm_files::image::set_panels(
        state,
        &VersionHandle::parse("F5@v1").unwrap(),
        true,
        &["B".into(), "C".into()],
    )
    .unwrap();
    // A .gz input: its tv 2 body carries the decompressed fingerprint.
    let tmp = tempfile::tempdir().unwrap();
    let gz_path = tmp.path().join("de.tsv.gz");
    {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&fs::read(root.join("de.tsv")).unwrap())
            .unwrap();
        fs::write(&gz_path, enc.finish().unwrap()).unwrap();
    }
    let (_, gz_reg) =
        Identity::register(FileHandle(7), "de.tsv.gz", &registration("DE, gzipped")).unwrap();
    let gz_cand = Candidate::of_file(&gz_path, &hs).unwrap();
    let (_, gz_added) = Version::next(
        FileHandle(7),
        None,
        &gz_cand,
        Origin::Registered,
        Equivalence::Different,
    )
    .unwrap()
    .unwrap();
    let events = [
        reg, added, spec_set, kept, renamed, removable, restored, png, padded, panels, panels2,
        gz_reg, gz_added,
    ];
    let mut prev = genesis("main", "p-fixture");
    let mut lines = Vec::new();
    for (i, ev) in events.iter().enumerate() {
        let l = line(i as u64 + 1, &prev, ev);
        prev = l.id.clone();
        lines.push(l);
    }

    let mut index = Index::in_memory().unwrap();
    index.execute_batch(SCHEMA_11_17).unwrap();
    let mut tx = index.begin().unwrap();
    for l in &lines {
        tm_files::fold::fold(&mut tx, l).unwrap();
        tx.execute(
            "INSERT INTO events (id, chain, seq, type, segment, offset, at) VALUES (?, 'main', ?, ?, 1, 0, '2026-11-12T12:00:00Z')",
            &[
                Param::from(l.id.as_str()),
                Param::from(l.envelope["seq"].as_u64().unwrap()),
                Param::from(l.envelope["type"].as_str().unwrap()),
            ],
        )
        .unwrap();
    }
    let files = tx
        .query_rows(
            "SELECT file, path, title, level, removable, retired, restored FROM files ORDER BY file",
            &[],
        )
        .unwrap();
    assert_eq!(files.len(), 3);
    assert_eq!(files[0].text(0), Some("F1"));
    assert_eq!(files[0].text(1), Some("tables/de.tsv"), "renamed");
    assert_eq!(files[0].text(2), Some("DE table"));
    assert_eq!(files[0].text(3), Some("registered"));
    assert_eq!(files[0].int(4), Some(1), "removable");
    assert_eq!(files[0].int(5), Some(0), "not retired after restore");
    assert_eq!(files[0].int(6), Some(1), "restored (item 51)");
    let versions = tx
        .query_rows("SELECT version, n, fingerprint, origin_kind, content_label, kept_object, fingerprint_only, size, decompressed_fingerprint FROM file_versions ORDER BY version", &[])
        .unwrap();
    assert_eq!(versions.len(), 3);
    assert!(
        versions[0].get(8).is_null(),
        "a plain file has no decompressed fingerprint"
    );
    assert_eq!(versions[2].text(0), Some("F7@v1"));
    assert_eq!(
        versions[2].text(8),
        Some(cand.fingerprint.as_str()),
        "the .gz version's digest is de.tsv's fingerprint"
    );
    assert_eq!(versions[0].text(0), Some("F1@v1"));
    assert_eq!(versions[0].int(1), Some(1));
    assert_eq!(versions[0].text(2), Some(v1.fingerprint.as_str()));
    assert_eq!(versions[0].text(3), Some("registered"));
    assert!(
        versions[0].get(4).is_null(),
        "a first version has no content label"
    );
    assert_eq!(versions[0].text(5), Some(v1.fingerprint.as_str()), "kept");
    assert_eq!(versions[0].int(6), Some(1), "fingerprint only");
    assert_eq!(versions[0].int(7), Some(i64::try_from(cand.size).unwrap()));
    let specs = tx
        .query_rows("SELECT file, spec_fingerprint FROM parse_specs", &[])
        .unwrap();
    assert_eq!(specs.len(), 1);
    assert_eq!(specs[0].text(1), Some(de_spec.fingerprint().as_str()));
    let panels = tx
        .query_rows(
            "SELECT name FROM panels WHERE version = 'F5@v1' ORDER BY name",
            &[],
        )
        .unwrap();
    let names: Vec<&str> = panels.iter().filter_map(|r| r.text(0)).collect();
    assert_eq!(names, ["B", "C"], "panels_set replaces the list");
    // Folding the same lines again changes nothing: events already holds them.
    for l in &lines {
        tm_files::fold::fold(&mut tx, l).unwrap();
    }
    let again = tx
        .query_rows("SELECT COUNT(*) FROM file_versions", &[])
        .unwrap();
    assert_eq!(again[0].int(0), Some(3));
    tx.commit().unwrap();
}

/// The reader's behaviours the full review (2026-12-22) could only guess
/// at without the bundled engine, settled against it: a header with names
/// the spec does not use may repeat, collide in case or be empty; a path
/// may hold `DuckDB`'s glob characters and still names one file; a
/// compressed file is `E3102`, not a binder or I/O fault; a `.gz` whose
/// bytes are not gzip hashes without a decompressed fingerprint.
#[test]
fn header_oddities_glob_characters_and_compressed_names() {
    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let two = ParseSpec::from_json(&json!({
        "spec": 1, "format": "csv", "delimiter": ",", "header": true,
        "columns": [
            {"name": "id", "type": "str", "missing": []},
            {"name": "n", "type": "int", "missing": []}
        ],
        "key": ["id"], "nan": "missing", "inf": "missing", "encoding": "utf-8"
    }))
    .unwrap();
    let ids = |batch: &arrow::array::RecordBatch| -> Vec<String> {
        typed_rows(batch, &two)
            .unwrap()
            .iter()
            .map(|r| format!("{}={}", r[0].to_json()["v"], r[1].to_json()["v"]))
            .collect()
    };
    // Unused header names repeated, colliding in case, and empty (an R
    // export's unnamed row-name column); the spec's columns read by their
    // header positions. A repeated spec name is E3103 (11.7).
    fs::write(tmp.path().join("first.csv"), "id,n,n\na,1,2\n").unwrap();
    let e = parse(&tmp.path().join("first.csv"), &two, &st).unwrap_err();
    assert!(
        matches!(e, tm_files::Error::Format(ref f) if f.code == Code::E3103),
        "{e}"
    );
    for (name, header) in [
        ("dup.csv", "id,x,x,n"),
        ("case.csv", "id,x,X,n"),
        ("empty.csv", "id,,n"),
        ("empties.csv", "id,,,n"),
    ] {
        let width = header.split(',').count();
        let cells: Vec<String> = (0..width).map(|i| (i + 10).to_string()).collect();
        let mut row = cells.clone();
        row[0] = "a".into();
        let n_at = header.split(',').position(|h| h == "n").unwrap();
        fs::write(
            tmp.path().join(name),
            format!("{header}\n{}\n", row.join(",")),
        )
        .unwrap();
        let batch =
            parse(&tmp.path().join(name), &two, &st).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            ids(&batch),
            [format!("\"a\"=\"{}\"", cells[n_at])],
            "{name}"
        );
    }
    // Glob characters in the path name that file alone, even beside files
    // the pattern would match.
    for name in [
        "a?b.csv", "a*b.csv", "a[1].csv", "axb.csv", "a1.csv", "ab.csv", "a{b}.csv",
    ] {
        fs::write(tmp.path().join(name), format!("id,n\n{name},1\n")).unwrap();
    }
    for name in ["a?b.csv", "a*b.csv", "a[1].csv", "a{b}.csv"] {
        let batch =
            parse(&tmp.path().join(name), &two, &st).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(ids(&batch), [format!("\"{name}\"=\"1\"")], "{name}");
    }
    // A gzip-compressed table and a plain file under a .gz name are both
    // E3102 naming the path, not an engine fault.
    let gz = tmp.path().join("t.csv.gz");
    let mut enc = GzEncoder::new(fs::File::create(&gz).unwrap(), Compression::default());
    enc.write_all(b"id,n\na,1\n").unwrap();
    enc.finish().unwrap();
    let plain = tmp.path().join("plain.csv.gz");
    fs::write(&plain, "id,n\na,1\n").unwrap();
    for path in [&gz, &plain] {
        let e = parse(path, &two, &st).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E3102), "{e}");
        assert!(e.to_string().contains("compressed"), "{e}");
    }
    // The candidate of a .gz that is gzip carries the decompressed
    // fingerprint; one whose bytes are not gzip carries none and still
    // hashes, so a scan over it goes on.
    let hs = HashSettings::default();
    let c = Candidate::of_file(&gz, &hs).unwrap();
    assert_eq!(
        c.decompressed,
        Some(decompressed_fingerprint(&gz, &hs).unwrap())
    );
    let c = Candidate::of_file(&plain, &hs).unwrap();
    assert_eq!(c.decompressed, None);
    assert_eq!(c.size, 9);
}

/// A Parquet string column the writer dictionary-encoded (pandas'
/// categoricals, pyarrow's `dictionary` type) reads as `str` (item 47),
/// through its values' type.
#[test]
fn a_dictionary_encoded_parquet_column_reads_as_its_values() {
    use std::sync::Arc;

    use arrow::array::{
        ArrayRef, DictionaryArray, Int32Array, Int64Array, RecordBatch, StringArray,
    };
    use arrow::datatypes::{Field, Int32Type, Schema};

    let tmp = tempfile::tempdir().unwrap();
    let st = settings(tmp.path());
    let path = tmp.path().join("dict.parquet");
    let dict: DictionaryArray<Int32Type> = DictionaryArray::try_new(
        Int32Array::from(vec![Some(0), Some(1), None]),
        Arc::new(StringArray::from(vec!["a", "b"])),
    )
    .unwrap();
    let schema = Arc::new(Schema::new(vec![
        Field::new(
            "id",
            DataType::Dictionary(Box::new(DataType::Int32), Box::new(DataType::Utf8)),
            true,
        ),
        Field::new("n", DataType::Int64, true),
    ]));
    let n = Arc::new(Int64Array::from(vec![1, 2, 3])) as ArrayRef;
    let batch = RecordBatch::try_new(schema.clone(), vec![Arc::new(dict) as ArrayRef, n]).unwrap();
    let mut writer =
        parquet::arrow::ArrowWriter::try_new(fs::File::create(&path).unwrap(), schema, None)
            .unwrap();
    writer.write(&batch).unwrap();
    writer.close().unwrap();
    let pq = ParseSpec::from_json(&json!({
        "spec": 1, "format": "parquet", "delimiter": null, "header": null,
        "columns": [
            {"name": "id", "type": "str", "missing": []},
            {"name": "n", "type": "int", "missing": []}
        ],
        "key": ["n"], "nan": "missing", "inf": "missing", "encoding": "utf-8"
    }))
    .unwrap();
    let rows = typed_rows(&parse(&path, &pq, &st).unwrap(), &pq).unwrap();
    assert_eq!(
        rows,
        [
            vec![s("a"), TypedValue::Int(1.into())],
            vec![s("b"), TypedValue::Int(2.into())],
            vec![TypedValue::Missing, TypedValue::Int(3.into())],
        ]
    );
}

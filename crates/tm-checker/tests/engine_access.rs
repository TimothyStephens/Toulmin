//! The Checker's engine reads registered Arrow tables alone: a query that
//! names a file is refused (`enable_external_access` off; full review of
//! 2026-12-22, "Possible issues": external file access on in the Checker
//! engine).

use tm_checker::engine::CheckEngine;
use tm_duckdb::EngineSettings;

#[test]
fn the_checker_engine_reads_no_files() {
    let tmp = tempfile::tempdir().unwrap();
    // Outside the engine's temp directory, which stays readable for spills.
    let elsewhere = tempfile::tempdir().unwrap();
    let csv = elsewhere.path().join("t.csv");
    std::fs::write(&csv, "a\n1\n").unwrap();
    let settings = EngineSettings {
        temp_directory: tmp.path().to_string_lossy().into_owned(),
        ..EngineSettings::default()
    };
    let engine = CheckEngine::open(&settings).unwrap();
    let sql = format!("SELECT * FROM read_csv('{}')", csv.display());
    let e = engine.query(&sql).unwrap_err();
    assert!(
        e.to_string().contains("disabled by configuration"),
        "the read is refused by the engine's configuration, not by the file; got {e}"
    );
    let e = engine
        .query("SELECT * FROM read_parquet('https://example.invalid/t.parquet')")
        .unwrap_err();
    assert!(
        e.to_string().contains("external") || e.to_string().contains("disabled"),
        "{e}"
    );
    // The engine still answers over values.
    let b = engine.query("SELECT 1 + 1 AS two").unwrap();
    assert_eq!(b.num_rows(), 1);
}

//! Owner rulings of 2026-11-24 (after ruling 56): an `int` of more than
//! 4,300 digits, the Python int-string limit, is read and written exactly;
//! ruling 57: an `int` result past `Emax` 6144 is `E5002`.
//! Each case under `tests/cases/` has an `expected.json` that is the Python
//! reference checker's output, which CI's checker loop also compares, so
//! passing here means both implementations give the same values, verdict,
//! and hashes.
//!
//! - `int_literal_6145_digits`: `i + 9…9` (6,145 nines), an in-range `INT`
//!   literal; `y` for `i` = 0 is 10^6145 - 1, the largest `int` result.
//! - `int_result_past_emax`: the same expression with `i` = 1, whose `y`
//!   would be 10^6145 (6,146 digits): `E5002` at `/ops/0/expr`.
//! - `int_expected_6145_digits`: a `value` assertion whose `expected` is
//!   the 6,145-digit `int` 10^6144; holds.
//!
//! The directory also holds `header_decomposed_name` (owner ruling of
//! 2026-12-23 on full review row 88; 11.7): a CSV whose header writes
//! `café` decomposed, under a spec naming it in NFC; the header's names
//! are read in NFC, so the column is found and the count holds.
//!
//! And `quote_then_text` (owner ruling of 2026-12-23 on full review row
//! 73; D29): a CSV cell `"1"5`, text after its closing quote. The bundled
//! `DuckDB` refuses it, so the Python reference reads strictly and both give
//! `E3102` rather than the text `15`.

mod common;

use std::path::Path;

use common::case;

fn cases_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases")
}

#[test]
fn every_big_int_case_matches_the_reference() {
    let dirs = case::case_dirs(&cases_root());
    assert_eq!(dirs.len(), 5, "{dirs:?}");
    for dir in &dirs {
        let (got, _) = case::run_case(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        let expected = case::expected(dir).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(got, expected, "{}", dir.display());
    }
}

#[test]
fn int_literal_of_6145_digits_gives_the_largest_int() {
    let (got, _) = case::run_case(&cases_root().join("int_literal_6145_digits"))
        .unwrap_or_else(|e| panic!("{e}"));
    let y = &got["final_rows"][0]["y"];
    assert_eq!(y["t"], "int");
    assert_eq!(y["v"].as_str(), Some("9".repeat(6145).as_str()));
}

#[test]
fn int_result_of_6146_digits_is_overflow() {
    let (got, _) = case::run_case(&cases_root().join("int_result_past_emax"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(got["verdict"], "error");
    assert_eq!(got["error"]["code"], "E5002");
    assert_eq!(got["error"]["field"], "/ops/0/expr");
}

#[test]
fn int_expected_of_6145_digits_holds() {
    let (got, _) = case::run_case(&cases_root().join("int_expected_6145_digits"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(got["verdict"], "holds");
}

#[test]
fn a_decomposed_header_name_matches_its_nfc_column() {
    let (got, _) = case::run_case(&cases_root().join("header_decomposed_name"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(got["verdict"], "holds", "{got}");
}

#[test]
fn a_field_with_text_after_its_closing_quote_is_e3102() {
    let (got, _) =
        case::run_case(&cases_root().join("quote_then_text")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(got["verdict"], "error", "{got}");
    assert_eq!(got["error"]["code"], "E3102", "{got}");
}

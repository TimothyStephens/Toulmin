//! The Verification Plan's error-code diff (item 86): after the other
//! suites ran with `TM_ERROR_LOG` set (`cargo test --workspace --locked
//! --no-fail-fast`, so one failing binary does not leave later crates'
//! codes unproduced), every gate A code of the catalog appears in that
//! file; a code never produced fails the test. No code is exempt and this
//! file holds no list of its own (the Error codes row names the two codes
//! with no CLI path and the tests that produce them). Skipped with a
//! notice when the variable is unset, since the log is written by the
//! other suites, not by this one.

#![allow(clippy::unwrap_used, reason = "a test")]

use std::collections::BTreeSet;

use tm_core::Code;

#[test]
fn every_gate_a_code_was_produced() {
    let Some(path) = std::env::var_os("TM_ERROR_LOG") else {
        eprintln!(
            "error_codes: TM_ERROR_LOG is unset; nothing to diff (CI sets it and runs this after the other suites)"
        );
        return;
    };
    let log = std::fs::read_to_string(&path).unwrap_or_default();
    let produced: BTreeSet<&str> = log
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let gate_a: Vec<&str> = Code::ALL
        .iter()
        .filter(|c| c.gate() == tm_core::Gate::A)
        .map(|c| c.as_str())
        .collect();
    let missing: Vec<&str> = gate_a
        .iter()
        .copied()
        .filter(|c| !produced.contains(c))
        .collect();
    assert!(
        missing.is_empty(),
        "looked for every gate A code in {}; {} of {} were never produced by any test (did every suite run, with --no-fail-fast?): {missing:?}",
        path.to_string_lossy(),
        missing.len(),
        gate_a.len()
    );
}

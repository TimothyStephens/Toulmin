//! The Verification Plan's error-code diff (item 86): after the other
//! suites ran with `TM_ERROR_LOG` set (`cargo test --workspace --locked
//! --no-fail-fast`, so one failing binary does not leave later crates'
//! codes unproduced), every gate A code of the catalog appears in that
//! file; a code never produced fails the test. This file holds no list of
//! its own: the codes the Error codes row names as not produced by any
//! test, each with its reason, are read from that row of the design text
//! (`E5001` as of 2026-12-03), and a named code that is not a gate A
//! catalog code fails the test. Skipped with a notice when the variable is
//! unset, since the log is written by the other suites, not by this one.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "a test")]

use std::collections::BTreeSet;
use std::path::Path;

use tm_core::Code;

/// The codes the Verification Plan's Error codes row names after
/// "Not produced by any test:", up to the end of that sentence.
fn named_as_not_produced() -> BTreeSet<String> {
    let design =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/toulmin_v1_design.md");
    let text = std::fs::read_to_string(&design)
        .unwrap_or_else(|e| panic!("looked for the design at {}: {e}", design.display()));
    let row = text
        .lines()
        .find(|l| l.starts_with("| Error codes |"))
        .expect("the Verification Plan's Error codes row");
    let marker = "Not produced by any test:";
    let Some(at) = row.find(marker) else {
        return BTreeSet::new();
    };
    let sentence = row[at + marker.len()..].split('.').next().unwrap_or("");
    sentence
        .split('`')
        .filter(|t| {
            t.len() == 5 && t.starts_with('E') && t[1..].bytes().all(|b| b.is_ascii_digit())
        })
        .map(str::to_owned)
        .collect()
}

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
    let named = named_as_not_produced();
    for n in &named {
        assert!(
            gate_a.contains(&n.as_str()),
            "the Error codes row names {n} as not produced by any test, but it is not a gate A catalog code; named {named:?}"
        );
    }
    let missing: Vec<&str> = gate_a
        .iter()
        .copied()
        .filter(|c| !produced.contains(c) && !named.contains(*c))
        .collect();
    assert!(
        missing.is_empty(),
        "looked for every gate A code in {}; {} of {} were never produced by any test (did every suite run, with --no-fail-fast?): {missing:?}; the Error codes row names {named:?} as not produced, with the reason",
        path.to_string_lossy(),
        missing.len(),
        gate_a.len()
    );
}

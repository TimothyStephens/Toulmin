//! The Verification Plan's error-code diff (item 86): after the other
//! suites ran with `TM_ERROR_LOG` set (`cargo test --workspace --locked
//! --no-fail-fast`, so one failing binary does not leave later crates'
//! codes unproduced), every gate A code of the catalog appears in that
//! file; a code never produced fails the test. This file holds no list of
//! its own: the codes the Error codes row names as not produced by any
//! test are read from that row's bracketed list, which must be present;
//! a named code that is not a gate A catalog code, or that a test did
//! produce, fails the test.
//!
//! The diff is not part of the workspace run (owner ruling, 2026-12-04):
//! `cargo test --workspace` runs the test binaries in package order and
//! reaches this one before `tm-core`, `tm-files`, `tm-formats`, and
//! `tm-record` have written their codes, so the test is `#[ignore]`d and
//! CI runs it as its own step afterwards, `cargo test -p tm-cli --test
//! error_codes --locked -- --ignored`, with the same `TM_ERROR_LOG`. Run
//! that way it fails when the variable is unset, the log is missing or
//! empty, a line of the log is not exactly one code (`^E[0-9]{4}$`; a line
//! joined from two appends would hide the codes in it), or the log lacks a
//! gate A code.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "a test")]

use std::collections::BTreeSet;
use std::path::Path;

use tm_core::Code;

/// True when `s` is exactly one code's form, `E` and four digits
/// (`^E[0-9]{4}$`).
fn is_one_code(s: &str) -> bool {
    s.len() == 5 && s.starts_with('E') && s[1..].bytes().all(|b| b.is_ascii_digit())
}

/// The codes the Verification Plan's Error codes row names in the
/// bracketed list after "Not produced by any test:", parsed exactly: the
/// list is required (an empty `[]` exempts nothing), it is closed by `]`,
/// and every entry is a backticked `E<nnnn>` code; anything else fails
/// the test, so a rewording of the row's prose can neither widen nor
/// silently drop the exemptions.
fn named_as_not_produced() -> BTreeSet<String> {
    let design =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/design/toulmin_v1_design.md");
    let text = std::fs::read_to_string(&design)
        .unwrap_or_else(|e| panic!("looked for the design at {}: {e}", design.display()));
    let row = text
        .lines()
        .find(|l| l.starts_with("| Error codes |"))
        .expect("the Verification Plan's Error codes row");
    let marker = "Not produced by any test: [";
    let at = row.find(marker).unwrap_or_else(|| {
        panic!(
            "looked for the exemption list `{marker}...]` in the Error codes row; the row has none (an empty list `[]` is how the row exempts nothing)"
        )
    });
    let rest = &row[at + marker.len()..];
    let end = rest.find(']').unwrap_or_else(|| {
        panic!("looked for the `]` closing the Error codes row's exemption list; got {rest:?}")
    });
    let list = rest[..end].trim();
    if list.is_empty() {
        return BTreeSet::new();
    }
    list.split(',')
        .map(|entry| {
            let code = entry.trim().trim_matches('`');
            assert!(
                is_one_code(code)
                    && entry.trim().starts_with('`')
                    && entry.trim().ends_with('`'),
                "looked for a backticked `E<nnnn>` code in the Error codes row's exemption list; got {entry:?} in [{list}]"
            );
            code.to_owned()
        })
        .collect()
}

/// The row's exemption list parses on its own, without the log: every
/// named code is a gate A catalog code. Runs in the workspace suite, so a
/// malformed list fails before CI's ignored diff does.
#[test]
fn the_error_codes_row_names_a_parsable_exemption_list_of_gate_a_codes() {
    let named = named_as_not_produced();
    let gate_a: Vec<&str> = Code::ALL
        .iter()
        .filter(|c| c.gate() == tm_core::Gate::A)
        .map(|c| c.as_str())
        .collect();
    for n in &named {
        assert!(
            gate_a.contains(&n.as_str()),
            "the Error codes row names {n} as not produced by any test, but it is not a gate A catalog code; named {named:?}"
        );
    }
}

#[test]
#[ignore = "the error-code diff is not part of the workspace run, which reaches tm-cli's test binaries before the later crates' suites have written TM_ERROR_LOG; CI runs it afterwards with `-- --ignored` and the same variable (Verification Plan, Error codes row)"]
fn every_gate_a_code_was_produced() {
    let path = std::env::var_os("TM_ERROR_LOG").unwrap_or_else(|| {
        panic!(
            "TM_ERROR_LOG is unset; set it, run the suites with it (cargo test --workspace --locked --no-fail-fast), then run this test with -- --ignored"
        )
    });
    let log = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "looked for the error log at {}; it does not read: {e} (did the suites run with TM_ERROR_LOG set to this path?)",
            path.to_string_lossy()
        )
    });
    let not_one_code: Vec<(usize, &str)> = log
        .lines()
        .enumerate()
        .filter(|(_, line)| !is_one_code(line))
        .map(|(i, line)| (i + 1, line))
        .collect();
    assert!(
        not_one_code.is_empty(),
        "looked for exactly one code (`^E[0-9]{{4}}$`) on every line of the error log at {}; {} lines are not, as (line number, line): {not_one_code:?} (a line joined from two appends hides the codes in it)",
        path.to_string_lossy(),
        not_one_code.len()
    );
    let produced: BTreeSet<&str> = log.lines().collect();
    assert!(
        !produced.is_empty(),
        "the error log at {} is empty: no suite wrote a code to it (did the suites run with TM_ERROR_LOG set to this path?)",
        path.to_string_lossy()
    );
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
        assert!(
            !produced.contains(n.as_str()),
            "the Error codes row names {n} as not produced by any test, but the log at {} holds it: a test produces it now, so the exemption is stale and comes out of the row's list; named {named:?}",
            path.to_string_lossy()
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

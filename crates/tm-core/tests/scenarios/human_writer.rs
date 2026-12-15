//! CUJ 6: a human writer adds a claim. The owner writes `steps.json`
//! (filter, sort, take with the key as tie-breaker) and an assertion
//! (`rank` of `G05` equals 5), writes the span, and runs `tm claim add`
//! with `--ref C1` as the expected ref: the CLI allocates `C1`, writes the
//! claim into the main chain, runs both checks, stores the verdict with its
//! SQL and versions, and prints the verdict and the per-step row counts; a
//! missing required choice (no tie rule on a rank) is refused with the field
//! named; the span scanner finds `ref=C1` in `report.md`.

use std::path::Path;

use serde_json::json;
use tm_core::Code;
use tm_core::api::{ClaimRef, Kind};
use tm_core::ops::claim_add;

use crate::common::Fx;

#[test]
fn a_human_writer_adds_a_quantitative_claim_and_sees_the_verdict() {
    let mut fx = Fx::registered();
    let args = fx.claim_args(1);
    assert_eq!(args.expected_ref, Some(ClaimRef::parse("C1").unwrap()));
    let added = claim_add::add(&mut fx.core, &fx.cap, &args)
        .expect("tm claim add")
        .into_added()
        .expect("no keep asked for confirmation");
    assert_eq!(
        added.claim_ref.to_string(),
        "C1",
        "the allocated ref is the expected one"
    );
    assert_eq!(added.spans, 1, "the span scanner found ref=C1 in report.md");
    let body = added.check.event.body();
    assert_eq!(body["evidence"]["outcome"], "holds", "{body:?}");
    assert_eq!(body["assertion"]["outcome"], "holds", "{body:?}");
    assert_eq!(
        body["assertion"]["observed"],
        json!({"position": 5}),
        "G05 is fifth; {body:?}"
    );
    let counts: Vec<u64> = body["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["rows_out"].as_u64().unwrap())
        .collect();
    assert_eq!(
        counts,
        [8, 8, 5],
        "filter 8 of 12, sort 8, take 5; {body:?}"
    );
    let run = added.check.run.as_ref().expect("the Checker ran");
    let per_step: Vec<u64> = run.steps.iter().map(|s| s.row_count).collect();
    assert_eq!(
        per_step,
        [12, 8, 8, 5],
        "step 0 then the three ops; {per_step:?}"
    );
    assert!(
        body["sql"].as_str().unwrap().contains("ORDER BY"),
        "the generated SQL is stored; {}",
        body["sql"]
    );
    for k in [
        "parse_specs",
        "translator",
        "duckdb",
        "extensions",
        "rules",
        "build",
    ] {
        assert!(
            body["versions"].get(k).is_some(),
            "the verdict's version block has {k}; {}",
            body["versions"]
        );
    }
    assert_eq!(
        body["against"],
        json!(["F1@v1"]),
        "the check read the cited table; {body:?}"
    );

    // A missing required choice: a rank without `ties` is refused with the
    // field named (E6002 at /ops/0/ties), before anything is written.
    let steps = fx.repo.join("no-ties.json");
    std::fs::write(
        &steps,
        json!({
            "steps": 1, "tables": {"de": "F1@v1"}, "from": "de",
            "ops": [{"op": "rank", "v": 1, "by": "padj", "dir": "asc", "missing": "last", "scope": "all"}]
        })
        .to_string(),
    )
    .unwrap();
    let e = claim_add::add(
        &mut fx.core,
        &fx.cap,
        &claim_add::Args {
            report: "report.md".into(),
            expected_ref: None,
            sentence: "G01 ranks first by padj".into(),
            cited: vec!["F1@v1".into()],
            steps_file: Some(steps),
            assert_file: Some(fx.repo.join("claims/1/assert.json")),
            kind: Kind::Quantitative,
            qualifiers: None,
            keep_confirmed: false,
        },
    )
    .unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E6002),
        "looked for E6002; got {e}"
    );
    assert_eq!(
        e.as_format().unwrap().field.as_deref(),
        Some("/ops/0/ties"),
        "the field is named; got {e}"
    );
    // A qualitative claim citing a whole file: no steps, no assertion, the
    // evidence check alone (7.2).
    let added = claim_add::add(
        &mut fx.core,
        &fx.cap,
        &claim_add::Args {
            report: "T1".into(),
            expected_ref: Some(ClaimRef::parse("C2").unwrap()),
            sentence: "Six samples were sequenced".into(),
            cited: vec!["F2@v1".into()],
            steps_file: None,
            assert_file: None,
            kind: Kind::Qualitative,
            qualifiers: None,
            keep_confirmed: false,
        },
    )
    .unwrap()
    .into_added()
    .expect("no keep asked for confirmation");
    let body = added.check.event.body();
    assert_eq!(body["evidence"]["outcome"], "holds", "{body:?}");
    assert!(
        body["assertion"].is_null(),
        "no system check beyond evidence; {body:?}"
    );
    assert!(added.check.run.is_none(), "the Checker did not run");
    assert!(
        Path::new(&fx.repo).join("report.md").is_file(),
        "the report is where the scanner reads it"
    );
}

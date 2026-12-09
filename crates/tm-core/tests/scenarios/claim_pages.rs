//! G3: each of the ten claim pages contains the cited-rows section (the
//! final step, every row of which comes from the key map), one description
//! per step, the "other claims citing these rows" section, and one analysis
//! tree node per cited version labeled with the registered input.

use crate::common::{Fx, has};

#[test]
fn every_claim_page_shows_the_rows_the_steps_and_the_tree() {
    let mut fx = Fx::with_claims();
    let out = fx.export("claim-pages");
    for n in 1..=10 {
        let args = fx.claim_args(n);
        let page = std::fs::read_to_string(out.join(format!("claims/C{n}.html"))).unwrap();
        let name = format!("claims/C{n}.html");
        has(
            &page,
            "<h2>Evidence</h2>",
            &format!("{name}: the evidence section"),
        );
        has(
            &page,
            "<h2>Other claims citing these rows</h2>",
            &format!("{name}: the citing-rows section"),
        );
        has(
            &page,
            "<h2>Analysis tree</h2>",
            &format!("{name}: the analysis tree"),
        );
        has(
            &page,
            "<h2>Verdict</h2>",
            &format!("{name}: the verdict section"),
        );
        // One tree per cited version, each with the registered input as its
        // only node (gate A), labeled with the file's path and title.
        for cited in &args.cited {
            let handle = cited.split('#').next().unwrap();
            let file = handle.split('@').next().unwrap();
            has(
                &page,
                &format!("<div class=\"tree\"><p>{handle}</p>"),
                &format!("{name}: a tree for {handle}"),
            );
            has(
                &page,
                &format!("registered input: <a href=\"../files/{file}.html\">"),
                &format!("{name}: the tree's node is the registered input {file}"),
            );
        }
        match args.kind {
            tm_core::api::Kind::Qualitative => {
                has(
                    &page,
                    "no system check",
                    &format!("{name}: a qualitative claim has no assertion check"),
                );
                assert!(
                    !page.contains("<summary>Step "),
                    "{name}: a qualitative claim shows no step tables; {}",
                    crate::common::excerpt(&page[page.find("<summary>Step ").unwrap_or(0)..])
                );
            }
            _ => {
                let ops = args
                    .steps_file
                    .as_ref()
                    .map(|p| {
                        let v: serde_json::Value =
                            serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
                        v["ops"].as_array().unwrap().len()
                    })
                    .unwrap_or(0);
                let summaries = page.matches("<summary>Step ").count();
                assert_eq!(
                    summaries,
                    ops + 1,
                    "{name}: step 0 and one collapsible step per op; found {summaries} for {ops} ops"
                );
                if ops == 0 {
                    has(
                        &page,
                        "Step 0: the cited rows",
                        &format!("{name}: with steps null, step 0 is the cited rows"),
                    );
                } else {
                    has(
                        &page,
                        "Step 0: the cited table before the first op",
                        &format!("{name}: step 0 is the cited table"),
                    );
                    // One 11.18.4 description per op, from the recorded verdict.
                    let descriptions = page.matches("</summary>\n<p>").count();
                    assert!(
                        descriptions >= ops,
                        "{name}: one description per op (step 0 may carry one too); found {descriptions} for {ops} ops"
                    );
                }
                has(
                    &page,
                    "<tr class=\"cited",
                    &format!("{name}: the final step's rows are shown as cited rows"),
                );
                has(
                    &page,
                    "Recomputed now: assertion",
                    &format!("{name}: the recomputed assertion check"),
                );
            }
        }
        has(
            &page,
            "id=\"tm-review\"",
            &format!("{name}: the review tick boxes' block"),
        );
    }
}

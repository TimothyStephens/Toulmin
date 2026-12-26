//! G3: each of the ten claim pages contains the cited-rows section (the
//! final step, every row of which comes from the key map), one description
//! per step, the "other claims citing these rows" section, and one analysis
//! tree node per cited version labeled with the registered input.

use std::path::Path;

use tm_core::ops::{report_add, settings_set};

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

/// Full review row 25: at `view.rows_per_page` 3 a claim page caps each
/// step table at three rows and states the true count, and lists a row the
/// assertion names beyond the cap as "row N of M" in a table of its own,
/// numbered and emphasized. C1's steps keep five rows (padj below 0.05,
/// by fold change, the first five) and its rank assertion names G05, the
/// fifth.
#[test]
fn a_claim_page_at_three_rows_per_page_shows_the_cap_and_the_row_beyond_it() {
    let mut fx = Fx::with_claims();
    settings_set::set(&mut fx.core, &fx.cap, "view.rows_per_page", &["3".into()]).unwrap();
    let out = fx.export("capped");
    let page = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
    has(&page, "capped at 3 rows", "the page states the cap");
    has(
        &page,
        "Step 0: the cited table before the first op: 12 rows (first 3 shown)",
        "step 0 states its true count and how many are shown",
    );
    has(
        &page,
        "Step 3: take: 5 rows (first 3 shown)",
        "the final step states its true count and how many are shown",
    );
    let heading = "<h3>Rows the assertion names beyond the cap</h3>";
    has(&page, heading, "the beyond-the-cap section");
    let beyond = &page[page.find(heading).unwrap_or(0)..];
    has(beyond, ": row 5 of 5</p>", "G05 is named as row 5 of 5");
    has(
        beyond,
        "<tr class=\"cited emphasized\"><td class=\"muted\">5</td>",
        "its table holds one cited, emphasized row numbered 5",
    );
    has(beyond, "G05", "the row is G05's");
}

/// Full review row 24 (owner ruling of 2026-12-23; 11.20): a report page
/// reads every claim, so a span in a second report that cites C1, a claim
/// added with the first report, links to C1's page and shows its two
/// outcomes instead of "no verdict".
#[test]
fn a_span_citing_a_claim_of_another_report_shows_its_verdict_and_link() {
    let mut fx = Fx::with_claims();
    std::fs::write(
        fx.repo.join("notes.md"),
        "# Notes\n\n[G05 has the fifth highest fold change among significant genes]{.claim ref=C1}.\n",
    )
    .unwrap();
    let added = report_add::add(&mut fx.core, &fx.cap, Path::new("notes.md")).unwrap();
    assert_eq!(added.spans, 1, "the second report holds one span");
    let out = fx.export("cross-report");
    let name = format!("reports/{}.html", added.report);
    let page = std::fs::read_to_string(out.join(&name)).unwrap();
    has(
        &page,
        "<a href=\"../claims/C1.html\">C1</a>",
        &format!("{name}: the span links to C1's page"),
    );
    has(
        &page,
        "<span class=\"verdict evidence holds\">holds</span>",
        &format!("{name}: C1's evidence outcome"),
    );
    has(
        &page,
        "<span class=\"verdict assertion holds\">holds</span>",
        &format!("{name}: C1's assertion outcome"),
    );
    assert!(
        !page.contains("no verdict"),
        "{name}: no span lacks its verdict; page opens: {}",
        crate::common::excerpt(&page)
    );
}

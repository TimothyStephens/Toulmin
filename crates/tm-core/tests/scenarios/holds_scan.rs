//! G1: a scripted scan of every page of the static view pairs each outcome
//! word with its check (the span's class names both, 11.20) and the claim
//! it belongs to, and asserts that no check shown as `holds` has another
//! outcome in the record: `not_checkable`, `error`, or `fails`. The scan
//! never looks for the bare word.

use std::collections::BTreeMap;

use tm_core::read::claims::{ListFilter, claims_list_json};

use crate::common::Fx;

/// Every `<span class="verdict <check> <outcome>">` in `html`, in order,
/// with the byte offset where it starts.
fn outcome_spans(html: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    let marker = "<span class=\"verdict ";
    let mut from = 0;
    while let Some(i) = html[from..].find(marker) {
        let at = from + i;
        let rest = &html[at + marker.len()..];
        let end = rest.find('"').unwrap();
        let mut parts = rest[..end].split(' ');
        let check = parts.next().unwrap().to_owned();
        let outcome = parts.next().unwrap_or("").to_owned();
        out.push((at, check, outcome));
        from = at + marker.len();
    }
    out
}

/// The ref of the claim a position on a listing page belongs to: the last
/// `claims/C<n>.html` link before it on the same table row.
fn ref_before(html: &str, at: usize) -> Option<String> {
    let row_start = html[..at].rfind("<tr")?;
    let row = &html[row_start..at];
    let link = row.rfind("claims/")?;
    let rest = &row[link + "claims/".len()..];
    let end = rest.find(".html")?;
    Some(rest[..end].to_owned())
}

#[test]
fn no_check_is_shown_as_holds_with_another_outcome_in_the_record() {
    let mut fx = Fx::with_claims();
    tm_core::ops::claim_review::review(
        &mut fx.core,
        &fx.cap,
        tm_core::api::ClaimRef::parse("C1").unwrap(),
        tm_core::api::ReviewOutcome::Confirmed,
        None,
    )
    .unwrap();
    // The record's outcomes per claim and check.
    let list = claims_list_json(&mut fx.core, &ListFilter::default()).unwrap();
    let mut recorded: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    for c in list.as_array().unwrap() {
        recorded.insert(
            c["ref"].as_str().unwrap().to_owned(),
            (
                c["verdict"]["evidence"].as_str().unwrap().to_owned(),
                c["verdict"]["assertion"].as_str().map(str::to_owned),
            ),
        );
    }
    assert_eq!(
        recorded["C2"].1.as_deref(),
        Some("fails"),
        "the fixture's one failing claim"
    );
    let out = fx.export("holds-scan");
    let mut pages = Vec::new();
    crate::static_view_parity_collect(&out, &mut pages);
    let mut paired = 0;
    for page in &pages {
        let html = std::fs::read_to_string(page).unwrap();
        let name = page
            .strip_prefix(&out)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let page_claim = name
            .strip_prefix("claims/")
            .and_then(|n| n.strip_suffix(".html"))
            .map(str::to_owned);
        for (at, check, outcome) in outcome_spans(&html) {
            assert!(
                matches!(check.as_str(), "evidence" | "assertion"),
                "{name}: an outcome span names its check; got class {check:?} {outcome:?}"
            );
            assert!(
                matches!(
                    outcome.as_str(),
                    "holds" | "fails" | "not-checkable" | "error"
                ),
                "{name}: an outcome span names its outcome; got {outcome:?}"
            );
            let claim = page_claim
                .clone()
                .or_else(|| ref_before(&html, at))
                .unwrap_or_else(|| {
                    panic!(
                        "{name}: looked for the claim an outcome at byte {at} belongs to; row {}",
                        crate::common::excerpt(&html[at.saturating_sub(200)..at])
                    )
                });
            let (evidence, assertion) = recorded
                .get(&claim)
                .unwrap_or_else(|| panic!("{name}: {claim} is not a recorded claim"));
            let in_record = if check == "evidence" {
                Some(evidence.as_str())
            } else {
                assertion.as_deref()
            };
            if outcome == "holds" {
                assert_eq!(
                    in_record,
                    Some("holds"),
                    "{name}: {claim}'s {check} is shown as holds but the record says {in_record:?}; {}",
                    crate::common::excerpt(&html[at..])
                );
            }
            paired += 1;
        }
    }
    // A listing of every claim shows one evidence span per claim and one
    // assertion span per claim whose record has an assertion outcome
    // (`outcome_html` renders no span for a check that did not run), so
    // the index and the report page, whose ten spans cite the ten claims,
    // each show exactly that many; every claim page shows at least its own.
    let listing: usize = recorded
        .values()
        .map(|(_, assertion)| 1 + usize::from(assertion.is_some()))
        .sum();
    assert_eq!(
        listing, 17,
        "ten evidence checks and seven assertions; got {recorded:?}"
    );
    let index = std::fs::read_to_string(out.join("index.html")).unwrap();
    assert_eq!(
        outcome_spans(&index).len(),
        listing,
        "the index shows every claim's checks once; {}",
        crate::common::excerpt(&index)
    );
    let report = std::fs::read_to_string(out.join("reports/T1.html")).unwrap();
    assert_eq!(
        outcome_spans(&report).len(),
        listing,
        "the report page shows every span's claim's checks once; {}",
        crate::common::excerpt(&report)
    );
    assert!(
        paired >= 3 * listing,
        "looked for the index's, the report page's, and the claim pages' own spans at least; paired only {paired}"
    );
    // The failing check is shown as fails wherever C2 appears.
    let c2_row = outcome_spans(&index)
        .into_iter()
        .filter(|(at, _, _)| ref_before(&index, *at).as_deref() == Some("C2"))
        .map(|(_, check, outcome)| format!("{check} {outcome}"))
        .collect::<Vec<_>>();
    assert!(
        c2_row.contains(&"assertion fails".to_owned()),
        "the index shows C2's assertion as fails; got {c2_row:?}"
    );
    assert!(
        !c2_row.contains(&"assertion holds".to_owned()),
        "the index never shows C2's assertion as holds; got {c2_row:?}"
    );
}

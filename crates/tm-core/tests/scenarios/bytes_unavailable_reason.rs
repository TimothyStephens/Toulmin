//! The clause the claim page shows beside an assertion the Checker did
//! not run, over real `claim.checked` bodies and real `files.show`
//! entries (11.20; 7.3; owner ruling F2, 2026-12-16): a fingerprint-only
//! version whose file is missing is named with its path and no `tm file
//! keep`; the same version differing on disk is named by no clause, since
//! 7.3's whole-file cell holds and the body records nothing of it; a kept
//! version whose file is gone serves the check from its object and has no
//! clause; a kept version whose object is gone too says to run the check
//! again.

use serde_json::{Map, Value};
use tm_core::api::ClaimRef;
use tm_core::ops::{claim_check, file_attrs};
use tm_core::read::claims::{
    BYTES_UNAVAILABLE, against_files, bytes_unavailable_reason, claims_show,
};
use tm_core::read::files::files_show;
use tm_formats::id::EventId;

use crate::common::Fx;

/// Re-check `claim_ref` and read the verdict body it recorded back
/// through `claims.show`.
fn recheck_body(fx: &mut Fx, claim_ref: &str) -> Map<String, Value> {
    let claim_ref = ClaimRef::parse(claim_ref).unwrap();
    let rechecked = claim_check::recheck(&mut fx.core, &fx.cap, claim_ref)
        .unwrap_or_else(|e| panic!("tm claim check {claim_ref}: {e}"));
    let show = claims_show(&mut fx.core, claim_ref, None).unwrap();
    let verdict = show["verdicts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["event"] == rechecked.event.as_str())
        .unwrap_or_else(|| panic!("claims.show lists the recorded check; {show}"));
    verdict["body"].as_object().unwrap().clone()
}

/// The reason as the claim page computes it: `files.show` for each file
/// the body's `against` names, then the pure function over both.
fn reason(fx: &mut Fx, body: &Map<String, Value>) -> Option<String> {
    let mut shows = Vec::new();
    for file in against_files(body) {
        shows.push(files_show(&mut fx.core, &file.to_string()).unwrap());
    }
    bytes_unavailable_reason(body, &shows)
}

/// `files.show`'s `kept` for a file's first version.
fn kept(fx: &mut Fx, file: &str) -> String {
    let show = files_show(&mut fx.core, file).unwrap();
    show["versions"][0]["kept"]
        .as_str()
        .unwrap_or_else(|| panic!("files.show {file} names the kept state; {show}"))
        .to_owned()
}

/// The body's assertion is the not-run form (7.2).
fn not_checkable(body: &Map<String, Value>) -> bool {
    body["assertion"]["outcome"] == "not_checkable" && body["assertion"]["observed"].is_null()
}

/// The body's `against`, as a sorted list of handles.
fn against(body: &Map<String, Value>) -> Vec<String> {
    let mut out: Vec<String> = body["against"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    out.sort();
    out
}

/// The clause names the way back by each cited version's real kept state
/// and the real 7.3 detail the check recorded.
#[test]
fn the_reason_follows_the_real_check_body_and_the_real_kept_state() {
    let mut fx = Fx::with_claims_after(|fx| {
        let kept = file_attrs::keep(&mut fx.core, &fx.cap, "F3@v1", true, false).unwrap();
        assert!(
            matches!(kept, file_attrs::Keep::Kept { .. }),
            "the fingerprint-only keep records; got {kept:?}"
        );
    });
    assert_eq!(kept(&mut fx, "F3"), "fingerprint_only");
    assert_eq!(kept(&mut fx, "F1"), "bytes", "the add kept F1@v1");

    // (a) The fingerprint-only file deleted: 7.3's "fingerprint only and
    // missing" names F3@v1 in the detail, and the clause names its path.
    std::fs::remove_file(fx.repo.join("counts.tsv")).unwrap();
    let body = recheck_body(&mut fx, "C4");
    assert!(not_checkable(&body), "{body:?}");
    assert_eq!(against(&body), ["F1@v1", "F3@v1"], "{body:?}");
    let detail = body["evidence"]["detail"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        detail.contains("F3@v1: fingerprint only and missing"),
        "looked for the 7.3 reason in the detail; got {detail:?}"
    );
    let expected = format!(
        "{BYTES_UNAVAILABLE}; F3@v1 is kept as its fingerprint only (the owner's choice): put its bytes back at counts.tsv"
    );
    assert_eq!(reason(&mut fx, &body), Some(expected));

    // (b) The same file back with other bytes: the whole-file cell holds
    // for a disk that differs (7.3), so the body shows no version as
    // unavailable beside F1@v1, and the text falls back to the re-check.
    std::fs::write(fx.repo.join("counts.tsv"), "gene\tS1\nG01\t1\n").unwrap();
    let body = recheck_body(&mut fx, "C4");
    assert!(not_checkable(&body), "{body:?}");
    assert_eq!(body["evidence"]["outcome"], "holds", "{body:?}");
    assert!(body["evidence"]["detail"].is_null(), "{body:?}");
    let expected =
        format!("{BYTES_UNAVAILABLE} at check time; `tm claim check` runs the check again");
    assert_eq!(reason(&mut fx, &body), Some(expected));

    // (c) A kept file deleted: its object serves the check, and no clause
    // is shown.
    let f1 = files_show(&mut fx.core, "F1").unwrap();
    let fingerprint = EventId::parse(f1["versions"][0]["fingerprint"].as_str().unwrap()).unwrap();
    let object = fx.core.record().object_path(&fingerprint);
    assert!(
        object.is_file(),
        "the kept object is in the store: {}",
        object.display()
    );
    std::fs::remove_file(fx.repo.join("de.tsv")).unwrap();
    let body = recheck_body(&mut fx, "C1");
    assert!(
        !not_checkable(&body),
        "the check ran from the kept object; {body:?}"
    );
    assert_eq!(reason(&mut fx, &body), None, "{body:?}");

    // (d) The object gone too: the kept state is read now, the verdict is
    // from then, and the way back is the check itself.
    std::fs::remove_file(&object).unwrap();
    let body = recheck_body(&mut fx, "C1");
    assert!(not_checkable(&body), "{body:?}");
    assert_eq!(against(&body), ["F1@v1"], "{body:?}");
    assert_eq!(kept(&mut fx, "F1"), "bytes");
    let expected = format!(
        "{BYTES_UNAVAILABLE}; F1@v1 is kept; its bytes were not available at check time: run `tm claim check` again"
    );
    assert_eq!(reason(&mut fx, &body), Some(expected));
}

//! G13: `tm audit` run twice on the untouched fixture reports zero
//! differences: `counts.mismatches` and `verdicts_changed` are 0 both
//! times, and the two `audit.json` files differ only in `at` (and in
//! `since`, which the second run would carry only with `--since`). `at`
//! is the command's time at second resolution (11.2), so two audits in
//! one second carry the same `at` and identical reports; the test asserts
//! the second time is not before the first, not that the two differ.

use tm_core::api::VersionHandle;
use tm_core::audit::{self, Args};
use tm_core::ops::version_by_handle;

use crate::common::Fx;

/// G13 after the adds keep their cited versions (p8-keep): two audits on
/// the untouched fixture report zero mismatches and zero changed verdicts
/// with the five kept objects in the store, and every audit re-hashes
/// those objects: a kept object whose bytes are replaced is the next
/// audit's `kept_byte_changed` finding, naming it.
#[test]
fn two_audits_after_the_adds_are_clean_and_the_kept_objects_are_re_hashed() {
    let mut fx = Fx::with_claims();
    for name in ["first", "second"] {
        let r = audit::audit(&mut fx.core, &fx.cap, &Args::default()).expect(name);
        assert_eq!(r.counts.mismatches, 0, "{name}: {:?}", r.counts);
        assert_eq!(r.counts.verdicts_changed, 0, "{name}: {:?}", r.counts);
        assert!(r.findings.is_empty(), "{name}: {:?}", r.findings);
    }
    let fingerprint = |fx: &mut Fx, h: &str| {
        let mut tx = fx.core.tx().unwrap();
        let row = version_by_handle(&mut tx, &VersionHandle::parse(h).unwrap())
            .unwrap()
            .unwrap();
        tx.rollback().unwrap();
        assert!(row.bytes_kept(), "{h} was kept by its first citing claim");
        row.fingerprint
    };
    let (a, b) = (fingerprint(&mut fx, "F1@v1"), fingerprint(&mut fx, "F2@v1"));
    let record = &fx.core.project.record;
    assert_eq!(record.objects().unwrap().len(), 5, "five kept objects");
    assert!(record.object_path(&a).is_file());
    // F1@v1's object replaced by F2@v1's compressed bytes: its address no
    // longer hashes to its content, which only a re-hash finds.
    std::fs::copy(record.object_path(&b), record.object_path(&a)).unwrap();
    let third = audit::audit(&mut fx.core, &fx.cap, &Args::default()).expect("third");
    let names: Vec<&str> = third.findings.iter().map(|f| f.kind.name()).collect();
    assert_eq!(
        names,
        ["kept_byte_changed"],
        "the third audit re-hashed the kept object and found it changed"
    );
    assert_eq!(
        third.json["integrity"][0]["object"],
        a.as_str(),
        "the finding names F1@v1's object; {}",
        third.json["integrity"]
    );
}

#[test]
fn two_audits_on_an_untouched_project_differ_only_in_at() {
    let mut fx = Fx::with_claims();
    let first = audit::audit(&mut fx.core, &fx.cap, &Args::default()).expect("first audit");
    let second = audit::audit(&mut fx.core, &fx.cap, &Args::default()).expect("second audit");
    for (name, r) in [("first", &first), ("second", &second)] {
        assert_eq!(
            r.counts.mismatches, 0,
            "{name} audit: no hash mismatch; {:?}",
            r.counts
        );
        assert_eq!(
            r.counts.verdicts_changed, 0,
            "{name} audit: no verdict changed; {:?}",
            r.counts
        );
        assert_eq!(
            r.counts.verdicts_rerun, 10,
            "{name} audit: every claim re-checked; {:?}",
            r.counts
        );
        assert_eq!(
            r.counts.files_rehashed, 5,
            "{name} audit: every registered file re-hashed; {:?}",
            r.counts
        );
        assert!(
            r.findings.is_empty(),
            "{name} audit: clean integrity; got {:?}",
            r.findings
        );
        assert!(
            r.errors.is_empty(),
            "{name} audit: no error reported; got {:?}",
            r.errors
        );
        assert!(
            r.json_path.is_file() && r.html_path.is_file(),
            "{name} audit wrote its two files"
        );
    }
    let mut a = first.json.clone();
    let mut b = second.json.clone();
    let (at1, at2) = (a["at"].as_str().unwrap(), b["at"].as_str().unwrap());
    assert!(
        at1.ends_with('Z') && at2.ends_with('Z') && at2 >= at1,
        "looked for two RFC 3339 UTC times, the second not before the first; got {at1} then {at2}"
    );
    a["at"] = serde_json::Value::Null;
    b["at"] = serde_json::Value::Null;
    assert_eq!(
        a,
        b,
        "the two reports differ only in at; first {} second {}",
        crate::common::excerpt(&first.json.to_string()),
        crate::common::excerpt(&second.json.to_string())
    );
    assert_eq!(
        first.json["integrity"],
        serde_json::json!([]),
        "{}",
        first.json
    );
    assert_eq!(
        first.json["verdicts"],
        serde_json::json!([]),
        "{}",
        first.json
    );
    assert_eq!(first.json["files"], serde_json::json!([]), "{}", first.json);
    // The open items: ten unreviewed claims and C2's failing assertion.
    assert_eq!(
        first.json["open"]["unreviewed"].as_array().unwrap().len(),
        10,
        "{}",
        first.json["open"]
    );
    assert_eq!(
        first.counts.open_flags, 11,
        "ten promoted-not-reviewed and one assertion fails; {:?}",
        first.counts
    );
}

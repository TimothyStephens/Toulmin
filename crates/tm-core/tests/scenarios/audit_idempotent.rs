//! G13: `tm audit` run twice on the untouched fixture reports zero
//! differences: `counts.mismatches` and `verdicts_changed` are 0 both
//! times, and the two `audit.json` files differ only in `at` (and in
//! `since`, which the second run would carry only with `--since`). `at`
//! is the command's time at second resolution (11.2), so two audits in
//! one second carry the same `at` and identical reports; the test asserts
//! the second time is not before the first, not that the two differ.

use tm_core::api::{ClaimRef, VersionHandle};
use tm_core::audit::{self, Args};
use tm_core::ops::{claim_check, version_by_handle};
use tm_core::read::claims::bytes_unavailable_reason;
use tm_core::read::files::files_show;
use tm_core::{Core, Dirs};
use tm_formats::envelope::SourceKind;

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
    let object_a = std::fs::read(record.object_path(&a)).unwrap();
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
    // The reason beside C1's not-checkable assertion (11.20; review m3),
    // computed from the verdict and F1's files.show entry: with the
    // object gone and de.tsv deleted, C1's check reaches 7.3's "Kept, or
    // on disk and matches" column with no bytes behind it (the kept state
    // says kept; the object is not in the record), so the assertion is
    // not run and the clause is the kept-object one.
    let object_path = fx.core.project.record.object_path(&a);
    std::fs::remove_file(&object_path).unwrap();
    std::fs::remove_file(fx.repo.join("de.tsv")).unwrap();
    let c1 = ClaimRef::parse("C1").unwrap();
    let rechecked = claim_check::recheck(&mut fx.core, &fx.cap, c1).unwrap();
    let body = rechecked.checked.event.body().clone();
    assert_eq!(
        body["assertion"]["outcome"], "not_checkable",
        "7.3's kept column with the object gone; got {body:?}"
    );
    let show = files_show(&mut fx.core, "F1").unwrap();
    let reason = bytes_unavailable_reason(&body, std::slice::from_ref(&show))
        .expect("a not-run assertion has a reason");
    assert_eq!(
        reason,
        "the cited table's pinned bytes are unavailable; F1@v1 is kept; its bytes were not available at check time: run `tm claim check` again",
        "the kept clause, stated from the kept state alone and saying nothing of the object (M1; W2)"
    );
    // The bytes restored, before a re-check: the recorded verdict is the
    // same verdict and the clause stays the kept-object one (the pure
    // function reads no object presence, M1); the re-check then holds and
    // has no reason.
    std::fs::write(&object_path, &object_a).unwrap();
    let reason_again = bytes_unavailable_reason(&body, std::slice::from_ref(&show)).unwrap();
    assert_eq!(
        reason_again, reason,
        "the recorded verdict's reason does not change with the store"
    );
    let rechecked = claim_check::recheck(&mut fx.core, &fx.cap, c1).unwrap();
    let body = rechecked.checked.event.body().clone();
    assert_eq!(
        body["assertion"]["outcome"], "holds",
        "7.3's kept column with the object back: checked over the kept bytes; got {body:?}"
    );
    assert_eq!(
        bytes_unavailable_reason(&body, std::slice::from_ref(&show)),
        None,
        "a check the Checker ran has no reason"
    );
}

/// The second audit runs in a Core opened afresh a second later, as a
/// second `tm audit` would (`open_unsynced`): nothing it reports comes
/// from the first Core's memory, and its `at` is its own.
#[test]
fn two_audits_on_an_untouched_project_differ_only_in_at() {
    let mut fx = Fx::with_claims();
    let first = audit::audit(&mut fx.core, &fx.cap, &Args::default()).expect("first audit");
    // `at` has whole seconds (11.2) and the Core takes no clock of the
    // caller's, so a later `at` needs a later second.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut core = Core::open_unsynced(&fx.repo, Dirs::under(fx.tmp.path()), SourceKind::Cli)
        .expect("a second open of the project");
    let second = audit::audit(&mut core, &fx.cap, &Args::default()).expect("second audit");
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
        at1.ends_with('Z') && at2.ends_with('Z') && at2 > at1,
        "looked for two RFC 3339 UTC times, the second after the first; got {at1} then {at2}"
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

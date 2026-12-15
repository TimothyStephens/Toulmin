//! CUJ 1 and CUJ 6 end to end: the fixture's five files registered, the
//! three specs set, the ten claims added, and each claim's verdict and
//! flags as `fixtures/expected.json` states them (filled from the README's
//! answers, never from a test's output).

use tm_core::read::claims::{ListFilter, claims_list_json};
use tm_core::read::files::{self, ListFilter as FileFilter};
use tm_formats::events::Event;

use crate::common::{Fx, outcomes};

/// Section 9's `claim.add` row (owner ruling A, 2026-12-12; 7.1; D4): each
/// add keeps the cited versions not yet kept, with reason `promotion`, in
/// the claim's own batch after its `claim.added` and `claim.checked`; a
/// later claim citing the same version writes no second `file.kept`. The
/// fixture's ten claims keep five versions: `F1@v1` with C1, `F3@v1` with
/// C4, `F2@v1` with C7, `F4@v1` with C8, `F5@v1` with C9.
#[test]
fn each_add_keeps_the_versions_it_cites_in_its_own_batch_once() {
    let fx = Fx::with_claims();
    let record = &fx.core.project.record;
    let stored = |ty: &str| -> Vec<tm_record::StoredEvent> {
        record
            .events_of_type(ty)
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let known = |e: &tm_record::StoredEvent| -> tm_formats::events::KnownEvent {
        match &e.line.event {
            Event::Known(k) => k.clone(),
            Event::Opaque(_) => panic!("an opaque event among the fixture's"),
        }
    };
    let kept = stored("file.kept");
    let added = stored("claim.added");
    let mut pairs: Vec<(String, String)> = Vec::new();
    for k in &kept {
        let body = known(k);
        assert_eq!(
            body.get("reason").and_then(serde_json::Value::as_str),
            Some("promotion"),
            "an add's keep is a promotion's; {:?}",
            body.body()
        );
        assert_eq!(
            body.get("fingerprint_only")
                .and_then(serde_json::Value::as_bool),
            Some(false),
            "{:?}",
            body.body()
        );
        let version = body
            .get("version")
            .and_then(serde_json::Value::as_str)
            .unwrap()
            .to_owned();
        let same_batch: Vec<&tm_record::StoredEvent> =
            added.iter().filter(|a| a.batch == k.batch).collect();
        assert_eq!(
            same_batch.len(),
            1,
            "looked for one claim.added in the batch of {version}'s file.kept (batch {}); got {}",
            k.batch,
            same_batch.len()
        );
        let claim = known(same_batch[0]);
        let cited: Vec<&str> = claim
            .get("cited")
            .and_then(serde_json::Value::as_array)
            .unwrap()
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert!(
            cited.contains(&version.as_str()),
            "the claim in the batch cites {version}; it cites {cited:?}"
        );
        assert!(
            same_batch[0].seq < k.seq,
            "the claim's events come first in the batch"
        );
        pairs.push((
            version,
            claim
                .get("ref")
                .and_then(serde_json::Value::as_str)
                .unwrap()
                .to_owned(),
        ));
    }
    pairs.sort();
    assert_eq!(
        pairs,
        [
            ("F1@v1".to_owned(), "C1".to_owned()),
            ("F2@v1".to_owned(), "C7".to_owned()),
            ("F3@v1".to_owned(), "C4".to_owned()),
            ("F4@v1".to_owned(), "C8".to_owned()),
            ("F5@v1".to_owned(), "C9".to_owned()),
        ],
        "each version is kept once, by the first claim citing it"
    );
    assert_eq!(
        record.objects().unwrap().len(),
        5,
        "one object per kept version"
    );
}

#[test]
fn the_fixture_registers_specs_and_claims_as_item_82a_states() {
    let mut fx = Fx::with_claims();
    let files = files::files_list(&mut fx.core, &FileFilter::default()).unwrap();
    let handles: Vec<&str> = files
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        handles,
        ["F1", "F2", "F3", "F4", "F5"],
        "looked for the five fixture handles in order; got {files}"
    );
    for f in files.as_array().unwrap() {
        assert_eq!(
            f["latest_version"],
            format!("{}@v1", f["file"].as_str().unwrap()),
            "{f}"
        );
        let is_table = matches!(f["file"].as_str().unwrap(), "F1" | "F2" | "F3");
        assert_eq!(
            f["attributes"]["parse_spec"], is_table,
            "looked for a parse spec on the three tables only; {f}"
        );
    }
    let shown = files::files_show(&mut fx.core, "F2").unwrap();
    assert_eq!(
        shown["parse_spec"]["spec"]["key"],
        serde_json::json!(["condition", "batch"]),
        "samples.tsv is keyed by the composite (condition, batch); {shown}"
    );
    assert_eq!(shown["cited_count"], 2, "C7 and C10 cite F2@v1; {shown}");

    let expected = fx.expected();
    let list = claims_list_json(&mut fx.core, &ListFilter::default()).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 10, "ten claims; {list}");
    for entry in list.as_array().unwrap() {
        let r = entry["ref"].as_str().unwrap();
        let n = &r[1..];
        let want = &expected["claims"][n];
        assert!(
            !want.is_null(),
            "looked for claim {n} in fixtures/expected.json; the file holds {expected}"
        );
        assert_eq!(
            outcomes(entry),
            want["verdict"],
            "{r}: looked for the README's verdict; the recorded one is {}",
            entry["verdict"]
        );
        let mut flags: Vec<&str> = entry["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap())
            .collect();
        flags.sort_unstable();
        let mut want_flags: Vec<&str> = want["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect();
        want_flags.sort_unstable();
        assert_eq!(flags, want_flags, "{r}: the flags after the add");
        assert_eq!(entry["report"], "T1", "{r} is in T1; {entry}");
    }
}

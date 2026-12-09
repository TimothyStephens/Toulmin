//! CUJ 1 and CUJ 6 end to end: the fixture's five files registered, the
//! three specs set, the ten claims added, and each claim's verdict and
//! flags as `fixtures/expected.json` states them (filled from the README's
//! answers, never from a test's output).

use tm_core::read::claims::{ListFilter, claims_list_json};
use tm_core::read::files::{self, ListFilter as FileFilter};

use crate::common::{Fx, outcomes};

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

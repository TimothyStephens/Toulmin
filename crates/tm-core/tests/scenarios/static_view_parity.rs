//! G9, the Core half: every `tm-data` entry of every page of the static
//! view equals the read-interface function's result for the same query and
//! parameters, refused entries included, under a non-default
//! `view.rows_per_page` so each entry's `limit` is passed (11.20; runbook
//! section 6). The CLI half, `tm ... --json` against the same entries, is
//! `crates/tm-cli/tests/cli.rs`.

use serde_json::Value;
use tm_core::api::{ClaimRef, Kind, Level, ReportHandle, State, VersionHandle};
use tm_core::ops::{file_attrs, settings_set};
use tm_core::read::Flag;
use tm_core::read::audit::audit_last;
use tm_core::read::claims::{
    self, ListFilter as ClaimFilter, claims_citing_rows, claims_evidence, claims_history,
    claims_show,
};
use tm_core::read::files::{self, ListFilter as FileFilter};
use tm_core::read::flags::flags_list;
use tm_core::read::reports::{reports_list, reports_spans};
use tm_core::read::settings::settings_show;
use tm_core::{Core, Result};

use crate::common::Fx;

fn s(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn limit(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok())
}

/// The read-interface function for a section 10 query, called with the
/// entry's `params`.
fn call(core: &mut Core, query: &str, p: &Value) -> Result<Value> {
    match query {
        "files.list" => files::files_list(
            core,
            &FileFilter {
                level: p["level"].as_str().map(|l| match l {
                    "tracked" => Level::Tracked,
                    _ => Level::Registered,
                }),
                kind: s(&p["kind"]),
                cited: p["cited"].as_bool(),
                retired: p["retired"].as_bool(),
                analysis: s(&p["analysis"]),
                text: s(&p["text"]),
            },
        ),
        "files.show" => files::files_show(core, p["file"].as_str().unwrap()),
        "files.lineage" => files::files_lineage(
            core,
            &VersionHandle::parse(p["version"].as_str().unwrap()).unwrap(),
            p["depth"].as_u64(),
        ),
        "claims.list" => claims::claims_list_json(
            core,
            &ClaimFilter {
                ref_prefix: s(&p["ref_prefix"]),
                state: p["state"].as_str().and_then(State::parse),
                kind: p["kind"].as_str().and_then(Kind::parse),
                cited: p["cited"].as_str().and_then(VersionHandle::parse),
                flag: s(&p["flag"]),
                report: p["report"].as_str().and_then(ReportHandle::parse),
            },
        ),
        "claims.show" => claims_show(
            core,
            ClaimRef::parse(p["ref"].as_str().unwrap()).unwrap(),
            limit(&p["limit"]),
        ),
        "claims.evidence" => claims_evidence(
            core,
            ClaimRef::parse(p["ref"].as_str().unwrap()).unwrap(),
            limit(&p["limit"]),
        ),
        "claims.citing_rows" => claims_citing_rows(
            core,
            ClaimRef::parse(p["ref"].as_str().unwrap()).unwrap(),
            limit(&p["limit"]),
        ),
        "claims.history" => {
            claims_history(core, ClaimRef::parse(p["ref"].as_str().unwrap()).unwrap())
        }
        "reports.list" => reports_list(core),
        "reports.spans" => reports_spans(core, p["report"].as_str().unwrap()),
        "flags.list" => Ok(Value::Array(
            flags_list(core, p["name"].as_str(), p["subject"].as_str())?
                .iter()
                .map(Flag::to_json)
                .collect(),
        )),
        "audit.last" => audit_last(core),
        "settings.show" => Ok(settings_show(core)),
        other => panic!("no read function for query {other}"),
    }
}

#[test]
fn every_tm_data_entry_equals_the_read_interface_result() {
    // F1@v1 is kept as its fingerprint only before the claims, so the
    // refused-entry half below finds its bytes gone once the file is.
    let mut fx = Fx::with_claims_after(|fx| {
        file_attrs::keep(&mut fx.core, &fx.cap, "F1@v1", true, false).unwrap();
    });
    settings_set::set(&mut fx.core, &fx.cap, "view.rows_per_page", &["3".into()]).unwrap();
    tm_core::audit::audit(&mut fx.core, &fx.cap, &tm_core::audit::Args::default()).unwrap();
    let out = fx.export("parity");
    let mut found = Vec::new();
    crate::static_view_parity_collect(&out, &mut found);
    // 11.20: the export copies the last audit's report (item 80's own
    // page, the report object in its block, not a list of calls) into
    // `DIR/audit/`; it is not an 11.20 page and is set aside here.
    let (reports, pages): (Vec<_>, Vec<_>) = found.into_iter().partition(|p| {
        p.parent()
            .and_then(|d| d.file_name())
            .is_some_and(|d| d == "audit")
    });
    assert_eq!(
        reports.len(),
        1,
        "looked for the one copied audit report under audit/; got {reports:?}"
    );
    assert_eq!(
        pages.len(),
        19,
        "the gate A page set: index, flags, audit, T1, ten claims, five files; got {pages:?}"
    );
    let mut compared = 0;
    for page in &pages {
        let html = std::fs::read_to_string(page).unwrap();
        if !html.contains("id=\"tm-data\"") {
            continue;
        }
        for entry in Fx::tm_data(&html) {
            let query = entry["query"].as_str().unwrap();
            let params = &entry["params"];
            if query.starts_with("claims.")
                && (query.ends_with("show")
                    || query.ends_with("evidence")
                    || query.ends_with("citing_rows"))
            {
                assert_eq!(
                    params["limit"],
                    3,
                    "{query} on {} passes the non-default rows per page; params {params}",
                    page.display()
                );
            }
            let got = match call(&mut fx.core, query, params) {
                Ok(v) => v,
                Err(e) => e
                    .as_format()
                    .unwrap_or_else(|| panic!("{query}: a non-catalog error {e}"))
                    .to_json(),
            };
            let want = entry.get("result").or_else(|| entry.get("error")).unwrap();
            assert_eq!(
                &got,
                want,
                "{}: the read interface's {query} with params {params} differs from the page's entry",
                page.display()
            );
            compared += 1;
        }
    }
    // Six calls on the index, two on the report page, one each on the flags
    // and audit pages, two per file page (files.show and the one version's
    // claims.list), and per claim page claims.show, claims.evidence,
    // claims.citing_rows, claims.history, a files.show per file its verdict
    // is against, and a files.lineage per cited version: the fixture's
    // eleven citations (C4 cites two files, the rest one) give 82.
    assert_eq!(
        compared, 82,
        "looked for every page's calls, 82 over the fixture; compared {compared}"
    );
    // 11.20 (M1): a claim page records a files.show call per file its
    // verdict's against names; C4 cites F1@v1 and F3@v1.
    let c4 = std::fs::read_to_string(out.join("claims/C4.html")).unwrap();
    let files: Vec<Value> = Fx::tm_data(&c4)
        .into_iter()
        .filter(|e| e["query"] == "files.show")
        .map(|e| e["params"]["file"].clone())
        .collect();
    assert_eq!(
        files,
        vec![Value::from("F1"), Value::from("F3")],
        "looked for C4's page to record files.show for F1 and F3; got {files:?}"
    );
    // A refused entry: the table's bytes made unavailable (F1@v1 was kept
    // as its fingerprint only before the claims, so no add kept its bytes),
    // claims.evidence is E3203 on the page and from the function alike
    // (11.20).
    std::fs::remove_file(fx.repo.join("de.tsv")).unwrap();
    let cache = fx.core.project.parse_cache_dir();
    if cache.exists() {
        std::fs::remove_dir_all(&cache).unwrap();
    }
    let out = fx.export("parity-refused");
    let c1 = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
    let entry = Fx::tm_data(&c1)
        .into_iter()
        .find(|e| e["query"] == "claims.evidence")
        .unwrap();
    assert_eq!(
        entry["error"]["code"], "E3203",
        "the page embeds the refusal; {entry}"
    );
    let got = call(&mut fx.core, "claims.evidence", &entry["params"]).unwrap_err();
    assert_eq!(
        got.as_format().unwrap().to_json(),
        entry["error"],
        "the function returns the same error object"
    );
}

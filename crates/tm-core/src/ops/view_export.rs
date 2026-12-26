//! `view.export` (section 9's row; 11.20; item 79; D18): `tm view --out
//! DIR` writes the gate A page set from the read interface alone. `DIR`
//! must be absent, or empty apart from an `audit/` directory that `tm audit
//! --out DIR` left (`E8001`, output path exists and is not an empty
//! directory, otherwise); the pages, the two static files, and, when
//! `DIR/audit/` lacks them and the record's `audit/<hash>.json` hashes to
//! its name, a copy of that JSON and the report page rendered from it by
//! this binary's `audit::html` are written under it; a stored page is never
//! copied, and a page links the report only when the export holds it
//! (11.20). The exporter makes the two Record calls section 9's row names,
//! the chain head and the read of that JSON; the view module reads only
//! through the read interface. The capability is taken for section 9's row
//! (reads only); nothing is written to the record.

use std::path::{Path, PathBuf};

use tm_formats::id::{ClaimRef, EventId, FileHandle, ReportHandle};
use tm_owner_cap::OwnerCap;

use crate::ops::Core;
use crate::view::actions::{ACTIONS_JS, Export, STYLE_CSS};
use crate::view::{Call, Page, pages};
use crate::{Code, Error, Result};

/// What `tm view --out DIR` wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The export directory.
    pub dir: PathBuf,
    /// The chain head the pages were exported at.
    pub chain_head: String,
    /// When.
    pub exported_at: String,
    /// Every page written, relative to `dir`, in the order written.
    pub pages: Vec<String>,
    /// The last audit's report files the export brought into
    /// `dir/audit/`, if any: its page, rendered from the record's JSON by
    /// this binary, and that JSON, written as the canonical text of the
    /// verified object (what `audit::write_report` wrote), never read a
    /// second time from the record (review f9).
    pub audit_copied: Vec<String>,
    /// The last audit's report files not written because the record's
    /// `audit/<hash>.json` is absent or does not hash to its name, so the
    /// report is not the one its name says (section 9's `view.export`
    /// row); the pages then say the report is not in this export (11.20).
    pub audit_skipped: Vec<String>,
}

/// The report a record's `audit/<hash>.json` holds, with its ID, when the
/// file is there and its canonical object hashes to the name (item 80;
/// section 9's `view.export` row); `None` when the file is absent, does
/// not read, or was edited, so it is not served under the hash.
fn verified_report(path: &Path) -> Option<(serde_json::Value, EventId)> {
    let stem = path.file_stem().and_then(|s| s.to_str())?;
    let text = std::fs::read_to_string(path).ok()?;
    let value = serde_json::from_str::<serde_json::Value>(&text).ok()?;
    let id = tm_formats::id::id_of(&value).ok()?;
    (id.as_str() == format!("sha256:{stem}")).then_some((value, id))
}

/// The report JSON's path beside a report page's (`audit/<hash>.html`).
fn json_of(html_rel: &str) -> Option<String> {
    html_rel
        .strip_suffix(".html")
        .map(|stem| format!("{stem}.json"))
}

/// `DIR` is usable: absent, or a directory holding nothing but `audit/`.
///
/// # Errors
/// `E8001` output path exists and is not an empty directory (a file at the
/// path, or any entry other than an `audit/` directory), the one condition
/// the catalog row states; `Error::Io`.
pub fn check_dir(dir: &Path) -> Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    if !dir.is_dir() {
        return Err(Error::code(
            Code::E8001,
            format!("{} exists and is not a directory", dir.display()),
        ));
    }
    let entries = std::fs::read_dir(dir).map_err(|e| Error::io(dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(dir, e))?;
        let name = entry.file_name();
        // The entry's own type (a link named audit is not the directory).
        if name == "audit" && entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        return Err(Error::code(
            Code::E8001,
            format!(
                "{} is not empty ({} is in it); export into an empty directory, or one holding only audit/",
                dir.display(),
                name.to_string_lossy()
            ),
        ));
    }
    Ok(())
}

fn write(dir: &Path, rel: &str, text: &str) -> Result<()> {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    std::fs::write(&path, text).map_err(|e| Error::io(&path, e))
}

fn write_page(dir: &Path, page: &Page, written: &mut Written) -> Result<()> {
    // Listed before the write, so a file a failed write left behind is
    // removed with the rest (`remove_written`).
    written.pages.push(page.path.clone());
    write(dir, &page.path, &page.html)
}

/// The handles the index page's calls listed, so the exporter iterates
/// what the read interface returned and makes no call of its own.
fn listed<'a>(index: &'a Page, query: &str) -> impl Iterator<Item = &'a serde_json::Value> {
    index
        .calls
        .iter()
        .find(|c| c.query == query)
        .and_then(Call::ok)
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
}

/// Bring the last audit's report into `DIR/audit/` when its two files are
/// not there yet (a `tm audit --out DIR` leaves them): the record's
/// `audit/<hash>.json` is brought over when it hashes to its name, written
/// as the canonical text of the verified object plus a newline (the bytes
/// `audit::write_report` wrote), so the export never reads the record's
/// file a second time and a write between the two reads, or an edit that
/// keeps the canonical object (whitespace, member order), cannot reach the
/// export (review f9); `audit/<hash>.html` is rendered from the same object
/// by this binary's `audit::html`, never copied from the record, so an
/// edited stored page changes nothing and a page an earlier `tm` rendered
/// differently is replaced (section 9's `view.export` row; 11.20). When the
/// JSON is absent (after `tm audit --out OTHER` the record holds none) or
/// does not hash to its name, neither file is written, each missing one is
/// recorded as skipped, and the pages show the hash without a link.
fn bring_audit_report(
    core: &Core,
    dir: &Path,
    index: &Page,
    written: &mut Written,
    verify: &dyn Fn(&Path) -> Option<(serde_json::Value, EventId)>,
) -> Result<()> {
    let Some(last) = index
        .calls
        .iter()
        .find(|c| c.query == "audit.last")
        .and_then(Call::ok)
        .filter(|v| !v.is_null())
    else {
        return Ok(());
    };
    let Some(html_rel) = last.get("path").and_then(serde_json::Value::as_str) else {
        return Ok(());
    };
    let Some(json_rel) = json_of(html_rel) else {
        return Ok(());
    };
    let html_target = dir.join(html_rel);
    let json_target = dir.join(&json_rel);
    if html_target.is_file() && json_target.is_file() {
        return Ok(());
    }
    let source = core.project.record.root().join(&json_rel);
    let Some((report, hash)) = verify(&source) else {
        for (rel, target) in [(html_rel, &html_target), (json_rel.as_str(), &json_target)] {
            if !target.is_file() {
                written.audit_skipped.push(rel.to_owned());
            }
        }
        return Ok(());
    };
    if let Some(parent) = html_target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    // Written without following a link planted at the name (a dangling
    // one is not a file, so `is_file` alone would write through it).
    if !html_target.is_file() {
        written.audit_copied.push(html_rel.to_owned());
        crate::write_fresh(&html_target, crate::audit::html(&report, &hash).as_bytes())?;
    }
    if !json_target.is_file() {
        let mut text = tm_formats::canonical::canonical(&report)?;
        text.push('\n');
        written.audit_copied.push(json_rel);
        crate::write_fresh(&json_target, text.as_bytes())?;
    }
    Ok(())
}

/// `tm view --out DIR`. The pages are written, then the chain head is
/// read again: when another command committed meanwhile the pages may
/// disagree, so they are removed and written again (three attempts).
/// A failure removes what this call wrote, so the next `tm view` into the
/// same directory is not `E8001`.
///
/// # Errors
/// `E8001`; the read interface's; `Error::Render`; `Error::Io`.
pub fn export(core: &mut Core, _cap: &OwnerCap, dir: &Path) -> Result<Written> {
    check_dir(dir)?;
    let created_dir = !dir.exists();
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let mut attempt = 0;
    loop {
        attempt += 1;
        let mut written = Written {
            dir: dir.to_path_buf(),
            chain_head: String::new(),
            exported_at: core.at.clone(),
            pages: Vec::new(),
            audit_copied: Vec::new(),
            audit_skipped: Vec::new(),
        };
        let outcome = export_into(core, dir, &mut written);
        match outcome {
            Ok(true) => return Ok(written),
            Ok(false) if attempt < 3 => remove_written(dir, &written, created_dir),
            Ok(false) => {
                remove_written(dir, &written, created_dir);
                return Err(Error::Render(format!(
                    "the chain moved during each of {attempt} export attempts; run tm view again"
                )));
            }
            Err(e) => {
                remove_written(dir, &written, created_dir);
                return Err(e);
            }
        }
    }
}

/// Remove what an export wrote: the directory itself when this export
/// created it, else each file written and any directory left empty.
fn remove_written(dir: &Path, written: &Written, created_dir: bool) {
    if created_dir {
        let _ = std::fs::remove_dir_all(dir);
        return;
    }
    let statics = [
        "static/style.css".to_owned(),
        "static/actions.js".to_owned(),
    ];
    for rel in written
        .pages
        .iter()
        .chain(written.audit_copied.iter())
        .chain(statics.iter())
    {
        let path = dir.join(rel);
        let _ = std::fs::remove_file(&path);
        if let Some(parent) = path.parent()
            && parent != dir
        {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// One pass of [`export`]: every page into `dir`, recorded in `written`.
/// `Ok(false)` when the chain head moved while the pages were written.
fn export_into(core: &mut Core, dir: &Path, written: &mut Written) -> Result<bool> {
    let head = core.record().head()?;
    let index_head = index_head_id(core)?;
    let export = Export {
        chain_head: head.last_id.as_str().to_owned(),
        exported_at: core.at.clone(),
    };
    written.chain_head.clone_from(&export.chain_head);
    write(dir, "static/style.css", STYLE_CSS)?;
    write(dir, "static/actions.js", ACTIONS_JS)?;
    // The export holds the report page when `DIR` already has it or the
    // record's JSON hashes to its name (`bring_audit_report` then renders
    // the page from it); a page links the report only then (11.20). The
    // JSON is read and hashed once, however many pages ask.
    let record_root = core.project.record.root().to_path_buf();
    let verified: std::cell::RefCell<
        std::collections::BTreeMap<PathBuf, Option<(serde_json::Value, EventId)>>,
    > = std::cell::RefCell::new(std::collections::BTreeMap::new());
    let verify = |path: &Path| -> Option<(serde_json::Value, EventId)> {
        verified
            .borrow_mut()
            .entry(path.to_path_buf())
            .or_insert_with(|| verified_report(path))
            .clone()
    };
    let in_export = |rel: &str| {
        dir.join(rel).is_file()
            || json_of(rel).is_some_and(|json_rel| verify(&record_root.join(json_rel)).is_some())
    };
    // The flags once for the whole export (`flags::compute` is a pass over
    // the whole index; per page, through `claims.list` and `claims.show`,
    // it made the export quadratic).
    let all_flags = crate::read::flags::compute(core)?;
    let index = pages::index(core, &export, &in_export, &all_flags)?;
    write_page(dir, &index, written)?;
    write_page(dir, &pages::flags_page(&all_flags)?, written)?;
    write_page(dir, &pages::audit_page(core, &in_export)?, written)?;
    let reports: Vec<(ReportHandle, String)> = listed(&index, "reports.list")
        .filter_map(|r| {
            Some((
                ReportHandle::parse(r.get("report")?.as_str()?)?,
                r.get("path")?.as_str()?.to_owned(),
            ))
        })
        .collect();
    for (report, path) in &reports {
        write_page(
            dir,
            &pages::report(core, *report, path, &all_flags)?,
            written,
        )?;
    }
    let claims: Vec<ClaimRef> = listed(&index, "claims.list")
        .filter_map(|c| ClaimRef::parse(c.get("ref")?.as_str()?))
        .collect();
    for claim_ref in &claims {
        write_page(
            dir,
            &pages::claim(core, *claim_ref, &export, &all_flags)?,
            written,
        )?;
    }
    let files: Vec<FileHandle> = listed(&index, "files.list")
        .filter_map(|f| FileHandle::parse(f.get("file")?.as_str()?))
        .collect();
    for file in &files {
        write_page(dir, &pages::file(core, *file, &all_flags)?, written)?;
    }
    bring_audit_report(core, dir, &index, written, &verify)?;
    // Each page read the index in its own transaction; a commit by another
    // command in between, or its fold into the shared index, would leave
    // the pages disagreeing. The index may lag the chain by a batch another
    // writer has appended and not yet folded; the pages are then one
    // consistent state of the index, labelled with the chain head.
    Ok(core.record().head()?.last_id == head.last_id && index_head_id(core)? == index_head)
}

/// The last event the index has folded, as its `head` row names it.
fn index_head_id(core: &mut Core) -> Result<Option<String>> {
    let mut tx = core.tx()?;
    let id = tx.head("main")?.map(|h| h.last_id);
    tx.rollback()?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "a test harness: panics report setup failures"
    )]

    use std::path::Path;

    use serde_json::{Value, json};
    use tm_claims::claim::Kind;
    use tm_files::Registration;

    use tm_claims::reviews::ReviewOutcome;

    use super::*;
    use crate::ops::{
        claim_add, claim_review, file_attrs, file_register, report_add, settings_set, table_spec,
    };
    use crate::read::claims;
    use crate::testutil::Fixture;
    use crate::view::escape;

    /// Every cell is legal for its column (11.7): the markup sits in the
    /// `str` key column, where any text is a value; `lfc` holds decimals.
    /// The third column's name carries markup (11.7 and the parse spec put
    /// no rule on a header's characters beyond matching the spec, and the
    /// Checker quotes every identifier), so a column name reaches the pages
    /// escaped.
    const TABLE: &str = "gene_id\tlfc\tnote<b>\nG1\t2.5\ta\nG2\t-1.0\tb\nG3<b>\t0.5\tc\n";

    /// A project with a keyed table, a report, a qualitative claim that
    /// holds (C1), a quantitative claim whose assertion fails (C2), and a
    /// quantitative claim that holds over the same two rows (C3, so each
    /// of C2 and C3 cites rows the other cites); the table's last key holds
    /// `<b>` so a cell reaches the pages as text, a column is named with
    /// `<b>`, and the title, the description, C1's sentence, a qualifier,
    /// and C1's review note hold a script element so owner prose reaches
    /// every page sanitized (11.20's rule for every owner- or agent-written
    /// string).
    fn project() -> Fixture {
        project_after(|_| {})
    }

    /// [`project`] with `setup` run after the registration and before the
    /// claims: each add keeps the versions it cites (7.1), so a test that
    /// needs `F1@v1` without kept bytes keeps its fingerprint only here.
    fn project_after(setup: impl FnOnce(&mut Fixture)) -> Fixture {
        let mut fx = Fixture::init();
        fx.write("de.tsv", TABLE);
        fx.write(
            "report.md",
            "[Three genes <script>alert(3)</script>]{.claim ref=C1}. [Two are up]{.claim ref=C2}. [Both up genes]{.claim ref=C3}.\n",
        );
        file_register::register(
            &mut fx.core,
            &fx.cap,
            &file_register::Args {
                path: Path::new("de.tsv"),
                registration: Registration {
                    title: "DE *table* <script>alert(4)</script>".into(),
                    description: "Fold changes <script>alert(1)</script>".into(),
                    source: None,
                },
                checksums: None,
                defer_hash: false,
            },
        )
        .unwrap();
        let draft = json!({
            "spec": 1, "format": "tsv", "delimiter": "\t", "header": true,
            "nan": "missing", "inf": "missing", "encoding": "utf-8",
            "columns": [
                {"name": "gene_id", "type": "str", "missing": []},
                {"name": "lfc", "type": "dec", "missing": ["NA"]},
                {"name": "note<b>", "type": "str", "missing": []}
            ],
            "key": ["gene_id"]
        });
        table_spec::set(&mut fx.core, &fx.cap, "F1", &draft).unwrap();
        report_add::add(&mut fx.core, &fx.cap, Path::new("report.md")).unwrap();
        setup(&mut fx);
        claim_add::add(
            &mut fx.core,
            &fx.cap,
            &claim_add::Args {
                report: "T1".into(),
                expected_ref: None,
                sentence: "Three genes <script>alert(3)</script>".into(),
                cited: vec!["F1@v1".into()],
                steps_file: None,
                assert_file: None,
                kind: Kind::Qualitative,
                qualifiers: Some("in this dataset <script>alert(2)</script>".into()),
                keep_confirmed: false,
            },
        )
        .unwrap();
        add_up_count_claim(&mut fx, "Two are up", "99");
        add_up_count_claim(&mut fx, "Both up genes", "2");
        claim_review::review(
            &mut fx.core,
            &fx.cap,
            ClaimRef::parse("C1").unwrap(),
            ReviewOutcome::Confirmed,
            Some("looks <script>alert(5)</script> *fine*".into()),
        )
        .unwrap();
        fx
    }

    /// A quantitative claim over `F1@v1`: `filter lfc > 0` (two rows, `G1`
    /// and `G3<b>`), asserting that the count equals `expected`.
    fn add_up_count_claim(fx: &mut Fixture, sentence: &str, expected: &str) {
        let tag = sentence.replace(' ', "-");
        let steps = fx.write(
            &format!("steps-{tag}.json"),
            &json!({
                "steps": 1, "tables": {"de": "F1@v1"}, "from": "de",
                "ops": [{"op": "filter", "v": 1, "where": "lfc > 0"}]
            })
            .to_string(),
        );
        let assert = fx.write(
            &format!("assert-{tag}.json"),
            &json!({"assert": 1, "kind": "count", "op": "eq", "expected": {"t": "int", "v": expected}})
                .to_string(),
        );
        claim_add::add(
            &mut fx.core,
            &fx.cap,
            &claim_add::Args {
                report: "T1".into(),
                expected_ref: None,
                sentence: sentence.into(),
                cited: vec!["F1@v1".into()],
                steps_file: Some(steps),
                assert_file: Some(assert),
                kind: Kind::Quantitative,
                qualifiers: None,
                keep_confirmed: false,
            },
        )
        .unwrap();
    }

    fn tm_data(html: &str) -> Vec<Value> {
        let start = html.find("id=\"tm-data\">").unwrap() + "id=\"tm-data\">".len();
        let end = start + html[start..].find("</script>").unwrap();
        serde_json::from_str(&html[start..end]).unwrap()
    }

    fn queries(calls: &[Value]) -> Vec<&str> {
        calls.iter().map(|c| c["query"].as_str().unwrap()).collect()
    }

    /// The recorded call named `query`, by name rather than by position
    /// (11.20 fixes the order, which one assertion per page pins; every
    /// other read finds its call here, so a call added to a page, as M1's
    /// `files.show` was, moves no other read); with `params` given, the
    /// one whose params equal it, for a name a page calls more than once.
    /// Panics naming the recorded query names when no call matches.
    fn call<'a>(calls: &'a [Value], query: &str, params: Option<&Value>) -> &'a Value {
        calls
            .iter()
            .find(|c| c["query"] == query && params.is_none_or(|p| &c["params"] == p))
            .unwrap_or_else(|| {
                panic!(
                    "no {query} call{} among the page's calls {:?}",
                    params
                        .map(|p| format!(" with params {p}"))
                        .unwrap_or_default(),
                    queries(calls)
                )
            })
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one assertion per embedded call, each with its message"
    )]
    fn the_export_writes_the_gate_a_page_set_from_the_read_interface() {
        let mut fx = project();
        let out = fx.tmp.path().join("review");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            written.pages,
            vec![
                "index.html",
                "flags.html",
                "audit.html",
                "reports/T1.html",
                "claims/C1.html",
                "claims/C2.html",
                "claims/C3.html",
                "files/F1.html",
            ]
        );
        assert!(out.join("static/style.css").is_file());
        assert!(out.join("static/actions.js").is_file());
        assert_eq!(written.audit_copied, Vec::<String>::new());

        // 11.20's query list per page, in call order.
        let index = std::fs::read_to_string(out.join("index.html")).unwrap();
        let calls = tm_data(&index);
        assert_eq!(
            queries(&calls),
            [
                "files.list",
                "claims.list",
                "reports.list",
                "flags.list",
                "audit.last",
                "settings.show"
            ]
        );
        for c in &calls {
            assert!(
                c.get("params").is_some() && c.get("result").is_some(),
                "{c}"
            );
        }
        // 11.20's settings table: the effective value, "(default)" on a
        // defaulted one, "unset" only for a null value, "none" for a
        // missing default, a blank set-by cell when no event set the key.
        let rows_per_page = calls
            .iter()
            .find(|c| c["query"] == "settings.show")
            .and_then(|c| c["result"].as_array())
            .and_then(|a| a.iter().find(|r| r["key"] == "view.rows_per_page"))
            .cloned()
            .unwrap();
        assert_eq!(
            (&rows_per_page["value"], &rows_per_page["set_by"]),
            (&json!({"t": "int", "v": "500"}), &Value::Null),
            "settings.show gives the 11.19 default with set_by null; {rows_per_page}"
        );
        assert!(
            index.contains("<td><code>view.rows_per_page</code></td><td>500 (default)</td><td>500</td><td></td>"),
            "the index page marks the defaulted value; got {}",
            index
                .find("view.rows_per_page")
                .map_or("(absent)", |i| &index[i..(i + 120).min(index.len())])
        );
        assert!(
            index.contains(
                "<td><code>keep.budget_mib</code></td><td>unset</td><td>none</td><td></td>"
            ),
            "a key with no default and no value reads unset / none; got {}",
            index
                .find("keep.budget_mib")
                .map_or("(absent)", |i| &index[i..(i + 120).min(index.len())])
        );
        let report = std::fs::read_to_string(out.join("reports/T1.html")).unwrap();
        let report_calls = tm_data(&report);
        assert_eq!(queries(&report_calls), ["reports.spans", "claims.list"]);
        // 11.20: a report page reads every claim, not only its own (full
        // review row 24), so its claims.list call is the index page's.
        assert_eq!(
            call(&report_calls, "claims.list", None)["params"],
            call(&calls, "claims.list", None)["params"]
        );
        let file = std::fs::read_to_string(out.join("files/F1.html")).unwrap();
        let file_calls = tm_data(&file);
        assert_eq!(queries(&file_calls), ["files.show", "claims.list"]);
        assert_eq!(
            call(&file_calls, "claims.list", None)["params"]["cited"],
            "F1@v1"
        );
        let c2 = std::fs::read_to_string(out.join("claims/C2.html")).unwrap();
        let c2_calls = tm_data(&c2);
        assert_eq!(
            queries(&c2_calls),
            [
                "claims.show",
                "claims.evidence",
                "files.show",
                "claims.citing_rows",
                "claims.history",
                "files.lineage"
            ],
            "11.20 (M1): one files.show per file the verdict's against names, F1 alone, recorded where the page computes the reason"
        );
        assert_eq!(
            call(&c2_calls, "files.show", None)["params"]["file"],
            "F1",
            "the files.show call names F1"
        );
        assert_eq!(
            call(&c2_calls, "claims.show", None)["params"]["limit"],
            500,
            "claims.show's limit"
        );
        assert_eq!(
            call(&c2_calls, "claims.evidence", None)["params"]["limit"],
            500,
            "claims.evidence's limit"
        );
        let citing_call = call(&c2_calls, "claims.citing_rows", None);
        assert_eq!(
            citing_call["params"],
            json!({"ref": "C2", "limit": 500}),
            "claims.citing_rows takes the ref and the limit (section 10)"
        );
        let citing = &citing_call["result"];
        assert_eq!(citing["version"], "F1@v1", "{citing}");
        assert_eq!(
            citing["row_count"], 2,
            "both of C2's rows are cited by C3; {citing}"
        );
        let mut keys: Vec<String> = citing["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["key"][0]["v"].as_str().unwrap().to_owned())
            .collect();
        keys.sort();
        assert_eq!(keys, ["G1", "G3<b>"], "{citing}");
        for r in citing["rows"].as_array().unwrap() {
            assert_eq!(r["claims"].as_array().unwrap().len(), 1, "{r}");
            assert_eq!(
                r["claims"][0]["ref"], "C3",
                "the claim itself is left out; {r}"
            );
        }
        has(
            &c2,
            "claims/C3.html",
            "the claim page links the citing claim",
        );
        has(
            &c2,
            "2 rows another claim cites",
            "the citing section states its count",
        );
        let c1 = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
        let c1_calls = tm_data(&c1);
        assert_eq!(
            queries(&c1_calls),
            [
                "claims.show",
                "claims.evidence",
                "files.show",
                "claims.citing_rows",
                "claims.history",
                "files.lineage"
            ],
            "every claim page makes the calls 11.20 lists, files.show once per file the verdict's against names (M1), F1 alone"
        );
        let c1_citing = &call(&c1_calls, "claims.citing_rows", None)["result"];
        assert!(
            c1_citing["version"].is_null(),
            "a qualitative claim has no key map; {c1_citing}"
        );
        assert_eq!(c1_citing["row_count"], 0);
    }

    /// 11.20's bound: no block of the claim page grows with the final row
    /// count beyond `view.rows_per_page`. `claims.show` cuts each key map to
    /// `limit` and states its true length; `claims.citing_rows` returns the
    /// first `limit` cited rows and the true count.
    #[test]
    fn the_claim_page_blocks_are_bounded_by_the_limit() {
        let mut fx = project();
        let c2 = ClaimRef::parse("C2").unwrap();
        let show = claims::claims_show(&mut fx.core, c2, Some(1)).unwrap();
        let verdict = show["verdicts"].as_array().unwrap().last().unwrap();
        assert_eq!(
            verdict["key_map_count"], 2,
            "the key map's true length; {verdict}"
        );
        assert_eq!(
            verdict["body"]["key_map"].as_array().unwrap().len(),
            1,
            "the body's key map is cut to the limit; {verdict}"
        );
        assert!(
            verdict["body"]["key_map_hash"].is_string(),
            "the hash of the whole map stays; {verdict}"
        );
        let full = claims::claims_show(&mut fx.core, c2, None).unwrap();
        let full_verdict = full["verdicts"].as_array().unwrap().last().unwrap();
        assert_eq!(full_verdict["body"]["key_map"].as_array().unwrap().len(), 2);
        let citing = claims::claims_citing_rows(&mut fx.core, c2, Some(1)).unwrap();
        assert_eq!(citing["rows"].as_array().unwrap().len(), 1, "{citing}");
        assert_eq!(citing["row_count"], 2, "{citing}");
        assert_eq!(citing["limit"], 1, "{citing}");
        let c1 = ClaimRef::parse("C1").unwrap();
        let qualitative = claims::claims_show(&mut fx.core, c1, Some(1)).unwrap();
        let v = qualitative["verdicts"].as_array().unwrap().last().unwrap();
        assert!(
            v["key_map_count"].is_null() && v["body"]["key_map"].is_null(),
            "a null key map has a null count; {v}"
        );
    }

    /// 11.19 (owner ruling, 2026-12-03): after `settings.unset` the default
    /// is in force for every reader. The view is exported with
    /// `view.rows_per_page` set to 1 (C2's two-row filter result is capped)
    /// and again after the unset: the claim page's cap text and its
    /// queries' `limit`, the index page's settings row, and the embedded
    /// `settings.show` entry all read the default, 500, with no `set_by`.
    #[test]
    fn the_export_after_an_unset_uses_the_default_limit() {
        let mut fx = project();
        settings_set::set(
            &mut fx.core,
            &fx.cap,
            "view.rows_per_page",
            &["1".to_owned()],
        )
        .unwrap();
        let limits = |page: &str| -> Vec<Value> {
            tm_data(page)
                .iter()
                .filter(|c| {
                    matches!(
                        c["query"].as_str(),
                        Some("claims.show" | "claims.evidence" | "claims.citing_rows")
                    )
                })
                .map(|c| c["params"]["limit"].clone())
                .collect()
        };
        let capped = fx.tmp.path().join("review-capped");
        export(&mut fx.core, &fx.cap, &capped).unwrap();
        let c2 = std::fs::read_to_string(capped.join("claims/C2.html")).unwrap();
        assert!(
            c2.contains("capped at 1 rows") && c2.contains("(first 1 shown)"),
            "with the setting at 1 the page says so and caps the filter's two rows; got {}",
            excerpt(&c2, "capped at")
        );
        assert_eq!(limits(&c2), vec![json!(1), json!(1), json!(1)], "{c2}");

        settings_set::unset(&mut fx.core, &fx.cap, "view.rows_per_page").unwrap();
        let out = fx.tmp.path().join("review-unset");
        export(&mut fx.core, &fx.cap, &out).unwrap();
        let c2 = std::fs::read_to_string(out.join("claims/C2.html")).unwrap();
        assert!(
            c2.contains("capped at 500 rows") && !c2.contains("shown)"),
            "after the unset the default limit is in force and nothing is capped; got {}",
            excerpt(&c2, "capped at")
        );
        assert_eq!(
            limits(&c2),
            vec![json!(500), json!(500), json!(500)],
            "every query of the page takes the default limit; {c2}"
        );
        let index = std::fs::read_to_string(out.join("index.html")).unwrap();
        assert!(
            index.contains("<td><code>view.rows_per_page</code></td><td>500 (default)</td><td>500</td><td></td>"),
            "the index page shows the default as after no set at all; got {}",
            excerpt(&index, "view.rows_per_page")
        );
        let row = tm_data(&index)
            .iter()
            .find(|c| c["query"] == "settings.show")
            .and_then(|c| c["result"].as_array())
            .and_then(|a| a.iter().find(|r| r["key"] == "view.rows_per_page"))
            .cloned()
            .unwrap();
        assert_eq!(
            (&row["value"], &row["set_by"]),
            (&json!({"t": "int", "v": "500"}), &Value::Null),
            "settings.show after an unset: the default, no event; {row}"
        );
    }

    /// Section 10: `claims.citing_rows` does not apply to a claim whose own
    /// steps hold a `group`, since its key map holds `by` tuples and not
    /// row keys. C4 groups `F1@v1` by `gene_id`, so each of its `by` tuples
    /// equals a row key C2 and C3 cite; it gets `applies` false, no version,
    /// and no rows, C2's citing rows still name C3 alone, and the claim page
    /// says the section does not apply (11.20), never an empty list.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "the grouped claim is built, queried, and its page read, each with its message"
    )]
    fn a_grouped_claim_gets_no_citing_rows_and_the_not_applicable_text() {
        let mut fx = project();
        fx.write(
            "report.md",
            "[Three genes <script>alert(3)</script>]{.claim ref=C1}. [Two are up]{.claim ref=C2}. [Both up genes]{.claim ref=C3}. [Three groups]{.claim ref=C4}.\n",
        );
        report_add::add(&mut fx.core, &fx.cap, Path::new("report.md")).unwrap();
        let steps = fx.write(
            "steps-grouped.json",
            &json!({
                "steps": 1, "tables": {"de": "F1@v1"}, "from": "de",
                "ops": [{"op": "group", "v": 1, "by": ["gene_id"],
                         "aggregates": [{"as": "n", "fn": "count", "column": "lfc"}]}]
            })
            .to_string(),
        );
        let assert = fx.write(
            "assert-grouped.json",
            &json!({"assert": 1, "kind": "count", "op": "eq", "expected": {"t": "int", "v": "3"}})
                .to_string(),
        );
        claim_add::add(
            &mut fx.core,
            &fx.cap,
            &claim_add::Args {
                report: "T1".into(),
                expected_ref: None,
                sentence: "Three groups".into(),
                cited: vec!["F1@v1".into()],
                steps_file: Some(steps),
                assert_file: Some(assert),
                kind: Kind::Quantitative,
                qualifiers: None,
                keep_confirmed: false,
            },
        )
        .unwrap();
        let c4 = ClaimRef::parse("C4").unwrap();
        let show = claims::claims_show(&mut fx.core, c4, None).unwrap();
        let verdict = show["verdicts"].as_array().unwrap().last().unwrap();
        let key_map = verdict["body"]["key_map"].as_array().unwrap();
        assert!(
            key_map.iter().any(|t| t[0]["v"] == "G1"),
            "looked for C4's by tuple G1, which equals a row key C2 and C3 cite; key map {key_map:?}"
        );
        let citing = claims::claims_citing_rows(&mut fx.core, c4, None).unwrap();
        assert_eq!(
            citing["applies"], false,
            "looked for applies false on the grouped claim; {citing}"
        );
        assert!(
            citing["version"].is_null(),
            "looked for a null version on the grouped claim; {citing}"
        );
        assert_eq!(
            citing["rows"],
            json!([]),
            "looked for no citing rows on the grouped claim, whose by tuples equal other claims' row keys; {citing}"
        );
        assert_eq!(
            citing["row_count"], 0,
            "looked for a zero row count on the grouped claim; {citing}"
        );
        let c2 = ClaimRef::parse("C2").unwrap();
        let c2_citing = claims::claims_citing_rows(&mut fx.core, c2, None).unwrap();
        assert_eq!(
            c2_citing["applies"], true,
            "looked for applies true on an ungrouped claim; {c2_citing}"
        );
        for r in c2_citing["rows"].as_array().unwrap() {
            let refs: Vec<&str> = r["claims"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["ref"].as_str().unwrap())
                .collect();
            assert_eq!(
                refs,
                ["C3"],
                "looked for C3 alone on C2's row, the grouped C4 left out (11.17); {r}"
            );
        }

        let out = fx.tmp.path().join("review");
        export(&mut fx.core, &fx.cap, &out).unwrap();
        let page = std::fs::read_to_string(out.join("claims/C4.html")).unwrap();
        has(
            &page,
            "This section does not apply to a grouped claim",
            "the grouped claim's page says the citing-rows section does not apply",
        );
        lacks(
            &page,
            "rows another claim cites",
            "the grouped claim's page states no count of citing rows",
        );
        lacks(
            &page,
            "<th>Row</th><th>Claims</th>",
            "the grouped claim's page shows no citing-rows table",
        );
        lacks(
            &page,
            "citing these rows</h2>\n<p>None.</p>",
            "the grouped claim's page never shows an empty list under the citing-rows head",
        );
        let calls = tm_data(&page);
        assert_eq!(
            queries(&calls),
            [
                "claims.show",
                "claims.evidence",
                "files.show",
                "claims.citing_rows",
                "claims.history",
                "files.lineage"
            ],
            "11.20's order, files.show once for F1, the one file C4's verdict names (M1)"
        );
        let c4_citing = &call(&calls, "claims.citing_rows", None)["result"];
        assert_eq!(
            c4_citing["applies"], false,
            "looked for applies false in the page's claims.citing_rows entry; {c4_citing}"
        );
        let c2_page = std::fs::read_to_string(out.join("claims/C2.html")).unwrap();
        lacks(
            &c2_page,
            "does not apply to a grouped claim",
            "an ungrouped claim's page keeps its citing-rows list",
        );
    }

    /// A short excerpt of `page` around the first occurrence of `needle`,
    /// or its opening when the needle is absent, so a failure reads from
    /// the host output alone.
    fn excerpt(page: &str, needle: &str) -> String {
        let window = 160;
        if let Some(at) = page.find(needle) {
            let lo = page[..at]
                .char_indices()
                .rev()
                .nth(window)
                .map_or(0, |(i, _)| i);
            let hi = page[at..]
                .char_indices()
                .nth(needle.len() + window)
                .map_or(page.len(), |(i, _)| at + i);
            format!("...{}...", &page[lo..hi])
        } else {
            let hi = page
                .char_indices()
                .nth(window)
                .map_or(page.len(), |(i, _)| i);
            format!("(absent) page opens: {}...", &page[..hi])
        }
    }

    /// `page` holds `needle`.
    fn has(page: &str, needle: &str, why: &str) {
        assert!(
            page.contains(needle),
            "{why}: looked for {needle:?}; {}",
            excerpt(page, needle)
        );
    }

    /// `page` does not hold `needle`.
    fn lacks(page: &str, needle: &str, why: &str) {
        assert!(
            !page.contains(needle),
            "{why}: found {needle:?}; {}",
            excerpt(page, needle)
        );
    }

    /// The pages escape every untrusted value and show an outcome word only
    /// for that outcome (G1, 7.3): C2's recorded verdict is evidence holds
    /// and assertion fails, so its page says holds once, in the "Evidence
    /// exists" row, and fails in the "Assertion" row and the recomputation.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one assertion per rendered value, each with its excerpt"
    )]
    fn pages_escape_untrusted_text_and_never_show_holds_for_another_outcome() {
        let mut fx = project();
        let out = fx.tmp.path().join("review");
        export(&mut fx.core, &fx.cap, &out).unwrap();
        let file = std::fs::read_to_string(out.join("files/F1.html")).unwrap();
        has(&file, "DE <em>table</em>", "the title is Markdown");
        lacks(&file, "<script>alert(4)", "the title is sanitized");
        lacks(&file, "<script>alert(1)", "the description is sanitized");
        // The template's escaper writes `<` and `>` as `&#60;` and `&#62;`
        // (the step tables on the claim page, written by the table renderer,
        // use `&lt;` and `&gt;`); either is the character escaped.
        has(
            &file,
            "<td>note&#60;b&#62;</td>",
            "the parse spec lists the column name as text",
        );
        lacks(
            &file,
            "note<b>",
            "the column name never reaches the file page raw",
        );
        // 11.20's file page shows no rows: the key cell is not on it in any
        // form, so only its raw form is checked for here; the claim page
        // below shows it escaped.
        lacks(
            &file,
            "G3<b>",
            "the key cell's markup never reaches the file page raw",
        );
        has(
            &file,
            "claims/C2.html",
            "the file page links the claims citing F1@v1",
        );

        let c2 = std::fs::read_to_string(out.join("claims/C2.html")).unwrap();
        has(&c2, "G3&lt;b&gt;", "the cell is text");
        lacks(&c2, "G3<b>", "the cell's markup never reaches the page raw");
        has(
            &c2,
            "<th>note&lt;b&gt; <span class=\"muted\">str</span></th>",
            "the step tables head the column with its name as text",
        );
        lacks(
            &c2,
            "note<b>",
            "the column name never reaches the claim page raw",
        );
        has(
            &c2,
            "<th>Evidence exists</th><td><span class=\"verdict evidence holds\">holds</span>",
            "C2's evidence exists (7.3: the whole file is on disk and matches)",
        );
        has(
            &c2,
            "<th>Assertion</th><td><span class=\"verdict assertion fails\">fails</span>",
            "C2's assertion fails (count 2, expected 99)",
        );
        lacks(
            &c2,
            "<th>Assertion</th><td><span class=\"verdict assertion holds\">",
            "G1: a failing assertion is never shown as holds",
        );
        has(
            &c2,
            "Recomputed now: assertion <span class=\"verdict assertion fails\">fails</span>.",
            "the recomputed assertion fails, with no overall verdict word beside it",
        );
        assert_eq!(
            c2.matches(">holds<").count(),
            1,
            "G1: holds appears once on C2, in the Evidence exists row; {}",
            excerpt(&c2, ">holds<")
        );
        has(
            &c2,
            "id=\"tm-review\"",
            "the review block is on a claim page",
        );
        has(&c2, "static/actions.js", "the review script is linked");
        has(&c2, "Step 0: the cited table", "step 0 is the cited table");
        has(&c2, "Step 1: filter", "the filter step follows");
        // The template's escaper writes `>` as `&#62;`; the table renderer's
        // writes `&gt;`. Either is the character escaped; the raw text is not.
        let escaped = ["Keep rows where lfc &#62; 0", "Keep rows where lfc &gt; 0"];
        assert!(
            escaped.iter().any(|e| c2.contains(e)),
            "the step description is escaped text: looked for one of {escaped:?}; {}",
            excerpt(&c2, "Keep rows where")
        );
        lacks(
            &c2,
            "Keep rows where lfc > 0",
            "the step description's > never reaches the page raw",
        );
        has(&c2, "G3&lt;b&gt;", "the key cell is in the step tables");

        let c1 = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
        has(
            &c1,
            "no system check",
            "a qualitative claim has no assertion check",
        );
        has(
            &c1,
            "<th>Evidence exists</th><td><span class=\"verdict evidence holds\">holds</span>",
            "C1's evidence exists",
        );
        has(&c1, "in this dataset", "the qualifier is shown");
        lacks(&c1, "<script>alert(2)", "the qualifier is sanitized");
        has(&c1, "Three genes", "the sentence is shown");
        lacks(&c1, "<script>alert(3)", "the sentence is sanitized");
        has(&c1, "<em>fine</em>", "the review note is Markdown");
        has(&c1, "looks", "the review note's text is shown");
        lacks(&c1, "<script>alert(5)", "the review note is sanitized");
        lacks(&c1, "onclick", "no inline event handler on a claim page");

        // The `tm-data` and `tm-review` blocks of every page hold no raw `<`.
        for rel in [
            "index.html",
            "flags.html",
            "audit.html",
            "reports/T1.html",
            "claims/C1.html",
            "claims/C2.html",
            "claims/C3.html",
            "files/F1.html",
        ] {
            let html = std::fs::read_to_string(out.join(rel)).unwrap();
            for id in ["tm-data", "tm-review"] {
                let marker = format!("id=\"{id}\">");
                let Some(at) = html.find(&marker) else {
                    continue;
                };
                let start = at + marker.len();
                let end = start + html[start..].find("</script>").unwrap();
                let block = &html[start..end];
                assert!(
                    !block.contains('<') && !block.contains('>') && !block.contains('&'),
                    "{rel}: the {id} block holds a raw character; {}",
                    excerpt(block, "<")
                );
            }
            lacks(
                &html,
                "G3<b>",
                &format!("{rel}: the key cell's markup reaches no page raw"),
            );
            lacks(
                &html,
                "note<b>",
                &format!("{rel}: the column name's markup reaches no page raw"),
            );
            lacks(
                &html,
                "<script>alert",
                &format!(
                    "{rel}: no script element from the title, description, sentence, qualifier, or note reaches a page"
                ),
            );
        }
        let index = std::fs::read_to_string(out.join("index.html")).unwrap();
        let report = std::fs::read_to_string(out.join("reports/T1.html")).unwrap();
        assert!(
            report.matches("Three genes").count() >= 2,
            "the report page shows C1's recorded sentence and current text, both sanitized; {}",
            excerpt(&report, "Three genes")
        );
        has(&index, "Three genes", "the index shows C1's sentence");
        has(&index, "promoted, not reviewed", "the open flag is listed");
        has(&index, "assertion fails", "C2's flag is listed");
        has(
            &index,
            "<span class=\"checks not-all-hold\">assertion <span class=\"verdict assertion fails\">fails</span>; evidence <span class=\"verdict evidence holds\">holds</span></span>",
            "the index lists C2's failing check first and withholds the holds color (11.20)",
        );
        has(
            &index,
            "<span class=\"checks all-hold\">evidence <span class=\"verdict evidence holds\">holds</span>; assertion <span class=\"muted\">no system check</span></span>",
            "the index shows C1, whose one check holds, as all-hold",
        );
        lacks(
            &index,
            "<span class=\"checks not-all-hold\">evidence <span class=\"verdict evidence holds\">holds</span>",
            "no not-all-hold cell leads with holds",
        );
        has(
            &report,
            "<th>Evidence</th><th>Assertion</th>",
            "the report page names both checks in its column heads",
        );
        // 11.20: a claim has no overall verdict word, so the one cell that
        // lists its checks is headed "Checks" on the index and file pages.
        for (name, page) in [("index", &index), ("file", &file)] {
            has(
                page,
                "<th>Sentence</th><th>Checks</th>",
                &format!("the {name} page heads the checks column Checks"),
            );
            lacks(
                page,
                "<th>Verdict</th>",
                &format!("the {name} page has no column headed Verdict"),
            );
        }
        lacks(&index, "onclick", "no inline event handler on the index");
    }

    /// 11.20: a page query refused with a catalog error is a
    /// `{query, params, error}` entry, and the section that needed it says
    /// it is not available with the code; the export goes on. The table's
    /// bytes are made unavailable (`E3203`): the owner kept `F1@v1` as its
    /// fingerprint only before the claims (so no add kept its bytes), then
    /// the file is deleted and the parse cache emptied.
    #[test]
    fn a_refused_query_is_an_error_entry_and_an_unavailable_section() {
        let mut fx = project_after(|fx| {
            file_attrs::keep(&mut fx.core, &fx.cap, "F1@v1", true, false).unwrap();
        });
        std::fs::remove_file(fx.repo.join("de.tsv")).unwrap();
        let cache = fx.core.project.parse_cache_dir();
        if cache.exists() {
            std::fs::remove_dir_all(&cache).unwrap();
        }
        let out = fx.tmp.path().join("review");
        export(&mut fx.core, &fx.cap, &out).unwrap();
        let c2 = std::fs::read_to_string(out.join("claims/C2.html")).unwrap();
        let calls = tm_data(&c2);
        let evidence = calls
            .iter()
            .find(|c| c["query"] == "claims.evidence")
            .expect("the claims.evidence call is embedded");
        assert_eq!(
            evidence["error"]["code"], "E3203",
            "the refused call's entry carries the 11.12 error object; {evidence}"
        );
        assert!(
            evidence.get("result").is_none(),
            "a refused call has no result; {evidence}"
        );
        assert_eq!(evidence["params"]["limit"], 500, "{evidence}");
        has(
            &c2,
            "This section is not available: <code>claims.evidence</code> was refused with <code>E3203</code>",
            "the Evidence section names the refusal and its code",
        );
        lacks(
            &c2,
            "No step table could be shown",
            "the refusal replaces the empty-section text",
        );
        has(
            &c2,
            "<th>Evidence exists</th>",
            "the recorded verdict is still shown",
        );
    }

    /// 11.20's audit report rule: the pages link the report only when the
    /// export holds it. An audit written to the record is brought over (its
    /// JSON copied, its page rendered from that JSON) and linked; one
    /// written with `--out` to another directory is not in the record, so
    /// nothing is written and the pages show the hash and say the report is
    /// not in this export; so does one whose JSON was edited or removed,
    /// while an edited or missing stored page changes nothing.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one export per audit report case, each with its assertions"
    )]
    fn the_audit_report_is_linked_only_when_the_export_holds_it() {
        use crate::audit::{Args as AuditArgs, audit};

        let mut fx = project();
        let elsewhere = fx.tmp.path().join("elsewhere");
        let report = audit(
            &mut fx.core,
            &fx.cap,
            &AuditArgs {
                out: Some(elsewhere.clone()),
                ..AuditArgs::default()
            },
        )
        .unwrap();
        assert!(report.html_path.starts_with(&elsewhere), "{report:?}");
        let hash = report.report_hash.as_str();
        let rel = crate::audit::relative_html_path(hash);
        let out = fx.tmp.path().join("review-without-report");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            written.audit_copied,
            Vec::<String>::new(),
            "nothing to copy: the record holds no report"
        );
        assert!(!out.join(&rel).exists(), "{rel} is not in the export");
        let audit_page = std::fs::read_to_string(out.join("audit.html")).unwrap();
        has(
            &audit_page,
            &format!(
                "<code>{}</code> (the report is not in this export",
                escape(hash)
            ),
            "the audit page shows the hash and says the report is absent",
        );
        lacks(
            &audit_page,
            &format!("href=\"{rel}\""),
            "the audit page links no file the export lacks",
        );
        let index = std::fs::read_to_string(out.join("index.html")).unwrap();
        has(
            &index,
            &format!("<code>{}</code> (not in this export)", escape(hash)),
            "the index's last-audit line follows the same rule",
        );
        lacks(
            &index,
            &format!("href=\"{rel}\""),
            "no dead link on the index",
        );

        // An audit written to the record: copied and linked.
        let report = audit(&mut fx.core, &fx.cap, &AuditArgs::default()).unwrap();
        let hash = report.report_hash.as_str();
        let rel = crate::audit::relative_html_path(hash);
        let out = fx.tmp.path().join("review-with-report");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            written.audit_copied,
            vec![rel.clone(), rel.replace(".html", ".json")],
            "the record's report files are copied"
        );
        assert!(out.join(&rel).is_file(), "{rel} is in the export");
        let audit_page = std::fs::read_to_string(out.join("audit.html")).unwrap();
        has(
            &audit_page,
            &format!("<a href=\"{rel}\"><code>{}</code></a>", escape(hash)),
            "the audit page links the copied report",
        );
        lacks(
            &audit_page,
            "not in this export",
            "the page does not say the report is absent when it is there",
        );
        // Re-audit t7: the page names the last completed audit and says a
        // stopped audit is not shown.
        has(
            &audit_page,
            "<h1>Last completed audit</h1>",
            "the audit page is headed as the last completed audit",
        );
        has(
            &audit_page,
            "An audit that stopped on an integrity finding records no event and is not shown here",
            "the audit page says a stopped audit is not shown",
        );
        let index = std::fs::read_to_string(out.join("index.html")).unwrap();
        has(
            &index,
            &format!("<a href=\"{rel}\"><code>{}</code></a>", escape(hash)),
            "the index links the copied report",
        );
        has(
            &index,
            "<h2>Last completed audit</h2>",
            "the index's audit line is headed as the last completed audit",
        );

        // The page is this binary's render of the copied JSON (section 9's
        // `view.export` row; f3).
        let json_rel = rel.replace(".html", ".json");
        let record_root = fx.core.project.record.root().to_path_buf();
        let rendered_from = |json_path: &Path| -> String {
            let value: Value =
                serde_json::from_str(&std::fs::read_to_string(json_path).unwrap()).unwrap();
            crate::audit::html(&value, &EventId::parse(hash).unwrap())
        };
        assert_eq!(
            std::fs::read_to_string(out.join(&rel)).unwrap(),
            rendered_from(&out.join(&json_rel)),
            "looked for the exported {rel} to equal audit::html of the exported {json_rel}"
        );
        assert_eq!(
            std::fs::read(out.join(&json_rel)).unwrap(),
            std::fs::read(record_root.join(&json_rel)).unwrap(),
            "looked for the exported {json_rel} to be a copy of the record's"
        );

        // Review f9: the record's JSON reformatted with whitespace still
        // hashes to its name (the canonical object is unchanged), and the
        // export writes the verified object's canonical text, not the
        // record's bytes read a second time.
        let json_file = record_root.join(&json_rel);
        let canonical_text = std::fs::read_to_string(&json_file).unwrap();
        let value: Value = serde_json::from_str(&canonical_text).unwrap();
        let pretty = serde_json::to_string_pretty(&value).unwrap();
        assert_ne!(
            pretty, canonical_text,
            "looked for a reformatted text that differs from the canonical one"
        );
        std::fs::write(&json_file, &pretty).unwrap();
        let out = fx.tmp.path().join("review-with-reformatted-json");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            (&written.audit_copied, &written.audit_skipped),
            (&vec![rel.clone(), json_rel.clone()], &Vec::<String>::new()),
            "looked for the report in the export after the record's JSON was reformatted (it still hashes to its name); got copied {:?} skipped {:?}",
            written.audit_copied,
            written.audit_skipped
        );
        assert_eq!(
            std::fs::read_to_string(out.join(&json_rel)).unwrap(),
            canonical_text,
            "looked for the exported {json_rel} to be the verified object's canonical text plus a newline, not the reformatted record file"
        );
        assert_eq!(
            std::fs::read_to_string(out.join(&rel)).unwrap(),
            rendered_from(&out.join(&json_rel)),
            "looked for the exported {rel} to equal audit::html of the exported {json_rel}"
        );
        std::fs::write(&json_file, &canonical_text).unwrap();

        // Follow-up f3: the record's page edited outside its tm-data block
        // (a rendered heading) is not what the export serves; the export
        // renders the page from the JSON, so the report is still in it.
        let html_file = record_root.join(&rel);
        let page = std::fs::read_to_string(&html_file).unwrap();
        let tampered = page.replacen(
            "<h2>Verdict changes</h2>",
            "<h2>Verdict changes</h2><p>none</p>",
            1,
        );
        assert_ne!(
            tampered,
            page,
            "looked for the Verdict changes heading to edit in {}",
            html_file.display()
        );
        std::fs::write(&html_file, &tampered).unwrap();
        let out = fx.tmp.path().join("review-with-edited-page");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            (&written.audit_copied, &written.audit_skipped),
            (&vec![rel.clone(), json_rel.clone()], &Vec::<String>::new()),
            "looked for the report in the export (its page rendered from the JSON) after an edit to the stored page; got copied {:?} skipped {:?}",
            written.audit_copied,
            written.audit_skipped
        );
        let exported = std::fs::read_to_string(out.join(&rel)).unwrap();
        assert_eq!(
            exported,
            rendered_from(&record_root.join(&json_rel)),
            "looked for the exported {rel} to equal audit::html of the record's {json_rel}, not the edited stored page"
        );
        assert!(
            !exported.contains("<h2>Verdict changes</h2><p>none</p>"),
            "looked for the stored page's edit absent from the exported {rel}"
        );
        let audit_page = std::fs::read_to_string(out.join("audit.html")).unwrap();
        has(
            &audit_page,
            &format!("<a href=\"{rel}\"><code>{}</code></a>", escape(hash)),
            "the audit page links the rendered report",
        );
        std::fs::write(&html_file, &page).unwrap();

        // The record's page missing altogether: the JSON is there and hashes
        // to its name, so the export still holds the report.
        std::fs::remove_file(&html_file).unwrap();
        let out = fx.tmp.path().join("review-with-missing-page");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            (&written.audit_copied, &written.audit_skipped),
            (&vec![rel.clone(), json_rel.clone()], &Vec::<String>::new()),
            "looked for the report in the export with the record's page missing; got copied {:?} skipped {:?}",
            written.audit_copied,
            written.audit_skipped
        );
        assert_eq!(
            std::fs::read_to_string(out.join(&rel)).unwrap(),
            rendered_from(&record_root.join(&json_rel)),
            "looked for the exported {rel} rendered from the record's {json_rel}"
        );
        std::fs::write(&html_file, &page).unwrap();

        // Review n5, under f3: the record's JSON edited in place no longer
        // hashes to its name; the export writes neither file, records both
        // as skipped, and the pages say the report is not in this export.
        let json_file = record_root.join(&json_rel);
        let text = std::fs::read_to_string(&json_file).unwrap();
        let edited = text.replacen("\"audit\":1", "\"audit\":2", 1);
        assert_ne!(
            edited,
            text,
            "looked for \"audit\":1 to edit in {}",
            json_file.display()
        );
        std::fs::write(&json_file, edited).unwrap();
        let out = fx.tmp.path().join("review-with-edited-report");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            (&written.audit_copied, &written.audit_skipped),
            (&Vec::<String>::new(), &vec![rel.clone(), json_rel.clone()]),
            "looked for both files skipped and none written after the JSON was edited; got copied {:?} skipped {:?}",
            written.audit_copied,
            written.audit_skipped
        );
        assert!(
            !out.join(&rel).exists() && !out.join(&json_rel).exists(),
            "looked for neither {rel} nor {json_rel} in the export: an edited report is not served under its hash"
        );
        let audit_page = std::fs::read_to_string(out.join("audit.html")).unwrap();
        has(
            &audit_page,
            "the report is not in this export",
            "the audit page says the edited report is absent",
        );
        lacks(
            &audit_page,
            &format!("href=\"{rel}\""),
            "the audit page links no file the export lacks",
        );
        let index = std::fs::read_to_string(out.join("index.html")).unwrap();
        lacks(
            &index,
            &format!("href=\"{rel}\""),
            "the index links no file the export lacks",
        );
        std::fs::write(&json_file, &text).unwrap();

        // The record's JSON absent, its page present: the page alone is not
        // the report, so the export holds nothing and says so.
        std::fs::remove_file(&json_file).unwrap();
        let out = fx.tmp.path().join("review-with-missing-json");
        let written = export(&mut fx.core, &fx.cap, &out).unwrap();
        assert_eq!(
            (&written.audit_copied, &written.audit_skipped),
            (&Vec::<String>::new(), &vec![rel.clone(), json_rel.clone()]),
            "looked for both files skipped with the record's JSON absent and its page present; got copied {:?} skipped {:?}",
            written.audit_copied,
            written.audit_skipped
        );
        assert!(
            !out.join(&rel).exists(),
            "looked for no {rel} in the export: a stored page is never copied"
        );
    }

    #[test]
    fn the_output_directory_must_be_empty_apart_from_audit() {
        let mut fx = project();
        let out = fx.tmp.path().join("review");
        std::fs::create_dir_all(out.join("audit")).unwrap();
        export(&mut fx.core, &fx.cap, &out).unwrap();
        let again = export(&mut fx.core, &fx.cap, &out).unwrap_err();
        assert_eq!(again.catalog_code(), Some(Code::E8001));
        let file = fx.tmp.path().join("afile");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(
            export(&mut fx.core, &fx.cap, &file)
                .unwrap_err()
                .catalog_code(),
            Some(Code::E8001)
        );
    }
}

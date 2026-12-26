//! The gate A page set (11.20; item 79's `pages.rs`): one builder per page,
//! each made from read-interface calls alone (item 78) and recorded as the
//! page's `tm-data`. The view models the templates render hold plain text,
//! which the templates escape, and HTML fragments named `*_html`, which
//! [`super::markdown`] or the table renderer produced and the templates
//! insert as they are.

use std::collections::BTreeMap;

use askama::Template;
use serde_json::{Value, json};
use tm_claims::claim::{Kind, State};
use tm_files::Level;
use tm_formats::id::{ClaimRef, FileHandle, ReportHandle, VersionHandle};

use crate::ops::Core;
use crate::read::claims::{self, ListFilter as ClaimFilter};
use crate::read::files::{self, ListFilter as FileFilter};
use crate::read::{Flag, audit, flags, reports, settings};
use crate::view::actions::Export;
use crate::view::{
    Call, Page, TableStyle, checks_html, document, markdown, markdown_inline, outcome_html,
    thousands, typed_table, typed_text,
};
use crate::{Error, Result};

// ------------------------------------------------------------ view models

/// A flag or label as the pages show it (section 10's one shape).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagView {
    /// `flag` or `label`.
    pub kind: String,
    /// The 5.6 name.
    pub name: String,
    /// `claim`, `span`, `file`, `version`.
    pub subject_kind: String,
    /// The subject.
    pub subject: String,
    /// The page the subject has, relative to the export root.
    pub subject_href: Option<String>,
    /// The reason.
    pub reason: String,
    /// The clearing action.
    pub next: String,
}

/// A link to a claim page with its state, sentence, and verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimLink {
    /// The ref.
    pub claim_ref: String,
    /// `claims/<ref>.html`, relative to the page.
    pub href: String,
    /// The state.
    pub state: String,
    /// The sentence, sanitized.
    pub sentence_html: String,
    /// The current verdict, as outcome spans.
    pub verdict_html: String,
}

/// A link to another page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The text.
    pub name: String,
    /// The target, relative to the page.
    pub href: String,
}

/// A report row of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportLink {
    /// `T<n>`.
    pub report: String,
    /// `reports/T<n>.html`.
    pub href: String,
    /// The repository-relative path.
    pub path: String,
    /// Span count.
    pub spans: u64,
    /// Drifted spans.
    pub drifted: u64,
    /// Spans whose drift is not checkable.
    pub not_checkable: u64,
}

/// A file row of the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLink {
    /// `F<n>`.
    pub file: String,
    /// `files/F<n>.html`.
    pub href: String,
    /// The path.
    pub path: String,
    /// The title, sanitized.
    pub title_html: String,
    /// The latest version handle, or `none`.
    pub latest: String,
    /// The cited count.
    pub cited: u64,
}

/// A setting row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingView {
    /// The key.
    pub key: String,
    /// The effective value's text (11.20): a defaulted value followed by
    /// ` (default)`, `unset` only for a `null` value.
    pub value: String,
    /// The default's text, `none` when the key has none.
    pub default: String,
    /// The event that set it, blank when none did.
    pub set_by: String,
}

/// A name and a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    /// The name.
    pub name: String,
    /// The value.
    pub value: String,
}

/// The last completed audit as the pages show it (11.20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditView {
    /// The `audit.completed` event.
    pub event: String,
    /// When.
    pub at: String,
    /// `since`.
    pub since: Option<String>,
    /// The report hash.
    pub report_hash: String,
    /// The report's path relative to the page, when the export holds the
    /// report (11.20); `None` links nothing and says so.
    pub href: Option<String>,
    /// The counts.
    pub counts: Vec<Pair>,
    /// The counts in one sentence.
    pub summary: String,
}

/// `index.html`.
#[derive(Template, Debug)]
#[template(path = "index.html")]
pub struct IndexPage {
    /// When the export was made.
    pub exported_at: String,
    /// The chain head.
    pub chain_head: String,
    /// Registered files.
    pub n_files: usize,
    /// Claims.
    pub n_claims: usize,
    /// Reports.
    pub n_reports: usize,
    /// Open flags.
    pub n_flags: usize,
    /// Labels.
    pub n_labels: usize,
    /// Open flags (kind `flag`).
    pub flags: Vec<FlagView>,
    /// Every claim.
    pub claims: Vec<ClaimLink>,
    /// Every report.
    pub reports: Vec<ReportLink>,
    /// Every file.
    pub files: Vec<FileLink>,
    /// The settings.
    pub settings: Vec<SettingView>,
    /// The last completed audit.
    pub audit: Option<AuditView>,
}

/// One span of a report page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanView {
    /// Line.
    pub line: u64,
    /// Position on the line.
    pub pos: u64,
    /// The ref.
    pub claim_ref: String,
    /// The claim page, when the ref is a claim.
    pub href: Option<String>,
    /// The claim's state.
    pub state: Option<String>,
    /// The section kind.
    pub section_kind: Option<String>,
    /// The recorded sentence, sanitized.
    pub sentence_html: Option<String>,
    /// The current text as scanned, rendered as the recorded sentence is
    /// (sanitized Markdown), so the two columns look alike (11.20).
    pub text_html: String,
    /// The drift state's word.
    pub drift: String,
    /// Its CSS class.
    pub drift_class: String,
    /// The evidence outcome.
    pub verdict_html: String,
    /// The assertion outcome.
    pub assertion_html: String,
    /// The claim's open flags.
    pub flags: Vec<FlagView>,
}

/// `reports/T<n>.html`.
#[derive(Template, Debug)]
#[template(path = "report.html")]
pub struct ReportPage {
    /// `T<n>`.
    pub report: String,
    /// The path.
    pub path: String,
    /// The spans in file order.
    pub spans: Vec<SpanView>,
}

/// One step of a claim page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepView {
    /// `Step 2: filter`.
    pub title: String,
    /// The 11.18.4 sentence.
    pub description: Option<String>,
    /// The true row count, with separators.
    pub row_count: String,
    /// Rows shown.
    pub shown: usize,
    /// The table is capped.
    pub capped: bool,
    /// The table.
    pub table_html: String,
    /// The final step.
    pub is_final: bool,
}

/// A row the assertion names beyond the final step's cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeyondView {
    /// `row`, `left`, or `right`.
    pub role: String,
    /// Its position, with separators.
    pub position: String,
    /// The true row count.
    pub of: String,
    /// The row as a one-row table.
    pub table_html: String,
}

/// The recorded verdict of the current revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerdictView {
    /// The evidence outcome.
    pub evidence_html: String,
    /// Its detail.
    pub evidence_detail: Option<String>,
    /// The assertion outcome.
    pub assertion_html: String,
    /// What was observed against what was expected.
    pub assertion_text: Option<String>,
    /// The error.
    pub error: Option<String>,
    /// When.
    pub at: String,
    /// `against`.
    pub against: String,
    /// The event.
    pub event: String,
    /// The version block.
    pub versions: Vec<Pair>,
    /// The generated SQL.
    pub sql: String,
}

/// A page query refused with a catalog error (11.20): the section that
/// needed its result shows the code and says it is not available.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The section 10 query name.
    pub query: String,
    /// The catalog code.
    pub code: String,
    /// The error's message.
    pub message: String,
}

impl Refusal {
    fn new(query: &str, error: &Value) -> Refusal {
        Refusal {
            query: query.to_owned(),
            code: text(&error["code"]),
            message: text(&error["message"]),
        }
    }
}

/// A review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewView {
    /// When.
    pub at: String,
    /// The outcome.
    pub outcome: String,
    /// The note, sanitized.
    pub note_html: String,
    /// The revision reviewed.
    pub revision: String,
}

/// Other claims on one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitingView {
    /// The key tuple's text.
    pub key: String,
    /// The other claims.
    pub claims: Vec<ClaimLink>,
}

/// A lineage node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeView {
    /// The node's kind.
    pub kind: String,
    /// The path or title.
    pub name: String,
    /// The file page.
    pub href: String,
    /// The fingerprint.
    pub fingerprint: String,
    /// Labels on the node.
    pub labels: Vec<String>,
}

/// One cited version's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeView {
    /// The version.
    pub version: String,
    /// The nodes.
    pub nodes: Vec<NodeView>,
}

/// One history event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryView {
    /// `seq`.
    pub seq: String,
    /// The type.
    pub ty: String,
    /// When.
    pub at: String,
    /// The ID.
    pub event: String,
}

/// One revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionView {
    /// When.
    pub at: String,
    /// The sentence, sanitized.
    pub sentence_html: String,
    /// The event.
    pub event: String,
}

/// `claims/<ref>.html`.
#[derive(Template, Debug)]
#[template(path = "claim.html")]
pub struct ClaimPage {
    /// The ref.
    pub claim_ref: String,
    /// The kind.
    pub kind: String,
    /// The state.
    pub state: String,
    /// The sentence, sanitized.
    pub sentence_html: String,
    /// The qualifiers, sanitized.
    pub qualifiers_html: Option<String>,
    /// The report.
    pub report: Option<Link>,
    /// The claim this one supersedes.
    pub supersedes: Option<Link>,
    /// The claim that superseded this one.
    pub superseded_by: Option<Link>,
    /// The cited versions.
    pub cited: Vec<Link>,
    /// The citations, as text.
    pub citations: Vec<String>,
    /// The current revision's assertion, in words.
    pub assertion_words: Option<String>,
    /// The current revision.
    pub revision: String,
    /// The recorded verdict.
    pub verdict: Option<VerdictView>,
    /// The refusal of `claims.evidence`, when the section is not available.
    pub evidence_error: Option<Refusal>,
    /// The steps.
    pub steps: Vec<StepView>,
    /// What to say when there are none.
    pub no_steps_text: String,
    /// The rows beyond the cap.
    pub beyond_cap: Vec<BeyondView>,
    /// The recomputed assertion outcome.
    pub recomputed: Option<String>,
    /// The cap.
    pub rows_per_page: usize,
    /// The command that reads every row of every step: `--limit` the
    /// largest true row count, since the JSON's default limit is the
    /// page's own cap (section 10).
    pub evidence_cmd: String,
    /// Flags.
    pub flags: Vec<FlagView>,
    /// Reviews.
    pub reviews: Vec<ReviewView>,
    /// Whether `claims.citing_rows` applies to this claim: false for a
    /// claim whose own steps hold a `group`, whose key map holds `by`
    /// tuples and not row keys (section 10), so the section says so and
    /// lists nothing.
    pub citing_applies: bool,
    /// Other claims citing these rows: the first `view.rows_per_page` rows
    /// another claim cites.
    pub citing: Vec<CitingView>,
    /// The true count of such rows, with separators.
    pub citing_count: String,
    /// More rows than shown.
    pub citing_capped: bool,
    /// The command that reads every such row: `--limit` the true count.
    pub citing_cmd: String,
    /// The analysis trees.
    pub trees: Vec<TreeView>,
    /// The history.
    pub history: Vec<HistoryView>,
    /// The revisions.
    pub revisions: Vec<RevisionView>,
}

/// One version of a file page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionView {
    /// The handle.
    pub handle: String,
    /// The fingerprint.
    pub fingerprint: String,
    /// The origin.
    pub origin: String,
    /// The content label.
    pub content_label: String,
    /// The size.
    pub size: String,
    /// The kept state.
    pub kept: String,
    /// The decompressed fingerprint.
    pub decompressed: Option<String>,
    /// Panel names.
    pub panels: Vec<String>,
    /// The event.
    pub event: String,
    /// Claims citing it.
    pub claims: Vec<ClaimLink>,
}

/// A parse spec column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnView {
    /// The name.
    pub name: String,
    /// The type.
    pub ty: String,
    /// The scale, or empty.
    pub scale: String,
    /// The missing tokens.
    pub missing: String,
}

/// A parse spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecView {
    /// The format.
    pub format: String,
    /// The delimiter.
    pub delimiter: Option<String>,
    /// `header`.
    pub header: String,
    /// The key columns.
    pub key: String,
    /// The `nan` setting.
    pub nan: String,
    /// The `inf` setting.
    pub inf: String,
    /// The columns.
    pub columns: Vec<ColumnView>,
    /// The fingerprint.
    pub fingerprint: String,
}

/// `files/F<n>.html`.
#[derive(Template, Debug)]
#[template(path = "file.html")]
pub struct FilePage {
    /// `F<n>`.
    pub file: String,
    /// The path.
    pub path: String,
    /// The title, sanitized.
    pub title_html: String,
    /// The description, sanitized.
    pub description_html: String,
    /// The source, sanitized.
    pub source_html: String,
    /// The attributes.
    pub attributes: Vec<Pair>,
    /// Flags and labels on the file and its versions.
    pub flags: Vec<FlagView>,
    /// The versions.
    pub versions: Vec<VersionView>,
    /// The parse spec.
    pub spec: Option<SpecView>,
}

/// One group of the flags page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupView {
    /// `flag` or `label`.
    pub kind: String,
    /// The name.
    pub name: String,
    /// The flags.
    pub flags: Vec<FlagView>,
}

/// `flags.html`.
#[derive(Template, Debug)]
#[template(path = "flags.html")]
pub struct FlagsPage {
    /// The groups, flags before labels, by name.
    pub groups: Vec<GroupView>,
}

/// `audit.html`.
#[derive(Template, Debug)]
#[template(path = "audit.html")]
pub struct AuditPage {
    /// The last completed audit.
    pub audit: Option<AuditView>,
}

/// Whether the export holds a file at a path relative to its root (11.20's
/// audit report rule): the exporter decides, since it does the copy, and a
/// page links the report only when this says so.
pub type InExport<'a> = &'a dyn Fn(&str) -> bool;

// ---------------------------------------------------------------- helpers

fn render(page: &str, t: &impl Template) -> Result<String> {
    t.render()
        .map_err(|e| Error::Render(format!("the {page} page: {e}")))
}

fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn opt_text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
}

fn text_or(v: &Value, dash: &str) -> String {
    match v {
        Value::Null => dash.to_owned(),
        other => text(other),
    }
}

/// The page a subject has, relative to the export root.
fn subject_href(subject_kind: &str, subject: &str) -> Option<String> {
    match subject_kind {
        "claim" => ClaimRef::parse(subject).map(|_| format!("claims/{subject}.html")),
        "file" => FileHandle::parse(subject).map(|_| format!("files/{subject}.html")),
        "version" => VersionHandle::parse(subject).map(|v| format!("files/{}.html", v.file)),
        "span" => {
            let report = subject.split(':').next()?;
            ReportHandle::parse(report).map(|_| format!("reports/{report}.html"))
        }
        _ => None,
    }
}

/// A flag's JSON (section 10's shape) as a view, with hrefs relative to a
/// page at depth `prefix`.
fn flag_view(f: &Value, prefix: &str) -> FlagView {
    let subject_kind = text(&f["subject_kind"]);
    let subject = text(&f["subject"]);
    FlagView {
        kind: text(&f["kind"]),
        name: text(&f["name"]),
        subject_href: subject_href(&subject_kind, &subject).map(|h| format!("{prefix}{h}")),
        subject_kind,
        subject,
        reason: text(&f["reason"]),
        next: text(&f["next"]),
    }
}

fn flag_views(list: &Value, prefix: &str) -> Vec<FlagView> {
    list.as_array()
        .map(|a| a.iter().map(|f| flag_view(f, prefix)).collect())
        .unwrap_or_default()
}

/// A verdict summary (`claims.list`) or body (`claim.checked`) as one cell
/// of outcome spans ([`checks_html`]), an errored check's assertion as
/// `error` ([`claims::shown_assertion`]).
fn verdict_html(v: &Value) -> String {
    let error_code = v
        .get("error")
        .and_then(|e| e.get("code"))
        .and_then(Value::as_str);
    let evidence = v
        .get("evidence")
        .map(|e| e.get("outcome").unwrap_or(e))
        .and_then(Value::as_str);
    let assertion = v
        .get("assertion")
        .map(|a| a.get("outcome").unwrap_or(a))
        .and_then(Value::as_str);
    checks_html(
        evidence,
        claims::shown_assertion(assertion, v.get("error")),
        error_code,
    )
}

fn claim_link(c: &Value, prefix: &str) -> ClaimLink {
    let claim_ref = text(&c["ref"]);
    ClaimLink {
        href: format!("{prefix}claims/{claim_ref}.html"),
        claim_ref,
        state: text(&c["state"]),
        sentence_html: markdown_inline(c["sentence"].as_str().unwrap_or("")),
        verdict_html: match c.get("verdict") {
            Some(v) if !v.is_null() => verdict_html(v),
            _ => "<span class=\"muted\">no verdict</span>".to_owned(),
        },
    }
}

fn audit_view(a: &Value, prefix: &str, in_export: InExport<'_>) -> Option<AuditView> {
    if a.is_null() {
        return None;
    }
    let rel = text(&a["path"]);
    let counts: Vec<Pair> = a
        .get("counts")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, v)| Pair {
                    name: k.replace('_', " "),
                    value: text(v),
                })
                .collect()
        })
        .unwrap_or_default();
    let summary = counts
        .iter()
        .map(|p| format!("{} {}", p.value, p.name))
        .collect::<Vec<_>>()
        .join(", ");
    Some(AuditView {
        event: text(&a["event"]),
        at: text(&a["at"]),
        since: opt_text(&a["since"]),
        report_hash: text(&a["report_hash"]),
        href: in_export(&rel).then(|| format!("{prefix}{rel}")),
        counts,
        summary,
    })
}

fn version_link(handle: &str, prefix: &str) -> Link {
    let file =
        VersionHandle::parse(handle).map_or_else(|| handle.to_owned(), |v| v.file.to_string());
    Link {
        name: handle.to_owned(),
        href: format!("{prefix}files/{file}.html"),
    }
}

fn claim_filter_json(f: &ClaimFilter) -> Value {
    json!({
        "ref_prefix": f.ref_prefix,
        "state": f.state.map(State::as_str),
        "kind": f.kind.map(Kind::as_str),
        "cited": f.cited.as_ref().map(ToString::to_string),
        "flag": f.flag,
        "report": f.report.map(|r| r.to_string()),
    })
}

fn file_filter_json(f: &FileFilter) -> Value {
    json!({
        "level": f.level.map(Level::as_str),
        "kind": f.kind,
        "cited": f.cited,
        "retired": f.retired,
        "analysis": f.analysis,
        "text": f.text,
    })
}

/// A key tuple's text: the values joined by `, `.
fn key_text(key: &Value) -> String {
    key.as_array().map_or_else(
        || text(key),
        |a| a.iter().map(typed_text).collect::<Vec<_>>().join(", "),
    )
}

/// A citation object (11.23) in words.
fn citation_text(c: &Value) -> String {
    let version = text(&c["version"]);
    match c["kind"].as_str() {
        Some("cells") => {
            let keys = c["keys"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|k| format!("[{}]", key_text(k)))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let columns = match c["columns"].as_array() {
                Some(cols) => format!(
                    "columns {}",
                    cols.iter().map(text).collect::<Vec<_>>().join(", ")
                ),
                None => "the whole row".to_owned(),
            };
            format!("cells of {version}: rows {keys}; {columns}")
        }
        Some("whole_file") => format!("the whole file {version}"),
        Some("page") => format!("page {} of {version}", text(&c["page"])),
        Some("panel") => format!("panel {} of {version}", text(&c["panel"])),
        Some(other) => format!("{other} (reserved citation kind; not checkable)"),
        None => c.to_string(),
    }
}

fn op_word(op: &str) -> &'static str {
    match op {
        "eq" => "equals",
        "ne" => "differs from",
        "lt" => "is less than",
        "le" => "is at most",
        "gt" => "is greater than",
        "ge" => "is at least",
        "between" => "is between",
        _ => "compares to",
    }
}

fn expected_text(e: &Value) -> String {
    match e.as_array() {
        Some(pair) if pair.len() == 2 => {
            format!("{} and {}", typed_text(&pair[0]), typed_text(&pair[1]))
        }
        _ => typed_text(e),
    }
}

fn tol_text(a: &Value) -> String {
    match a.get("tol") {
        Some(t) if !t.is_null() => format!(
            " (tolerance abs {} rel {})",
            text(&t["abs"]),
            text(&t["rel"])
        ),
        _ => String::new(),
    }
}

/// An 11.9 assertion in words.
fn assertion_words(a: &Value) -> String {
    let op = a["op"].as_str().unwrap_or("eq");
    match a["kind"].as_str() {
        Some("value") => format!(
            "value: {} of row [{}] {} {}{}",
            text(&a["column"]),
            key_text(&a["row"]),
            op_word(op),
            expected_text(&a["expected"]),
            tol_text(a)
        ),
        Some("rank") => format!(
            "rank: row [{}] is at position {}{}",
            key_text(&a["row"]),
            expected_text(&a["expected"]),
            tol_text(a)
        ),
        Some("count") => format!(
            "count: the final row count {} {}",
            op_word(op),
            expected_text(&a["expected"])
        ),
        Some("compare_rows") => format!(
            "compare rows: {} of row [{}] {} {} of row [{}]{}",
            text(&a["left"]["column"]),
            key_text(&a["left"]["row"]),
            op_word(op),
            text(&a["right"]["column"]),
            key_text(&a["right"]["row"]),
            tol_text(a)
        ),
        Some("exists") => format!("exists: row [{}] is present", key_text(&a["row"])),
        _ => a.to_string(),
    }
}

/// The `claim.checked` body's `assertion.observed` in words.
fn observed_text(o: &Value) -> String {
    if let Some(c) = o.get("cell") {
        return format!(
            "cell {}",
            if c.is_null() {
                "absent".to_owned()
            } else {
                typed_text(c)
            }
        );
    }
    if let Some(p) = o.get("position") {
        return format!("position {}", text_or(p, "absent"));
    }
    if let Some(c) = o.get("count") {
        return format!("count {}", text(c));
    }
    if let Some(p) = o.get("present") {
        return format!("present {}", text(p));
    }
    if let (Some(l), Some(r)) = (o.get("left"), o.get("right")) {
        let cell = |v: &Value| {
            if v.is_null() {
                "absent".to_owned()
            } else {
                typed_text(v)
            }
        };
        return format!("left {}, right {}", cell(l), cell(r));
    }
    o.to_string()
}

/// A `claim.checked` body as the verdict section shows it.
#[allow(
    clippy::too_many_lines,
    reason = "one page section after another, in 11.20's order"
)]
fn verdict_view(v: &Value, unavailable: Option<&str>) -> VerdictView {
    let body = &v["body"];
    let error = body.get("error").filter(|e| !e.is_null());
    let error_code = error.and_then(|e| e["code"].as_str());
    let evidence = &body["evidence"];
    let assertion = &body["assertion"];
    let versions = &body["versions"];
    let mut pairs = Vec::new();
    if let Some(m) = versions.get("parse_specs").and_then(Value::as_object) {
        for (handle, fp) in m {
            pairs.push(Pair {
                name: format!("parse spec of {handle}"),
                value: text(fp),
            });
        }
    }
    for k in ["translator", "duckdb", "rules", "build"] {
        pairs.push(Pair {
            name: k.to_owned(),
            value: text(&versions[k]),
        });
    }
    pairs.push(Pair {
        name: "extensions".to_owned(),
        value: versions["extensions"]
            .as_array()
            .map(|a| a.iter().map(text).collect::<Vec<_>>().join(", "))
            .unwrap_or_default(),
    });
    for k in ["final_rows_hash", "key_map_hash"] {
        pairs.push(Pair {
            name: k.replace('_', " "),
            value: text_or(&body[k], "none"),
        });
    }
    VerdictView {
        evidence_html: outcome_html("evidence", evidence["outcome"].as_str(), error_code),
        evidence_detail: opt_text(&evidence["detail"]),
        assertion_html: outcome_html(
            "assertion",
            claims::shown_assertion(assertion["outcome"].as_str(), error),
            error_code,
        ),
        assertion_text: (!assertion.is_null()).then(|| {
            if let Some(reason) = unavailable {
                return reason.to_owned();
            }
            let expected = if assertion["expected"].is_null() {
                "nothing".to_owned()
            } else {
                expected_text(&assertion["expected"])
            };
            format!(
                "observed {}; expected {expected}",
                observed_text(&assertion["observed"])
            )
        }),
        error: error.map(|e| format!("{}: {}", text(&e["code"]), text(&e["message"]))),
        at: text(&v["at"]),
        against: body["against"]
            .as_array()
            .map(|a| a.iter().map(text).collect::<Vec<_>>().join(", "))
            .unwrap_or_default(),
        event: text(&v["event"]),
        versions: pairs,
        sql: text(&body["sql"]),
    }
}

// ------------------------------------------------------------------ pages

/// `index.html` (11.20).
///
/// # Errors
/// The read interface's; `Error::Render`.
#[allow(
    clippy::too_many_lines,
    reason = "one page section after another, in 11.20's order"
)]
pub fn index(core: &mut Core, export: &Export, in_export: InExport<'_>) -> Result<Page> {
    let mut calls = Vec::new();
    let file_filter = FileFilter::default();
    let files_json = files::files_list(core, &file_filter)?;
    calls.push(Call {
        query: "files.list",
        params: file_filter_json(&file_filter),
        result: Ok(files_json.clone()),
    });
    let claim_filter = ClaimFilter::default();
    let claims_json = claims::claims_list_json(core, &claim_filter)?;
    calls.push(Call {
        query: "claims.list",
        params: claim_filter_json(&claim_filter),
        result: Ok(claims_json.clone()),
    });
    let reports_json = reports::reports_list(core)?;
    calls.push(Call {
        query: "reports.list",
        params: json!({}),
        result: Ok(reports_json.clone()),
    });
    let flags_json = Value::Array(
        flags::flags_list(core, None, None)?
            .iter()
            .map(Flag::to_json)
            .collect(),
    );
    calls.push(Call {
        query: "flags.list",
        params: json!({"name": null, "subject": null}),
        result: Ok(flags_json.clone()),
    });
    let audit_json = audit::audit_last(core)?;
    calls.push(Call {
        query: "audit.last",
        params: json!({}),
        result: Ok(audit_json.clone()),
    });
    let settings_json = settings::settings_show(core);
    calls.push(Call {
        query: "settings.show",
        params: json!({}),
        result: Ok(settings_json.clone()),
    });

    let all_flags = flag_views(&flags_json, "");
    let empty = Vec::new();
    let files_list = files_json.as_array().unwrap_or(&empty);
    let claims_list = claims_json.as_array().unwrap_or(&empty);
    let reports_list = reports_json.as_array().unwrap_or(&empty);
    let page = IndexPage {
        exported_at: export.exported_at.clone(),
        chain_head: export.chain_head.clone(),
        n_files: files_list.len(),
        n_claims: claims_list.len(),
        n_reports: reports_list.len(),
        n_flags: all_flags.iter().filter(|f| f.kind == "flag").count(),
        n_labels: all_flags.iter().filter(|f| f.kind == "label").count(),
        flags: all_flags.into_iter().filter(|f| f.kind == "flag").collect(),
        claims: claims_list.iter().map(|c| claim_link(c, "")).collect(),
        reports: reports_list
            .iter()
            .map(|r| ReportLink {
                report: text(&r["report"]),
                href: format!("reports/{}.html", text(&r["report"])),
                path: text(&r["path"]),
                spans: r["spans"].as_u64().unwrap_or(0),
                drifted: r["drifted"].as_u64().unwrap_or(0),
                not_checkable: r["not_checkable"].as_u64().unwrap_or(0),
            })
            .collect(),
        files: files_list
            .iter()
            .map(|f| FileLink {
                file: text(&f["file"]),
                href: format!("files/{}.html", text(&f["file"])),
                path: text(&f["path"]),
                title_html: markdown_inline(f["title"].as_str().unwrap_or("")),
                latest: text_or(&f["latest_version"], "none"),
                cited: f["cited_count"].as_u64().unwrap_or(0),
            })
            .collect(),
        settings: settings_json
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| SettingView {
                        key: text(&s["key"]),
                        // 11.20: the effective value; "(default)" marks
                        // one no event set; "unset" is a null value only.
                        value: match (&s["value"], &s["set_by"]) {
                            (Value::Null, _) => "unset".to_owned(),
                            (v, Value::Null) => format!("{} (default)", typed_text(v)),
                            (v, _) => typed_text(v),
                        },
                        default: if s["default"].is_null() {
                            "none".to_owned()
                        } else {
                            typed_text(&s["default"])
                        },
                        set_by: text_or(&s["set_by"], ""),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        audit: audit_view(&audit_json, "", in_export),
    };
    let body = render("index", &page)?;
    Ok(Page {
        html: document("Toulmin review", "index.html", &body, &calls, None),
        path: "index.html".to_owned(),
        calls,
    })
}

/// `reports/T<n>.html` (11.20). `report_path` is the report's path as
/// `reports.list` gave it to the exporter, so the page makes only the two
/// calls 11.20 lists for it.
///
/// # Errors
/// The read interface's; `Error::Render`.
#[allow(
    clippy::too_many_lines,
    reason = "one page section after another, in 11.20's order"
)]
pub fn report(
    core: &mut Core,
    report: ReportHandle,
    report_path: &str,
    all_flags: &[Flag],
) -> Result<Page> {
    let path = format!("reports/{report}.html");
    let prefix = "../";
    let mut calls = Vec::new();
    let spans_json = reports::reports_spans(core, &report.to_string())?;
    calls.push(Call {
        query: "reports.spans",
        params: json!({"report": report.to_string()}),
        result: Ok(spans_json.clone()),
    });
    // Every claim, not only this report's: a span may cite a claim added
    // with another report, and shows its verdict and link all the same
    // (11.20; owner ruling of 2026-12-23 on full review row 24).
    let filter = ClaimFilter::default();
    let claims_json = claims::claims_list_json_with_flags(core, &filter, all_flags)?;
    calls.push(Call {
        query: "claims.list",
        params: claim_filter_json(&filter),
        result: Ok(claims_json.clone()),
    });
    let empty = Vec::new();
    let by_ref: BTreeMap<String, &Value> = claims_json
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(|c| (text(&c["ref"]), c))
        .collect();
    let spans = spans_json
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(|s| {
            let claim_ref = text(&s["ref"]);
            let claim = by_ref.get(&claim_ref).copied();
            let (drift, drift_class) = match s["drift"].as_str() {
                Some("same") => ("unchanged", "same"),
                Some("drifted") => ("text drifted", "drifted"),
                Some("not_checkable") => ("not checkable (inline code)", "muted"),
                _ => ("no claim with this ref", "muted"),
            };
            let (verdict_html, assertion_html) = match claim.and_then(|c| c.get("verdict")) {
                Some(v) if !v.is_null() => {
                    let error_code = v["error"]["code"].as_str();
                    (
                        outcome_html("evidence", v["evidence"].as_str(), error_code),
                        outcome_html(
                            "assertion",
                            claims::shown_assertion(v["assertion"].as_str(), v.get("error")),
                            error_code,
                        ),
                    )
                }
                _ => (
                    "<span class=\"muted\">no verdict</span>".to_owned(),
                    "<span class=\"muted\">no verdict</span>".to_owned(),
                ),
            };
            SpanView {
                line: s["line"].as_u64().unwrap_or(0),
                pos: s["pos"].as_u64().unwrap_or(0),
                href: claim.map(|_| format!("{prefix}claims/{claim_ref}.html")),
                claim_ref,
                state: claim.map(|c| text(&c["state"])),
                section_kind: opt_text(&s["section_kind"]),
                sentence_html: s["sentence"]
                    .as_str()
                    .or_else(|| claim.and_then(|c| c["sentence"].as_str()))
                    .map(markdown_inline),
                text_html: markdown_inline(s["text"].as_str().unwrap_or("")),
                drift: drift.to_owned(),
                drift_class: drift_class.to_owned(),
                verdict_html,
                assertion_html,
                flags: claim
                    .map(|c| flag_views(&c["flags"], prefix))
                    .unwrap_or_default(),
            }
        })
        .collect();
    let page = ReportPage {
        report: report.to_string(),
        path: report_path.to_owned(),
        spans,
    };
    let body = render("report", &page)?;
    Ok(Page {
        html: document(&format!("Report {report}"), &path, &body, &calls, None),
        path,
        calls,
    })
}

/// The largest true row count among a `claims.evidence` result's steps:
/// the `--limit` that returns every row of every step.
fn largest_row_count(evidence: &Value) -> u64 {
    evidence["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s["row_count"].as_u64())
        .max()
        .unwrap_or(0)
}

/// The `claims.evidence` result as the steps section.
#[allow(
    clippy::too_many_lines,
    reason = "one page section after another, in 11.20's order"
)]
fn steps_section(
    evidence: &Value,
    kind: &str,
    steps_null: bool,
) -> (Vec<StepView>, Vec<BeyondView>, Option<String>, String) {
    let empty = Vec::new();
    let steps = evidence["steps"].as_array().unwrap_or(&empty);
    let em_cols: Vec<String> = evidence["emphasized_columns"]
        .as_array()
        .map(|a| a.iter().map(text).collect())
        .unwrap_or_default();
    let last = steps.len().saturating_sub(1);
    let final_rows_shown = steps
        .last()
        .and_then(|s| s["rows"].as_array())
        .map_or(0, Vec::len);
    let em_rows: Vec<usize> = evidence["emphasized_rows"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .filter_map(|r| r["position"].as_u64())
        .filter_map(|p| usize::try_from(p).ok())
        .filter(|&p| p >= 1 && p <= final_rows_shown)
        .map(|p| p - 1)
        .collect();
    let rows_of = |s: &Value| -> Vec<Vec<Value>> {
        s["rows"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|r| r.as_array().cloned().unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default()
    };
    let views: Vec<StepView> = steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let columns = s["columns"].as_array().cloned().unwrap_or_default();
            let rows = rows_of(s);
            let is_final = i == last;
            let row_count = s["row_count"].as_u64().unwrap_or(0);
            let style = TableStyle {
                emphasized_columns: if is_final { em_cols.as_slice() } else { &[] },
                emphasized_rows: if is_final { em_rows.as_slice() } else { &[] },
                cited: is_final,
                first_position: 1,
            };
            // With `steps` null, step 0 is the cited rows themselves and the
            // final step (11.20).
            let title = match s["op"].as_str() {
                Some(op) => format!("Step {i}: {op}"),
                None if steps_null => "Step 0: the cited rows".to_owned(),
                None => "Step 0: the cited table before the first op".to_owned(),
            };
            StepView {
                title,
                description: opt_text(&s["description"]),
                row_count: thousands(row_count),
                shown: rows.len(),
                capped: row_count > u64::try_from(rows.len()).unwrap_or(u64::MAX),
                table_html: typed_table(&columns, &rows, &style),
                is_final,
            }
        })
        .collect();
    let final_columns = steps
        .last()
        .and_then(|s| s["columns"].as_array())
        .cloned()
        .unwrap_or_default();
    let beyond: Vec<BeyondView> = evidence["beyond_cap"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(|b| {
            let position = b["position"].as_u64().unwrap_or(0);
            let row = b["row"].as_array().cloned().unwrap_or_default();
            BeyondView {
                role: text(&b["role"]),
                position: thousands(position),
                of: thousands(b["of"].as_u64().unwrap_or(0)),
                table_html: typed_table(
                    &final_columns,
                    &[row],
                    &TableStyle {
                        emphasized_columns: &em_cols,
                        emphasized_rows: &[0],
                        cited: true,
                        first_position: position,
                    },
                ),
            }
        })
        .collect();
    // The recomputed assertion check alone: a claim has no overall verdict
    // word (11.20), so the run's combined outcome is not shown; a run that
    // ended in error shows the assertion check as the error with its code.
    let recomputed = evidence["verdict"].as_str().map(|verdict| {
        let code = evidence["error"]["code"].as_str();
        let outcome = if verdict == "error" {
            Some("error")
        } else {
            evidence["assertion"]["outcome"].as_str()
        };
        outcome_html("assertion", outcome, code)
    });
    let no_steps = if kind == "qualitative" {
        "A qualitative claim has no system check beyond evidence exists (7.2); the verdict above is the whole of it."
            .to_owned()
    } else if evidence["verdict"].as_str() == Some("error") {
        // The run stopped before its first table (a spec changed under
        // the claim, the engine failing to open): say so, with the code,
        // since the recorded verdict above may still read holds.
        format!(
            "No step table could be shown: the check run now stopped with {} ({}) before its first table.",
            text(&evidence["error"]["code"]),
            text(&evidence["error"]["message"])
        )
    } else {
        "No step table could be shown.".to_owned()
    };
    (views, beyond, recomputed, no_steps)
}

/// `claims/<ref>.html` (11.20).
///
/// # Errors
/// The read interface's; `Error::Render`.
#[allow(
    clippy::too_many_lines,
    reason = "one page section after another, in 11.20's order"
)]
pub fn claim(
    core: &mut Core,
    claim_ref: ClaimRef,
    export: &Export,
    all_flags: &[Flag],
) -> Result<Page> {
    let path = format!("claims/{claim_ref}.html");
    let prefix = "../";
    let mut calls = Vec::new();
    let limit = core.settings.rows_per_page();
    let show = claims::claims_show_with_flags(core, claim_ref, Some(limit), all_flags)?;
    calls.push(Call {
        query: "claims.show",
        params: json!({"ref": claim_ref.to_string(), "limit": limit}),
        result: Ok(show.clone()),
    });
    // A catalog refusal is the entry's `error` and the section's text
    // (11.20); any other error stops the export.
    let evidence_call = match claims::claims_evidence(core, claim_ref, Some(limit)) {
        Ok(v) => Ok(v),
        Err(e) => match e.as_format() {
            Some(f) => Err(f.to_json()),
            None => return Err(e),
        },
    };
    calls.push(Call {
        query: "claims.evidence",
        params: json!({"ref": claim_ref.to_string(), "limit": limit}),
        result: evidence_call.clone(),
    });
    let (evidence, evidence_error) = match evidence_call {
        Ok(v) => (v, None),
        Err(err) => (Value::Null, Some(Refusal::new("claims.evidence", &err))),
    };
    let kind = text(&show["kind"]);
    let revision = text(&show["current_revision"]);
    let empty = Vec::new();
    // The recorded verdict of the current revision: the last whose body
    // names it.
    let verdict_json = show["verdicts"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .rev()
        .find(|v| v["body"]["revision"] == revision)
        .cloned();
    // The reason beside a not-checkable assertion is a pure function of
    // the verdict body and the `against` versions' files.show entries,
    // fetched here once per file and recorded as calls (11.20; M1).
    let unavailable_reason = match verdict_json.as_ref().and_then(|v| v["body"].as_object()) {
        Some(body) => {
            let mut shows = Vec::new();
            for file in claims::against_files(body) {
                let show = files::files_show(core, &file.to_string())?;
                calls.push(Call {
                    query: "files.show",
                    params: json!({"file": file.to_string()}),
                    result: Ok(show.clone()),
                });
                shows.push(show);
            }
            claims::bytes_unavailable_reason(body, &shows)
        }
        None => None,
    };
    // Other claims citing these rows: the first `limit` rows another claim
    // cites, with the true count (11.20's bound).
    let citing_json = claims::claims_citing_rows(core, claim_ref, Some(limit))?;
    calls.push(Call {
        query: "claims.citing_rows",
        params: json!({"ref": claim_ref.to_string(), "limit": limit}),
        result: Ok(citing_json.clone()),
    });
    let citing: Vec<CitingView> = citing_json["rows"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(|row| CitingView {
            key: key_text(&row["key"]),
            claims: row["claims"]
                .as_array()
                .unwrap_or(&empty)
                .iter()
                .map(|c| claim_link(c, prefix))
                .collect(),
        })
        .collect();
    let citing_applies = citing_json["applies"].as_bool().unwrap_or(true);
    let citing_count = citing_json["row_count"].as_u64().unwrap_or(0);
    let citing_capped = citing_count > u64::try_from(citing.len()).unwrap_or(u64::MAX);
    let history = claims::claims_history(core, claim_ref)?;
    calls.push(Call {
        query: "claims.history",
        params: json!({"ref": claim_ref.to_string()}),
        result: Ok(history.clone()),
    });
    let cited: Vec<String> = show["current"]["cited"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .map(text)
        .collect();
    let mut trees = Vec::new();
    for handle in &cited {
        let Some(version) = VersionHandle::parse(handle) else {
            continue;
        };
        let lineage = files::files_lineage(core, &version, None)?;
        calls.push(Call {
            query: "files.lineage",
            params: json!({"version": handle, "depth": null}),
            result: Ok(lineage.clone()),
        });
        trees.push(TreeView {
            version: handle.clone(),
            nodes: lineage["nodes"]
                .as_array()
                .unwrap_or(&empty)
                .iter()
                .map(|n| NodeView {
                    kind: text(&n["kind"]).replace('_', " "),
                    name: n["title"].as_str().map_or_else(
                        || text(&n["path"]),
                        |t| format!("{} ({t})", text(&n["path"])),
                    ),
                    href: format!("{prefix}files/{}.html", text(&n["file"])),
                    fingerprint: text(&n["fingerprint"]),
                    labels: n["labels"]
                        .as_array()
                        .map(|a| a.iter().map(text).collect())
                        .unwrap_or_default(),
                })
                .collect(),
        });
    }
    let (steps, beyond_cap, recomputed, no_steps_text) =
        steps_section(&evidence, &kind, show["current"]["steps"].is_null());
    let link = |v: &Value, dir: &str| -> Option<Link> {
        v.as_str().map(|s| Link {
            name: s.to_owned(),
            href: format!("{prefix}{dir}/{s}.html"),
        })
    };
    let page = ClaimPage {
        claim_ref: claim_ref.to_string(),
        kind: kind.clone(),
        state: text(&show["state"]),
        sentence_html: markdown(show["current"]["sentence"].as_str().unwrap_or("")),
        qualifiers_html: show["current"]["qualifiers"].as_str().map(markdown_inline),
        report: link(&show["report"], "reports"),
        supersedes: link(&show["supersedes"], "claims"),
        superseded_by: link(&show["superseded_by"], "claims"),
        cited: cited.iter().map(|h| version_link(h, prefix)).collect(),
        citations: show["current"]["citations"]
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .map(citation_text)
            .collect(),
        assertion_words: show["current"]["assertion"]
            .as_object()
            .map(|_| assertion_words(&show["current"]["assertion"])),
        revision: revision.clone(),
        verdict: verdict_json
            .as_ref()
            .map(|v| verdict_view(v, unavailable_reason.as_deref())),
        evidence_error,
        steps,
        no_steps_text,
        beyond_cap,
        recomputed,
        rows_per_page: limit,
        evidence_cmd: format!(
            "tm claim evidence {claim_ref} --limit {} --json",
            largest_row_count(&evidence)
        ),
        flags: flag_views(&show["flags"], prefix),
        reviews: show["reviews"]
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .map(|r| ReviewView {
                at: text(&r["at"]),
                outcome: text(&r["outcome"]),
                note_html: r["note"].as_str().map(markdown_inline).unwrap_or_default(),
                revision: text(&r["revision"]),
            })
            .collect(),
        citing_applies,
        citing,
        citing_count: thousands(citing_count),
        citing_capped,
        citing_cmd: format!("tm claim citing-rows {claim_ref} --limit {citing_count} --json"),
        trees,
        history: history
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .map(|h| HistoryView {
                seq: text(&h["seq"]),
                ty: text(&h["type"]),
                at: text(&h["at"]),
                event: text(&h["event"]),
            })
            .collect(),
        revisions: show["revisions"]
            .as_array()
            .unwrap_or(&empty)
            .iter()
            .map(|r| RevisionView {
                at: text(&r["at"]),
                sentence_html: markdown_inline(r["content"]["sentence"].as_str().unwrap_or("")),
                event: text(&r["event"]),
            })
            .collect(),
    };
    let body = render("claim", &page)?;
    let review = export.review_block(&claim_ref.to_string(), &revision);
    Ok(Page {
        html: document(
            &format!("Claim {claim_ref}"),
            &path,
            &body,
            &calls,
            Some(&review),
        ),
        path,
        calls,
    })
}

/// `files/F<n>.html` (11.20).
///
/// # Errors
/// The read interface's; `Error::Render`.
#[allow(
    clippy::too_many_lines,
    reason = "one page section after another, in 11.20's order"
)]
pub fn file(core: &mut Core, file: FileHandle, all_flags: &[Flag]) -> Result<Page> {
    let path = format!("files/{file}.html");
    let prefix = "../";
    let mut calls = Vec::new();
    let show = files::files_show(core, &file.to_string())?;
    calls.push(Call {
        query: "files.show",
        params: json!({"file": file.to_string()}),
        result: Ok(show.clone()),
    });
    let empty = Vec::new();
    let mut versions = Vec::new();
    for v in show["versions"].as_array().unwrap_or(&empty) {
        let handle = text(&v["version"]);
        let filter = ClaimFilter {
            cited: VersionHandle::parse(&handle),
            ..ClaimFilter::default()
        };
        let claims_json = claims::claims_list_json_with_flags(core, &filter, all_flags)?;
        calls.push(Call {
            query: "claims.list",
            params: claim_filter_json(&filter),
            result: Ok(claims_json.clone()),
        });
        versions.push(VersionView {
            handle,
            fingerprint: text(&v["fingerprint"]),
            origin: match v["origin"]["run"].as_str() {
                Some(run) => format!("{} ({run})", text(&v["origin"]["kind"])),
                None => text(&v["origin"]["kind"]),
            }
            .replace('_', " "),
            content_label: text_or(&v["content_label"], "first version").replace('_', " "),
            size: thousands(v["size"].as_u64().unwrap_or(0)),
            kept: text(&v["kept"]).replace('_', " "),
            decompressed: opt_text(&v["decompressed_fingerprint"]),
            panels: v["panels"]
                .as_array()
                .map(|a| a.iter().map(text).collect())
                .unwrap_or_default(),
            event: text(&v["event"]),
            claims: claims_json
                .as_array()
                .unwrap_or(&empty)
                .iter()
                .map(|c| claim_link(c, prefix))
                .collect(),
        });
    }
    let attrs = &show["attributes"];
    let attributes = vec![
        Pair {
            name: "Kind".to_owned(),
            value: text(&show["kind"]),
        },
        Pair {
            name: "Level".to_owned(),
            value: text(&attrs["level"]),
        },
        Pair {
            name: "Retired".to_owned(),
            value: text(&attrs["retired"]),
        },
        Pair {
            name: "Restored".to_owned(),
            value: text(&attrs["restored"]),
        },
        Pair {
            name: "Removable".to_owned(),
            value: text(&attrs["removable"]),
        },
        Pair {
            name: "Agent-denied".to_owned(),
            value: text(&attrs["agent_denied"]),
        },
        Pair {
            name: "Cited by".to_owned(),
            value: format!("{} claims", text(&show["cited_count"])),
        },
    ];
    let spec = show["parse_spec"].as_object().map(|p| {
        let s = &p["spec"];
        SpecView {
            format: text(&s["format"]),
            delimiter: opt_text(&s["delimiter"]),
            header: text_or(&s["header"], "none"),
            key: s["key"]
                .as_array()
                .map(|a| a.iter().map(text).collect::<Vec<_>>().join(", "))
                .unwrap_or_default(),
            nan: text(&s["nan"]),
            inf: text(&s["inf"]),
            columns: s["columns"]
                .as_array()
                .unwrap_or(&empty)
                .iter()
                .map(|c| ColumnView {
                    name: text(&c["name"]),
                    ty: text(&c["type"]),
                    scale: text(&c["scale"]),
                    missing: c["missing"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .map(|t| format!("{:?}", text(t)))
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default(),
                })
                .collect(),
            fingerprint: text(&p["fingerprint"]),
        }
    });
    let page = FilePage {
        file: file.to_string(),
        path: text(&show["path"]),
        title_html: markdown_inline(show["title"].as_str().unwrap_or("")),
        description_html: markdown(show["description"].as_str().unwrap_or("")),
        source_html: show["source"].as_str().map_or_else(
            || "<span class=\"muted\">none</span>".to_owned(),
            markdown_inline,
        ),
        attributes,
        flags: flag_views(&show["flags"], prefix),
        versions,
        spec,
    };
    let body = render("file", &page)?;
    Ok(Page {
        html: document(&format!("File {file}"), &path, &body, &calls, None),
        path,
        calls,
    })
}

/// `flags.html` (11.20): every open flag and label grouped by kind, flags
/// before labels, then by name.
///
/// # Errors
/// The read interface's; `Error::Render`.
pub fn flags_page(core: &mut Core) -> Result<Page> {
    let flags_json = Value::Array(
        flags::flags_list(core, None, None)?
            .iter()
            .map(Flag::to_json)
            .collect(),
    );
    let calls = vec![Call {
        query: "flags.list",
        params: json!({"name": null, "subject": null}),
        result: Ok(flags_json.clone()),
    }];
    let mut groups: BTreeMap<(u8, String), Vec<FlagView>> = BTreeMap::new();
    for f in flag_views(&flags_json, "") {
        let order = u8::from(f.kind != "flag");
        groups.entry((order, f.name.clone())).or_default().push(f);
    }
    let page = FlagsPage {
        groups: groups
            .into_iter()
            .map(|((order, name), flags)| GroupView {
                kind: if order == 0 { "flag" } else { "label" }.to_owned(),
                name,
                flags,
            })
            .collect(),
    };
    let body = render("flags", &page)?;
    Ok(Page {
        html: document("Flags and labels", "flags.html", &body, &calls, None),
        path: "flags.html".to_owned(),
        calls,
    })
}

/// `audit.html` (11.20).
///
/// # Errors
/// The read interface's; `Error::Render`.
pub fn audit_page(core: &mut Core, in_export: InExport<'_>) -> Result<Page> {
    let audit_json = audit::audit_last(core)?;
    let calls = vec![Call {
        query: "audit.last",
        params: json!({}),
        result: Ok(audit_json.clone()),
    }];
    let page = AuditPage {
        audit: audit_view(&audit_json, "", in_export),
    };
    let body = render("audit", &page)?;
    Ok(Page {
        html: document("Last completed audit", "audit.html", &body, &calls, None),
        path: "audit.html".to_owned(),
        calls,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// A recomputed check that stopped before its first table says so on
    /// the page, with its code and message, instead of the bare "No step
    /// table could be shown."
    #[test]
    fn a_check_that_stops_before_its_first_table_names_its_error() {
        let evidence = json!({
            "verdict": "error",
            "steps": [],
            "error": {"code": "E6004", "message": "column padj is now str"}
        });
        let (steps, _, recomputed, no_steps) =
            super::steps_section(&evidence, "quantitative", false);
        assert_eq!(steps, Vec::<super::StepView>::new());
        assert!(recomputed.is_some());
        assert!(
            no_steps.contains("E6004") && no_steps.contains("column padj is now str"),
            "{no_steps}"
        );
        let fine = json!({"verdict": "holds", "steps": []});
        let (_, _, _, no_steps) = super::steps_section(&fine, "quantitative", false);
        assert_eq!(no_steps, "No step table could be shown.");
    }
}

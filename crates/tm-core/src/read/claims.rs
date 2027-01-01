//! `claims.list`, `claims.show`, `claims.evidence`, `claims.citing_rows`,
//! `claims.history` (section 10; item 78), and the index readers the
//! claim operations share.

use serde_json::{Value, json};
use tm_claims::claim::{Content, Kind, State};
use tm_formats::citation::Citation;
use tm_formats::id::{ClaimRef, FileHandle, ReportHandle, VersionHandle};
use tm_formats::typed_value::TypedValue;
use tm_index::{IndexTx, Param, Row};

use crate::ops::Core;
use crate::ops::claim_check::Checker;
use crate::read::{Flag, flags, list};
use crate::{Code, Error, Result};

/// A `claims` row (11.17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimRow {
    /// The ref.
    pub claim_ref: ClaimRef,
    /// The claim's ID (its `claim.added`'s).
    pub id: String,
    /// The kind.
    pub kind: Kind,
    /// The state.
    pub state: State,
    /// `created_event`.
    pub created_event: String,
    /// `current_revision`.
    pub current_revision: String,
    /// The report.
    pub report: Option<ReportHandle>,
    /// `supersedes`.
    pub supersedes: Option<ClaimRef>,
    /// `superseded_by`.
    pub superseded_by: Option<ClaimRef>,
}

const CLAIM_COLUMNS: &str =
    "ref, id, kind, state, created_event, current_revision, report, supersedes, superseded_by";

fn claim_of(r: &Row) -> Option<ClaimRow> {
    Some(ClaimRow {
        claim_ref: ClaimRef::parse(r.text(0)?)?,
        id: r.text(1)?.to_owned(),
        kind: Kind::parse(r.text(2)?)?,
        state: State::parse(r.text(3)?)?,
        created_event: r.text(4)?.to_owned(),
        current_revision: r.text(5)?.to_owned(),
        report: r.text(6).and_then(ReportHandle::parse),
        supersedes: r.text(7).and_then(ClaimRef::parse),
        superseded_by: r.text(8).and_then(ClaimRef::parse),
    })
}

/// The `claims` row for a ref.
///
/// # Errors
/// `Error::Index`.
pub fn claim_row(tx: &mut IndexTx<'_>, claim_ref: ClaimRef) -> Result<Option<ClaimRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {CLAIM_COLUMNS} FROM claims WHERE ref = ?"),
        &[Param::from(claim_ref.to_string())],
    )?;
    Ok(rows.first().and_then(claim_of))
}

/// Every `claims` row, by ref number.
///
/// # Errors
/// `Error::Index`.
pub fn claim_rows(tx: &mut IndexTx<'_>) -> Result<Vec<ClaimRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {CLAIM_COLUMNS} FROM claims ORDER BY CAST(substr(ref, 2) AS INTEGER)"),
        &[],
    )?;
    Ok(rows.iter().filter_map(claim_of).collect())
}

/// A `claim_revisions` row as its content.
///
/// # Errors
/// `E2103` when the revision is not in the index; `Error::Index`.
pub fn revision_content(tx: &mut IndexTx<'_>, event_id: &str) -> Result<Content> {
    let rows = tx.query_rows(
        "SELECT ref, sentence, cited, citations, steps, assertion, qualifiers FROM claim_revisions WHERE event_id = ?",
        &[Param::from(event_id)],
    )?;
    let r = rows.first().ok_or_else(|| {
        Error::code(
            Code::E2103,
            format!("revision {event_id} is not in the index"),
        )
    })?;
    Ok(content_of(r, 1))
}

/// A content from a `claim_revisions` row whose `sentence` is column `i`
/// (then `cited`, `citations`, `steps`, `assertion`, `qualifiers`).
fn content_of(r: &Row, i: usize) -> Content {
    let json = |j: usize| -> Value {
        r.text(j)
            .and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or(Value::Null)
    };
    let cited = json(i + 1)
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().and_then(VersionHandle::parse))
                .collect()
        })
        .unwrap_or_default();
    let citations = json(i + 2)
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .filter_map(|(k, v)| Citation::from_json(v, &format!("/citations/{k}")).ok())
                .collect()
        })
        .unwrap_or_default();
    let opt = |j: usize| -> Option<Value> {
        let v = json(j);
        (!v.is_null()).then_some(v)
    };
    Content {
        sentence: r.text(i).unwrap_or_default().to_owned(),
        cited,
        citations,
        steps: opt(i + 3),
        assertion: opt(i + 4),
        qualifiers: r.text(i + 5).map(str::to_owned),
    }
}

/// A stored verdict (`verdicts` row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerdictRow {
    /// The `claim.checked` event.
    pub event_id: String,
    /// The revision checked.
    pub revision: String,
    /// `against`, as handles.
    pub against: Vec<String>,
    /// `evidence_outcome`.
    pub evidence_outcome: String,
    /// `assertion_outcome`.
    pub assertion_outcome: Option<String>,
    /// The whole body.
    pub body: Value,
    /// `at`.
    pub at: String,
}

/// A ref's verdicts, oldest first.
///
/// # Errors
/// `Error::Index`.
pub fn verdicts_of(tx: &mut IndexTx<'_>, claim_ref: ClaimRef) -> Result<Vec<VerdictRow>> {
    let rows = tx.query_rows(
        &format!("SELECT {VERDICT_COLUMNS} FROM verdicts WHERE ref = ? ORDER BY rowid"),
        &[Param::from(claim_ref.to_string())],
    )?;
    Ok(rows.iter().map(verdict_row).collect())
}

const VERDICT_COLUMNS: &str =
    "event_id, revision, against, evidence_outcome, assertion_outcome, body, at";

fn verdict_row(r: &Row) -> VerdictRow {
    VerdictRow {
        event_id: r.text(0).unwrap_or_default().to_owned(),
        revision: r.text(1).unwrap_or_default().to_owned(),
        against: serde_json::from_str::<Value>(r.text(2).unwrap_or("[]"))
            .ok()
            .and_then(|v| {
                v.as_array().map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
            })
            .unwrap_or_default(),
        evidence_outcome: r.text(3).unwrap_or_default().to_owned(),
        assertion_outcome: r.text(4).map(str::to_owned),
        body: serde_json::from_str(r.text(5).unwrap_or("null")).unwrap_or(Value::Null),
        at: r.text(6).unwrap_or_default().to_owned(),
    }
}

/// The latest verdict of a ref's current revision, if any.
///
/// # Errors
/// `Error::Index`.
pub fn current_verdict(tx: &mut IndexTx<'_>, row: &ClaimRow) -> Result<Option<VerdictRow>> {
    let rows = tx.query_rows(
        &format!(
            "SELECT {VERDICT_COLUMNS} FROM verdicts WHERE ref = ? AND revision = ? ORDER BY rowid DESC LIMIT 1"
        ),
        &[
            Param::from(row.claim_ref.to_string()),
            Param::from(row.current_revision.as_str()),
        ],
    )?;
    Ok(rows.first().map(verdict_row))
}

/// A review (`reviews` row).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRow {
    /// The `claim.reviewed` event.
    pub event_id: String,
    /// The revision reviewed.
    pub revision: String,
    /// The outcome.
    pub outcome: String,
    /// The note.
    pub note: Option<String>,
    /// `at`.
    pub at: String,
}

/// A ref's reviews, oldest first.
///
/// # Errors
/// `Error::Index`.
pub fn reviews_of(tx: &mut IndexTx<'_>, claim_ref: ClaimRef) -> Result<Vec<ReviewRow>> {
    let rows = tx.query_rows(
        "SELECT event_id, revision, outcome, note, at FROM reviews WHERE ref = ? ORDER BY rowid",
        &[Param::from(claim_ref.to_string())],
    )?;
    Ok(rows
        .iter()
        .map(|r| ReviewRow {
            event_id: r.text(0).unwrap_or_default().to_owned(),
            revision: r.text(1).unwrap_or_default().to_owned(),
            outcome: r.text(2).unwrap_or_default().to_owned(),
            note: r.text(3).map(str::to_owned),
            at: r.text(4).unwrap_or_default().to_owned(),
        })
        .collect())
}

/// A ref's revisions, oldest first: `(event_id, at, content)`.
///
/// # Errors
/// `Error::Index`.
pub fn revisions_of(
    tx: &mut IndexTx<'_>,
    claim_ref: ClaimRef,
) -> Result<Vec<(String, String, Content)>> {
    let rows = tx.query_rows(
        "SELECT event_id, at, sentence, cited, citations, steps, assertion, qualifiers FROM claim_revisions WHERE ref = ? ORDER BY rowid",
        &[Param::from(claim_ref.to_string())],
    )?;
    rows.iter()
        .map(|r| {
            Ok((
                r.text(0).unwrap_or_default().to_owned(),
                r.text(1).unwrap_or_default().to_owned(),
                content_of(r, 2),
            ))
        })
        .collect()
}

/// `claims.list`'s filters (section 10). Every field is optional and
/// narrows the list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListFilter {
    /// A ref prefix (`C1` matches `C1`, `C10`, ...).
    pub ref_prefix: Option<String>,
    /// A state.
    pub state: Option<State>,
    /// A kind.
    pub kind: Option<Kind>,
    /// A cited version.
    pub cited: Option<VersionHandle>,
    /// A flag name the claim carries.
    pub flag: Option<String>,
    /// A report.
    pub report: Option<ReportHandle>,
}

/// One claim as `claims.list` returns it.
#[derive(Debug, Clone)]
pub struct Listed {
    /// The row.
    pub row: ClaimRow,
    /// The current revision's content.
    pub content: Content,
    /// The latest verdict of the current revision.
    pub verdict: Option<VerdictRow>,
    /// Reviews.
    pub reviews: Vec<ReviewRow>,
    /// Open flags and labels on the claim.
    pub flags: Vec<Flag>,
}

fn content_json(c: &Content) -> Value {
    json!({
        "sentence": c.sentence,
        "cited": c.cited.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "citations": c.citations.iter().map(Citation::to_json).collect::<Vec<_>>(),
        "steps": c.steps,
        "assertion": c.assertion,
        "qualifiers": c.qualifiers,
    })
}

fn verdict_summary(v: &VerdictRow) -> Value {
    json!({
        "event": v.event_id,
        "revision": v.revision,
        "against": v.against,
        "evidence": v.evidence_outcome,
        "assertion": v.assertion_outcome,
        "error": v.body.get("error").cloned().unwrap_or(Value::Null),
        "at": v.at,
    })
}

fn review_json(r: &ReviewRow) -> Value {
    json!({
        "event": r.event_id,
        "revision": r.revision,
        "outcome": r.outcome,
        "note": r.note,
        "at": r.at,
    })
}

impl Listed {
    /// The JSON shape of one list entry.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "ref": self.row.claim_ref.to_string(),
            "id": self.row.id,
            "kind": self.row.kind.as_str(),
            "state": self.row.state.as_str(),
            "report": self.row.report.map(|r| r.to_string()),
            "supersedes": self.row.supersedes.map(|r| r.to_string()),
            "superseded_by": self.row.superseded_by.map(|r| r.to_string()),
            "current_revision": self.row.current_revision,
            "sentence": self.content.sentence,
            "cited": self.content.cited.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "verdict": self.verdict.as_ref().map(verdict_summary),
            "reviews": self.reviews.iter().map(review_json).collect::<Vec<_>>(),
            "flags": self.flags.iter().map(Flag::to_json).collect::<Vec<_>>(),
        })
    }
}

/// `claims.list`.
///
/// # Errors
/// `Error::Index`.
pub fn claims_list(core: &mut Core, filter: &ListFilter) -> Result<Vec<Listed>> {
    let all_flags = flags::compute(core)?;
    claims_list_with_flags(core, filter, &all_flags)
}

/// [`claims_list`] over flags computed by the caller (the static view
/// export computes them once for every page).
///
/// # Errors
/// `Error::Index`.
pub fn claims_list_with_flags(
    core: &mut Core,
    filter: &ListFilter,
    all_flags: &[Flag],
) -> Result<Vec<Listed>> {
    let mut tx = core.index.begin()?;
    let mut out = Vec::new();
    for row in claim_rows(&mut tx)? {
        if let Some(p) = &filter.ref_prefix
            && !row.claim_ref.to_string().starts_with(p.as_str())
        {
            continue;
        }
        if filter.state.is_some_and(|s| s != row.state)
            || filter.kind.is_some_and(|k| k != row.kind)
            || filter.report.is_some_and(|r| Some(r) != row.report)
        {
            continue;
        }
        let content = revision_content(&mut tx, &row.current_revision)?;
        if let Some(v) = &filter.cited
            && !content.cited.contains(v)
        {
            continue;
        }
        let subject = row.claim_ref.to_string();
        let claim_flags: Vec<Flag> = all_flags
            .iter()
            .filter(|f| f.subject_kind == "claim" && f.subject == subject)
            .cloned()
            .collect();
        if let Some(name) = &filter.flag
            && !claim_flags.iter().any(|f| &f.name == name)
        {
            continue;
        }
        let verdict = current_verdict(&mut tx, &row)?;
        let reviews = reviews_of(&mut tx, row.claim_ref)?;
        out.push(Listed {
            row,
            content,
            verdict,
            reviews,
            flags: claim_flags,
        });
    }
    tx.rollback()?;
    Ok(out)
}

/// `claims.list` as JSON.
///
/// # Errors
/// `Error::Index`.
pub fn claims_list_json(core: &mut Core, filter: &ListFilter) -> Result<Value> {
    Ok(list(claims_list(core, filter)?.iter().map(Listed::to_json)))
}

/// [`claims_list_json`] over flags computed by the caller.
///
/// # Errors
/// `Error::Index`.
pub fn claims_list_json_with_flags(
    core: &mut Core,
    filter: &ListFilter,
    all_flags: &[Flag],
) -> Result<Value> {
    Ok(list(
        claims_list_with_flags(core, filter, all_flags)?
            .iter()
            .map(Listed::to_json),
    ))
}

/// A verdict as `claims.show` returns it (section 10): `{"event","at",
/// "key_map_count","body"}`, the body's `key_map` cut to its first `limit`
/// tuples and `key_map_count` its true length (`null` for a `null` map),
/// so the result does not grow with the final row count beyond `limit`.
fn verdict_json(v: &VerdictRow, limit: usize) -> Value {
    let mut body = v.body.clone();
    let key_map_count = match body.get_mut("key_map").and_then(Value::as_array_mut) {
        Some(map) => {
            let count = map.len();
            map.truncate(limit);
            Value::from(count)
        }
        None => Value::Null,
    };
    json!({"event": v.event_id, "at": v.at, "key_map_count": key_map_count, "body": body})
}

/// `claims.show`: the full claim, every revision, every verdict with its
/// SQL and versions (each key map cut to `limit` tuples with its true
/// count beside it), reviews, flags, and spans.
///
/// # Errors
/// `E6201` unknown ref; `Error::Index`.
pub fn claims_show(core: &mut Core, claim_ref: ClaimRef, limit: Option<usize>) -> Result<Value> {
    let all_flags = flags::compute(core)?;
    claims_show_with_flags(core, claim_ref, limit, &all_flags)
}

/// [`claims_show`] over flags computed by the caller (the static view
/// export computes them once for every page, [`flags::compute`] being
/// a full pass over the index).
///
/// # Errors
/// As [`claims_show`].
pub fn claims_show_with_flags(
    core: &mut Core,
    claim_ref: ClaimRef,
    limit: Option<usize>,
    all_flags: &[Flag],
) -> Result<Value> {
    let limit = limit.unwrap_or_else(|| core.settings.rows_per_page());
    let mut tx = core.index.begin()?;
    let row = claim_row(&mut tx, claim_ref)?
        .ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))?;
    let revisions = revisions_of(&mut tx, claim_ref)?;
    let verdicts = verdicts_of(&mut tx, claim_ref)?;
    let reviews = reviews_of(&mut tx, claim_ref)?;
    let spans = tx.query_rows(
        "SELECT report, line, pos, sentence, inline_code, section_kind, attributes FROM spans WHERE ref = ? ORDER BY report, line, pos",
        &[Param::from(claim_ref.to_string())],
    )?;
    tx.rollback()?;
    let subject = claim_ref.to_string();
    // A span flag's subject is `T<n>:<line>:<pos>`; the claim's own spans
    // say which are its (the flag's reason holds the owner's free text).
    let span_subjects: std::collections::BTreeSet<String> = spans
        .iter()
        .map(|s| {
            format!(
                "{}:{}:{}",
                s.text(0).unwrap_or_default(),
                s.int(1).unwrap_or_default(),
                s.int(2).unwrap_or_default()
            )
        })
        .collect();
    // The current revision is the one the claims row names (the fold's
    // view of the chain), not the last by wall-clock `at`.
    let current = revisions
        .iter()
        .find(|(id, _, _)| *id == row.current_revision)
        .or_else(|| revisions.last())
        .map_or_else(
            || Content {
                sentence: String::new(),
                cited: Vec::new(),
                citations: Vec::new(),
                steps: None,
                assertion: None,
                qualifiers: None,
            },
            |(_, _, c)| c.clone(),
        );
    Ok(json!({
        "ref": subject,
        "id": row.id,
        "kind": row.kind.as_str(),
        "state": row.state.as_str(),
        "report": row.report.map(|r| r.to_string()),
        "supersedes": row.supersedes.map(|r| r.to_string()),
        "superseded_by": row.superseded_by.map(|r| r.to_string()),
        "current_revision": row.current_revision,
        "current": content_json(&current),
        "revisions": revisions.iter().map(|(id, at, c)| json!({"event": id, "at": at, "content": content_json(c)})).collect::<Vec<_>>(),
        "verdicts": verdicts.iter().map(|v| verdict_json(v, limit)).collect::<Vec<_>>(),
        "reviews": reviews.iter().map(review_json).collect::<Vec<_>>(),
        "flags": all_flags.iter().filter(|f| (f.subject_kind == "claim" && f.subject == subject) || (f.subject_kind == "span" && span_subjects.contains(&f.subject))).map(Flag::to_json).collect::<Vec<_>>(),
        "spans": spans.iter().map(|s| json!({
            "report": s.text(0),
            "line": s.int(1),
            "pos": s.int(2),
            "text": s.text(3),
            "inline_code": s.int(4).unwrap_or(0) != 0,
            "section_kind": s.text(5),
            "attributes": s.text(6).and_then(|t| serde_json::from_str::<Value>(t).ok()),
        })).collect::<Vec<_>>(),
    }))
}

/// `claims.history`: the ref's events in chain order (`claim_events`).
///
/// # Errors
/// `E6201` unknown ref; `Error::Index`.
pub fn claims_history(core: &mut Core, claim_ref: ClaimRef) -> Result<Value> {
    let mut tx = core.index.begin()?;
    if claim_row(&mut tx, claim_ref)?.is_none() {
        return Err(Error::code(Code::E6201, format!("no claim {claim_ref}")));
    }
    let rows = tx.query_rows(
        "SELECT ce.event_id, ce.type, ce.at, e.seq FROM claim_events ce LEFT JOIN events e ON e.id = ce.event_id WHERE ce.ref = ? ORDER BY e.seq",
        &[Param::from(claim_ref.to_string())],
    )?;
    tx.rollback()?;
    Ok(list(rows.iter().map(
        |r| json!({"event": r.text(0), "type": r.text(1), "at": r.text(2), "seq": r.int(3)}),
    )))
}

/// `claims.citing_rows` (section 10): the other claims citing the rows of
/// the claim's current verdict. `version` is the first `against` entry of
/// the current revision's latest verdict, the version its key map is filed
/// under (11.16, 11.17), or `null` when there is no verdict or the key map
/// is `null`; `rows` lists the first `limit` key tuples of that key map
/// that another claim's key map also holds (`claim_keys`), in key map
/// order, with the claim itself left out and a claim whose final table
/// comes from a `group` left out (11.17); `row_count` is the true count of
/// such tuples. `applies` is `false` for a claim whose own current
/// revision's steps hold a `group`: its key map holds `by` tuples and not
/// row keys, so the query does not apply to it, its tuples are matched
/// against no other claim's row keys, and the result has `version` `null`,
/// no rows, and `row_count` 0 (section 10).
///
/// # Errors
/// `E6201` unknown ref; `Error::Index`.
pub fn claims_citing_rows(
    core: &mut Core,
    claim_ref: ClaimRef,
    limit: Option<usize>,
) -> Result<Value> {
    let limit = limit.unwrap_or_else(|| core.settings.rows_per_page());
    let mut tx = core.index.begin()?;
    let row = claim_row(&mut tx, claim_ref)?
        .ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))?;
    // The subject's own grouping is read before the join: a grouped claim's
    // key map holds `by` tuples, which must not be matched against other
    // claims' row keys (section 10).
    let applies = !has_group(&revision_content(&mut tx, &row.current_revision)?);
    let version = if applies {
        current_verdict(&mut tx, &row)?
            .filter(|v| !v.body["key_map"].is_null())
            .and_then(|v| v.against.first().cloned())
    } else {
        None
    };
    let mut rows: Vec<Value> = Vec::new();
    let mut row_count: usize = 0;
    if let Some(version) = &version {
        // One pass over the claim's own key tuples joined with every other
        // claim's row for the same version, in the fold's insertion order,
        // which is key map order (11.17).
        let matches = tx.query_rows(
            "SELECT a.key_tuple, b.ref FROM claim_keys a JOIN claim_keys b \
             ON b.version = a.version AND b.key_tuple = a.key_tuple AND b.ref <> a.ref \
             WHERE a.ref = ? AND a.version = ? \
             ORDER BY a.rowid, CAST(substr(b.ref, 2) AS INTEGER)",
            &[
                Param::from(claim_ref.to_string()),
                Param::from(version.as_str()),
            ],
        )?;
        // Each other claim's listing, resolved once: `None` for a grouped
        // claim or one the index does not hold.
        let mut listed: std::collections::BTreeMap<String, Option<Value>> =
            std::collections::BTreeMap::new();
        let mut current: Option<(String, Vec<Value>)> = None;
        let flush = |current: &mut Option<(String, Vec<Value>)>,
                     rows: &mut Vec<Value>,
                     row_count: &mut usize| {
            if let Some((tuple, claims)) = current.take()
                && !claims.is_empty()
            {
                *row_count += 1;
                if rows.len() < limit {
                    let key: Value = serde_json::from_str(&tuple).unwrap_or(Value::Null);
                    rows.push(json!({"key": key, "claims": claims}));
                }
            }
        };
        for m in &matches {
            let tuple = m.text(0).unwrap_or_default().to_owned();
            let Some(other) = m.text(1).and_then(ClaimRef::parse) else {
                continue;
            };
            if current.as_ref().is_none_or(|(t, _)| *t != tuple) {
                flush(&mut current, &mut rows, &mut row_count);
                current = Some((tuple.clone(), Vec::new()));
            }
            let other_ref = other.to_string();
            let entry = if let Some(e) = listed.get(&other_ref) {
                e.clone()
            } else {
                let e = match claim_row(&mut tx, other)? {
                    Some(r) => {
                        let content = revision_content(&mut tx, &r.current_revision)?;
                        (!has_group(&content)).then(|| {
                            json!({
                                "ref": other.to_string(),
                                "state": r.state.as_str(),
                                "sentence": content.sentence,
                            })
                        })
                    }
                    None => None,
                };
                listed.insert(other_ref, e.clone());
                e
            };
            if let (Some(e), Some((_, claims))) = (entry, current.as_mut()) {
                claims.push(e);
            }
        }
        flush(&mut current, &mut rows, &mut row_count);
    }
    tx.rollback()?;
    Ok(json!({
        "ref": claim_ref.to_string(),
        "revision": row.current_revision,
        "version": version,
        "applies": applies,
        "rows": rows,
        "row_count": row_count,
        "limit": limit,
    }))
}

/// True when the content's steps hold a `group` op (11.17's `citing_rows`
/// rule).
#[must_use]
pub fn has_group(content: &Content) -> bool {
    content
        .steps
        .as_ref()
        .and_then(|s| s.get("ops"))
        .and_then(Value::as_array)
        .is_some_and(|ops| {
            ops.iter()
                .any(|op| op.get("op").and_then(Value::as_str) == Some("group"))
        })
}

/// For each version whose pinned bytes the Checker found unavailable,
/// what is at its path and its kept state (`ops::bytes_missing_text`, the
/// `E3203` text of punch list item 6), so `claims.evidence`'s refusal says
/// of each version what is true of it.
///
/// # Errors
/// `Error::Index`.
fn unavailable_states(core: &mut Core, versions: &[VersionHandle]) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for v in versions {
        let found = {
            let mut tx = core.index.begin()?;
            let file = crate::ops::file_by_handle(&mut tx, v.file)?;
            let row = crate::ops::version_by_handle(&mut tx, v)?;
            tx.rollback()?;
            file.zip(row)
        };
        out.push(match found {
            Some((file, row)) => crate::ops::bytes_missing_text(core.env(), &file.identity, &row),
            None => format!("the bytes of {v} are not available"),
        });
    }
    Ok(out)
}

/// `claims.evidence`: step 0 and every step's table capped at `limit` with
/// its true row count and description, the emphasized rows and columns,
/// the rows beyond the cap, and the assertion result, recomputed from the
/// pinned tables (section 10; 11.20; item 48's trust model).
///
/// # Errors
/// `E6201` unknown ref; `E3203` when a cited table's pinned bytes are
/// unavailable (the parse cache is not read for it); the Checker run's
/// codes; `Error::Index`.
pub fn claims_evidence(
    core: &mut Core,
    claim_ref: ClaimRef,
    limit: Option<usize>,
) -> Result<Value> {
    let (row, content) = {
        let mut tx = core.index.begin()?;
        let row = claim_row(&mut tx, claim_ref)?
            .ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))?;
        let content = revision_content(&mut tx, &row.current_revision)?;
        tx.rollback()?;
        (row, content)
    };
    let limit = limit.unwrap_or_else(|| core.settings.rows_per_page());
    let run = if row.kind.has_assertion_check() {
        match crate::ops::claim_check::checker_run(core, &content, limit)? {
            Checker::Ran(r) => Some(*r),
            Checker::NoAssertion => None,
            Checker::Unavailable(versions) => {
                let names: Vec<String> = versions.iter().map(ToString::to_string).collect();
                let states = unavailable_states(core, &versions)?;
                return Err(Error::Format(
                    crate::FormatError::new(
                        Code::E3203,
                        format!(
                            "the evidence of {claim_ref} cannot be recomputed: {}",
                            states.join("; ")
                        ),
                    )
                    .with_subject(names.join(", ")),
                ));
            }
        }
    } else {
        None
    };
    let Some(run) = run else {
        return Ok(json!({
            "ref": claim_ref.to_string(),
            "revision": row.current_revision,
            "steps": Vec::<Value>::new(),
            "emphasized_rows": Vec::<Value>::new(),
            "beyond_cap": Vec::<Value>::new(),
            "emphasized_columns": Vec::<String>::new(),
            "assertion": Value::Null,
            "verdict": Value::Null,
            "limit": limit,
        }));
    };
    let rows_json = |rows: &[Vec<TypedValue>]| -> Vec<Value> {
        rows.iter()
            .map(|r| Value::Array(r.iter().map(TypedValue::to_json).collect()))
            .collect()
    };
    let steps: Vec<Value> = run
        .steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            json!({
                "step": i,
                "op": s.op,
                "description": s.description,
                "columns": s.columns.iter().map(|(n, t)| json!({"name": n, "type": t.as_str()})).collect::<Vec<_>>(),
                "key": s.key,
                "rows": rows_json(&s.rows),
                "row_count": s.row_count,
            })
        })
        .collect();
    let role = |r: tm_checker::Role| match r {
        tm_checker::Role::Row => "row",
        tm_checker::Role::Left => "left",
        tm_checker::Role::Right => "right",
    };
    Ok(json!({
        "ref": claim_ref.to_string(),
        "revision": row.current_revision,
        "steps": steps,
        "emphasized_rows": run.emphasized_rows.iter().map(|r| json!({
            "role": role(r.role),
            "key": r.key.iter().map(TypedValue::to_json).collect::<Vec<_>>(),
            "position": r.position,
        })).collect::<Vec<_>>(),
        "beyond_cap": run.beyond_cap.iter().map(|r| json!({
            "role": role(r.role),
            "position": r.position,
            "of": r.of,
            "row": r.row.iter().map(TypedValue::to_json).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "emphasized_columns": run.emphasized_columns,
        "assertion": run.verdict.assertion.as_ref().map(|a| json!({
            "outcome": a.outcome.as_str(), "observed": a.observed, "expected": a.expected,
        })),
        "verdict": run.verdict.outcome.as_str(),
        "error": run.verdict.error.as_ref().map(|e| json!({"code": e.code.as_str(), "field": e.field, "message": e.message})),
        "limit": limit,
    }))
}

/// The reason shown beside an assertion check recorded `not_checkable`
/// with `observed` `null`, the Checker not run because a cited table's
/// pinned bytes were unavailable (7.2; 11.20; item 48).
pub const BYTES_UNAVAILABLE: &str = "the cited table's pinned bytes are unavailable";

/// The files a `claim.checked` body's `against` names, each once, in
/// `against` order: the `files.show` entries [`bytes_unavailable_reason`]
/// reads, which a page records as calls and a verb fetches itself.
#[must_use]
pub fn against_files(body: &serde_json::Map<String, Value>) -> Vec<FileHandle> {
    let mut out = Vec::new();
    for h in body
        .get("against")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|h| h.as_str().and_then(VersionHandle::parse))
    {
        if !out.contains(&h.file) {
            out.push(h.file);
        }
    }
    out
}

/// 7.3's `evidence.detail` reasons that say a citation's pinned bytes were
/// unavailable at check time; the others (`a cited key is absent`, `page
/// beyond the page count`, `panel not registered`, `reserved citation
/// kind`) say nothing about the bytes.
const UNAVAILABLE_REASONS: [&str; 4] = [
    "disk differs, bytes not kept",
    "missing, not kept",
    "removable and deleted, not kept",
    "fingerprint only and missing",
];

/// The versions a `claim.checked` body shows had their bytes unavailable
/// at check time (11.20): each `evidence.detail` clause `<i> <version>:
/// <reason>` (7.3) whose reason is one of [`UNAVAILABLE_REASONS`], and the
/// one version `against` names when it names one alone, since the not-run
/// assertion says some cited table's bytes were unavailable (7.2). Beside
/// another cited version three are not among them, since the body records
/// the Checker's list of unavailable tables nowhere: a kept version whose
/// object is gone (a whole-file citation of it holds, a panel citation
/// runs its label test, and a `cells` or `page` citation's check is
/// refused with `E3203` and records no body); a whole-file citation whose
/// file differs with the bytes not kept, which 7.3's cell holds; and a
/// steps table no `--cited` names, which has no citation and so no clause.
fn shown_unavailable(
    body: &serde_json::Map<String, Value>,
    against: &[VersionHandle],
) -> Vec<VersionHandle> {
    let mut out: Vec<VersionHandle> = body
        .get("evidence")
        .and_then(|e| e.get("detail"))
        .and_then(Value::as_str)
        .into_iter()
        .flat_map(|d| d.split("; "))
        .filter_map(|clause| {
            let (subject, reason) = clause.split_once(": ")?;
            let (_, version) = subject.split_once(' ')?;
            UNAVAILABLE_REASONS
                .contains(&reason)
                .then(|| VersionHandle::parse(version))
                .flatten()
        })
        .collect();
    if let [only] = against {
        out.push(*only);
    }
    out
}

/// The assertion outcome a page or the CLI shows for a recorded verdict
/// (7.3: `error` is shown with its code; 11.20): the recorded outcome,
/// else `error` when the verdict's `error` member is set, which is a check
/// the Checker stopped before the assertion (11.16: `assertion` `null`
/// beside `error`; a step's `E5002`, or an `E6004` after `tm table spec`
/// set a cited table's spec again). `None` only for a verdict with
/// neither, a claim with no assertion check (7.2's "no system check"),
/// whose `error` is `null` (`not_run_members`). `assertion` is the body's
/// `assertion.outcome` or a `claims.list` summary's `assertion`, `error`
/// the member beside it; the index's `assertion_outcome` stays `NULL` for
/// an errored check, and this is how every reader shows it.
#[must_use]
pub fn shown_assertion<'a>(assertion: Option<&'a str>, error: Option<&Value>) -> Option<&'a str> {
    match assertion {
        Some(outcome) => Some(outcome),
        None if error.is_some_and(|e| !e.is_null()) => Some("error"),
        None => None,
    }
}

/// The clause the claim page and `tm claim check` show beside an
/// assertion check the Checker did not run (11.20; 7.2), a pure function
/// of the verdict body and the `files.show` results for the files
/// [`against_files`] names (section 10; the view reads nothing else):
/// `None` unless `body`'s assertion is the not-run form (`not_checkable`
/// with `observed` `null`), else [`BYTES_UNAVAILABLE`] followed by the way
/// back for each `against` version the body shows was unavailable
/// ([`shown_unavailable`]), by its entry's `kept` state (6.2): a version
/// the owner kept as its fingerprint only wants its bytes back at its
/// path, and `tm file keep` is not named for it (5.6: no upgrade); a kept
/// version's bytes were not available at check time, and `tm claim check`
/// again is the way back, with nothing said of the object: the kept state
/// is read now and the verdict is from then (a keep or a restored object
/// since the check), and another cited table may still be unavailable at
/// the re-check; a version never kept wants its bytes back, and
/// `tm file keep` is named as what then keeps them, except a directory
/// version, which is put back at its path (`tm file keep` is refused for
/// one, item 74). A version the body does not show, or with no entry
/// among `shows`, is named in no clause; with no clause at all the text
/// says `tm claim check` runs the check again.
#[must_use]
pub fn bytes_unavailable_reason(
    body: &serde_json::Map<String, Value>,
    shows: &[Value],
) -> Option<String> {
    let assertion = body.get("assertion").and_then(Value::as_object)?;
    if assertion.get("outcome").and_then(Value::as_str) != Some("not_checkable")
        || !assertion.get("observed").is_some_and(Value::is_null)
    {
        return None;
    }
    let against: Vec<VersionHandle> = body
        .get("against")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|h| h.as_str().and_then(VersionHandle::parse))
        .collect();
    let unavailable = shown_unavailable(body, &against);
    let mut ways = Vec::new();
    for v in against.iter().filter(|v| unavailable.contains(v)) {
        let Some(show) = shows
            .iter()
            .find(|s| s["file"].as_str() == Some(v.file.to_string().as_str()))
        else {
            continue;
        };
        let Some(entry) = show["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|e| e["version"].as_str() == Some(v.to_string().as_str()))
        else {
            continue;
        };
        let path = show["path"].as_str().unwrap_or("its path");
        match entry["kept"].as_str() {
            Some("fingerprint_only") => ways.push(format!(
                "{v} is kept as its fingerprint only (the owner's choice): put its bytes back at {path}"
            )),
            Some("bytes") => ways.push(format!(
                "{v} is kept; its bytes were not available at check time: run `tm claim check` again"
            )),
            _ if entry["directory"] == Value::Bool(true) => {
                ways.push(format!("{v} is a directory version: put it back at {path}"));
            }
            _ => ways.push(format!(
                "{v} is not kept: put its bytes back at {path}, and `tm file keep {v}` keeps them"
            )),
        }
    }
    Some(if ways.is_empty() {
        format!("{BYTES_UNAVAILABLE} at check time; `tm claim check` runs the check again")
    } else {
        format!("{BYTES_UNAVAILABLE}; {}", ways.join("; "))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// M4 (p8-prep review): a check the Checker stopped before the
    /// assertion records `assertion` `null` beside `error`, and is shown as
    /// `error`; a claim with no assertion check has `error` `null` and is
    /// shown as no system check; a recorded outcome is shown as it is.
    #[test]
    fn an_errored_check_shows_its_assertion_as_error_and_no_assertion_shows_none() {
        let error = json!({"code": "E6004", "message": "< on str and dec"});
        assert_eq!(shown_assertion(None, Some(&error)), Some("error"));
        assert_eq!(shown_assertion(None, Some(&Value::Null)), None);
        assert_eq!(shown_assertion(None, None), None);
        assert_eq!(
            shown_assertion(Some("holds"), Some(&Value::Null)),
            Some("holds")
        );
        assert_eq!(shown_assertion(Some("error"), Some(&error)), Some("error"));
    }

    fn show(file: &str, path: &str, kept: &str) -> Value {
        json!({
            "file": file,
            "path": path,
            "versions": [{"version": format!("{file}@v1"), "kept": kept, "directory": false}],
        })
    }

    /// A directory version's `files.show` entry (section 10): never kept
    /// (`tm file keep` refuses one, item 74), `directory` true.
    fn dir_show(file: &str, path: &str) -> Value {
        json!({
            "file": file,
            "path": path,
            "versions": [{"version": format!("{file}@v1"), "kept": "no", "directory": true}],
        })
    }

    fn not_run_body(against: &[&str], evidence: &Value) -> serde_json::Map<String, Value> {
        json!({
            "against": against,
            "evidence": evidence,
            "assertion": {"outcome": "not_checkable", "observed": null, "expected": 2},
        })
        .as_object()
        .unwrap()
        .clone()
    }

    /// The parity fixture's C4 (F1 and F3) with F1 kept and its object
    /// present and F3 kept as its fingerprint only and its file gone: the
    /// body's detail names F3 (7.3's "fingerprint only and missing"), so
    /// the reason names F3 and says nothing of F1 (owner ruling F2,
    /// 2026-12-16; 11.20).
    #[test]
    fn a_fingerprint_only_version_beside_a_kept_one_names_the_fingerprint_only_version_alone() {
        let body = not_run_body(
            &["F1@v1", "F3@v1"],
            &json!({"outcome": "not_checkable", "detail": "1 F3@v1: fingerprint only and missing"}),
        );
        let shows = [
            show("F1", "de.tsv", "bytes"),
            show("F3", "counts.tsv", "fingerprint_only"),
        ];
        let reason = bytes_unavailable_reason(&body, &shows).unwrap();
        assert_eq!(
            reason,
            format!(
                "{BYTES_UNAVAILABLE}; F3@v1 is kept as its fingerprint only (the owner's choice): put its bytes back at counts.tsv"
            )
        );
        assert!(!reason.contains("F1@v1"), "{reason}");
    }

    /// Two kept versions, one object gone: both are in 7.3's kept column,
    /// so evidence holds with no detail, and the body shows neither as
    /// unavailable; no version is named, and the text falls back to
    /// running the check again (11.20).
    #[test]
    fn two_kept_versions_with_one_object_gone_name_neither() {
        let body = not_run_body(
            &["F1@v1", "F3@v1"],
            &json!({"outcome": "holds", "detail": null}),
        );
        let shows = [
            show("F1", "de.tsv", "bytes"),
            show("F3", "counts.tsv", "bytes"),
        ];
        let reason = bytes_unavailable_reason(&body, &shows).unwrap();
        assert_eq!(
            reason,
            format!("{BYTES_UNAVAILABLE} at check time; `tm claim check` runs the check again")
        );
        assert!(!reason.contains("@v1"), "{reason}");
    }
    /// A directory version the body shows missing (7.3's "missing, not
    /// kept"), beside a kept F1 the body does not show: the clause says to
    /// put the directory back at its path and names no `tm file keep`,
    /// which is refused for a directory version (item 74; n3), and F1 is
    /// not named.
    #[test]
    fn a_missing_directory_version_is_put_back_at_its_path_and_no_keep_is_named() {
        let body = not_run_body(
            &["F1@v1", "F6@v1"],
            &json!({"outcome": "not_checkable", "detail": "1 F6@v1: missing, not kept"}),
        );
        let shows = [show("F1", "de.tsv", "bytes"), dir_show("F6", "raw")];
        let reason = bytes_unavailable_reason(&body, &shows).unwrap();
        assert_eq!(
            reason,
            format!("{BYTES_UNAVAILABLE}; F6@v1 is a directory version: put it back at raw")
        );
        assert!(!reason.contains("tm file keep"), "{reason}");
        assert!(!reason.contains("F1@v1"), "{reason}");
    }

    /// The one cited version a directory marked removable and deleted
    /// (7.3's "removable and deleted, not kept"): the directory clause, by
    /// the entry's `directory` before the never-kept clause's `tm file
    /// keep`, which the single `against` version takes otherwise.
    #[test]
    fn a_removable_deleted_directory_version_takes_the_directory_clause() {
        let body = not_run_body(
            &["F6@v1"],
            &json!({"outcome": "not_checkable", "detail": "0 F6@v1: removable and deleted, not kept"}),
        );
        let reason = bytes_unavailable_reason(&body, &[dir_show("F6", "raw")]).unwrap();
        assert_eq!(
            reason,
            format!("{BYTES_UNAVAILABLE}; F6@v1 is a directory version: put it back at raw")
        );
        assert!(!reason.contains("tm file keep"), "{reason}");
    }
}

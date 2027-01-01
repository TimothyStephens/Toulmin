//! The two system checks on a claim (section 7; 7.3; item 74's
//! `claim_check.rs`): evidence exists, from Files facts the Core gathers
//! and the Claims library's 7.3 table, and the assertion, from the Checker
//! over the cited tables' pinned bytes, which Files hands over as Arrow
//! through item 48's cache. The cache is read only for a version whose
//! pinned bytes are available; when a cited table's bytes are unavailable
//! the Checker is not run and the assertion is recorded `not_checkable`
//! (7.2; item 48's trust model). The result is the `claim.checked` event
//! (11.16). `tm claim check REF` re-checks a claim's current revision.

use std::collections::BTreeMap;

use arrow::array::RecordBatch;
use serde_json::{Map, Value, json};
use tm_checker::{InputTable, Request, RunResult, run};
use tm_claims::claim::{Content, Kind, against, checked_event};
use tm_claims::evidence_exists::{
    self, Base, CitationType, Evidence, Situation, VersionFacts, subject,
};
use tm_formats::citation::Citation;
use tm_formats::events::KnownEvent;
use tm_formats::id::{ClaimRef, EventId, VersionHandle};
use tm_formats::parse_spec::ParseSpec;
use tm_formats::typed_value::TypedValue;
use tm_owner_cap::OwnerCap;

use crate::ops::{
    Bytes, Core, Env, FileRow, VersionRow, bytes_file, bytes_missing, citable, file_by_handle,
    kept_bytes, latest_version, no_spec, owner, panels_of, pinned_version, spec_on_chain, table_of,
    version_by_handle,
};
use crate::read::claims::{claim_row, revision_content};
use crate::{Code, Error, Result, stat_cache};

/// A check's result before it is written.
#[derive(Debug, Clone)]
pub struct Checked {
    /// The `claim.checked` event.
    pub event: KnownEvent,
    /// The Checker's result, when it ran (its per-step tables for the
    /// claim page); `None` for a claim with no assertion check and for one
    /// whose cited table's pinned bytes are unavailable, whose assertion
    /// is recorded `not_checkable` (7.2).
    pub run: Option<RunResult>,
    /// The evidence outcome.
    pub evidence: Evidence,
    /// The cited versions whose file on disk differed from the pinned
    /// fingerprint at check time (7.3's "disk differs" column), from the
    /// check's own hash, each with what can be said of the next scan; a
    /// front end prints that the file differs and what the next scan does
    /// with it where that can be said, and never promises a flag (7.3;
    /// owner ruling on punch list items 9 and 14, 2026-12-19); recorded
    /// nowhere.
    pub disk_differs: Vec<DiskDiffers>,
}

/// One cited version whose file on disk differed from its pinned
/// fingerprint at check time, with what can be said of the next scan
/// (owner ruling on punch list items 9 and 14, 2026-12-19: the line a
/// front end prints says only that, and never promises a flag).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskDiffers {
    /// The cited version.
    pub version: VersionHandle,
    /// The file's latest version.
    pub latest: VersionHandle,
    /// The path on disk is a directory.
    pub directory: bool,
    /// What the next scan does with the bytes on disk.
    pub next_scan: NextScan,
}

/// What the next scan does with a cited file whose disk differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextScan {
    /// The disk holds the latest version's bytes: no scan records a
    /// version for them (`Version::next` is `None` for the latest's
    /// fingerprint).
    NoNewVersion,
    /// A file whose bytes are not the latest version's, and whose row in
    /// this host's stat cache holds another fingerprint or none. A row's
    /// fingerprint is the one its snapshot was confirmed against (or, with
    /// no snapshot, the latest version's when the path was missing), so
    /// the bytes changed since the row was written, the stat test finds
    /// the file changed (a write changes its ctime), and the next
    /// `tm status` hashes it (`tm status --hash` above
    /// `hashing.inline_threshold`, item 30) and records a version. With
    /// `hashing.trust_ctime` off, an edit that keeps size, mtime, and inode
    /// passes the stat test, as it does at every scan.
    NewVersion,
    /// Not stated: a directory, whose own stat the scan compares and an
    /// edit inside it may leave unchanged; a file the check could not
    /// hash; or a file this host's stat cache confirmed with these very
    /// bytes while a later version was recorded through another index,
    /// which the scan leaves unchanged.
    Unstated,
}

/// What the Core knows about one cited version at check time: its rows,
/// its 7.3 facts (the disk hashed once), and where its pinned bytes are,
/// `None` when they are unavailable (item 48's trust model: the parse
/// cache is then not read).
struct Cited {
    /// The table once loaded ([`cited_table`]): every citation of the
    /// version and the Checker's run share one load.
    table: std::cell::OnceCell<(RecordBatch, ParseSpec)>,
    file: FileRow,
    row: VersionRow,
    facts: VersionFacts,
    bytes: Option<Bytes>,
    spec: Option<(ParseSpec, EventId)>,
    /// The fingerprint on disk, when the path is on disk and hashed.
    disk: Option<EventId>,
}

/// The 7.3 column facts for a version, where its pinned bytes are (on
/// disk and matching now, one hash, directory versions included; else the
/// kept object; else nowhere), and the fingerprint on disk.
fn locate(
    env: Env<'_>,
    file: &FileRow,
    row: &VersionRow,
) -> (VersionFacts, Option<Bytes>, Option<EventId>) {
    // A path that resolves outside the repository is not on disk for a
    // check: its bytes are never read (the kept copy serves, if any).
    let (path, inside) = match env.project.abs_inside(&file.identity.path) {
        Ok(p) => (p, true),
        Err(_) => (env.project.abs(&file.identity.path), false),
    };
    let on_disk = inside && (path.is_file() || path.is_dir());
    let disk = if on_disk {
        super::file_register::candidate(env, &path)
            .ok()
            .map(|cand| cand.fingerprint)
    } else {
        None
    };
    let matches = disk.as_ref() == Some(&row.fingerprint);
    let facts = VersionFacts {
        on_disk,
        matches,
        bytes_kept: row.bytes_kept(),
        fingerprint_only: row.fingerprint_only,
        removable: file.identity.removable,
    };
    let bytes = if matches {
        Some(Bytes::OnDisk(path))
    } else {
        kept_bytes(env, row)
    };
    (facts, bytes, disk)
}

/// Every version the content cites, each located once. The index rows
/// find the candidates; the fingerprint and the parse spec are read from
/// the chain (`pinned_version`, `spec_on_chain`; section 9's
/// resolve-by-ID rule; item 80), so the 7.3 facts, the cache key, the
/// located bytes, and `versions.parse_specs` rest on the chain.
fn cited_versions(core: &mut Core, content: &Content) -> Result<BTreeMap<String, Cited>> {
    let mut candidates: Vec<(String, FileRow, VersionRow)> = Vec::new();
    let mut tx = core.tx()?;
    for v in content
        .cited
        .iter()
        .chain(content.citations.iter().filter_map(|c| match c {
            Citation::Cells { version, .. }
            | Citation::WholeFile { version }
            | Citation::Page { version, .. }
            | Citation::Panel { version, .. } => Some(version),
            Citation::Reserved(_) => None,
        }))
    {
        if candidates.iter().any(|(k, _, _)| *k == v.to_string()) {
            continue;
        }
        let file = file_by_handle(&mut tx, v.file)?
            .ok_or_else(|| Error::code(Code::E6001, format!("{v}: no file {}", v.file)))?;
        let row = version_by_handle(&mut tx, v)?
            .ok_or_else(|| Error::code(Code::E6001, format!("{v} does not exist")))?;
        candidates.push((v.to_string(), file, row));
    }
    tx.rollback()?;
    let mut out = BTreeMap::new();
    for (key, file, row) in candidates {
        let row = pinned_version(core, &row)?;
        let spec = spec_on_chain(core, file.identity.file)?;
        let (facts, bytes, disk) = locate(core.env(), &file, &row);
        out.insert(
            key,
            Cited {
                table: std::cell::OnceCell::new(),
                file,
                row,
                facts,
                bytes,
                spec,
                disk,
            },
        );
    }
    Ok(out)
}

/// A cited version's table from its pinned bytes ([`table_of`]): `E6001`
/// without a parse spec, `E3203` when the bytes are unavailable.
fn cited_table(env: Env<'_>, cv: &Cited) -> Result<(RecordBatch, ParseSpec)> {
    if let Some(loaded) = cv.table.get() {
        return Ok(loaded.clone());
    }
    let (spec, spec_fp) = cv.spec.clone().ok_or_else(|| no_spec(&cv.file.identity))?;
    let bytes = cv
        .bytes
        .as_ref()
        .ok_or_else(|| bytes_missing(env, &cv.file.identity, &cv.row))?;
    let batch = table_of(env, &cv.file.identity, &cv.row, bytes, &spec, &spec_fp)?;
    let _ = cv.table.set((batch.clone(), spec.clone()));
    Ok((batch, spec))
}

fn tuple_json(t: &[TypedValue]) -> String {
    tm_formats::canonical::canonical(&Value::Array(t.iter().map(TypedValue::to_json).collect()))
        .unwrap_or_default()
}

/// The pinned test of one citation (7.3's first column): every cited key
/// present, the page within the page count, the panel registered. Run
/// only in the columns where the pinned bytes are available, so the
/// table and the page count come from them.
fn pinned_test(core: &mut Core, c: &Citation, cv: &Cited) -> Result<bool> {
    match c {
        Citation::Cells { keys, .. } => {
            let (batch, spec) = cited_table(core.env(), cv)?;
            let present: Vec<String> = tm_files::parse::key_tuples(&batch, &spec)?
                .iter()
                .map(|t| tuple_json(t))
                .collect();
            Ok(keys.iter().all(|k| present.contains(&tuple_json(k))))
        }
        Citation::Page { page, .. } => {
            let scratch = core.project.parse_cache_dir().join("scratch");
            let bytes = cv
                .bytes
                .as_ref()
                .ok_or_else(|| bytes_missing(core.env(), &cv.file.identity, &cv.row))?;
            let path = bytes_file(core.env(), &cv.file.identity, bytes, &scratch)?;
            Ok(tm_files::pdf::page_count(&path)? >= *page)
        }
        Citation::Panel { panel, .. } => {
            let mut tx = core.tx()?;
            let names = panels_of(&mut tx, &cv.row.handle)?;
            tx.rollback()?;
            Ok(names.contains(panel))
        }
        Citation::WholeFile { .. } | Citation::Reserved(_) => Ok(true),
    }
}

/// The evidence-exists check over every citation (7.3). The pinned test
/// runs only where the cell needs it (`Base::Check`).
///
/// # Errors
/// `Error::Index`; the parser's codes when a `cells` test needs the table
/// and it does not read.
fn evidence(
    core: &mut Core,
    content: &Content,
    cited: &BTreeMap<String, Cited>,
) -> Result<Evidence> {
    let mut results = Vec::new();
    for c in &content.citations {
        let t = CitationType::of(c);
        let version = match c {
            Citation::Cells { version, .. }
            | Citation::WholeFile { version }
            | Citation::Page { version, .. }
            | Citation::Panel { version, .. } => Some(*version),
            Citation::Reserved(_) => None,
        };
        let Some(v) = version else {
            let r = evidence_exists::evaluate(t, Situation::MissingNotKept, false, || false);
            results.push((subject(c), r));
            continue;
        };
        let Some(cv) = cited.get(&v.to_string()) else {
            continue;
        };
        let situation = Situation::of(cv.facts);
        let retired = cv.file.identity.retired;
        let needs_test = evidence_exists::cell(t, situation, retired).base == Base::Check;
        let passed = if needs_test {
            pinned_test(core, c, cv)?
        } else {
            false
        };
        let r = evidence_exists::evaluate(t, situation, retired, || passed);
        results.push((subject(c), r));
    }
    Ok(Evidence::combine(&results))
}

/// Whether the Checker ran for a claim (7.2; item 48's trust model).
#[derive(Debug, Clone)]
pub enum Checker {
    /// The claim has no assertion: no system check beyond evidence exists.
    NoAssertion,
    /// The Checker was not run: the pinned bytes of these cited tables are
    /// unavailable, so the assertion is `not_checkable`.
    Unavailable(Vec<VersionHandle>),
    /// The Checker ran.
    Ran(Box<RunResult>),
}

/// The tables a check reads: by their steps name, or by handle with
/// `steps` null (the `cells` citations' versions).
fn table_names(content: &Content) -> Result<Vec<(String, VersionHandle)>> {
    let mut out = Vec::new();
    match &content.steps {
        Some(steps) => {
            let entries = steps
                .get("tables")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            for (name, handle) in entries {
                let h = handle
                    .as_str()
                    .and_then(VersionHandle::parse)
                    .ok_or_else(|| {
                        Error::at(
                            Code::E6004,
                            format!("/tables/{name}"),
                            format!("{handle} is not a version handle"),
                        )
                    })?;
                out.push((name, h));
            }
        }
        None => {
            for c in &content.citations {
                if let Citation::Cells { version, .. } = c
                    && !out.iter().any(|(_, h)| h == version)
                {
                    out.push((version.to_string(), *version));
                }
            }
        }
    }
    Ok(out)
}

/// Run the Checker for a claim that has an assertion over the cited
/// tables' pinned bytes: the tables as Arrow by their steps name (or by
/// handle with `steps` null), the steps, the assertion, the citations.
/// When a table's pinned bytes are unavailable the Checker is not run
/// (7.2): the parse cache is not a substitute for the bytes (item 48).
fn run_checker(
    core: &mut Core,
    content: &Content,
    cited: &BTreeMap<String, Cited>,
    limit: usize,
) -> Result<Checker> {
    let Some(assertion) = &content.assertion else {
        return Ok(Checker::NoAssertion);
    };
    let names = table_names(content)?;
    let mut unavailable = Vec::new();
    for (_, h) in &names {
        let c = cited.get(&h.to_string()).ok_or_else(|| {
            Error::code(Code::E6001, format!("{h} is not among the cited versions"))
        })?;
        if c.bytes.is_none() {
            unavailable.push(*h);
        }
    }
    if !unavailable.is_empty() {
        return Ok(Checker::Unavailable(unavailable));
    }
    let mut tables: BTreeMap<String, InputTable> = BTreeMap::new();
    let env = core.env();
    for (name, h) in names {
        let c = &cited[&h.to_string()];
        let (batch, spec) = cited_table(env, c)?;
        tables.insert(
            name,
            InputTable {
                handle: h.to_string(),
                spec,
                batch,
            },
        );
    }
    let settings = env.engine_settings();
    let req = Request {
        tables: &tables,
        steps: content.steps.as_ref(),
        assertion,
        citations: &content.citations,
        settings: &settings,
        limit,
    };
    Ok(Checker::Ran(Box::new(run(&req))))
}

/// The Checker's run for a claim's content, for a reader that recomputes
/// the tables (`claims.evidence`): the cited versions are located first,
/// and the Checker runs only when every cited table's pinned bytes are
/// available (7.2).
///
/// # Errors
/// `E6001` when a cited table has no parse spec; the parser's codes;
/// `Error::Index`.
pub fn checker_run(core: &mut Core, content: &Content, limit: usize) -> Result<Checker> {
    let cited = cited_versions(core, content)?;
    run_checker(core, content, &cited, limit)
}

/// The `versions` block of a claim the Checker does not run (11.16): the
/// translator and rule versions, the pinned engine's version as
/// `tm-duckdb` reports it, and the build flavour.
///
/// # Errors
/// `Error::Engine` when the engine does not open.
pub fn not_run_versions(core: &Core) -> Result<Value> {
    let facts = tm_duckdb::open(core.engine_settings())?.facts()?;
    Ok(json!({
        "parse_specs": {},
        "translator": tm_checker::translate::TRANSLATOR_VERSION,
        "duckdb": facts.version,
        "extensions": Vec::<String>::new(),
        "rules": tm_checker::rules::RULES_VERSION,
        "build": facts.build,
    }))
}

/// The Checker's members of a `claim.checked` body for a claim whose
/// assertion check the Checker did not run because a cited table's pinned
/// bytes are unavailable (11.16; 7.2): `assertion.outcome` `not_checkable`,
/// `observed` `null`, `expected` the revision's 11.9 `expected`, and every
/// other member as for a claim the Checker does not run.
///
/// # Errors
/// As [`not_run_versions`].
pub fn not_checkable_members(core: &Core, content: &Content) -> Result<Map<String, Value>> {
    let expected = content
        .assertion
        .as_ref()
        .and_then(|a| tm_formats::assertion::Assertion::from_json(a).ok())
        .map_or(Value::Null, |a| a.expected_json());
    let mut m = not_run_members(core)?;
    m.insert(
        "assertion".into(),
        json!({"outcome": "not_checkable", "observed": Value::Null, "expected": expected}),
    );
    Ok(m)
}

/// The Checker's members of a `claim.checked` body for a claim the Checker
/// does not run (11.16).
///
/// # Errors
/// As [`not_run_versions`].
pub fn not_run_members(core: &Core) -> Result<Map<String, Value>> {
    let mut m = Map::new();
    m.insert("assertion".into(), Value::Null);
    m.insert("steps".into(), Value::Array(Vec::new()));
    m.insert("final_rows_hash".into(), Value::Null);
    m.insert("key_map_hash".into(), Value::Null);
    m.insert("key_map".into(), Value::Null);
    m.insert("sql".into(), Value::String(String::new()));
    m.insert("versions".into(), not_run_versions(core)?);
    m.insert("error".into(), Value::Null);
    Ok(m)
}

/// The version the key map belongs to (11.16): the `from` table's with
/// `steps`, else the `cells` citation's, else none.
#[must_use]
pub fn key_map_version(content: &Content) -> Option<VersionHandle> {
    if let Some(steps) = &content.steps {
        let from = steps.get("from").and_then(Value::as_str)?;
        return steps
            .get("tables")
            .and_then(|t| t.get(from))
            .and_then(Value::as_str)
            .and_then(VersionHandle::parse);
    }
    content.citations.iter().find_map(|c| match c {
        Citation::Cells { version, .. } => Some(*version),
        _ => None,
    })
}

/// The cited versions whose file on disk differs, each with what the next
/// scan does ([`NextScan`]), from the check's own hash, the file's latest
/// version, and this host's stat cache row, read and not written (owner
/// ruling m2, 2026-12-16).
///
/// # Errors
/// `Error::Index`.
fn disk_differs(core: &mut Core, cited: &BTreeMap<String, Cited>) -> Result<Vec<DiskDiffers>> {
    let differing: Vec<(&Cited, bool)> = cited
        .values()
        .filter(|c| c.facts.on_disk && !c.facts.matches)
        .map(|c| (c, core.project.abs(&c.file.identity.path).is_dir()))
        .collect();
    let mut out = Vec::new();
    let mut tx = core.tx()?;
    for (c, directory) in differing {
        let Some(latest) = latest_version(&mut tx, c.file.identity.file)? else {
            continue;
        };
        let cached = stat_cache::get(&mut tx, &c.file.identity.path)?.and_then(|e| e.fingerprint);
        let next_scan = match &c.disk {
            Some(fp) if *fp == latest.fingerprint => NextScan::NoNewVersion,
            Some(fp) if !directory && cached.as_ref() != Some(fp) => NextScan::NewVersion,
            _ => NextScan::Unstated,
        };
        out.push(DiskDiffers {
            version: c.row.handle,
            latest: latest.handle,
            directory,
            next_scan,
        });
    }
    tx.rollback()?;
    Ok(out)
}

/// Run both checks on a revision and build its `claim.checked`.
///
/// # Errors
/// The checks' codes above; `E1002` when the body does not validate.
pub fn check(
    core: &mut Core,
    claim_ref: ClaimRef,
    revision: &EventId,
    kind: Kind,
    content: &Content,
    limit: usize,
) -> Result<Checked> {
    let cited = cited_versions(core, content)?;
    let evidence = evidence(core, content, &cited)?;
    let checker = if kind.has_assertion_check() {
        run_checker(core, content, &cited, limit)?
    } else {
        Checker::NoAssertion
    };
    let (members, run) = match checker {
        Checker::Ran(r) => (r.verdict.body_members(), Some(*r)),
        Checker::Unavailable(_) => (not_checkable_members(core, content)?, None),
        Checker::NoAssertion => (not_run_members(core)?, None),
    };
    let ag = against(key_map_version(content), &content.cited);
    let event = checked_event(claim_ref, revision, &ag, &evidence, &members)?;
    let disk_differs = disk_differs(core, &cited)?;
    Ok(Checked {
        event,
        run,
        evidence,
        disk_differs,
    })
}

/// Every cited version is citable (6.3): `tm claim add`'s permission.
///
/// # Errors
/// `E6001`.
pub fn require_citable(core: &mut Core, content: &Content) -> Result<()> {
    let mut tx = core.tx()?;
    for v in &content.cited {
        citable(&mut tx, v)?;
    }
    tx.rollback()?;
    Ok(())
}

/// What `tm claim check REF` returns.
#[derive(Debug, Clone)]
pub struct Rechecked {
    /// The check.
    pub checked: Checked,
    /// The `claim.checked` event's ID.
    pub event: EventId,
}

/// `tm claim check REF`: re-check the current revision (section 9's
/// `claim.check` row).
///
/// # Errors
/// `E6201` unknown ref; the checks' codes; `E6202` when another command
/// revised the claim between this one's read and its lock (the check ran
/// on the earlier revision; nothing recorded; run again); the lock's and
/// the append's.
pub fn recheck(core: &mut Core, cap: &OwnerCap, claim_ref: ClaimRef) -> Result<Rechecked> {
    let (row, content) = {
        let mut tx = core.tx()?;
        let row = claim_row(&mut tx, claim_ref)?
            .ok_or_else(|| Error::code(Code::E6201, format!("no claim {claim_ref}")))?;
        let content = revision_content(&mut tx, &row.current_revision)?;
        tx.rollback()?;
        (row, content)
    };
    let limit = core.settings.rows_per_page();
    let revision = EventId::parse(&row.current_revision)
        .ok_or_else(|| Error::code(Code::E2103, "claims.current_revision is not an ID"))?;
    let checked = check(core, claim_ref, &revision, row.kind, &content, limit)?;
    let mut locked = core.lock(cap)?;
    let now = crate::ops::claim_row_under_lock(&mut locked, claim_ref)?;
    if now.current_revision != row.current_revision {
        return Err(crate::ops::revision_moved(
            claim_ref,
            &row.current_revision,
            &now.current_revision,
        ));
    }
    let committed = locked.commit(&owner(cap), std::slice::from_ref(&checked.event))?;
    locked.release()?;
    Ok(Rechecked {
        event: committed.own()[0].clone(),
        checked,
    })
}

/// The fingerprint of a registered report's file on disk now (a review
/// records it, 5.4).
///
/// # Errors
/// `Error::Io` when the file does not read.
pub fn report_fingerprint(core: &Core, rel: &str) -> Result<EventId> {
    let path = core.project.abs_inside(rel)?;
    Ok(tm_fsfacts::hash::hash_file(&path, &core.settings.hash_settings())?.fingerprint)
}

//! `tm audit` orchestration (item 80; CUJ 8; G13; section 9's `audit`
//! row): verify the chain and the kept objects, read-only and before the
//! lock; on any finding but a torn tail beyond `HEAD.offset` write the
//! report naming each finding with its code, take no lock, record no
//! event; otherwise, under the lock, re-hash every registered version's
//! file, parse every cited table from its pinned bytes and report a parse
//! cache that differs (item 48's trust model), re-run every claim check
//! and compare it with the stored verdict, list the open items, write the
//! report as `audit/<report_hash>.json` and `audit/<report_hash>.html`,
//! and record `audit.completed`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use serde_json::{Map, Value, json};
use tm_claims::claim::{Content, Kind};
use tm_formats::canonical;
use tm_formats::events::{Event, EventType, KnownEvent};
use tm_formats::id::{EventId, VersionHandle, id_of};
use tm_index::Param;
use tm_owner_cap::OwnerCap;
use tm_record::{Finding, FindingKind};

use crate::index::MainLock;
use crate::ops::claim_check::check;
use crate::ops::file_register::candidate;
use crate::ops::{
    Core, Locked, cached_table, file_by_handle, files, latest_version, owner, parse_pinned_table,
    pinned_bytes, pinned_version, read_version, spec_on_chain, version_by_handle,
};
use crate::read::Flag;
use crate::read::claims::{ClaimRow, claim_rows, current_verdict};
use crate::read::flags::compute;
use crate::{Code, Error, FormatError, Result, index, stat_cache};

/// `--since LAST` or `--since <event id>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Since {
    /// The latest `audit.completed`.
    Last,
    /// A named `audit.completed`.
    Event(EventId),
}

/// The arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    /// Skip re-hashing files confirmed at or after this audit.
    pub since: Option<Since>,
    /// Write the report under `DIR/audit/` instead of the record's.
    pub out: Option<PathBuf>,
}

/// The counts `audit.completed` carries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Files re-hashed.
    pub files_rehashed: u64,
    /// Hash mismatches.
    pub mismatches: u64,
    /// Claim checks re-run.
    pub verdicts_rerun: u64,
    /// Verdicts that changed.
    pub verdicts_changed: u64,
    /// Open flags.
    pub open_flags: u64,
}

impl Counts {
    fn to_json(self) -> Value {
        json!({
            "files_rehashed": self.files_rehashed,
            "mismatches": self.mismatches,
            "verdicts_rerun": self.verdicts_rerun,
            "verdicts_changed": self.verdicts_changed,
            "open_flags": self.open_flags,
        })
    }
}

/// What `tm audit` produced.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_field_names,
    reason = "`report_hash` is the name in `audit.completed` and section 10"
)]
pub struct Report {
    /// The `audit.json` object.
    pub json: Value,
    /// Its hash, the report's name.
    pub report_hash: EventId,
    /// Where the JSON was written.
    pub json_path: PathBuf,
    /// Where the HTML was written.
    pub html_path: PathBuf,
    /// The counts.
    pub counts: Counts,
    /// The integrity findings.
    pub findings: Vec<Finding>,
    /// What the audit reports as catalog errors (section 9's audit row:
    /// `E2101` for a torn tail the audit's own lock truncated and recorded,
    /// `E2101`, `E2102`, `E2103` for the integrity findings, `E3401` for
    /// each hash mismatch, `E3402` for each cited version whose parse
    /// cache differed from its pinned bytes, naming the claims citing it),
    /// one error per finding, per mismatched file, and per differing
    /// cache, so the codes are produced where the row lists them; the
    /// report's `integrity` and `files` lists carry the same facts as the
    /// first two, and the cache finding is reported here alone (item 80:
    /// the cache is derived, and the audit rewrites it from the bytes).
    pub errors: Vec<FormatError>,
    /// The `audit.completed` event; `None` when verification found a
    /// finding and the audit stopped with its report written and no lock
    /// taken (item 80).
    pub event: Option<EventId>,
}

fn finding_json(f: &Finding) -> Value {
    json!({
        "finding": f.kind.name(),
        "code": f.kind.code().as_str(),
        "segment": f.segment,
        "offset": f.offset,
        "object": f.object.as_ref().map(EventId::as_str),
        "message": f.message,
    })
}

/// The audit the `--since` names: `(event_id, at)`.
///
/// The index finds the candidate (`LAST` is the newest `audits` row; an
/// ID is taken as given) and the chain confirms it (item 80; section 9's
/// resolve-by-ID rule): the event is read by ID and must be an
/// `audit.completed` on the main chain, and `at` is its envelope's, not
/// the `audits` row's. The caller holds the lock on a record that
/// verified, so an ID the index places where the chain holds another
/// event is an index the chain does not confirm, and refused the same way.
///
/// # Errors
/// `E7201` when the candidate is missing or not confirmed on the chain;
/// `Error::Index`.
fn since_audit(core: &mut Core, since: &Since) -> Result<(String, String)> {
    let unknown = |what: String| Error::code(Code::E7201, what);
    let candidate = match since {
        Since::Last => {
            let mut tx = core.index.begin()?;
            let rows = tx.query_rows(
                "SELECT event_id FROM audits ORDER BY rowid DESC LIMIT 1",
                &[],
            )?;
            tx.rollback()?;
            rows.first()
                .and_then(|r| r.text(0).map(str::to_owned))
                .ok_or_else(|| unknown("no audit.completed on the chain yet".to_owned()))?
        }
        Since::Event(id) => id.as_str().to_owned(),
    };
    let stored = {
        let mut tx = core.index.begin()?;
        let in_events = !tx
            .query_rows(
                "SELECT 1 FROM events WHERE id = ?",
                &[Param::from(candidate.as_str())],
            )?
            .is_empty();
        let stored = if in_events {
            Some(index::read_event(&mut tx, &core.project.record, &candidate))
        } else {
            None
        };
        tx.rollback()?;
        stored
    };
    let not_on_chain = |why: &str| {
        unknown(format!(
            "{candidate} is not an audit.completed on the chain: {why}"
        ))
    };
    let stored = match stored {
        None => return Err(not_on_chain("the chain holds no event with that ID")),
        Some(Err(e)) if e.catalog_code() == Some(Code::E2103) => {
            return Err(not_on_chain(&e.to_string()));
        }
        Some(r) => r?,
    };
    let chain = stored.line.envelope.get("chain").and_then(Value::as_str);
    let is_audit =
        matches!(&stored.line.event, Event::Known(k) if k.ty() == EventType::AuditCompleted);
    if !is_audit || chain != Some("main") {
        return Err(not_on_chain(&format!(
            "the event is a {} on chain {}",
            stored.type_name(),
            chain.unwrap_or("(none)")
        )));
    }
    let at = stored
        .line
        .envelope
        .get("at")
        .and_then(Value::as_str)
        .ok_or_else(|| not_on_chain("its envelope has no `at`"))?
        .to_owned();
    Ok((candidate, at))
}

/// Why a re-run verdict differs from the stored one (item 80): `cache
/// differed` when the claim cites a version whose parse cache the audit
/// found differing from its pinned bytes, else the engine or the checker
/// when their versions moved, else the data.
fn cause(
    stored: &Value,
    observed: &Map<String, Value>,
    content: &Content,
    cache_differed: &BTreeSet<String>,
) -> &'static str {
    if content
        .cited
        .iter()
        .any(|v| cache_differed.contains(&v.to_string()))
    {
        return "cache differed";
    }
    let sv = stored.get("versions");
    let ov = observed.get("versions");
    let field =
        |v: Option<&Value>, k: &str| v.and_then(|x| x.get(k)).cloned().unwrap_or(Value::Null);
    if field(sv, "duckdb") != field(ov, "duckdb") || field(sv, "build") != field(ov, "build") {
        return "DuckDB version changed";
    }
    if field(sv, "translator") != field(ov, "translator")
        || field(sv, "rules") != field(ov, "rules")
    {
        return "checker version changed";
    }
    "data changed"
}

fn outcome_summary(body: &Map<String, Value>) -> Value {
    json!({
        "evidence": body.get("evidence").and_then(|e| e.get("outcome")).cloned(),
        "assertion": body.get("assertion").and_then(|a| a.get("outcome")).cloned(),
        "final_rows_hash": body.get("final_rows_hash").cloned(),
        "key_map_hash": body.get("key_map_hash").cloned(),
    })
}

/// `tm audit [--since LAST] [--out DIR]`.
///
/// The order of steps (item 80; section 9's audit row): nothing that
/// needs a sound chain runs first. The caller opens the Core without the
/// open-time index catch-up ([`Core::open_unsynced`]); the record is
/// verified read-only and before the lock; on any finding but a torn tail
/// beyond `HEAD.offset`, the report is written and the audit stops, with
/// no lock and no event; otherwise the lock is taken (which truncates a
/// torn tail, 3.1, and brings the index to the head), the settings are
/// reloaded, `--since` is resolved, the record is verified again, and on a
/// clean record the audit re-hashes, re-runs, lists, writes, and records
/// `audit.completed`.
///
/// The chain verified clean under the lock, so a chain-shaped error met
/// while the checks read through the index (`E2103` from an event the
/// index places wrongly or not at all, `E6001` for a spec every cited
/// table has on the chain) is the index's: it is rebuilt from the chain
/// (3.4's remedy, under the lock the audit holds) and the checks run once
/// more; a second failure is reported as the index's, not the chain's.
///
/// # Errors
/// `Error::Io` when `--out` cannot hold `audit/`, before anything runs;
/// `E7201` a `--since` that names no `audit.completed`; the checks' codes;
/// the lock's and the append's; `Error::Io` when the report cannot be
/// written.
pub fn audit(core: &mut Core, cap: &OwnerCap, args: &Args) -> Result<Report> {
    // The report's directory before the work: a `--out` at a file fails
    // here, not after the re-hash and the re-run.
    if let Some(out) = &args.out {
        let dir = out.join("audit");
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    }
    // Integrity first, read-only and before the lock (item 38; item 80):
    // a torn tail beyond HEAD.offset is uncommitted bytes the lock
    // truncates (3.1), not tampering; anything else stops the audit here,
    // so the index catch-up never runs on a tampered record. A stopped
    // audit's report carries `since` null: it skipped nothing.
    let findings = core.project.record.verify()?;
    if findings
        .iter()
        .any(|f| f.kind != FindingKind::TornTailBeyondHead)
    {
        return stopped(core, args, None, findings);
    }

    let mut locked = core.lock(cap)?;
    locked.core.reload_settings()?;
    let since = match &args.since {
        Some(s) => Some(since_audit(locked.core, s)?),
        None => None,
    };
    let since_id = since.as_ref().map(|(id, _)| id.clone());
    let at = locked.core.at.clone();
    let mut counts = Counts::default();
    let torn_tail = locked.read_in.torn_tail;

    // Verified again under the lock, after the truncation; a finding here
    // stops the audit the same way, the lock released with its queued
    // events as their own batch (item 75), and its report carries `since`
    // null like the stop before the lock: it skipped nothing (item 80).
    let findings = locked.core.project.record.verify()?;
    if !findings.is_empty() {
        let report = stopped(locked.core, args, None, findings);
        locked.release()?;
        return report;
    }

    let since_at = since.as_ref().map(|(_, since_at)| since_at.as_str());
    let checked = match checks(&mut locked, since_at, &at, &mut counts) {
        Err(e) if index_disagrees(&e) => {
            index::rebuild(
                &mut locked.core.index,
                &locked.core.project.record,
                MainLock::Held,
            )?;
            counts = Counts::default();
            checks(&mut locked, since_at, &at, &mut counts).map_err(|e| {
                Error::code(
                    Code::E2103,
                    format!(
                        "the index disagreed with the chain, which verifies, and was rebuilt; the audit still fails: {e}"
                    ),
                )
            })?
        }
        r => r?,
    };
    let Checked {
        files: files_json,
        verdicts: verdicts_json,
        cache_errors,
    } = checked;

    // Open items.
    let flags = compute(locked.core)?;
    let unreviewed: Vec<String> = flags
        .iter()
        .filter(|f| f.name == "promoted, not reviewed")
        .map(|f| f.subject.clone())
        .collect();
    counts.open_flags = flags.iter().filter(|f| !f.label).count() as u64;

    let report = json!({
        "audit": 1,
        "at": at,
        "since": since_id,
        "ran": ran(true),
        "integrity": [],
        "files": files_json,
        "verdicts": verdicts_json,
        "open": {
            "flags": flags.iter().map(Flag::to_json).collect::<Vec<_>>(),
            "unreviewed": unreviewed,
        },
    });
    let (report_hash, json_path, html_path) = write_report(locked.core, args, &report)?;

    let ev = KnownEvent::new(
        EventType::AuditCompleted,
        &json!({
            "report_hash": report_hash.as_str(),
            "since": since_id,
            "counts": counts.to_json(),
        }),
    )?;
    let committed = locked.commit(&owner(cap), &[ev])?;
    locked.release()?;
    let mut errors = reported_errors(torn_tail, &[], &report["files"]);
    errors.extend(cache_errors);
    Ok(Report {
        json: report,
        report_hash,
        json_path,
        html_path,
        counts,
        findings: Vec::new(),
        errors,
        event: Some(committed.own()[0].clone()),
    })
}

/// What the checks under the lock produced: the report's `files` and
/// `verdicts` entries and the parse-cache findings for standard error.
struct Checked {
    files: Vec<Value>,
    verdicts: Vec<Value>,
    cache_errors: Vec<FormatError>,
}

/// The re-hash, the re-run and the cache check, in order, over the index
/// as it stands.
fn checks(
    locked: &mut Locked<'_>,
    since_at: Option<&str>,
    at: &str,
    counts: &mut Counts,
) -> Result<Checked> {
    let files = rehash_files(locked, since_at, at, counts)?;
    let reruns = rerun_candidates(locked)?;
    let (cache_errors, cache_differed) = verify_parse_caches(locked, &reruns)?;
    let verdicts = recheck_verdicts(locked, counts, &cache_differed, &reruns)?;
    Ok(Checked {
        files,
        verdicts,
        cache_errors,
    })
}

/// A chain-shaped error from a check that reads through the index, on a
/// chain that verified clean just before: the index is wrong.
fn index_disagrees(e: &Error) -> bool {
    matches!(e.catalog_code(), Some(Code::E2103 | Code::E6001))
}

/// Item 80's `ran` object: which parts of the audit ran. Verification
/// runs in every audit; the re-hash and the re-run only when the audit
/// took the lock on a record that verified.
fn ran(rehash_and_rerun: bool) -> Value {
    json!({
        "verification": true,
        "rehash": rehash_and_rerun,
        "rerun": rehash_and_rerun,
    })
}

/// The audit that verification stopped (item 80): the report names each
/// finding with its code, `ran` says the re-hash and the re-run did not
/// run, `files`, `verdicts`, and `open` are `null` (not run; `[]` would
/// mean ran and found nothing), and no `audit.completed` is recorded.
fn stopped(
    core: &mut Core,
    args: &Args,
    since: Option<&str>,
    findings: Vec<Finding>,
) -> Result<Report> {
    let report = json!({
        "audit": 1,
        "at": core.at,
        "since": since,
        "ran": ran(false),
        "integrity": findings.iter().map(finding_json).collect::<Vec<_>>(),
        "files": Value::Null,
        "verdicts": Value::Null,
        "open": Value::Null,
    });
    let (report_hash, json_path, html_path) = write_report(core, args, &report)?;
    let errors = reported_errors(None, &findings, &report["files"]);
    Ok(Report {
        json: report,
        report_hash,
        json_path,
        html_path,
        counts: Counts::default(),
        findings,
        errors,
        event: None,
    })
}

/// Write `audit/<report_hash>.json` and `.html` under `--out DIR` or the
/// record directory (item 80).
fn write_report(core: &Core, args: &Args, report: &Value) -> Result<(EventId, PathBuf, PathBuf)> {
    let report_hash = id_of(report)?;
    let dir = args
        .out
        .clone()
        .unwrap_or_else(|| core.project.record.root().to_path_buf())
        .join("audit");
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let stem = &report_hash.as_str()[7..];
    let json_path = dir.join(format!("{stem}.json"));
    let html_path = dir.join(format!("{stem}.html"));
    let mut text = canonical::canonical(report)?;
    text.push('\n');
    crate::write_fresh(&json_path, text.as_bytes())?;
    crate::write_fresh(&html_path, html(report, &report_hash).as_bytes())?;
    Ok((report_hash, json_path, html_path))
}

/// What the audit reports as catalog errors (section 9's audit row): a
/// torn tail its own lock truncated and recorded (3.1), under `E2101`,
/// since `verify` runs after the truncation; each integrity finding under
/// its code (`E2101`, `E2102`, `E2103`); and each hash mismatch under
/// `E3401`.
fn reported_errors(
    torn_tail: Option<tm_record::TornTail>,
    findings: &[Finding],
    files: &Value,
) -> Vec<FormatError> {
    let mut errors: Vec<FormatError> = torn_tail
        .map(|t| {
            FormatError::new(
                Code::E2101,
                format!(
                    "a torn tail of {} bytes beyond HEAD.offset {} in segment {} was truncated at lock time and recorded",
                    t.bytes, t.offset, t.segment
                ),
            )
        })
        .into_iter()
        .collect();
    errors.extend(
        findings
            .iter()
            .map(|f| FormatError::new(f.kind.code(), format!("{}: {}", f.kind.name(), f.message))),
    );
    for f in files.as_array().into_iter().flatten() {
        if f.get("observed").is_some_and(|o| !o.is_null()) {
            errors.push(
                FormatError::new(
                    Code::E3401,
                    format!(
                        "{} re-hashes to {} but its latest version {} is {}",
                        f["path"].as_str().unwrap_or_default(),
                        f["observed"].as_str().unwrap_or_default(),
                        f["version"].as_str().unwrap_or_default(),
                        f["expected"].as_str().unwrap_or_default()
                    ),
                )
                .with_subject(f["path"].as_str().unwrap_or_default()),
            );
        }
    }
    errors
}

/// Files: a full re-hash of every registered input against its latest
/// version's fingerprint, skipping a file only when its stat cache row
/// confirmed that version at or after `since_at` (7.3: `--since` trusts a
/// confirmation): the row holds a snapshot, its fingerprint is the latest
/// version's as read from the chain, and its `confirmed_at` is at or after
/// `since_at`. Any other row confirms nothing the skip can trust, whatever
/// its `confirmed_at`: one with no fingerprint (`possibly changed
/// (unconfirmed)`), no snapshot (missing at that scan), or another
/// version's fingerprint (a later version recorded through another index
/// over the one record); that file is re-hashed, or listed as absent.
/// Returns the `files` entries of the report (one per mismatch, and one
/// per registered file absent from disk, with `observed` null) and counts
/// the rest.
fn rehash_files(
    locked: &mut Locked<'_>,
    since_at: Option<&str>,
    at: &str,
    counts: &mut Counts,
) -> Result<Vec<Value>> {
    let rows = locked.core.read(files)?;
    let mut files_json = Vec::new();
    for f in &rows {
        let (latest, entry) = {
            let mut tx = locked.core.tx()?;
            let l = latest_version(&mut tx, f.identity.file)?;
            let e = stat_cache::get(&mut tx, &f.identity.path)?;
            tx.rollback()?;
            (l, e)
        };
        let Some(latest) = latest else {
            continue;
        };
        // The baseline is the chain's (section 9's resolve-by-ID rule;
        // item 80): the index row found the candidate, the
        // `file.version_added` it names gives the expected fingerprint.
        let latest = read_version(locked.core, &latest)?;
        if let Some(since_at) = since_at
            && let Some(e) = &entry
            && e.snapshot.is_some()
            && e.fingerprint.as_ref() == Some(&latest.fingerprint)
            && e.confirmed_at.as_deref().is_some_and(|c| c >= since_at)
        {
            continue;
        }
        let abs = locked.core.project.abs_inside(&f.identity.path)?;
        let dependents: Vec<String> = {
            let mut tx = locked.core.tx()?;
            let r = tx.query_rows(
                "SELECT ref FROM claim_cites WHERE version = ? ORDER BY CAST(substr(ref, 2) AS INTEGER)",
                &[Param::from(latest.handle.to_string())],
            )?;
            tx.rollback()?;
            r.iter()
                .filter_map(|x| x.text(0).map(str::to_owned))
                .collect()
        };
        if !abs.exists() {
            // Absent from disk: listed with `observed` null, counted in
            // neither `files_rehashed` nor `mismatches` (item 80).
            files_json.push(json!({
                "path": f.identity.path,
                "version": latest.handle.to_string(),
                "expected": latest.fingerprint.as_str(),
                "observed": Value::Null,
                "last_confirmed": entry.as_ref().and_then(|e| e.confirmed_at.clone()),
                "dependents": dependents,
            }));
            continue;
        }
        counts.files_rehashed += 1;
        let cand = candidate(locked.core.env(), &abs)?;
        if cand.fingerprint == latest.fingerprint {
            let mut tx = locked.core.tx()?;
            stat_cache::put(
                &mut tx,
                &f.identity.path,
                Some(cand.snapshot),
                Some(&latest.fingerprint),
                at,
            )?;
            tx.commit()?;
        } else {
            counts.mismatches += 1;
            files_json.push(json!({
                "path": f.identity.path,
                "version": latest.handle.to_string(),
                "expected": latest.fingerprint.as_str(),
                "observed": cand.fingerprint.as_str(),
                "last_confirmed": entry.as_ref().and_then(|e| e.confirmed_at.clone()),
                "dependents": dependents,
            }));
        }
    }
    Ok(files_json)
}

/// A claim the re-run checks, resolved from the chain by event ID (item
/// 80; section 9's resolve-by-ID rule): the index's `claims` row and the
/// `verdicts` row of its current revision find the candidate; the stored
/// verdict, the revision's content, and the kind are read from the
/// `claim.checked`, the `claim.added` or `claim.revised`, and the
/// `claim.added` they name. The parse-cache check takes its cited versions
/// from `content`, so it rests on no `claim_cites` row.
struct Rerun {
    row: ClaimRow,
    stored_body: Value,
    content: Content,
    kind: Kind,
    revision: EventId,
}

/// Every claim with a stored verdict for its current revision, read from
/// the chain. A `claim.checked` whose `revision` is not the row's current
/// revision is `E2103`: the index names a verdict of another revision.
fn rerun_candidates(locked: &mut Locked<'_>) -> Result<Vec<Rerun>> {
    let claims = locked.core.read(claim_rows)?;
    let mut out = Vec::new();
    for row in claims {
        let stored = locked.core.read(|tx| current_verdict(tx, &row))?;
        let Some(stored) = stored else {
            continue;
        };
        let revision = EventId::parse(&row.current_revision)
            .ok_or_else(|| Error::code(Code::E2103, "claims.current_revision is not an ID"))?;
        let checked_event = chain_event(locked.core, &stored.event_id, "claim.checked")?;
        let checked_revision = checked_event.get("revision").and_then(Value::as_str);
        if checked_revision != Some(row.current_revision.as_str()) {
            return Err(Error::code(
                Code::E2103,
                format!(
                    "the index files {} as a verdict of revision {}, but the event on the chain checks {}",
                    stored.event_id,
                    row.current_revision,
                    checked_revision.unwrap_or("no revision")
                ),
            ));
        }
        let stored_body = Value::Object(checked_event.body().clone());
        let content = Content::from_body(&chain_event(
            locked.core,
            &row.current_revision,
            "claim.added or claim.revised",
        )?);
        let added = chain_event(locked.core, &row.id, "claim.added")?;
        let kind = added
            .get("kind")
            .and_then(Value::as_str)
            .and_then(Kind::parse)
            .ok_or_else(|| {
                Error::code(
                    Code::E2103,
                    format!("{} carries no claim kind; it is not a claim.added", row.id),
                )
            })?;
        out.push(Rerun {
            row,
            stored_body,
            content,
            kind,
            revision,
        });
    }
    Ok(out)
}

/// Item 48's trust model, part (c): for each version cited by a claim the
/// re-run checks (the set from each claim's content on the chain, not from
/// `claim_cites`, so a `claim_cites` row removed from the index removes no
/// version from this check) whose pinned bytes are available (its
/// fingerprint and spec read from the chain), parse the table from the
/// bytes with its spec and compare it with the parse cache. A cache that
/// differs (in schema or in any value) or does not read is rewritten from
/// the bytes and reported under `E3402` with the claims citing the
/// version; an absent cache file is written without a report; a cache
/// equal to the bytes is left as it is. The re-run that follows reads the
/// bytes-derived cache, so the audit's verdicts come from the bytes.
/// Returns the errors and the handles of the versions whose cache
/// differed, for the verdicts' `cause`.
fn verify_parse_caches(
    locked: &mut Locked<'_>,
    reruns: &[Rerun],
) -> Result<(Vec<FormatError>, BTreeSet<String>)> {
    let mut cited: BTreeMap<VersionHandle, Vec<String>> = BTreeMap::new();
    for r in reruns {
        for v in &r.content.cited {
            let refs = cited.entry(*v).or_default();
            let claim_ref = r.row.claim_ref.to_string();
            if !refs.contains(&claim_ref) {
                refs.push(claim_ref);
            }
        }
    }
    let mut errors = Vec::new();
    let mut differed = BTreeSet::new();
    for (handle, refs) in cited {
        let version = handle.to_string();
        let (file, row) = {
            let mut tx = locked.core.tx()?;
            let file = file_by_handle(&mut tx, handle.file)?;
            let row = version_by_handle(&mut tx, &handle)?;
            tx.rollback()?;
            (file, row)
        };
        let (Some(file), Some(row)) = (file, row) else {
            continue;
        };
        // The fingerprint and the spec are the chain's (section 9's
        // resolve-by-ID rule; item 80); the index rows found the candidate.
        let row = pinned_version(locked.core, &row)?;
        let Some((spec, spec_fp)) = spec_on_chain(locked.core, handle.file)? else {
            continue;
        };
        let env = locked.core.env();
        let Some(bytes) = pinned_bytes(env, &file.identity, &row)? else {
            continue;
        };
        let cached = cached_table(env, &row, &spec, &spec_fp)?;
        let cache_path = env.parse_cache().path(&row.fingerprint, &spec_fp);
        let had_file = cache_path.is_file();
        let fresh = parse_pinned_table(env, &file.identity, &bytes, &spec)?;
        let equal = cached.as_ref() == Some(&fresh);
        if !equal {
            env.parse_cache()
                .store(&row.fingerprint, &spec_fp, &fresh)?;
        }
        if had_file && !equal {
            differed.insert(version.clone());
            errors.push(
                FormatError::new(
                    Code::E3402,
                    format!(
                        "the parse cache of {version} ({}) differed from the table parsed from its pinned bytes and was rewritten; cited by {}",
                        file.identity.path,
                        refs.join(", ")
                    ),
                )
                .with_subject(version),
            );
        }
    }
    Ok((errors, differed))
}

/// A known event read from the chain by ID through the index's `events`
/// table (section 9's resolve-by-ID rule): the index names the candidate,
/// the chain is the baseline.
///
/// # Errors
/// `E2103` when the ID is not on the chain, the position does not hold
/// it, or the event is opaque; `Error::Index`.
fn chain_event(core: &mut Core, id: &str, what: &str) -> Result<KnownEvent> {
    let mut tx = core.index.begin()?;
    let stored = index::read_event(&mut tx, &core.project.record, id)?;
    tx.rollback()?;
    match stored.line.event {
        Event::Known(k) => Ok(k),
        Event::Opaque(_) => Err(Error::code(
            Code::E2103,
            format!("{id} is opaque; it is not a {what}"),
        )),
    }
}

/// Verdicts: every claim's current revision re-checked, over the tables
/// `verify_parse_caches` left equal to the pinned bytes, and compared with
/// the stored verdict on `evidence`, `assertion`, `final_rows_hash`, and
/// `key_map_hash` ([`rerun_candidates`] read the baseline from the chain;
/// item 80; 5.3's index row: a forged index row changes no audit result).
/// Returns the `verdicts` entries of the report (one per change) and
/// counts the rest.
fn recheck_verdicts(
    locked: &mut Locked<'_>,
    counts: &mut Counts,
    cache_differed: &BTreeSet<String>,
    reruns: &[Rerun],
) -> Result<Vec<Value>> {
    let limit = locked.core.settings.rows_per_page();
    let mut verdicts_json = Vec::new();
    for r in reruns {
        let checked = check(
            locked.core,
            r.row.claim_ref,
            &r.revision,
            r.kind,
            &r.content,
            limit,
        )?;
        counts.verdicts_rerun += 1;
        let observed = checked.event.body();
        let stored_summary = r
            .stored_body
            .as_object()
            .map_or(Value::Null, outcome_summary);
        let observed_summary = outcome_summary(observed);
        if stored_summary != observed_summary {
            counts.verdicts_changed += 1;
            verdicts_json.push(json!({
                "ref": r.row.claim_ref.to_string(),
                "revision": r.row.current_revision,
                "stored": stored_summary,
                "observed": observed_summary,
                "cause": cause(&r.stored_body, observed, &r.content, cache_differed),
            }));
        }
    }
    Ok(verdicts_json)
}

/// HTML-escape a string for text and attribute positions.
#[must_use]
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => escape(s),
        other => escape(&other.to_string()),
    }
}

fn table(rows: &[Value], columns: &[&str]) -> String {
    section(Some(rows), columns, 0)
}

/// A section's table; `None` rows is a part that did not run (item 80): a
/// stopped audit's `files`, `verdicts`, and `open` are `null`, and the
/// page says so instead of printing an empty table that reads as "none".
fn section(rows: Option<&[Value]>, columns: &[&str], findings: usize) -> String {
    let mut out = String::from("<table><thead><tr>");
    for c in columns {
        let _ = write!(out, "<th>{}</th>", escape(c));
    }
    out.push_str("</tr></thead><tbody>");
    let Some(rows) = rows else {
        let _ = write!(
            out,
            "<tr><td colspan=\"{}\">not run: verification found {findings} finding(s)</td></tr></tbody></table>",
            columns.len()
        );
        return out;
    };
    if rows.is_empty() {
        let _ = write!(out, "<tr><td colspan=\"{}\">none</td></tr>", columns.len());
    }
    for r in rows {
        out.push_str("<tr>");
        for c in columns {
            let _ = write!(out, "<td>{}</td>", cell(r.get(*c).unwrap_or(&Value::Null)));
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table>");
    out
}

/// The plain `audit.html` of item 80: the report object itself in a
/// `tm-data` block written under 11.20's escaping rule (every `<`, `>`,
/// and `&` as a `\u` escape, so no value can close the block) and one
/// table per section; no external resources.
#[must_use]
pub fn html(report: &Value, report_hash: &EventId) -> String {
    // A part that did not run (item 80) is `null`; `[]` ran and found
    // nothing.
    let rows = |k: &str| -> Option<Vec<Value>> { report.get(k).and_then(Value::as_array).cloned() };
    let findings = rows("integrity").map_or(0, |f| f.len());
    let open = report.get("open").cloned().unwrap_or(Value::Null);
    let flags = open.get("flags").and_then(Value::as_array).cloned();
    let unreviewed: Option<Vec<Value>> = open
        .get("unreviewed")
        .and_then(Value::as_array)
        .map(|u| u.iter().map(|r| json!({"ref": r})).collect());
    let ran_flag = |k: &str| {
        report
            .get("ran")
            .and_then(|r| r.get(k))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    let ran = if ran_flag("rehash") && ran_flag("rerun") {
        "Verification, the re-hash, and the re-run ran.".to_owned()
    } else {
        format!(
            "Verification ran and found {findings} finding(s); the re-hash and the re-run did not run, and no audit.completed was recorded."
        )
    };
    let data = crate::view::script_json(report);
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>tm audit {hash}</title>\
<style>body{{font-family:sans-serif;margin:2em}}table{{border-collapse:collapse}}td,th{{border:1px solid #999;padding:.2em .5em;text-align:left}}</style>\
</head><body><h1>tm audit</h1><p>Report <code>{hash}</code>, at {at}{since}. {ran}</p>\
<h2>Integrity</h2>{integrity}<h2>Hash mismatches</h2>{files}<h2>Verdict changes</h2>{verdicts}\
<h2>Open flags</h2>{flags}<h2>Unreviewed claims</h2>{unreviewed}\
<script type=\"application/json\" id=\"tm-data\">{data}</script></body></html>\n",
        hash = escape(report_hash.as_str()),
        at = cell(report.get("at").unwrap_or(&Value::Null)),
        since = match report.get("since") {
            Some(Value::String(s)) => format!(", since {}", escape(s)),
            _ => String::new(),
        },
        integrity = table(
            &rows("integrity").unwrap_or_default(),
            &["finding", "code", "segment", "offset", "object", "message"]
        ),
        files = section(
            rows("files").as_deref(),
            &[
                "path",
                "version",
                "expected",
                "observed",
                "last_confirmed",
                "dependents"
            ],
            findings
        ),
        verdicts = section(
            rows("verdicts").as_deref(),
            &["ref", "revision", "stored", "observed", "cause"],
            findings
        ),
        flags = section(
            flags.as_deref(),
            &["kind", "name", "subject_kind", "subject", "reason", "next"],
            findings
        ),
        unreviewed = section(unreviewed.as_deref(), &["ref"], findings),
    )
}

/// The report path `audit.last` returns, relative to an export directory
/// (section 10).
#[must_use]
pub fn relative_html_path(report_hash: &str) -> String {
    format!(
        "audit/{}.html",
        report_hash.strip_prefix("sha256:").unwrap_or(report_hash)
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use std::path::Path;

    use tm_files::Registration;

    /// 11.20's escaping rule on `audit.html` (item 80): the block is the
    /// report object with no raw `<`, `>`, or `&`, and decodes back to it.
    #[test]
    fn the_audit_page_block_is_the_report_object_under_the_escaping_rule() {
        let hash = EventId::parse(&format!("sha256:{}", "ab".repeat(32))).unwrap();
        let report = json!({
            "audit": 1,
            "at": "2026-12-02T00:00:00Z",
            "since": null,
            "integrity": [{"finding": "segment_byte_changed", "segment": 1, "offset": 2, "object": null,
                           "message": "</script><script>alert(1)</script> & <!--"}],
            "files": [{"path": "a<b>.tsv", "version": "F1@v1", "expected": "x", "observed": "y",
                       "last_confirmed": null, "dependents": []}],
            "verdicts": [],
            "open": {"flags": [], "unreviewed": ["C1"]},
        });
        let page = html(&report, &hash);
        let marker = "id=\"tm-data\">";
        let start = page.find(marker).unwrap() + marker.len();
        let end = start + page[start..].find("</script>").unwrap();
        let block = &page[start..end];
        assert!(
            !block.contains('<') && !block.contains('>') && !block.contains('&'),
            "the block holds a raw character: {block}"
        );
        let back: Value = serde_json::from_str(block).unwrap();
        assert_eq!(back, report, "the block decodes to the report object");
        assert!(
            page.contains("a&lt;b&gt;.tsv"),
            "the table cell is escaped text: {page}"
        );
        assert!(
            !page.contains("<script>alert"),
            "no raw script element on the page: {page}"
        );
    }

    /// Item 80 (review m1): a stopped audit's `files`, `verdicts`, and
    /// `open` are `null`, and the page says each did not run and why,
    /// instead of printing "none" as a clean audit would.
    #[test]
    fn a_stopped_audit_page_says_which_parts_did_not_run() {
        let hash = EventId::parse(&format!("sha256:{}", "cd".repeat(32))).unwrap();
        let stopped = json!({
            "audit": 1,
            "at": "2026-12-07T00:00:00Z",
            "since": null,
            "ran": {"verification": true, "rehash": false, "rerun": false},
            "integrity": [{"finding": "segment_line_removed", "code": "E2103", "segment": 1,
                           "offset": 0, "object": null, "message": "m"}],
            "files": null,
            "verdicts": null,
            "open": null,
        });
        let page = html(&stopped, &hash);
        let not_run = page
            .matches("not run: verification found 1 finding(s)")
            .count();
        assert_eq!(
            not_run, 4,
            "looked for the not-run cell under hash mismatches, verdict changes, open flags, and unreviewed claims; found {not_run} in {page}"
        );
        assert!(
            page.contains("the re-hash and the re-run did not run"),
            "looked for the heading line naming the parts that did not run; page: {page}"
        );
        assert!(
            !page.contains(">none<"),
            "a stopped audit prints no `none` cell that reads as a clean section; page: {page}"
        );
        let clean = json!({
            "audit": 1, "at": "2026-12-07T00:00:00Z", "since": null,
            "ran": {"verification": true, "rehash": true, "rerun": true},
            "integrity": [], "files": [], "verdicts": [], "open": {"flags": [], "unreviewed": []},
        });
        let page = html(&clean, &hash);
        assert!(
            page.contains("Verification, the re-hash, and the re-run ran.")
                && !page.contains("not run:"),
            "a clean audit's page says every part ran; page: {page}"
        );
    }

    use super::*;
    use crate::ops::file_register;
    use crate::testutil::Fixture;

    /// n3 of the P7 core review: a registered file absent from disk is in
    /// the report's `files` with `observed` null, counted in neither
    /// `files_rehashed` nor `mismatches`.
    #[test]
    fn an_absent_registered_file_is_listed_with_observed_null() {
        let mut fx = Fixture::init();
        fx.write("data.tsv", "a\tb\n1\t2\n");
        file_register::register(
            &mut fx.core,
            &fx.cap,
            &file_register::Args {
                path: Path::new("data.tsv"),
                registration: Registration {
                    title: "Data".into(),
                    description: "A table".into(),
                    source: None,
                },
                checksums: None,
                defer_hash: false,
            },
        )
        .unwrap();
        std::fs::remove_file(fx.repo.join("data.tsv")).unwrap();
        let report = audit(&mut fx.core, &fx.cap, &Args::default()).unwrap();
        assert_eq!(report.counts.files_rehashed, 0);
        assert_eq!(report.counts.mismatches, 0);
        let files = report.json["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "{files:?}");
        assert_eq!(files[0]["path"], "data.tsv");
        assert_eq!(files[0]["version"], "F1@v1");
        assert!(files[0]["observed"].is_null());
        assert_eq!(files[0]["dependents"].as_array().unwrap().len(), 0);
        assert_eq!(report.findings, Vec::<Finding>::new());
    }
}

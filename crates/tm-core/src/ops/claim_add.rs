//! `claim.add` (section 9; CUJ 6; items 64 and 74): allocate `C<n>` under
//! the lock, write the claim straight into the main chain, run both checks,
//! store the verdict, keep each cited version not yet kept (an owner
//! claim's add is its first promotion, 7.1; D4) in the same batch, and
//! rescan the report for the ref's spans.

use std::path::{Path, PathBuf};

use tm_claims::claim::{Claim, Content, Kind};
use tm_claims::refs;
use tm_formats::canonical;
use tm_formats::citation::Citation;
use tm_formats::events::{Event, KnownEvent};
use tm_formats::id::{ClaimRef, EventId, VersionHandle};
use tm_owner_cap::OwnerCap;

use crate::ops::claim_check::{Checked, check, require_citable};
use crate::ops::file_attrs::{KeepPlan, KeptCited, PlannedKeep, keep_planned, plan_cited_keeps};
use crate::ops::report_check::rescan;
use crate::ops::{Core, Locked, owner, report_by_handle_or_path, spec_of};
use crate::read::Flag;
use crate::read::flags::flags_of_claim;
use crate::{Code, Error, Result, index};

/// `tm claim add`'s arguments (item 83's spelling, parsed by the CLI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// `--report PATH|HANDLE`.
    pub report: String,
    /// `--ref REF`: the author's expectation of the allocated ref.
    pub expected_ref: Option<ClaimRef>,
    /// `--sentence S`.
    pub sentence: String,
    /// `--cited HANDLE...` in the 11.23 CLI spelling.
    pub cited: Vec<String>,
    /// `--steps FILE`.
    pub steps_file: Option<PathBuf>,
    /// `--assert FILE`.
    pub assert_file: Option<PathBuf>,
    /// `--kind`.
    pub kind: Kind,
    /// `--qualifiers Q`.
    pub qualifiers: Option<String>,
    /// The owner confirmed keeping a cited version above `keep.warn_mib`
    /// (the CLI asks, as `tm file keep` does, and calls again with this
    /// set); not a flag of item 83's spelling.
    pub keep_confirmed: bool,
}

/// What `claim.add` did.
#[derive(Debug, Clone)]
pub struct Added {
    /// The allocated ref.
    pub claim_ref: ClaimRef,
    /// The `claim.added` event.
    pub event: EventId,
    /// The `claim.checked` event.
    pub checked_event: EventId,
    /// The check: verdict, per-step tables, evidence.
    pub check: Checked,
    /// The cited versions this add kept (reason `promotion`), in `cited`
    /// order; empty when every cited version was kept already or could
    /// not be kept (section 9's `claim.add` row).
    pub kept: Vec<KeptCited>,
    /// The claim's flags after the add.
    pub flags: Vec<Flag>,
    /// Spans of the ref found in the report.
    pub spans: usize,
}

/// What `claim.add` or `claim.supersede` decided.
#[derive(Debug, Clone)]
pub enum Outcome {
    /// The claim was added (boxed: the check's tables make it large).
    Added(Box<Added>),
    /// A cited version is above `keep.warn_mib` and `keep_confirmed` was
    /// not given: nothing written, no ref allocated; the CLI asks the
    /// confirmation `tm file keep` asks and calls again, and a decline or
    /// a question that cannot be asked is [`size_confirmation_refused`]
    /// (section 9's `claim.add` row).
    NeedsConfirmation {
        /// Every cited version above the threshold, in `cited` order, each
        /// with its size in bytes; the one confirmation keeps them all.
        versions: Vec<(VersionHandle, u64)>,
        /// The threshold in MiB.
        warn_mib: u64,
    },
}

/// `versions` as a confirmation question or refusal names them: `F1@v1
/// (N bytes)`, comma-separated.
#[must_use]
pub fn versions_text(versions: &[(VersionHandle, u64)]) -> String {
    versions
        .iter()
        .map(|(v, size)| format!("{v} ({size} bytes)"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The `E3204` of a size confirmation at a claim's first keep of
/// `versions` that was declined or could not be asked (section 9's
/// `claim.add` row; owner ruling D1, 2026-12-15): nothing was recorded,
/// and the message names every version the yes would have kept and the
/// ways on.
#[must_use]
pub fn size_confirmation_refused(versions: &[(VersionHandle, u64)], warn_mib: u64) -> Error {
    let only = versions
        .iter()
        .map(|(v, _)| format!("`tm file keep {v} --fingerprint-only`"))
        .collect::<Vec<_>>()
        .join(", ");
    let (which, each) = if versions.len() == 1 {
        ("it", "the version")
    } else {
        ("them", "each version")
    };
    Error::code(
        Code::E3204,
        format!(
            "keeping {}, above keep.warn_mib of {warn_mib} MiB, with the claim was not confirmed, so nothing was recorded: answer y (a `y` line on standard input confirms, terminal or not) to keep {which}, keep {each} as its fingerprint only first ({only}), or raise the threshold (`tm settings set keep.warn_mib N`)",
            versions_text(versions)
        ),
    )
}

impl Outcome {
    /// The add, when one happened.
    #[must_use]
    pub fn into_added(self) -> Option<Added> {
        match self {
            Outcome::Added(a) => Some(*a),
            Outcome::NeedsConfirmation { .. } => None,
        }
    }
}

/// Read a `--steps` or `--assert` file as I-JSON (11.1).
///
/// # Errors
/// `E1003` not I-JSON; `E1001` a float; `Error::Io`.
pub fn read_json_file(path: &Path) -> Result<serde_json::Value> {
    let bytes = crate::read_file(path)?;
    Ok(canonical::parse_bytes(&bytes)?)
}

/// The version a CLI citation spelling names: the text up to its first
/// unescaped `#`.
///
/// # Errors
/// `E6007` when it is not a version handle.
pub fn cited_version(text: &str) -> Result<VersionHandle> {
    let mut end = text.len();
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'#' => {
                end = i;
                break;
            }
            _ => i += 1,
        }
    }
    VersionHandle::parse(&text[..end]).ok_or_else(|| {
        Error::code(
            Code::E6007,
            format!("{text:?} does not start with a version handle F<n>@v<m>"),
        )
    })
}

/// Build the content a `claim.added` or a supersede's replacement records
/// (11.16): citations parsed per the cited versions' specs, the `--steps`
/// and `--assert` files read, `cited` the versions the citations and the
/// steps name, each once.
///
/// # Errors
/// `E6007` malformed citation; `E1003`, `E1001`, `E1004` for the files;
/// `E6002` for a kind that does not match its inputs, for an assertion
/// with `steps` null and no `cells` citation, and for one whose `cells`
/// citations name two versions (7.2); `Error::Index`.
pub fn build_content(core: &mut Core, args: &Args) -> Result<Content> {
    let steps = args.steps_file.as_deref().map(read_json_file).transpose()?;
    let assertion = args
        .assert_file
        .as_deref()
        .map(read_json_file)
        .transpose()?;
    match (
        args.kind.has_assertion_check(),
        assertion.is_some(),
        steps.is_some(),
    ) {
        (true, false, _) => {
            return Err(Error::code(
                Code::E6002,
                format!(
                    "a {} claim carries an assertion (`--assert`)",
                    args.kind.as_str()
                ),
            ));
        }
        (false, true, _) | (false, _, true) => {
            return Err(Error::code(
                Code::E6002,
                "a qualitative claim carries neither steps nor an assertion",
            ));
        }
        (true, true, _) | (false, false, false) => {}
    }
    let mut citations = Vec::new();
    let mut cited: Vec<VersionHandle> = Vec::new();
    let mut tx = core.tx()?;
    for text in &args.cited {
        let v = cited_version(text)?;
        let spec = spec_of(&mut tx, v.file)?.map(|(s, _)| s);
        citations.push(Citation::parse_cli(text, spec.as_ref())?);
        if !cited.contains(&v) {
            cited.push(v);
        }
    }
    tx.rollback()?;
    // 7.2: an assertion is checked over the steps' final table or, with
    // steps null, the rows a `cells` citation names; with neither there is
    // no table, and the claim is refused here, before any event (section
    // 9's claim.add row, inherited by claim.supersede). The Checker's own
    // guard for the same shape stays.
    if assertion.is_some()
        && steps.is_none()
        && !citations
            .iter()
            .any(|c| matches!(c, Citation::Cells { .. }))
    {
        return Err(Error::code(
            Code::E6002,
            format!(
                "a {} claim with an assertion (`--assert`) and no `--steps` cites cells \
                 (`--cited F<n>@v<m>#<key>=<value>`), the rows the assertion is checked over: \
                 `--steps` is absent and no citation names cells (7.2)",
                args.kind.as_str()
            ),
        ));
    }
    // 7.2 (review n3): with `steps` null the final table is one table, so
    // every `cells` citation names one version; two would leave the Checker
    // to take whichever it met first.
    if assertion.is_some() && steps.is_none() {
        let mut cells_versions: Vec<VersionHandle> = Vec::new();
        for c in &citations {
            if let Citation::Cells { version, .. } = c
                && !cells_versions.contains(version)
            {
                cells_versions.push(*version);
            }
        }
        if cells_versions.len() > 1 {
            return Err(Error::code(
                Code::E6002,
                format!(
                    "a {} claim with an assertion and no `--steps` is checked over the rows its cells citations name in one table, but they name {} versions ({}): cite one version by key, or write `--steps` over the tables (7.2)",
                    args.kind.as_str(),
                    cells_versions.len(),
                    cells_versions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" and ")
                ),
            ));
        }
    }
    if let Some(s) = &steps
        && let Some(tables) = s.get("tables").and_then(serde_json::Value::as_object)
    {
        for h in tables.values() {
            if let Some(v) = h.as_str().and_then(VersionHandle::parse)
                && !cited.contains(&v)
            {
                cited.push(v);
            }
        }
    }
    Ok(Content {
        sentence: args.sentence.clone(),
        cited,
        citations,
        steps,
        assertion,
        qualifiers: args.qualifiers.clone(),
    })
}

/// `tm claim add`'s refusals that need no lock (section 9's checks), first
/// failure first: citability; then each citation in the order given, a
/// `cells` citation's keys at add time (`E6003`; `E3203` when the cited
/// version's pinned bytes are unavailable, so no table can validate them)
/// and a `page` citation on a file without a page tree (`E3302`); then the
/// steps and assertion against the cited specs (the first 11.8 or 11.9
/// error).
///
/// # Errors
/// `E6001`, `E6002`, `E6003`, `E3203`, `E6004`, `E6005`, `E6006`, `E3302`.
pub fn validate(core: &mut Core, content: &Content) -> Result<()> {
    require_citable(core, content)?;
    // E6003: a cells citation's key absent from the pinned version now.
    // Each cited version's table is located, hashed and loaded once,
    // however many citations name it.
    let mut keys_present: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for c in &content.citations {
        match c {
            Citation::Cells { version, keys, .. } => {
                if let std::collections::btree_map::Entry::Vacant(slot) =
                    keys_present.entry(version.to_string())
                {
                    let (file, row) = {
                        let mut tx = core.tx()?;
                        let r = super::citable(&mut tx, version)?;
                        tx.rollback()?;
                        r
                    };
                    // The keys are validated against the pinned table, which
                    // exists only while the pinned bytes do (item 48): E3203
                    // otherwise, whatever the parse cache holds.
                    let (batch, spec, _) = super::pinned_table(core, &file.identity, &row)?;
                    let present: Vec<String> = tm_files::parse::key_tuples(&batch, &spec)?
                        .iter()
                        .map(|t| {
                            tm_files::parse::key_tuple_json(t, &(0..t.len()).collect::<Vec<_>>())
                        })
                        .collect();
                    slot.insert(present);
                }
                let present = &keys_present[&version.to_string()];
                for k in keys {
                    let text =
                        tm_files::parse::key_tuple_json(k, &(0..k.len()).collect::<Vec<_>>());
                    if !present.contains(&text) {
                        return Err(Error::code(
                            Code::E6003,
                            format!("{version} has no row with key {text}"),
                        ));
                    }
                }
            }
            Citation::Page { version, .. } => {
                let mut tx = core.tx()?;
                let (file, row) = super::citable(&mut tx, version)?;
                tx.rollback()?;
                let scratch = core.project.parse_cache_dir().join("scratch");
                let path = super::version_file(core.env(), &file.identity, &row, &scratch)?;
                tm_files::pdf::page_count(&path)?;
            }
            _ => {}
        }
    }
    if let Some(assertion) = &content.assertion {
        // The 11.8 and 11.9 checks against the cited specs, before anything
        // runs; a refusal, not a verdict (section 9).
        let mut schemas = std::collections::BTreeMap::new();
        let mut cited_schema = None;
        let mut tx = core.tx()?;
        if let Some(steps) = &content.steps
            && let Some(tables) = steps.get("tables").and_then(serde_json::Value::as_object)
        {
            for (name, h) in tables {
                if let Some(v) = h.as_str().and_then(VersionHandle::parse)
                    && let Some((spec, _)) = spec_of(&mut tx, v.file)?
                {
                    schemas.insert(
                        name.clone(),
                        tm_formats::steps::TableSchema::from_spec(&spec),
                    );
                }
            }
        }
        if content.steps.is_none()
            && let Some(v) = content.citations.iter().find_map(|c| match c {
                Citation::Cells { version, .. } => Some(*version),
                _ => None,
            })
            && let Some((spec, _)) = spec_of(&mut tx, v.file)?
        {
            cited_schema = Some(tm_formats::steps::TableSchema::from_spec(&spec));
        }
        tx.rollback()?;
        tm_checker::rules::validate(
            content.steps.as_ref(),
            assertion,
            &schemas,
            cited_schema.as_ref(),
        )?;
    }
    Ok(())
}

/// The chain's last `claim.added` with a `C<n>` ref (item 64).
fn chain_last_owner_ref(core: &Core) -> Result<Option<ClaimRef>> {
    let mut last = None;
    for e in core.project.record.events_of_type("claim.added")? {
        let e = e?;
        if let Event::Known(k) = &e.line.event
            && let Some(c) = Claim::from_body(k)
            && matches!(c.claim_ref, ClaimRef::Owner(_))
        {
            last = Some(c.claim_ref);
        }
    }
    Ok(last)
}

/// Allocate the next `C<n>` under the lock (item 64): the index's highest
/// confirmed against the chain's last `claim.added`; a disagreement
/// rebuilds the index and retries once, then is `E2103`.
///
/// # Errors
/// `E2103`; `Error::Index`.
pub fn allocate(locked: &mut Locked<'_>) -> Result<ClaimRef> {
    let chain_last = chain_last_owner_ref(locked.core)?;
    for attempt in 0..2 {
        let highest = {
            let mut tx = locked.core.tx()?;
            let h = refs::highest_owner_ref(&mut tx)?;
            tx.rollback()?;
            h
        };
        match refs::allocate(highest, chain_last) {
            Ok(r) => return Ok(r),
            Err(m) if attempt == 0 => {
                index::rebuild(
                    &mut locked.core.index,
                    &locked.core.project.record,
                    index::MainLock::Held,
                )?;
                let _ = m;
            }
            Err(m) => {
                return Err(Error::code(
                    Code::E2103,
                    format!("{m} after a rebuild of the index"),
                ));
            }
        }
    }
    Err(Error::code(Code::E2103, "ref allocation did not settle"))
}

/// The keep plan of an add's cited versions, decided before the lock
/// ([`plan_cited_keeps`]): `Err(outcome)` carries the confirmation the
/// owner has not given.
///
/// # Errors
/// As [`plan_cited_keeps`].
pub fn plan_keeps(
    core: &mut Core,
    content: &Content,
    keep_confirmed: bool,
) -> Result<std::result::Result<Vec<PlannedKeep>, Outcome>> {
    Ok(
        match plan_cited_keeps(core, &content.cited, keep_confirmed)? {
            KeepPlan::Ready(planned) => Ok(planned),
            KeepPlan::NeedsConfirmation { versions, warn_mib } => {
                Err(Outcome::NeedsConfirmation { versions, warn_mib })
            }
        },
    )
}

/// The locked half of an add: allocate, check the expectation, run the
/// check, keep the planned cited versions, write `claim.added`,
/// `claim.checked`, the `file.kept` events, and `extra`, in that order in
/// one batch (the claim's two IDs are previewed as the batch's first
/// events), then rescan the report. Shared with `claim.supersede`. The
/// keep happens whatever the verdict; a keep whose own hash finds the
/// file changed refuses with `E3203` and nothing is written.
///
/// # Errors
/// `E6201` when `expected` is not the allocated ref; the check's codes;
/// `E3203` from the keep; the append's.
#[allow(
    clippy::too_many_arguments,
    reason = "the claim's parts before its ref is allocated, the keep plan, plus the supersede link"
)]
pub fn add_locked(
    locked: &mut Locked<'_>,
    cap: &OwnerCap,
    expected: Option<ClaimRef>,
    kind: Kind,
    report: tm_formats::id::ReportHandle,
    supersedes: Option<ClaimRef>,
    content: Content,
    keeps: Vec<PlannedKeep>,
    extra: impl FnOnce(ClaimRef) -> Result<Vec<KnownEvent>>,
) -> Result<Added> {
    // Every report must scan before anything is checked, kept or recorded
    // (full review row 27): the rescan after the commit reads them all.
    super::report_check::preflight(locked.core, None)?;
    let claim_ref = allocate(locked)?;
    if let Some(e) = expected
        && e != claim_ref
    {
        return Err(Error::code(
            Code::E6201,
            format!("--ref {e} is not the next owner ref, which is {claim_ref}"),
        ));
    }
    let claim = Claim {
        claim_ref,
        kind,
        report,
        supersedes,
        content,
    };
    let added = claim.added_event()?;
    let actor = owner(cap);
    let ids = locked.preview_ids(&actor, std::slice::from_ref(&added))?;
    let revision = ids[0].clone();
    let limit = locked.core.settings.rows_per_page();
    let checked = check(
        locked.core,
        claim_ref,
        &revision,
        kind,
        &claim.content,
        limit,
    )?;
    let kept_now = keep_planned(locked, keeps)?;
    let mut events = vec![added, checked.event.clone()];
    events.extend(kept_now.iter().map(|(_, _, ev)| ev.clone()));
    events.extend(extra(claim_ref)?);
    let committed = locked.commit(&actor, &events)?;
    let own = committed.own();
    let done = recorded(claim_ref, &own[0]);
    let kept = kept_now
        .iter()
        .enumerate()
        .map(|(i, (version, compressed_size, _))| KeptCited {
            version: *version,
            compressed_size: *compressed_size,
            event: own[2 + i].clone(),
        })
        .collect();
    let spans = rescan(locked.core)
        .map_err(|e| e.after_commit(&done))?
        .iter()
        .filter(|s| s.claim_ref == claim_ref)
        .count();
    let flags = flags_of_claim(locked.core, claim_ref).map_err(|e| e.after_commit(&done))?;
    Ok(Added {
        claim_ref,
        event: own[0].clone(),
        checked_event: own[1].clone(),
        check: checked,
        kept,
        flags,
        spans,
    })
}

/// `tm claim add`: the claim, its check, and the keep of each cited
/// version not yet kept (section 9's `claim.add` row).
///
/// # Errors
/// Section 9's `claim.add` codes (`E3202` and the keep's `E3203` among
/// them); `Error::Io` for a registered report that does not read, found before anything is recorded; the lock's and the append's. An error after the commit
/// names the claim recorded ([`crate::Error::after_commit`]).
pub fn add(core: &mut Core, cap: &OwnerCap, args: &Args) -> Result<Outcome> {
    let report = report_by_handle_or_path(core, &args.report)?;
    let content = build_content(core, args)?;
    validate(core, &content)?;
    let keeps = match plan_keeps(core, &content, args.keep_confirmed)? {
        Ok(k) => k,
        Err(outcome) => return Ok(outcome),
    };
    let mut locked = core.lock(cap)?;
    let added = add_locked(
        &mut locked,
        cap,
        args.expected_ref,
        args.kind,
        report.report,
        None,
        content,
        keeps,
        |_| Ok(Vec::new()),
    )?;
    locked
        .release()
        .map_err(|e| e.after_commit(&recorded(added.claim_ref, &added.event)))?;
    Ok(Outcome::Added(Box::new(added)))
}

/// What a claim add or supersede recorded, for [`crate::Error::after_commit`]
/// on an error that follows its commit.
#[must_use]
pub fn recorded(claim_ref: ClaimRef, event: &EventId) -> String {
    format!("{claim_ref} was recorded (event {event})")
}

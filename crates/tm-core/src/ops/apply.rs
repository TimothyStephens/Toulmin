//! `apply` (section 9; 11.15; 11.20; item 74): read an action file the
//! static view produced, refuse a file whose `chain_head` is not on this
//! chain (`E8104`) and an item whose target changed since the file's
//! `chain_head` (`E8101`), list one line per item for the CLI's
//! confirmation, and commit the actions' events with `source:
//! static-view`. Gate A applies `claim.review` items only: a
//! `draft.promote` or `run.approve` item is `E8102`; a file that is I-JSON
//! but not of 11.15's shape, or an item that is not a well-formed instance
//! of its `op`, is `E8103`.

use std::path::Path;

use tm_claims::reviews::{Review, ReviewOutcome};
use tm_formats::action_file::{self, ActionFile};
use tm_formats::envelope::SourceKind;
use tm_formats::events::KnownEvent;
use tm_formats::id::{ClaimRef, EventId};
use tm_index::Param;
use tm_owner_cap::OwnerCap;

use crate::ops::claim_check::report_fingerprint;
use std::fmt::Write as _;

use serde_json::Value;

use crate::ops::{Core, owner, reports};
use crate::read::claims::claim_row;
use crate::{Code, Error, Result};

/// One item of the plan: what `tm apply` prints and asks about.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// `claim.review`.
    pub op: String,
    /// The target: the ref.
    pub target: String,
    /// The revision the action was made against.
    pub revision: String,
    /// The override the item sets, if any (none in gate A).
    pub override_: Option<String>,
    /// The event to write.
    pub event: KnownEvent,
}

/// The plan `tm apply` confirms.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// `exported_at`.
    pub exported_at: String,
    /// `chain_head`.
    pub chain_head: String,
    /// The items, in file order.
    pub items: Vec<Item>,
}

impl Plan {
    /// True when an item sets an override (`--yes-override` required).
    #[must_use]
    pub fn needs_override(&self) -> bool {
        self.items.iter().any(|i| i.override_.is_some())
    }

    /// One line per item: its target, revision, outcome, the first line
    /// of its note, and any override. Control characters are escaped, so
    /// a crafted file cannot rewrite the listing on a terminal.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|i| {
                let body = i.event.body();
                let mut line = format!("{} {} @ {}", i.op, i.target, i.revision);
                if let Some(outcome) = body.get("outcome").and_then(Value::as_str) {
                    line.push_str(": ");
                    line.push_str(outcome);
                }
                if let Some(note) = body.get("note").and_then(Value::as_str) {
                    let first = note.lines().next().unwrap_or("");
                    let shown: String = first.chars().take(80).collect();
                    let more = if note.lines().nth(1).is_some() || first.chars().count() > 80 {
                        "…"
                    } else {
                        ""
                    };
                    let _ = write!(line, " (note: {shown}{more})");
                }
                if let Some(o) = &i.override_ {
                    let _ = write!(line, " (override: {o})");
                }
                printable(&line)
            })
            .collect()
    }
}

/// What one item needs from the index before its report file is hashed.
struct Pending {
    claim_ref: ClaimRef,
    revision: EventId,
    outcome: ReviewOutcome,
    note: Option<String>,
    state: tm_claims::State,
    report_path: Option<String>,
}

/// Check item `i` against the index (`E8102`, `E6201`, `E8101`) and read
/// what it needs; the shape was item 19a's (`E8103`).
fn pending_item(
    tx: &mut tm_index::IndexTx<'_>,
    i: usize,
    item: &action_file::Item,
    report_paths: &[crate::ops::ReportRow],
) -> Result<Pending> {
    let (claim_ref, revision, outcome, note) = match item {
        action_file::Item::HeldBack { op } => {
            return Err(Error::code(
                Code::E8102,
                format!("item {i} is {op}; gate A applies claim.review items only"),
            ));
        }
        action_file::Item::ClaimReview {
            claim_ref,
            revision,
            outcome,
            note,
        } => (*claim_ref, revision.clone(), outcome, note.clone()),
    };
    // Unreachable: `ActionFile::from_json` (tm-formats, item 19a) accepted
    // the item, and it admits only `REVIEW_OUTCOMES`, the three values
    // `ReviewOutcome::parse` accepts. Kept as an error, not a panic, inside
    // a locked command (re-audit n11).
    let outcome = ReviewOutcome::parse(outcome).ok_or_else(|| {
        Error::code(
            Code::E8103,
            format!("item {i}: {outcome:?} is not a review outcome"),
        )
    })?;
    let row = claim_row(tx, claim_ref)?
        .ok_or_else(|| Error::code(Code::E6201, format!("item {i}: no claim {claim_ref}")))?;
    if row.current_revision != revision.as_str() {
        return Err(Error::code(
            Code::E8101,
            format!(
                "item {i}: {claim_ref} was revised since the export ({} is current, the item names {revision})",
                row.current_revision
            ),
        ));
    }
    let report_path = report_paths
        .iter()
        .find(|r| Some(r.report) == row.report)
        .map(|r| r.path.clone());
    Ok(Pending {
        claim_ref,
        revision,
        outcome,
        note,
        state: row.state,
        report_path,
    })
}

/// Read and check an action file (11.15), without writing.
///
/// # Errors
/// `E1003` not I-JSON; `E1001` a float; `E8103` a file not of 11.15's
/// shape or an item that is not a well-formed instance of its `op` (item
/// 19a's codes, passed through); `E8104` `chain_head` not on this chain;
/// `E8101` the target changed since `chain_head`; `E8102` a
/// `draft.promote` or `run.approve` item; `E6201` unknown ref; `Error::Io`.
pub fn plan(core: &mut Core, file: &Path) -> Result<Plan> {
    // 1000 items of a few KiB each fit in a MiB; anything larger is not an
    // action file the view wrote.
    const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;
    let bytes = {
        use std::io::Read as _;
        let f = std::fs::File::open(file).map_err(|e| Error::io(file, e))?;
        let mut bytes = Vec::new();
        f.take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::io(file, e))?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(Error::code(
                Code::E8103,
                format!(
                    "{} is longer than {MAX_FILE_BYTES} bytes, the most an action file holds",
                    file.display()
                ),
            ));
        }
        bytes
    };
    let parsed = ActionFile::from_bytes(&bytes)?;
    let chain_head = parsed.chain_head.as_str().to_owned();
    let mut tx = core.index.begin()?;
    let on_chain = !tx
        .query_rows(
            "SELECT 1 FROM events WHERE id = ?",
            &[Param::from(chain_head.as_str())],
        )?
        .is_empty();
    if !on_chain {
        return Err(Error::code(
            Code::E8104,
            format!("chain_head {chain_head} is not on this chain; export the view again"),
        ));
    }
    let report_paths = reports(&mut tx)?;
    // What each item needs from the index, read first so the transaction
    // ends before the report files are hashed.
    let mut pending = Vec::new();
    for (i, item) in parsed.items.iter().enumerate() {
        pending.push(pending_item(&mut tx, i, item, &report_paths)?);
    }
    tx.rollback()?;
    let mut items = Vec::new();
    for p in pending {
        let fp = match &p.report_path {
            Some(path) => report_fingerprint(core, path)?,
            None => tm_fsfacts::hash::fingerprint_of(b""),
        };
        let event = Review {
            claim_ref: p.claim_ref,
            revision: p.revision.clone(),
            outcome: p.outcome,
            note: p.note,
            report_fingerprint: fp,
        }
        .event(Some(p.state))?;
        items.push(Item {
            op: "claim.review".to_owned(),
            target: p.claim_ref.to_string(),
            revision: p.revision.as_str().to_owned(),
            override_: None,
            event,
        });
    }
    Ok(Plan {
        exported_at: parsed.exported_at,
        chain_head,
        items,
    })
}

/// Commit a confirmed plan: one batch, `source: static-view`. Each item's
/// target is read again under the lock: the plan was made before the
/// owner's confirmation, and a command that revised a claim in between
/// makes its item `E8101`, as it would have been at planning.
///
/// # Errors
/// `E8101`, `E6201`, `E8103` for an item whose target is not a ref; the
/// lock's and the append's.
pub fn commit(core: &mut Core, cap: &OwnerCap, plan: &Plan) -> Result<Vec<EventId>> {
    // The label is restored on every exit: a refused apply must not leave
    // the Core writing later events as `static-view`.
    let previous = std::mem::replace(&mut core.source.source, SourceKind::StaticView);
    let result = commit_as_static_view(core, cap, plan);
    core.source.source = previous;
    result
}

fn commit_as_static_view(core: &mut Core, cap: &OwnerCap, plan: &Plan) -> Result<Vec<EventId>> {
    let events: Vec<KnownEvent> = plan.items.iter().map(|i| i.event.clone()).collect();
    let mut locked = core.lock(cap)?;
    for (i, item) in plan.items.iter().enumerate() {
        let Some(claim_ref) = ClaimRef::parse(&item.target) else {
            return Err(Error::code(
                Code::E8103,
                format!("item {i}: target {:?} is not a claim ref", item.target),
            ));
        };
        let row = crate::ops::claim_row_under_lock(&mut locked, claim_ref)?;
        if row.current_revision != item.revision {
            return Err(Error::code(
                Code::E8101,
                format!(
                    "item {i}: {claim_ref} was revised since the plan was made ({} is current, the item names {}); nothing was recorded: export the view again",
                    row.current_revision, item.revision
                ),
            ));
        }
    }
    let committed = locked.commit(&owner(cap), &events)?;
    locked.release()?;
    Ok(committed.own().to_vec())
}

/// `text` with every control character, and every character that
/// reorders or breaks a line (the bidi controls U+202A to U+202E and
/// U+2066 to U+2069, the separators U+2028 and U+2029), escaped in the
/// `\u{1b}` form, for a terminal: an untrusted string must not move the
/// cursor, clear lines, or show its characters in another order.
#[must_use]
pub fn printable(text: &str) -> String {
    let reorders = |c: char| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}');
    text.chars()
        .flat_map(|c| {
            if c.is_control() || reorders(c) {
                c.escape_default().collect::<Vec<char>>()
            } else {
                vec![c]
            }
        })
        .collect()
}

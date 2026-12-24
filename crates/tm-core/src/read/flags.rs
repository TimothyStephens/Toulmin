//! `flags.list` and the scan-derived flags (section 10; 5.6; item 66; item
//! 78): every open flag and label in one shape, from three sources. The
//! event-derived flags the Claims fold stores in `flags` (`assertion
//! fails`, `promoted, not reviewed`); the labels read from the rows their
//! events fold into (`retracted`, `superseded`, `evidence not kept`,
//! `removable`, `restored`); and the scan-derived ones computed here from
//! the stat cache, the scanned `spans` table, and the drift check (`text
//! drifted`, `evidence moved`, `expected-missing`, `possibly changed
//! (unconfirmed)`, `points at a retracted claim`, `points at a superseded
//! claim`).

use std::collections::BTreeMap;

use tm_claims::drift::Drift;
use tm_claims::flags::{Name, NameKind};
use tm_formats::events::Event;
use tm_formats::id::{ClaimRef, EventId, VersionHandle};
use tm_index::IndexTx;

use crate::ops::report_check::drifts;
use crate::ops::{
    Core, FileRow, VersionRow, files, latest_version, version_by_handle, versions_of,
};
use crate::read::Flag;
use crate::read::claims::{ClaimRow, claim_rows, revision_content};
use crate::{Result, index, stat_cache};

fn flag(
    name: Name,
    subject_kind: &str,
    subject: impl Into<String>,
    reason: impl Into<String>,
) -> Flag {
    Flag {
        name: name.as_str().to_owned(),
        label: name.kind() == NameKind::Label,
        subject_kind: subject_kind.to_owned(),
        subject: subject.into(),
        reason: reason.into(),
        next: name.next_command().to_owned(),
    }
}

/// The event-derived rows of `flags` (item 70).
fn stored(tx: &mut IndexTx<'_>) -> Result<Vec<Flag>> {
    let rows = tx.query_rows(
        "SELECT subject_kind, subject, name, reason FROM flags ORDER BY subject, name",
        &[],
    )?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let name = Name::parse(r.text(2)?)?;
            Some(flag(
                name,
                r.text(0)?,
                r.text(1)?.to_owned(),
                r.text(3)?.to_owned(),
            ))
        })
        .collect())
}

/// The reason text of a `claim.retracted` (its body's `reason`), read by
/// ID through the index.
fn retract_reason(core: &mut Core, claim_ref: ClaimRef) -> Result<Option<String>> {
    let mut tx = core.index.begin()?;
    let rows = tx.query_rows(
        "SELECT event_id FROM claim_events WHERE ref = ? AND type = 'claim.retracted' ORDER BY rowid DESC LIMIT 1",
        &[tm_index::Param::from(claim_ref.to_string())],
    )?;
    let Some(id) = rows.first().and_then(|r| r.text(0)).map(str::to_owned) else {
        tx.rollback()?;
        return Ok(None);
    };
    let e = index::read_event(&mut tx, &core.project.record, &id)?;
    tx.rollback()?;
    Ok(match &e.line.event {
        Event::Known(k) => k
            .get("reason")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        Event::Opaque(_) => None,
    })
}

/// Every open flag and label (section 10's `flags.list` with no filter).
///
/// # Errors
/// `Error::Index`; `Error::Record`.
pub fn compute(core: &mut Core) -> Result<Vec<Flag>> {
    let mut out = Vec::new();
    // 1. Event-derived flags from the Claims fold.
    {
        let mut tx = core.index.begin()?;
        out.extend(stored(&mut tx)?);
        tx.rollback()?;
    }
    // 2. Labels from rows.
    let claims = {
        let mut tx = core.index.begin()?;
        let c = claim_rows(&mut tx)?;
        tx.rollback()?;
        c
    };
    let retract_reasons = state_labels(core, &claims, &mut out)?;
    let mut tx = core.index.begin()?;
    let file_rows = files(&mut tx)?;
    index_labels(&mut tx, &claims, &file_rows, &mut out)?;
    // 3. Scan-derived: the stat cache against the pinned versions.
    stat_cache_flags(&mut tx, &file_rows, &mut out)?;
    evidence_moved(&mut tx, &claims, &mut out)?;
    tx.rollback()?;
    span_flags(core, &claims, &retract_reasons, &mut out)?;
    Ok(out)
}

/// `retracted` and `superseded` on the claims in those states; returns
/// each retracted claim's reason for the span flags.
fn state_labels(
    core: &mut Core,
    claims: &[ClaimRow],
    out: &mut Vec<Flag>,
) -> Result<BTreeMap<ClaimRef, String>> {
    let mut retract_reasons = BTreeMap::new();
    for row in claims {
        let subject = row.claim_ref.to_string();
        match row.state {
            tm_claims::State::Retracted => {
                let reason = retract_reason(core, row.claim_ref)?.unwrap_or_default();
                retract_reasons.insert(row.claim_ref, reason.clone());
                out.push(flag(
                    Name::Retracted,
                    "claim",
                    subject.clone(),
                    format!("Owner retracted it: {reason}"),
                ));
            }
            tm_claims::State::Superseded => {
                let by = row.superseded_by.map(|r| r.to_string()).unwrap_or_default();
                out.push(flag(
                    Name::Superseded,
                    "claim",
                    subject.clone(),
                    format!("A new claim points back at it: replacement {by}"),
                ));
            }
            tm_claims::State::Added | tm_claims::State::Reviewed => {}
        }
    }
    Ok(retract_reasons)
}

/// `evidence not kept` (a cited version kept fingerprint-only) and the
/// file labels `removable` and `restored`.
fn index_labels(
    tx: &mut IndexTx<'_>,
    claims: &[ClaimRow],
    file_rows: &[FileRow],
    out: &mut Vec<Flag>,
) -> Result<()> {
    for row in claims {
        let content = revision_content(tx, &row.current_revision)?;
        for v in &content.cited {
            if let Some(vr) = version_by_handle(tx, v)?
                && vr.fingerprint_only
            {
                out.push(flag(
                    Name::EvidenceNotKept,
                    "claim",
                    row.claim_ref.to_string(),
                    format!("Owner kept only the fingerprint of {v}"),
                ));
            }
        }
    }
    for f in file_rows {
        let subject = f.identity.file.to_string();
        if f.identity.removable {
            out.push(flag(
                Name::Removable,
                "file",
                subject.clone(),
                "Owner marked it",
            ));
        }
        if f.restored {
            out.push(flag(
                Name::Restored,
                "file",
                subject.clone(),
                "Owner restored a retired identity",
            ));
        }
    }
    Ok(())
}

/// `expected-missing` and `possibly changed (unconfirmed)` from the stat
/// cache against each file's latest version: a row with no snapshot (the
/// file missing at the last scan) for `expected-missing`, which a scan that
/// finds the file back clears by writing one (5.6; owner ruling R2,
/// 2026-12-20), and a row with a snapshot and no fingerprint for the other.
fn stat_cache_flags(
    tx: &mut IndexTx<'_>,
    file_rows: &[FileRow],
    out: &mut Vec<Flag>,
) -> Result<()> {
    for f in file_rows {
        let Some(latest) = latest_version(tx, f.identity.file)? else {
            continue;
        };
        let Some(entry) = stat_cache::get(tx, &f.identity.path)? else {
            continue;
        };
        let version = latest.handle.to_string();
        match (&entry.snapshot, &entry.fingerprint) {
            (None, _) => {
                if f.identity.removable && !latest.bytes_kept() {
                    out.push(flag(
                        Name::ExpectedMissing,
                        "version",
                        version.clone(),
                        "Marked removable and no longer on disk",
                    ));
                }
            }
            (Some(_), None) => out.push(flag(
                Name::PossiblyChangedUnconfirmed,
                "version",
                version.clone(),
                format!(
                    "Stat changed on {} (above hashing.inline_threshold) during a disk scan",
                    f.identity.path
                ),
            )),
            (Some(_), Some(_)) => {}
        }
    }
    Ok(())
}

/// A content label under which a version is the version it equals (5.6's
/// `evidence moved` row; section 8 rule 2): the bytes changed, the content
/// did not, or a rerun did not rewrite the output.
fn equals_previous(label: Option<&str>) -> bool {
    matches!(label, Some("metadata_only" | "carried_forward"))
}

/// What a pinned version stands for under 5.6's `evidence moved` row: its
/// own fingerprint and those of the versions labeled `metadata_only` or
/// `carried_forward` that follow the last version holding the pinned
/// fingerprint, up to the first that is not, which is the newer version
/// when one exists. A later version with the pinned fingerprint is the
/// pinned bytes restored, so the walk starts again from it (5.6's clearing
/// action "restoring the bytes"; owner decision, 2026-12-18).
fn stands_for(
    versions: &[VersionRow],
    pinned: &VersionHandle,
) -> (Vec<EventId>, Option<VersionHandle>) {
    let later: Vec<&VersionRow> = versions
        .iter()
        .filter(|r| r.handle.version >= pinned.version)
        .collect();
    let Some(pinned_fp) = later
        .iter()
        .find(|r| r.handle.version == pinned.version)
        .map(|r| r.fingerprint.clone())
    else {
        return (Vec::new(), None);
    };
    let restored = later
        .iter()
        .rposition(|r| r.fingerprint == pinned_fp)
        .unwrap_or(0);
    let mut fingerprints = vec![pinned_fp];
    let mut newer = None;
    for vr in &later[restored + 1..] {
        if equals_previous(vr.content_label.as_deref()) {
            fingerprints.push(vr.fingerprint.clone());
        } else {
            newer = Some(vr.handle);
            break;
        }
    }
    (fingerprints, newer)
}

/// `evidence moved`, on live claims: a cited version with a newer version,
/// or whose file on disk differs from the pinned fingerprint. A version
/// labeled `metadata_only` or `carried_forward` is the version it equals
/// (5.6): it is not a newer version, and disk holding its bytes is disk
/// holding the pinned version. A version recorded with the pinned
/// fingerprint after a newer one is the pinned bytes back, and clears the
/// first reason ([`stands_for`]).
fn evidence_moved(tx: &mut IndexTx<'_>, claims: &[ClaimRow], out: &mut Vec<Flag>) -> Result<()> {
    for row in claims {
        if row.state.is_final() {
            continue;
        }
        let content = revision_content(tx, &row.current_revision)?;
        for v in &content.cited {
            let Some(f) = super::super::ops::file_by_handle(tx, v.file)? else {
                continue;
            };
            if version_by_handle(tx, v)?.is_none() {
                continue;
            }
            let (fingerprints, newer) = stands_for(&versions_of(tx, v.file)?, v);
            if let Some(l) = newer {
                out.push(flag(
                    Name::EvidenceMoved,
                    "claim",
                    row.claim_ref.to_string(),
                    format!("newer version exists: {} is at {l}", v.file),
                ));
                continue;
            }
            if let Some(entry) = stat_cache::get(tx, &f.identity.path)?
                && let Some(fp) = &entry.fingerprint
                && entry.snapshot.is_some()
                && !fingerprints.contains(fp)
            {
                out.push(flag(
                    Name::EvidenceMoved,
                    "claim",
                    row.claim_ref.to_string(),
                    format!(
                        "disk differs: {} no longer matches {v} (now {fp})",
                        f.identity.path
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// `text drifted` and the two span labels, from the scanned spans.
fn span_flags(
    core: &mut Core,
    claims: &[ClaimRow],
    retract_reasons: &BTreeMap<ClaimRef, String>,
    out: &mut Vec<Flag>,
) -> Result<()> {
    for d in drifts(core, None)? {
        let Some(state) = d.state else {
            continue;
        };
        let span_subject = d.span.subject();
        match state {
            tm_claims::State::Retracted => {
                let reason = retract_reasons
                    .get(&d.span.claim_ref)
                    .cloned()
                    .unwrap_or_default();
                out.push(flag(
                    Name::PointsAtARetractedClaim,
                    "span",
                    span_subject,
                    format!("ref {} is retracted: {reason}", d.span.claim_ref),
                ));
            }
            tm_claims::State::Superseded => {
                let by = claims
                    .iter()
                    .find(|c| c.claim_ref == d.span.claim_ref)
                    .and_then(|c| c.superseded_by)
                    .map(|r| r.to_string())
                    .unwrap_or_default();
                out.push(flag(
                    Name::PointsAtASupersededClaim,
                    "span",
                    span_subject,
                    format!("ref {} is superseded; replacement {by}", d.span.claim_ref),
                ));
            }
            tm_claims::State::Added | tm_claims::State::Reviewed => {
                if d.drift == Some(Drift::Drifted) {
                    out.push(flag(
                        Name::TextDrifted,
                        "claim",
                        d.span.claim_ref.to_string(),
                        format!("the span at {span_subject} differs from the recorded sentence"),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// `flags.list` with its filters: `name`, a 5.6 name, and a subject. (The
/// returned `kind` is `label` or `flag`, 5.6's Kind column; section 10.)
///
/// # Errors
/// As [`compute`].
pub fn flags_list(core: &mut Core, name: Option<&str>, subject: Option<&str>) -> Result<Vec<Flag>> {
    Ok(compute(core)?
        .into_iter()
        .filter(|f| name.is_none_or(|n| f.name == n))
        .filter(|f| subject.is_none_or(|s| f.subject == s))
        .collect())
}

/// The flags and labels on one claim.
///
/// # Errors
/// As [`compute`].
pub fn flags_of_claim(core: &mut Core, claim_ref: ClaimRef) -> Result<Vec<Flag>> {
    let subject = claim_ref.to_string();
    Ok(compute(core)?
        .into_iter()
        .filter(|f| f.subject_kind == "claim" && f.subject == subject)
        .collect())
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unwrap_used,
        clippy::expect_used,
        reason = "a test harness: panics report setup failures"
    )]

    use std::path::Path;

    use serde_json::json;
    use tm_claims::claim::Kind;
    use tm_files::Registration;

    use super::*;
    use crate::ops::{claim_add, file_attrs, file_register, report_add, status, table_spec};
    use crate::testutil::Fixture;

    const ROWS: &str =
        "sample_id\tcondition\tbatch\nS1\tcontrol\t1\nS2\tcontrol\t2\nS3\ttreated\t1\n";
    /// The same table with its rows in another order.
    const RESORTED: &str =
        "sample_id\tcondition\tbatch\nS3\ttreated\t1\nS1\tcontrol\t1\nS2\tcontrol\t2\n";
    /// A cell changed.
    const EDITED: &str =
        "sample_id\tcondition\tbatch\nS3\ttreated\t1\nS1\tcontrol\t1\nS9\tcontrol\t2\n";

    fn evidence_moved_flags(fx: &mut Fixture) -> Vec<Flag> {
        flags_list(&mut fx.core, Some("evidence moved"), None).unwrap()
    }

    fn version_label(fx: &mut Fixture, n: u64) -> Option<String> {
        let mut tx = fx.core.tx().unwrap();
        let v = version_by_handle(&mut tx, &VersionHandle::parse(&format!("F1@v{n}")).unwrap())
            .unwrap()
            .unwrap();
        tx.rollback().unwrap();
        v.content_label
    }

    /// M2 of the P7 core review: `tm status` on a re-sorted registered
    /// table whose previous version is kept versions it `metadata_only`
    /// (the second equivalence is decided from the kept bytes: item 48 (d),
    /// owner ruling B of 2026-12-12) and raises no `evidence moved` on a
    /// citing claim; a content change does.
    #[test]
    fn a_metadata_only_version_is_the_version_it_equals() {
        let mut fx = Fixture::init();
        fx.write("samples.tsv", ROWS);
        fx.write("report.md", "[Three samples]{.claim ref=C1}.\n");
        file_register::register(
            &mut fx.core,
            &fx.cap,
            &file_register::Args {
                path: Path::new("samples.tsv"),
                registration: Registration {
                    title: "Samples".into(),
                    description: "Sample sheet".into(),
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
                {"name": "sample_id", "type": "str", "missing": []},
                {"name": "condition", "type": "str", "missing": []},
                {"name": "batch", "type": "int", "missing": []}
            ],
            "key": ["condition", "batch"]
        });
        table_spec::set(&mut fx.core, &fx.cap, "F1", &draft).unwrap();
        report_add::add(&mut fx.core, &fx.cap, Path::new("report.md")).unwrap();
        claim_add::add(
            &mut fx.core,
            &fx.cap,
            &claim_add::Args {
                report: "T1".into(),
                expected_ref: None,
                sentence: "Three samples".into(),
                cited: vec!["F1@v1".into()],
                steps_file: None,
                assert_file: None,
                kind: Kind::Qualitative,
                qualifiers: None,
                keep_confirmed: false,
            },
        )
        .unwrap();
        assert_eq!(evidence_moved_flags(&mut fx), Vec::<Flag>::new());

        // The second equivalence is decided only from F1@v1's pinned bytes,
        // which the re-sort takes off disk; the add kept them (7.1: an
        // owner claim's add is its first promotion), so an owner keep now
        // is refused as already kept.
        let e = file_attrs::keep(&mut fx.core, &fx.cap, "F1@v1", false, false).unwrap_err();
        assert_eq!(
            crate::testutil::code_of(&e),
            Some(crate::Code::E3201),
            "looked for F1@v1 already kept by C1's add; got {e}"
        );

        // Re-sorted: the same table by key (item 45's second equivalence).
        fx.write("samples.tsv", RESORTED);
        let st = status::status(&mut fx.core, &fx.cap, false, false).unwrap();
        assert_eq!(st.scan.new_versions.len(), 1, "{:?}", st.scan);
        assert_eq!(
            version_label(&mut fx, 2).as_deref(),
            Some("metadata_only"),
            "looked for F1@v2 labeled metadata_only, the same table by key decided from F1@v1's kept bytes; found {:?}",
            version_label(&mut fx, 2)
        );
        assert!(
            evidence_moved_flags(&mut fx).is_empty(),
            "a metadata_only version is the version it equals: {:?}",
            evidence_moved_flags(&mut fx)
        );

        // A cell changed: content_changed, and the claim pinned to v1 moved.
        fx.write("samples.tsv", EDITED);
        let st = status::status(&mut fx.core, &fx.cap, false, false).unwrap();
        assert_eq!(st.scan.new_versions.len(), 1, "{:?}", st.scan);
        assert_eq!(
            version_label(&mut fx, 3).as_deref(),
            Some("content_changed")
        );
        let moved = evidence_moved_flags(&mut fx);
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert!(
            moved[0].reason.starts_with("newer version exists"),
            "{}",
            moved[0].reason
        );
    }

    #[test]
    fn stands_for_walks_past_equal_labels() {
        let row = |n: u64, label: Option<&str>| VersionRow {
            handle: VersionHandle::parse(&format!("F1@v{n}")).unwrap(),
            fingerprint: EventId::parse(&format!("sha256:{n:064x}")).unwrap(),
            origin_kind: "registered".into(),
            origin_run: None,
            content_label: label.map(str::to_owned),
            size: 0,
            kept_object: None,
            fingerprint_only: false,
            decompressed_fingerprint: None,
            event_id: "e".into(),
        };
        let versions = vec![
            row(1, None),
            row(2, Some("metadata_only")),
            row(3, Some("content_changed")),
            row(4, Some("carried_forward")),
        ];
        let v = |n| VersionHandle::parse(&format!("F1@v{n}")).unwrap();
        let (fps, newer) = stands_for(&versions, &v(1));
        assert_eq!(fps.len(), 2);
        assert_eq!(newer, Some(v(3)));
        let (fps, newer) = stands_for(&versions, &v(2));
        assert_eq!(fps.len(), 1);
        assert_eq!(newer, Some(v(3)));
        let (fps, newer) = stands_for(&versions, &v(3));
        assert_eq!(fps.len(), 2);
        assert_eq!(newer, None);
    }

    /// The owner's decision of 2026-12-18 (5.6's "restoring the bytes"):
    /// for a claim pinned to F1@v1, a later version with F1@v1's
    /// fingerprint is its bytes back, and a `metadata_only` successor of
    /// that version stands for F1@v1 as before, so no newer version exists
    /// and neither version's fingerprint on disk is a difference; the next
    /// version that is not `metadata_only` is newer again.
    #[test]
    fn a_metadata_only_successor_of_the_restored_bytes_raises_no_newer_version() {
        let fp = |n: u64| EventId::parse(&format!("sha256:{n:064x}")).unwrap();
        let row = |n: u64, bytes: u64, label: Option<&str>| VersionRow {
            handle: VersionHandle::parse(&format!("F1@v{n}")).unwrap(),
            fingerprint: fp(bytes),
            origin_kind: "registered".into(),
            origin_run: None,
            content_label: label.map(str::to_owned),
            size: 0,
            kept_object: None,
            fingerprint_only: false,
            decompressed_fingerprint: None,
            event_id: "e".into(),
        };
        let v = |n| VersionHandle::parse(&format!("F1@v{n}")).unwrap();
        // v2 an edit; v3 the bytes of v1 put back; v4 a re-sort of v3.
        let mut versions = vec![
            row(1, 1, None),
            row(2, 2, Some("content_changed")),
            row(3, 1, Some("content_changed")),
            row(4, 4, Some("metadata_only")),
        ];
        let (fps, newer) = stands_for(&versions[..2], &v(1));
        assert_eq!(newer, Some(v(2)), "before the restore: {fps:?}");
        let (fps, newer) = stands_for(&versions, &v(1));
        assert_eq!(
            newer, None,
            "the restored bytes and their metadata_only successor: {fps:?}"
        );
        assert_eq!(fps, vec![fp(1), fp(4)]);
        // A second edit after the re-sort: a newer version again.
        versions.push(row(5, 5, Some("content_changed")));
        let (_, newer) = stands_for(&versions, &v(1));
        assert_eq!(newer, Some(v(5)));
        // The edit's own version gains nothing from v1's bytes coming back.
        let (_, newer) = stands_for(&versions, &v(2));
        assert_eq!(newer, Some(v(3)));
    }
}

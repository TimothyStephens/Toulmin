//! Integrity checks (item 38; G13; 3.1): torn tail, fork, corruption, and
//! object verification, reported as a list of findings, one variant per
//! item 41 tampering case plus `head_field_mismatch`. Within a batch the
//! checks run line count, line IDs, payload hash, then links, and the first
//! failure is the finding.

use std::fmt;

use sha2::{Digest, Sha256};
use tm_formats::id::EventId;

use crate::head::Head;
use crate::scan::{Position, StoredEvent, parse_stored};
use crate::segment::{self, FrameError, LoadError, id_from_digest, payload_hash, split_lines};
use crate::{Error, Record, Result};

/// What verification found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FindingKind {
    /// A kept object's bytes do not hash to its address.
    KeptByteChanged,
    /// A batch has fewer lines than its header's `n`, or is short of `len`.
    SegmentLineRemoved,
    /// A line's bytes do not match its `id`, or framing bytes are not a header.
    SegmentByteChanged,
    /// A batch's payload does not hash to its header's `h`.
    BatchHashMismatch,
    /// Bytes beyond `HEAD.offset` in the open segment, or a plain segment
    /// after a packed-only `HEAD.segment` (a sealing whose batch never
    /// reached its `HEAD` rename, 3.1).
    TornTailBeyondHead,
    /// A `prev`, `seq`, `batch`, or `epoch` that does not follow its predecessor.
    ForkPrevMismatch,
    /// `HEAD.offset` beyond the segment's end or inside a batch, or a packed
    /// open segment longer than `HEAD.offset` (3.1).
    HeadOffsetMismatch,
    /// A packed segment that does not decode.
    PackedSegmentCorrupt,
    /// `HEAD.seq`, `last_id`, `batch`, or `segment` disagrees with the events.
    HeadFieldMismatch,
}

impl FindingKind {
    /// Every kind, in item 41's order.
    pub const ALL: [FindingKind; 9] = [
        FindingKind::KeptByteChanged,
        FindingKind::SegmentLineRemoved,
        FindingKind::SegmentByteChanged,
        FindingKind::BatchHashMismatch,
        FindingKind::TornTailBeyondHead,
        FindingKind::ForkPrevMismatch,
        FindingKind::HeadOffsetMismatch,
        FindingKind::PackedSegmentCorrupt,
        FindingKind::HeadFieldMismatch,
    ];

    /// The item 41 name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            FindingKind::KeptByteChanged => "kept_byte_changed",
            FindingKind::SegmentLineRemoved => "segment_line_removed",
            FindingKind::SegmentByteChanged => "segment_byte_changed",
            FindingKind::BatchHashMismatch => "batch_hash_mismatch",
            FindingKind::TornTailBeyondHead => "torn_tail_beyond_head",
            FindingKind::ForkPrevMismatch => "fork_prev_mismatch",
            FindingKind::HeadOffsetMismatch => "head_offset_mismatch",
            FindingKind::PackedSegmentCorrupt => "packed_segment_corrupt",
            FindingKind::HeadFieldMismatch => "head_field_mismatch",
        }
    }

    /// The catalog code `tm audit` reports it under: `E2101` for a torn
    /// tail, `E2102` for a fork, `E2103` for corruption.
    #[must_use]
    pub fn code(self) -> tm_formats::Code {
        match self {
            FindingKind::TornTailBeyondHead => tm_formats::Code::E2101,
            FindingKind::ForkPrevMismatch | FindingKind::HeadFieldMismatch => {
                tm_formats::Code::E2102
            }
            _ => tm_formats::Code::E2103,
        }
    }
}

impl fmt::Display for FindingKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One finding with where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// What.
    pub kind: FindingKind,
    /// The segment, for chain findings.
    pub segment: Option<u64>,
    /// The offset within the segment, for chain findings.
    pub offset: Option<u64>,
    /// The object's fingerprint, for `kept_byte_changed`.
    pub object: Option<EventId>,
    /// Detail for the report.
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)?;
        if let Some(s) = self.segment {
            write!(f, " segment {s}")?;
        }
        if let Some(o) = self.offset {
            write!(f, " offset {o}")?;
        }
        if let Some(o) = &self.object {
            write!(f, " object {o}")?;
        }
        write!(f, ": {}", self.message)
    }
}

fn at(kind: FindingKind, segment: u64, offset: u64, message: impl Into<String>) -> Finding {
    Finding {
        kind,
        segment: Some(segment),
        offset: Some(offset),
        object: None,
        message: message.into(),
    }
}

/// The chain state carried from batch to batch.
struct Link {
    /// The previous event's ID, when the chain is intact up to here.
    prev_id: Option<EventId>,
    seq: u64,
    batch: u64,
    epoch: u64,
}

impl Record {
    /// Verify the chain, `HEAD`, and every kept object. An empty list is a
    /// clean record.
    ///
    /// # Errors
    /// `Error::Io`; `E2103` when `HEAD` or `record.json` cannot be read at
    /// all.
    pub fn verify(&self) -> Result<Vec<Finding>> {
        let main = self.main_dir();
        let head = self.head()?;
        let mut findings = Vec::new();
        let mut link = Link {
            prev_id: Some(self.genesis()),
            seq: 0,
            batch: 0,
            epoch: 0,
        };
        let mut open_clean = true;
        // The walk goes one past the last segment present at most: a HEAD
        // claiming a segment far beyond them is one finding, not billions
        // of "segment is missing" findings.
        let present = segment::highest_present(&main)?;
        let reach = head.segment.min(present.saturating_add(1));
        for n in 1..=reach {
            let before = findings.len();
            self.verify_segment(n, &head, &mut link, &mut findings)?;
            if n == head.segment {
                open_clean = findings.len() == before;
            }
        }
        if reach < head.segment {
            findings.push(Finding {
                kind: FindingKind::HeadFieldMismatch,
                segment: Some(head.segment),
                offset: None,
                object: None,
                message: format!(
                    "HEAD.segment {} but the last segment present is {present}",
                    head.segment
                ),
            });
        }
        self.head_findings(&head, &link, present, open_clean, &mut findings)?;
        self.verify_objects(&mut findings)?;
        Ok(findings)
    }

    /// Load segment `n` for verification; `None` (after a finding) when it
    /// is missing or does not decode.
    fn load_for_verify(
        &self,
        n: u64,
        head: &Head,
        link: &mut Link,
        findings: &mut Vec<Finding>,
    ) -> Result<Option<segment::Loaded>> {
        match segment::load(&self.main_dir(), n) {
            Ok(Some(l)) => Ok(Some(l)),
            Ok(None) => {
                if !(n == head.segment && head.offset == 0) {
                    findings.push(at(
                        FindingKind::SegmentLineRemoved,
                        n,
                        0,
                        format!("segment {n} is missing"),
                    ));
                    link.prev_id = None;
                }
                Ok(None)
            }
            Err(LoadError::PackedCorrupt(_, why)) => {
                findings.push(at(FindingKind::PackedSegmentCorrupt, n, 0, why));
                link.prev_id = None;
                Ok(None)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// The findings about `HEAD` itself and the segments around it, once
    /// the walk is done: a segment beyond `HEAD.segment`, and HEAD's
    /// `last_id`, `seq`, `batch` and `epoch` against the last event read
    /// (only when the chain linked up to it).
    fn head_findings(
        &self,
        head: &Head,
        link: &Link,
        present: u64,
        open_clean: bool,
        findings: &mut Vec<Finding>,
    ) -> Result<()> {
        let main = self.main_dir();
        let next = segment::forms(&main, head.segment.saturating_add(1));
        if next == (true, false)
            && segment::forms(&main, head.segment) == (false, true)
            && open_clean
        {
            // 3.1: the uncommitted segment a crash after a completed sealing
            // leaves behind; the next lock removes it.
            let len = segment::plain_len(&main, head.segment.saturating_add(1))?;
            findings.push(at(
                FindingKind::TornTailBeyondHead,
                head.segment.saturating_add(1),
                0,
                format!(
                    "{len} bytes in segment {} after the sealed HEAD.segment {}",
                    head.segment.saturating_add(1),
                    head.segment
                ),
            ));
        } else if next != (false, false) {
            findings.push(Finding {
                kind: FindingKind::HeadFieldMismatch,
                segment: Some(head.segment.saturating_add(1)),
                offset: None,
                object: None,
                message: format!(
                    "segment {} exists beyond HEAD.segment {}",
                    head.segment.saturating_add(1),
                    head.segment
                ),
            });
        }
        if present > head.segment.saturating_add(1) {
            // The writer refuses to roll into a segment that exists, so a
            // stray one is reported before the chain reaches it.
            findings.push(Finding {
                kind: FindingKind::HeadFieldMismatch,
                segment: Some(present),
                offset: None,
                object: None,
                message: format!(
                    "segment {present} exists beyond HEAD.segment {}",
                    head.segment
                ),
            });
        }
        if let Some(prev) = &link.prev_id {
            if *prev != head.last_id {
                findings.push(Finding {
                    kind: FindingKind::HeadFieldMismatch,
                    segment: None,
                    offset: None,
                    object: None,
                    message: format!("HEAD.last_id {} is not the last event {prev}", head.last_id),
                });
            }
            if link.seq != head.seq {
                findings.push(Finding {
                    kind: FindingKind::HeadFieldMismatch,
                    segment: None,
                    offset: None,
                    object: None,
                    message: format!(
                        "HEAD.seq {} but the last event has seq {}",
                        head.seq, link.seq
                    ),
                });
            }
            if link.batch != head.batch {
                findings.push(Finding {
                    kind: FindingKind::HeadFieldMismatch,
                    segment: None,
                    offset: None,
                    object: None,
                    message: format!(
                        "HEAD.batch {} but the last batch is {}",
                        head.batch, link.batch
                    ),
                });
            }
            // 3.1: the next taker's epoch is HEAD.epoch + 1, so a HEAD
            // whose epoch fell below the last batch's would let a new
            // epoch repeat one already on the chain.
            if head.epoch < link.epoch {
                findings.push(Finding {
                    kind: FindingKind::HeadFieldMismatch,
                    segment: None,
                    offset: None,
                    object: None,
                    message: format!(
                        "HEAD.epoch {} is below the last batch's epoch {}",
                        head.epoch, link.epoch
                    ),
                });
            }
        }
        Ok(())
    }

    fn verify_segment(
        &self,
        n: u64,
        head: &Head,
        link: &mut Link,
        findings: &mut Vec<Finding>,
    ) -> Result<()> {
        let Some(loaded) = self.load_for_verify(n, head, link, findings)? else {
            return Ok(());
        };
        let len = loaded.bytes.len() as u64;
        let mut end = len;
        if n == head.segment {
            if head.offset > len {
                findings.push(at(
                    FindingKind::HeadOffsetMismatch,
                    n,
                    head.offset,
                    format!(
                        "HEAD.offset {} is beyond the segment's {len} bytes",
                        head.offset
                    ),
                ));
            } else {
                end = head.offset;
            }
        }
        let mut broke = false;
        let mut head_inside = false;
        for frame in segment::frames(&loaded.bytes, 0, end) {
            // HEAD.offset cut into a batch that is whole in the file: that is
            // a wrong HEAD.offset (3.1), not a removed line or changed byte.
            if let Err(FrameError::BadHeader { offset } | FrameError::Short { offset, .. }) = &frame
                && n == head.segment
                && end < len
                && let Some(batch_end) = batch_past(&loaded.bytes, *offset, end)
            {
                let msg =
                    format!("HEAD.offset {end} is inside the batch from {offset} to {batch_end}");
                findings.push(at(FindingKind::HeadOffsetMismatch, n, end, msg));
                head_inside = true;
                broke = true;
                break;
            }
            match frame {
                Err(FrameError::BadHeader { offset }) => {
                    findings.push(at(
                        FindingKind::SegmentByteChanged,
                        n,
                        offset,
                        "not a batch header line",
                    ));
                    broke = true;
                    break;
                }
                Err(FrameError::Short {
                    offset,
                    header,
                    have,
                }) => {
                    findings.push(at(
                        FindingKind::SegmentLineRemoved,
                        n,
                        offset,
                        format!(
                            "batch {} declares {} payload bytes, {have} present",
                            header.b, header.len
                        ),
                    ));
                    broke = true;
                    break;
                }
                Ok(frame) => verify_batch(n, &frame, link, findings),
            }
        }
        if broke {
            link.prev_id = None;
        }
        if n == head.segment && len > head.offset && !head_inside {
            if loaded.form == segment::Form::Packed {
                // 3.1: the writer never seals past HEAD.offset, and nothing
                // truncates a packed segment; the lock refuses it the same way.
                findings.push(at(
                    FindingKind::HeadOffsetMismatch,
                    n,
                    head.offset,
                    format!(
                        "packed segment holds {len} bytes but HEAD.offset is {}",
                        head.offset
                    ),
                ));
            } else {
                findings.push(at(
                    FindingKind::TornTailBeyondHead,
                    n,
                    head.offset,
                    format!("{} bytes beyond HEAD.offset", len - head.offset),
                ));
            }
        }
        Ok(())
    }

    /// Each kept object decoded and hashed as a stream, so an object of
    /// any size costs one buffer: an object that does not decode, whose
    /// bytes hash to another fingerprint, or that cannot be opened or read
    /// is `kept_byte_changed`.
    fn verify_objects(&self, findings: &mut Vec<Finding>) -> Result<()> {
        for fp in self.objects()? {
            let path = self.object_path(&fp);
            let finding = |msg: String| Finding {
                kind: FindingKind::KeptByteChanged,
                segment: None,
                offset: None,
                object: Some(fp.clone()),
                message: msg,
            };
            // An object that cannot be opened or read (a directory, a
            // permission, a bad block) is this object's finding, not the
            // end of the audit.
            let file = match std::fs::File::open(&path) {
                Ok(f) => f,
                Err(e) => {
                    findings.push(finding(format!("cannot be read: {e}")));
                    continue;
                }
            };
            let mut source = Recorded {
                inner: file,
                error: None,
            };
            match hash_decoded(&mut source) {
                Ok(computed) if computed == fp => {}
                Ok(computed) => findings.push(finding(format!("bytes hash to {computed}"))),
                Err(e) => match source.error.take() {
                    Some(read) => findings.push(finding(format!("cannot be read: {read}"))),
                    None => findings.push(finding(format!("does not decode: {e}"))),
                },
            }
        }
        Ok(())
    }
}

/// A reader that keeps the first error its inner reader returned, so a
/// failure reading the object's file can be told apart from a zstd frame
/// that does not decode, which the decoder reports through the same
/// `io::Error` type.
struct Recorded<R> {
    inner: R,
    error: Option<std::io::Error>,
}

impl<R: std::io::Read> std::io::Read for Recorded<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf).inspect_err(|e| {
            if self.error.is_none() && e.kind() != std::io::ErrorKind::Interrupted {
                self.error = Some(std::io::Error::new(e.kind(), e.to_string()));
            }
        })
    }
}

/// The fingerprint of the bytes a zstd stream decodes to, read in 1 MiB
/// pieces.
pub(crate) fn hash_decoded(compressed: &mut dyn std::io::Read) -> std::io::Result<EventId> {
    use std::io::Read as _;
    let mut decoder = zstd::stream::read::Decoder::new(compressed)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match decoder.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(id_from_digest(&hasher.finalize()))
}

/// Where the batch starting at `offset` ends, when it is whole in `bytes`
/// and ends past `end`.
fn batch_past(bytes: &[u8], offset: u64, end: u64) -> Option<u64> {
    match segment::frames(bytes, offset, bytes.len() as u64).next() {
        Some(Ok(f)) if f.end > end => Some(f.end),
        _ => None,
    }
}

/// An error's text without its code: the finding carries `E2103` itself,
/// so the audit's line reads `E2103: segment_byte_changed: segment 1
/// offset 41634: E1002: ...` and not with the code twice.
fn plain_message(e: &Error) -> String {
    match e {
        Error::Format(f) => f.message.clone(),
        Error::Io { .. } => e.to_string(),
    }
}

fn verify_batch(n: u64, frame: &segment::Frame<'_>, link: &mut Link, findings: &mut Vec<Finding>) {
    let header = &frame.header;
    // 1. Line count against `n`.
    let Some(lines) = split_lines(frame.payload) else {
        findings.push(at(
            FindingKind::SegmentByteChanged,
            n,
            frame.payload_offset,
            "payload does not end with a newline",
        ));
        link.prev_id = None;
        return;
    };
    if lines.len() as u64 != header.n {
        findings.push(at(
            FindingKind::SegmentLineRemoved,
            n,
            frame.header_offset,
            format!(
                "batch {} declares {} events, {} lines present",
                header.b,
                header.n,
                lines.len()
            ),
        ));
        link.prev_id = None;
        return;
    }
    // 2. Each line's ID against its bytes.
    let mut events: Vec<StoredEvent> = Vec::with_capacity(lines.len());
    let mut offset = frame.payload_offset;
    for l in lines {
        match parse_stored(Position { segment: n, offset }, l) {
            Ok(e) => events.push(e),
            Err(e) => {
                findings.push(at(
                    FindingKind::SegmentByteChanged,
                    n,
                    offset,
                    plain_message(&e),
                ));
                link.prev_id = None;
                return;
            }
        }
        offset += l.len() as u64 + 1;
    }
    // 3. The payload against `h`. The first failure is the batch's finding,
    // as for 1 and 2: its links are not checked as well.
    if payload_hash(frame.payload) != header.h {
        findings.push(at(
            FindingKind::BatchHashMismatch,
            n,
            frame.header_offset,
            format!("batch {} payload does not hash to its header's h", header.b),
        ));
        link.prev_id = None;
        return;
    }
    // 4. Links.
    if let Some((o, msg)) = check_links(frame, &events, link) {
        findings.push(at(FindingKind::ForkPrevMismatch, n, o, msg));
        link.prev_id = None;
    }
    link.batch = header.b;
    link.epoch = header.epoch;
}

/// The header against the previous header, each event against its
/// predecessor and its header; advances `link` past every event that
/// links. Returns the first failure's offset and reason.
fn check_links(
    frame: &segment::Frame<'_>,
    events: &[StoredEvent],
    link: &mut Link,
) -> Option<(u64, String)> {
    let header = &frame.header;
    if link.prev_id.is_some() {
        if header.b != link.batch + 1 {
            return Some((
                frame.header_offset,
                format!("batch {} follows batch {}", header.b, link.batch),
            ));
        }
        if header.epoch < link.epoch {
            return Some((
                frame.header_offset,
                format!("epoch {} after epoch {}", header.epoch, link.epoch),
            ));
        }
    }
    for e in events {
        let o = e.position.offset;
        if e.batch != header.b || e.epoch != header.epoch {
            return Some((
                o,
                format!(
                    "event carries batch {} epoch {} under header b {} epoch {}",
                    e.batch, e.epoch, header.b, header.epoch
                ),
            ));
        }
        if let Some(prev) = &link.prev_id {
            if e.prev().as_ref() != Some(prev) {
                return Some((
                    o,
                    format!(
                        "prev {} is not the previous event {prev}",
                        e.prev().map(|p| p.to_string()).unwrap_or_default()
                    ),
                ));
            }
            if e.seq != link.seq + 1 {
                return Some((o, format!("seq {} follows seq {}", e.seq, link.seq)));
            }
        }
        link.prev_id = Some(e.id().clone());
        link.seq = e.seq;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::append::Batch;
    use crate::lock::LockOptions;
    use crate::{Code, Record};
    use serde_json::json;
    use std::time::Duration;
    use tm_formats::envelope::{Actor, ActorKind, Source, SourceKind};
    use tm_formats::events::{EventType, KnownEvent};

    const AT: &str = "2026-11-11T12:00:00Z";

    fn actor() -> Actor {
        Actor {
            kind: ActorKind::Owner,
            id: "tim".into(),
        }
    }

    fn src() -> Source {
        Source {
            source: SourceKind::Cli,
            tty: true,
            harness_env: false,
            confirmed_by: None,
        }
    }

    fn event(i: u64) -> KnownEvent {
        KnownEvent::new(
            EventType::SettingsChanged,
            &json!({"key": "view.rows_per_page", "value": {"t": "int", "v": i.to_string()}, "previous": null}),
        )
        .unwrap()
    }

    fn opts() -> LockOptions {
        LockOptions {
            heartbeat: Duration::from_millis(200),
            takeover: Duration::from_secs(5),
            wait: Some(Duration::from_secs(5)),
            poll: Duration::from_millis(20),
            host: Some("test".into()),
        }
    }

    /// A HEAD whose `segment` is far beyond the segments present: the
    /// audit reports it once and returns, instead of walking to it.
    #[test]
    fn a_head_segment_beyond_the_files_is_one_finding() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", AT).unwrap();
        let main = r.main_dir();
        let mut head = r.head().unwrap();
        // The largest integer canonical JSON carries (11.1).
        head.segment = (1 << 53) - 1;
        head.write(&main).unwrap();
        let started = std::time::Instant::now();
        let findings = r.verify().unwrap();
        assert!(started.elapsed() < Duration::from_secs(5));
        let mismatches: Vec<&str> = findings
            .iter()
            .filter(|f| f.kind == FindingKind::HeadFieldMismatch)
            .map(|f| f.message.as_str())
            .collect();
        assert!(
            mismatches
                .iter()
                .any(|m| m.starts_with("HEAD.segment 9007199254740991 but")),
            "{findings:?}"
        );
        assert!(findings.len() < 10, "{findings:?}");
    }

    /// The object check reads each kept object as a stream: an intact
    /// object gives no finding, one replaced by the compression of other
    /// bytes gives `kept_byte_changed` naming the bytes' hash, and one that
    /// is not a zstd frame gives `kept_byte_changed` "does not decode".
    #[test]
    fn kept_objects_are_checked_as_streams() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", AT).unwrap();
        let bytes: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        let fp = id_from_digest(&Sha256::digest(&bytes));
        r.keep(&mut &bytes[..], &fp).unwrap();
        let kept = |findings: &[Finding]| -> Vec<String> {
            findings
                .iter()
                .filter(|f| f.kind == FindingKind::KeptByteChanged)
                .map(|f| f.message.clone())
                .collect()
        };
        assert_eq!(kept(&r.verify().unwrap()), Vec::<String>::new());
        let path = r.object_path(&fp);
        std::fs::write(&path, zstd::encode_all(&b"other bytes"[..], 3).unwrap()).unwrap();
        let other = id_from_digest(&Sha256::digest(b"other bytes"));
        assert_eq!(
            kept(&r.verify().unwrap()),
            vec![format!("bytes hash to {other}")]
        );
        std::fs::write(&path, b"not a zstd frame").unwrap();
        let messages = kept(&r.verify().unwrap());
        assert!(
            messages.len() == 1 && messages[0].starts_with("does not decode: "),
            "looked for one does-not-decode finding; got {messages:?}"
        );
    }

    /// 3.1: a packed open segment longer than `HEAD.offset` is tamper-only
    /// and is `head_offset_mismatch` for audit and for the lock alike.
    #[test]
    fn packed_open_segment_longer_than_head_offset_is_head_offset_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", AT)
            .unwrap()
            .with_segment_limit(2000);
        let lock = r.lock(&opts(), |_, _| {}).unwrap();
        let mut head = lock.head_at_lock().clone();
        let mut after_first: Option<Head> = None;
        loop {
            let b = Batch::build(
                &head,
                lock.epoch(),
                AT,
                &actor(),
                Some(&src()),
                &[event(head.seq + 1)],
            )
            .unwrap();
            let h = r.append_locked(&lock, &b).unwrap();
            if after_first.is_none() {
                after_first = Some(h.clone());
            }
            if h.segment == 2 {
                break;
            }
            head = h;
        }
        lock.release().unwrap();
        let main = r.main_dir();
        assert_eq!(segment::forms(&main, 1), (false, true));
        let first = after_first.unwrap();
        let packed_len = segment::open_len(&main, 1).unwrap();
        assert!(
            packed_len > first.offset,
            "segment 1 holds more than one batch"
        );
        // Tamper: HEAD back to the end of batch 1 inside the packed segment,
        // the plain segment 2 removed.
        std::fs::remove_file(segment::plain_path(&main, 2)).unwrap();
        let now = Head::read(&main).unwrap();
        Head {
            epoch: now.epoch,
            ..first
        }
        .write(&main)
        .unwrap();
        let findings = r.verify().unwrap();
        assert_eq!(
            findings.iter().map(|f| f.kind).collect::<Vec<_>>(),
            vec![FindingKind::HeadOffsetMismatch],
            "{findings:?}"
        );
        assert_eq!(findings[0].segment, Some(1));
        let Err(err) = r.lock(&opts(), |_, _| {}) else {
            panic!("the lock must refuse a packed segment longer than HEAD.offset");
        };
        assert_eq!(err.catalog_code(), Some(Code::E2103));
        assert!(err.to_string().contains("head_offset_mismatch"), "{err}");
    }

    /// A record with two batches of one event each in its plain open
    /// segment 1; returns the record and the second batch's frame start.
    fn two_batches(dir: &std::path::Path) -> (Record, u64) {
        let r = Record::create(dir, "p", "o", AT).unwrap();
        let lock = r.lock(&opts(), |_, _| {}).unwrap();
        let mut head = lock.head_at_lock().clone();
        let mut starts = Vec::new();
        for _ in 0..2 {
            starts.push(head.offset);
            let b = Batch::build(
                &head,
                lock.epoch(),
                AT,
                &actor(),
                Some(&src()),
                &[event(head.seq + 1)],
            )
            .unwrap();
            head = r.append_locked(&lock, &b).unwrap();
        }
        lock.release().unwrap();
        assert_eq!(head.segment, 1);
        (r, starts[1])
    }

    /// 3.1: `HEAD.offset` inside a batch that is whole in the file is
    /// `head_offset_mismatch`, and the only finding: not the cut batch's
    /// `segment_line_removed`, nor a torn tail.
    #[test]
    fn head_offset_inside_a_batch_is_head_offset_mismatch() {
        let dir = tempfile::tempdir().unwrap();
        let (r, second) = two_batches(dir.path());
        let main = r.main_dir();
        let mut head = Head::read(&main).unwrap();
        let end = head.offset;
        head.offset = second + 5;
        head.write(&main).unwrap();
        let findings = r.verify().unwrap();
        assert_eq!(
            findings.iter().map(|f| f.kind).collect::<Vec<_>>(),
            vec![FindingKind::HeadOffsetMismatch],
            "{findings:?}"
        );
        assert!(
            findings[0]
                .message
                .contains(&format!("inside the batch from {second} to {end}")),
            "{findings:?}"
        );
    }

    /// A batch whose payload hash and links both fail gives one finding,
    /// its first: `batch_hash_mismatch`.
    #[test]
    fn a_batch_gives_one_finding() {
        let dir = tempfile::tempdir().unwrap();
        let (r, second) = two_batches(dir.path());
        let path = segment::plain_path(&r.main_dir(), 1);
        let mut bytes = std::fs::read(&path).unwrap();
        let start = usize::try_from(second).unwrap();
        let nl = start + bytes[start..].iter().position(|b| *b == b'\n').unwrap();
        let mut header = segment::BatchHeader::parse(&bytes[start..nl]).unwrap();
        // Batch 3 after batch 1 breaks the links; a changed `h` the hash.
        // Both keep the header line's length.
        header.b = 3;
        let flipped = header.h.as_str().replace("sha256:", "");
        let first = if flipped.starts_with('0') { "1" } else { "0" };
        header.h = EventId::parse(&format!("sha256:{first}{}", &flipped[1..])).unwrap();
        let line = header.line();
        assert_eq!(line.len(), nl + 1 - start);
        bytes.splice(start..=nl, line.into_bytes());
        std::fs::write(&path, bytes).unwrap();
        let findings = r.verify().unwrap();
        assert_eq!(
            findings.iter().map(|f| f.kind).collect::<Vec<_>>(),
            vec![FindingKind::BatchHashMismatch],
            "{findings:?}"
        );
    }

    /// `HEAD.epoch` below the last batch's epoch is `head_field_mismatch`:
    /// the next taker's epoch (`HEAD.epoch + 1`) could repeat one on the chain.
    #[test]
    fn a_head_epoch_below_the_last_batch_is_a_finding() {
        let dir = tempfile::tempdir().unwrap();
        let (r, _) = two_batches(dir.path());
        let main = r.main_dir();
        let head = r.head().unwrap();
        assert!(head.epoch >= 1);
        Head { epoch: 0, ..head }.write(&main).unwrap();
        let findings = r.verify().unwrap();
        assert!(
            findings
                .iter()
                .any(|f| f.kind == FindingKind::HeadFieldMismatch
                    && f.message.starts_with("HEAD.epoch 0 is below")),
            "{findings:?}"
        );
    }

    /// A segment file beyond `HEAD.segment + 1` is one `head_field_mismatch`
    /// (the writer would refuse to roll into it).
    #[test]
    fn a_stray_segment_beyond_head_plus_one_is_a_finding() {
        let dir = tempfile::tempdir().unwrap();
        let (r, _) = two_batches(dir.path());
        let main = r.main_dir();
        std::fs::write(segment::plain_path(&main, 3), b"").unwrap();
        let findings = r.verify().unwrap();
        let stray: Vec<&Finding> = findings
            .iter()
            .filter(|f| f.message == "segment 3 exists beyond HEAD.segment 1")
            .collect();
        assert_eq!(stray.len(), 1, "{findings:?}");
        assert_eq!(stray[0].kind, FindingKind::HeadFieldMismatch);
    }

    /// A kept object that cannot be read (a directory at its path) is that
    /// object's finding, not the end of the audit.
    #[test]
    fn an_unreadable_kept_object_is_a_finding_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", AT).unwrap();
        let bytes = b"kept bytes".to_vec();
        let fp = id_from_digest(&Sha256::digest(&bytes));
        r.keep(&mut &bytes[..], &fp).unwrap();
        let path = r.object_path(&fp);
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let findings = r.verify().unwrap();
        let kept: Vec<&Finding> = findings
            .iter()
            .filter(|f| f.kind == FindingKind::KeptByteChanged)
            .collect();
        assert_eq!(kept.len(), 1, "{findings:?}");
        assert!(
            kept[0].message.starts_with("cannot be read"),
            "{}",
            kept[0].message
        );
        assert_eq!(kept[0].object.as_ref(), Some(&fp));
    }
}

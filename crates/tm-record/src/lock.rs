//! The main-chain lock (item 35; 3.1; 11.21; D15): `O_EXCL` creation,
//! in-place heartbeat rewrites through the descriptor created with
//! `O_EXCL`, the epoch written to `HEAD` before anything else, takeover
//! after a stale heartbeat measured on the monotonic clock (the stale file
//! renamed aside, so one waiter breaks it), and the torn tail found and
//! truncated at acquisition.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::head::Head;
use crate::scan::{Position, StoredEvent, parse_stored};
use crate::segment::{self, forms, open_len, plain_path};
use crate::{Code, Error, Record, Result, fsync_dir, now_at, refresh_dir};

/// How to take the lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockOptions {
    /// `lock.heartbeat_seconds` (default 5 s).
    pub heartbeat: Duration,
    /// `lock.takeover_seconds` (default 300 s, OQ2): a heartbeat unchanged
    /// for this long allows a takeover.
    pub takeover: Duration,
    /// How long to wait for a live holder before giving up with `E2201`,
    /// measured from the first read of the holder (as the takeover timeout
    /// is, 3.1); `None` waits as long as the holder is alive and takes over
    /// when it goes stale (an automatic takeover, 3.1).
    pub wait: Option<Duration>,
    /// How often to re-read the lock while waiting.
    pub poll: Duration,
    /// The host name to record; `None` uses `uname`'s node name.
    pub host: Option<String>,
}

impl Default for LockOptions {
    fn default() -> Self {
        LockOptions {
            heartbeat: Duration::from_secs(5),
            takeover: Duration::from_secs(300),
            wait: None,
            poll: Duration::from_secs(1),
            host: None,
        }
    }
}

/// The lock file's content: `{"host","pid","started","heartbeat","epoch"}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockHolder {
    /// Host name.
    pub host: String,
    /// Process ID.
    pub pid: u64,
    /// When the lock was taken, `at` form.
    pub started: String,
    /// The last heartbeat, `at` form.
    pub heartbeat: String,
    /// The holder's epoch.
    pub epoch: u64,
}

impl LockHolder {
    /// The JSON object.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "host": self.host,
            "pid": self.pid,
            "started": self.started,
            "heartbeat": self.heartbeat,
            "epoch": self.epoch,
        })
    }

    /// Parse; `None` for anything that is not a lock file.
    #[must_use]
    pub fn from_json(v: &Value) -> Option<LockHolder> {
        let m = v.as_object()?;
        if m.len() != 5 {
            return None;
        }
        let s = |k: &str| m.get(k)?.as_str().map(str::to_owned);
        Some(LockHolder {
            host: s("host")?,
            pid: m.get("pid")?.as_u64()?,
            started: s("started")?,
            heartbeat: s("heartbeat")?,
            epoch: m.get("epoch")?.as_u64()?,
        })
    }

    /// The `previous` object of `lock.taken_over` (11.16).
    #[must_use]
    pub fn previous_body(&self) -> Value {
        json!({
            "host": self.host,
            "pid": self.pid,
            "epoch": self.epoch,
            "heartbeat": self.heartbeat,
        })
    }

    fn malformed() -> LockHolder {
        LockHolder {
            host: String::new(),
            pid: 0,
            started: String::new(),
            heartbeat: String::new(),
            epoch: 0,
        }
    }
}

/// Read `main/lock` after a directory refresh: `None` when absent; a lock
/// file that does not parse (being written, or damaged) reads as a holder
/// with epoch 0, which no real holder has.
///
/// # Errors
/// `Error::Io` for anything but a missing file.
pub(crate) fn read_lock_file(main: &Path) -> Result<Option<LockHolder>> {
    Ok(read_lock_raw(main)?.map(|raw| parse_holder(&raw)))
}

fn parse_holder(raw: &[u8]) -> LockHolder {
    tm_formats::canonical::parse_bytes(raw)
        .ok()
        .and_then(|v| LockHolder::from_json(&v))
        .unwrap_or_else(LockHolder::malformed)
}

/// The most bytes a lock file is read for: a holder record is under 200.
const LOCK_READ_CAP: u64 = 64 * 1024;

fn read_lock_raw(main: &Path) -> Result<Option<Vec<u8>>> {
    refresh_dir(main);
    read_regular(&main.join("lock"))
}

/// Read the small file at `path` without following a link at its name
/// (`O_NOFOLLOW`) or blocking on a FIFO put there (`O_NONBLOCK`), at most
/// `LOCK_READ_CAP` bytes: `Ok(None)` when there is no file; a link or a
/// file that is not regular is an `InvalidData` error naming it.
fn read_regular(path: &Path) -> Result<Option<Vec<u8>>> {
    use std::io::Read as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
    let flags = i32::try_from(flags.bits())
        .map_err(|_| Error::io(path, std::io::Error::other("open flags")))?;
    let invalid = |what: &str| {
        Error::io(
            path,
            std::io::Error::new(std::io::ErrorKind::InvalidData, what.to_owned()),
        )
    };
    match OpenOptions::new().read(true).custom_flags(flags).open(path) {
        Ok(file) => {
            let md = file.metadata().map_err(|e| Error::io(path, e))?;
            if !md.file_type().is_file() {
                return Err(invalid("is not a regular file"));
            }
            let mut raw = Vec::new();
            file.take(LOCK_READ_CAP)
                .read_to_end(&mut raw)
                .map_err(|e| Error::io(path, e))?;
            Ok(Some(raw))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        // O_NOFOLLOW met a link (dangling or not).
        Err(e) if e.raw_os_error() == Some(rustix::io::Errno::LOOP.raw_os_error()) => {
            Err(invalid("is a symbolic link"))
        }
        Err(e) => Err(Error::io(path, e)),
    }
}

/// A torn tail found and truncated at lock time (3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TornTail {
    /// The open segment.
    pub segment: u64,
    /// The offset the tail was cut at (`HEAD.offset`).
    pub offset: u64,
    /// Bytes dropped.
    pub bytes: u64,
}

impl TornTail {
    /// The `chain.torn_tail_truncated` body (11.16).
    #[must_use]
    pub fn body(&self) -> Value {
        json!({"segment": self.segment, "offset": self.offset, "bytes": self.bytes})
    }
}

/// The lock, held until dropped. Dropping stops the heartbeat and removes
/// the lock file when it is still this holder's inode.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
    file: Arc<File>,
    epoch: u64,
    holder: LockHolder,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    torn_tail: Option<TornTail>,
    taken_over: Option<LockHolder>,
    head: Head,
}

impl Lock {
    /// This holder's epoch.
    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// `main/lock` still names this holder's file (3.1: the inode created
    /// with `O_EXCL` is the lock).
    ///
    /// # Errors
    /// `E2102` when another file is at the path, or none; `Error::Io`.
    pub fn still_held(&self) -> Result<()> {
        if still_named(&self.path, &self.file).map_err(|e| Error::io(&self.path, e))? {
            Ok(())
        } else {
            Err(Error::code(
                Code::E2102,
                "the lock file is no longer this writer's: it was moved aside or replaced",
            ))
        }
    }

    /// This holder's lock file content as first written.
    #[must_use]
    pub fn holder(&self) -> &LockHolder {
        &self.holder
    }

    /// `HEAD` as rewritten at lock time (the epoch incremented, the rest as
    /// found).
    #[must_use]
    pub fn head_at_lock(&self) -> &Head {
        &self.head
    }

    /// The torn tail truncated at acquisition, for the
    /// `chain.torn_tail_truncated` event item 75 puts first in the batch.
    #[must_use]
    pub fn torn_tail(&self) -> Option<TornTail> {
        self.torn_tail
    }

    /// The stale holder displaced by a takeover, for the `lock.taken_over`
    /// event.
    #[must_use]
    pub fn taken_over(&self) -> Option<&LockHolder> {
        self.taken_over.as_ref()
    }

    /// The `lock.taken_over` body (11.16), when this acquisition was one.
    #[must_use]
    pub fn taken_over_body(&self) -> Option<Value> {
        self.taken_over
            .as_ref()
            .map(|p| json!({"previous": p.previous_body(), "epoch": self.epoch}))
    }

    /// Rewrite the heartbeat now (the thread does this every
    /// `heartbeat`; a long step may call it too).
    ///
    /// # Errors
    /// `Error::Io`.
    pub fn refresh_heartbeat(&self) -> Result<()> {
        let mut holder = self.holder.clone();
        holder.heartbeat = now_at();
        write_in_place(&self.file, &holder).map_err(|e| Error::io(&self.path, e))
    }

    /// Stop the heartbeat thread without releasing: what a paused or
    /// stopped process looks like to other writers (item 42's simulated
    /// takeover). The lock file stays until `release` or `Drop`.
    pub fn suspend_heartbeat(&mut self) {
        self.stop_thread();
    }

    /// Release the lock now (what `Drop` does), reporting errors.
    ///
    /// # Errors
    /// `Error::Io` when the lock file cannot be removed.
    pub fn release(mut self) -> Result<()> {
        self.stop_thread();
        self.remove_if_ours().map_err(|e| Error::io(&self.path, e))
    }

    fn stop_thread(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    fn remove_if_ours(&self) -> std::io::Result<()> {
        remove_if_same_inode(&self.path, &self.file)
    }
}

/// Remove `path` only while it is still the inode `file` was created as:
/// another holder's file at the same path is left alone.
fn remove_if_same_inode(path: &Path, file: &File) -> std::io::Result<()> {
    let ours = file.metadata()?.ino();
    match std::fs::metadata(path) {
        Ok(md) if md.ino() == ours => std::fs::remove_file(path),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// The side name a stale lock is renamed to while it is broken (3.1).
pub(crate) const STALE_LOCK: &str = "lock.stale";

impl Drop for Lock {
    fn drop(&mut self) {
        self.stop_thread();
        let _ = self.remove_if_ours();
    }
}

fn write_in_place(file: &File, holder: &LockHolder) -> std::io::Result<()> {
    let mut text = tm_formats::canonical::canonical(&holder.to_json())
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    text.push('\n');
    file.write_all_at(text.as_bytes(), 0)?;
    file.set_len(text.len() as u64)?;
    file.sync_data()
}

/// 3.1: a `HEAD.offset` that is not a batch boundary is corruption and
/// nothing truncates it. `E2103 head_offset_mismatch` unless the plain
/// segment's frames end exactly at `head.offset`.
fn boundary_or_refuse(seg: &Path, head: &Head) -> Result<()> {
    if matches!(frames_to(seg, head.offset)?, Walk::At(_)) {
        Ok(())
    } else {
        Err(Error::code(
            Code::E2103,
            format!(
                "HEAD.offset {} of segment {} is not at a batch boundary: head_offset_mismatch",
                head.offset, head.segment
            ),
        ))
    }
}

/// Where the frames of a plain segment, walked from its start, stand at
/// `HEAD.offset`.
enum Walk {
    /// Not exactly at it: a header that does not parse, a payload cut
    /// short, or an offset inside a batch.
    Off,
    /// Exactly at it; the last frame's header and the offset of its
    /// payload, `None` at offset 0.
    At(Option<(segment::BatchHeader, u64)>),
}

/// Walk the frames of the plain segment at `seg` up to `offset`: each
/// header line is read and its payload skipped, so the cost is one small
/// read per batch whatever the segment's size.
fn frames_to(seg: &Path, offset: u64) -> Result<Walk> {
    use std::io::{BufRead, Seek, SeekFrom};
    let file = File::open(seg).map_err(|e| Error::io(seg, e))?;
    let mut r = std::io::BufReader::new(file);
    let mut pos = 0u64;
    let mut line = Vec::new();
    let mut last = None;
    while pos < offset {
        line.clear();
        let n = r
            .read_until(b'\n', &mut line)
            .map_err(|e| Error::io(seg, e))?;
        if n == 0 || line.last() != Some(&b'\n') {
            return Ok(Walk::Off);
        }
        let Some(header) = segment::BatchHeader::parse(&line[..n - 1]) else {
            return Ok(Walk::Off);
        };
        let payload_offset = pos.saturating_add(n as u64);
        pos = payload_offset.saturating_add(header.len);
        if pos > offset {
            return Ok(Walk::Off);
        }
        last = Some((header, payload_offset));
        r.seek(SeekFrom::Start(pos))
            .map_err(|e| Error::io(seg, e))?;
    }
    Ok(if pos == offset {
        Walk::At(last)
    } else {
        Walk::Off
    })
}

/// The last whole frame of `bytes` up to `end`, when every frame up to
/// there is whole: its header, its payload's offset, and the payload.
fn last_frame_in(bytes: &[u8], end: u64) -> Option<(segment::BatchHeader, u64, Vec<u8>)> {
    let mut last = None;
    for frame in segment::frames(bytes, 0, end) {
        let frame = frame.ok()?;
        last = Some((frame.header, frame.payload_offset, frame.payload.to_vec()));
    }
    last
}

/// The last committed batch as the bytes before `HEAD` hold it: its header
/// and its last event. The open segment's frames up to `HEAD.offset`, or,
/// at offset 0, the previous segment's last frame. `None` when the bytes
/// do not walk as whole frames up to there (left to [`truncate_torn_tail`]'s
/// refusals), when the segment is absent, or before the first batch.
fn last_committed(main: &Path, head: &Head) -> Result<Option<(segment::BatchHeader, StoredEvent)>> {
    let (n, header, payload_offset, payload) = if head.offset > 0 {
        let (plain, _) = forms(main, head.segment);
        let frame = if plain {
            let seg = plain_path(main, head.segment);
            match frames_to(&seg, head.offset)? {
                Walk::Off | Walk::At(None) => None,
                Walk::At(Some((header, payload_offset))) => {
                    let file = File::open(&seg).map_err(|e| Error::io(&seg, e))?;
                    let len = usize::try_from(header.len).map_err(|_| {
                        Error::code(Code::E2103, "a batch header's len does not fit in memory")
                    })?;
                    let mut payload = vec![0u8; len];
                    file.read_exact_at(&mut payload, payload_offset)
                        .map_err(|e| Error::io(&seg, e))?;
                    Some((header, payload_offset, payload))
                }
            }
        } else {
            match segment::load(main, head.segment)? {
                Some(loaded) => last_frame_in(&loaded.bytes, head.offset),
                None => None,
            }
        };
        let Some((header, payload_offset, payload)) = frame else {
            return Ok(None);
        };
        (head.segment, header, payload_offset, payload)
    } else if head.segment > 1 {
        let previous = head.segment - 1;
        let Some(loaded) = segment::load(main, previous)? else {
            return Ok(None);
        };
        let Some((header, payload_offset, payload)) =
            last_frame_in(&loaded.bytes, loaded.bytes.len() as u64)
        else {
            return Ok(None);
        };
        (previous, header, payload_offset, payload)
    } else {
        return Ok(None);
    };
    // The payload is in hand for the last event, so its hash costs one
    // pass: a byte changed inside the last batch is refused here, in the
    // verifier's words; earlier batches are the audit's (3.1).
    if segment::payload_hash(&payload) != header.h {
        return Err(Error::code(
            Code::E2103,
            format!(
                "batch {} payload does not hash to its header's h: a byte changed inside the last committed batch; run `tm audit`",
                header.b
            ),
        ));
    }
    let Some(lines) = segment::split_lines(&payload) else {
        return Ok(None);
    };
    let Some(last) = lines.last() else {
        return Ok(None);
    };
    let offset = payload_offset + (payload.len() - last.len() - 1) as u64;
    let position = Position { segment: n, offset };
    Ok(parse_stored(position, last).ok().map(|e| (header, e)))
}

/// Where `head` contradicts the last committed batch, in the verifier's
/// words for `head_field_mismatch`.
fn head_contradiction(
    head: &Head,
    header: &segment::BatchHeader,
    last: &StoredEvent,
) -> Option<String> {
    if *last.id() != head.last_id {
        return Some(format!(
            "HEAD.last_id {} is not the last event {}",
            head.last_id,
            last.id()
        ));
    }
    if last.seq != head.seq {
        return Some(format!(
            "HEAD.seq {} but the last event has seq {}",
            head.seq, last.seq
        ));
    }
    if header.b != head.batch {
        return Some(format!(
            "HEAD.batch {} but the last batch is {}",
            head.batch, header.b
        ));
    }
    if head.epoch < header.epoch {
        return Some(format!(
            "HEAD.epoch {} is below the last batch's epoch {}",
            head.epoch, header.epoch
        ));
    }
    None
}

/// Remove every `HEAD.tmp*` left in `main`: the lock is held, so none is
/// a live writer's (a deposed writer's rename fails safe without its file).
fn remove_head_temps(main: &Path) -> Result<()> {
    let entries = std::fs::read_dir(main).map_err(|e| Error::io(main, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(main, e))?;
        if entry.file_name().to_string_lossy().starts_with("HEAD.tmp") {
            let p = entry.path();
            match std::fs::remove_file(&p) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(&p, e)),
            }
        }
    }
    Ok(())
}

/// Whether `path` still names the inode `file` was created as.
fn still_named(path: &Path, file: &File) -> std::io::Result<bool> {
    let ours = file.metadata()?.ino();
    match std::fs::metadata(path) {
        Ok(md) => Ok(md.ino() == ours),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// The torn tail at lock time (3.1): the open segment's length is that of
/// whichever form exists; bytes beyond `HEAD.offset` in a plain segment are
/// truncated, and a plain segment after a packed-only `HEAD.segment` (a
/// sealing whose batch never reached its `HEAD` rename) is removed.
///
/// # Errors
/// `E2103` when `HEAD.offset` is beyond the open segment's end, is not at a
/// batch boundary of a plain one, or a packed open segment is longer than
/// `HEAD.offset`; `Error::Io`.
fn truncate_torn_tail(main: &Path, head: &Head) -> Result<Option<TornTail>> {
    let (plain, packed) = forms(main, head.segment);
    let len = open_len(main, head.segment)?;
    let mut torn_tail = match len.cmp(&head.offset) {
        std::cmp::Ordering::Greater if !plain => {
            return Err(Error::code(
                Code::E2103,
                format!(
                    "packed segment {} holds {len} bytes but HEAD.offset is {}: head_offset_mismatch",
                    head.segment, head.offset
                ),
            ));
        }
        std::cmp::Ordering::Greater => {
            let seg = plain_path(main, head.segment);
            boundary_or_refuse(&seg, head)?;
            let f = OpenOptions::new()
                .write(true)
                .open(&seg)
                .map_err(|e| Error::io(&seg, e))?;
            f.set_len(head.offset).map_err(|e| Error::io(&seg, e))?;
            f.sync_all().map_err(|e| Error::io(&seg, e))?;
            fsync_dir(main)?;
            Some(TornTail {
                segment: head.segment,
                offset: head.offset,
                bytes: len - head.offset,
            })
        }
        std::cmp::Ordering::Less => {
            return Err(Error::code(
                Code::E2103,
                format!(
                    "HEAD.offset {} is beyond the end of segment {} ({len} bytes): head_offset_mismatch",
                    head.offset, head.segment
                ),
            ));
        }
        std::cmp::Ordering::Equal => {
            if plain {
                boundary_or_refuse(&plain_path(main, head.segment), head)?;
            }
            None
        }
    };
    // A sealing that completed before its batch's HEAD rename (3.1): the
    // plain segment after a packed-only HEAD.segment is uncommitted.
    if packed && !plain {
        let orphan = plain_path(main, head.segment.saturating_add(1));
        match std::fs::metadata(&orphan) {
            Ok(md) => {
                std::fs::remove_file(&orphan).map_err(|e| Error::io(&orphan, e))?;
                fsync_dir(main)?;
                torn_tail = Some(TornTail {
                    segment: head.segment.saturating_add(1),
                    offset: 0,
                    bytes: md.len(),
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(&orphan, e)),
        }
    }
    Ok(torn_tail)
}

fn host_name(opts: &LockOptions) -> String {
    opts.host.clone().unwrap_or_else(|| {
        rustix::system::uname()
            .nodename()
            .to_string_lossy()
            .into_owned()
    })
}

impl Record {
    /// Take the lock (3.1), waiting for a live holder and taking over a
    /// stale one. `on_wait` is called on each poll with the holder and the
    /// time until a takeover is allowed. On acquisition the epoch is
    /// incremented and written to `HEAD` before anything else, then a torn
    /// tail beyond `HEAD.offset` is truncated.
    ///
    /// # Errors
    /// `E2201` when `opts.wait` passes with the heartbeat still changing;
    /// `E2103` when the open segment (in whichever form exists) is shorter
    /// than `HEAD.offset`, a plain one does not frame exactly up to it, a
    /// packed one is longer, or `HEAD.segment` is past the segments present
    /// plus one; `E2102` when the lock file was replaced while this lock
    /// was being taken; `E2008` on a read-only record; `Error::Io`.
    pub fn lock(
        &self,
        opts: &LockOptions,
        mut on_wait: impl FnMut(&LockHolder, Duration),
    ) -> Result<Lock> {
        self.writable()?;
        let main = self.main_dir();
        let path = main.join("lock");
        // The wait budget runs from the first read of a holder, as the
        // takeover timeout does: on a slow mount the call's own first read
        // must not eat into it.
        let mut start: Option<Instant> = None;
        let mut observed: Option<(Vec<u8>, Instant)> = None;
        let mut taken_over: Option<LockHolder> = None;
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return self.finish_lock(file, path, opts, taken_over),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(Error::io(&path, e)),
            }
            let Some(raw) = read_lock_raw(&main)? else {
                continue;
            };
            // A lock exists: if this waiter broke a stale one a moment ago,
            // another waiter created this file first, so that break is not
            // this acquisition's takeover.
            taken_over = None;
            let holder = parse_holder(&raw);
            // One clock reading per poll: a holder unchanged since the first
            // read reaches the takeover before it exhausts a wait of one
            // takeover period plus one poll (`break_lock`).
            let now = Instant::now();
            let start = *start.get_or_insert(now);
            let since = match &observed {
                Some((prev, since)) if *prev == raw => *since,
                _ => {
                    observed = Some((raw.clone(), now));
                    now
                }
            };
            let unchanged_for = now.duration_since(since);
            if unchanged_for >= opts.takeover {
                // Stale. Break it only if it is still exactly what we observed,
                // by renaming it aside: exactly one waiter wins the rename.
                if read_lock_raw(&main)?.as_deref() == Some(raw.as_slice()) {
                    let stale = main.join(STALE_LOCK);
                    // A lock that names no holder beside a stale file that
                    // does (a taker that died between its rename and its
                    // holder write) is removed, not renamed over the
                    // displaced holder's record, which `finish_lock` reads.
                    let recorded_stale = holder.epoch == 0
                        && read_regular(&stale)
                            .ok()
                            .flatten()
                            .is_some_and(|raw| parse_holder(&raw).epoch != 0);
                    let broken = if recorded_stale {
                        std::fs::remove_file(&path)
                    } else {
                        std::fs::rename(&path, &stale)
                    };
                    match broken {
                        // 3.1: a holder is displaced only when the file
                        // parses as one; an empty or torn file (a writer
                        // killed between creating and writing it) names no
                        // holder, so no `lock.taken_over` is recorded.
                        Ok(()) => taken_over = (holder.epoch != 0).then_some(holder),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(e) => return Err(Error::io(&path, e)),
                    }
                    observed = None;
                    continue;
                }
                observed = None;
                continue;
            }
            on_wait(&holder, opts.takeover.saturating_sub(unchanged_for));
            if let Some(wait) = opts.wait
                && now.duration_since(start) >= wait
            {
                return Err(Error::code(
                    Code::E2201,
                    format!(
                        "lock held by {} (pid {}), heartbeat still changing; takeover allowed after {} s without one",
                        holder.host,
                        holder.pid,
                        opts.takeover.as_secs()
                    ),
                ));
            }
            std::thread::sleep(opts.poll);
        }
    }

    /// `tm lock break` (section 9): wait one takeover period and take the
    /// lock if the heartbeat did not change, else `E2201`.
    ///
    /// # Errors
    /// As [`Record::lock`].
    pub fn break_lock(
        &self,
        opts: &LockOptions,
        on_wait: impl FnMut(&LockHolder, Duration),
    ) -> Result<Lock> {
        let forced = LockOptions {
            wait: Some(opts.takeover + opts.poll),
            ..opts.clone()
        };
        self.lock(&forced, on_wait)
    }

    /// The current lock holder, if any (`tm lock status`).
    ///
    /// # Errors
    /// `Error::Io`.
    pub fn lock_status(&self) -> Result<Option<LockHolder>> {
        read_lock_file(&self.main_dir())
    }

    /// 3.1: a HEAD whose fields contradict the last batch before it is
    /// corruption (the verifier's `head_field_mismatch`), refused at lock
    /// time too, since a batch built on it would carry the contradiction
    /// into the chain as a fork (see docs/decisions.md, "2026-12-26 a HEAD
    /// contradicting the last batch is refused at lock time").
    fn refuse_head_contradiction(&self, main: &Path, found: &Head) -> Result<()> {
        let contradiction = if found.segment == 1 && found.offset == 0 {
            (found.seq != 0 || found.batch != 0 || found.last_id != self.genesis()).then(|| {
                format!(
                    "HEAD.seq {}, batch {}, last_id {} but no batch is committed",
                    found.seq, found.batch, found.last_id
                )
            })
        } else {
            match last_committed(main, found)? {
                Some((header, last)) => head_contradiction(found, &header, &last),
                None => None,
            }
        };
        match contradiction {
            Some(what) => Err(Error::code(
                Code::E2103,
                format!("{what}: head_field_mismatch"),
            )),
            None => Ok(()),
        }
    }

    fn finish_lock(
        &self,
        file: File,
        path: PathBuf,
        opts: &LockOptions,
        mut taken_over: Option<LockHolder>,
    ) -> Result<Lock> {
        let main = self.main_dir();
        let file = Arc::new(file);
        let cleanup = |e: Error| {
            let _ = remove_if_same_inode(&path, &file);
            e
        };
        let found = Head::read(&main).map_err(cleanup)?;
        // A HEAD.segment past the segments present (the verifier's
        // `head_field_mismatch`) is refused before anything is written:
        // the append would otherwise walk to it under the lock.
        let present = segment::highest_present(&main).map_err(cleanup)?;
        if found.segment > present.saturating_add(1) {
            return Err(cleanup(Error::code(
                Code::E2103,
                format!(
                    "HEAD.segment {} but the last segment present is {present}: head_field_mismatch",
                    found.segment
                ),
            )));
        }
        self.refuse_head_contradiction(&main, &found)
            .map_err(cleanup)?;
        // The stale file a takeover renamed aside, if any, holds the
        // displaced holder, whichever waiter won the rename (3.1): read it
        // before it goes.
        let stale = main.join(STALE_LOCK);
        let displaced = match read_regular(&stale) {
            Ok(Some(raw)) => Some(parse_holder(&raw)).filter(|h| h.epoch != 0),
            Ok(None) => None,
            Err(e) => return Err(cleanup(e)),
        };
        if taken_over.is_none() {
            taken_over.clone_from(&displaced);
        }
        // Above HEAD's epoch and above the displaced holder's: a holder
        // taken over before it committed never raised HEAD's, and a
        // batch it still writes must not share this epoch.
        let epoch = found
            .epoch
            .max(taken_over.as_ref().map_or(0, |h| h.epoch))
            .max(displaced.as_ref().map_or(0, |h| h.epoch))
            + 1;
        let now = now_at();
        let holder = LockHolder {
            host: host_name(opts),
            pid: u64::from(std::process::id()),
            started: now.clone(),
            heartbeat: now,
            epoch,
        };
        write_in_place(&file, &holder).map_err(|e| cleanup(Error::io(&path, e)))?;
        fsync_dir(&main).map_err(cleanup)?;
        // Lock-time HEAD write (11.21): the incremented epoch, the rest unchanged.
        let head = Head { epoch, ..found };
        head.write_checked(&main, Some(epoch)).map_err(cleanup)?;
        // 3.1: the inode created with O_EXCL is the lock. A second breaker's
        // rename can move this file aside after it was created and before
        // its holder was written; the epoch re-read alone would not see it.
        if !still_named(&path, &file).map_err(|e| cleanup(Error::io(&path, e)))? {
            let _ = remove_if_same_inode(&stale, &file);
            return Err(Error::code(
                Code::E2102,
                "the lock file was replaced while this lock was being taken; run the command again",
            ));
        }
        // The stale file goes only once HEAD carries the higher epoch: had
        // the HEAD write failed, the next taker would still read the
        // displaced holder's epoch from it.
        match std::fs::remove_file(&stale) {
            Ok(()) => fsync_dir(&main).map_err(cleanup)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(cleanup(Error::io(&stale, e))),
        }
        remove_head_temps(&main).map_err(cleanup)?;
        let torn_tail = truncate_torn_tail(&main, &head).map_err(cleanup)?;
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let file = Arc::clone(&file);
            let stop = Arc::clone(&stop);
            let holder = holder.clone();
            let every = opts.heartbeat;
            std::thread::Builder::new()
                .name("tm-lock-heartbeat".into())
                .spawn(move || {
                    let mut last = Instant::now();
                    while !stop.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(50).min(every));
                        if last.elapsed() >= every {
                            let mut h = holder.clone();
                            h.heartbeat = now_at();
                            let _ = write_in_place(&file, &h);
                            last = Instant::now();
                        }
                    }
                })
                .map_err(|e| cleanup(Error::io(&path, e)))?
        };
        Ok(Lock {
            path,
            file,
            epoch,
            holder,
            stop,
            thread: Some(thread),
            torn_tail,
            taken_over,
            head,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holder_json() {
        let h = LockHolder {
            host: "node1".into(),
            pid: 42,
            started: "2026-11-11T12:00:00Z".into(),
            heartbeat: "2026-11-11T12:00:05Z".into(),
            epoch: 3,
        };
        assert_eq!(LockHolder::from_json(&h.to_json()), Some(h.clone()));
        assert_eq!(h.previous_body()["epoch"], 3);
        assert_eq!(parse_holder(b"garbage").epoch, 0);
    }
}

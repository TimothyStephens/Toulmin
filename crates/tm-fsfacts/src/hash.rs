//! Streaming SHA-256 with the `sha256:` prefix, a thread count for hashing
//! several files, a bandwidth cap, and timing (item 27; D19).

use std::fmt::Write as _;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use tm_formats::id::{EventId, PREFIX};

use crate::Error;

/// A `sha256:` digest of bytes: a file's or a manifest's fingerprint
/// (glossary). The text form is the one `EventId` carries.
pub type Fingerprint = EventId;

/// The hashing settings of 11.19.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HashSettings {
    /// `hashing.threads`: files hashed at once (1 to 256).
    pub threads: usize,
    /// `hashing.bandwidth_mib`: MiB per second for the whole run, shared
    /// by every thread of [`hash_files`], 0 for no cap.
    pub bandwidth_mib: u64,
}

impl Default for HashSettings {
    fn default() -> Self {
        HashSettings {
            threads: 1,
            bandwidth_mib: 0,
        }
    }
}

/// The result of hashing one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashed {
    /// `sha256:` of the bytes.
    pub fingerprint: Fingerprint,
    /// Bytes read.
    pub bytes: u64,
    /// Wall time spent, including any throttling sleep.
    pub elapsed: Duration,
}

/// The fingerprint of in-memory bytes.
#[must_use]
pub fn fingerprint_of(bytes: &[u8]) -> Fingerprint {
    finish(Sha256::new().chain_update(bytes))
}

fn finish(h: Sha256) -> Fingerprint {
    let digest = h.finalize();
    let mut s = String::with_capacity(PREFIX.len() + 64);
    s.push_str(PREFIX);
    for b in digest {
        let _ = write!(s, "{b:02x}");
    }
    EventId::parse(&s).unwrap_or_else(|| unreachable!("a hex digest is an ID"))
}

/// The read buffer of one worker, reused across its files.
const BUF_BYTES: usize = 1 << 20;

/// The bandwidth cap of one hashing run: the bytes every thread has hashed
/// since the run began, against one clock, so the cap holds for the run
/// as a whole and not per thread.
struct Throttle {
    start: Instant,
    bytes: AtomicU64,
    bytes_per_second: f64,
}

impl Throttle {
    #[allow(clippy::cast_precision_loss, reason = "a rate, not an exact count")]
    fn new(bandwidth_mib: u64) -> Option<Throttle> {
        (bandwidth_mib > 0).then(|| Throttle {
            start: Instant::now(),
            bytes: AtomicU64::new(0),
            bytes_per_second: bandwidth_mib as f64 * 1_048_576.0,
        })
    }

    /// Count `n` more bytes and sleep until the run's total fits under
    /// the cap.
    #[allow(clippy::cast_precision_loss, reason = "a rate, not an exact count")]
    fn pace(&self, n: u64) {
        let total = self.bytes.fetch_add(n, Ordering::Relaxed) + n;
        let allowed = Duration::from_secs_f64(total as f64 / self.bytes_per_second);
        thread::sleep(allowed.saturating_sub(self.start.elapsed()));
    }
}

fn hash_reader_with(
    mut r: impl Read,
    path: &Path,
    throttle: Option<&Throttle>,
    buf: &mut [u8],
) -> Result<Hashed, Error> {
    let start = Instant::now();
    let mut h = Sha256::new();
    let mut bytes = 0u64;
    loop {
        let n = match r.read(buf) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Error::io(path, e)),
        };
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        bytes += n as u64;
        if let Some(t) = throttle {
            t.pace(n as u64);
        }
    }
    Ok(Hashed {
        fingerprint: finish(h),
        bytes,
        elapsed: start.elapsed(),
    })
}

/// Hash a reader to its end, throttled to `bandwidth_mib` when non-zero.
/// A read interrupted by a signal is retried.
///
/// # Errors
/// Read errors, as `Error::Io` at `path` (the caller's name for the reader).
pub fn hash_reader(r: impl Read, path: &Path, settings: &HashSettings) -> Result<Hashed, Error> {
    let throttle = Throttle::new(settings.bandwidth_mib);
    hash_reader_with(r, path, throttle.as_ref(), &mut vec![0u8; BUF_BYTES])
}

fn hash_file_with(
    path: &Path,
    throttle: Option<&Throttle>,
    buf: &mut [u8],
) -> Result<Hashed, Error> {
    let file = open_regular(path).map_err(|e| Error::io(path, e))?;
    hash_reader_with(file, path, throttle, buf)
}

/// Open `path` for reading and require a regular file (a symbolic link to
/// one is followed). The open does not block, so a FIFO at the path is
/// refused instead of holding the open until a writer comes; a device or a
/// socket has no bytes to read. `O_NONBLOCK` has no effect on the reads of
/// a regular file.
///
/// # Errors
/// The open's; `InvalidInput` ("not a regular file") for anything else.
pub fn open_regular(path: &Path) -> std::io::Result<std::fs::File> {
    let nonblock = i32::try_from(rustix::fs::OFlags::NONBLOCK.bits()).unwrap_or(0);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(nonblock)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    Ok(file)
}

/// Hash one file.
///
/// # Errors
/// `Error::Io` when the file cannot be opened or read, or is not a regular
/// file (`InvalidInput`: a FIFO, a device, a socket).
pub fn hash_file(path: &Path, settings: &HashSettings) -> Result<Hashed, Error> {
    let throttle = Throttle::new(settings.bandwidth_mib);
    hash_file_with(path, throttle.as_ref(), &mut vec![0u8; BUF_BYTES])
}

/// Hash several files with up to `settings.threads` threads, under one
/// bandwidth cap for the whole run; results are in the input's order.
#[must_use]
pub fn hash_files(paths: &[PathBuf], settings: &HashSettings) -> Vec<Result<Hashed, Error>> {
    let threads = settings.threads.clamp(1, 256).min(paths.len().max(1));
    let throttle = Throttle::new(settings.bandwidth_mib);
    if threads == 1 {
        let mut buf = vec![0u8; BUF_BYTES];
        return paths
            .iter()
            .map(|p| hash_file_with(p, throttle.as_ref(), &mut buf))
            .collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Each worker returns what it hashed, by index; a worker's panic is
    // raised again here, as `thread::scope` would raise it.
    let mut done: Vec<(usize, Result<Hashed, Error>)> = thread::scope(|s| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    let mut buf = vec![0u8; BUF_BYTES];
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= paths.len() {
                            break;
                        }
                        mine.push((i, hash_file_with(&paths[i], throttle.as_ref(), &mut buf)));
                    }
                    mine
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_digest() {
        assert_eq!(
            fingerprint_of(b"").as_str(),
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            fingerprint_of(b"abc").as_str(),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn reader_and_throttle() {
        let data = vec![7u8; 3 << 20];
        let fast = hash_reader(&data[..], Path::new("mem"), &HashSettings::default()).unwrap();
        assert_eq!(fast.bytes, 3 << 20);
        assert_eq!(fast.fingerprint, fingerprint_of(&data));
        let capped = HashSettings {
            threads: 1,
            bandwidth_mib: 16,
        };
        let slow = hash_reader(&data[..], Path::new("mem"), &capped).unwrap();
        assert_eq!(slow.fingerprint, fast.fingerprint);
        // 3 MiB at 16 MiB/s is at least 187 ms.
        assert!(
            slow.elapsed >= Duration::from_millis(180),
            "{:?}",
            slow.elapsed
        );
    }

    /// The cap is for the run: two threads hashing 1.5 MiB each at 16
    /// MiB/s take at least the 187 ms that 3 MiB take, not half of it.
    #[test]
    fn the_bandwidth_cap_is_shared_by_the_threads() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<PathBuf> = (0..2u8)
            .map(|i| {
                let p = dir.path().join(format!("{i}.bin"));
                std::fs::write(&p, vec![i; 3 << 19]).unwrap();
                p
            })
            .collect();
        let capped = HashSettings {
            threads: 2,
            bandwidth_mib: 16,
        };
        let started = Instant::now();
        let out = hash_files(&paths, &capped);
        let elapsed = started.elapsed();
        assert!(out.iter().all(Result::is_ok), "{out:?}");
        assert!(elapsed >= Duration::from_millis(180), "{elapsed:?}");
    }

    /// A read interrupted by a signal is retried, not reported.
    #[test]
    fn an_interrupted_read_is_retried() {
        struct Flaky<'a> {
            data: &'a [u8],
            interrupted: bool,
        }
        impl Read for Flaky<'_> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if !self.interrupted {
                    self.interrupted = true;
                    return Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
                }
                self.data.read(buf)
            }
        }
        let r = Flaky {
            data: b"abc",
            interrupted: false,
        };
        let h = hash_reader(r, Path::new("mem"), &HashSettings::default()).unwrap();
        assert_eq!(h.fingerprint, fingerprint_of(b"abc"));
        assert_eq!(h.bytes, 3);
    }
}

//! The content-addressed kept-file store (item 36; 11.21 Objects; D4):
//! `objects/sha256/<first two hex>/<remaining hex>.zst`, streamed through
//! SHA-256 and zstd level 3 into `objects/tmp/<random>`, checked against
//! the expected fingerprint, synced, renamed into place. A whole read
//! ([`Record::object_bytes`], [`Record::inflate_object`]) hashes the bytes
//! as they come back and refuses an object that does not decode to its
//! address (`E2103`), and a keep over such an object replaces it (see
//! docs/decisions.md, "2026-12-26 kept objects compared with their address
//! at every read").

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tm_formats::id::EventId;

use crate::{Code, Error, Record, Result, fsync_dir};

/// zstd level for kept files (11.21).
pub const KEEP_LEVEL: i32 = 3;

/// What `keep` wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The fingerprint, which is the object's address.
    pub object: EventId,
    /// Raw bytes.
    pub size: u64,
    /// Bytes on disk, for `file.kept.compressed_size`.
    pub compressed_size: u64,
}

impl Record {
    /// `objects/sha256/xx/rest.zst` for a fingerprint.
    #[must_use]
    pub fn object_path(&self, fingerprint: &EventId) -> PathBuf {
        let hex = &fingerprint.as_str()[7..];
        self.objects_dir()
            .join("sha256")
            .join(&hex[..2])
            .join(format!("{}.zst", &hex[2..]))
    }

    /// True when the object is in the store.
    #[must_use]
    pub fn has_object(&self, fingerprint: &EventId) -> bool {
        self.object_path(fingerprint).exists()
    }

    /// Keep a file version's bytes: stream `source`, compare with
    /// `expected`, store under it.
    ///
    /// # Errors
    /// `E3203` when the bytes do not hash to `expected`; `E2008` on a
    /// read-only record; `Error::Io`.
    pub fn keep(&self, source: &mut dyn Read, expected: &EventId) -> Result<Kept> {
        self.writable()?;
        let final_path = self.object_path(expected);
        let tmp_dir = self.objects_dir().join("tmp");
        std::fs::create_dir_all(&tmp_dir).map_err(|e| Error::io(&tmp_dir, e))?;
        let tmp = tmp_dir.join(tm_fsfacts::racy::random_hex());
        let mut guard = RemoveOnDrop {
            path: &tmp,
            armed: true,
        };
        let io = |e: std::io::Error| Error::io(&tmp, e);
        let mut hasher = Sha256::new();
        let mut size = 0u64;
        let compressed_size = {
            let file = std::fs::File::create(&tmp).map_err(io)?;
            let mut enc = zstd::stream::write::Encoder::new(file, KEEP_LEVEL).map_err(io)?;
            enc.include_checksum(true).map_err(io)?;
            let mut buf = vec![0u8; 1 << 20];
            loop {
                let n = source
                    .read(&mut buf)
                    .map_err(|e| Error::io("<source>", e))?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                size += n as u64;
                enc.write_all(&buf[..n]).map_err(io)?;
            }
            let file = enc.finish().map_err(io)?;
            file.sync_all().map_err(io)?;
            file.metadata().map_err(io)?.len()
        };
        let computed = crate::segment::id_from_digest(&hasher.finalize());
        if computed != *expected {
            return Err(Error::code(
                Code::E3203,
                format!("bytes hash to {computed}, not the expected {expected}"),
            ));
        }
        if final_path.exists() {
            // Already kept, and content-addressed, so the existing object is
            // this one when it is intact; one altered or truncated in place
            // gives way to the verified copy just written.
            let intact = std::fs::File::open(&final_path)
                .ok()
                .and_then(|mut f| crate::verify::hash_decoded(&mut f).ok())
                .is_some_and(|h| h == *expected);
            if intact {
                let existing = std::fs::metadata(&final_path)
                    .map_err(|e| Error::io(&final_path, e))?
                    .len();
                return Ok(Kept {
                    object: expected.clone(),
                    size,
                    compressed_size: existing,
                });
            }
        }
        let dir = final_path.parent().unwrap_or(&final_path).to_path_buf();
        // A directory created here is a new entry of its parent, which must
        // reach the disk too, or a crash could lose the whole shard.
        let new_dirs: Vec<PathBuf> = match std::fs::create_dir(&dir) {
            Ok(()) => vec![dir.clone()],
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Vec::new(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
                vec![dir.clone(), self.objects_dir()]
            }
            Err(e) => return Err(Error::io(&dir, e)),
        };
        std::fs::rename(&tmp, &final_path).map_err(|e| Error::io(&final_path, e))?;
        guard.armed = false;
        fsync_dir(&dir)?;
        for created in &new_dirs {
            if let Some(parent) = created.parent() {
                fsync_dir(parent)?;
            }
        }
        Ok(Kept {
            object: expected.clone(),
            size,
            compressed_size,
        })
    }

    /// A kept object's decompressed stream, without the comparison with
    /// its address: for a prefix sniff, which cannot see the whole. A
    /// read that uses the bytes takes [`Record::object_bytes`] or
    /// [`Record::inflate_object`].
    ///
    /// # Errors
    /// `E3203` when the object is absent; `Error::Io`.
    pub fn open_object(&self, fingerprint: &EventId) -> Result<Box<dyn Read>> {
        let file = self.object_file(fingerprint)?;
        let path = self.object_path(fingerprint);
        let dec = zstd::stream::read::Decoder::new(file).map_err(|e| Error::io(&path, e))?;
        Ok(Box::new(dec))
    }

    /// A kept object's bytes, decompressed and compared with its address.
    ///
    /// # Errors
    /// `E3203` when the object is absent; `E2103` when it does not decode
    /// or its bytes do not hash to `fingerprint` (what `tm audit` reports
    /// as `kept_byte_changed`); `Error::Io`.
    pub fn object_bytes(&self, fingerprint: &EventId) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        self.stream_object(fingerprint, &mut out, Path::new("<memory>"))?;
        Ok(out)
    }

    /// A kept object's bytes written to the file `to` (created, or
    /// truncated), decompressed and compared with its address; the byte
    /// count. On an error the file holds what was written so far: the
    /// caller removes it.
    ///
    /// # Errors
    /// As [`Record::object_bytes`]; `Error::Io` at `to` for a write that
    /// fails.
    pub fn inflate_object(&self, fingerprint: &EventId, to: &Path) -> Result<u64> {
        let mut file = std::fs::File::create(to).map_err(|e| Error::io(to, e))?;
        self.stream_object(fingerprint, &mut file, to)
    }

    fn object_file(&self, fingerprint: &EventId) -> Result<std::fs::File> {
        let path = self.object_path(fingerprint);
        std::fs::File::open(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::code(Code::E3203, format!("object {fingerprint} is not kept"))
            } else {
                Error::io(&path, e)
            }
        })
    }

    /// Decompress an object into `sink`, hashing the bytes as they pass,
    /// and compare with the address at the end: what a check or a table
    /// read gets is the bytes the fingerprint names, or nothing.
    fn stream_object(
        &self,
        fingerprint: &EventId,
        sink: &mut dyn Write,
        sink_path: &Path,
    ) -> Result<u64> {
        let file = self.object_file(fingerprint)?;
        let corrupt = |what: String| {
            Error::code(
                Code::E2103,
                format!(
                    "kept object {fingerprint} {what}; `tm audit` reports it as kept_byte_changed"
                ),
            )
        };
        let mut decoder = zstd::stream::read::Decoder::new(file)
            .map_err(|e| corrupt(format!("does not decode: {e}")))?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        let mut size = 0u64;
        loop {
            let n = match decoder.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(corrupt(format!("does not decode: {e}"))),
            };
            hasher.update(&buf[..n]);
            size += n as u64;
            sink.write_all(&buf[..n])
                .map_err(|e| Error::io(sink_path, e))?;
        }
        let computed = crate::segment::id_from_digest(&hasher.finalize());
        if computed != *fingerprint {
            return Err(corrupt(format!("holds bytes hashing to {computed}")));
        }
        Ok(size)
    }

    /// Every object in the store, by fingerprint, in path order.
    ///
    /// # Errors
    /// `Error::Io`.
    pub fn objects(&self) -> Result<Vec<EventId>> {
        let base = self.objects_dir().join("sha256");
        let mut out = Vec::new();
        // Git does not keep empty directories, so a record checked out as a
        // fixture may lack `objects/sha256/`: that is an empty store.
        let entries = match std::fs::read_dir(&base) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(Error::io(&base, e)),
        };
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for d in dirs {
            let prefix = d
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned();
            let mut files: Vec<PathBuf> = std::fs::read_dir(&d)
                .map_err(|e| Error::io(&d, e))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .collect();
            files.sort();
            for f in files {
                let name = f.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                if let Some(rest) = name.strip_suffix(".zst")
                    && let Some(id) = EventId::parse(&format!("sha256:{prefix}{rest}"))
                {
                    out.push(id);
                }
            }
        }
        Ok(out)
    }
}

/// Removes `path` when dropped while `armed`: every return from
/// [`Record::keep`] before the rename, an error included, leaves no
/// partial file in `objects/tmp`.
struct RemoveOnDrop<'a> {
    path: &'a Path,
    armed: bool,
}

impl Drop for RemoveOnDrop<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_checks_the_fingerprint_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", "2026-11-11T12:00:00Z").unwrap();
        let bytes = b"alpha,beta\n1,2\n";
        let fp = tm_fsfacts::hash::fingerprint_of(bytes);
        let kept = r.keep(&mut &bytes[..], &fp).unwrap();
        assert_eq!(kept.object, fp);
        assert_eq!(kept.size, bytes.len() as u64);
        assert!(kept.compressed_size > 0);
        assert!(r.has_object(&fp));
        assert_eq!(
            r.object_path(&fp)
                .strip_prefix(dir.path())
                .unwrap()
                .to_str()
                .unwrap(),
            format!(
                "objects/sha256/{}/{}.zst",
                &fp.as_str()[7..9],
                &fp.as_str()[9..]
            )
        );
        let mut back = Vec::new();
        r.open_object(&fp).unwrap().read_to_end(&mut back).unwrap();
        assert_eq!(back, bytes);
        // Kept twice: the same object.
        let again = r.keep(&mut &bytes[..], &fp).unwrap();
        assert_eq!(again.compressed_size, kept.compressed_size);
        assert_eq!(r.objects().unwrap(), vec![fp.clone()]);
        // Wrong bytes: E3203 and nothing stored.
        let other = tm_fsfacts::hash::fingerprint_of(b"other");
        let err = r.keep(&mut &bytes[..], &other).unwrap_err();
        assert_eq!(err.catalog_code(), Some(Code::E3203));
        assert!(!r.has_object(&other));
        assert_eq!(
            std::fs::read_dir(r.objects_dir().join("tmp"))
                .unwrap()
                .count(),
            0,
            "no temp file left"
        );
        match r.open_object(&other) {
            Err(e) => assert_eq!(e.catalog_code(), Some(Code::E3203)),
            Ok(_) => panic!("an absent object opened"),
        }
    }

    /// A kept object whose bytes were altered or truncated in the store is
    /// `E2103` on every whole read and serves nothing.
    #[test]
    fn an_altered_or_truncated_object_is_e2103_on_read() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", "2026-11-11T12:00:00Z").unwrap();
        let bytes = b"gene\tn\nG01\t1\n";
        let fp = tm_fsfacts::hash::fingerprint_of(bytes);
        r.keep(&mut &bytes[..], &fp).unwrap();
        assert_eq!(r.object_bytes(&fp).unwrap(), bytes);
        let out = dir.path().join("inflated");
        assert_eq!(r.inflate_object(&fp, &out).unwrap(), bytes.len() as u64);
        assert_eq!(std::fs::read(&out).unwrap(), bytes);
        // Another table, kept at its own address, moved over this one.
        let forged = b"gene\tn\nG01\t2\n";
        let other = tm_fsfacts::hash::fingerprint_of(forged);
        r.keep(&mut &forged[..], &other).unwrap();
        std::fs::rename(r.object_path(&other), r.object_path(&fp)).unwrap();
        let e = r.object_bytes(&fp).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2103), "{e}");
        assert!(
            e.to_string().contains(other.as_str()),
            "the message names what the bytes hash to: {e}"
        );
        let e = r.inflate_object(&fp, &out).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2103), "{e}");
        // Truncated to nothing: not a zstd stream.
        std::fs::write(r.object_path(&fp), b"").unwrap();
        let e = r.object_bytes(&fp).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2103), "{e}");
        assert!(r.has_object(&fp), "the address is still occupied");
        // Absent: E3203, as before.
        std::fs::remove_file(r.object_path(&fp)).unwrap();
        assert_eq!(
            r.object_bytes(&fp).unwrap_err().catalog_code(),
            Some(Code::E3203)
        );
    }

    /// Keeping bytes whose address already holds an object checks that
    /// object: intact, it stays; altered or truncated, the verified copy
    /// replaces it.
    #[test]
    fn a_keep_over_a_corrupt_object_replaces_it() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", "2026-11-11T12:00:00Z").unwrap();
        let bytes = b"gene\tn\nG01\t1\n";
        let fp = tm_fsfacts::hash::fingerprint_of(bytes);
        let kept = r.keep(&mut &bytes[..], &fp).unwrap();
        std::fs::write(r.object_path(&fp), b"").unwrap();
        let again = r.keep(&mut &bytes[..], &fp).unwrap();
        assert_eq!(
            again.compressed_size, kept.compressed_size,
            "the verified copy replaced the empty file"
        );
        assert_eq!(r.object_bytes(&fp).unwrap(), bytes);
        // A valid object of other bytes at the address.
        let forged = b"gene\tn\nG01\t2\n";
        let other = tm_fsfacts::hash::fingerprint_of(forged);
        r.keep(&mut &forged[..], &other).unwrap();
        std::fs::rename(r.object_path(&other), r.object_path(&fp)).unwrap();
        r.keep(&mut &bytes[..], &fp).unwrap();
        assert_eq!(r.object_bytes(&fp).unwrap(), bytes);
        // Intact: kept again, the object stays and nothing is left in tmp.
        let before = std::fs::read(r.object_path(&fp)).unwrap();
        r.keep(&mut &bytes[..], &fp).unwrap();
        assert_eq!(std::fs::read(r.object_path(&fp)).unwrap(), before);
        assert_eq!(
            std::fs::read_dir(r.objects_dir().join("tmp"))
                .unwrap()
                .count(),
            0
        );
    }

    /// A keep that fails after the temporary file is written (here the
    /// object's directory cannot be made) leaves `objects/tmp` empty, as
    /// a fingerprint mismatch and a read error do.
    #[test]
    fn a_failed_keep_leaves_no_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let r = Record::create(dir.path(), "p", "o", "2026-11-11T12:00:00Z").unwrap();
        let tmp_files = || -> Vec<PathBuf> {
            std::fs::read_dir(r.objects_dir().join("tmp"))
                .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).collect())
                .unwrap_or_default()
        };
        let bytes = b"alpha,beta\n1,2\n";
        let fp = tm_fsfacts::hash::fingerprint_of(bytes);
        let parent = r.object_path(&fp).parent().unwrap().to_path_buf();
        std::fs::create_dir_all(parent.parent().unwrap()).unwrap();
        std::fs::write(&parent, b"a file where the directory belongs").unwrap();
        assert!(r.keep(&mut &bytes[..], &fp).is_err());
        assert_eq!(tmp_files(), Vec::<PathBuf>::new());
        let other = tm_fsfacts::hash::fingerprint_of(b"other");
        assert_eq!(
            r.keep(&mut &bytes[..], &other).unwrap_err().catalog_code(),
            Some(Code::E3203)
        );
        assert_eq!(tmp_files(), Vec::<PathBuf>::new());
    }
}

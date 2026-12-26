//! `main/HEAD` (item 34; 11.3; 11.21): read with the directory refreshed,
//! written by write-then-rename, and the lock-time rewrite.

use std::path::Path;

use serde_json::{Value, json};
use tm_formats::id::EventId;

use crate::lock::read_lock_file;
use crate::{Code, Error, Result, fsync_dir, read_small_json, refresh_dir, write_small_json};

/// The `HEAD` format this binary writes (11.3); it follows
/// `record.json`'s `format`.
pub const HEAD_FORMAT: u64 = 1;

/// `{"seq","segment","offset","last_id","batch","epoch","format":1}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// The last event's `seq` (0 before any event).
    pub seq: u64,
    /// The open segment's number.
    pub segment: u64,
    /// The open segment's committed length in bytes.
    pub offset: u64,
    /// The last event's ID (the genesis string before any event).
    pub last_id: EventId,
    /// The last batch's number (0 before any batch).
    pub batch: u64,
    /// The epoch of the last lock holder.
    pub epoch: u64,
    /// The `HEAD` format, 1.
    pub format: u64,
}

impl Head {
    /// `project.init`'s `HEAD` (11.3).
    #[must_use]
    pub fn initial(genesis: EventId) -> Head {
        Head {
            seq: 0,
            segment: 1,
            offset: 0,
            last_id: genesis,
            batch: 0,
            epoch: 0,
            format: 1,
        }
    }

    /// The JSON object.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "seq": self.seq,
            "segment": self.segment,
            "offset": self.offset,
            "last_id": self.last_id.as_str(),
            "batch": self.batch,
            "epoch": self.epoch,
            "format": self.format,
        })
    }

    /// Parse the JSON object; `None` when it is not a `HEAD` of format 1.
    #[must_use]
    pub fn from_json(v: &Value) -> Option<Head> {
        Head::from_json_with(v, HEAD_FORMAT)
    }

    /// Parse a `HEAD` whose `format` is at most `max_format` (11.3): format
    /// 1 has exactly the seven fields; a higher format, which only a
    /// read-only open accepts, needs the seven fields present and well
    /// formed and may carry others.
    #[must_use]
    pub fn from_json_with(v: &Value, max_format: u64) -> Option<Head> {
        let m = v.as_object()?;
        let format = m.get("format")?.as_u64()?;
        if format == 0 || format > max_format || (format == HEAD_FORMAT && m.len() != 7) {
            return None;
        }
        let int = |k: &str| m.get(k)?.as_u64();
        Some(Head {
            seq: int("seq")?,
            segment: int("segment")?,
            offset: int("offset")?,
            last_id: EventId::parse(m.get("last_id")?.as_str()?)?,
            batch: int("batch")?,
            epoch: int("epoch")?,
            format,
        })
    }

    /// Read `main/HEAD` after refreshing the directory (3.1), as a writer
    /// does: the format must be this binary's.
    ///
    /// # Errors
    /// `E2103` when `HEAD` is missing, malformed, or of another format;
    /// `Error::Io`.
    pub fn read(main: &Path) -> Result<Head> {
        Head::read_with(main, HEAD_FORMAT)
    }

    /// Read `main/HEAD` accepting a `format` up to `max_format`: a record
    /// opened read-only passes its `record.json` format, which `HEAD.format`
    /// never exceeds (11.3).
    ///
    /// # Errors
    /// `E2103` when `HEAD` is missing, malformed, has segment 0, or names a
    /// format above `max_format`; `Error::Io`.
    pub fn read_with(main: &Path, max_format: u64) -> Result<Head> {
        refresh_dir(main);
        let path = main.join("HEAD");
        let v = read_small_json(&path, "main/HEAD").map_err(|e| match e {
            Error::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => {
                Error::code(
                    Code::E2103,
                    format!("main/HEAD is missing ({})", path.display()),
                )
            }
            other => other,
        })?;
        let head = Head::from_json_with(&v, max_format).ok_or_else(|| {
            Error::code(
                Code::E2103,
                format!("main/HEAD is not a HEAD file of format 1 to {max_format}"),
            )
        })?;
        if head.segment == 0 {
            return Err(Error::code(Code::E2103, "main/HEAD has segment 0"));
        }
        Ok(head)
    }

    /// Write `HEAD` by write-then-rename (11.21 step 3): `HEAD.tmp`,
    /// `fsync`, rename, `fsync` the directory.
    ///
    /// # Errors
    /// `E2103` when a symbolic link sits at the temporary's path;
    /// `Error::Io`.
    pub fn write(&self, main: &Path) -> Result<()> {
        self.write_checked(main, None)
    }

    /// [`Head::write`] with the lock re-read of 11.21 step 3: when
    /// `expected_epoch` is given, `main/lock` must exist and carry it, or
    /// the write stops with `E2102`. The temporary is `HEAD.tmp.<epoch>`
    /// then, so a deposed writer that wakes late and the live one never
    /// share a file; the lock removes every `HEAD.tmp*` when it is taken.
    ///
    /// # Errors
    /// `E2102` when the lock has changed hands; `E2103` when a symbolic
    /// link sits at the temporary's path; `Error::Io`.
    pub fn write_checked(&self, main: &Path, expected_epoch: Option<u64>) -> Result<()> {
        let tmp = main.join(match expected_epoch {
            Some(epoch) => format!("HEAD.tmp.{epoch}"),
            None => "HEAD.tmp".to_owned(),
        });
        let path = main.join("HEAD");
        write_small_json(&tmp, &self.to_json())?;
        if let Some(epoch) = expected_epoch {
            match read_lock_file(main)? {
                Some(holder) if holder.epoch == epoch => {}
                Some(holder) => {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(Error::code(
                        Code::E2102,
                        format!(
                            "the lock was taken over during the write: it now holds epoch {}, this writer has {epoch}",
                            holder.epoch
                        ),
                    ));
                }
                None => {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(Error::code(
                        Code::E2102,
                        "the lock file disappeared during the write",
                    ));
                }
            }
        }
        std::fs::rename(&tmp, &path).map_err(|e| Error::io(&path, e))?;
        fsync_dir(main)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tm_formats::id::genesis;

    /// A `HEAD` that is missing or not canonical JSON, and a `record.json`
    /// that is not canonical JSON, are record corruption: `E2103`, naming
    /// the file. A missing `record.json` stays `E2007`.
    #[test]
    fn a_missing_or_garbled_head_or_header_is_e2103() {
        let dir = tempfile::tempdir().unwrap();
        crate::Record::create(dir.path(), "p", "o", "2026-11-11T12:00:00Z").unwrap();
        let main = dir.path().join("main");
        let code_and_text = |r: Result<Head>| {
            let e = r.unwrap_err();
            (e.catalog_code(), e.to_string())
        };
        std::fs::write(main.join("HEAD"), b"{\"epoch\":").unwrap();
        let (code, text) = code_and_text(Head::read(&main));
        assert!(
            code == Some(Code::E2103) && text.contains("main/HEAD"),
            "{text}"
        );
        std::fs::remove_file(main.join("HEAD")).unwrap();
        let (code, text) = code_and_text(Head::read(&main));
        assert!(
            code == Some(Code::E2103) && text.contains("missing"),
            "{text}"
        );
        std::fs::write(dir.path().join("record.json"), b"not json\n").unwrap();
        let e = crate::Record::open(dir.path()).err().unwrap();
        assert!(
            e.catalog_code() == Some(Code::E2103) && e.to_string().contains("record.json"),
            "{e}"
        );
        std::fs::remove_file(dir.path().join("record.json")).unwrap();
        let e = crate::Record::open(dir.path()).err().unwrap();
        assert_eq!(e.catalog_code(), Some(Code::E2007), "{e}");
    }

    #[test]
    fn json_and_files() {
        let g = genesis("main", "p");
        let h = Head::initial(g.clone());
        let v = h.to_json();
        assert_eq!(v["segment"], 1);
        assert_eq!(v["last_id"], g.as_str());
        assert_eq!(Head::from_json(&v), Some(h.clone()));
        // A higher format reads only when allowed, and then may carry more.
        let mut newer = v.clone();
        newer["format"] = serde_json::json!(3);
        newer["later"] = serde_json::json!(true);
        assert_eq!(Head::from_json(&newer), None);
        assert_eq!(Head::from_json_with(&newer, 2), None);
        assert_eq!(
            Head::from_json_with(&newer, 3).map(|h| (h.format, h.seq)),
            Some((3, 0))
        );
        let mut extra = v.clone();
        extra["later"] = serde_json::json!(true);
        assert_eq!(
            Head::from_json(&extra),
            None,
            "format 1 has exactly seven fields"
        );
        let dir = tempfile::tempdir().unwrap();
        h.write(dir.path()).unwrap();
        assert_eq!(Head::read(dir.path()).unwrap(), h);
        let text = std::fs::read_to_string(dir.path().join("HEAD")).unwrap();
        assert!(text.starts_with("{\"batch\":0,\"epoch\":0,\"format\":1,\"last_id\":\"sha256:"));
        assert!(text.ends_with("}\n"));
        assert!(!dir.path().join("HEAD.tmp").exists());
        // The checked write needs the lock file.
        let err = h.write_checked(dir.path(), Some(3)).unwrap_err();
        assert_eq!(err.catalog_code(), Some(Code::E2102));
    }

    /// 11.21 step 3's lock re-read: a lock file carrying another epoch (the
    /// lock taken over while this writer paused) stops the write with
    /// `E2102`, leaving `HEAD` as it was and no `HEAD.tmp`; the epoch the
    /// writer holds lets it through.
    #[test]
    fn a_lock_of_another_epoch_fences_the_head_write() {
        let dir = tempfile::tempdir().unwrap();
        let before = Head::initial(genesis("main", "p"));
        before.write(dir.path()).unwrap();
        let holder = crate::LockHolder {
            host: "taker".into(),
            pid: 1,
            started: "2026-11-11T12:00:00Z".into(),
            heartbeat: "2026-11-11T12:00:00Z".into(),
            epoch: 4,
        };
        write_small_json(&dir.path().join("lock"), &holder.to_json()).unwrap();
        let after = Head {
            epoch: 3,
            seq: 9,
            ..before.clone()
        };
        let err = after.write_checked(dir.path(), Some(3)).unwrap_err();
        assert!(
            err.catalog_code() == Some(Code::E2102) && err.to_string().contains("epoch 4"),
            "{err}"
        );
        assert_eq!(Head::read(dir.path()).unwrap(), before, "HEAD is unchanged");
        assert!(!dir.path().join("HEAD.tmp").exists());
        after.write_checked(dir.path(), Some(4)).unwrap();
        assert_eq!(Head::read(dir.path()).unwrap(), after);
    }
}

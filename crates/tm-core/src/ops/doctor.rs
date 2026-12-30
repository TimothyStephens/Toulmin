//! `doctor` (section 9's `doctor` row; item 74; item 85): item 30a's
//! probes on the record path and the cache directory, plus glibc and
//! kernel versions and the `tm-duckdb` facts. The CLI renders the result
//! (item 85).

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};
use tm_fsfacts::probes;

use crate::index::locate::Locality;
use crate::ops::Core;
use crate::{Code, FormatError};

/// One probed directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirReport {
    /// What was probed.
    pub role: &'static str,
    /// The directory.
    pub path: std::path::PathBuf,
    /// Filesystem type name when known.
    pub fs_type: Option<String>,
    /// Mount source and options when known.
    pub mount: Option<(String, String)>,
    /// On a network filesystem.
    pub network: bool,
    /// Writable.
    pub writable: bool,
    /// Atomic exclusive create works.
    pub exclusive_create: Option<bool>,
    /// A rename is visible to a second process (`None`: not probed, or
    /// the probe itself failed to run).
    pub rename_visible: Option<bool>,
}

/// The doctor's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The record and cache directories.
    pub dirs: Vec<DirReport>,
    /// `uname -r` or `/proc/version`.
    pub kernel: Option<String>,
    /// `getconf GNU_LIBC_VERSION`.
    pub glibc: Option<String>,
    /// This binary's build flavour (`musl` or `glibc`), whether or not the
    /// engine opened.
    pub build: &'static str,
    /// `tm-duckdb` facts: version, extensions, build flavour.
    pub duckdb: Option<(String, Vec<String>, String)>,
    /// The lock holder, if any.
    pub lock_holder: Option<Value>,
    /// Why the index could not be opened, when it could not: the report
    /// then ran on an in-memory index with default settings, and this is a
    /// refusal ([`Report::refusal`]).
    pub index_open_error: Option<String>,
}

impl Report {
    /// Every directory passes its checks: no refusal.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.refusal().is_none()
    }

    /// Section 9's doctor row: `E2003`, filesystem unsuitable, when a check
    /// that 2.3 or 3.4 says the doctor refuses fails, or the index directory
    /// cannot be written. 2.3: the record path must be writable and support
    /// atomic exclusive create and a rename visible to a second process;
    /// 3.4: the index and stat cache directory in use must be local; the
    /// row's own rule: that directory must be writable, since one that
    /// cannot be written cannot hold the index. A probe that did not
    /// run (`None`) is a warning, not a refusal, as are a network
    /// filesystem for the record whose probes pass and `DuckDB` not opening.
    /// The front end prints the full report and exits with this refusal's
    /// code.
    #[must_use]
    pub fn refusal(&self) -> Option<FormatError> {
        if let Some(why) = &self.index_open_error {
            let index = self.dirs.iter().find(|d| d.role == "index");
            return Some(
                FormatError::new(
                    Code::E2003,
                    format!(
                        "the index at {} cannot be opened: {why} (this report ran on an in-memory index with default settings)",
                        index.map_or_else(|| "its directory".to_owned(), |d| d.path.display().to_string())
                    ),
                )
                .with_subject(index.map_or_else(String::new, |d| d.path.to_string_lossy().into_owned())),
            );
        }
        self.dirs.iter().find_map(|d| {
            let why = if d.role == "record" {
                if !d.writable {
                    Some("is not writable (2.3)")
                } else if d.exclusive_create == Some(false) {
                    Some("does not support atomic exclusive create (2.3)")
                } else if d.rename_visible == Some(false) {
                    Some("does not make a rename visible to a second process (2.3)")
                } else {
                    None
                }
            } else if d.network {
                Some("is on a network filesystem, which 3.4 refuses for the index and the stat cache")
            } else if !d.writable {
                Some("is not writable, so it cannot hold the index (section 9's doctor row)")
            } else {
                None
            }?;
            Some(
                FormatError::new(
                    Code::E2003,
                    format!("the {} directory {} {why}", d.role, d.path.display()),
                )
                .with_subject(d.path.to_string_lossy()),
            )
        })
    }

    /// The `--json` rendering.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "ok": self.ok(),
            "refusal": self.refusal().map(|e| e.to_json()),
            "dirs": self.dirs.iter().map(|d| json!({
                "role": d.role,
                "path": d.path.to_string_lossy(),
                "fs_type": d.fs_type,
                "mount": d.mount.as_ref().map(|(s, o)| json!({"source": s, "options": o})),
                "network": d.network,
                "writable": d.writable,
                "exclusive_create": d.exclusive_create,
                "rename_visible": d.rename_visible,
            })).collect::<Vec<_>>(),
            "kernel": self.kernel,
            "build": self.build,
            "glibc": self.glibc,
            "duckdb": self.duckdb.as_ref().map(|(v, e, b)| json!({"version": v, "extensions": e, "build": b})),
            "lock_holder": self.lock_holder,
            "index_open_error": self.index_open_error,
        })
    }
}

fn probe_dir(role: &'static str, path: &Path, probe_child: Option<&mut Command>) -> DirReport {
    let loc = Locality::probe(path);
    let mount = probes::mount_of(path)
        .ok()
        .flatten()
        .map(|m| (m.source, m.options));
    let exclusive_create = probes::exclusive_create_probe(path).ok();
    let rename_visible = probe_child
        .and_then(|c| probes::rename_visibility_probe(path, c, Duration::from_secs(30)).ok());
    DirReport {
        role,
        path: path.to_path_buf(),
        fs_type: loc.fs_type,
        mount,
        network: loc.network,
        writable: loc.writable,
        exclusive_create,
        rename_visible,
    }
}

fn command_line(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Run the doctor on an open project. Nothing fails it: a lock file that
/// does not read is a line of the report.
#[must_use]
pub fn doctor(core: &Core, probe_child: Option<&mut Command>) -> Report {
    let record_dir = core.project.record.root().to_path_buf();
    let dirs = vec![
        probe_dir("record", &record_dir, probe_child),
        probe_dir("index", &core.project.index_dir(), None),
    ];
    let kernel = command_line("uname", &["-r"]).or_else(|| {
        std::fs::read_to_string("/proc/version")
            .ok()
            .map(|s| s.trim().to_owned())
    });
    // A static musl binary links no glibc; `getconf` would report the host's.
    let build = tm_duckdb::build_flavour();
    let glibc = if build == "musl" {
        None
    } else {
        command_line("getconf", &["GNU_LIBC_VERSION"])
    };
    let duckdb = tm_duckdb::open(core.engine_settings())
        .and_then(|e| e.facts())
        .ok()
        .map(|f| (f.version, f.extensions, f.build.to_owned()));
    // The report is the point of `tm doctor`: a lock file that does not
    // read (a directory at `main/lock`, `main` a file) is a line in it,
    // not the end of it.
    let lock_holder = match core.record().lock_status() {
        Ok(holder) => holder.map(|h| h.to_json()),
        Err(e) => Some(json!({ "unreadable": e.to_string() })),
    };
    Report {
        dirs,
        kernel,
        glibc,
        build,
        duckdb,
        lock_holder,
        index_open_error: core.index_open_error.clone(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    fn dir(role: &'static str) -> DirReport {
        DirReport {
            role,
            path: std::path::PathBuf::from("/x"),
            fs_type: None,
            mount: None,
            network: false,
            writable: true,
            exclusive_create: Some(true),
            rename_visible: Some(true),
        }
    }

    /// Section 9's doctor row (review m6): a failed check that 2.3 or 3.4
    /// says the doctor refuses is `E2003`; a warning is not.
    #[test]
    fn a_refused_check_is_e2003_and_a_warning_is_not() {
        let clean = Report {
            dirs: vec![dir("record"), dir("index")],
            kernel: None,
            glibc: None,
            build: "glibc",
            duckdb: None,
            lock_holder: None,
            index_open_error: None,
        };
        assert!(
            clean.refusal().is_none() && clean.ok(),
            "looked for no refusal on passing probes; got {:?}",
            clean.refusal()
        );
        // An index that could not be opened is the refusal, naming it.
        let mut unopened = clean.clone();
        unopened.index_open_error = Some("unable to open database file".to_owned());
        let e = unopened.refusal().expect("the unopenable index refuses");
        assert_eq!(e.code, Code::E2003);
        assert!(e.message.contains("cannot be opened"), "{}", e.message);
        let mut r = clean.clone();
        r.dirs[0].rename_visible = Some(false);
        let e = r.refusal().unwrap();
        assert_eq!(
            e.code,
            Code::E2003,
            "looked for E2003 for a rename not visible (2.3); got {e}"
        );
        assert!(!r.ok(), "a refusal is not ok");
        let mut r = clean.clone();
        r.dirs[0].exclusive_create = Some(false);
        assert_eq!(
            r.refusal().map(|e| e.code),
            Some(Code::E2003),
            "looked for E2003 for no atomic exclusive create"
        );
        let mut r = clean.clone();
        r.dirs[1].network = true;
        let e = r.refusal().unwrap();
        assert!(
            e.code == Code::E2003 && e.message.contains("3.4"),
            "looked for E2003 citing 3.4 for the index on a network filesystem; got {e}"
        );
        let mut r = clean.clone();
        r.dirs[1].writable = false;
        let e = r.refusal().unwrap();
        assert!(
            e.code == Code::E2003 && e.message.contains("doctor row") && !e.message.contains("3.4"),
            "looked for E2003 citing the doctor row's own rule, not 3.4, for an index directory not writable; got {e}"
        );
        let mut r = clean.clone();
        r.dirs[0].network = true;
        r.dirs[0].rename_visible = None;
        assert!(
            r.refusal().is_none(),
            "looked for no refusal for a network record whose probes pass, a probe not run, and DuckDB not opening; got {:?}",
            r.refusal()
        );
        assert!(
            r.to_json()["refusal"].is_null() && clean.to_json()["ok"] == true,
            "looked for the JSON to carry no refusal; got {}",
            r.to_json()
        );
    }
}

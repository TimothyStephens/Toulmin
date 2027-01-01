//! Shared setup for the crate's unit tests: a project initialized under one
//! temporary directory (a repository root holding `.git`, the record beside
//! it, item 73's config and cache directories under the same root) and the
//! capability `tm-owner-cap`'s `test-support` feature gives tests (4.2 rule
//! 4). Every test binary of this crate links `DuckDB` through `tm-checker`
//! and `tm-files`, so these tests run where `DuckDB` links.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test harness: panics report setup failures"
)]

use std::path::{Path, PathBuf};

use tm_owner_cap::OwnerCap;

use crate::ops::project_init;
use crate::project::Dirs;
use crate::{Core, Result};

/// One initialized project.
pub(crate) struct Fixture {
    /// The open project after `tm init`; declared first so it is dropped
    /// before the directory it lives in (fields drop in declaration order).
    pub core: Core,
    /// The owner's capability.
    pub cap: OwnerCap,
    /// The repository root (`<tmp>/repo`, with `.git`).
    pub repo: PathBuf,
    /// Holds the directories; dropped last.
    pub tmp: tempfile::TempDir,
}

impl Fixture {
    /// `tm init --record <tmp>/record` on `<tmp>/repo`.
    pub(crate) fn init() -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let record = tmp.path().join("record");
        let cap = OwnerCap::for_tests();
        let (core, _) = project_init::init(
            &cap,
            &repo,
            &record,
            Dirs::under(tmp.path()),
            None,
            |_, _| {},
        )
        .expect("tm init");
        Fixture {
            core,
            cap,
            repo,
            tmp,
        }
    }

    /// Write a file under the repository root; returns its absolute path.
    pub(crate) fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.repo.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, text).unwrap();
        p
    }

    /// How many committed events of one type the chain holds.
    pub(crate) fn count_events(&self, ty: &str) -> usize {
        self.core
            .project
            .record
            .events_of_type(ty)
            .unwrap()
            .try_fold(0, |n, e| e.map(|_| n + 1))
            .unwrap()
    }

    /// The open segment's plain file (`main/seg-000001.jsonl` before any
    /// roll).
    pub(crate) fn open_segment(&self) -> PathBuf {
        let head = self.core.project.record.head().unwrap();
        tm_record::segment::plain_path(&self.core.project.record.main_dir(), head.segment)
    }

    /// Append uncommitted bytes beyond `HEAD.offset`: a torn tail (3.1).
    pub(crate) fn tear_tail(&self, bytes: &[u8]) {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(self.open_segment())
            .unwrap();
        f.write_all(bytes).unwrap();
        f.sync_all().unwrap();
    }

    /// Set a setting's value in the index directly (no event), bypassing
    /// `settings.set`'s validation: tests shorten `lock.takeover_seconds`
    /// below 11.19's floor.
    pub(crate) fn force_setting(&mut self, key: &str, value_json: &str) -> Result<()> {
        let mut tx = self.core.tx()?;
        tx.execute(
            "INSERT OR REPLACE INTO settings (key, value, event_id) VALUES (?, ?, 'test')",
            &[
                tm_index::Param::from(key),
                tm_index::Param::from(value_json),
            ],
        )?;
        tx.commit()?;
        self.core.reload_settings()
    }
}

/// The catalog code of an error, for assertions.
pub(crate) fn code_of(e: &crate::Error) -> Option<crate::Code> {
    e.catalog_code()
}

/// A GNU `sha256sum` line that cannot match any file (all zeros).
pub(crate) fn wrong_checksum_line(name: &str) -> String {
    format!("{}  {name}\n", "0".repeat(64))
}

/// Write a checksum list beside the repository.
pub(crate) fn checksum_list(dir: &Path, text: &str) -> PathBuf {
    let p = dir.join("checksums.txt");
    std::fs::write(&p, text).unwrap();
    p
}

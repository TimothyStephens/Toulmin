//! `report.add` (section 9; 11.16; item 74): register a Markdown report,
//! allocating the next `T<n>` under the lock, then rescan every registered
//! report's spans (11.17). A path already registered writes nothing and
//! returns its handle after rescanning.

use std::path::Path;

use serde_json::json;
use tm_formats::events::{EventType, KnownEvent};
use tm_formats::id::ReportHandle;
use tm_owner_cap::OwnerCap;

use crate::ops::report_check::{preflight, rescan};
use crate::ops::{Core, next_report_handle, owner, reports};
use crate::{Code, Error, Result};

/// What `report.add` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportAdded {
    /// The handle.
    pub report: ReportHandle,
    /// The repository-relative path.
    pub path: String,
    /// Newly registered (false when the path was already registered).
    pub registered: bool,
    /// Spans found in it.
    pub spans: usize,
}

/// A Markdown file: its path ends in `.md` or `.markdown` (item 74).
#[must_use]
pub fn is_markdown(rel: &str) -> bool {
    rel.rsplit_once('.').is_some_and(|(_, ext)| {
        ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
    })
}

/// `tm report add PATH`.
///
/// # Errors
/// `E6601` not a Markdown file; `E3001` outside the project, or not a file
/// inside it (item 44's existence check, as `file.register` makes it);
/// `Error::Io` for a registered report that does not read, found before anything is recorded (the new one included); the lock's and the append's.
pub fn add(core: &mut Core, cap: &OwnerCap, path: &Path) -> Result<ReportAdded> {
    let rel = core.relative(path)?;
    if !is_markdown(&rel) {
        return Err(Error::code(
            Code::E6601,
            format!("{rel} is not a Markdown file (.md or .markdown)"),
        ));
    }
    if !core.project.abs(&rel).is_file() {
        return Err(Error::code(
            Code::E3001,
            format!("{rel} is not a file inside the repository"),
        ));
    }
    let mut locked = core.lock(cap)?;
    let existing = {
        let mut tx = locked.core.tx()?;
        let r = reports(&mut tx)?.into_iter().find(|r| r.path == rel);
        tx.rollback()?;
        r
    };
    let (handle, registered) = if let Some(r) = existing {
        (r.report, false)
    } else {
        let h = locked.core.read(next_report_handle)?;
        let ev = KnownEvent::new(
            EventType::ReportRegistered,
            &json!({"report": h.to_string(), "path": rel}),
        )?;
        // The new report and every registered one must scan before the
        // event is recorded (full review row 27).
        preflight(locked.core, Some(&rel))?;
        locked.commit(&owner(cap), &[ev])?;
        (h, true)
    };
    let done = format!("{rel} was registered as {handle}");
    let after = |e: Error| if registered { e.after_commit(&done) } else { e };
    let spans = rescan(locked.core)
        .map_err(after)?
        .iter()
        .filter(|s| s.report == handle)
        .count();
    locked.release().map_err(after)?;
    Ok(ReportAdded {
        report: handle,
        path: rel,
        registered,
        spans,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use std::path::Path;

    use super::*;
    use crate::testutil::{Fixture, code_of};

    /// n7 of the P7 core review: a path under the repository that is not a
    /// file is `E3001`; a file whose name is not Markdown is `E6601`.
    #[test]
    fn not_a_file_is_e3001_and_not_markdown_is_e6601() {
        let mut fx = Fixture::init();
        std::fs::create_dir_all(fx.repo.join("notes.md")).unwrap();
        let e = add(&mut fx.core, &fx.cap, Path::new("notes.md")).unwrap_err();
        assert_eq!(code_of(&e), Some(Code::E3001), "{e}");
        let e = add(&mut fx.core, &fx.cap, Path::new("absent.md")).unwrap_err();
        assert_eq!(code_of(&e), Some(Code::E3001), "{e}");
        fx.write("notes.txt", "text\n");
        let e = add(&mut fx.core, &fx.cap, Path::new("notes.txt")).unwrap_err();
        assert_eq!(code_of(&e), Some(Code::E6601), "{e}");
        fx.write("report.md", "# Report\n");
        let added = add(&mut fx.core, &fx.cap, Path::new("report.md")).unwrap();
        assert!(
            added.registered,
            "a first add registers the path; {added:?}"
        );
        // The same path added again writes nothing and returns the handle it
        // has, with `registered` false.
        let again = add(&mut fx.core, &fx.cap, Path::new("report.md")).unwrap();
        assert_eq!(
            (again.registered, &again.report, again.path.as_str()),
            (false, &added.report, "report.md"),
            "a second add of a registered path returns its handle unregistered; first {added:?}, second {again:?}"
        );
        assert!(is_markdown("a/b.MD") && is_markdown("x.markdown") && !is_markdown("x.md.txt"));
    }
}

//! `project.init` (section 9; OQ6; item 73; item 74).
//!
//! `tm init --record PATH` creates the record directory, `.toulmin/
//! project.json`, and the binding under the config directory, and writes
//! the first batch (`project.created`). `tm init --attach PATH` binds an
//! existing record to this checkout (a second checkout or another machine):
//! it checks `record.json`, writes the project file when absent, and adds
//! this repository root to the binding, writing no event.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::json;
use tm_formats::envelope::SourceKind;
use tm_formats::events::{EventType, KnownEvent};
use tm_fsfacts::probes;
use tm_fsfacts::racy::random_hex;
use tm_owner_cap::OwnerCap;
use tm_record::{LockHolder, Record};

use crate::ops::{Core, owner};
use crate::project::{Binding, Dirs, Project, ProjectFile, canonical_path};
use crate::{Code, Error, Result, index};

/// What `init` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Initialized {
    /// The project ID.
    pub project_id: String,
    /// The record path.
    pub record: std::path::PathBuf,
    /// `project.created`'s ID (`None` for `--attach`).
    pub created_event: Option<String>,
    /// The rename-visibility probe ran and passed (`None` when no probe
    /// child was supplied, item 74).
    pub rename_probe: Option<bool>,
}

fn is_git_repository(root: &Path) -> bool {
    root.join(".git").exists()
}

/// The filesystem checks `project.init` makes on the record path (section
/// 9's `E2003`; item 30a): atomic exclusive create, and rename visibility
/// across two processes when `probe_child` is given.
///
/// # Errors
/// `E2003`; `Error::Io`.
pub fn check_record_filesystem(
    record_dir: &Path,
    probe_child: Option<&mut Command>,
) -> Result<Option<bool>> {
    if !probes::exclusive_create_probe(record_dir)? {
        return Err(Error::code(
            Code::E2003,
            format!(
                "{} does not support atomic exclusive create",
                record_dir.display()
            ),
        ));
    }
    match probe_child {
        Some(child) => {
            let ok = probes::rename_visibility_probe(record_dir, child, Duration::from_secs(30))?;
            if !ok {
                return Err(Error::code(
                    Code::E2003,
                    format!(
                        "{} does not make a rename visible to a second process",
                        record_dir.display()
                    ),
                ));
            }
            Ok(Some(true))
        }
        None => Ok(None),
    }
}

/// The highest ancestor of `path` (or `path` itself) that does not exist
/// yet: what `create_dir_all(path)` will create, and what a refusal
/// removes again. `None` when `path` exists.
/// Undo a record this init created: the ancestor it created, or, when the
/// owner's empty directory was used, what `Record::create` put inside it.
/// Called only after `Record::create` succeeded, which refused a directory
/// holding anything, so nothing of the owner's is removed.
fn clean_record(record_path: &Path, created: Option<&Path>) {
    match created {
        Some(dir) => {
            let _ = std::fs::remove_dir_all(dir);
        }
        None => {
            if let Ok(entries) = std::fs::read_dir(record_path) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let _ = if path.is_dir() {
                        std::fs::remove_dir_all(&path)
                    } else {
                        std::fs::remove_file(&path)
                    };
                }
            }
        }
    }
}

fn first_missing_ancestor(path: &Path) -> Option<std::path::PathBuf> {
    let mut missing = None;
    for p in path.ancestors() {
        // A relative path's last ancestor is the empty path, which is the
        // current directory, not something to create or remove.
        if p.as_os_str().is_empty() || p.exists() {
            break;
        }
        missing = Some(p.to_path_buf());
    }
    missing
}

/// Section 9's `project.init` permission, for `--record` and `--attach`
/// alike: the project root is a git repository.
///
/// # Errors
/// `E2009`.
fn require_git_repository(repo_root: &Path) -> Result<()> {
    if is_git_repository(repo_root) {
        return Ok(());
    }
    Err(Error::code(
        Code::E2009,
        format!(
            "{} is not a git repository (no .git); Toulmin runs alongside git",
            repo_root.display()
        ),
    ))
}

/// `tm init --record PATH`. `on_wait` is the front end's lock-wait notice
/// ([`Core::on_wait`]), set on the Core before it takes the lock.
///
/// # Errors
/// `E2009` the project root is not a git repository; `E2001` record
/// exists; `E2002` path inside repository; `E3003` a repository or record
/// path that is not UTF-8; `E2003` filesystem unsuitable;
/// `E2011` the repository already has a project file; `E2010` a malformed
/// one; `E2006` binding conflicts or config directory unwritable;
/// `Error::Io`.
pub fn init(
    cap: &OwnerCap,
    repo_root: &Path,
    record_path: &Path,
    dirs: Dirs,
    probe_child: Option<&mut Command>,
    on_wait: fn(&LockHolder, Duration),
) -> Result<(Core, Initialized)> {
    let repo_root = canonical_path(repo_root)?;
    require_git_repository(&repo_root)?;
    if let Some(existing) = ProjectFile::read(&repo_root)? {
        return Err(Error::code(
            Code::E2011,
            format!(
                "{} already belongs to project {}; use `tm init --attach`, or, if that record is gone, remove {} and run `tm init --record` again",
                repo_root.display(),
                existing.project_id,
                ProjectFile::path(&repo_root).display()
            ),
        ));
    }
    // The directories this call creates are removed again when a refusal
    // follows (E2002, E2003, the record's or the binding's write), so a
    // refused `tm init` leaves no record directory behind.
    let record_path = std::path::absolute(record_path).map_err(|e| Error::io(record_path, e))?;
    let record_path = record_path.as_path();
    let created = first_missing_ancestor(record_path);
    std::fs::create_dir_all(record_path).map_err(|e| Error::io(record_path, e))?;
    let prepared = (|| {
        let record_abs = canonical_path(record_path)?;
        if record_abs.starts_with(&repo_root) {
            return Err(Error::code(
                Code::E2002,
                format!(
                    "the record path {} is inside the repository {}",
                    record_abs.display(),
                    repo_root.display()
                ),
            ));
        }
        require_utf8(&repo_root)?;
        require_utf8(&record_abs)?;
        let rename_probe = check_record_filesystem(&record_abs, probe_child)?;
        let project_id = format!("p-{}", &random_hex()[..16]);
        let owner_id = format!("o-{}", &random_hex()[..16]);
        let at = crate::now_at();
        let record = Record::create(&record_abs, &project_id, &owner_id, &at)?;
        let binding = Binding {
            project_id: project_id.clone(),
            record: record_abs.clone(),
            repos: vec![repo_root.clone()],
        };
        // From here the record exists in a directory that was empty
        // (`Record::create` refused anything else): a binding or project
        // file that cannot be written (a read-only root) undoes it, so the
        // next `tm init` starts clean.
        let written = (|| {
            binding.write(&dirs)?;
            (ProjectFile {
                project_id: project_id.clone(),
            })
            .write(&repo_root)
            .inspect_err(|_| {
                let _ = std::fs::remove_file(dirs.binding_path(&project_id));
            })
        })();
        drop(record);
        if let Err(e) = written {
            clean_record(&record_abs, created.as_deref());
            return Err(e);
        }
        Ok((record_abs, rename_probe, project_id, owner_id))
    })();
    let (record_abs, rename_probe, project_id, owner_id) = match prepared {
        Ok(p) => p,
        Err(e) => {
            if let Some(dir) = created {
                let _ = std::fs::remove_dir_all(dir);
            }
            return Err(e);
        }
    };
    let project = Project::open(&repo_root, dirs)?;
    let mut core = Core::with_project(project, SourceKind::Cli)?;
    core.on_wait = on_wait;
    let root_hash = tm_fsfacts::hash::fingerprint_of(repo_root.to_string_lossy().as_bytes());
    let created = KnownEvent::new(
        EventType::ProjectCreated,
        &json!({
            "project_id": project_id,
            "owner_id": owner_id,
            "record_format": tm_formats::version::RECORD_FORMAT,
            "repo_root_hash": root_hash.as_str(),
        }),
    )?;
    let mut locked = core.lock(cap)?;
    let committed = locked.commit(&owner(cap), &[created])?;
    locked.release()?;
    let created_event = committed.own().first().map(|id| id.as_str().to_owned());
    Ok((
        core,
        Initialized {
            project_id,
            record: record_abs,
            created_event,
            rename_probe,
        },
    ))
}

/// `tm init --attach RECORD_PATH`: bind an existing record to this
/// checkout or machine. Writes the project file when the repository has
/// none, and adds this root to the binding; no event.
///
/// # Errors
/// `E2009` the project root is not a git repository (checked first, before
/// anything is written); `E2002` the record inside the repository; `E3003`
/// a repository or record path that is not UTF-8; `E2007` no `record.json`; `E2010` the record's
/// project ID is not of `tm init`'s form, so it would name no binding
/// (checked before anything is written); `E2004` the repository's project
/// file names another project; `E2006` a binding for the project names
/// another record; `Error::Io`.
pub fn attach(
    _cap: &OwnerCap,
    repo_root: &Path,
    record_path: &Path,
    dirs: Dirs,
) -> Result<(Core, Initialized)> {
    let repo_root = canonical_path(repo_root)?;
    require_git_repository(&repo_root)?;
    let record_abs = canonical_path(record_path)?;
    if record_abs.starts_with(&repo_root) {
        return Err(Error::code(
            Code::E2002,
            format!(
                "the record path {} is inside the repository {}",
                record_abs.display(),
                repo_root.display()
            ),
        ));
    }
    require_utf8(&repo_root)?;
    require_utf8(&record_abs)?;
    let record = Record::open(&record_abs)?;
    let project_id = record.header().project_id.clone();
    if !crate::project::is_project_id(&project_id) {
        return Err(Error::code(
            Code::E2010,
            format!(
                "the record at {} names project ID {project_id:?}, which is not `p-` and 16 lowercase hex digits",
                record_abs.display()
            ),
        ));
    }
    let project_file = match ProjectFile::read(&repo_root)? {
        Some(p) if p.project_id != project_id => {
            return Err(Error::code(
                Code::E2004,
                format!(
                    "{} belongs to project {}, but the record at {} is project {}",
                    repo_root.display(),
                    p.project_id,
                    record_abs.display(),
                    project_id
                ),
            ));
        }
        Some(_) => None,
        None => Some(ProjectFile {
            project_id: project_id.clone(),
        }),
    };
    // The binding is checked before anything is written, so a refused
    // attach (E2006) leaves no project file behind.
    let binding = match Binding::read(&dirs, &project_id)? {
        Some(mut b) => {
            if std::fs::canonicalize(&b.record).ok().as_deref() != Some(record_abs.as_path()) {
                // A bound record that is not there any more (moved, deleted)
                // is named as such, with the way out.
                let gone = !b.record.join("record.json").is_file();
                return Err(Error::code(
                    Code::E2006,
                    if gone {
                        format!(
                            "project {} is bound to {}, which holds no record now, not {}; remove the binding {} and attach again",
                            project_id,
                            b.record.display(),
                            record_abs.display(),
                            dirs.binding_path(&project_id).display()
                        )
                    } else {
                        format!(
                            "project {} is already bound to {}, not {}",
                            project_id,
                            b.record.display(),
                            record_abs.display()
                        )
                    },
                ));
            }
            if !b.repos.contains(&repo_root) {
                b.repos.push(repo_root.clone());
            }
            b
        }
        None => Binding {
            project_id: project_id.clone(),
            record: record_abs.clone(),
            repos: vec![repo_root.clone()],
        },
    };
    // The binding first: a refused binding write then leaves no project
    // file behind.
    binding.write(&dirs)?;
    if let Some(p) = project_file {
        p.write(&repo_root)?;
    }
    drop(record);
    let project = Project::open(&repo_root, dirs)?;
    let mut core = Core::with_project(project, SourceKind::Cli)?;
    index::sync(
        &mut core.index,
        &core.project.record,
        index::MainLock::NotHeld,
    )?;
    Ok((
        core,
        Initialized {
            project_id,
            record: record_abs,
            created_event: None,
            rename_probe: None,
        },
    ))
}

/// The binding and the project file carry paths as UTF-8 text (11.3), so
/// a repository or record path that is not UTF-8 is refused before
/// anything is written (`E3003`), instead of being written lossily.
fn require_utf8(path: &Path) -> Result<()> {
    if path.to_str().is_some() {
        Ok(())
    } else {
        Err(Error::code(
            Code::E3003,
            format!("{} is not a UTF-8 path", path.display()),
        ))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    /// `E2003`, filesystem unsuitable (section 9's `project.init` row; item
    /// 30a): the rename-visibility probe's child exits without renaming, so
    /// the record path does not make a rename visible to a second process.
    /// The Verification Plan's Error codes row names this test as the
    /// producer of `E2003`.
    #[test]
    fn a_record_path_whose_rename_probe_fails_is_e2003() {
        let dir = tempfile::tempdir().unwrap();
        let mut child = Command::new("false");
        let e = check_record_filesystem(dir.path(), Some(&mut child)).unwrap_err();
        assert_eq!(
            e.catalog_code(),
            Some(Code::E2003),
            "looked for E2003 from a failing probe child; got {e}"
        );
        assert!(
            e.to_string().contains("rename"),
            "the message names the rename probe; got {e}"
        );
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            0,
            "the probe removes its files"
        );
    }
}

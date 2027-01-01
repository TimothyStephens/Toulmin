//! Per-command project resolution (item 73; OQ6; 3.4).
//!
//! A project is one repository plus one record directory, bound by two
//! small files: `.toulmin/project.json` in the repository root (the project
//! ID only, committed) and the binding `<config>/projects/<project-id>.json`
//! outside it (the record path and the repository roots it serves). Both
//! are canonical JSON plus one newline (11.3's small-file form). `tm`
//! refuses to run when the IDs in the two files and in `record.json`
//! disagree (`E2004`), when either file is present but not canonical JSON
//! or not of its shape (`E2010`), or when the current repository root is not
//! in the binding (`E2005`); a bound path with no `record.json` is `E2007`, and a
//! record whose format is above this binary's opens read-only (`E2008` on
//! every write, which the Record enforces).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tm_formats::canonical;
use tm_record::Record;

use crate::{Code, Error, Result};

/// The directories a command resolves against (3.4, OQ6), built from the
/// environment by [`Dirs::from_env`] or by hand in tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    /// `<config>`: `$XDG_CONFIG_HOME/toulmin`, else `~/.config/toulmin`.
    pub config: PathBuf,
    /// The node-local cache root under which `<project-id>/<hostname>/`
    /// holds the index, the stat cache, and the parse cache (3.4).
    pub cache_root: PathBuf,
    /// This host's name, one index per host (3.4).
    pub hostname: String,
}

impl Dirs {
    /// From the environment: `XDG_CONFIG_HOME` or `HOME/.config` for the
    /// config directory; `XDG_CACHE_HOME/toulmin` when set, else
    /// `$TMPDIR/toulmin-$UID`, else `/tmp/toulmin-$UID` (3.4; `tm doctor`
    /// judges locality). Choosing the cache root creates it as the user's
    /// own 0700 directory and passes over a candidate that is another
    /// user's ([`crate::index::locate::cache_root`]).
    #[must_use]
    pub fn from_env() -> Dirs {
        let config = match absolute_dir(std::env::var_os("XDG_CONFIG_HOME")) {
            Some(x) => x.join("toulmin"),
            None => home().join(".config").join("toulmin"),
        };
        Dirs {
            config,
            cache_root: crate::index::locate::cache_root(uid()),
            hostname: hostname(),
        }
    }

    /// A self-contained layout under one directory (tests and the
    /// `index-rebuild` example).
    #[must_use]
    pub fn under(root: &Path) -> Dirs {
        Dirs {
            config: root.join("config"),
            cache_root: root.join("cache"),
            hostname: "localhost".to_owned(),
        }
    }

    /// `<config>/projects/<project-id>.json`.
    #[must_use]
    pub fn binding_path(&self, project_id: &str) -> PathBuf {
        self.config
            .join("projects")
            .join(format!("{project_id}.json"))
    }

    /// `<cache_root>/<project-id>/<hostname>/`: the index directory (3.4).
    #[must_use]
    pub fn index_dir(&self, project_id: &str) -> PathBuf {
        self.cache_root.join(project_id).join(&self.hostname)
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

/// This process's user ID, as the owner of `/proc/self`.
pub(crate) fn uid() -> u32 {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata("/proc/self").map_or(0, |m| m.uid())
}

fn hostname() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "localhost".to_owned())
}

/// True when `id` has item 73's project ID form: `p-` and 16 lowercase
/// hex digits, the form `tm init` draws. The ID names files
/// (`<config>/projects/<id>.json`, `<cache root>/<id>/`), and the
/// project file sits in the repository, so any other text is refused
/// before it reaches a path: an absolute or `..` ID would point the
/// binding outside `<config>/projects/`.
#[must_use]
pub fn is_project_id(id: &str) -> bool {
    id.len() == 18
        && id.starts_with("p-")
        && id[2..]
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn not_a_project_id(id: &str, file: &Path) -> Error {
    Error::code(
        Code::E2010,
        format!(
            "{} names project ID {id:?}, which is not `p-` and 16 lowercase hex digits",
            file.display()
        ),
    )
}

/// `.toulmin/project.json`: `{"project":1,"project_id"}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    /// The project ID.
    pub project_id: String,
}

impl ProjectFile {
    /// The file's path under a repository root.
    #[must_use]
    pub fn path(repo_root: &Path) -> PathBuf {
        repo_root.join(".toulmin").join("project.json")
    }

    /// Read it; `Ok(None)` when absent.
    ///
    /// # Errors
    /// `E2010` when it is present but malformed, its project ID included
    /// ([`is_project_id`]); `Error::Io`.
    pub fn read(repo_root: &Path) -> Result<Option<ProjectFile>> {
        let path = Self::path(repo_root);
        let Some(v) = read_small(&path)? else {
            return Ok(None);
        };
        let id = v
            .get("project_id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .filter(|_| v.get("project").and_then(Value::as_u64) == Some(1));
        match id {
            Some(id) if is_project_id(id) => Ok(Some(ProjectFile {
                project_id: id.to_owned(),
            })),
            Some(id) => Err(not_a_project_id(id, &path)),
            None => Err(Error::code(
                Code::E2010,
                format!("{} is not a project file", path.display()),
            )),
        }
    }

    /// Write it (creating `.toulmin/`).
    ///
    /// # Errors
    /// `Error::Io`.
    pub fn write(&self, repo_root: &Path) -> Result<()> {
        let path = Self::path(repo_root);
        write_small(&path, &json!({"project": 1, "project_id": self.project_id}))
    }
}

/// The binding `<config>/projects/<project-id>.json`:
/// `{"binding":1,"project_id","record","repos"}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// The project ID.
    pub project_id: String,
    /// The absolute record path.
    pub record: PathBuf,
    /// The absolute repository roots this binding serves.
    pub repos: Vec<PathBuf>,
}

impl Binding {
    /// Read the binding for `project_id`; `Ok(None)` when absent.
    ///
    /// # Errors
    /// `E2010` when `project_id`, or the binding's own, is not a project
    /// ID ([`is_project_id`]), or the binding is present but malformed;
    /// `Error::Io`.
    pub fn read(dirs: &Dirs, project_id: &str) -> Result<Option<Binding>> {
        if !is_project_id(project_id) {
            return Err(Error::code(
                Code::E2010,
                format!(
                    "project ID {project_id:?} is not `p-` and 16 lowercase hex digits, so it names no binding"
                ),
            ));
        }
        let path = dirs.binding_path(project_id);
        let Some(v) = read_small(&path)? else {
            return Ok(None);
        };
        let bad = || Error::code(Code::E2010, format!("{} is not a binding", path.display()));
        if v.get("binding").and_then(Value::as_u64) != Some(1) {
            return Err(bad());
        }
        let id = v
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(bad)?;
        if !is_project_id(id) {
            return Err(not_a_project_id(id, &path));
        }
        let record = v.get("record").and_then(Value::as_str).ok_or_else(bad)?;
        let repos = v
            .get("repos")
            .and_then(Value::as_array)
            .ok_or_else(bad)?
            .iter()
            .map(|r| r.as_str().map(PathBuf::from).ok_or_else(bad))
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(Binding {
            project_id: id.to_owned(),
            record: PathBuf::from(record),
            repos,
        }))
    }

    /// Write the binding (creating `<config>/projects/`).
    ///
    /// # Errors
    /// `E2006` when the config directory cannot be created or written.
    pub fn write(&self, dirs: &Dirs) -> Result<()> {
        let path = dirs.binding_path(&self.project_id);
        let repos: Vec<String> = self
            .repos
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        write_small(
            &path,
            &json!({
                "binding": 1,
                "project_id": self.project_id,
                "record": self.record.to_string_lossy(),
                "repos": repos,
            }),
        )
        .map_err(|e| match e {
            Error::Io { path, source } => Error::code(
                Code::E2006,
                format!("cannot write the binding {}: {source}", path.display()),
            ),
            other => other,
        })
    }
}

fn read_small(path: &Path) -> Result<Option<Value>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(canonical::parse_bytes(&bytes).map_err(|e| {
            Error::code(
                Code::E2010,
                format!("{} is not canonical JSON: {e}", path.display()),
            )
        })?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// An environment variable's directory when it is set and absolute: the
/// base directory specification says a relative `XDG_*` path is invalid
/// and to be ignored, and `TMPDIR` is read the same way.
pub(crate) fn absolute_dir(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|p| p.is_absolute())
}

fn write_small(path: &Path, value: &Value) -> Result<()> {
    use std::io::Write as _;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    let mut text = canonical::canonical(value)?;
    text.push('\n');
    // A fresh name and an exclusive create: a symbolic link planted at a
    // fixed temporary name would otherwise have its target truncated and
    // replaced. The rename replaces a link at `path` rather than following
    // it.
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", tm_fsfacts::racy::random_hex()));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| Error::io(&tmp, e))?;
    let written = (|| {
        f.write_all(text.as_bytes())
            .map_err(|e| Error::io(&tmp, e))?;
        f.sync_all().map_err(|e| Error::io(&tmp, e))?;
        std::fs::rename(&tmp, path).map_err(|e| Error::io(path, e))?;
        // The rename is durable only once the directory is.
        if let Some(parent) = path.parent() {
            std::fs::File::open(parent)
                .and_then(|d| d.sync_all())
                .map_err(|e| Error::io(parent, e))?;
        }
        Ok(())
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// Absolute, symlink-free form of a path that exists.
pub(crate) fn canonical_path(path: &Path) -> Result<PathBuf> {
    std::fs::canonicalize(path).map_err(|e| Error::io(path, e))
}

/// Walk up from `start` to the first directory holding
/// `.toulmin/project.json`.
#[must_use]
pub fn find_repo_root(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start.to_path_buf());
    while let Some(d) = dir {
        if ProjectFile::path(&d).is_file() {
            return Some(d);
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    None
}

/// An open project: the repository, its ID, and the record directory.
#[derive(Debug)]
#[allow(
    clippy::struct_field_names,
    reason = "`project_id` is the key of project.json and the binding (item 73)"
)]
pub struct Project {
    /// The repository root, canonical.
    pub repo_root: PathBuf,
    /// The project ID.
    pub project_id: String,
    /// The open record.
    pub record: Record,
    /// The directories in use.
    pub dirs: Dirs,
}

impl Project {
    /// Resolve and open the project at `repo_root` (item 73).
    ///
    /// # Errors
    /// `E2004` when `.toulmin/project.json` or the binding is missing or
    /// the IDs disagree; `E2010` when either is malformed; `E2005` when the repository root is not in the
    /// binding; `E2007` when the bound path has no `record.json`;
    /// `E2103` on a malformed record header; `Error::Io`.
    pub fn open(repo_root: &Path, dirs: Dirs) -> Result<Project> {
        let repo_root = canonical_path(repo_root)?;
        let project = ProjectFile::read(&repo_root)?.ok_or_else(|| {
            Error::code(
                Code::E2004,
                format!(
                    "no .toulmin/project.json under {}: run `tm init` from the repository root",
                    repo_root.display()
                ),
            )
        })?;
        let binding = Binding::read(&dirs, &project.project_id)?.ok_or_else(|| {
            Error::code(
                Code::E2004,
                format!(
                    "no binding for project {} under {}: run `tm init --attach RECORD_PATH` from the repository root",
                    project.project_id,
                    dirs.config.join("projects").display()
                ),
            )
        })?;
        if binding.project_id != project.project_id {
            return Err(Error::code(
                Code::E2004,
                format!(
                    "project.json names {} but its binding names {}",
                    project.project_id, binding.project_id
                ),
            ));
        }
        let bound = binding
            .repos
            .iter()
            .any(|r| std::fs::canonicalize(r).is_ok_and(|c| c == repo_root));
        if !bound {
            return Err(Error::code(
                Code::E2005,
                format!(
                    "{} is not a repository root the binding for {} serves: run `tm init --attach {}` from the repository root",
                    repo_root.display(),
                    project.project_id,
                    binding.record.display()
                ),
            ));
        }
        let record = Record::open(&binding.record)?;
        if record.header().project_id != project.project_id {
            return Err(Error::code(
                Code::E2004,
                format!(
                    "the record at {} is project {}, not {}",
                    binding.record.display(),
                    record.header().project_id,
                    project.project_id
                ),
            ));
        }
        Ok(Project {
            repo_root,
            project_id: project.project_id,
            record,
            dirs,
        })
    }

    /// The directory holding `index.sqlite` and the parse cache (3.4).
    #[must_use]
    pub fn index_dir(&self) -> PathBuf {
        self.dirs.index_dir(&self.project_id)
    }

    /// `index.sqlite`.
    #[must_use]
    pub fn index_path(&self) -> PathBuf {
        self.index_dir().join("index.sqlite")
    }

    /// `parse-cache/` beside the index (item 76).
    #[must_use]
    pub fn parse_cache_dir(&self) -> PathBuf {
        self.index_dir().join("parse-cache")
    }

    /// The absolute path of a repository-relative path, for naming it.
    #[must_use]
    pub fn abs(&self, rel: &str) -> PathBuf {
        self.repo_root.join(rel)
    }

    /// [`Project::abs`] for a read of the path's bytes: the path, with
    /// every link resolved, must still be inside the repository, so a
    /// registered file replaced by a link to the outside is `E3001` at
    /// every later read and not only at registration. A path that does
    /// not exist is returned as is (the caller reports it missing).
    ///
    /// # Errors
    /// `E3001` when the resolved path is outside the repository. A path
    /// that cannot be resolved (absent, a parent that is a file, no
    /// permission) is returned as is: the read that follows reports it.
    pub fn abs_inside(&self, rel: &str) -> Result<PathBuf> {
        let joined = self.repo_root.join(rel);
        match std::fs::canonicalize(&joined) {
            Ok(full) if !full.starts_with(&self.repo_root) => Err(Error::code(
                Code::E3001,
                format!(
                    "{rel} resolves to {}, outside the repository {}",
                    full.display(),
                    self.repo_root.display()
                ),
            )),
            _ => Ok(joined),
        }
    }

    /// [`Project::abs_inside`] as an option: `None` for a path that
    /// resolves outside the repository, for a caller that has another
    /// source for the bytes (the kept copy).
    #[must_use]
    pub fn abs_if_inside(&self, rel: &str) -> Option<PathBuf> {
        self.abs_inside(rel).ok()
    }

    /// The repository-relative, `/`-separated form of a path inside the
    /// project, given relative to the repository root or to `cwd`, or
    /// absolute.
    ///
    /// # Errors
    /// `E3001` when the path is not inside the repository (or does not
    /// exist, so it cannot be resolved).
    pub fn relative(&self, path: &Path, cwd: Option<&Path>) -> Result<String> {
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else if let Some(cwd) = cwd {
            cwd.join(path)
        } else {
            self.repo_root.join(path)
        };
        let full = if let Ok(p) = std::fs::canonicalize(&joined) {
            p
        } else {
            // A path that does not exist yet: resolve its parent.
            let parent = joined.parent().unwrap_or(&joined);
            let name = joined.file_name();
            match (std::fs::canonicalize(parent), name) {
                (Ok(p), Some(n)) => p.join(n),
                _ => {
                    return Err(Error::code(
                        Code::E3001,
                        format!("{} is not inside the project", path.display()),
                    ));
                }
            }
        };
        let rel = full.strip_prefix(&self.repo_root).map_err(|_| {
            Error::code(
                Code::E3001,
                format!(
                    "{} is outside the repository {}",
                    path.display(),
                    self.repo_root.display()
                ),
            )
        })?;
        let text = rel
            .to_str()
            .ok_or_else(|| Error::code(Code::E3003, format!("{} is not UTF-8", rel.display())))?;
        if text.is_empty() {
            return Err(Error::code(
                Code::E3001,
                "the repository root itself is not a file path",
            ));
        }
        Ok(text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_or_empty_directory_variable_is_ignored() {
        let dir = |s: &str| absolute_dir(Some(std::ffi::OsString::from(s)));
        assert_eq!(dir("/abs/path"), Some(PathBuf::from("/abs/path")));
        assert_eq!(dir("relative/path"), None);
        assert_eq!(dir(""), None);
        assert_eq!(absolute_dir(None), None);
    }

    /// A symbolic link at the file's path is replaced, not followed, and
    /// no temporary file is left behind.
    #[test]
    fn write_small_replaces_a_link_and_leaves_no_temporary() {
        let tmp = tempfile::tempdir().unwrap();
        let victim = tmp.path().join("victim");
        std::fs::write(&victim, "keep me").unwrap();
        let target = tmp.path().join("sub").join("project.json");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&victim, &target).unwrap();
        write_small(&target, &json!({"a": 1})).unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep me");
        assert!(!std::fs::symlink_metadata(&target).unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "{\"a\":1}\n");
        let left: Vec<_> = std::fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["project.json"], "{left:?}");
    }

    #[test]
    fn project_and_binding_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        assert!(ProjectFile::read(&repo).unwrap().is_none());
        ProjectFile {
            project_id: "p-0123456789abcdef".into(),
        }
        .write(&repo)
        .unwrap();
        assert_eq!(
            ProjectFile::read(&repo).unwrap().unwrap().project_id,
            "p-0123456789abcdef"
        );
        assert_eq!(find_repo_root(&repo.join("a/b")), Some(repo.clone()));
        let b = Binding {
            project_id: "p-0123456789abcdef".into(),
            record: tmp.path().join("rec"),
            repos: vec![repo.clone()],
        };
        b.write(&dirs).unwrap();
        assert_eq!(Binding::read(&dirs, "p-0123456789abcdef").unwrap(), Some(b));
        assert!(
            Binding::read(&dirs, "p-00000000000000aa")
                .unwrap()
                .is_none()
        );
        // The record is missing: E2007 from the Record.
        let e = Project::open(&repo, dirs.clone()).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2007));
        // A root the binding does not serve: E2005.
        let other = tmp.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        ProjectFile {
            project_id: "p-0123456789abcdef".into(),
        }
        .write(&other)
        .unwrap();
        let e = Project::open(&other, dirs.clone()).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2005));
        // No project file: E2004.
        let bare = tmp.path().join("bare");
        std::fs::create_dir_all(&bare).unwrap();
        let e = Project::open(&bare, dirs.clone()).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2004));
        // A project file present but malformed: E2010, not E2004.
        let broken = tmp.path().join("broken");
        std::fs::create_dir_all(broken.join(".toulmin")).unwrap();
        std::fs::write(ProjectFile::path(&broken), "{\"project\":2}\n").unwrap();
        let e = Project::open(&broken, dirs.clone()).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2010));
        std::fs::write(ProjectFile::path(&broken), "not json").unwrap();
        let e = Project::open(&broken, dirs.clone()).unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2010));
        // A binding present but malformed: E2010.
        std::fs::write(dirs.binding_path("p-00000000000000bb"), "{\"binding\":1}\n").unwrap();
        let e = Binding::read(&dirs, "p-00000000000000bb").unwrap_err();
        assert_eq!(e.catalog_code(), Some(Code::E2010));
    }

    /// Opening a project makes the cache root the user's own 0700
    /// directory: a root that is not a directory is refused with `E2003`,
    /// and an open root of this user's is tightened to 0700.
    #[test]
    fn opening_a_project_refuses_an_unusable_cache_root_and_tightens_an_open_one() {
        use std::os::unix::fs::PermissionsExt as _;
        let f = crate::testutil::Fixture::init();
        let cache = f.tmp.path().join("cache");
        let real = f.tmp.path().join("real-cache");
        std::fs::rename(&cache, &real).unwrap();
        std::fs::write(&cache, b"not a directory").unwrap();
        let open = || {
            crate::Core::open(
                &f.repo,
                Dirs::under(f.tmp.path()),
                tm_formats::envelope::SourceKind::Cli,
            )
        };
        let e = open()
            .err()
            .unwrap_or_else(|| panic!("a file as the cache root opened"));
        assert!(
            e.catalog_code() == Some(Code::E2003) && e.to_string().contains("not a directory"),
            "{e}"
        );
        std::fs::remove_file(&cache).unwrap();
        std::fs::rename(&real, &cache).unwrap();
        std::fs::set_permissions(&cache, std::fs::Permissions::from_mode(0o755)).unwrap();
        open().unwrap_or_else(|e| panic!("{e}"));
        let mode = std::fs::metadata(&cache).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }

    /// A project ID not of item 73's form is refused with `E2010` before
    /// it names a file: in the project file (an absolute path or `..`
    /// would point the binding outside `<config>/projects/`), as the
    /// argument to `Binding::read`, and inside a binding.
    #[test]
    fn a_project_id_not_of_the_init_form_is_e2010_before_it_names_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(tmp.path());
        let repo = tmp.path().join("repo");
        std::fs::create_dir_all(repo.join(".toulmin")).unwrap();
        for id in [
            "/tmp/elsewhere",
            "../../x",
            "p-1",
            "p-0123456789ABCDEF",
            "p-0123456789abcdef0",
        ] {
            assert!(!is_project_id(id), "{id:?}");
            ProjectFile {
                project_id: id.to_owned(),
            }
            .write(&repo)
            .unwrap();
            for e in [
                ProjectFile::read(&repo).unwrap_err(),
                Project::open(&repo, dirs.clone()).unwrap_err(),
            ] {
                assert!(
                    e.catalog_code() == Some(Code::E2010)
                        && e.to_string().contains("16 lowercase hex digits"),
                    "{id:?}: {e}"
                );
            }
            let e = Binding::read(&dirs, id).unwrap_err();
            assert!(
                e.catalog_code() == Some(Code::E2010) && e.to_string().contains("names no binding"),
                "{id:?}: {e}"
            );
        }
        let good = "p-0123456789abcdef";
        assert!(is_project_id(good));
        std::fs::create_dir_all(dirs.config.join("projects")).unwrap();
        let mut text = canonical::canonical(
            &json!({"binding": 1, "project_id": "../x", "record": "/r", "repos": []}),
        )
        .unwrap();
        text.push('\n');
        std::fs::write(dirs.binding_path(good), text).unwrap();
        let e = Binding::read(&dirs, good).unwrap_err();
        assert!(
            e.catalog_code() == Some(Code::E2010)
                && e.to_string().contains("16 lowercase hex digits"),
            "{e}"
        );
    }
}

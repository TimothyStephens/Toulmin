//! End to end over `fixtures/` with `assert_cmd` (item 86): one test per
//! command in item 83 that has a reachable gate A path, one per exit code,
//! and the CLI half of the G9 parity test: every `tm-data` entry of the
//! static view against the verb's `--json` for the same query and
//! parameters (11.20). Every test links DuckDB through the binary, so the
//! suite runs on the host.
//!
//! Every command the user docs show (`docs/user/getting-started.md`,
//! `docs/user/claims.md`) is run here or by `scripts/ci/smoke.sh`; the
//! fixture project is built with the same commands the docs show.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::many_single_char_names,
    clippy::doc_markdown,
    reason = "a test harness: panics report what was looked for"
)]

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use assert_cmd::Command;
use serde_json::{Value, json};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures");

/// One project: a repository under a temporary directory, with its record,
/// config, and cache beside it, so every `tm` resolves them through the
/// environment the test sets.
struct Project {
    tmp: tempfile::TempDir,
    repo: PathBuf,
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

impl Project {
    /// A repository holding a copy of the fixture, with `.git`, not yet
    /// initialized.
    fn empty() -> Project {
        let tmp = tempfile::tempdir().unwrap();
        let repo = tmp.path().join("repo");
        copy_tree(Path::new(FIXTURES), &repo);
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        for d in ["home", "config", "cache"] {
            std::fs::create_dir_all(tmp.path().join(d)).unwrap();
        }
        Project { tmp, repo }
    }

    /// After `tm init --record`.
    fn initialized() -> Project {
        let p = Project::empty();
        let record = p.tmp.path().join("record");
        p.ok(&["init", "--record", record.to_str().unwrap()]);
        p
    }

    /// The fixture project (item 82a): the five files registered in order,
    /// the three parse specs, the panels, the report, and the ten claims,
    /// each through the command the user docs show. Each add keeps the
    /// versions it cites (7.1: an owner claim's add is its first
    /// promotion), so `F1@v1` to `F5@v1` are kept afterwards.
    fn fixture() -> Project {
        Project::fixture_after(|_| {})
    }

    /// [`Project::fixture`] with `setup` run between the report's
    /// registration and the ten adds: a test that needs a cited version
    /// without kept bytes keeps its fingerprint only there, the owner's
    /// choice an add does not override (5.6).
    fn fixture_after(setup: impl FnOnce(&Project)) -> Project {
        let p = Project::initialized();
        p.ok(&[
            "file",
            "register",
            "de.tsv",
            "--title",
            "Differential expression, cold stress",
            "--description",
            "Per-gene log2 fold change, adjusted p-value, and base mean",
            "--source",
            "fixture",
        ]);
        p.ok(&[
            "file",
            "register",
            "samples.tsv",
            "--title",
            "Sample sheet",
            "--description",
            "Six samples, two conditions, three batches",
        ]);
        p.ok(&[
            "file",
            "register",
            "counts.tsv",
            "--title",
            "Raw counts",
            "--description",
            "Integer counts per gene and sample",
        ]);
        p.ok(&[
            "file",
            "register",
            "figure.pdf",
            "--title",
            "Figure 1",
            "--description",
            "Two pages of plots",
        ]);
        p.ok(&[
            "file",
            "register",
            "figure.png",
            "--title",
            "Figure 1 panels",
            "--description",
            "Panels A and B",
        ]);
        p.ok(&[
            "table",
            "spec",
            "de.tsv",
            "--key",
            "gene_id",
            "--types",
            "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
            "--missing",
            "padj:NA",
        ]);
        p.ok(&[
            "table",
            "spec",
            "samples.tsv",
            "--key",
            "condition,batch",
            "--types",
            "sample_id:str,condition:str,batch:int",
        ]);
        p.ok(&[
            "table",
            "spec",
            "counts.tsv",
            "--key",
            "gene_id",
            "--types",
            "gene_id:str,S1:int,S2:int,S3:int,S4:int,S5:int,S6:int",
        ]);
        p.ok(&["file", "panels", "F5", "A", "B"]);
        p.ok(&["report", "add", "report.md"]);
        setup(&p);
        for n in 1..=10 {
            let args = p.claim_args(n);
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut full = vec!["claim", "add"];
            full.extend(refs);
            p.ok(&full);
        }
        p
    }

    /// `claims/<n>/args.txt`, one argument per line (item 82a), the
    /// `--steps` and `--assert` files named under their claim directory.
    fn claim_args(&self, n: u32) -> Vec<String> {
        let dir = format!("claims/{n}");
        let text = std::fs::read_to_string(self.repo.join(&dir).join("args.txt")).unwrap();
        let mut out = Vec::new();
        let mut prev = "";
        for line in text.lines() {
            let v = if matches!(prev, "--steps" | "--assert") {
                format!("{dir}/{line}")
            } else {
                line.to_owned()
            };
            out.push(v);
            prev = line;
        }
        out
    }

    /// A `tm` command in the repository with the test's environment.
    fn tm(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_tm"));
        c.current_dir(&self.repo)
            .env("HOME", self.tmp.path().join("home"))
            .env("XDG_CONFIG_HOME", self.tmp.path().join("config"))
            .env("XDG_CACHE_HOME", self.tmp.path().join("cache"))
            .env_remove("AGENTBOX_SESSION")
            .env_remove("AGENTBOX_AGENT")
            .env_remove("CLAUDECODE");
        c
    }

    /// [`Project::tm`] as a `std::process::Command`, for a test that pipes
    /// the child's standard streams itself.
    fn tm_std(&self) -> std::process::Command {
        let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_tm"));
        c.current_dir(&self.repo)
            .env("HOME", self.tmp.path().join("home"))
            .env("XDG_CONFIG_HOME", self.tmp.path().join("config"))
            .env("XDG_CACHE_HOME", self.tmp.path().join("cache"))
            .env_remove("AGENTBOX_SESSION")
            .env_remove("AGENTBOX_AGENT")
            .env_remove("CLAUDECODE");
        c
    }

    /// Run and require success; the standard output. A failure prints the
    /// command, its exit code, its standard error, and the start of its
    /// standard output, so a host run reads without the source.
    fn ok(&self, args: &[&str]) -> String {
        let out = self.tm().args(args).output().unwrap();
        assert!(
            out.status.success(),
            "looked for exit 0 from `tm {}`; got exit {} with stderr: {}\nstdout: {}",
            args.join(" "),
            out.status
                .code()
                .map_or("none (signal)".to_owned(), |c| c.to_string()),
            String::from_utf8_lossy(&out.stderr).trim_end(),
            excerpt(&String::from_utf8_lossy(&out.stdout))
        );
        String::from_utf8(out.stdout).unwrap()
    }

    /// Run with `--json` and require success; the parsed output.
    fn json(&self, args: &[&str]) -> Value {
        let mut full = args.to_vec();
        full.push("--json");
        let text = self.ok(&full);
        serde_json::from_str(&text).unwrap_or_else(|e| {
            panic!(
                "looked for JSON from tm {}; got {e}: {}",
                full.join(" "),
                excerpt(&text)
            )
        })
    }

    /// Run with `--json`, require failure, and return the exit code and the
    /// 11.12 error object printed on standard output.
    fn refused(&self, args: &[&str]) -> (i32, Value) {
        let mut full = args.to_vec();
        full.push("--json");
        let out = self.tm().args(&full).output().unwrap();
        assert!(
            !out.status.success(),
            "looked for a refusal from tm {}; it exited 0 with {}",
            full.join(" "),
            excerpt(&String::from_utf8_lossy(&out.stdout))
        );
        let text = String::from_utf8_lossy(&out.stdout);
        let obj: Value = serde_json::from_str(&text).unwrap_or_else(|_| {
            panic!(
                "looked for the 11.12 error object on stdout from `tm {}`; got exit {} with stdout: {}\nstderr: {}",
                full.join(" "),
                out.status
                    .code()
                    .map_or("none (signal)".to_owned(), |c| c.to_string()),
                excerpt(&text),
                String::from_utf8_lossy(&out.stderr).trim_end()
            )
        });
        (out.status.code().unwrap_or(-1), obj)
    }

    /// The code of a refusal, asserting exit 1.
    fn code(&self, args: &[&str]) -> String {
        let (exit, obj) = self.refused(args);
        assert_eq!(
            exit,
            1,
            "looked for exit 1 (a catalog error) from tm {}; got {exit} with {obj}",
            args.join(" ")
        );
        obj["code"].as_str().unwrap().to_owned()
    }
}

/// A short excerpt of a text for a failure message.
fn excerpt(text: &str) -> String {
    let t: String = text.chars().take(240).collect();
    if t.len() < text.len() {
        format!("{t}...")
    } else {
        t
    }
}

/// The parse-cache file of a registered table (item 48: under the file's
/// fingerprint, named by the spec's), found by hashing the file on disk.
fn cache_file(p: &Project, table: &str) -> PathBuf {
    let fingerprint = sha256_hex(&p.repo.join(table));
    let mut found: Vec<PathBuf> = walk(&p.tmp.path().join("cache"))
        .into_iter()
        .filter(|f| {
            f.extension().is_some_and(|e| e == "parquet")
                && f.parent()
                    .and_then(Path::file_name)
                    .is_some_and(|n| n == fingerprint.as_str())
        })
        .collect();
    assert_eq!(
        found.len(),
        1,
        "looked for one parse-cache file for {table}; got {found:?}"
    );
    found.pop().unwrap()
}

/// The fixture project built once for the read-only tests (its temporary
/// directory lives for the whole test process).
fn shared() -> &'static Project {
    static SHARED: OnceLock<Project> = OnceLock::new();
    SHARED.get_or_init(Project::fixture)
}

/// True when the tests run as root, whom directory modes do not stop: the
/// process's uid, read from `/proc/self` (false where there is no procfs,
/// so the modes are then required to hold).
fn running_as_root() -> bool {
    use std::os::unix::fs::MetadataExt as _;
    std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

/// A page's `tm-data` block.
/// The page with its HTML character references decoded, so a test looks for
/// text rather than for the template engine's spelling of an escape.
fn html_decoded(html: &str) -> String {
    html.replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&lt;", "<")
        .replace("&#60;", "<")
        .replace("&gt;", ">")
        .replace("&#62;", ">")
        .replace("&amp;", "&")
        .replace("&#38;", "&")
}

/// `html` past any leading whitespace and tags: the first text after the
/// markup.
fn text_after_markup(html: &str) -> &str {
    let mut rest = html.trim_start();
    while let Some(tag) = rest.strip_prefix('<') {
        let Some(end) = tag.find('>') else {
            break;
        };
        rest = tag[end + 1..].trim_start();
    }
    rest
}

/// Up to `radius` characters of `text` on each side of the first `needle`,
/// or the opening of `text` when it is absent.
fn around(text: &str, needle: &str, radius: usize) -> String {
    let Some(i) = text.find(needle) else {
        return format!("(no {needle:?} on the page) {}", excerpt(text));
    };
    let start = text[..i]
        .char_indices()
        .rev()
        .nth(radius.saturating_sub(1))
        .map_or(0, |(j, _)| j);
    let end = text[i..]
        .char_indices()
        .nth(radius + needle.len())
        .map_or(text.len(), |(j, _)| i + j);
    text[start..end].to_owned()
}

fn tm_data(html: &str) -> Vec<Value> {
    let marker = "id=\"tm-data\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = start + html[start..].find("</script>").unwrap();
    serde_json::from_str(&html[start..end]).unwrap()
}

/// A page's `tm-review` block.
fn tm_review(html: &str) -> Value {
    let marker = "id=\"tm-review\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = start + html[start..].find("</script>").unwrap();
    serde_json::from_str(&html[start..end]).unwrap()
}

// ------------------------------------------------------------------ init

#[test]
fn init_creates_the_record_and_refuses_a_second_init_and_a_non_repository() {
    let p = Project::empty();
    let record = p.tmp.path().join("record");
    let v = p.json(&["init", "--record", record.to_str().unwrap()]);
    assert!(
        v["project_id"].as_str().unwrap().starts_with("p-"),
        "looked for a p- project id; got {v}"
    );
    assert_eq!(
        v["rename_probe"], true,
        "the rename probe ran with tm as its child; {v}"
    );
    assert!(p.repo.join(".toulmin/project.json").is_file());
    assert_eq!(
        p.code(&["init", "--record", record.to_str().unwrap()]),
        "E2011"
    );
    let other = p.tmp.path().join("record2");
    assert_eq!(
        p.code(&["init", "--record", other.to_str().unwrap()]),
        "E2011"
    );

    // Not a git repository: E2009.
    let bare = Project::empty();
    std::fs::remove_dir_all(bare.repo.join(".git")).unwrap();
    let rec = bare.tmp.path().join("record");
    assert_eq!(
        bare.code(&["init", "--record", rec.to_str().unwrap()]),
        "E2009"
    );

    // A record path inside the repository: E2002.
    let inside = Project::empty();
    let rec = inside.repo.join("record");
    assert_eq!(
        inside.code(&["init", "--record", rec.to_str().unwrap()]),
        "E2002"
    );

    // A config directory that cannot be written: the binding fails, E2006.
    // Root alone is exempt, since no directory mode stops it; for anyone
    // else the mode must hold.
    if running_as_root() {
        eprintln!(
            "skipped: running as root, whom no directory mode keeps out of the config directory"
        );
        return;
    }
    let unwritable = Project::empty();
    let config = unwritable.tmp.path().join("config");
    let mut perms = std::fs::metadata(&config).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o500);
    std::fs::set_permissions(&config, perms).unwrap();
    assert!(
        std::fs::write(config.join("probe"), "x").is_err(),
        "mode 0500 keeps this user from writing in the config directory"
    );
    let rec = unwritable.tmp.path().join("record");
    assert_eq!(
        unwritable.code(&["init", "--record", rec.to_str().unwrap()]),
        "E2006"
    );
    let mut perms = std::fs::metadata(&config).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o700);
    std::fs::set_permissions(&config, perms).unwrap();
}

#[test]
fn init_attach_binds_a_second_checkout_to_the_record() {
    let p = Project::initialized();
    let record = p.tmp.path().join("record");
    let second = p.tmp.path().join("repo2");
    copy_tree(&p.repo, &second);
    // The second checkout carries the project file from the copy; attach
    // adds its root to the binding.
    let out = p
        .tm()
        .current_dir(&second)
        .args(["init", "--attach", record.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(v["created_event"].is_null(), "attach writes no event; {v}");
    let out = p
        .tm()
        .current_dir(&second)
        .args(["file", "list", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "the attached checkout opens the project: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // A fresh checkout with no project file and no attach: E2004 says to run tm init.
    let third = p.tmp.path().join("repo3");
    std::fs::create_dir_all(third.join(".git")).unwrap();
    let out = p
        .tm()
        .current_dir(&third)
        .args(["file", "list", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["code"], "E2004", "{v}");
    assert_eq!(out.status.code(), Some(1));
}

/// Full review row 79: a usage error is exit 2 even where no project
/// opens: `--start`/`--limit` with a keyed handle is refused before the
/// project is looked for, not reported as E2004 (exit 1).
#[test]
fn a_range_flag_with_a_keyed_handle_is_usage_before_the_project_opens() {
    let p = Project::empty();
    for verb in [["file", "rows"], ["table", "preview"]] {
        let out = p
            .tm()
            .args(verb)
            .args(["F1@v1#gene=TP53", "--limit", "3"])
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{verb:?}: {stderr}");
        assert!(stderr.contains("neither applies"), "{verb:?}: {stderr}");
    }
}

/// `E2002` (the record path inside the repository): the refused `tm init`
/// leaves no record directory behind, however deep the path it was asked
/// to create.
#[test]
fn init_record_inside_the_repository_is_e2002_and_leaves_no_directory() {
    let p = Project::empty();
    let inside = p.repo.join("records").join("deep").join("rec");
    for path in [inside.to_str().unwrap(), "records/deep/rec", "records"] {
        let (exit, v) = p.refused(&["init", "--record", path]);
        assert_eq!(
            (exit, v["code"].as_str()),
            (1, Some("E2002")),
            "{path}: {v}"
        );
        assert!(
            !p.repo.join("records").exists(),
            "{path}: the directories the refused init created are removed again"
        );
    }
    assert!(!p.repo.join(".toulmin").exists());
}

/// `tm ... | head`: the reader closes the pipe before the output is
/// written; `tm` neither panics nor reports it, and its exit code is the
/// command's own.
#[test]
fn a_closed_standard_output_is_not_a_panic() {
    let p = Project::initialized();
    let mut child = p
        .tm_std()
        .args(["settings", "show", "--json"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let out = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "stderr: {stderr}");
    assert!(
        !stderr.contains("panicked") && !stderr.contains("Broken pipe"),
        "stderr: {stderr}"
    );
}

/// `--checksums` needs the hash the registration computes: with
/// `--defer-hash` it is a usage fault (exit 2), not a list silently
/// ignored.
#[test]
fn checksums_with_defer_hash_is_a_usage_fault() {
    let p = Project::initialized();
    let list = p.tmp.path().join("sums.txt");
    std::fs::write(&list, "d41d8cd98f00b204e9800998ecf8427e  de.tsv\n").unwrap();
    let out = p
        .tm()
        .args([
            "file",
            "register",
            "de.tsv",
            "--title",
            "t",
            "--description",
            "d",
            "--defer-hash",
            "--checksums",
            list.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("--defer-hash") && stderr.contains("--checksums"),
        "{stderr}"
    );
}

/// M14 (p8-prep review; section 9's `project.init` permission, "the
/// project root is a git repository"): `tm init --attach` in a directory
/// without `.git` is `E2009`, as `tm init --record` is, and writes neither
/// a project file nor the directory's root into the binding.
#[test]
fn init_attach_refuses_a_directory_without_git_and_writes_nothing() {
    let p = Project::initialized();
    let record = p.tmp.path().join("record");
    let bindings = p.tmp.path().join("config/toulmin/projects");
    let binding_files = |dir: &Path| -> Vec<(PathBuf, String)> {
        let mut v: Vec<(PathBuf, String)> = walk(dir)
            .into_iter()
            .map(|f| {
                let text = std::fs::read_to_string(&f).unwrap();
                (f, text)
            })
            .collect();
        v.sort();
        v
    };
    let before = binding_files(&bindings);
    assert_eq!(before.len(), 1, "one binding after tm init; got {before:?}");
    let bare = p.tmp.path().join("no-git");
    std::fs::create_dir_all(&bare).unwrap();
    let out = p
        .tm()
        .current_dir(&bare)
        .args(["init", "--attach", record.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| {
        panic!(
            "looked for the error object; got stdout {} and stderr {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    assert_eq!(
        (out.status.code(), v["code"].as_str()),
        (Some(1), Some("E2009")),
        "looked for E2009 from tm init --attach without .git; got {v}"
    );
    assert!(
        !bare.join(".toulmin").exists(),
        "no project file is written in the refused directory"
    );
    assert_eq!(
        binding_files(&bindings),
        before,
        "the binding is unchanged by the refused attach"
    );
}

/// `E2001` (section 9's `project.init`; `Record::create`'s two refusals):
/// `tm init --record` on a directory that already holds a record (one a
/// first repository's `tm init` created) and on a directory that is not
/// empty each exits 1 with `E2001`, its message naming which, and writes
/// nothing: the directory's entries and bytes are unchanged, and the
/// second repository gets no project file, its config directory no
/// binding, and its cache directory no index. The cache directory may hold
/// the empty cache root `toulmin`, which `tm` creates when it resolves its
/// directories, before `tm init` runs, to judge the root's filesystem (3.4).
#[test]
fn init_record_on_a_directory_holding_a_record_or_not_empty_is_e2001_and_writes_nothing() {
    fn tree(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.extend(tree(&path));
                out.push((path, None));
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.push((path, Some(bytes)));
            }
        }
        out.sort();
        out
    }
    fn names(tree: &[(PathBuf, Option<Vec<u8>>)]) -> Vec<&Path> {
        tree.iter().map(|(p, _)| p.as_path()).collect()
    }

    let first = Project::initialized();
    let holds_a_record = first.tmp.path().join("record");
    assert!(holds_a_record.join("record.json").is_file());
    let p = Project::empty();
    let not_empty = p.tmp.path().join("not-empty");
    std::fs::create_dir_all(&not_empty).unwrap();
    std::fs::write(not_empty.join("notes.txt"), "the owner's notes\n").unwrap();
    let config = p.tmp.path().join("config");
    let cache = p.tmp.path().join("cache");

    for (dir, says) in [
        (&holds_a_record, "record exists at"),
        (&not_empty, "exists and is not empty"),
    ] {
        let before = tree(dir);
        let (exit, obj) = p.refused(&["init", "--record", dir.to_str().unwrap()]);
        assert_eq!(
            (exit, obj["code"].as_str()),
            (1, Some("E2001")),
            "looked for E2001, a catalog error (exit 1), from tm init --record {}; got {obj}",
            dir.display()
        );
        let message = obj["message"].as_str().unwrap_or_default();
        assert!(
            message.contains(says),
            "looked for {says:?} in the message for {}; got {message}",
            dir.display()
        );
        let after = tree(dir);
        assert!(
            after == before,
            "looked for {} unchanged by the refused init; entries before {:?}, after {:?}",
            dir.display(),
            names(&before),
            names(&after)
        );
        assert!(
            !p.repo.join(".toulmin").exists(),
            "no project file is written in the repository"
        );
        let cache_root = cache.join("toulmin");
        assert!(
            tree(&config).is_empty()
                && tree(&cache)
                    .iter()
                    .all(|(path, bytes)| *path == cache_root && bytes.is_none()),
            "no binding and no index are written: the config directory stays empty and the cache directory holds at most the empty cache root; config {:?}, cache {:?}",
            names(&tree(&config)),
            names(&tree(&cache))
        );
    }
}

/// A repository root that refuses the project file (read-only) ends `tm
/// init --record` with an I/O error and nothing behind it: no record
/// directory, no binding, no project file, so the next init starts clean
/// (section 9's `project.init` row writes all or nothing).
#[test]
fn init_on_a_root_that_refuses_the_project_file_leaves_no_record_and_no_binding() {
    use std::os::unix::fs::PermissionsExt as _;
    if running_as_root() {
        eprintln!("skipped: running as root, whom no directory mode keeps out of the repository");
        return;
    }
    let p = Project::empty();
    let record = p.tmp.path().join("records").join("one");
    let config = p.tmp.path().join("config");
    std::fs::set_permissions(&p.repo, std::fs::Permissions::from_mode(0o555)).unwrap();
    let out = p
        .tm()
        .args(["init", "--record", record.to_str().unwrap()])
        .output()
        .unwrap();
    std::fs::set_permissions(&p.repo, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(!out.status.success(), "the init was refused");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("Permission denied") || err.contains("Read-only"),
        "looked for the I/O error; got {err}"
    );
    assert!(
        !p.tmp.path().join("records").exists(),
        "the record directory this init created is gone"
    );
    assert!(
        !p.repo.join(".toulmin").exists(),
        "no project file in the repository"
    );
    let bindings: Vec<_> = std::fs::read_dir(config.join("toulmin").join("projects"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    assert!(bindings.is_empty(), "no binding left behind: {bindings:?}");
    // The same init then succeeds.
    p.ok(&["init", "--record", record.to_str().unwrap()]);
    assert!(record.join("record.json").is_file());
}

/// A lock file that does not read (a directory at `main/lock`) is a line
/// of the doctor's report, `lock: unreadable (...)`, not the end of it.
#[test]
fn doctor_reports_a_lock_file_that_does_not_read() {
    let p = Project::initialized();
    let lock = p.tmp.path().join("record").join("main").join("lock");
    std::fs::create_dir_all(&lock).unwrap();
    let out = p.tm().args(["doctor"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("lock: unreadable ("),
        "looked for the lock line in the report; got {text}"
    );
    assert!(
        text.contains("kernel:") || text.contains("DuckDB"),
        "the rest of the report is printed: {text}"
    );
    let v = p.json(&["doctor"]);
    assert!(
        v["lock_holder"]["unreadable"].is_string(),
        "the JSON report names the unreadable lock: {v}"
    );
}

// ---------------------------------------------------------------- status

#[test]
fn status_reads_in_scans_and_lists_flags() {
    let p = Project::fixture();
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["scanned"], 5, "five registered inputs; {v}");
    assert_eq!(v["spans"], 10, "ten spans in report.md; {v}");
    let names: Vec<&str> = v["flags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"promoted, not reviewed") && names.contains(&"assertion fails"),
        "looked for the two open flags of the fixture; got {names:?}"
    );
    let text = p.ok(&["status"]);
    assert!(text.contains("scanned 5 registered inputs"), "{text}");
    assert!(text.contains("assertion fails"), "{text}");
    // A hand edit to a registered input becomes a new version at the next status (CUJ 7).
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(p.repo.join("counts.tsv"))
        .unwrap();
    writeln!(f, "G13\t1\t2\t3\t4\t5\t6").unwrap();
    drop(f);
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F3@v2"]),
        "looked for F3@v2 changed outside a run; got {v}"
    );
    // --flags is flags.list: the same list the locked status just printed,
    // no lock, with its filters (section 9's `status` row).
    let flags = p.json(&["status", "--flags"]);
    let sorted = |list: &Value| -> Vec<String> {
        let mut v: Vec<String> = list
            .as_array()
            .unwrap_or_else(|| panic!("looked for a flag list; got {list}"))
            .iter()
            .map(Value::to_string)
            .collect();
        v.sort();
        v
    };
    assert!(
        !sorted(&flags).is_empty(),
        "looked for the fixture's open flags from tm status --flags; got {flags}"
    );
    assert_eq!(
        sorted(&flags),
        sorted(&v["flags"]),
        "looked for tm status --flags to list what the locked tm status listed; got {flags} against {}",
        v["flags"]
    );
    let only = p.json(&["status", "--flags", "--name", "assertion fails"]);
    assert_eq!(only.as_array().unwrap().len(), 1, "{only}");
    assert_eq!(only[0]["subject"], "C2", "{only}");
    let by_subject = p.json(&["status", "--flags", "--subject", "C2"]);
    let by_subject = by_subject.as_array().unwrap();
    // C2 has at least the "assertion fails" flag above, so an empty list
    // would mean the filter dropped it.
    assert!(
        !by_subject.is_empty() && by_subject.iter().all(|f| f["subject"] == "C2"),
        "{by_subject:?}"
    );
}

/// Item 30 and the guides (`docs/user/claims.md`, `getting-started.md`
/// section 8; the flag table's next, punch list item 11): above
/// `hashing.inline_threshold` plain `tm status` lists a changed file as
/// `possibly changed (unconfirmed)` and records no version, the flag's
/// next naming `tm status --hash`; `tm status --hash` records the version,
/// the flag is gone, and the claim citing the earlier version reads
/// `evidence moved`; `tm status --refresh --hash` hashes every registered
/// file again.
#[test]
fn above_the_inline_threshold_tm_status_hash_records_what_plain_status_leaves_unconfirmed() {
    let p = Project::fixture();
    p.ok(&["settings", "set", "hashing.inline_threshold", "1"]);
    assert_eq!(register_big_table(&p), "F6@v1");
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The big table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(p.repo.join("big.tsv"))
        .unwrap();
    writeln!(f, "G99999999\t1").unwrap();
    drop(f);
    let unconfirmed = |p: &Project| {
        p.json(&[
            "status",
            "--flags",
            "--name",
            "possibly changed (unconfirmed)",
        ])
    };

    let v = p.json(&["status"]);
    assert_eq!(
        (&v["scan"]["new_versions"], &v["scan"]["unconfirmed"]),
        (&json!([]), &json!(["big.tsv"])),
        "plain tm status leaves a stat-changed file above the threshold unconfirmed; got {v}"
    );
    let flags = unconfirmed(&p);
    assert!(
        flags.as_array().unwrap().iter().any(|f| f["subject"] == "F6@v1"
            && f["next"]
                == "`tm status --hash`, or `tm status --refresh --hash`, which hashes every registered file again"),
        "looked for possibly changed (unconfirmed) on F6@v1 with gate A's next; got {flags}"
    );
    assert!(
        !evidence_moved_subjects(&p).contains(&"C11".to_owned()),
        "no version recorded, so no evidence moved yet"
    );

    let v = p.json(&["status", "--hash"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F6@v2"]),
        "tm status --hash records the version; got {v}"
    );
    assert_eq!(unconfirmed(&p), json!([]), "the unconfirmed flag is gone");
    assert!(
        evidence_moved_subjects(&p).contains(&"C11".to_owned()),
        "the claim citing F6@v1 reads evidence moved (a newer version exists)"
    );

    let v = p.json(&["status", "--refresh", "--hash"]);
    assert_eq!(
        (
            &v["scan"]["scanned"],
            &v["scan"]["hashed"],
            &v["scan"]["new_versions"]
        ),
        (&json!(6), &json!(6), &json!([])),
        "tm status --refresh --hash hashes every registered file again; got {v}"
    );
}

/// The data rows of a TSV in reverse order under the same header: the
/// same table by key with different bytes (item 45's second equivalence).
fn re_sorted(text: &str) -> String {
    let mut lines = text.lines();
    let header = lines.next().unwrap();
    let mut rows: Vec<&str> = lines.collect();
    rows.reverse();
    let mut out = format!("{header}\n");
    for r in rows {
        out.push_str(r);
        out.push('\n');
    }
    assert_ne!(out, text, "the re-sort changed the bytes");
    out
}

/// The data rows of a TSV with the first moved to the end, under the same
/// header: the same table by key in an order [`re_sorted`] does not give.
fn rotated(text: &str) -> String {
    let mut lines = text.lines();
    let header = lines.next().unwrap();
    let mut rows: Vec<&str> = lines.collect();
    rows.rotate_left(1);
    let mut out = format!("{header}\n");
    for r in rows {
        out.push_str(r);
        out.push('\n');
    }
    assert_ne!(out, text, "the rotation changed the bytes");
    out
}

/// `file show`'s entry for one version.
fn version_entry(p: &Project, file: &str, version: &str) -> Value {
    let show = p.json(&["file", "show", file]);
    show["versions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["version"] == version)
        .cloned()
        .unwrap_or_else(|| panic!("looked for {version} among {file}'s versions; got {show}"))
}

/// The `evidence moved` flags `status --flags` lists, by subject.
fn evidence_moved_subjects(p: &Project) -> Vec<String> {
    let flags = p.json(&["status", "--flags", "--name", "evidence moved"]);
    flags
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["subject"].as_str().unwrap().to_owned())
        .collect()
}

/// Item 48 (d) and 5.6's `evidence moved` row (owner ruling B,
/// 2026-12-12): a kept table re-sorted in place is the same table by key,
/// decided from its kept bytes, so the new version is `metadata_only` and
/// no citing claim is flagged. The bytes were kept by the first claim
/// citing F1@v1 (7.1; p8-keep): no `tm file keep` runs here.
#[test]
fn a_re_sorted_kept_table_is_versioned_metadata_only_and_flags_no_citing_claim() {
    let p = Project::fixture();
    let v1 = version_entry(&p, "F1", "F1@v1");
    assert_eq!(
        v1["kept"], "bytes",
        "looked for F1@v1 kept by C1's add, the first claim citing it; got {v1}"
    );
    let text = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    std::fs::write(p.repo.join("de.tsv"), re_sorted(&text)).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v2"]),
        "looked for de.tsv's re-sort versioned as F1@v2 changed outside a run; got {v}"
    );
    let v2 = version_entry(&p, "F1", "F1@v2");
    assert_eq!(
        v2["content_label"], "metadata_only",
        "looked for F1@v2 labeled metadata_only (the same table by key, decided from F1@v1's kept bytes); got {v2}"
    );
    let moved = evidence_moved_subjects(&p);
    assert!(
        moved.is_empty(),
        "looked for no evidence moved flag: a metadata_only version is the version it equals (5.6); got {moved:?}"
    );
}

/// The same edit of a table whose bytes were not kept: the owner kept
/// F1@v1 as its fingerprint only before the claims, which the adds do not
/// upgrade (5.6), so the previous version's pinned bytes are gone (the
/// disk holds the new bytes), the second equivalence is not decided, the
/// parse cache alone never decides it, the version is `content_changed`,
/// and every citing claim is flagged `evidence moved` (item 48 (d); 5.6).
#[test]
fn a_re_sorted_fingerprint_only_table_is_content_changed_and_flags_the_citing_claims() {
    let p = Project::fixture_after(|p| {
        p.ok(&["file", "keep", "F1@v1", "--fingerprint-only"]);
    });
    let cache = cache_file(&p, "de.tsv");
    let cache_bytes = std::fs::read(&cache).unwrap();
    let text = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    std::fs::write(p.repo.join("de.tsv"), re_sorted(&text)).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v2"]),
        "looked for de.tsv's re-sort versioned as F1@v2; got {v}"
    );
    let v2 = version_entry(&p, "F1", "F1@v2");
    assert_eq!(
        v2["content_label"], "content_changed",
        "looked for F1@v2 labeled content_changed: F1@v1's bytes are not kept (fingerprint only), so the cache alone may not decide the equivalence; got {v2}"
    );
    let mut moved = evidence_moved_subjects(&p);
    moved.sort();
    moved.dedup();
    assert_eq!(
        moved,
        vec!["C1", "C2", "C3", "C4", "C5", "C6"],
        "looked for evidence moved on every claim citing F1@v1 (a newer version exists); got {moved:?}"
    );
    assert_eq!(
        std::fs::read(&cache).unwrap(),
        cache_bytes,
        "looked for F1@v1's cache file untouched: nothing read it while its pinned bytes are unavailable"
    );
}

/// The names of the flags `tm claim show REF --json` lists.
fn claim_flag_names(p: &Project, claim_ref: &str) -> Vec<String> {
    let show = p.json(&["claim", "show", claim_ref]);
    show["flags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The names of the flags in the `claims.show` entry of a claim page's
/// `tm-data`, from a fresh export into `out`.
fn page_flag_names(p: &Project, out: &Path, claim_ref: &str) -> Vec<String> {
    p.ok(&["view", "--out", out.to_str().unwrap()]);
    let page = std::fs::read_to_string(out.join(format!("claims/{claim_ref}.html"))).unwrap();
    let entries = tm_data(&page);
    let show = entries
        .iter()
        .find(|e| e["query"] == "claims.show")
        .expect("the claims.show call is embedded");
    show["result"]["flags"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The owner's decision of 2026-12-18 (5.6's clearing action "restoring
/// the bytes"; `read/flags.rs`, `stands_for`): an edit recorded by
/// `tm status` makes the claim citing F1@v1 read `evidence moved` (a newer
/// version exists); the original bytes put back are recorded by the next
/// `tm status` as a version with F1@v1's fingerprint, and the flag is gone
/// from `tm status --flags`, `tm claim show --json`, and the claim page's
/// `tm-data`; a second edit raises it again.
#[test]
fn restoring_the_cited_bytes_clears_evidence_moved_and_a_second_edit_raises_it_again() {
    let p = Project::initialized();
    p.ok(&[
        "file",
        "register",
        "de.tsv",
        "--title",
        "Differential expression, cold stress",
        "--description",
        "Per-gene log2 fold change, adjusted p-value, and base mean",
    ]);
    p.ok(&["report", "add", "report.md"]);
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The table lists twelve genes",
        "--cited",
        "F1@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C1", "{added}");
    let moved_flag = "evidence moved".to_owned();
    let original = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    assert!(original.contains("G10\t-2.40"), "the fixture's G10 row");

    std::fs::write(
        p.repo.join("de.tsv"),
        original.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v2"]),
        "looked for the edit versioned as F1@v2; got {v}"
    );
    let flags = p.json(&["status", "--flags", "--name", "evidence moved"]);
    assert!(
        flags
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["subject"] == "C1"
                && f["reason"]
                    .as_str()
                    .is_some_and(|r| r.starts_with("newer version exists"))),
        "looked for evidence moved on C1, reason newer version exists; got {flags}"
    );

    std::fs::write(p.repo.join("de.tsv"), &original).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v3"]),
        "looked for the restored bytes versioned as F1@v3; got {v}"
    );
    assert_eq!(
        version_entry(&p, "F1", "F1@v3")["fingerprint"],
        version_entry(&p, "F1", "F1@v1")["fingerprint"],
        "F1@v3 holds F1@v1's bytes"
    );
    let moved = evidence_moved_subjects(&p);
    assert!(
        !moved.contains(&"C1".to_owned()),
        "looked for no evidence moved on C1 in tm status --flags once the bytes are back; got {moved:?}"
    );
    let names = claim_flag_names(&p, "C1");
    assert!(
        !names.contains(&moved_flag),
        "looked for no evidence moved in tm claim show C1 --json; got {names:?}"
    );
    let names = page_flag_names(&p, &p.tmp.path().join("restored"), "C1");
    assert!(
        !names.contains(&moved_flag),
        "looked for no evidence moved in the claims.show entry of C1's page; got {names:?}"
    );

    std::fs::write(
        p.repo.join("de.tsv"),
        original.replace("G10\t-2.40", "G10\t-2.60"),
    )
    .unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v4"]),
        "looked for the second edit versioned as F1@v4; got {v}"
    );
    let moved = evidence_moved_subjects(&p);
    assert!(
        moved.contains(&"C1".to_owned()),
        "looked for evidence moved on C1 again after the second edit; got {moved:?}"
    );
    let names = claim_flag_names(&p, "C1");
    assert!(
        names.contains(&moved_flag),
        "looked for evidence moved in tm claim show C1 --json after the second edit; got {names:?}"
    );
    let names = page_flag_names(&p, &p.tmp.path().join("edited-again"), "C1");
    assert!(
        names.contains(&moved_flag),
        "looked for evidence moved in C1's page after the second edit; got {names:?}"
    );
}

/// 5.6's `evidence moved` row, clearing actions "a supersede, or a
/// retract" (`read/flags.rs`, `evidence_moved`: live claims only): an edit
/// to `de.tsv` recorded by `tm status` as F1@v2 raises the flag, reason
/// "newer version exists", on every live claim citing F1@v1 (C1, C2, C3,
/// C4, C5, C6); `tm claim supersede C1` with a replacement citing F1@v2
/// clears it on C1 and raises none on the replacement, whose cited
/// version is the latest; `tm claim retract C3` clears it on C3; the other
/// citing claims keep it, read from `tm status --flags` and `tm claim
/// show --json`.
#[test]
fn a_supersede_or_a_retract_clears_evidence_moved_on_the_claim() {
    let p = Project::fixture();
    let original = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    std::fs::write(
        p.repo.join("de.tsv"),
        original.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v2"]),
        "looked for the edit versioned as F1@v2; got {v}"
    );
    let mut moved = evidence_moved_subjects(&p);
    moved.sort();
    assert_eq!(
        moved,
        ["C1", "C2", "C3", "C4", "C5", "C6"],
        "looked for evidence moved on every live claim citing F1@v1; got {moved:?}"
    );
    let flags = p.json(&[
        "status",
        "--flags",
        "--name",
        "evidence moved",
        "--subject",
        "C1",
    ]);
    assert!(
        flags[0]["reason"]
            .as_str()
            .is_some_and(|r| r.starts_with("newer version exists")),
        "looked for the one gate A reason on C1; got {flags}"
    );

    let s = p.json(&[
        "claim",
        "supersede",
        "C1",
        "--report",
        "report.md",
        "--sentence",
        "G05 has the fifth highest fold change among significant genes",
        "--cited",
        "F1@v2",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(s["ref"], "C11", "{s}");
    assert_eq!(
        s["verdict"]["evidence"]["outcome"], "holds",
        "the replacement cites the version on disk; got {s}"
    );
    let r = p.json(&["claim", "retract", "C3", "--reason", "withdrawn"]);
    assert_eq!(r["reason"], "withdrawn", "{r}");

    let mut moved = evidence_moved_subjects(&p);
    moved.sort();
    assert_eq!(
        moved,
        ["C2", "C4", "C5", "C6"],
        "looked for evidence moved gone from the superseded C1 and the retracted C3, absent on C11, and kept on the other citing claims; got {moved:?}"
    );
    for claim_ref in ["C1", "C3", "C11"] {
        let names = claim_flag_names(&p, claim_ref);
        assert!(
            !names.contains(&"evidence moved".to_owned()),
            "looked for no evidence moved in tm claim show {claim_ref} --json; got {names:?}"
        );
    }
    let names = claim_flag_names(&p, "C2");
    assert!(
        names.contains(&"evidence moved".to_owned()),
        "looked for evidence moved still on the live C2; got {names:?}"
    );
}

/// 5.6's `text drifted` row, clearing action "editing the span back"
/// (`docs/user/claims.md`, "Claims in the report"): C3's span edited is
/// `text drifted` at the next `tm status`, with the span named in the
/// reason; the span edited back to the recorded sentence and the next
/// `tm status` clear it, and no `claim.revised` was written (C3 keeps its
/// one revision).
#[test]
fn editing_the_span_back_clears_text_drifted_at_the_next_status() {
    let p = Project::fixture();
    let report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    let edited = report.replace(
        "[Eight genes are upregulated]",
        "[Eight genes are up-regulated]",
    );
    assert_ne!(edited, report, "the fixture's C3 span was found");
    std::fs::write(p.repo.join("report.md"), &edited).unwrap();
    let st = p.json(&["status"]);
    let drifted: Vec<&Value> = st["flags"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["name"] == "text drifted")
        .collect();
    assert_eq!(
        drifted.len(),
        1,
        "looked for one text drifted flag from the locked status; got {}",
        st["flags"]
    );
    assert_eq!(drifted[0]["subject"], "C3", "{:?}", drifted[0]);
    assert!(
        drifted[0]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("the span at T1:") && r.contains("recorded sentence")),
        "the reason names the span (report handle, line, position) and the recorded sentence; got {:?}",
        drifted[0]
    );
    let flags = p.json(&["status", "--flags", "--name", "text drifted"]);
    assert_eq!(
        flags.as_array().unwrap().len(),
        1,
        "the same flag from the unlocked list; got {flags}"
    );

    std::fs::write(p.repo.join("report.md"), &report).unwrap();
    let st = p.json(&["status"]);
    assert!(
        !st["flags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "text drifted"),
        "looked for no text drifted once the span is back; got {}",
        st["flags"]
    );
    let flags = p.json(&["status", "--flags", "--name", "text drifted"]);
    assert_eq!(
        flags,
        json!([]),
        "looked for no text drifted in tm status --flags once the span is back; got {flags}"
    );
    let show = p.json(&["claim", "show", "C3"]);
    assert_eq!(
        show["revisions"].as_array().unwrap().len(),
        1,
        "editing the span back wrote no revision; got {show}"
    );
    assert_eq!(
        show["current"]["sentence"], "Eight genes are upregulated",
        "the recorded sentence is the original; got {show}"
    );
}

/// M1 (p8-prep review, owner's choice (b); runbook section 6): for a
/// directory version `tm status` compares the directory's own stat
/// (`look`; the row's snapshot is the directory's), which a file rewritten
/// in place inside it leaves unchanged. A claim cites the directory F1@v1.
/// An in-place edit is recorded by `tm status --refresh` and not by plain
/// `tm status`, and raises `evidence moved`; the original bytes put back
/// in place are not recorded by plain `tm status`, so the flag stays;
/// `tm status --refresh` records them as F1@v3 with F1@v1's fingerprint,
/// and the flag is gone, each read from `tm status --flags`.
#[test]
fn a_directory_restored_in_place_is_recorded_by_tm_status_refresh_alone() {
    let p = Project::initialized();
    std::fs::create_dir_all(p.repo.join("raw")).unwrap();
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    std::fs::write(p.repo.join("raw/b.txt"), "beta\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "raw",
        "--title",
        "Raw reads",
        "--description",
        "A directory of two files",
    ]);
    assert_eq!(r["version"]["version"], "F1@v1", "{r}");
    p.ok(&["report", "add", "report.md"]);
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The raw reads were deposited",
        "--cited",
        "F1@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C1", "{added}");
    let c1 = "C1".to_owned();

    // An in-place edit: no entry added, removed, or renamed.
    std::fs::write(p.repo.join("raw/a.txt"), "alpha, edited\n").unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!([]),
        "plain tm status compares the directory's own stat and records nothing; got {v}"
    );
    assert!(
        !evidence_moved_subjects(&p).contains(&c1),
        "nothing recorded, so no evidence moved yet"
    );
    let v = p.json(&["status", "--refresh"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v2"]),
        "tm status --refresh hashes the directory and records the edit; got {v}"
    );
    assert!(
        evidence_moved_subjects(&p).contains(&c1),
        "looked for evidence moved on C1 once F1@v2 is recorded"
    );

    // The original bytes put back in place.
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!([]),
        "plain tm status does not record the in-place restore; got {v}"
    );
    assert!(
        evidence_moved_subjects(&p).contains(&c1),
        "looked for evidence moved still on C1: the restore is not recorded"
    );
    let v = p.json(&["status", "--refresh"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v3"]),
        "tm status --refresh records the restored directory; got {v}"
    );
    assert_eq!(
        version_entry(&p, "F1", "F1@v3")["fingerprint"],
        version_entry(&p, "F1", "F1@v1")["fingerprint"],
        "F1@v3 holds F1@v1's manifest"
    );
    let moved = evidence_moved_subjects(&p);
    assert!(
        !moved.contains(&c1),
        "looked for no evidence moved on C1 once tm status --refresh recorded the restore; got {moved:?}"
    );
}

/// M2 (p8-prep review, owner's choice (a); 5.6, owner ruling B): a re-sort
/// in place is labeled `metadata only` only while the version before it
/// has kept bytes. The fixture keeps F1@v1 (C1's add). A first re-sort is
/// F1@v2, `metadata only`, and flags no claim; a second re-sort in a third
/// order (`rotated`, since `re_sorted` twice gives back F1@v1's bytes,
/// which is a restore) follows F1@v2, which is not kept, so it is F1@v3,
/// `content changed`, and every claim citing F1@v1 reads `evidence moved`.
/// After an edit and the cited bytes put back (F1@v3, a version with
/// F1@v1's fingerprint, not kept), a re-sort is `content changed` and
/// raises the flag again.
#[test]
fn a_second_re_sort_or_a_re_sort_after_a_restore_is_content_changed_and_flags_the_citing_claims() {
    let citing: Vec<String> = ["C1", "C2", "C3", "C4", "C5", "C6"]
        .map(str::to_owned)
        .to_vec();
    let moved_sorted = |p: &Project| {
        let mut m = evidence_moved_subjects(p);
        m.sort();
        m.dedup();
        m
    };

    let p = Project::fixture();
    let original = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    let once = re_sorted(&original);
    std::fs::write(p.repo.join("de.tsv"), &once).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F1@v2"]), "{v}");
    assert_eq!(
        version_entry(&p, "F1", "F1@v2")["content_label"],
        "metadata_only",
        "the first re-sort is decided from F1@v1's kept bytes"
    );
    assert_eq!(
        moved_sorted(&p),
        Vec::<String>::new(),
        "no flag after one re-sort"
    );
    let twice = rotated(&once);
    assert!(
        twice != original && twice != once,
        "the second re-sort is a third order"
    );
    std::fs::write(p.repo.join("de.tsv"), &twice).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F1@v3"]), "{v}");
    let v3 = version_entry(&p, "F1", "F1@v3");
    assert_eq!(
        (&v3["content_label"], &v3["kept"]),
        (&json!("content_changed"), &json!("no")),
        "the second re-sort follows F1@v2, whose bytes are not kept; got {v3}"
    );
    assert_eq!(
        moved_sorted(&p),
        citing,
        "every claim citing F1@v1 reads evidence moved after the second re-sort"
    );

    let p = Project::fixture();
    let original = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    std::fs::write(
        p.repo.join("de.tsv"),
        original.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F1@v2"]), "{v}");
    std::fs::write(p.repo.join("de.tsv"), &original).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F1@v3"]), "{v}");
    assert_eq!(
        moved_sorted(&p),
        Vec::<String>::new(),
        "the restored bytes clear the flag"
    );
    std::fs::write(p.repo.join("de.tsv"), re_sorted(&original)).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F1@v4"]), "{v}");
    assert_eq!(
        version_entry(&p, "F1", "F1@v4")["content_label"],
        "content_changed",
        "a re-sort after the restore follows F1@v3, which is not kept"
    );
    assert_eq!(
        moved_sorted(&p),
        citing,
        "every claim citing F1@v1 reads evidence moved again"
    );
}

/// Item 48 (a) on the hand-edit path: a cache file of another schema under
/// the previous version is a miss, re-parsed from the kept bytes and
/// rewritten, never an `E3102` or a Parquet error out of `tm status`; the
/// label is the one the bytes give.
#[test]
fn a_parse_cache_of_another_schema_on_the_hand_edit_path_is_a_miss_reparsed_from_the_kept_bytes() {
    // F1@v1's bytes were kept by C1's add (7.1).
    let p = Project::fixture();
    let de = cache_file(&p, "de.tsv");
    let samples_bytes = std::fs::read(cache_file(&p, "samples.tsv")).unwrap();
    std::fs::write(&de, &samples_bytes).unwrap();
    let text = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    std::fs::write(p.repo.join("de.tsv"), re_sorted(&text)).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F1@v2"]),
        "looked for tm status to version the re-sort (no E3102, no Parquet error) with F1@v1's cache holding samples.tsv's table; got {v}"
    );
    let v2 = version_entry(&p, "F1", "F1@v2");
    assert_eq!(
        v2["content_label"], "metadata_only",
        "looked for the label decided from F1@v1's kept bytes after its cache was a miss; got {v2}"
    );
    assert_ne!(
        std::fs::read(&de).unwrap(),
        samples_bytes,
        "looked for F1@v1's cache file rewritten from the kept bytes; it still holds samples.tsv's table"
    );
}

/// Item 47's read kinds on the hand-edit path (the n9 deferral and n10 of
/// the p8-cache re-audit, 2026-12-15): a Parquet table replaced by bytes
/// that are not Parquet does not parse under its spec, which is `E3102`
/// for Parquet as for text, so `tm status` versions it `content_changed`
/// (no second equivalence, item 45) and flags the citing claim, instead
/// of stopping with the reader's error. The Parquet table is de.tsv's
/// parse-cache file, a Parquet table of item 47's types, registered as a
/// sixth file with a parquet spec.
#[test]
fn a_parquet_table_replaced_by_non_parquet_bytes_is_content_changed_and_flags_the_citing_claims() {
    let p = Project::fixture();
    std::fs::copy(cache_file(&p, "de.tsv"), p.repo.join("de.parquet")).unwrap();
    let r = p.json(&[
        "file",
        "register",
        "de.parquet",
        "--title",
        "Differential expression, Parquet",
        "--description",
        "de.tsv's table as Parquet",
    ]);
    assert_eq!(r["file"], "F6", "{r}");
    p.ok(&[
        "table",
        "spec",
        "de.parquet",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
    ]);
    let steps = std::fs::read_to_string(p.repo.join("claims/1/steps.json"))
        .unwrap()
        .replace("F1@v1", "F6@v1");
    assert!(steps.contains("F6@v1"), "claims/1/steps.json names F1@v1");
    std::fs::write(p.repo.join("steps-parquet.json"), steps).unwrap();
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "G05 has the fifth highest fold change in the Parquet table",
        "--cited",
        "F6@v1",
        "--steps",
        "steps-parquet.json",
        "--assert",
        "claims/1/assert.json",
        "--kind",
        "quantitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(
        added["verdict"]["assertion"]["outcome"], "holds",
        "the Parquet table is de.tsv's, over which claim 1's assertion holds; got {added}"
    );
    std::fs::write(
        p.repo.join("de.parquet"),
        "gene_id\tlog2FoldChange\nG01\t1.5\n",
    )
    .unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F6@v2"]),
        "looked for tm status to version the replaced file as F6@v2 instead of stopping with a Parquet error; got {v}"
    );
    let v2 = version_entry(&p, "F6", "F6@v2");
    assert_eq!(
        v2["content_label"], "content_changed",
        "looked for F6@v2 labeled content_changed: bytes that are not Parquet do not parse under the spec (E3102, item 47), so no second equivalence holds; got {v2}"
    );
    let mut moved = evidence_moved_subjects(&p);
    moved.sort();
    moved.dedup();
    assert_eq!(
        moved,
        vec!["C11"],
        "looked for evidence moved on the claim citing F6@v1 (a newer version exists); got {moved:?}"
    );
}

/// Item 47's text half (review m4, 2026-12-16): a text table with one data
/// line a field short is a table DuckDB cannot read under its spec
/// (`null_padding=false`, `ignore_errors=false`), `E3102` whose message
/// says so, at `tm table spec`; and the same edit of a cited version is
/// versioned `content_changed` by `tm status` and flags the claim. This
/// pins the bundled engine's exception type for the CSV reader: an
/// `engine.upgrade` that moves it fails here, not in the field.
#[test]
fn a_text_table_with_a_short_line_is_e3102_at_table_spec_and_content_changed_at_status() {
    let p = Project::fixture();
    let text = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    let short = text.replacen("G10\t-2.40\t", "G10\t-2.40", 1);
    assert_ne!(short, text, "G10's line lost its third field");
    std::fs::write(p.repo.join("short.tsv"), &short).unwrap();
    let r = p.json(&[
        "file",
        "register",
        "short.tsv",
        "--title",
        "A short line",
        "--description",
        "de.tsv with one field missing on one line",
    ]);
    assert_eq!(r["file"], "F6", "{r}");
    let (exit, obj) = p.refused(&[
        "table",
        "spec",
        "short.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3102")), "{obj}");
    assert!(
        obj["message"]
            .as_str()
            .is_some_and(|m| m.contains("cannot read the text table")),
        "the table-level message names the condition; got {obj}"
    );
    // The good table, cited, then given the same short line.
    assert_eq!(register_copy(&p, "extra.tsv"), "F7@v1");
    p.ok(&[
        "table",
        "spec",
        "extra.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured",
        "--cited",
        "F7@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    let extra = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        extra.replacen("G10\t-2.40\t", "G10\t-2.40", 1),
    )
    .unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F7@v2"]),
        "looked for tm status to version the short-line edit instead of stopping; got {v}"
    );
    let v2 = version_entry(&p, "F7", "F7@v2");
    assert_eq!(
        v2["content_label"], "content_changed",
        "a text table DuckDB cannot read does not parse under the spec (E3102, item 47), so no second equivalence holds; got {v2}"
    );
    let moved = evidence_moved_subjects(&p);
    assert!(
        moved.contains(&"C11".to_owned()),
        "looked for evidence moved on the claim citing F7@v1; got {moved:?}"
    );
}

// ------------------------------------------------------- claim add keeps

/// The kept objects in the record's store.
fn kept_objects(p: &Project) -> usize {
    let dir = p.tmp.path().join("record/objects/sha256");
    if dir.is_dir() { walk(&dir).len() } else { 0 }
}

/// The chain head's `seq`, `batch`, and `last_id` (`main/HEAD`; 11.3),
/// the fields a refused operation leaves unchanged (the epoch moves with
/// every lock).
fn head_position(p: &Project) -> Value {
    let head: Value =
        serde_json::from_slice(&std::fs::read(p.tmp.path().join("record/main/HEAD")).unwrap())
            .unwrap();
    json!({"seq": head["seq"], "batch": head["batch"], "last_id": head["last_id"]})
}

/// Write and register `big.tsv`, a table above 1 MiB no claim cites yet.
fn register_big_table(p: &Project) -> String {
    register_big_table_named(p, "big.tsv")
}

/// [`register_big_table`] under `name`, for a second table above the
/// threshold.
fn register_big_table_named(p: &Project, name: &str) -> String {
    let mut big = String::from("gene_id\tvalue\n");
    let mut i = 0u64;
    while big.len() <= 1_100_000 {
        let _ = writeln!(big, "G{i:08}\t{}", i % 97);
        i += 1;
    }
    std::fs::write(p.repo.join(name), big).unwrap();
    let r = p.json(&[
        "file",
        "register",
        name,
        "--title",
        "A table above one MiB",
        "--description",
        "Registered after the fixture's claims",
    ]);
    r["version"]["version"].as_str().unwrap().to_owned()
}

/// `tm claim add` of a qualitative claim citing `version` whole, with
/// `stdin` on standard input and `--json`: the exit code and the parsed
/// standard output.
fn add_citing_with_stdin(p: &Project, version: &str, stdin: &str) -> (i32, Value) {
    let out = p
        .tm()
        .args([
            "claim",
            "add",
            "--report",
            "report.md",
            "--sentence",
            "The big table was measured",
            "--cited",
            version,
            "--kind",
            "qualitative",
            "--json",
        ])
        .write_stdin(stdin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "looked for JSON from tm claim add with stdin {stdin:?}; got {e}: {}\nstderr: {}",
            excerpt(&text),
            String::from_utf8_lossy(&out.stderr).trim_end()
        )
    });
    (out.status.code().unwrap_or(-1), v)
}

/// Owner ruling m1 (2026-12-16; section 9's `claim.update_text` row; R1):
/// a revision cites the versions, so `tm claim update-text` keeps each
/// cited version not yet kept as `claim.add` does. After an R4 add (the
/// file differed, nothing kept) the owner puts the file back; the next
/// update-text keeps the version, one object more; a second keeps nothing.
#[test]
fn claim_update_text_keeps_a_cited_version_the_add_could_not() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let registered = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        registered.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(added["kept"], json!([]), "R4: nothing kept; got {added}");
    let objects = kept_objects(&p);
    // The file put back as registered, and a span for C11 in the report,
    // which update-text records.
    std::fs::write(p.repo.join("extra.tsv"), registered).unwrap();
    let mut report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    report.push_str("\n[The extra table was measured again]{.claim ref=C11}.\n");
    std::fs::write(p.repo.join("report.md"), report).unwrap();
    let u = p.json(&["claim", "update-text", "C11"]);
    assert_eq!(u["sentence"], "The extra table was measured again", "{u}");
    assert_eq!(
        u["kept"][0]["version"], "F6@v1",
        "the revision keeps the version the add could not; got {u}"
    );
    assert_eq!(kept_objects(&p), objects + 1);
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(v6["kept"], "bytes", "{v6}");
    let again = p.json(&["claim", "update-text", "C11"]);
    assert_eq!(
        again["kept"],
        json!([]),
        "a second update-text keeps nothing; got {again}"
    );
    assert_eq!(kept_objects(&p), objects + 1);
}

/// Owner ruling D1 (2026-12-15; section 9's `claim.add` row): a cited
/// version above `keep.warn_mib` asks the confirmation `tm file keep`
/// asks; with standard input empty the question cannot be answered and
/// the add is refused with `E3204`, nothing recorded (the chain head, the
/// next ref, and the object store as before), the message naming the
/// ways on; with `y` the claim is added and the version kept.
#[test]
fn a_declined_or_unanswerable_size_confirmation_refuses_the_add_with_e3204_and_y_confirms() {
    let p = Project::fixture();
    assert_eq!(register_big_table(&p), "F6@v1");
    p.ok(&["settings", "set", "keep.warn_mib", "1"]);
    let before = head_position(&p);
    let objects = kept_objects(&p);
    let (exit, obj) = add_citing_with_stdin(&p, "F6@v1", "");
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3204")), "{obj}");
    let message = obj["message"].as_str().unwrap();
    assert!(
        message.contains("tm file keep F6@v1 --fingerprint-only")
            && message.contains("keep.warn_mib")
            && message.contains("answer y"),
        "the message names the ways on; got {message}"
    );
    assert_eq!(head_position(&p), before, "nothing was appended");
    assert_eq!(kept_objects(&p), objects, "nothing was copied");
    assert_eq!(p.json(&["claim", "list"]).as_array().unwrap().len(), 10);
    let (exit, obj) = add_citing_with_stdin(&p, "F6@v1", "n\n");
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E3204")),
        "a decline; {obj}"
    );
    assert_eq!(
        head_position(&p),
        before,
        "nothing was appended on the decline"
    );
    let (exit, added) = add_citing_with_stdin(&p, "F6@v1", "y\n");
    assert_eq!(exit, 0, "{added}");
    assert_eq!(
        added["ref"], "C11",
        "the refused adds allocated no ref; got {added}"
    );
    assert_eq!(added["kept"][0]["version"], "F6@v1", "{added}");
    assert_eq!(kept_objects(&p), objects + 1);
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(v6["kept"], "bytes", "{v6}");
}

/// `tm <args> --json` with `stdin` on standard input: the exit code and
/// the parsed standard output.
fn json_with_stdin(p: &Project, args: &[&str], stdin: &str) -> (i32, Value) {
    let out = p
        .tm()
        .args(args)
        .arg("--json")
        .write_stdin(stdin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
        panic!(
            "looked for JSON from tm {args:?} with stdin {stdin:?}; got {e}: {}\nstderr: {}",
            excerpt(&text),
            String::from_utf8_lossy(&out.stderr).trim_end()
        )
    });
    (out.status.code().unwrap_or(-1), v)
}

/// Full review row 27 (owner ruling of 2026-12-23): a registered report
/// that does not read (a byte that is not UTF-8) refuses `tm claim add`
/// before anything is recorded, where the add used to record the claim and
/// then fail its rescan, so a retry wrote a second claim. With the report
/// readable again the add goes through, as C11.
#[test]
fn an_unreadable_report_refuses_claim_add_before_anything_is_recorded() {
    let p = Project::fixture();
    let report = p.repo.join("report.md");
    let good = std::fs::read(&report).unwrap();
    let mut bad = good.clone();
    bad.extend_from_slice(b"\nA line with a stray byte: \xff\n");
    std::fs::write(&report, &bad).unwrap();
    let before = head_position(&p);
    let args = [
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "Six samples were sequenced",
        "--cited",
        "F2@v1",
        "--kind",
        "qualitative",
    ];
    let out = p.tm().args(args).output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("report.md"),
        "the refusal names the report; got {stderr}"
    );
    assert_eq!(head_position(&p), before, "nothing was appended");
    assert_eq!(p.json(&["claim", "list"]).as_array().unwrap().len(), 10);
    std::fs::write(&report, &good).unwrap();
    let added = p.json(&args);
    assert_eq!(
        added["ref"], "C11",
        "the refused add allocated no ref; got {added}"
    );
}

/// A claim citing two versions above `keep.warn_mib`: the one question
/// names both, so does the `E3204` of a decline (with each
/// `--fingerprint-only` way on), and the `y` keeps both (full review of
/// 2026-12-22, "Possible issues": the size prompt named one version and
/// the yes kept every one).
#[test]
fn a_size_confirmation_names_every_version_above_the_threshold() {
    let p = Project::fixture();
    assert_eq!(register_big_table(&p), "F6@v1");
    assert_eq!(register_big_table_named(&p, "big2.tsv"), "F7@v1");
    p.ok(&["settings", "set", "keep.warn_mib", "1"]);
    let add = |stdin: &str| -> (i32, Value) {
        let out = p
            .tm()
            .args([
                "claim",
                "add",
                "--report",
                "report.md",
                "--sentence",
                "Both big tables were measured",
                "--cited",
                "F6@v1",
                "--cited",
                "F7@v1",
                "--kind",
                "qualitative",
                "--json",
            ])
            .write_stdin(stdin)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        let v: Value = serde_json::from_str(text.trim()).unwrap_or_else(|e| {
            panic!(
                "looked for JSON; got {e}: {text}\nstderr: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        });
        (out.status.code().unwrap_or(-1), v)
    };
    let (exit, obj) = add("n\n");
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3204")), "{obj}");
    let message = obj["message"].as_str().unwrap();
    for needle in [
        "F6@v1 (",
        "F7@v1 (",
        "tm file keep F6@v1 --fingerprint-only",
        "tm file keep F7@v1 --fingerprint-only",
    ] {
        assert!(
            message.contains(needle),
            "looked for {needle:?} in {message}"
        );
    }
    let (exit, added) = add("y\n");
    assert_eq!(exit, 0, "{added}");
    let kept: Vec<&str> = added["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["version"].as_str().unwrap())
        .collect();
    assert_eq!(kept, ["F6@v1", "F7@v1"], "{added}");
}

/// Full review row 17: `tm file keep` above `keep.warn_mib` asks; an
/// empty standard input or `n` keeps nothing and says so (exit 0, `tm
/// file keep`'s own decline has no code), `y` keeps the bytes.
#[test]
fn file_keep_above_warn_mib_asks_and_only_y_keeps() {
    let p = Project::fixture();
    assert_eq!(register_big_table(&p), "F6@v1");
    p.ok(&["settings", "set", "keep.warn_mib", "1"]);
    let objects = kept_objects(&p);
    for stdin in ["", "n\n"] {
        let (exit, v) = json_with_stdin(&p, &["file", "keep", "F6@v1"], stdin);
        assert_eq!((exit, &v["kept"]), (0, &json!(false)), "{stdin:?}: {v}");
        assert_eq!(kept_objects(&p), objects, "{stdin:?}: nothing copied");
    }
    let (exit, v) = json_with_stdin(&p, &["file", "keep", "F6@v1"], "y\n");
    assert_eq!((exit, &v["kept"]), (0, &json!(true)), "{v}");
    assert_eq!(kept_objects(&p), objects + 1);
    assert_eq!(version_entry(&p, "F6", "F6@v1")["kept"], "bytes");
}

/// Full review row 17: `tm claim update-text` keeping a cited version
/// above `keep.warn_mib` asks as `claim add` does: no answer or `n` is
/// E3204 with nothing appended or copied, `y` records the revision and
/// keeps the version. The add kept nothing because the file differed
/// (R4); the file is then put back.
#[test]
fn claim_update_text_above_warn_mib_asks_and_only_y_keeps() {
    let p = Project::fixture();
    assert_eq!(register_big_table(&p), "F6@v1");
    let big = p.repo.join("big.tsv");
    let registered = std::fs::read_to_string(&big).unwrap();
    std::fs::write(
        &big,
        registered.replacen("G00000000\t0\n", "G00000000\t1\n", 1),
    )
    .unwrap();
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The big table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(added["kept"], json!([]), "R4: nothing kept; got {added}");
    std::fs::write(&big, &registered).unwrap();
    let mut report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    report.push_str("\n[The big table was measured again]{.claim ref=C11}.\n");
    std::fs::write(p.repo.join("report.md"), report).unwrap();
    p.ok(&["settings", "set", "keep.warn_mib", "1"]);
    let before = head_position(&p);
    let objects = kept_objects(&p);
    for stdin in ["", "n\n"] {
        let (exit, v) = json_with_stdin(&p, &["claim", "update-text", "C11"], stdin);
        assert_eq!(
            (exit, v["code"].as_str()),
            (1, Some("E3204")),
            "{stdin:?}: {v}"
        );
        assert_eq!(head_position(&p), before, "{stdin:?}: nothing appended");
        assert_eq!(kept_objects(&p), objects, "{stdin:?}: nothing copied");
    }
    let (exit, v) = json_with_stdin(&p, &["claim", "update-text", "C11"], "y\n");
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["sentence"], "The big table was measured again", "{v}");
    assert_eq!(v["kept"][0]["version"], "F6@v1", "{v}");
    assert_eq!(kept_objects(&p), objects + 1);
}

/// Full review row 17: `tm claim supersede` citing a version above
/// `keep.warn_mib` asks as `claim add` does: no answer or `n` is E3204
/// with nothing appended and the old claim untouched, `y` supersedes it
/// and keeps the version.
#[test]
fn claim_supersede_above_warn_mib_asks_and_only_y_keeps() {
    let p = Project::fixture();
    assert_eq!(register_big_table(&p), "F6@v1");
    p.ok(&["settings", "set", "keep.warn_mib", "1"]);
    let before = head_position(&p);
    let objects = kept_objects(&p);
    let args = [
        "claim",
        "supersede",
        "C7",
        "--report",
        "report.md",
        "--sentence",
        "Six samples were sequenced, per the big table",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ];
    for stdin in ["", "n\n"] {
        let (exit, v) = json_with_stdin(&p, &args, stdin);
        assert_eq!(
            (exit, v["code"].as_str()),
            (1, Some("E3204")),
            "{stdin:?}: {v}"
        );
        assert_eq!(head_position(&p), before, "{stdin:?}: nothing appended");
        assert_eq!(kept_objects(&p), objects, "{stdin:?}: nothing copied");
    }
    assert_ne!(p.json(&["claim", "show", "C7"])["state"], "superseded");
    let (exit, v) = json_with_stdin(&p, &args, "y\n");
    assert_eq!(exit, 0, "{v}");
    assert_eq!(v["ref"], "C11", "the refusals allocated no ref; got {v}");
    assert_eq!(v["kept"][0]["version"], "F6@v1", "{v}");
    assert_eq!(kept_objects(&p), objects + 1);
    assert_eq!(p.json(&["claim", "show", "C7"])["state"], "superseded");
}

/// Review m3 (2026-12-16): 7.3's "Missing, not kept" column, reached by
/// an R4 add (the file edited, so nothing kept) whose file is then deleted:
/// `tm claim check` records evidence `not_checkable` with the detail
/// "missing, not kept", the assertion absent for a qualitative claim; and
/// a quantitative claim over a `cells` citation of the same version is
/// refused `E3203` at add, its keys having no pinned table to be validated
/// against.
#[test]
fn a_deleted_unkept_version_is_missing_not_kept_and_a_cells_claim_over_it_is_refused() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    p.ok(&[
        "table",
        "spec",
        "extra.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    let text = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        text.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(added["kept"], json!([]), "R4: nothing kept; got {added}");
    std::fs::remove_file(p.repo.join("extra.tsv")).unwrap();
    let c = p.json(&["claim", "check", "C11"]);
    assert_eq!(
        c["verdict"]["evidence"]["outcome"], "not_checkable",
        "7.3's third column, Missing, not kept, for a whole-file citation; got {c}"
    );
    assert!(
        c["verdict"]["evidence"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("missing, not kept")),
        "7.3's reason for the third column; got {c}"
    );
    assert!(
        c["verdict"]["assertion"].is_null(),
        "a qualitative claim has no assertion check; got {c}"
    );
    std::fs::write(
        p.repo.join("exists.json"),
        r#"{"assert":1,"kind":"exists","row":[{"t":"str","v":"G01"}]}"#,
    )
    .unwrap();
    let (exit, obj) = p.refused(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "G01 is in the extra table",
        "--cited",
        "F6@v1#gene_id=G01",
        "--assert",
        "exists.json",
        "--kind",
        "quantitative",
    ]);
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E3203")),
        "a cells citation of a version whose pinned bytes are unavailable is refused at add (7.3's third column has no pinned table); got {obj}"
    );
}

/// Re-audit N4 (2026-12-18): 7.3's "Removable and deleted, not kept"
/// column. A version kept as its fingerprint only (so the citing add keeps
/// nothing more, 5.6), its file marked removable and then deleted:
/// removable wins over fingerprint only (7.3's reading paragraph), so
/// `tm claim check` records evidence `not_checkable` with the detail
/// "removable and deleted, not kept", the assertion absent for a
/// qualitative claim, and after the next scan `tm status` labels the
/// version `expected-missing`, the label the cell names. 5.6's clearing
/// action for that flag, "the file back on disk, at the next `tm status`"
/// (owner ruling R2, 2026-12-20): the same bytes put back and scanned
/// clear it without a new version, and the check holds again.
#[test]
fn a_removable_and_deleted_version_is_not_checkable_with_its_7_3_detail() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let bytes = std::fs::read(p.repo.join("extra.tsv")).unwrap();
    let fp = p.json(&["file", "keep", "F6@v1", "--fingerprint-only"]);
    assert_eq!(fp["fingerprint_only"], true, "{fp}");
    let r = p.json(&["file", "removable", "F6"]);
    assert_eq!(r["file"], "F6", "{r}");
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(
        added["kept"],
        json!([]),
        "a fingerprint-only version is kept already, so the add keeps nothing more (5.6); got {added}"
    );
    assert_eq!(
        added["verdict"]["evidence"]["outcome"], "holds",
        "on disk and matching, the first column; got {added}"
    );
    std::fs::remove_file(p.repo.join("extra.tsv")).unwrap();
    let c = p.json(&["claim", "check", "C11"]);
    assert_eq!(
        c["verdict"]["evidence"]["outcome"], "not_checkable",
        "7.3's fourth column, Removable and deleted, not kept; got {c}"
    );
    assert_eq!(
        c["verdict"]["evidence"]["detail"],
        json!("0 F6@v1: removable and deleted, not kept"),
        "7.3's reason for the fourth column, removable winning over fingerprint only; got {c}"
    );
    assert!(
        c["verdict"]["assertion"].is_null(),
        "a qualitative claim has no assertion check; got {c}"
    );
    let status = p.json(&["status"]);
    assert!(
        status["scan"]["missing"]
            .as_array()
            .is_some_and(|m| m.iter().any(|f| f == "extra.tsv")),
        "the scan lists the deleted file as missing; got {status}"
    );
    let labels = p.json(&["status", "--flags", "--name", "expected-missing"]);
    assert!(
        labels
            .as_array()
            .is_some_and(|l| l.iter().any(|f| f["subject"] == "F6@v1")),
        "the cell's label, expected-missing, on the version after the scan; got {labels}"
    );
    // The file back on disk: the next scan writes its snapshot, which
    // clears the flag (5.6), records no version (the bytes are F6@v1's),
    // and the check is in the first column again.
    std::fs::write(p.repo.join("extra.tsv"), &bytes).unwrap();
    let status = p.json(&["status"]);
    assert_eq!(
        status["scan"]["new_versions"],
        json!([]),
        "looked for no new version from the same bytes put back; got {status}"
    );
    assert_eq!(
        status["scan"]["missing"],
        json!([]),
        "looked for nothing missing once the file is back; got {status}"
    );
    let labels = p.json(&["status", "--flags", "--name", "expected-missing"]);
    assert_eq!(
        labels,
        json!([]),
        "looked for no expected-missing once the file is back on disk and scanned; got {labels}"
    );
    let c = p.json(&["claim", "check", "C11"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["evidence"]["detail"]
        ),
        (&json!("holds"), &Value::Null),
        "on disk and matching again, the first column; got {c}"
    );
}

/// Owner ruling D3 (2026-12-15; 6.3): a cited directory version is skipped
/// by the keep, not refused: the claim is added, no `file.kept` is
/// written, `tm file keep` refuses the version with `E3201` as before, and
/// the evidence state is `holds` while the directory matches its manifest
/// (7.3's first column for a whole-file citation).
#[test]
fn a_claim_citing_a_directory_version_is_added_without_a_keep() {
    let p = Project::fixture();
    std::fs::create_dir_all(p.repo.join("raw")).unwrap();
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    std::fs::write(p.repo.join("raw/b.txt"), "beta\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "raw",
        "--title",
        "Raw reads",
        "--description",
        "A directory of two files",
    ]);
    assert_eq!(r["version"]["version"], "F6@v1", "{r}");
    let objects = kept_objects(&p);
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The raw reads were deposited",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(
        added["kept"],
        json!([]),
        "a directory version is skipped by the keep; got {added}"
    );
    assert_eq!(added["verdict"]["evidence"]["outcome"], "holds", "{added}");
    assert_eq!(kept_objects(&p), objects, "no object for a manifest");
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(v6["kept"], "no", "{v6}");
    assert_eq!(
        p.code(&["file", "keep", "F6@v1"]),
        "E3201",
        "tm file keep refuses a directory version (item 74)"
    );
    let show = p.json(&["claim", "show", "C11"]);
    let last = show["verdicts"].as_array().unwrap().last().unwrap();
    assert_eq!(last["body"]["evidence"]["outcome"], "holds", "{show}");
}

/// Section 10's `files.show` row (n3): the version entry's `directory` is
/// true for a directory version and false for a file's, in `tm file show
/// --json`, the member alone, as the name says. The reason's directory
/// clause ("is a directory version: put it back at", never `tm file keep`)
/// arises for a quantitative claim that cites a directory whole beside its
/// steps table, with the steps table unavailable and the directory gone
/// (steps over the directory itself are refused, `E6002`); it is pinned by
/// the unit tests of `read::claims::bytes_unavailable_reason` and by the
/// CLI test
/// `a_directory_cited_beside_an_unavailable_steps_table_is_put_back_at_its_path_and_never_kept`.
#[test]
fn a_directory_version_shows_directory_true_in_file_show() {
    let p = Project::fixture();
    std::fs::create_dir_all(p.repo.join("raw")).unwrap();
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "raw",
        "--title",
        "Raw reads",
        "--description",
        "A directory of one file",
    ]);
    assert_eq!(r["version"]["version"], "F6@v1", "{r}");
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(
        v6["directory"],
        json!(true),
        "a directory version's entry carries directory true (section 10); got {v6}"
    );
    let v1 = version_entry(&p, "F1", "F1@v1");
    assert_eq!(
        v1["directory"],
        json!(false),
        "a file version's entry carries directory false; got {v1}"
    );
}

/// Re-audit N3 and addendum N3c, owed at gate A acceptance (runbook
/// section 6; addendum 2's punch list, item 1): the not-checkable reason's
/// directory clause, through the claim that reaches it. A quantitative
/// claim whose steps read F1@v1, kept as its fingerprint only before the
/// claims (5.6), cites F1@v1 whole beside a directory, so each has an
/// evidence clause once both are gone (a steps table no `--cited` names
/// has none, 11.20); `tm claim check` and the claim page name the
/// directory with "put it back at" and name no `tm file keep`, which
/// item 74 refuses for a directory version.
#[test]
fn a_directory_cited_beside_an_unavailable_steps_table_is_put_back_at_its_path_and_never_kept() {
    let p = Project::fixture_after(|p| {
        p.ok(&["file", "keep", "F1@v1", "--fingerprint-only"]);
    });
    std::fs::create_dir_all(p.repo.join("raw")).unwrap();
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "raw",
        "--title",
        "Raw reads",
        "--description",
        "A directory of one file",
    ]);
    assert_eq!(r["version"]["version"], "F6@v1", "{r}");
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "G05 has the fifth highest fold change, from the deposited reads",
        "--cited",
        "F1@v1",
        "--cited",
        "F6@v1",
        "--steps",
        "claims/1/steps.json",
        "--assert",
        "claims/1/assert.json",
        "--kind",
        "quantitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(
        added["verdict"]["assertion"]["outcome"], "holds",
        "de.tsv is on disk and matches F1@v1 at add time; got {added}"
    );
    std::fs::remove_file(p.repo.join("de.tsv")).unwrap();
    std::fs::remove_dir_all(p.repo.join("raw")).unwrap();
    let c = p.json(&["claim", "check", "C11"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["evidence"]["detail"],
            &c["verdict"]["assertion"]["outcome"]
        ),
        (
            &json!("not_checkable"),
            &json!("0 F1@v1: fingerprint only and missing; 1 F6@v1: missing, not kept"),
            &json!("not_checkable")
        ),
        "both citations in 7.3's unavailable columns and the steps table's bytes gone (7.2); got {c}"
    );
    let reason = "the cited table's pinned bytes are unavailable; F1@v1 is kept as its fingerprint only (the owner's choice): put its bytes back at de.tsv; F6@v1 is a directory version: put it back at raw";
    let text = p.ok(&["claim", "check", "C11"]);
    assert!(
        text.contains(&format!("assertion: not checkable ({reason})")),
        "looked for tm claim check's reason naming the directory with put it back at; got {text}"
    );
    assert!(
        !text.contains("tm file keep"),
        "looked for no tm file keep in the reason (item 74 refuses a directory version, 5.6 a fingerprint-only one); got {text}"
    );
    let out = p.tmp.path().join("dir-gone");
    p.ok(&["view", "--out", out.to_str().unwrap()]);
    let page = std::fs::read_to_string(out.join("claims/C11.html")).unwrap();
    let span = "<span class=\"verdict assertion not-checkable\">not checkable</span>";
    let decoded = html_decoded(&page);
    let following = decoded
        .find(span)
        .map(|i| text_after_markup(&decoded[i + span.len()..]));
    assert!(
        following.is_some_and(|f| f.starts_with(reason)),
        "looked for the reason {reason:?} right after the not-checkable assertion span; the page around \"not checkable\": {}",
        around(&decoded, "not checkable", 400)
    );
    assert!(
        following.is_some_and(|f| !f
            .get(..reason.len() + 40)
            .unwrap_or(f)
            .contains("tm file keep")),
        "looked for no tm file keep in the reason on C11's page; the page around \"not checkable\": {}",
        around(&decoded, "not checkable", 400)
    );
}

/// Re-audit addendum N3c, owed at gate A acceptance (runbook section 6;
/// addendum 2's punch list, item 1): the never-kept route into 7.3's
/// "Removable and deleted, not kept" column. The add left F6@v1 unkept
/// because its file already differed (section 9's `claim.add` row, R4),
/// so the version is neither kept nor kept as its fingerprint only; with
/// the file marked removable and deleted, `tm claim check` records
/// evidence `not_checkable` with the detail "removable and deleted, not
/// kept".
#[test]
fn a_never_kept_version_marked_removable_and_deleted_is_not_checkable_with_its_7_3_detail() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let registered = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        registered.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(added["kept"], json!([]), "R4: nothing kept; got {added}");
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(
        v6["kept"], "no",
        "never kept, not fingerprint only; got {v6}"
    );
    let r = p.json(&["file", "removable", "F6"]);
    assert_eq!(r["file"], "F6", "{r}");
    std::fs::remove_file(p.repo.join("extra.tsv")).unwrap();
    let c = p.json(&["claim", "check", "C11"]);
    assert_eq!(
        c["verdict"]["evidence"]["outcome"], "not_checkable",
        "7.3's Removable and deleted, not kept column; got {c}"
    );
    assert_eq!(
        c["verdict"]["evidence"]["detail"],
        json!("0 F6@v1: removable and deleted, not kept"),
        "7.3's reason for the column, reached by a version never kept; got {c}"
    );
}

/// The guide audit's ways on: `tm table spec` on a file whose latest
/// version is not kept and whose file on disk differs is `E3203`, with the
/// version's own state (`ops::bytes_missing`) and the scan that versions
/// the file; after that `tm status` the spec is set on the new version.
#[test]
fn table_spec_on_a_changed_unkept_file_names_the_scan_that_versions_it() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let text = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        text.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let spec = [
        "table",
        "spec",
        "extra.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ];
    let (exit, obj) = p.refused(&spec);
    let message = obj["message"].as_str().unwrap_or_default();
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3203")), "{obj}");
    assert!(
        message.contains("extra.tsv on disk does not hash to")
            && message.contains("its bytes are not kept")
            && message.contains("run `tm status` to version the file first"),
        "looked for the file's state and the scan that versions it; got {message}"
    );
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F6@v2"]), "{v}");
    p.ok(&spec);
}

/// Re-audit addendum 2's punch list, item 6: a `cells` citation of a kept
/// version whose object is gone from the record and whose file no longer
/// matches is refused by `tm claim check` with `E3203` through the pinned
/// key test, and the message states the version's own kept state and what
/// is at its path, each true for it (`ops::bytes_missing`).
#[test]
fn the_e3203_of_a_kept_version_whose_object_is_gone_says_so_and_what_is_on_disk() {
    let p = Project::fixture();
    let v = version_entry(&p, "F2", "F2@v1");
    assert_eq!(v["kept"], "bytes", "C7 and C10 kept F2@v1; got {v}");
    let hex = v["fingerprint"].as_str().unwrap()["sha256:".len()..].to_owned();
    let object = p
        .tmp
        .path()
        .join("record/objects/sha256")
        .join(&hex[..2])
        .join(format!("{}.zst", &hex[2..]));
    std::fs::remove_file(&object).unwrap();
    let text = std::fs::read_to_string(p.repo.join("samples.tsv")).unwrap();
    std::fs::write(
        p.repo.join("samples.tsv"),
        text.replace("S5\ttreated\t2", "S7\ttreated\t2"),
    )
    .unwrap();
    let (exit, obj) = p.refused(&["claim", "check", "C10"]);
    let message = obj["message"].as_str().unwrap_or_default();
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E3203")),
        "the pinned key test needs the table and its bytes are gone; got {obj}"
    );
    assert!(
        message.contains("samples.tsv on disk does not hash to")
            && message.contains("its kept object is not in the record")
            && !message.contains("not kept"),
        "looked for the file's state and the kept object, and no \"not kept\" of a kept version; got {message}"
    );
    std::fs::remove_file(p.repo.join("samples.tsv")).unwrap();
    let (_, obj) = p.refused(&["claim", "check", "C10"]);
    let message = obj["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("samples.tsv is not on disk")
            && message.contains("its kept object is not in the record"),
        "looked for the missing file and the kept object; got {message}"
    );
}

/// m5 (p8-prep review; the guide audit's `tm table spec` way on): the two
/// cases `table_spec_on_a_changed_unkept_file_names_the_scan_that_versions_it`
/// does not reach. A missing file is `E3203` with no way on, since no scan
/// versions a missing file. A file whose stat cache row on this index holds
/// a fingerprint other than the latest version's, here because a second
/// index (a second cache root over the one record, 3.4) recorded F6@v2 and
/// the file changed again, names `tm status --refresh --hash`, after which
/// the spec is set.
#[test]
fn table_spec_names_no_scan_for_a_missing_file_and_refresh_hash_after_another_indexs_version() {
    let p = Project::fixture();
    let spec = |path: &str| -> Vec<String> {
        [
            "table",
            "spec",
            path,
            "--key",
            "gene_id",
            "--types",
            "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
            "--missing",
            "padj:NA",
        ]
        .map(str::to_owned)
        .to_vec()
    };
    let refused = |args: &[String]| {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        p.refused(&args)
    };

    assert_eq!(register_copy(&p, "gone.tsv"), "F6@v1");
    std::fs::remove_file(p.repo.join("gone.tsv")).unwrap();
    let (exit, obj) = refused(&spec("gone.tsv"));
    let message = obj["message"].as_str().unwrap_or_default();
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3203")), "{obj}");
    assert!(
        message.contains("gone.tsv is not on disk")
            && message.contains("its bytes are not kept")
            && !message.contains("tm status"),
        "looked for the missing file's state and no scan named; got {message}"
    );

    assert_eq!(register_copy(&p, "extra.tsv"), "F7@v1");
    let text = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        text.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let second_cache = p.tmp.path().join("cache2");
    std::fs::create_dir_all(&second_cache).unwrap();
    let out = p
        .tm()
        .env("XDG_CACHE_HOME", &second_cache)
        .args(["status", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "tm status on the second index: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F7@v2"]),
        "the second index records the edit; got {v}"
    );
    std::fs::write(
        p.repo.join("extra.tsv"),
        text.replace("G10\t-2.40", "G10\t-2.60"),
    )
    .unwrap();
    let (exit, obj) = refused(&spec("extra.tsv"));
    let message = obj["message"].as_str().unwrap_or_default();
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3203")), "{obj}");
    assert!(
        message.contains("extra.tsv on disk does not hash to")
            && message.contains("run `tm status --refresh --hash` to version the file first"),
        "looked for the --refresh --hash way on, this index's row holding F7@v1's fingerprint; got {message}"
    );
    let v = p.json(&["status", "--refresh", "--hash"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F7@v3"]), "{v}");
    let args = spec("extra.tsv");
    p.ok(&args.iter().map(String::as_str).collect::<Vec<_>>());
}

/// m5 (p8-prep review; punch list item 6, `ops::bytes_missing`): the two
/// clauses of the `E3203` message no test reached, each true of its case.
/// A version kept as its fingerprint only, its file edited, read by
/// `tm table preview` (`files.rows`): "only its fingerprint is kept". A
/// directory version, read as one file by `tm file panels`: "is a
/// directory, which is never read as one file".
#[test]
fn the_e3203_says_only_its_fingerprint_is_kept_and_a_directory_is_never_read_as_one_file() {
    let p = Project::fixture_after(|p| {
        p.ok(&["file", "keep", "F2@v1", "--fingerprint-only"]);
    });
    let text = std::fs::read_to_string(p.repo.join("samples.tsv")).unwrap();
    std::fs::write(
        p.repo.join("samples.tsv"),
        text.replace("S5\ttreated\t2", "S7\ttreated\t2"),
    )
    .unwrap();
    let (exit, obj) = p.refused(&["table", "preview", "F2@v1", "--limit", "2"]);
    let message = obj["message"].as_str().unwrap_or_default();
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3203")), "{obj}");
    assert!(
        message.contains("samples.tsv on disk does not hash to")
            && message.contains("only its fingerprint is kept"),
        "looked for the file's state and the fingerprint-only kept state; got {message}"
    );

    std::fs::create_dir_all(p.repo.join("raw")).unwrap();
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "raw",
        "--title",
        "Raw reads",
        "--description",
        "A directory of one file",
    ]);
    assert_eq!(r["version"]["version"], "F6@v1", "{r}");
    let (exit, obj) = p.refused(&["file", "panels", "F6@v1", "A"]);
    let message = obj["message"].as_str().unwrap_or_default();
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3203")), "{obj}");
    assert!(
        message.contains("raw is a directory, which is never read as one file")
            && message.contains("its bytes are not kept"),
        "looked for the directory clause; got {message}"
    );
}

/// Register `name`, de.tsv's table with one row more (a file no claim
/// cites yet, whose bytes differ from every fixture file's: the object
/// store is content-addressed, 11.21, so a byte-identical copy would share
/// F1@v1's object).
fn register_copy(p: &Project, name: &str) -> String {
    let mut text = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    text.push_str("G99\t0.10\t0.90\t1.0\n");
    std::fs::write(p.repo.join(name), text).unwrap();
    let r = p.json(&[
        "file",
        "register",
        name,
        "--title",
        "A copy of de.tsv",
        "--description",
        "Registered after the fixture's claims",
    ]);
    r["version"]["version"].as_str().unwrap().to_owned()
}

/// Section 9's `claim.add` row (owner ruling A, 2026-12-12; 7.1; D4): the
/// fixture's adds kept the five cited versions (`file show` reports each
/// kept, with reason `promotion` on its `file.kept`); a further claim
/// citing a kept version keeps nothing and adds no object; a claim citing
/// a version no claim cited yet keeps it, in the add's own output; and
/// after `de.tsv` is deleted `tm claim check C1` still holds, from the
/// kept bytes.
#[test]
fn claim_add_keeps_each_cited_version_once_and_a_check_holds_from_the_kept_bytes() {
    let p = Project::fixture();
    for (file, handle) in [
        ("F1", "F1@v1"),
        ("F2", "F2@v1"),
        ("F3", "F3@v1"),
        ("F4", "F4@v1"),
        ("F5", "F5@v1"),
    ] {
        let v = version_entry(&p, file, handle);
        assert_eq!(
            v["kept"], "bytes",
            "looked for {handle} kept by the first claim citing it; got {v}"
        );
    }
    assert_eq!(kept_objects(&p), 5, "one object per cited version");
    let again = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "Differential expression was measured per gene",
        "--cited",
        "F1@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(again["ref"], "C11", "{again}");
    assert_eq!(
        again["kept"],
        json!([]),
        "a second claim citing F1@v1 keeps nothing (the version is kept already); got {again}"
    );
    assert_eq!(kept_objects(&p), 5, "no second object for F1@v1");
    let extra = register_copy(&p, "extra.tsv");
    assert_eq!(extra, "F6@v1");
    let first = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured too",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(first["ref"], "C12", "{first}");
    assert_eq!(
        first["kept"][0]["version"], "F6@v1",
        "the first claim citing F6@v1 keeps it; got {first}"
    );
    assert!(
        first["kept"][0]["event"]
            .as_str()
            .is_some_and(|e| e.starts_with("sha256:")),
        "{first}"
    );
    assert_eq!(kept_objects(&p), 6, "{first}");
    let text = p.ok(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured twice",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert!(
        !text.contains("kept F6@v1"),
        "a second claim citing F6@v1 prints no keep; got {text}"
    );
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(v6["kept"], "bytes", "{v6}");
    std::fs::remove_file(p.repo.join("de.tsv")).unwrap();
    let c = p.json(&["claim", "check", "C1"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["assertion"]["outcome"]
        ),
        (&json!("holds"), &json!("holds")),
        "with de.tsv gone C1 is checked over F1@v1's kept bytes (7.3's first column); got {c}"
    );
}

/// 5.6 and 5.5: a version the owner kept as its fingerprint only stays so
/// through the adds (no upgrade), the claims citing it carry `evidence
/// not kept`, and with the file gone the outcome is 7.3's fingerprint-only
/// column on both checks, the reason naming the owner's choice.
#[test]
fn a_fingerprint_only_version_is_not_kept_by_the_adds_and_its_claims_carry_evidence_not_kept() {
    let p = Project::fixture_after(|p| {
        let fp = p.json(&["file", "keep", "F1@v1", "--fingerprint-only"]);
        assert_eq!(fp["fingerprint_only"], true, "{fp}");
    });
    let v1 = version_entry(&p, "F1", "F1@v1");
    assert_eq!(
        v1["kept"], "fingerprint_only",
        "no add upgraded it (5.6); got {v1}"
    );
    assert_eq!(
        kept_objects(&p),
        4,
        "F2@v1 to F5@v1 kept, F1@v1 not; the fingerprint-only keep stores no object"
    );
    let flags = p.json(&["status", "--flags", "--name", "evidence not kept"]);
    let mut subjects: Vec<&str> = flags
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["subject"].as_str().unwrap())
        .collect();
    subjects.sort_unstable();
    subjects.dedup();
    assert_eq!(subjects, ["C1", "C2", "C3", "C4", "C5", "C6"], "{flags}");
    std::fs::remove_file(p.repo.join("de.tsv")).unwrap();
    let c = p.json(&["claim", "check", "C2"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["assertion"]["outcome"],
            &c["verdict"]["assertion"]["observed"]
        ),
        (
            &json!("not_checkable"),
            &json!("not_checkable"),
            &Value::Null
        ),
        "7.3's fingerprint-only-and-missing column for a whole-file citation, the assertion not run (7.2); got {c}"
    );
    assert!(
        c["verdict"]["evidence"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("fingerprint only and missing")),
        "{c}"
    );
}

/// Section 9's `claim.add` row: a keep over `keep.budget_mib` refuses the
/// add with the keep's code, `E3202`, before any event or ref: the chain
/// head, the claim list, the next ref, and the object store are as before,
/// and the message names the two ways on.
#[test]
fn an_add_whose_keep_passes_the_budget_is_refused_with_e3202_and_writes_nothing() {
    let p = Project::fixture();
    assert_eq!(register_big_table(&p), "F6@v1");
    p.ok(&["settings", "set", "keep.budget_mib", "1"]);
    let before = head_position(&p);
    let objects = kept_objects(&p);
    let (exit, obj) = p.refused(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The big table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3202")), "{obj}");
    let message = obj["message"].as_str().unwrap();
    assert!(
        message.contains("tm file keep F6@v1 --fingerprint-only")
            && message.contains("keep.budget_mib"),
        "the message names the two ways on; got {message}"
    );
    assert_eq!(head_position(&p), before, "nothing was appended");
    assert_eq!(kept_objects(&p), objects, "nothing was copied");
    assert_eq!(p.json(&["claim", "list"]).as_array().unwrap().len(), 10);
    p.ok(&["settings", "unset", "keep.budget_mib"]);
    let next = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "Six samples were sequenced, again",
        "--cited",
        "F2@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(
        next["ref"], "C11",
        "the refused add allocated no ref; got {next}"
    );
}

/// Section 9's `claim.add` row, R4: a cited version whose file differs
/// from its pinned fingerprint at add time is not kept and the add is not
/// refused; the claim is recorded with 7.3's outcome (whole file, disk
/// differs: holds). The `evidence moved` flag is scan-derived (7.3, item
/// 66: computed from the stat cache), so it appears after `tm status`
/// scans the edit, not in the add's own flags.
#[test]
fn an_add_citing_a_version_whose_file_changed_since_registration_keeps_nothing_and_is_recorded() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let text = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        text.replace("G10\t-2.40", "G10\t-2.50"),
    )
    .unwrap();
    let added = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The extra table was measured",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(added["ref"], "C11", "{added}");
    assert_eq!(
        added["kept"],
        json!([]),
        "a version whose bytes differ is not kept; got {added}"
    );
    assert_eq!(
        added["verdict"]["evidence"]["outcome"], "holds",
        "7.3's whole-file row, disk differs; got {added}"
    );
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(v6["kept"], "no", "{v6}");
    assert_eq!(kept_objects(&p), 5);
    // 7.3 (m2; punch list items 9 and 14): the add says on standard error
    // that the disk differs and what the next scan does with it; a second
    // claim over the same version shows the line with the JSON output
    // unchanged.
    let out = p
        .tm()
        .args([
            "claim",
            "add",
            "--report",
            "report.md",
            "--sentence",
            "The extra table was measured twice",
            "--cited",
            "F6@v1",
            "--kind",
            "qualitative",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(
            "F6@v1: the file on disk differs from the pinned version; the next tm status records it as a new version, labeled metadata only if that scan finds its content unchanged from F6@v1 (for a file above hashing.inline_threshold, tm status --hash)"
        ),
        "looked for the disk-differs line on standard error; got {stderr}"
    );
    let again: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(again["ref"], "C12", "{again}");
    assert!(
        again.get("disk_differs").is_none(),
        "the JSON is unchanged (m2); got {again}"
    );
    p.ok(&["status"]);
    let moved = evidence_moved_subjects(&p);
    assert!(
        moved.contains(&"C11".to_owned()),
        "looked for evidence moved on C11 after tm status scanned the edit (7.3; item 66); got {moved:?}"
    );
}

/// The lines on standard error of a claim's add or update-text, for a
/// cited version whose file on disk differs (owner ruling on punch list
/// items 9 and 14, 2026-12-19).
fn disk_differs_lines(stderr: &str) -> Vec<&str> {
    stderr
        .lines()
        .filter(|l| l.contains("on disk differs from the pinned version"))
        .collect()
}

/// Owner ruling on punch list items 9 and 14 (2026-12-19): the line says
/// only what the next scan does and promises no flag. Item 14's case: the
/// re-sort of a kept table is recorded as F1@v2, `metadata only`, so a
/// claim citing F1@v1 meets a disk that differs from F1@v1 and holds
/// F1@v2, and the next scan records nothing; no `evidence moved` follows.
/// A directory whose file inside was edited: the scan compares the
/// directory's own stat, which the edit leaves unchanged, so the line
/// states the difference alone. (A file the next `tm status` versions is
/// the R4 test's line.)
#[test]
fn the_disk_differs_line_says_only_what_the_next_scan_does() {
    let p = Project::fixture();
    let text = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    std::fs::write(p.repo.join("de.tsv"), re_sorted(&text)).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!(["F1@v2"]), "{v}");
    assert_eq!(
        version_entry(&p, "F1", "F1@v2")["content_label"],
        "metadata_only"
    );
    let out = p
        .tm()
        .args([
            "claim",
            "add",
            "--report",
            "report.md",
            "--sentence",
            "The table lists twelve genes",
            "--cited",
            "F1@v1",
            "--kind",
            "qualitative",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        disk_differs_lines(&stderr),
        vec![
            "F1@v1: the file on disk differs from the pinned version; it holds F1@v2, already recorded, so the next scan records no new version"
        ],
        "looked for item 14's line; got {stderr}"
    );
    let added: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(added["ref"], "C11", "{added}");
    p.ok(&["status"]);
    let moved = evidence_moved_subjects(&p);
    assert!(
        !moved.contains(&"C11".to_owned()),
        "a metadata_only version stands for F1@v1: no flag follows; got {moved:?}"
    );

    std::fs::create_dir_all(p.repo.join("raw")).unwrap();
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "raw",
        "--title",
        "Raw reads",
        "--description",
        "A directory of one file",
    ]);
    assert_eq!(r["version"]["version"], "F6@v1", "{r}");
    std::fs::write(p.repo.join("raw/a.txt"), "alphA\n").unwrap();
    let out = p
        .tm()
        .args([
            "claim",
            "add",
            "--report",
            "report.md",
            "--sentence",
            "The raw reads were deposited",
            "--cited",
            "F6@v1",
            "--kind",
            "qualitative",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        disk_differs_lines(&stderr),
        vec!["F6@v1: the directory on disk differs from the pinned version"],
        "looked for the directory's line with no claim about the next scan; got {stderr}"
    );
}

/// Section 9's `claim.supersede` row: the replacement's add keeps a cited
/// version no claim cited before, as `claim.add` does.
#[test]
fn claim_supersede_keeps_the_versions_its_replacement_cites() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let s = p.json(&[
        "claim",
        "supersede",
        "C7",
        "--report",
        "report.md",
        "--sentence",
        "Six samples were sequenced, per the extra table",
        "--cited",
        "F6@v1",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(s["ref"], "C11", "{s}");
    assert_eq!(s["kept"][0]["version"], "F6@v1", "{s}");
    let v6 = version_entry(&p, "F6", "F6@v1");
    assert_eq!(v6["kept"], "bytes", "{v6}");
    assert_eq!(kept_objects(&p), 6);
}

// ------------------------------------------------------------------ file

#[test]
fn file_register_hash_show_list_and_refusals() {
    let p = Project::initialized();
    let v = p.json(&[
        "file",
        "register",
        "de.tsv",
        "--title",
        "Differential expression, cold stress",
        "--description",
        "Per-gene log2 fold change, adjusted p-value, and base mean",
        "--source",
        "fixture",
    ]);
    assert_eq!(v["file"], "F1", "{v}");
    assert_eq!(v["version"]["version"], "F1@v1", "{v}");
    assert!(
        v["version"]["fingerprint"]
            .as_str()
            .unwrap()
            .starts_with("sha256:")
    );
    p.ok(&[
        "file",
        "register",
        "samples.tsv",
        "--title",
        "Sample sheet",
        "--description",
        "Six samples, two conditions, three batches",
    ]);
    // A deferred registration has no version until tm file hash, which
    // compares a provider checksum list once (the docs' example).
    let v = p.json(&[
        "file",
        "register",
        "counts.tsv",
        "--title",
        "Raw counts",
        "--description",
        "Integer counts per gene and sample",
        "--defer-hash",
    ]);
    assert_eq!(v["file"], "F3", "{v}");
    assert!(v["version"].is_null(), "deferred: no version yet; {v}");
    let shown = p.json(&["file", "show", "F3"]);
    assert!(shown["latest_version"].is_null(), "{shown}");
    // Section 9's `table.spec` precondition "registered and has a
    // version": a spec on the deferred file is E6001 naming tm file hash.
    let (exit, obj) = p.refused(&[
        "table",
        "spec",
        "counts.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,S1:int,S2:int,S3:int,S4:int,S5:int,S6:int",
    ]);
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E6001")),
        "looked for E6001 from a spec on a file with no version yet; got {obj}"
    );
    assert!(
        obj["message"]
            .as_str()
            .is_some_and(|m| m.contains("no version yet") && m.contains("tm file hash")),
        "looked for the message to name the missing version and tm file hash; got {obj}"
    );
    let sum = sha256_hex(&p.repo.join("counts.tsv"));
    std::fs::write(p.repo.join("counts.sha256"), format!("{sum}  counts.tsv\n")).unwrap();
    let h = p.json(&["file", "hash", "F3", "--checksums", "counts.sha256"]);
    assert_eq!(h["version"]["version"], "F3@v1", "{h}");
    assert_eq!(h["checksum"]["matched"], true, "{h}");
    assert_eq!(h["checksum"]["algorithm"], "sha256", "{h}");
    assert_eq!(p.code(&["file", "hash", "F3"]), "E3005");
    let again = p.json(&["file", "hash", "F3", "--again"]);
    assert!(
        again["version"].is_null(),
        "same bytes: no version added; {again}"
    );
    // A mismatching list and an unreadable one refuse the registration.
    std::fs::write(
        p.tmp.path().join("bad.txt"),
        format!("{}  figure.pdf\n", "0".repeat(64)),
    )
    .unwrap();
    assert_eq!(
        p.code(&[
            "file",
            "register",
            "figure.pdf",
            "--title",
            "F",
            "--description",
            "F",
            "--checksums",
            p.tmp.path().join("bad.txt").to_str().unwrap(),
        ]),
        "E3004"
    );
    std::fs::write(p.tmp.path().join("odd.txt"), "not a checksum line\n").unwrap();
    assert_eq!(
        p.code(&[
            "file",
            "register",
            "figure.pdf",
            "--title",
            "F",
            "--description",
            "F",
            "--checksums",
            p.tmp.path().join("odd.txt").to_str().unwrap(),
        ]),
        "E3006"
    );
    // A list that is not there is unreadable too (section 9's
    // `file.register` row, E3006), the message saying it cannot be read,
    // and the file stays unregistered.
    let absent = p.tmp.path().join("absent.sha256");
    let (exit, obj) = p.refused(&[
        "file",
        "register",
        "figure.pdf",
        "--title",
        "F",
        "--description",
        "F",
        "--checksums",
        absent.to_str().unwrap(),
    ]);
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E3006")),
        "looked for E3006 from a checksum list that does not exist; got {obj}"
    );
    assert!(
        obj["message"]
            .as_str()
            .is_some_and(|m| m.contains("cannot be read")),
        "looked for the message to say the list cannot be read; got {obj}"
    );
    assert_eq!(
        p.code(&["file", "show", "figure.pdf"]),
        "E3007",
        "the refused registration registered nothing"
    );
    // Refusals: outside the project, an empty title, a registered path, an unknown file.
    assert_eq!(
        p.code(&[
            "file",
            "register",
            "../outside.tsv",
            "--title",
            "x",
            "--description",
            "y"
        ]),
        "E3001"
    );
    assert_eq!(
        p.code(&[
            "file",
            "register",
            "figure.png",
            "--title",
            "",
            "--description",
            "y"
        ]),
        "E3002"
    );
    assert_eq!(
        p.code(&[
            "file",
            "register",
            "de.tsv",
            "--title",
            "x",
            "--description",
            "y"
        ]),
        "E3201"
    );
    assert_eq!(p.code(&["file", "show", "F9"]), "E3007");
    assert_eq!(p.code(&["file", "lineage", "F1@v9"]), "E3007");
    // list and its filters.
    let all = p.json(&["file", "list"]);
    assert_eq!(all.as_array().unwrap().len(), 3, "{all}");
    let none = p.json(&["file", "list", "--cited", "true"]);
    assert_eq!(none.as_array().unwrap().len(), 0, "no claim yet; {none}");
    let found = p.json(&["file", "list", "--text", "samples"]);
    assert_eq!(found.as_array().unwrap().len(), 1, "{found}");
    let registered = p.json(&[
        "file",
        "list",
        "--level",
        "registered",
        "--kind",
        "input",
        "--retired",
        "false",
    ]);
    assert_eq!(registered.as_array().unwrap().len(), 3, "{registered}");
    let versions = p.json(&["file", "versions", "de.tsv"]);
    assert_eq!(
        versions["versions"].as_array().unwrap().len(),
        1,
        "{versions}"
    );
    let text = p.ok(&["file", "show", "F1"]);
    assert!(text.contains("\"path\": \"de.tsv\""), "{text}");
}

#[test]
fn file_rows_lineage_keep_removable_rename_panels_and_restore() {
    let p = Project::fixture();
    // Rows by range and by key, the columns filter, and the refusals.
    let rows = p.json(&["file", "rows", "F1@v1", "--start", "0", "--limit", "3"]);
    assert_eq!(rows["rows"].as_array().unwrap().len(), 3, "{rows}");
    assert_eq!(rows["row_count"], 12, "{rows}");
    assert_eq!(
        rows["rows"][0]["values"][0]["v"], "G01",
        "key order; {rows}"
    );
    let by_key = p.json(&["file", "rows", "F1@v1#gene_id=G10", "--columns", "padj"]);
    assert_eq!(by_key["rows"].as_array().unwrap().len(), 1, "{by_key}");
    assert_eq!(by_key["columns"][0]["name"], "padj", "{by_key}");
    let two = p.json(&["file", "rows", "F1@v1#gene_id=G01", "F1@v1#gene_id=G02"]);
    assert_eq!(two["rows"].as_array().unwrap().len(), 2, "{two}");
    assert_eq!(
        p.code(&["file", "rows", "F1@v1", "F1@v1#gene_id=G01"]),
        "E6007"
    );
    assert_eq!(p.code(&["file", "rows", "F1@v1#nope=G01"]), "E6007");
    assert_eq!(
        p.code(&["file", "rows", "F1@v1", "--columns", "nope"]),
        "E6005"
    );
    assert_eq!(
        p.code(&["file", "rows", "F4@v1"]),
        "E6001",
        "a file with no parse spec"
    );
    // Lineage: the registered input is the only node in gate A.
    let plain = p.json(&["file", "lineage", "F1@v1"]);
    assert!(plain["depth"].is_null(), "{plain}");
    let lin = p.json(&["file", "lineage", "F1@v1", "--depth", "3"]);
    assert_eq!(lin["nodes"].as_array().unwrap().len(), 1, "{lin}");
    assert_eq!(lin["nodes"][0]["kind"], "registered_input", "{lin}");
    assert_eq!(lin["depth"], 3, "{lin}");
    // Every version the ten claims cite was kept by its first citing
    // claim's add (7.1), so an owner keep of F2@v1 is refused as a
    // transition; a file registered afterwards is kept by hand, and a
    // second one as its fingerprint only (the docs' section 8).
    let shown = p.json(&["file", "show", "F2"]);
    assert_eq!(
        shown["versions"][0]["kept"], "bytes",
        "F2@v1 was kept by C7's add; {shown}"
    );
    assert_eq!(p.code(&["file", "keep", "F2@v1"]), "E3201");
    for (name, handle) in [("extra.tsv", "F6"), ("extra2.tsv", "F7")] {
        std::fs::copy(p.repo.join("de.tsv"), p.repo.join(name)).unwrap();
        let r = p.json(&[
            "file",
            "register",
            name,
            "--title",
            "Extra copy",
            "--description",
            "A copy of de.tsv registered after the claims",
        ]);
        assert_eq!(r["file"], handle, "{r}");
    }
    let kept = p.json(&["file", "keep", "F6@v1"]);
    assert_eq!(kept["kept"], true, "{kept}");
    assert_eq!(p.code(&["file", "keep", "F6@v1"]), "E3201");
    let fp = p.json(&["file", "keep", "F7", "--fingerprint-only"]);
    assert_eq!(fp["fingerprint_only"], true, "{fp}");
    let shown = p.json(&["file", "show", "F6"]);
    assert_eq!(shown["versions"][0]["kept"], "bytes", "{shown}");
    let shown = p.json(&["file", "show", "F7"]);
    assert_eq!(shown["versions"][0]["kept"], "fingerprint_only", "{shown}");
    // Removable, twice is a transition refusal; restore is E3201 in gate A
    // (nothing retires a file before gate C).
    let r = p.json(&["file", "removable", "F3"]);
    assert_eq!(r["file"], "F3", "{r}");
    assert_eq!(p.code(&["file", "removable", "F3"]), "E3201");
    assert_eq!(p.code(&["file", "restore", "F1"]), "E3201");
    // Rename keeps versions.
    std::fs::rename(p.repo.join("counts.tsv"), p.repo.join("raw_counts.tsv")).unwrap();
    let r = p.json(&["file", "rename", "F3", "raw_counts.tsv"]);
    assert_eq!(r["path"], "raw_counts.tsv", "{r}");
    let shown = p.json(&["file", "show", "F3"]);
    assert_eq!(shown["versions"].as_array().unwrap().len(), 1, "{shown}");
    // A rename onto a path another file holds is E3201 (section 9's
    // `file.rename` row), the message naming the registered path, and F1
    // keeps its own path.
    let (exit, obj) = p.refused(&["file", "rename", "F1", "raw_counts.tsv"]);
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E3201")),
        "looked for E3201 from a rename onto F3's path; got {obj}"
    );
    assert!(
        obj["message"]
            .as_str()
            .is_some_and(|m| m.contains("raw_counts.tsv is already registered")),
        "looked for the message to say raw_counts.tsv is already registered; got {obj}"
    );
    let shown = p.json(&["file", "show", "F1"]);
    assert_eq!(
        shown["path"], "de.tsv",
        "the refused rename left F1 at its path; got {shown}"
    );
    // A keep over keep.budget_mib is refused (E3202): a 2 MiB file against a 1 MiB budget.
    std::fs::write(p.repo.join("big.bin"), vec![7u8; 2 * 1024 * 1024]).unwrap();
    let big = p.json(&[
        "file",
        "register",
        "big.bin",
        "--title",
        "Big",
        "--description",
        "Two MiB",
    ]);
    let big_version = big["version"]["version"].as_str().unwrap().to_owned();
    p.ok(&["settings", "set", "keep.budget_mib", "1"]);
    assert_eq!(p.code(&["file", "keep", &big_version]), "E3202");
    p.ok(&["settings", "unset", "keep.budget_mib"]);
    // Panels: on a table is E3301; on the image they are registered.
    assert_eq!(p.code(&["file", "panels", "F1", "A"]), "E3301");
    let shown = p.json(&["file", "show", "F5"]);
    assert_eq!(shown["versions"][0]["panels"], json!(["A", "B"]), "{shown}");
}

// ----------------------------------------------------------------- table

#[test]
fn table_spec_preview_and_describe() {
    let p = Project::fixture();
    let shown = p.json(&["file", "show", "F1"]);
    let cols = shown["parse_spec"]["spec"]["columns"].as_array().unwrap();
    assert_eq!(
        cols[2]["scale"], 4,
        "padj's largest scale seen is 4; {shown}"
    );
    assert_eq!(cols[2]["missing"], json!(["NA"]), "{shown}");
    assert_eq!(
        shown["parse_spec"]["spec"]["key"],
        json!(["gene_id"]),
        "{shown}"
    );
    // Preview by range, by key, and by steps.
    let pre = p.json(&["table", "preview", "F2@v1", "--limit", "2"]);
    assert_eq!(pre["rows"].as_array().unwrap().len(), 2, "{pre}");
    let pre = p.json(&["table", "preview", "F1@v1", "--limit", "3"]);
    assert_eq!(pre["rows"].as_array().unwrap().len(), 3, "{pre}");
    assert_eq!(pre["row_count"], 12, "{pre}");
    let pre = p.json(&["table", "preview", "F2@v1#condition=treated#batch=2"]);
    assert_eq!(pre["rows"][0]["values"][0]["v"], "S5", "{pre}");
    let steps = p.json(&["table", "preview", "--steps", "claims/1/steps.json"]);
    let counts: Vec<u64> = steps["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["row_count"].as_u64().unwrap())
        .collect();
    assert_eq!(
        counts,
        [12, 8, 8, 5],
        "step 0 then filter, sort, take; {steps}"
    );
    assert!(steps["error"].is_null(), "{steps}");
    let d = p.json(&["table", "describe", "--steps", "claims/1/steps.json"]);
    assert_eq!(d["valid"], true, "{d}");
    assert_eq!(
        d["descriptions"][0], "Keep rows where padj < 0.05 (missing values excluded).",
        "the count-free form; {d}"
    );
    // A steps file naming an unknown column is invalid, with the code and field.
    std::fs::write(
        p.repo.join("bad-steps.json"),
        r#"{"steps":1,"tables":{"de":"F1@v1"},"from":"de","ops":[{"op":"filter","v":1,"where":"nope < 1"}]}"#,
    )
    .unwrap();
    let d = p.json(&["table", "describe", "--steps", "bad-steps.json"]);
    assert_eq!(d["valid"], false, "{d}");
    assert_eq!(d["error"]["code"], "E6005", "{d}");
    // Spec refusals: a duplicate key, a cell that is not its type, an unknown
    // column, an unknown type, a format that cannot be told (E3105).
    let q = Project::initialized();
    q.ok(&[
        "file",
        "register",
        "samples.tsv",
        "--title",
        "S",
        "--description",
        "S",
    ]);
    q.ok(&[
        "file",
        "register",
        "de.tsv",
        "--title",
        "D",
        "--description",
        "D",
    ]);
    assert_eq!(
        q.code(&[
            "table",
            "spec",
            "samples.tsv",
            "--key",
            "condition",
            "--types",
            "sample_id:str,condition:str,batch:int"
        ]),
        "E3101"
    );
    assert_eq!(
        q.code(&[
            "table",
            "spec",
            "de.tsv",
            "--key",
            "gene_id",
            "--types",
            "gene_id:str,log2FoldChange:int,padj:dec,baseMean:dec",
            "--missing",
            "padj:NA"
        ]),
        "E3102"
    );
    assert_eq!(
        q.code(&[
            "table",
            "spec",
            "de.tsv",
            "--key",
            "gene_id",
            "--types",
            "gene_id:str,nope:dec,padj:dec,baseMean:dec"
        ]),
        "E3103"
    );
    assert_eq!(
        q.code(&[
            "table",
            "spec",
            "de.tsv",
            "--key",
            "gene_id",
            "--types",
            "gene_id:text"
        ]),
        "E3105"
    );
    assert_eq!(
        q.code(&[
            "table",
            "spec",
            "figure.pdf",
            "--key",
            "x",
            "--types",
            "x:str",
            "--format",
            "csv"
        ]),
        "E3007",
        "figure.pdf is not registered in this project"
    );
    q.ok(&[
        "file",
        "register",
        "figure.pdf",
        "--title",
        "P",
        "--description",
        "P",
    ]);
    // The draft rule is the Core's (item 83, review m3): an extension that
    // tells no format is its E3105, not a usage fault, and the message
    // names --format.
    let (exit, obj) = q.refused(&[
        "table",
        "spec",
        "figure.pdf",
        "--key",
        "x",
        "--types",
        "x:str",
    ]);
    assert_eq!(
        (exit, obj["code"].as_str().unwrap()),
        (1, "E3105"),
        "looked for the Core's E3105 for .pdf without --format; got {obj}"
    );
    assert!(
        obj["message"].as_str().unwrap().contains("--format"),
        "looked for --format in the message; got {obj}"
    );
}

/// M7 (p8-prep review; item 83's draft rule, "the format from the file's
/// extension"): `tm table spec F1` without `--format` takes the format from
/// F1's path, `de.tsv`, as `tm table spec de.tsv` does; the handle's own
/// text has no extension.
#[test]
fn table_spec_by_handle_takes_the_format_from_the_files_path() {
    let p = Project::initialized();
    p.ok(&[
        "file",
        "register",
        "de.tsv",
        "--title",
        "D",
        "--description",
        "D",
    ]);
    let v = p.json(&[
        "table",
        "spec",
        "F1",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    assert_eq!(
        (&v["spec"]["format"], &v["rows"]),
        (&json!("tsv"), &json!(12)),
        "looked for tm table spec F1 to read de.tsv as tsv, 12 rows; got {v}"
    );
    let shown = p.json(&["file", "show", "F1"]);
    assert_eq!(
        shown["parse_spec"]["spec"]["format"], "tsv",
        "the recorded spec is tsv; got {shown}"
    );
}

/// Three bodies and names a text table may have, at `tm table spec` and
/// `tm status`. A Latin-1 body (`0xE9` in a cell) is bytes not of the
/// spec's format: `E3102` naming the table at `tm table spec` (item 47;
/// `E3104` is a spec whose `encoding` is not `utf-8`, which the command
/// never drafts), and the registered version `tm status` finds unchanged.
/// A header with no rows parses as a spec of zero rows, a `dec` column's
/// scale the draft's 0, recorded and read back. A path that is not UTF-8
/// is `E3003` where the Core first sees it: at registration
/// (`project.relative`), and for an entry of a registered directory at the
/// status scan that hashes it (`Manifest::build`); `tm table spec` takes
/// its `PATH` as text, so such an argument is a usage error before the
/// Core sees it (exit 2, the encoding named).
#[test]
fn table_spec_and_status_over_a_latin1_body_an_empty_body_and_a_non_utf8_path() {
    use std::os::unix::ffi::OsStrExt as _;

    let p = Project::initialized();
    std::fs::write(p.repo.join("latin1.tsv"), b"gene_id\tname\nG01\tcaf\xE9\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "latin1.tsv",
        "--title",
        "Latin-1",
        "--description",
        "A cell in Latin-1",
    ]);
    assert_eq!(r["file"], "F1", "{r}");
    let (exit, obj) = p.refused(&[
        "table",
        "spec",
        "latin1.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,name:str",
    ]);
    assert_eq!((exit, obj["code"].as_str()), (1, Some("E3102")), "{obj}");
    assert!(
        obj["message"]
            .as_str()
            .is_some_and(|m| m.contains("cannot read the text table")),
        "the table-level message names the condition; got {obj}"
    );
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!([]),
        "the Latin-1 file is the version registered, unchanged; got {v}"
    );

    std::fs::write(p.repo.join("empty.tsv"), "gene_id\tvalue\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "empty.tsv",
        "--title",
        "Empty",
        "--description",
        "A header and no rows",
    ]);
    assert_eq!(r["file"], "F2", "{r}");
    let v = p.json(&[
        "table",
        "spec",
        "empty.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,value:dec",
    ]);
    assert_eq!(
        (&v["rows"], &v["spec"]["columns"][1]["scale"]),
        (&json!(0), &json!(0)),
        "a header with no rows is a spec of zero rows at the draft's scale; got {v}"
    );
    let shown = p.json(&["file", "show", "F2"]);
    assert_eq!(
        shown["parse_spec"]["spec"]["key"],
        json!(["gene_id"]),
        "the zero-row spec is recorded; got {shown}"
    );
    let v = p.json(&["status"]);
    assert_eq!(v["scan"]["new_versions"], json!([]), "{v}");

    let odd = std::ffi::OsStr::from_bytes(b"caf\xE9.tsv");
    std::fs::write(p.repo.join(odd), "gene_id\tvalue\nG01\t1\n").unwrap();
    let out = p
        .tm()
        .args(["file", "register"])
        .arg(odd)
        .args([
            "--title",
            "Odd",
            "--description",
            "A non-UTF-8 name",
            "--json",
        ])
        .output()
        .unwrap();
    let obj: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "looked for the 11.12 error object from tm file register over a non-UTF-8 path; got {e}: {}",
            excerpt(&String::from_utf8_lossy(&out.stdout))
        )
    });
    assert_eq!(
        (out.status.code(), obj["code"].as_str()),
        (Some(1), Some("E3003")),
        "{obj}"
    );
    let out = p
        .tm()
        .args(["table", "spec"])
        .arg(odd)
        .args(["--key", "gene_id", "--types", "gene_id:str,value:int"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        (out.status.code(), stderr.contains("UTF-8")),
        (Some(2), true),
        "a non-UTF-8 PATH is a usage error naming the encoding; got exit {:?} with stderr {stderr}",
        out.status.code()
    );
    std::fs::create_dir_all(p.repo.join("raw")).unwrap();
    std::fs::write(p.repo.join("raw/a.txt"), "alpha\n").unwrap();
    let r = p.json(&[
        "file",
        "register",
        "raw",
        "--title",
        "Raw",
        "--description",
        "A directory",
    ]);
    assert_eq!(r["file"], "F3", "{r}");
    std::fs::write(p.repo.join("raw").join(odd), "beta\n").unwrap();
    assert_eq!(
        p.code(&["status", "--refresh"]),
        "E3003",
        "the scan that hashes the directory meets the non-UTF-8 entry"
    );
}

// ----------------------------------------------------------------- claim

#[test]
fn claim_add_gives_the_fixture_its_ten_verdicts() {
    let p = shared();
    let expected: Value =
        serde_json::from_str(&std::fs::read_to_string(p.repo.join("expected.json")).unwrap())
            .unwrap();
    let list = p.json(&["claim", "list"]);
    assert_eq!(list.as_array().unwrap().len(), 10, "{list}");
    for n in 1..=10 {
        let want = &expected["claims"][n.to_string()];
        let claim = list
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["ref"] == format!("C{n}"))
            .unwrap_or_else(|| panic!("looked for C{n} in claim list; got {list}"));
        assert_eq!(
            claim["verdict"]["evidence"], want["verdict"]["evidence"],
            "C{n}: evidence outcome per fixtures/README.md; got {}",
            claim["verdict"]
        );
        assert_eq!(
            claim["verdict"]["assertion"], want["verdict"]["assertion"],
            "C{n}: assertion outcome per fixtures/README.md; got {}",
            claim["verdict"]
        );
        let mut flags: Vec<String> = claim["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["name"].as_str().unwrap().to_owned())
            .collect();
        flags.sort();
        let mut want_flags: Vec<String> = want["flags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap().to_owned())
            .collect();
        want_flags.sort();
        assert_eq!(flags, want_flags, "C{n}: flags after the add");
    }
    // The text form prints the verdict and the per-step row counts (CUJ 6).
    let q = Project::initialized();
    q.ok(&[
        "file",
        "register",
        "de.tsv",
        "--title",
        "DE",
        "--description",
        "DE",
    ]);
    q.ok(&[
        "table",
        "spec",
        "de.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    q.ok(&["report", "add", "report.md"]);
    let args = q.claim_args(1);
    let mut full = vec!["claim".to_owned(), "add".to_owned()];
    full.extend(args);
    let refs: Vec<&str> = full.iter().map(String::as_str).collect();
    let text = q.ok(&refs);
    assert!(text.contains("C1 added"), "{text}");
    assert!(text.contains("assertion: holds"), "{text}");
    assert!(
        text.contains("step 3: take -> 5 rows"),
        "the per-step row counts; {text}"
    );
}

/// 7.3's page and panel rows, first column, "fails otherwise", and the
/// `E6003` sentence under the table (`docs/user/claims.md`, "Citations"):
/// a page beyond the pinned version's page count (`figure.pdf` has two)
/// and a panel not registered on the pinned image version are accepted by
/// `tm claim add` and recorded with evidence `fails`, the detail naming
/// the citation by its position from 0, with `promoted, not reviewed` as
/// the claim's only flag; `tm claim check` records the same; a cells
/// citation whose key is absent is refused at add time with `E6003` and
/// records no claim.
#[test]
fn a_page_beyond_the_count_or_a_panel_not_registered_is_evidence_fails_and_an_absent_key_is_e6003()
{
    let p = Project::fixture();
    let page = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "The ninth page of the figure shows the treated samples",
        "--cited",
        "F4@v1#page=9",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(page["ref"], "C11", "{page}");
    assert_eq!(
        (
            &page["verdict"]["evidence"]["outcome"],
            &page["verdict"]["evidence"]["detail"]
        ),
        (
            &json!("fails"),
            &json!("0 F4@v1: page beyond the page count")
        ),
        "7.3's page row, first column: page 9 of a two-page PDF fails with the documented detail; got {page}"
    );
    assert!(
        page["verdict"]["assertion"].is_null(),
        "a qualitative claim has no assertion check; got {page}"
    );
    let panel = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "Panel Z shows the treated samples",
        "--cited",
        "F5@v1#panel=Z",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(panel["ref"], "C12", "{panel}");
    assert_eq!(
        (
            &panel["verdict"]["evidence"]["outcome"],
            &panel["verdict"]["evidence"]["detail"]
        ),
        (&json!("fails"), &json!("0 F5@v1: panel not registered")),
        "7.3's panel row, first column: a label not among F5@v1's panels fails with the documented detail; got {panel}"
    );
    for claim_ref in ["C11", "C12"] {
        let flags = claim_flag_names(&p, claim_ref);
        assert_eq!(
            flags,
            vec!["promoted, not reviewed".to_owned()],
            "a failing evidence check raises no flag of its own on {claim_ref}; got {flags:?}"
        );
        let c = p.json(&["claim", "check", claim_ref]);
        assert_eq!(
            c["verdict"]["evidence"]["outcome"], "fails",
            "{claim_ref}: the re-check records the same outcome; got {c}"
        );
    }
    let names = p.json(&["status", "--flags"]);
    let on_new: Vec<&Value> = names
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["subject"] == "C11" || f["subject"] == "C12")
        .filter(|f| f["name"] != "promoted, not reviewed")
        .collect();
    assert_eq!(
        on_new,
        Vec::<&Value>::new(),
        "tm status --flags lists nothing else on the two claims"
    );
    // A cells citation whose key is absent is the typo 7.3 names: E6003
    // at add, the message naming the version and the key, no claim added.
    let (exit, obj) = p.refused(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "G99 is not in the table",
        "--cited",
        "F1@v1#gene_id=G99",
        "--kind",
        "qualitative",
    ]);
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E6003")),
        "looked for E6003 from a key absent at add time; got {obj}"
    );
    assert!(
        obj["message"]
            .as_str()
            .is_some_and(|m| m.contains("F1@v1 has no row with key") && m.contains("G99")),
        "looked for the message to name the version and the key; got {obj}"
    );
    let list = p.json(&["claim", "list"]);
    assert_eq!(
        list.as_array().unwrap().len(),
        12,
        "the refused add recorded no claim; got {list}"
    );
}

#[test]
fn claim_read_verbs_show_evidence_history_citing_rows_and_list_filters() {
    let p = shared();
    let show = p.json(&["claim", "show", "C1"]);
    assert_eq!(show["kind"], "quantitative", "{show}");
    assert_eq!(show["verdicts"].as_array().unwrap().len(), 1, "{show}");
    assert_eq!(show["spans"].as_array().unwrap().len(), 1, "{show}");
    let limited = p.json(&["claim", "show", "C1", "--limit", "2"]);
    let v = &limited["verdicts"][0];
    assert_eq!(
        v["body"]["key_map"].as_array().unwrap().len(),
        2,
        "cut to the limit; {v}"
    );
    assert_eq!(v["key_map_count"], 5, "the true length; {v}");
    let ev = p.json(&["claim", "evidence", "C1", "--limit", "3"]);
    assert_eq!(
        ev["steps"].as_array().unwrap().len(),
        4,
        "step 0 and three ops; {ev}"
    );
    assert_eq!(
        ev["steps"][0]["rows"].as_array().unwrap().len(),
        3,
        "capped at the limit; {ev}"
    );
    assert_eq!(ev["steps"][0]["row_count"], 12, "{ev}");
    assert_eq!(ev["verdict"], "holds", "{ev}");
    let hist = p.json(&["claim", "history", "C2"]);
    let types: Vec<&str> = hist
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["type"].as_str().unwrap())
        .collect();
    assert_eq!(types, ["claim.added", "claim.checked"], "{hist}");
    let plain = p.json(&["claim", "citing-rows", "C1"]);
    assert_eq!(
        plain["limit"], 500,
        "the default limit is view.rows_per_page; {plain}"
    );
    let citing = p.json(&["claim", "citing-rows", "C1", "--limit", "2"]);
    assert_eq!(citing["applies"], true, "{citing}");
    assert_eq!(citing["version"], "F1@v1", "{citing}");
    assert_eq!(citing["limit"], 2, "{citing}");
    let grouped = p.json(&["claim", "citing-rows", "C3"]);
    assert_eq!(
        grouped["applies"], false,
        "C3 groups, so the query does not apply; {grouped}"
    );
    let failing = p.json(&["claim", "list", "--flag", "assertion fails"]);
    assert_eq!(failing.as_array().unwrap().len(), 1, "{failing}");
    assert_eq!(failing[0]["ref"], "C2", "{failing}");
    let qual = p.json(&["claim", "list", "--kind", "qualitative"]);
    assert_eq!(qual.as_array().unwrap().len(), 3, "C7, C8, C9; {qual}");
    let f2 = p.json(&["claim", "list", "--cited", "F2@v1"]);
    assert_eq!(
        f2.as_array().unwrap().len(),
        2,
        "C7 and C10 cite F2@v1; {f2}"
    );
    let c1x = p.json(&["claim", "list", "--ref-prefix", "C1"]);
    assert_eq!(c1x.as_array().unwrap().len(), 2, "C1 and C10; {c1x}");
    let t1 = p.json(&["claim", "list", "--report", "T1", "--state", "added"]);
    assert_eq!(t1.as_array().unwrap().len(), 10, "{t1}");
    assert_eq!(p.code(&["claim", "show", "C99"]), "E6201");
    assert_eq!(p.code(&["claim", "evidence", "C99"]), "E6201");
    assert_eq!(p.code(&["claim", "history", "C99"]), "E6201");
    assert_eq!(p.code(&["claim", "citing-rows", "C99"]), "E6201");
}

#[test]
fn claim_add_refusals_name_their_codes() {
    let p = Project::initialized();
    p.ok(&[
        "file",
        "register",
        "de.tsv",
        "--title",
        "DE",
        "--description",
        "DE",
    ]);
    p.ok(&[
        "file",
        "register",
        "figure.png",
        "--title",
        "P",
        "--description",
        "P",
    ]);
    p.ok(&[
        "table",
        "spec",
        "de.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    p.ok(&["report", "add", "report.md"]);
    let base = |kind: &str, extra: &[&str]| -> Vec<String> {
        let mut v: Vec<String> = [
            "claim",
            "add",
            "--report",
            "report.md",
            "--sentence",
            "s",
            "--kind",
            kind,
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        v.extend(extra.iter().map(|s| (*s).to_owned()));
        v
    };
    let code = |args: Vec<String>| -> String {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        p.code(&refs)
    };
    assert_eq!(
        code(base("qualitative", &["--cited", "F1@v9"])),
        "E6001",
        "a version that does not exist"
    );
    assert_eq!(
        code(base("qualitative", &["--cited", "F7@v1"])),
        "E6001",
        "a file that does not exist"
    );
    assert_eq!(
        code(base("qualitative", &["--cited", "F1@v1#gene_id=G99"])),
        "E6003",
        "a key absent at add time"
    );
    assert_eq!(
        code(base("qualitative", &["--cited", "F1@v1#nope=G01"])),
        "E6007",
        "not a key column"
    );
    assert_eq!(
        code(base("qualitative", &["--cited", "F1@v1#gene_id=G01#x=1"])),
        "E6007",
        "too many segments"
    );
    assert_eq!(
        code(base("qualitative", &["--cited", "F2@v1#page=2"])),
        "E3302",
        "a page citation on a PNG"
    );
    assert_eq!(
        p.code(&[
            "claim",
            "add",
            "--report",
            "other.md",
            "--sentence",
            "s",
            "--kind",
            "qualitative",
            "--cited",
            "F1@v1"
        ]),
        "E6201",
        "no such report"
    );
    assert_eq!(
        code(base("qualitative", &["--cited", "F1@v1", "--ref", "C5"])),
        "E6201",
        "not the next C<n>"
    );
    // The kind must match its inputs (E6002 with field null).
    let steps = p.repo.join("claims/1/steps.json");
    let assert_file = p.repo.join("claims/1/assert.json");
    let (exit, obj) = p.refused(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "s",
        "--kind",
        "quantitative",
        "--cited",
        "F1@v1",
    ]);
    assert_eq!((exit, obj["code"].as_str().unwrap()), (1, "E6002"), "{obj}");
    assert!(obj["field"].is_null(), "{obj}");
    let (_, obj) = p.refused(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "s",
        "--kind",
        "qualitative",
        "--cited",
        "F1@v1",
        "--steps",
        steps.to_str().unwrap(),
        "--assert",
        assert_file.to_str().unwrap(),
    ]);
    assert_eq!(
        obj["code"], "E6002",
        "a qualitative claim carries no steps; {obj}"
    );
    // An assertion with steps null is checked over the rows a cells
    // citation names (11.8); with neither steps nor a cells citation the
    // claim is refused before any event (7.2, section 9: E6002 with field
    // null and a message naming `--steps`), for a quantitative and a mixed
    // claim alike, and the chain's head does not move.
    let count = p.repo.join("count.json");
    std::fs::write(
        &count,
        r#"{"assert":1,"kind":"count","op":"eq","expected":{"t":"int","v":"1"}}"#,
    )
    .unwrap();
    let head_file = walk(&p.tmp.path().join("record"))
        .into_iter()
        .find(|f| f.file_name().is_some_and(|n| n == "HEAD"))
        .expect("the record's main HEAD");
    let head_before = std::fs::read_to_string(&head_file).unwrap();
    for kind in ["quantitative", "mixed"] {
        let (exit, obj) = p.refused(&[
            "claim",
            "add",
            "--report",
            "report.md",
            "--sentence",
            "s",
            "--kind",
            kind,
            "--cited",
            "F1@v1",
            "--assert",
            count.to_str().unwrap(),
        ]);
        assert_eq!(
            (exit, obj["code"].as_str().unwrap()),
            (1, "E6002"),
            "a {kind} claim with an assertion, no steps, and no cells citation; {obj}"
        );
        assert!(obj["field"].is_null(), "{obj}");
        assert!(
            obj["message"].as_str().unwrap().contains("`--steps`"),
            "the refusal names the field; {obj}"
        );
    }
    assert_eq!(
        std::fs::read_to_string(&head_file).unwrap(),
        head_before,
        "the refusal recorded nothing"
    );
    // Unaffected: a qualitative claim with no assertion.
    let q = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "a qualitative claim",
        "--kind",
        "qualitative",
        "--cited",
        "F1@v1",
    ]);
    assert!(q["verdict"]["assertion"].is_null(), "{q}");
    let q_ref = q["ref"].as_str().unwrap().to_owned();
    let head_after_q = std::fs::read_to_string(&head_file).unwrap();
    assert_ne!(head_after_q, head_before, "the add moved the head");
    // claim.supersede builds its replacement the same way and refuses it
    // the same way (section 9: as claim.add).
    let (exit, obj) = p.refused(&[
        "claim",
        "supersede",
        &q_ref,
        "--report",
        "report.md",
        "--sentence",
        "s",
        "--kind",
        "quantitative",
        "--cited",
        "F1@v1",
        "--assert",
        count.to_str().unwrap(),
    ]);
    assert_eq!(
        (exit, obj["code"].as_str().unwrap()),
        (1, "E6002"),
        "the same claim through supersede; {obj}"
    );
    assert_eq!(
        std::fs::read_to_string(&head_file).unwrap(),
        head_after_q,
        "the supersede refusal recorded nothing"
    );
    // 7.2 (review n3): with steps null the final table is one table; cells
    // citations on two versions are refused with E6002 naming both, and
    // nothing is recorded. samples.tsv is registered here as F3 with its
    // keyed spec for the second citation.
    p.ok(&[
        "file",
        "register",
        "samples.tsv",
        "--title",
        "S",
        "--description",
        "S",
    ]);
    p.ok(&[
        "table",
        "spec",
        "samples.tsv",
        "--key",
        "condition,batch",
        "--types",
        "sample_id:str,condition:str,batch:int",
    ]);
    let head_before_two = std::fs::read_to_string(&head_file).unwrap();
    let (exit, obj) = p.refused(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "s",
        "--kind",
        "quantitative",
        "--cited",
        "F1@v1#gene_id=G01",
        "--cited",
        "F3@v1#condition=treated#batch=2",
        "--assert",
        count.to_str().unwrap(),
    ]);
    assert_eq!(
        (exit, obj["code"].as_str().unwrap()),
        (1, "E6002"),
        "looked for E6002 for cells citations on two versions with steps null; got {obj}"
    );
    let msg = obj["message"].as_str().unwrap();
    assert!(
        msg.contains("F1@v1") && msg.contains("F3@v1"),
        "looked for both versions in the message; got {obj}"
    );
    assert_eq!(
        std::fs::read_to_string(&head_file).unwrap(),
        head_before_two,
        "the refusal recorded nothing"
    );
    // Unaffected: a claim with a cells citation and no steps, whose count
    // assertion holds over the one cited row.
    let c = p.json(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "one cited row",
        "--kind",
        "quantitative",
        "--cited",
        "F1@v1#gene_id=G05",
        "--assert",
        count.to_str().unwrap(),
    ]);
    assert_eq!(
        c["verdict"]["assertion"]["outcome"], "holds",
        "a cells citation with steps null is the assertion's table; {c}"
    );
    // The steps and assertion files: not I-JSON, a float, a missing choice,
    // an unknown column, an expression that does not parse.
    std::fs::write(p.repo.join("bad.json"), "{not json").unwrap();
    assert_eq!(
        code(base(
            "quantitative",
            &[
                "--cited",
                "F1@v1",
                "--steps",
                "bad.json",
                "--assert",
                assert_file.to_str().unwrap()
            ]
        )),
        "E1003"
    );
    std::fs::write(
        p.repo.join("float.json"),
        r#"{"assert":1,"kind":"count","op":"eq","expected":1.5}"#,
    )
    .unwrap();
    assert_eq!(
        code(base(
            "quantitative",
            &["--cited", "F1@v1#gene_id=G01", "--assert", "float.json"]
        )),
        "E1001"
    );
    std::fs::write(
        p.repo.join("no-ties.json"),
        r#"{"steps":1,"tables":{"de":"F1@v1"},"from":"de","ops":[{"op":"rank","v":1,"by":"padj","dir":"asc","missing":"last","scope":"all"}]}"#,
    )
    .unwrap();
    let (_, obj) = p.refused(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "s",
        "--kind",
        "quantitative",
        "--cited",
        "F1@v1",
        "--steps",
        "no-ties.json",
        "--assert",
        assert_file.to_str().unwrap(),
    ]);
    assert_eq!(obj["code"], "E6002", "a rank without ties; {obj}");
    assert_eq!(obj["field"], "/ops/0/ties", "{obj}");
    std::fs::write(
        p.repo.join("no-col.json"),
        r#"{"steps":1,"tables":{"de":"F1@v1"},"from":"de","ops":[{"op":"filter","v":1,"where":"nope < 1"}]}"#,
    )
    .unwrap();
    assert_eq!(
        code(base(
            "quantitative",
            &[
                "--cited",
                "F1@v1",
                "--steps",
                "no-col.json",
                "--assert",
                assert_file.to_str().unwrap()
            ]
        )),
        "E6005"
    );
    std::fs::write(
        p.repo.join("bad-expr.json"),
        r#"{"steps":1,"tables":{"de":"F1@v1"},"from":"de","ops":[{"op":"filter","v":1,"where":"padj <"}]}"#,
    )
    .unwrap();
    assert_eq!(
        code(base(
            "quantitative",
            &[
                "--cited",
                "F1@v1",
                "--steps",
                "bad-expr.json",
                "--assert",
                assert_file.to_str().unwrap()
            ]
        )),
        "E6006"
    );
    std::fs::write(
        p.repo.join("bad-type.json"),
        r#"{"assert":1,"kind":"value","row":[{"t":"str","v":"G01"}],"column":"padj","op":"eq","expected":{"t":"str","v":"x"}}"#,
    )
    .unwrap();
    assert_eq!(
        code(base(
            "quantitative",
            &["--cited", "F1@v1#gene_id=G01", "--assert", "bad-type.json"]
        )),
        "E6004",
        "a str expected against a dec column"
    );
    std::fs::write(
        p.repo.join("bad-tv.json"),
        r#"{"assert":1,"kind":"count","op":"eq","expected":{"t":"int","v":"1e3"}}"#,
    )
    .unwrap();
    assert_eq!(
        code(base(
            "quantitative",
            &["--cited", "F1@v1#gene_id=G01", "--assert", "bad-tv.json"]
        )),
        "E1004",
        "a typed value with an exponent"
    );
}

/// The claim lifecycle verbs of section 9 (CUJ 5a to 5c; `docs/user/
/// claims.md`): a re-check, a review clearing `promoted, not reviewed`,
/// drift and `tm claim update-text`, a retract and a supersede with their
/// labels, and the refusals each verb names, `E6201` for a ref no claim
/// has, `E6202` for a claim that is final, `E6301` for a ref with no
/// span. 5.6's span flags, `points at a retracted claim` and `points at a
/// superseded claim`, are raised by the retract and the supersede and
/// cleared by editing the span, read from `tm status --flags`.
#[test]
fn claim_check_review_update_text_retract_and_supersede() {
    let p = Project::fixture();
    // A ref no claim has: E6201 from every verb that takes one.
    assert_eq!(p.code(&["claim", "check", "C99"]), "E6201");
    assert_eq!(
        p.code(&["claim", "review", "C99", "--outcome", "confirmed"]),
        "E6201"
    );
    assert_eq!(p.code(&["claim", "update-text", "C99"]), "E6201");
    assert_eq!(
        p.code(&[
            "claim",
            "supersede",
            "C99",
            "--report",
            "report.md",
            "--sentence",
            "s",
            "--cited",
            "F1@v1",
            "--kind",
            "qualitative",
        ]),
        "E6201"
    );
    let list = p.json(&["claim", "list"]);
    assert_eq!(
        list.as_array().unwrap().len(),
        10,
        "the refused verbs added nothing; got {list}"
    );
    // Re-check records a second verdict.
    let c = p.json(&["claim", "check", "C1"]);
    assert_eq!(c["verdict"]["assertion"]["outcome"], "holds", "{c}");
    let show = p.json(&["claim", "show", "C1"]);
    assert_eq!(show["verdicts"].as_array().unwrap().len(), 2, "{show}");
    // Review clears `promoted, not reviewed`.
    let r = p.json(&[
        "claim",
        "review",
        "C1",
        "--outcome",
        "confirmed",
        "--note",
        "checked by hand",
    ]);
    assert_eq!(r["outcome"], "confirmed", "{r}");
    let show = p.json(&["claim", "show", "C1"]);
    assert_eq!(show["state"], "reviewed", "{show}");
    assert_eq!(show["reviews"][0]["note"], "checked by hand", "{show}");
    assert!(
        !show["flags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["name"] == "promoted, not reviewed"),
        "the review cleared the flag; {show}"
    );
    // Edit the span, see drift, update the text (CUJ 5a).
    let report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    std::fs::write(
        p.repo.join("report.md"),
        report.replace(
            "[Eight genes are upregulated]",
            "[Eight genes are up-regulated]",
        ),
    )
    .unwrap();
    let drift = p.json(&["report", "check", "T1"]);
    let c3 = drift
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"] == "C3")
        .unwrap();
    assert_eq!(c3["drift"], "drifted", "{c3}");
    let flags = p.json(&["status", "--flags", "--name", "text drifted"]);
    assert_eq!(
        flags.as_array().unwrap().len(),
        1,
        "exactly C3's span drifted; {flags}"
    );
    let u = p.json(&["claim", "update-text", "C3"]);
    assert_eq!(u["sentence"], "Eight genes are up-regulated", "{u}");
    let flags = p.json(&["status", "--flags", "--name", "text drifted"]);
    assert_eq!(
        flags.as_array().unwrap().len(),
        0,
        "update-text cleared the drift; {flags}"
    );
    let show = p.json(&["claim", "show", "C3"]);
    assert_eq!(
        show["revisions"].as_array().unwrap().len(),
        2,
        "the earlier sentence stays in the history; {show}"
    );
    // Retract (CUJ 5b): visible with the label; a second retract is E6202.
    let r = p.json(&["claim", "retract", "C2", "--reason", "wrong contrast"]);
    assert_eq!(r["reason"], "wrong contrast", "{r}");
    let show = p.json(&["claim", "show", "C2"]);
    assert_eq!(show["state"], "retracted", "{show}");
    assert_eq!(
        p.code(&["claim", "retract", "C2", "--reason", "again"]),
        "E6202"
    );
    assert_eq!(p.code(&["claim", "update-text", "C2"]), "E6202");
    assert_eq!(
        p.code(&["claim", "retract", "C99", "--reason", "x"]),
        "E6201"
    );
    let spans = p.json(&["status", "--flags", "--name", "points at a retracted claim"]);
    assert_eq!(
        spans.as_array().unwrap().len(),
        1,
        "C2's span is flagged; {spans}"
    );
    assert_eq!(spans[0]["subject_kind"], "span", "{spans}");
    assert!(
        spans[0]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("C2 is retracted") && r.contains("wrong contrast")),
        "the reason names the ref and the retract's reason; got {spans}"
    );
    // 5.6's clearing action, "edit the span": the markup taken off C2's
    // sentence leaves no span pointing at it, and the next tm status lists
    // no such flag.
    let report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    let c2_span = "[G10 is downregulated 2.5-fold (log2) among the genes with padj below 0.01]{.claim ref=C2}";
    assert!(report.contains(c2_span), "the fixture's C2 span");
    std::fs::write(
        p.repo.join("report.md"),
        report.replace(
            c2_span,
            "G10 is downregulated 2.5-fold (log2) among the genes with padj below 0.01",
        ),
    )
    .unwrap();
    let st = p.json(&["status"]);
    assert_eq!(st["spans"], 9, "one span fewer after the edit; got {st}");
    let spans = p.json(&["status", "--flags", "--name", "points at a retracted claim"]);
    assert_eq!(
        spans,
        json!([]),
        "looked for no points-at-a-retracted-claim flag once the span is edited; got {spans}"
    );
    // Supersede (CUJ 5c): a new ref pointing back; the old one is labeled.
    let mut args = vec!["claim".to_owned(), "supersede".to_owned(), "C6".to_owned()];
    let mut add = p.claim_args(6);
    // The replacement keeps C6's steps and assertion, takes the next ref,
    // and states the sentence more carefully (the docs' example).
    let pos = add.iter().position(|a| a == "--ref").unwrap();
    add[pos + 1] = "C11".to_owned();
    let pos = add.iter().position(|a| a == "--sentence").unwrap();
    add[pos + 1] = "Exactly three genes pass padj below 0.01".to_owned();
    args.extend(add);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let s = p.json(&refs);
    assert_eq!(s["ref"], "C11", "{s}");
    let old = p.json(&["claim", "show", "C6"]);
    assert_eq!(old["state"], "superseded", "{old}");
    assert_eq!(old["superseded_by"], "C11", "{old}");
    let new = p.json(&["claim", "show", "C11"]);
    assert_eq!(new["supersedes"], "C6", "{new}");
    assert_eq!(p.code(&refs), "E6202", "C6 is already superseded");
    assert_eq!(
        p.code(&["claim", "update-text", "C6"]),
        "E6202",
        "a superseded claim's text is not updated"
    );
    // C6's span points at a superseded claim; edited to carry the
    // replacement's ref and sentence, the flag is gone and no drift is
    // raised on C11 (5.6, "edit the span").
    let spans = p.json(&[
        "status",
        "--flags",
        "--name",
        "points at a superseded claim",
    ]);
    assert_eq!(
        spans.as_array().unwrap().len(),
        1,
        "C6's span is flagged; {spans}"
    );
    assert!(
        spans[0]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("C6 is superseded") && r.contains("C11")),
        "the reason names the ref and its replacement; got {spans}"
    );
    let report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    let c6_span = "[Three genes pass padj below 0.01]{.claim ref=C6}";
    assert!(report.contains(c6_span), "the fixture's C6 span");
    std::fs::write(
        p.repo.join("report.md"),
        report.replace(
            c6_span,
            "[Exactly three genes pass padj below 0.01]{.claim ref=C11}",
        ),
    )
    .unwrap();
    p.ok(&["status"]);
    let spans = p.json(&[
        "status",
        "--flags",
        "--name",
        "points at a superseded claim",
    ]);
    assert_eq!(
        spans,
        json!([]),
        "looked for no points-at-a-superseded-claim flag once the span carries C11; got {spans}"
    );
    let drifted = p.json(&["status", "--flags", "--name", "text drifted"]);
    assert_eq!(
        drifted,
        json!([]),
        "the span's text is C11's sentence, so nothing drifted; got {drifted}"
    );
    // A span whose ref has no span in the report: E6301.
    let report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    std::fs::write(
        p.repo.join("report.md"),
        report.replace("{.claim ref=C4}", "{.claim ref=C40}"),
    )
    .unwrap();
    assert_eq!(p.code(&["claim", "update-text", "C4"]), "E6301");
}

// ---------------------------------------------------------------- report

#[test]
fn report_add_list_spans_and_check() {
    let p = Project::fixture();
    let list = p.json(&["report", "list"]);
    assert_eq!(list[0]["report"], "T1", "{list}");
    assert_eq!(list[0]["spans"], 10, "{list}");
    assert_eq!(list[0]["drifted"], 0, "{list}");
    let spans = p.json(&["report", "spans", "T1"]);
    assert_eq!(spans.as_array().unwrap().len(), 10, "{spans}");
    assert_eq!(spans[0]["ref"], "C1", "file order; {spans}");
    assert_eq!(spans[0]["drift"], "same", "{spans}");
    let by_path = p.json(&["report", "spans", "report.md"]);
    assert_eq!(by_path, spans, "a path names the same report");
    let again = p.json(&["report", "add", "report.md"]);
    assert_eq!(
        again["registered"], false,
        "already registered: rescanned; {again}"
    );
    let check = p.json(&["report", "check"]);
    assert_eq!(check.as_array().unwrap().len(), 10, "{check}");
    assert_eq!(p.code(&["report", "add", "de.tsv"]), "E6601");
    assert_eq!(p.code(&["report", "add", "absent.md"]), "E3001");
    assert_eq!(p.code(&["report", "spans", "T9"]), "E6201");
    assert_eq!(p.code(&["report", "check", "T9"]), "E6201");
}

// ------------------------------------------------------------ view, apply

#[test]
fn view_writes_the_pages_and_refuses_a_used_directory() {
    let p = shared();
    let out = p.tmp.path().join("view-once");
    let v = p.json(&["view", "--out", out.to_str().unwrap()]);
    let pages = v["pages"].as_array().unwrap();
    assert_eq!(
        pages.len(),
        1 + 1 + 1 + 1 + 10 + 5,
        "index, flags, audit, T1, ten claims, five files; {v}"
    );
    assert!(out.join("claims/C10.html").is_file());
    assert!(out.join("static/style.css").is_file());
    assert_eq!(p.code(&["view", "--out", out.to_str().unwrap()]), "E8001");
    let file = p.tmp.path().join("a-file");
    std::fs::write(&file, "x").unwrap();
    assert_eq!(p.code(&["view", "--out", file.to_str().unwrap()]), "E8001");
}

#[test]
fn apply_commits_a_review_from_an_action_file_after_confirmation() {
    let p = Project::fixture();
    let out = p.tmp.path().join("review");
    p.ok(&["view", "--out", out.to_str().unwrap()]);
    let c1 = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
    let review = tm_review(&c1);
    let actions = json!({
        "actions": 1,
        "exported_at": review["exported_at"],
        "chain_head": review["chain_head"],
        "items": [{
            "op": "claim.review",
            "ref": "C1",
            "revision": review["revision"],
            "outcome": "confirmed",
            "note": "from the static view",
        }],
    });
    let file = out.join("actions.json");
    std::fs::write(&file, actions.to_string()).unwrap();
    // Declined: nothing applied.
    let out_decline = p
        .tm()
        .args(["apply", file.to_str().unwrap(), "--json"])
        .write_stdin("n\n")
        .output()
        .unwrap();
    assert!(out_decline.status.success());
    let v: Value = serde_json::from_slice(&out_decline.stdout).unwrap();
    assert_eq!(v["confirmed"], false, "{v}");
    let show = p.json(&["claim", "show", "C1"]);
    assert_eq!(
        show["reviews"].as_array().unwrap().len(),
        0,
        "declined: no review; {show}"
    );
    // Confirmed: the review is on the chain with source static-view.
    let out_yes = p
        .tm()
        .args(["apply", file.to_str().unwrap(), "--json"])
        .write_stdin("y\n")
        .output()
        .unwrap();
    assert!(
        out_yes.status.success(),
        "{}",
        String::from_utf8_lossy(&out_yes.stderr)
    );
    let v: Value = serde_json::from_slice(&out_yes.stdout).unwrap();
    assert_eq!(v["applied"].as_array().unwrap().len(), 1, "{v}");
    let show = p.json(&["claim", "show", "C1"]);
    assert_eq!(show["reviews"][0]["note"], "from the static view", "{show}");
    assert_eq!(show["state"], "reviewed", "{show}");
    // Refusals: a held-back op, a malformed file, another chain's head, a
    // target revised since the export.
    let held = json!({"actions": 1, "exported_at": review["exported_at"], "chain_head": review["chain_head"],
        "items": [{"op": "draft.promote", "targets": [], "allow_unapproved": false}]});
    std::fs::write(out.join("held.json"), held.to_string()).unwrap();
    assert_eq!(
        p.code(&["apply", out.join("held.json").to_str().unwrap()]),
        "E8102"
    );
    std::fs::write(out.join("malformed.json"), r#"{"actions":1,"items":[]}"#).unwrap();
    assert_eq!(
        p.code(&["apply", out.join("malformed.json").to_str().unwrap()]),
        "E8103"
    );
    let mut other = actions.clone();
    other["chain_head"] = json!(format!("sha256:{}", "0".repeat(64)));
    std::fs::write(out.join("other.json"), other.to_string()).unwrap();
    assert_eq!(
        p.code(&["apply", out.join("other.json").to_str().unwrap()]),
        "E8104"
    );
    std::fs::write(out.join("not-json.json"), "{").unwrap();
    assert_eq!(
        p.code(&["apply", out.join("not-json.json").to_str().unwrap()]),
        "E1003"
    );
    // An item naming a ref no claim has is E6201 at the plan (section 9's
    // `apply` row), the message naming the item, and nothing is applied.
    let mut unknown = actions.clone();
    unknown["items"][0]["ref"] = json!("C99");
    std::fs::write(out.join("unknown.json"), unknown.to_string()).unwrap();
    let (exit, obj) = p.refused(&["apply", out.join("unknown.json").to_str().unwrap()]);
    assert_eq!(
        (exit, obj["code"].as_str()),
        (1, Some("E6201")),
        "looked for E6201 from an item naming C99; got {obj}"
    );
    assert!(
        obj["message"]
            .as_str()
            .is_some_and(|m| m.contains("item 0") && m.contains("no claim C99")),
        "looked for the message to name the item and the ref; got {obj}"
    );
    let show = p.json(&["claim", "show", "C1"]);
    assert_eq!(
        show["reviews"].as_array().unwrap().len(),
        1,
        "the refused file applied no second review; got {show}"
    );
    // Revise C1's text, then the exported revision is stale: E8101.
    let report = std::fs::read_to_string(p.repo.join("report.md")).unwrap();
    std::fs::write(
        p.repo.join("report.md"),
        report.replace(
            "[G05 has the fifth highest fold change among significant genes]",
            "[G05 has the fifth-highest fold change among significant genes]",
        ),
    )
    .unwrap();
    p.ok(&["claim", "update-text", "C1"]);
    assert_eq!(p.code(&["apply", file.to_str().unwrap()]), "E8101");
}

// ----------------------------------------------------------------- audit

#[test]
fn audit_reports_zero_differences_twice_and_audit_last_reads_it_back() {
    // F1@v1 and F2@v1 are kept as their fingerprints only before the
    // claims (the owner's choice, 5.6), so the adds keep no bytes for them
    // and the hand edits below leave their pinned bytes unavailable.
    let p = Project::fixture_after(|p| {
        p.ok(&["file", "keep", "F1@v1", "--fingerprint-only"]);
        p.ok(&["file", "keep", "F2@v1", "--fingerprint-only"]);
    });
    assert_eq!(
        p.code(&["audit", "--since", "LAST"]),
        "E7201",
        "no audit yet"
    );
    let out = p
        .tm()
        .args(["audit", "--since", "nonsense"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "a --since that is neither LAST nor an ID is a usage fault"
    );
    let a = p.json(&["audit"]);
    assert_eq!(a["report"]["integrity"], json!([]), "{a}");
    assert_eq!(a["report"]["verdicts"], json!([]), "{a}");
    assert_eq!(a["report"]["files"], json!([]), "{a}");
    assert!(Path::new(a["html_path"].as_str().unwrap()).is_file());
    let last = p.json(&["audit", "last"]);
    assert_eq!(last["report_hash"], a["report_hash"], "{last}");
    assert_eq!(last["counts"]["verdicts_rerun"], 10, "{last}");
    let b = p.json(&["audit", "--since", "LAST"]);
    assert_eq!(b["report"]["since"], a["event"], "{b}");
    assert_eq!(b["report"]["files"], json!([]), "{b}");
    let elsewhere = p.tmp.path().join("audit-out");
    let c = p.json(&["audit", "--out", elsewhere.to_str().unwrap()]);
    assert!(
        Path::new(c["json_path"].as_str().unwrap()).starts_with(&elsewhere),
        "{c}"
    );
    let text = p.ok(&["audit"]);
    assert!(text.contains("verdicts re-run 10, changed 0"), "{text}");
    // Two tables edited by hand, neither version's bytes kept: the owner
    // kept both as their fingerprints only, which no add upgrades (5.6).
    //
    // de.tsv (F1@v1) is cited whole by C1 to C6, with steps: 7.3's
    // whole-file row holds against the pinned version whatever disk holds,
    // but the pinned bytes are gone, so the Checker is not run and each
    // assertion is `not_checkable` (7.2; item 48: the parse cache is not a
    // substitute for the bytes): six verdicts change with cause `data
    // changed`, and the re-hash reports the mismatch under E3401 with the
    // six citing claims as its dependents (item 80).
    let de = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    let edited = de.replace("G10\t-2.40", "G10\t-2.50");
    assert_ne!(edited, de, "G10's row was found");
    std::fs::write(p.repo.join("de.tsv"), edited).unwrap();
    let mismatched = |r: &Value| -> Vec<String> {
        r["report"]["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap().to_owned())
            .collect()
    };
    let e3401_subjects = |r: &Value| -> Vec<String> {
        r["errors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["code"] == "E3401")
            .map(|e| e["subject"].as_str().unwrap_or("").to_owned())
            .collect()
    };
    let d = p.json(&["audit"]);
    assert_eq!(mismatched(&d), ["de.tsv"], "{}", d["report"]["files"]);
    assert_eq!(
        d["report"]["files"][0]["dependents"],
        json!(["C1", "C2", "C3", "C4", "C5", "C6"]),
        "the claims citing F1@v1 are its dependents; {}",
        d["report"]["files"][0]
    );
    assert_eq!(e3401_subjects(&d), ["de.tsv"], "{}", d["errors"]);
    let changed_refs = |r: &Value| -> Vec<String> {
        r["report"]["verdicts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["ref"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        changed_refs(&d),
        ["C1", "C2", "C3", "C4", "C5", "C6"],
        "looked for the six claims citing F1@v1 among the changed verdicts (their pinned bytes are gone, so the assertion is not checkable); got {}",
        d["report"]["verdicts"]
    );
    for v in d["report"]["verdicts"].as_array().unwrap() {
        assert_eq!(
            (
                &v["cause"],
                &v["observed"]["evidence"],
                &v["observed"]["assertion"]
            ),
            (
                &json!("data changed"),
                &json!("holds"),
                &json!("not_checkable")
            ),
            "a whole-file citation keeps evidence holds (7.3) while the assertion is not checkable (7.2); {v}"
        );
        assert!(
            matches!(v["stored"]["assertion"].as_str(), Some("holds" | "fails")),
            "the stored assertion was checked over the bytes; {v}"
        );
    }
    assert!(
        !d["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E3402"),
        "looked for no E3402: no parse cache was compared, the bytes being gone; got {}",
        d["errors"]
    );
    // samples.tsv (F2@v1) is cited by key by C10 (`(treated, 2)`) and whole
    // by C7: 7.3's cells row with disk differing and the bytes not kept is
    // `not checkable`, so C10's verdict changes with cause `data changed`
    // (item 80), its assertion not checkable either, the bytes being gone;
    // C7, qualitative, keeps evidence holds on its whole-file citation.
    let samples = std::fs::read_to_string(p.repo.join("samples.tsv")).unwrap();
    let edited = samples.replace("S5\ttreated\t2", "S9\ttreated\t2");
    assert_ne!(edited, samples, "the (treated, 2) row was found");
    std::fs::write(p.repo.join("samples.tsv"), edited).unwrap();
    let e = p.json(&["audit"]);
    assert_eq!(
        mismatched(&e),
        ["de.tsv", "samples.tsv"],
        "{}",
        e["report"]["files"]
    );
    assert_eq!(
        e3401_subjects(&e),
        ["de.tsv", "samples.tsv"],
        "each hash mismatch is an E3401 naming its path; {}",
        e["errors"]
    );
    assert_eq!(
        changed_refs(&e),
        ["C1", "C2", "C3", "C4", "C5", "C6", "C10"],
        "looked for C10 beside the six F1@v1 claims among the changed verdicts; got {}",
        e["report"]["verdicts"]
    );
    let changed = e["report"]["verdicts"].as_array().unwrap();
    let c10 = changed.iter().find(|v| v["ref"] == "C10").unwrap();
    assert_eq!(
        c10["cause"], "data changed",
        "the cause names the data, not the engine; {c10}"
    );
    assert_eq!(
        (&c10["stored"]["evidence"], &c10["observed"]["evidence"]),
        (&json!("holds"), &json!("not_checkable")),
        "disk differs and the bytes are not kept (7.3); {c10}"
    );
    assert_eq!(
        (&c10["stored"]["assertion"], &c10["observed"]["assertion"]),
        (&json!("holds"), &json!("not_checkable")),
        "the assertion was checked over the bytes and cannot be now (7.2); {c10}"
    );
    let text = p.ok(&["audit"]);
    assert!(text.contains("verdicts re-run 10, changed 7"), "{text}");
}

/// M16 (p8-prep review; 7.3: `tm audit --since` trusts a confirmation, for
/// the files it skips; `--since`'s help, "files confirmed at or after that
/// audit"): after an audit, a file above `hashing.inline_threshold` that a
/// plain `tm status` left `possibly changed (unconfirmed)`, and a file that
/// scan found missing, each have a stat cache row written after the audit
/// but confirming nothing; `tm audit --since LAST` re-hashes the first,
/// reporting the mismatch, and lists the second as absent, while the files
/// the audit confirmed are skipped.
#[test]
fn audit_since_rehashes_a_file_left_unconfirmed_and_lists_one_found_missing_after_the_audit() {
    let p = Project::fixture();
    p.ok(&["settings", "set", "hashing.inline_threshold", "1"]);
    assert_eq!(register_big_table(&p), "F6@v1");
    let a = p.json(&["audit"]);
    assert_eq!(a["report"]["files"], json!([]), "{a}");
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(p.repo.join("big.tsv"))
        .unwrap();
    writeln!(f, "G99999999\t1").unwrap();
    drop(f);
    std::fs::remove_file(p.repo.join("counts.tsv")).unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        (
            &v["scan"]["new_versions"],
            &v["scan"]["unconfirmed"],
            &v["scan"]["missing"]
        ),
        (&json!([]), &json!(["big.tsv"]), &json!(["counts.tsv"])),
        "plain tm status leaves big.tsv unconfirmed and lists counts.tsv missing; got {v}"
    );
    let b = p.json(&["audit", "--since", "LAST"]);
    assert_eq!(b["report"]["since"], a["event"], "{b}");
    let files = b["report"]["files"].as_array().unwrap();
    let entry = |path: &str| {
        files.iter().find(|f| f["path"] == path).unwrap_or_else(|| {
            panic!("looked for {path} among the --since audit's files; got {files:?}")
        })
    };
    let big = entry("big.tsv");
    assert!(
        big["version"] == "F6@v1"
            && big["observed"].is_string()
            && big["observed"] != big["expected"],
        "looked for big.tsv re-hashed and reported as differing from F6@v1; got {big}"
    );
    let counts = entry("counts.tsv");
    assert!(
        counts["observed"].is_null(),
        "looked for counts.tsv listed as absent, observed null; got {counts}"
    );
    assert_eq!(files.len(), 2, "no other file is listed; got {files:?}");
    let last = p.json(&["audit", "last"]);
    assert_eq!(
        (
            &last["counts"]["files_rehashed"],
            &last["counts"]["mismatches"]
        ),
        (&json!(1), &json!(1)),
        "big.tsv alone is re-hashed; the files the first audit confirmed are skipped; got {last}"
    );
}

/// M16, fix round 2 (p8-prep review, confirmation; 7.3: `--since` trusts a
/// confirmation, for the files it skips): a second index over the one
/// record (a second `XDG_CACHE_HOME`, 3.4) whose `tm status` ran after an
/// audit holds rows confirmed after it; once the first index records
/// F6@v2, the second index's row for `extra.tsv` still holds F6@v1's
/// fingerprint, which confirms nothing about F6@v2. With F6@v1's bytes back
/// on disk, the second index's `tm audit --since LAST` re-hashes the file
/// and lists it, F6@v2's fingerprint expected and F6@v1's observed, while
/// the files whose rows hold their latest version's fingerprint are skipped.
#[test]
fn audit_since_on_a_second_index_rehashes_a_file_whose_row_holds_an_earlier_versions_fingerprint() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let a = p.json(&["audit"]);
    assert_eq!(a["report"]["files"], json!([]), "{a}");

    let second_cache = p.tmp.path().join("cache2");
    std::fs::create_dir_all(&second_cache).unwrap();
    let second = |args: &[&str]| -> Value {
        let mut full = args.to_vec();
        full.push("--json");
        let out = p
            .tm()
            .env("XDG_CACHE_HOME", &second_cache)
            .args(&full)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "looked for exit 0 from `tm {}` on the second index; got stderr: {}",
            full.join(" "),
            String::from_utf8_lossy(&out.stderr).trim_end()
        );
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let v = second(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!([]),
        "the second index's first scan confirms every file at its latest version; got {v}"
    );

    let text = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        format!("{text}G98\t0.20\t0.80\t2.0\n"),
    )
    .unwrap();
    let v = p.json(&["status"]);
    assert_eq!(
        v["scan"]["new_versions"],
        json!(["F6@v2"]),
        "the first index records the edit; got {v}"
    );
    std::fs::write(p.repo.join("extra.tsv"), &text).unwrap();
    let v1 = version_entry(&p, "F6", "F6@v1")["fingerprint"].clone();
    let v2 = version_entry(&p, "F6", "F6@v2")["fingerprint"].clone();

    let b = second(&["audit", "--since", "LAST"]);
    assert_eq!(b["report"]["since"], a["event"], "{b}");
    let files = b["report"]["files"].as_array().unwrap();
    let extra = files
        .iter()
        .find(|f| f["path"] == "extra.tsv")
        .unwrap_or_else(|| {
            panic!(
                "looked for extra.tsv among the second index's --since audit's files, its row holding F6@v1's fingerprint; got {files:?}"
            )
        });
    assert_eq!(
        (&extra["version"], &extra["expected"], &extra["observed"]),
        (&json!("F6@v2"), &v2, &v1),
        "looked for F6@v2's fingerprint expected and F6@v1's observed; got {extra}"
    );
    assert_eq!(files.len(), 1, "no other file is listed; got {files:?}");
}

/// M16, fix round 2 (p8-prep review, confirmation; 6.3, `tm file rename`
/// moves the stat cache row with its confirmation time): after `tm audit`
/// and a `tm audit --since LAST` that skips every file, every row is older
/// than the second audit. A table edited in place, moved, and renamed with
/// `tm file rename` keeps its row's confirmation time, so the next
/// `tm audit --since LAST` re-hashes it and reports the mismatch.
#[test]
fn audit_since_rehashes_a_file_edited_and_renamed_after_an_audit_that_skipped_it() {
    let p = Project::fixture();
    assert_eq!(register_copy(&p, "extra.tsv"), "F6@v1");
    let a = p.json(&["audit"]);
    assert_eq!(a["report"]["files"], json!([]), "{a}");
    // `at` has whole seconds (11.2): the rows are older than the second
    // audit only if it starts in a later second than the first, and `tm`
    // takes no clock of the caller's, so the test waits one out.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let b = p.json(&["audit", "--since", "LAST"]);
    assert_eq!(b["report"]["files"], json!([]), "{b}");
    let last = p.json(&["audit", "last"]);
    assert_eq!(
        last["counts"]["files_rehashed"],
        json!(0),
        "the --since audit skips every file the first audit confirmed; got {last}"
    );

    let text = std::fs::read_to_string(p.repo.join("extra.tsv")).unwrap();
    std::fs::write(
        p.repo.join("extra.tsv"),
        format!("{text}G98\t0.20\t0.80\t2.0\n"),
    )
    .unwrap();
    std::fs::rename(p.repo.join("extra.tsv"), p.repo.join("moved.tsv")).unwrap();
    p.ok(&["file", "rename", "F6", "moved.tsv"]);

    let c = p.json(&["audit", "--since", "LAST"]);
    assert_eq!(c["report"]["since"], b["event"], "{c}");
    let files = c["report"]["files"].as_array().unwrap();
    let moved = files
        .iter()
        .find(|f| f["path"] == "moved.tsv")
        .unwrap_or_else(|| {
            panic!(
                "looked for moved.tsv among the --since audit's files, its row confirmed before the audit it starts from; got {files:?}"
            )
        });
    let v1 = version_entry(&p, "F6", "F6@v1")["fingerprint"].clone();
    assert!(
        moved["version"] == "F6@v1"
            && moved["expected"] == v1
            && moved["observed"].is_string()
            && moved["observed"] != v1,
        "looked for moved.tsv re-hashed and reported as differing from F6@v1; got {moved}"
    );
    assert_eq!(files.len(), 1, "no other file is listed; got {files:?}");
}

// --------------------------------------------------------- doctor, lock, settings

/// Item 48's trust model, part (a) (owner ruling, 2026-12-07; built
/// 2026-12-11): the Core checks every parse-cache batch against the spec
/// at load, and one of another schema is a miss. With the pinned bytes
/// available (the file on disk unchanged) the table is parsed from them
/// again, the cache file is rewritten, and the verdict is the bytes': no
/// `E5001` verdict for a claim with steps and no `E3102` refusal for a
/// `cells` claim, the two codes the old behaviour produced off their rows.
#[test]
fn a_parse_cache_file_of_another_schema_is_a_miss_reparsed_from_the_pinned_bytes() {
    let p = Project::fixture();
    let de = cache_file(&p, "de.tsv");
    let samples = cache_file(&p, "samples.tsv");
    let de_bytes = std::fs::read(&de).unwrap();
    let samples_bytes = std::fs::read(&samples).unwrap();
    assert_ne!(de_bytes, samples_bytes);
    // de.tsv's cache now holds samples.tsv's table (sample_id, condition,
    // batch), a well-formed Parquet file without de.tsv's spec columns. C1
    // cites de.tsv whole, with steps; the file on disk still matches.
    std::fs::write(&de, &samples_bytes).unwrap();
    let c = p.json(&["claim", "check", "C1"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["assertion"]["outcome"],
            &c["verdict"]["error"]
        ),
        (&json!("holds"), &json!("holds"), &Value::Null),
        "looked for C1's verdict from the pinned bytes (evidence holds, assertion holds, no error) after its cache held another schema; got {c}"
    );
    let rewritten = std::fs::read(&de).unwrap();
    assert_ne!(
        rewritten, samples_bytes,
        "looked for de.tsv's cache file rewritten from the pinned bytes; it still holds samples.tsv's table"
    );
    let rows = p.json(&["file", "rows", "F1@v1", "--limit", "1"]);
    assert_eq!(
        rows["columns"][0]["name"], "gene_id",
        "looked for the rewritten cache to read as de.tsv's table; got {rows}"
    );
    // samples.tsv's cache now holds de.tsv's table. C10 cites samples.tsv
    // by key: the 7.3 pinned test reads the table before the Checker
    // runs, and both come from the bytes.
    std::fs::write(&samples, &de_bytes).unwrap();
    let c = p.json(&["claim", "check", "C10"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["assertion"]["outcome"],
            &c["verdict"]["error"]
        ),
        (&json!("holds"), &json!("holds"), &Value::Null),
        "looked for C10's verdict from the pinned bytes after its cache held another schema (no E3102 refusal); got {c}"
    );
    assert_ne!(
        std::fs::read(&samples).unwrap(),
        de_bytes,
        "looked for samples.tsv's cache file rewritten from the pinned bytes; it still holds de.tsv's table"
    );
    for r in ["C1", "C10"] {
        let show = p.json(&["claim", "show", r]);
        let verdicts = show["verdicts"].as_array().unwrap();
        assert_eq!(
            verdicts.len(),
            2,
            "looked for the re-check of {r} recorded as a second claim.checked; got {}",
            verdicts.len()
        );
        for v in verdicts {
            assert!(
                v["body"]["error"].is_null(),
                "looked for no error verdict on {r} (a bad cache never produces E5001); got {}",
                v["body"]["error"]
            );
        }
    }
}

/// Item 48's trust model, part (b): with the pinned bytes unavailable (the
/// file on disk edited, the version not kept) the parse cache is not read,
/// whatever it holds: the evidence check is 7.3's cell for the citation
/// type, the Checker is not run, and the assertion is `not_checkable`
/// with `observed` `null` (7.2; 11.16). The cache file, here one of
/// another schema, is left as it was: nothing read it and nothing
/// rewrote it.
#[test]
fn with_the_pinned_bytes_unavailable_the_assertion_is_not_checkable_and_the_cache_is_not_read() {
    // F1@v1 and F2@v1 are kept as their fingerprints only before the
    // claims, so no add kept their bytes (5.6).
    let p = Project::fixture_after(|p| {
        p.ok(&["file", "keep", "F1@v1", "--fingerprint-only"]);
        p.ok(&["file", "keep", "F2@v1", "--fingerprint-only"]);
    });
    let de = cache_file(&p, "de.tsv");
    let samples = cache_file(&p, "samples.tsv");
    let de_bytes = std::fs::read(&de).unwrap();
    let samples_bytes = std::fs::read(&samples).unwrap();
    // de.tsv edited on disk, its bytes not kept, its cache replaced with
    // samples.tsv's table. C2 cites de.tsv whole, with steps, and its
    // assertion fails over the true bytes.
    let text = std::fs::read_to_string(p.repo.join("de.tsv")).unwrap();
    let edited = text.replace("G10\t-2.40", "G10\t-2.50");
    assert_ne!(edited, text, "G10's row was found");
    std::fs::write(p.repo.join("de.tsv"), edited).unwrap();
    std::fs::write(&de, &samples_bytes).unwrap();
    let c = p.json(&["claim", "check", "C2"]);
    assert_eq!(
        c["verdict"]["evidence"]["outcome"], "holds",
        "a whole-file citation holds against the pinned version in the disk-differs column (7.3); got {c}"
    );
    assert_eq!(
        (
            &c["verdict"]["assertion"]["outcome"],
            &c["verdict"]["assertion"]["observed"]
        ),
        (&json!("not_checkable"), &Value::Null),
        "looked for the assertion not checkable with observed null (the pinned bytes are gone, 7.2); got {c}"
    );
    assert_eq!(
        c["verdict"]["assertion"]["expected"],
        json!({"t": "dec", "v": "-2.50"}),
        "the recorded expected is the assertion's (11.16); got {c}"
    );
    assert!(
        c["verdict"]["error"].is_null() && c["verdict"]["final_rows_hash"].is_null(),
        "a check the Checker did not run records no error and no result (11.16); got {c}"
    );
    assert_eq!(
        std::fs::read(&de).unwrap(),
        samples_bytes,
        "looked for de.tsv's cache file untouched: nothing read it and nothing rewrote it while the pinned bytes are unavailable"
    );
    let (_, obj) = p.refused(&["claim", "evidence", "C2"]);
    assert_eq!(
        obj["code"], "E3203",
        "claims.evidence is refused when the pinned bytes are unavailable (section 10); got {obj}"
    );
    // samples.tsv edited on disk, not kept, its cache replaced with
    // de.tsv's table. C10 cites it by key.
    let text = std::fs::read_to_string(p.repo.join("samples.tsv")).unwrap();
    let edited = text.replace("S5\ttreated\t2", "S9\ttreated\t2");
    assert_ne!(edited, text, "the (treated, 2) row was found");
    std::fs::write(p.repo.join("samples.tsv"), edited).unwrap();
    std::fs::write(&samples, &de_bytes).unwrap();
    let c = p.json(&["claim", "check", "C10"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["assertion"]["outcome"],
            &c["verdict"]["assertion"]["observed"]
        ),
        (
            &json!("not_checkable"),
            &json!("not_checkable"),
            &Value::Null
        ),
        "a cells citation with disk differing and the bytes not kept is not checkable on both checks (7.3, 7.2), never an E3102 refusal; got {c}"
    );
    assert!(
        c["verdict"]["evidence"]["detail"]
            .as_str()
            .is_some_and(|d| d.contains("disk differs, bytes not kept")),
        "the evidence detail names 7.3's reason; got {c}"
    );
    assert_eq!(
        std::fs::read(&samples).unwrap(),
        de_bytes,
        "looked for samples.tsv's cache file untouched while its pinned bytes are unavailable"
    );
    let (_, obj) = p.refused(&["file", "rows", "F2@v1"]);
    assert_eq!(
        obj["code"], "E3203",
        "files.rows is refused when the pinned bytes are unavailable, whatever the cache holds (section 10); got {obj}"
    );
}

/// M5 (p8-prep review; owner's choice): the claim page's Evidence section
/// names `tm claim evidence <ref> --limit N --json` with N the largest
/// true row count among its steps, since the JSON's default limit is the
/// page's own cap, and that command returns every row of every step; the
/// citing-rows line, when capped, names `--limit` with its true count.
/// With `view.rows_per_page` 3, claim 1's steps hold 12, 8, 8, and 5 rows.
#[test]
fn the_claim_page_names_the_limit_that_returns_every_row() {
    let p = Project::fixture();
    p.ok(&["settings", "set", "view.rows_per_page", "3"]);
    let out = p.tmp.path().join("limited");
    p.ok(&["view", "--out", out.to_str().unwrap()]);
    let page = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
    let named = "<code>tm claim evidence C1 --limit 12 --json</code> returns every row";
    assert!(
        page.contains(named),
        "looked for {named:?} on C1's page; the page around \"tm claim evidence\": {}",
        around(&page, "tm claim evidence", 200)
    );
    let all = p.json(&["claim", "evidence", "C1", "--limit", "12"]);
    let counts: Vec<(u64, usize)> = all["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["row_count"].as_u64().unwrap(),
                s["rows"].as_array().unwrap().len(),
            )
        })
        .collect();
    assert_eq!(
        counts,
        [(12, 12), (8, 8), (8, 8), (5, 5)],
        "the named command returns every row of every step; got {counts:?}"
    );
    let capped = p.json(&["claim", "evidence", "C1"]);
    assert_eq!(
        capped["steps"][0]["rows"].as_array().unwrap().len(),
        3,
        "without --limit the JSON stops at the page's cap; got {}",
        capped["steps"][0]
    );
    // The citing-rows line names its command exactly when the page's cap
    // cuts the rows, which the verb's default limit (the same cap) shows.
    let capped_rows = p.json(&["claim", "citing-rows", "C1"]);
    let citing_count = capped_rows["row_count"].as_u64().unwrap();
    let shown = capped_rows["rows"].as_array().unwrap().len();
    let citing_cmd = "tm claim citing-rows C1 --limit ";
    match page.find(citing_cmd) {
        Some(i) => {
            assert!(
                citing_count > shown as u64,
                "the page names the citing-rows command only when the cap cuts the rows; the verb shows {shown} of {citing_count}: {capped_rows}"
            );
            let rest = &page[i + citing_cmd.len()..];
            let n: usize = rest[..rest.find(' ').unwrap()].parse().unwrap();
            assert_eq!(
                n as u64,
                citing_count,
                "the named --limit is the true count; the page around \"citing-rows\": {}",
                around(&page, "citing-rows", 200)
            );
            let rows = p.json(&["claim", "citing-rows", "C1", "--limit", &n.to_string()]);
            assert_eq!(
                (
                    rows["row_count"].as_u64(),
                    rows["rows"].as_array().map(Vec::len)
                ),
                (Some(n as u64), Some(n)),
                "the named citing-rows command returns every row; got {rows}"
            );
        }
        None => assert_eq!(
            citing_count,
            shown as u64,
            "the page names no citing-rows command, so the cap must not cut the rows; the verb shows {shown} of {citing_count}; the page around \"citing these rows\": {}",
            around(&page, "citing these rows", 300)
        ),
    }
}

/// 7.2 and 11.20: a claim page for a version whose pinned bytes are gone
/// shows the recorded assertion check as not checkable, never as holds or
/// fails, its Evidence section says `claims.evidence` was refused with
/// `E3203`, and the page's `claims.show` entry equals the verb's `--json`
/// (G9).
#[test]
fn a_claim_page_for_a_version_whose_bytes_are_gone_shows_the_assertion_as_not_checkable() {
    // F1@v1 is kept as its fingerprint only before the claims (5.6), the
    // one way a cited version has no kept bytes after its add (7.1).
    let p = Project::fixture_after(|p| {
        p.ok(&["file", "keep", "F1@v1", "--fingerprint-only"]);
    });
    std::fs::remove_file(p.repo.join("de.tsv")).unwrap();
    let c = p.json(&["claim", "check", "C1"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["assertion"]["outcome"]
        ),
        (&json!("not_checkable"), &json!("not_checkable")),
        "a deleted version kept as its fingerprint only is not checkable on both checks (7.3's fingerprint-only column, 7.2); got {c}"
    );
    // The verb's text, checked before the export: each check records a
    // claim.checked, and the parity test below compares the page's
    // claims.show entry with the CLI's after it. The reason names the way
    // back for a fingerprint-only version and not `tm file keep`, which is
    // refused for it (11.20; 5.6).
    let reason = "the cited table's pinned bytes are unavailable; F1@v1 is kept as its fingerprint only (the owner's choice): put its bytes back at de.tsv";
    let text = p.ok(&["claim", "check", "C1"]);
    assert!(
        text.contains(&format!("assertion: not checkable ({reason})")),
        "looked for tm claim check's text to state the reason beside not checkable; got {text}"
    );
    assert!(
        !text.contains("tm file keep"),
        "looked for no tm file keep in the reason for a fingerprint-only version (it is refused for one, 5.6); got {text}"
    );
    let out = p.tmp.path().join("gone");
    p.ok(&["view", "--out", out.to_str().unwrap()]);
    let page = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
    assert!(
        page.contains("<span class=\"verdict assertion not-checkable\">not checkable</span>"),
        "looked for the assertion check shown as not checkable on C1's page; page opens: {}",
        excerpt(&page)
    );
    assert!(
        !page.contains("verdict assertion holds") && !page.contains("verdict assertion fails"),
        "looked for no holds or fails assertion span on a page whose bytes are gone; page opens: {}",
        excerpt(&page)
    );
    assert!(
        page.contains("<code>claims.evidence</code> was refused with <code>E3203</code>"),
        "the Evidence section names the refusal (11.20); page opens: {}",
        excerpt(&page)
    );
    // The reason stands beside the word (11.20, review n4): after the
    // assertion's span, nothing but markup, then the reason, read with the
    // page's entities decoded so the test does not depend on how the
    // template engine spells them.
    let span = "<span class=\"verdict assertion not-checkable\">not checkable</span>";
    let decoded = html_decoded(&page);
    let after_span = decoded.find(span).map(|i| &decoded[i + span.len()..]);
    let following = after_span.map(text_after_markup);
    assert!(
        following.is_some_and(|f| f.starts_with(reason)),
        "looked for the reason {reason:?} right after the not-checkable assertion span with only markup between; the page around \"not checkable\": {}",
        around(&decoded, "not checkable", 400)
    );
    assert!(
        following.is_some_and(|f| !f
            .get(..reason.len() + 40)
            .unwrap_or(f)
            .contains("tm file keep")),
        "looked for no tm file keep in the reason beside the assertion of a fingerprint-only version; the page around \"not checkable\": {}",
        around(&decoded, "not checkable", 400)
    );
    let entries = tm_data(&page);
    // 11.20 (M1): the reason is computed from files.show entries the page
    // fetched and recorded, one per file the verdict's against names.
    let shows: Vec<&Value> = entries
        .iter()
        .filter(|e| e["query"] == "files.show")
        .collect();
    assert_eq!(
        shows.len(),
        1,
        "looked for one files.show call on C1's page (against names F1@v1 alone); got {shows:?}"
    );
    assert_eq!(shows[0]["params"], json!({"file": "F1"}), "{}", shows[0]);
    let show = entries
        .iter()
        .find(|e| e["query"] == "claims.show")
        .expect("the claims.show call is embedded");
    let args = args_for("claims.show", &show["params"]);
    let via_cli = p.json(&args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(
        show["result"],
        via_cli,
        "looked for the page's claims.show entry to equal `tm {}` (G9); they differ",
        args.join(" ")
    );
    let recorded = via_cli["verdicts"].as_array().unwrap().last().unwrap();
    assert_eq!(
        recorded["body"]["assertion"]["outcome"], "not_checkable",
        "the recorded verdict the page shows is the not-checkable one; got {recorded}"
    );
}

/// M4 (p8-prep review; 7.3: `error` is shown with its code; 11.20): a
/// check the Checker stops before the assertion records `assertion` `null`
/// beside `error`. Here `tm table spec` sets de.tsv's spec again with
/// `padj` a `str`, so claim 1's `padj < 0.05` no longer validates
/// (`E6004`) at `tm claim check`. The CLI's text, the claim page, the
/// report page, and the index cell show the assertion as `error (E6004)`,
/// never as "no system check", and the index cell is not-all-hold with the
/// error listed first.
#[test]
fn an_errored_check_shows_its_assertion_as_error_with_its_code_on_every_reader() {
    let p = Project::initialized();
    p.ok(&[
        "file",
        "register",
        "de.tsv",
        "--title",
        "Differential expression, cold stress",
        "--description",
        "Per-gene log2 fold change, adjusted p-value, and base mean",
    ]);
    p.ok(&[
        "table",
        "spec",
        "de.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    p.ok(&["report", "add", "report.md"]);
    let args = p.claim_args(1);
    let mut full = vec!["claim", "add"];
    full.extend(args.iter().map(String::as_str));
    let added = p.json(&full);
    assert_eq!(
        (&added["ref"], &added["verdict"]["assertion"]["outcome"]),
        (&json!("C1"), &json!("holds")),
        "claim 1 holds under the fixture's spec; got {added}"
    );
    p.ok(&[
        "table",
        "spec",
        "de.tsv",
        "--key",
        "gene_id",
        "--types",
        "gene_id:str,log2FoldChange:dec,padj:str,baseMean:dec",
        "--missing",
        "padj:NA",
    ]);
    let c = p.json(&["claim", "check", "C1"]);
    assert_eq!(
        (
            &c["verdict"]["evidence"]["outcome"],
            &c["verdict"]["assertion"],
            &c["verdict"]["error"]["code"]
        ),
        (&json!("holds"), &Value::Null, &json!("E6004")),
        "looked for the check stopped before the assertion: evidence holds, assertion null, error E6004; got {c}"
    );
    let text = p.ok(&["claim", "check", "C1"]);
    assert!(
        text.contains("assertion: error (E6004)") && !text.contains("no system check"),
        "looked for tm claim check's text to show the assertion as error (E6004); got {text}"
    );
    let out = p.tmp.path().join("errored");
    p.ok(&["view", "--out", out.to_str().unwrap()]);
    let error_span = "<span class=\"verdict assertion error\">error (E6004)</span>";
    let page = std::fs::read_to_string(out.join("claims/C1.html")).unwrap();
    assert!(
        page.contains(&format!("<tr><th>Assertion</th><td>{error_span}")),
        "looked for the claim page's verdict to show the assertion as error (E6004); the page around \"Assertion\": {}",
        around(&page, "<tr><th>Assertion</th><td><span", 200)
    );
    assert!(
        !page.contains("no system check"),
        "looked for no \"no system check\" on the page of a claim with an assertion check; the page around it: {}",
        around(&page, "no system check", 200)
    );
    let shown = tm_data(&page)
        .into_iter()
        .find(|e| e["query"] == "claims.show")
        .expect("the claims.show call is embedded");
    let recorded = shown["result"]["verdicts"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(
        (
            &recorded["body"]["assertion"],
            &recorded["body"]["error"]["code"]
        ),
        (&Value::Null, &json!("E6004")),
        "the page shows the recorded errored verdict; got {recorded}"
    );
    let report = std::fs::read_to_string(out.join("reports/T1.html")).unwrap();
    assert!(
        report.contains(&format!("<td>{error_span}</td>")),
        "looked for the report page's assertion column to show error (E6004); the page around \"error (\": {}",
        around(&report, "error (", 200)
    );
    let index = std::fs::read_to_string(out.join("index.html")).unwrap();
    let cell = format!(
        "<span class=\"checks not-all-hold\">assertion {error_span}; evidence <span class=\"verdict evidence holds\">holds</span></span>"
    );
    assert!(
        index.contains(&cell),
        "looked for C1's index cell not-all-hold with the errored assertion first; the index around \"checks\": {}",
        around(&index, "<span class=\"checks", 300)
    );
}

#[test]
fn doctor_reports_the_directories_and_the_engine() {
    let p = Project::initialized();
    let d = p.json(&["doctor"]);
    assert_eq!(d["dirs"][0]["role"], "record", "{d}");
    assert_eq!(d["dirs"][0]["exclusive_create"], true, "{d}");
    assert_eq!(
        d["dirs"][0]["rename_visible"], true,
        "the probe ran with tm as its child; {d}"
    );
    assert!(d["duckdb"]["version"].is_string(), "{d}");
    let text = p.ok(&["doctor"]);
    assert!(text.starts_with("doctor: "), "{text}");
    assert!(text.contains("record directory"), "{text}");
}

/// An index the doctor cannot open (here: a directory where `index.sqlite`
/// should be, so SQLite cannot open it) still gets the full report, where
/// `tm doctor` printed the open's bare error, while a command that needs
/// the index still fails (full review of 2026-12-22, "Possible issues":
/// doctor opens the index before probing). The cache root is a fresh
/// writable directory, since `cache_root` falls back to `/tmp` when
/// `XDG_CACHE_HOME` is unwritable.
#[test]
fn doctor_prints_its_report_when_the_index_cannot_be_opened() {
    let p = Project::initialized();
    let fresh = p.tmp.path().join("cache-fresh");
    std::fs::create_dir_all(&fresh).unwrap();
    let first = p
        .tm()
        .env("XDG_CACHE_HOME", &fresh)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let v: Value = serde_json::from_slice(&first.stdout).unwrap();
    let index_dir = std::path::PathBuf::from(v["dirs"][1]["path"].as_str().unwrap());
    let index = index_dir.join("index.sqlite");
    assert!(
        index.is_file(),
        "the first doctor opened the index at {}",
        index.display()
    );
    std::fs::remove_file(&index).unwrap();
    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(index_dir.join(format!("index.sqlite{suffix}")));
    }
    std::fs::create_dir(&index).unwrap();
    let listing = p
        .tm()
        .env("XDG_CACHE_HOME", &fresh)
        .args(["claim", "list", "--json"])
        .output()
        .unwrap();
    assert!(
        !listing.status.success(),
        "a command that needs the index fails on it; got {}",
        String::from_utf8_lossy(&listing.stdout)
    );
    let run = p
        .tm()
        .env("XDG_CACHE_HOME", &fresh)
        .args(["doctor", "--json"])
        .output()
        .unwrap();
    let v: Value = serde_json::from_slice(&run.stdout).unwrap_or_else(|e| {
        panic!(
            "looked for the full report as JSON on stdout; got {e}: {}\nstderr: {}",
            excerpt(&String::from_utf8_lossy(&run.stdout)),
            String::from_utf8_lossy(&run.stderr)
        )
    });
    assert_eq!(v["dirs"][1]["role"], "index", "{v}");
    assert_eq!(v["dirs"][1]["path"].as_str(), index_dir.to_str(), "{v}");
    assert!(
        v["duckdb"]["version"].is_string(),
        "the rest of the report is there; {v}"
    );
    // The unopenable index is the report's refusal: exit 1, E2003, naming it.
    assert_eq!(run.status.code(), Some(1), "{v}");
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["refusal"]["code"], "E2003", "{v}");
    assert!(
        v["refusal"]["message"]
            .as_str()
            .unwrap()
            .contains("cannot be opened"),
        "{v}"
    );
    assert!(v["index_open_error"].is_string(), "{v}");
    let text = p
        .tm()
        .env("XDG_CACHE_HOME", &fresh)
        .args(["doctor"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&text.stdout);
    assert!(text.contains("index: cannot be opened"), "{text}");
}

/// Section 9's doctor row (review m6): a record directory that fails a
/// check 2.3 says the doctor refuses (here: not writable) is `E2003`,
/// exit 1, after the full report; `--json` carries the refusal. Root, whom
/// no directory mode stops, cannot make the record unwritable, so as root
/// alone the test prints a `skipped:` note and stops; for anyone else the
/// mode must hold.
#[test]
fn doctor_exits_1_with_e2003_when_a_refused_check_fails_and_still_prints_its_report() {
    use std::os::unix::fs::PermissionsExt as _;

    if running_as_root() {
        eprintln!("skipped: running as root, whom no directory mode keeps out of the record");
        return;
    }
    let p = Project::initialized();
    let record = p.tmp.path().join("record");
    let original = std::fs::metadata(&record).unwrap().permissions();
    let mut read_only = original.clone();
    read_only.set_mode(0o555);
    std::fs::set_permissions(&record, read_only).unwrap();
    assert!(
        std::fs::File::create(record.join("probe-as-root")).is_err(),
        "mode 0555 keeps this user from writing in the record directory"
    );
    let json_run = p.tm().args(["doctor", "--json"]).output().unwrap();
    let text_run = p.tm().args(["doctor"]).output().unwrap();
    std::fs::set_permissions(&record, original).unwrap();
    assert_eq!(
        json_run.status.code(),
        Some(1),
        "looked for exit 1 (E2003's) from tm doctor on a read-only record; got {:?}, stderr {}",
        json_run.status.code(),
        String::from_utf8_lossy(&json_run.stderr)
    );
    let v: Value = serde_json::from_slice(&json_run.stdout).unwrap_or_else(|e| {
        panic!(
            "looked for the full report as JSON on stdout; got {e}: {}",
            excerpt(&String::from_utf8_lossy(&json_run.stdout))
        )
    });
    assert_eq!(v["ok"], false, "looked for ok false; got {v}");
    assert_eq!(
        v["refusal"]["code"], "E2003",
        "looked for the refusal in the report; got {v}"
    );
    assert_eq!(
        v["dirs"][0]["writable"], false,
        "looked for the record directory reported unwritable; got {v}"
    );
    assert!(
        String::from_utf8_lossy(&json_run.stderr).contains("E2003"),
        "looked for the code on stderr; got {}",
        String::from_utf8_lossy(&json_run.stderr)
    );
    let text = String::from_utf8_lossy(&text_run.stdout);
    assert!(
        text_run.status.code() == Some(1)
            && text.starts_with("doctor: problems found")
            && text.contains("record directory")
            && text.contains("refused: E2003"),
        "looked for exit 1, the full text report, and its refused line; got exit {:?} with {}",
        text_run.status.code(),
        excerpt(&text)
    );
}

/// Item 83 (review n9): the `possibly agent-issued` note is printed by
/// every owner verb from one place and by no read verb.
#[test]
fn the_possibly_agent_issued_note_is_on_every_owner_verb_and_no_read_verb() {
    let p = Project::initialized();
    let run = |args: &[&str]| -> String {
        let out = p
            .tm()
            .args(args)
            .env("CLAUDECODE", "1")
            .env("AGENTBOX_AGENT", "claude")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "looked for exit 0 from tm {} under a harness variable; got {:?} with {}",
            args.join(" "),
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let note = "note: possibly agent-issued (harness claude)";
    for owner in [
        &["settings", "set", "view.rows_per_page", "9"][..],
        &["settings", "unset", "view.rows_per_page"],
        &["report", "add", "report.md"],
        &["lock", "break"],
        &["audit"],
        &["status"],
    ] {
        let text = run(owner);
        assert!(
            text.starts_with(note),
            "looked for the note first in tm {}'s output; got {}",
            owner.join(" "),
            excerpt(&text)
        );
    }
    for read in [
        &["settings", "show"][..],
        &["report", "list"],
        &["lock", "status"],
        &["status", "--flags"],
        &["audit", "last"],
        &["doctor"],
    ] {
        let text = run(read);
        assert!(
            !text.contains("possibly agent-issued"),
            "looked for no note from the read verb tm {}; got {}",
            read.join(" "),
            excerpt(&text)
        );
    }
}

/// 11.19 (owner ruling on re-audit r2, 2026-12-09): `harness.env_vars`
/// adds names to the built-in list. After `tm settings set
/// harness.env_vars` to a list without the built-in names, an owner verb
/// run with a built-in harness variable set is still labeled `possibly
/// agent-issued`; the added name labels too, and no variable labels
/// nothing.
#[test]
fn a_harness_env_vars_list_without_the_built_ins_still_labels_them() {
    let p = Project::initialized();
    p.ok(&["settings", "set", "harness.env_vars", "TM_EXTRA_HARNESS"]);
    let shown = p.json(&["settings", "show"]);
    let row = shown
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["key"] == "harness.env_vars"))
        .cloned()
        .unwrap_or(Value::Null);
    assert_eq!(
        row["value"]["v"][0]["v"], "TM_EXTRA_HARNESS",
        "looked for harness.env_vars stored as [TM_EXTRA_HARNESS]; got {row}"
    );
    let note = "note: possibly agent-issued (a harness variable is set)";
    let run = |var: Option<&str>| -> String {
        let mut c = p.tm();
        c.args(["settings", "set", "view.rows_per_page", "9"]);
        if let Some(v) = var {
            c.env(v, "1");
        }
        let out = c.output().unwrap();
        assert!(
            out.status.success(),
            "looked for exit 0 from tm settings set with {var:?} set; got {:?} with {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    for var in ["AGENTBOX_SESSION", "CLAUDECODE", "TM_EXTRA_HARNESS"] {
        let text = run(Some(var));
        assert!(
            text.starts_with(note),
            "looked for the possibly agent-issued note first with {var} set and harness.env_vars [TM_EXTRA_HARNESS]; got {}",
            excerpt(&text)
        );
    }
    let text = run(None);
    assert!(
        !text.contains("possibly agent-issued"),
        "looked for no note with no harness variable set; got {}",
        excerpt(&text)
    );
}

#[test]
fn lock_status_and_break_without_a_holder() {
    let p = Project::initialized();
    let s = p.json(&["lock", "status"]);
    assert!(s.is_null(), "not held; {s}");
    assert_eq!(p.ok(&["lock", "status"]).trim(), "not held");
    let b = p.json(&["lock", "break"]);
    assert!(b["taken_over"].is_null(), "nothing to break; {b}");
}

#[test]
fn settings_show_set_and_unset() {
    // Section 10's settings.show (owner ruling, 2026-12-03): the effective
    // value, the 11.19 default with set_by null while unset; the set value
    // with its settings.changed event after a set; the default again after
    // the unset; null for a key with no default.
    let p = Project::initialized();
    let row_of = |show: &Value, key: &str| -> Value {
        show.as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == key)
            .unwrap_or_else(|| panic!("looked for {key} in settings.show; got {show}"))
            .clone()
    };
    let show = p.json(&["settings", "show"]);
    let row = row_of(&show, "view.rows_per_page");
    assert_eq!(row["default"], json!({"t": "int", "v": "500"}), "{row}");
    assert_eq!(
        row["value"],
        json!({"t": "int", "v": "500"}),
        "unset: the effective value is the 11.19 default; {row}"
    );
    assert!(row["set_by"].is_null(), "unset: no event set it; {row}");
    let budget = row_of(&show, "keep.budget_mib");
    assert!(
        budget["value"].is_null() && budget["default"].is_null() && budget["set_by"].is_null(),
        "a key with no default reads null while unset; {budget}"
    );
    let set = p.json(&["settings", "set", "view.rows_per_page", "3"]);
    assert_eq!(set["value"], json!({"t": "int", "v": "3"}), "{set}");
    let show = p.json(&["settings", "show"]);
    let row = row_of(&show, "view.rows_per_page");
    assert_eq!(row["value"], json!({"t": "int", "v": "3"}), "set: {row}");
    assert!(
        row["set_by"].as_str().unwrap().starts_with("sha256:"),
        "set: set_by is the settings.changed event; {row}"
    );
    let list = p.json(&["settings", "set", "manifest.ignore", "*.log", "tmp/"]);
    assert_eq!(list["value"]["t"], "list", "{list}");
    p.json(&["settings", "unset", "view.rows_per_page"]);
    let show = p.json(&["settings", "show"]);
    let row = row_of(&show, "view.rows_per_page");
    assert_eq!(
        (&row["value"], &row["set_by"]),
        (&json!({"t": "int", "v": "500"}), &Value::Null),
        "unset again: the default, no event; {row}"
    );
    assert_eq!(p.code(&["settings", "set", "no.such.key", "1"]), "E7001");
    assert_eq!(
        p.code(&["settings", "set", "view.rows_per_page", "0"]),
        "E7002"
    );
    assert_eq!(
        p.code(&["settings", "set", "hashing.trust_ctime", "maybe"]),
        "E7002"
    );
    assert_eq!(p.code(&["settings", "unset", "no.such.key"]), "E7001");
}

#[test]
fn a_record_whose_format_is_above_this_binary_reads_and_refuses_writes_with_e2008() {
    // E2008 (11.12; item 73; NFR Rollout): record.json's `format` raised
    // past this binary's; the record opens read-only, every write is
    // refused with the format needed in the message.
    let p = Project::initialized();
    let path = p.tmp.path().join("record/record.json");
    let mut header: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let format = header["format"].as_u64().unwrap();
    header["format"] = json!(format + 1);
    std::fs::write(&path, format!("{header}\n")).unwrap();
    let show = p.json(&["settings", "show"]);
    assert!(
        show.is_array(),
        "a read still serves from a read-only record; got {show}"
    );
    let (exit, obj) = p.refused(&["settings", "set", "view.rows_per_page", "3"]);
    assert_eq!(exit, 1, "a catalog refusal; {obj}");
    assert_eq!(obj["code"], "E2008", "looked for E2008; got {obj}");
    assert!(
        obj["message"]
            .as_str()
            .unwrap()
            .contains(&(format + 1).to_string()),
        "the message names the record's format; got {}",
        obj["message"]
    );
}

// ------------------------------------------------------------- exit codes

#[test]
fn exit_code_2_is_usage() {
    let p = Project::initialized();
    let out = p.tm().args(["file", "frobnicate"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = p
        .tm()
        .args(["claim", "add", "--sentence", "x"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "missing required flags");
    let out = p.tm().args(["init"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(2),
        "init needs --record or --attach"
    );
    let out = p.tm().args(["--version"]).output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("tm "));
}

/// Item 83's one rule for a malformed argument (review m5): a value not
/// of its form is a usage fault, exit 2, met by clap with no catalog code;
/// a well-formed handle or ref that names nothing is the Core's refusal
/// with its code.
#[test]
fn a_malformed_argument_is_a_usage_fault_and_an_unknown_one_a_catalog_refusal() {
    let p = Project::initialized();
    let usage = |args: &[&str]| {
        let out = p.tm().args(args).output().unwrap();
        assert_eq!(
            out.status.code(),
            Some(2),
            "looked for exit 2 (usage) from tm {}; got {:?} with stderr {}",
            args.join(" "),
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            out.stdout.is_empty(),
            "looked for no error object on a usage fault; got {}",
            excerpt(&String::from_utf8_lossy(&out.stdout))
        );
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !err.contains("E3007") && !err.contains("E6201"),
            "looked for no catalog code on a usage fault; got {err}"
        );
    };
    usage(&["file", "lineage", "X"]);
    usage(&["file", "lineage", "F1"]);
    usage(&["claim", "show", "X"]);
    usage(&["claim", "evidence", "7"]);
    usage(&["claim", "list", "--cited", "X"]);
    usage(&["claim", "list", "--report", "report.md"]);
    usage(&["claim", "list", "--state", "x"]);
    usage(&["claim", "list", "--kind", "x"]);
    usage(&["audit", "--since", "nonsense"]);
    // Re-audit t4: file list --kind is input|output, and a --types entry
    // without a colon is not of its form.
    usage(&["file", "list", "--kind", "nonsense"]);
    usage(&[
        "table", "spec", "de.tsv", "--key", "gene_id", "--types", "gene_id",
    ]);
    let listed = p.json(&["file", "list", "--kind", "input"]);
    assert!(
        listed.is_array(),
        "looked for files.list's array from file list --kind input; got {listed}"
    );
    // Review n8: --start and --limit belong to the row range; beside the
    // cells spelling they are a usage fault, not ignored.
    usage(&["file", "rows", "F1@v1#gene_id=G01", "--start", "2"]);
    usage(&["table", "preview", "F1@v1#gene_id=G01", "--limit", "2"]);
    usage(&[
        "claim",
        "add",
        "--report",
        "report.md",
        "--sentence",
        "s",
        "--kind",
        "qualitative",
        "--cited",
        "F1@v1",
        "--ref",
        "X",
    ]);
    // Well formed and unknown: the Core's codes.
    assert_eq!(
        p.code(&["file", "lineage", "F1@v9"]),
        "E3007",
        "a well-formed version handle that names nothing"
    );
    assert_eq!(
        p.code(&["claim", "show", "C7"]),
        "E6201",
        "a well-formed ref that names nothing"
    );
}

#[test]
fn exit_code_1_prints_the_error_object_with_json_and_the_code_without() {
    let p = Project::initialized();
    let (exit, obj) = p.refused(&["claim", "show", "C7"]);
    assert_eq!(exit, 1);
    assert_eq!(obj["code"], "E6201", "{obj}");
    assert!(obj["message"].as_str().unwrap().contains("C7"), "{obj}");
    for key in [
        "code",
        "message",
        "rule",
        "field",
        "owner_command",
        "subject",
    ] {
        assert!(obj.get(key).is_some(), "the 11.12 object has {key}; {obj}");
    }
    let out = p.tm().args(["claim", "show", "C7"]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "no JSON without --json");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("E6201"),
        "the code is printed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn exit_code_3_when_the_lock_is_held_by_a_live_holder() {
    // `tm lock break` waits one takeover period (the 11.19 minimum, 30 s)
    // for a heartbeat that keeps changing, then gives up with E2201.
    let p = Project::initialized();
    p.ok(&["settings", "set", "lock.takeover_seconds", "30"]);
    let lock_path = p.tmp.path().join("record/main/lock");
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let holder = {
        let lock_path = lock_path.clone();
        let stop = stop.clone();
        std::thread::spawn(move || {
            let mut tick = 0u32;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let hb = format!("2026-12-03T00:{:02}:{:02}Z", tick / 60, tick % 60);
                let text = format!(
                    "{{\"epoch\":7,\"heartbeat\":\"{hb}\",\"host\":\"login9\",\"pid\":4242,\"started\":\"2026-12-03T00:00:00Z\"}}\n"
                );
                std::fs::write(&lock_path, text).unwrap();
                tick += 1;
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        })
    };
    let (exit, obj) = p.refused(&["lock", "break"]);
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    holder.join().unwrap();
    assert_eq!(obj["code"], "E2201", "{obj}");
    assert_eq!(exit, 3, "lock not acquired is exit 3; {obj}");
}

/// M9 (p8-prep review; 3.1: a command waiting for the lock prints the
/// holder's host, process ID, and the time until a takeover is allowed):
/// with a live holder's lock in place, `tm settings set` (opened with the
/// index catch-up) and `tm audit` (opened without it, and locking after
/// its first verification) each wait, name the holder on standard error,
/// and go on once the lock file is gone.
#[test]
fn a_writing_command_that_finds_the_lock_held_waits_and_says_who_holds_it() {
    let p = Project::initialized();
    let lock_path = p.tmp.path().join("record/main/lock");
    let holder_line = |tick: u32| {
        format!(
            "{{\"epoch\":7,\"heartbeat\":\"2026-12-20T00:00:{:02}Z\",\"host\":\"login9\",\"pid\":4242,\"started\":\"2026-12-20T00:00:00Z\"}}\n",
            tick % 60
        )
    };
    let commands: [&[&str]; 2] = [&["settings", "set", "view.rows_per_page", "3"], &["audit"]];
    for args in commands {
        std::fs::write(&lock_path, holder_line(0)).unwrap();
        // The holder beats until `tm` says it is waiting (read from its
        // standard error as it comes), then lets go: no fixed number of
        // beats, so a slow start does not fail the test.
        let mut child = p
            .tm_std()
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let waiting = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stderr_text = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let reader = {
            use std::io::BufRead as _;
            let waiting = waiting.clone();
            let stderr_text = stderr_text.clone();
            let err = child.stderr.take().unwrap();
            std::thread::spawn(move || {
                for line in std::io::BufReader::new(err).lines() {
                    let line = line.unwrap();
                    if line.contains("waiting for the lock") {
                        waiting.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    let mut all = stderr_text.lock().unwrap();
                    all.push_str(&line);
                    all.push('\n');
                }
            })
        };
        let beating = {
            let lock_path = lock_path.clone();
            let waiting = waiting.clone();
            std::thread::spawn(move || {
                for tick in 1..=120 {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    if waiting.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    std::fs::write(&lock_path, holder_line(tick)).unwrap();
                }
                std::fs::remove_file(&lock_path).unwrap();
            })
        };
        let out = child.wait_with_output().unwrap();
        beating.join().unwrap();
        reader.join().unwrap();
        let stderr = stderr_text.lock().unwrap().clone();
        assert!(
            out.status.success(),
            "looked for tm {} to go on once the lock file was gone; got exit {:?} with stderr: {stderr}",
            args.join(" "),
            out.status.code()
        );
        assert!(
            stderr.contains(
                "tm: waiting for the lock held by login9:4242 (heartbeat 2026-12-20T00:00:"
            ),
            "looked for tm {} to name the holder while it waited (3.1); got stderr: {stderr}",
            args.join(" ")
        );
        assert!(
            stderr.contains("takeover allowed in "),
            "the line gives the time until a takeover is allowed; got stderr: {stderr}"
        );
    }
}

#[test]
fn exit_code_4_when_the_audit_finds_an_integrity_failure() {
    let p = Project::fixture();
    // A digit of the first event line (project.created, never re-read
    // once folded) changes: the first digit of its `at` year, whatever the
    // calendar says, so its ID no longer matches.
    let seg = p.tmp.path().join("record/main/seg-000001.jsonl");
    let text = std::fs::read_to_string(&seg).unwrap();
    let at = text.find("\"at\":\"").expect("the first event's at") + "\"at\":\"".len();
    let digit = if &text[at..=at] == "2" { "3" } else { "2" };
    let changed = format!("{}{digit}{}", &text[..at], &text[at + 1..]);
    std::fs::write(&seg, changed).unwrap();
    let out = p.tm().args(["audit", "--json"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(4),
        "integrity failure found is exit 4; stdout {} stderr {}",
        excerpt(&String::from_utf8_lossy(&out.stdout)),
        excerpt(&String::from_utf8_lossy(&out.stderr))
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        v["integrity"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "segment_byte_changed"),
        "looked for segment_byte_changed among the findings; got {}",
        v["integrity"]
    );
    assert!(
        v["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E2103"),
        "a changed byte is corruption, E2103; got {}",
        v["errors"]
    );
    assert!(
        v["event"].is_null(),
        "no audit.completed on a tampered record (item 80); got {}",
        v["event"]
    );
    assert_eq!(
        (&v["report"]["ran"]["rerun"], &v["report"]["verdicts"]),
        (&json!(false), &Value::Null),
        "the stopped audit's report says the re-run did not run (item 80); got {}",
        v["report"]
    );
    assert!(
        Path::new(v["json_path"].as_str().unwrap()).is_file(),
        "the report was written before the exit; {}",
        v["json_path"]
    );
}

/// 11.12's exit 4 for the other integrity code (item 83; `main.rs`'s
/// mapping): a `HEAD` whose `batch` contradicts the last batch on the
/// chain is item 41's `head_field_mismatch`, a fork (`E2102`), which
/// `tm audit` reports before any lock with exit 4, the finding and its
/// code in the JSON report, no `audit.completed`, and `HEAD` left as the
/// tamper wrote it.
#[test]
fn exit_code_4_when_the_audit_finds_a_head_whose_fields_contradict_the_chain() {
    let p = Project::fixture();
    let head_path = p.tmp.path().join("record/main/HEAD");
    let mut head: Value =
        serde_json::from_str(&std::fs::read_to_string(&head_path).unwrap()).unwrap();
    let batch = head["batch"].as_u64().unwrap();
    assert!(batch > 0, "the fixture wrote batches; got HEAD {head}");
    head["batch"] = json!(batch + 1);
    let tampered = head.to_string();
    std::fs::write(&head_path, &tampered).unwrap();
    let out = p.tm().args(["audit", "--json"]).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(4),
        "a fork found is exit 4; stdout {} stderr {}",
        excerpt(&String::from_utf8_lossy(&out.stdout)),
        excerpt(&String::from_utf8_lossy(&out.stderr))
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        v["integrity"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "head_field_mismatch"),
        "looked for head_field_mismatch among the findings; got {}",
        v["integrity"]
    );
    assert!(
        v["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "E2102"
                && e["message"]
                    .as_str()
                    .is_some_and(|m| m.contains(&format!("HEAD.batch {}", batch + 1)))),
        "looked for an E2102 error naming HEAD.batch {}; got {}",
        batch + 1,
        v["errors"]
    );
    assert!(
        v["event"].is_null(),
        "no audit.completed on a forked record (item 80); got {}",
        v["event"]
    );
    assert_eq!(
        std::fs::read_to_string(&head_path).unwrap(),
        tampered,
        "the audit took no lock and left HEAD as the tamper wrote it"
    );
}

#[test]
fn audit_on_a_record_with_a_removed_line_writes_its_report_and_takes_no_lock() {
    // The segment_line_removed case through the binary (section 9's audit
    // row; item 80): the open-time index catch-up would have rebuilt from
    // the shifted chain and refused with E2103 before the report; the
    // audit now verifies first, writes its report under --out DIR naming
    // the case with its code, takes no lock, records no event, exits 4.
    let p = Project::initialized();
    p.ok(&["settings", "set", "view.rows_per_page", "7"]);
    p.ok(&["settings", "set", "view.rows_per_page", "8"]);
    let main = p.tmp.path().join("record/main");
    let seg = main.join("seg-000001.jsonl");
    let text = std::fs::read_to_string(&seg).unwrap();
    // Batch 2 is its header line {"b":2,...,"len":L,"n":1} and one event
    // line; the event line goes and the header's len becomes 0.
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("{\"b\":2,"))
        .unwrap_or_else(|| {
            panic!(
                "looked for batch 2's header; segment opens {}",
                excerpt(&text)
            )
        });
    let mut header: Value = serde_json::from_str(lines[at]).unwrap();
    header["len"] = json!(0);
    let mut tampered = String::new();
    for (i, line) in lines.iter().enumerate() {
        if i == at {
            tampered.push_str(&header.to_string());
            tampered.push('\n');
        } else if i != at + 1 {
            tampered.push_str(line);
        }
    }
    std::fs::write(&seg, &tampered).unwrap();
    let head_path = main.join("HEAD");
    let mut head: Value =
        serde_json::from_str(&std::fs::read_to_string(&head_path).unwrap()).unwrap();
    head["offset"] = json!(tampered.len());
    std::fs::write(&head_path, format!("{head}\n")).unwrap();
    let head_before = std::fs::read(&head_path).unwrap();
    let seg_before = std::fs::read(&seg).unwrap();

    let out_dir = p.tmp.path().join("audit-out");
    let out = p
        .tm()
        .args(["audit", "--out", out_dir.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(4),
        "integrity failure found is exit 4; stdout {} stderr {}",
        excerpt(&String::from_utf8_lossy(&out.stdout)),
        excerpt(&String::from_utf8_lossy(&out.stderr))
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "looked for tm audit's JSON on stdout; got {e}: {} (stderr {})",
            excerpt(&String::from_utf8_lossy(&out.stdout)),
            excerpt(&String::from_utf8_lossy(&out.stderr))
        )
    });
    assert!(
        v["integrity"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "segment_line_removed"),
        "looked for segment_line_removed among the findings; got {}",
        v["integrity"]
    );
    assert!(
        v["event"].is_null(),
        "no audit.completed; got {}",
        v["event"]
    );
    let json_path = PathBuf::from(v["json_path"].as_str().unwrap());
    assert!(
        json_path.starts_with(out_dir.join("audit")) && json_path.is_file(),
        "the report is under DIR/audit/; got {}",
        json_path.display()
    );
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(&json_path).unwrap()).unwrap();
    assert!(
        report["integrity"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["finding"] == "segment_line_removed" && f["code"] == "E2103"),
        "the written report names the case with its code; got {}",
        report["integrity"]
    );
    assert_eq!(
        (&report["files"], &report["verdicts"], &report["open"]),
        (&Value::Null, &Value::Null, &Value::Null),
        "a stopped audit re-hashes and re-runs nothing, and says so with null, not [] (item 80); {report}"
    );
    assert_eq!(
        report["ran"],
        json!({"verification": true, "rehash": false, "rerun": false}),
        "looked for ran naming verification alone; got {}",
        report["ran"]
    );
    let page = std::fs::read_to_string(v["html_path"].as_str().unwrap()).unwrap();
    assert!(
        page.contains("segment_line_removed") && page.contains("E2103"),
        "the page names the case and its code; page opens {}",
        excerpt(&page)
    );
    assert!(
        page.contains("not run: verification found 1 finding(s)"),
        "looked for the not-run cell on the stopped audit's page (item 80); page opens {}",
        excerpt(&page)
    );
    assert_eq!(
        std::fs::read(&head_path).unwrap(),
        head_before,
        "HEAD is as the tamper left it: no lock was taken"
    );
    assert_eq!(
        std::fs::read(&seg).unwrap(),
        seg_before,
        "the segment is as the tamper left it: no event was recorded"
    );
}

// --------------------------------------------------------------- parity

/// The verb and arguments for a section 10 query and its `params`.
fn args_for(query: &str, params: &Value) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut push = |a: &[&str]| args.extend(a.iter().map(|s| (*s).to_owned()));
    let opt = |args: &mut Vec<String>, flag: &str, v: &Value| match v {
        Value::Null => {}
        Value::String(s) => {
            args.push(flag.to_owned());
            args.push(s.clone());
        }
        other => {
            args.push(flag.to_owned());
            args.push(other.to_string());
        }
    };
    let s = |k: &str| params[k].as_str().unwrap().to_owned();
    match query {
        "files.list" => {
            push(&["file", "list"]);
            for k in ["level", "kind", "cited", "retired", "analysis", "text"] {
                opt(&mut args, &format!("--{k}"), &params[k]);
            }
        }
        "files.show" => push(&["file", "show", &s("file")]),
        "files.lineage" => {
            push(&["file", "lineage", &s("version")]);
            opt(&mut args, "--depth", &params["depth"]);
        }
        "claims.list" => {
            push(&["claim", "list"]);
            opt(&mut args, "--ref-prefix", &params["ref_prefix"]);
            for k in ["state", "kind", "cited", "flag", "report"] {
                opt(&mut args, &format!("--{k}"), &params[k]);
            }
        }
        "claims.show" | "claims.evidence" | "claims.citing_rows" => {
            let verb = match query {
                "claims.show" => "show",
                "claims.evidence" => "evidence",
                _ => "citing-rows",
            };
            push(&["claim", verb, &s("ref")]);
            opt(&mut args, "--limit", &params["limit"]);
        }
        "claims.history" => push(&["claim", "history", &s("ref")]),
        "reports.list" => push(&["report", "list"]),
        "reports.spans" => push(&["report", "spans", &s("report")]),
        "flags.list" => {
            push(&["status", "--flags"]);
            opt(&mut args, "--name", &params["name"]);
            opt(&mut args, "--subject", &params["subject"]);
        }
        "audit.last" => push(&["audit", "last"]),
        "settings.show" => push(&["settings", "show"]),
        other => panic!("no verb for query {other}"),
    }
    args
}

/// G9, the CLI half: every `tm-data` entry of every page equals the verb's
/// `--json` for the same query and parameters, refused entries included,
/// under a non-default `view.rows_per_page` so the limits are passed. A
/// second export (review n7), made after `de.tsv` is removed and its parse
/// cache dropped, has `claims.evidence` refused with `E3203` on the page
/// and from the verb, so the refused branch runs.
#[test]
fn static_view_parity_every_tm_data_entry_equals_the_verb_json() {
    // F1@v1 is kept as its fingerprint only before the claims, so the
    // second export below finds its bytes gone once the file is (5.6).
    let p = Project::fixture_after(|p| {
        p.ok(&["file", "keep", "F1@v1", "--fingerprint-only"]);
    });
    p.ok(&["settings", "set", "view.rows_per_page", "3"]);
    p.ok(&[
        "claim",
        "review",
        "C7",
        "--outcome",
        "question",
        "--note",
        "which batch?",
    ]);
    p.ok(&["audit"]);
    let (compared, refused) = parity(&p, &p.tmp.path().join("parity"));
    // Six calls on the index, two on the report page, one each on the flags
    // and audit pages, two per file page (files.show and the one version's
    // claims.list), and per claim page claims.show, claims.evidence,
    // claims.citing_rows, claims.history, a files.show per file its verdict
    // is against, and a files.lineage per cited version: the fixture's
    // eleven citations (C4 cites two files, the rest one) give 82.
    assert_eq!(
        compared, 82,
        "looked for every page's calls, 82 over the fixture; compared {compared}"
    );
    // 11.20 (M1): each claim page records a files.show call per file its
    // verdict's against names, compared like every other call; C4 cites
    // F1@v1 and F3@v1.
    let c4 = std::fs::read_to_string(p.tmp.path().join("parity/claims/C4.html")).unwrap();
    let files: Vec<Value> = tm_data(&c4)
        .into_iter()
        .filter(|e| e["query"] == "files.show")
        .map(|e| e["params"]["file"].clone())
        .collect();
    assert_eq!(
        files,
        vec![json!("F1"), json!("F3")],
        "looked for C4's page to record files.show for F1 and F3; got {files:?}"
    );
    assert!(
        refused.is_empty(),
        "looked for no refused entry in the fixture's export; got {refused:?}"
    );
    let de_cache = cache_file(&p, "de.tsv");
    std::fs::remove_file(p.repo.join("de.tsv")).unwrap();
    std::fs::remove_file(&de_cache).unwrap();
    let (compared_again, refused) = parity(&p, &p.tmp.path().join("parity-refused"));
    assert!(
        compared_again >= compared,
        "looked for every entry of the first export in the second; compared {compared_again} against {compared}"
    );
    assert!(
        !refused.is_empty() && refused.iter().all(|c| c == "E3203"),
        "looked for refused claims.evidence entries, every one E3203 (bytes missing); got {refused:?}"
    );
}

/// Export into `out` and compare every page's `tm-data` entries with the
/// verbs' `--json`: (entries compared, the codes of the refused ones).
fn parity(p: &Project, out: &Path) -> (usize, Vec<String>) {
    p.ok(&["view", "--out", out.to_str().unwrap()]);
    let mut pages = Vec::new();
    let mut reports = Vec::new();
    for entry in walk(out) {
        if entry.extension().is_some_and(|e| e == "html") {
            // 11.20: the last audit's report is copied into `DIR/audit/`;
            // it is item 80's own page, not an 11.20 page.
            if entry
                .parent()
                .and_then(|d| d.file_name())
                .is_some_and(|d| d == "audit")
            {
                reports.push(entry);
            } else {
                pages.push(entry);
            }
        }
    }
    assert_eq!(
        reports.len(),
        1,
        "looked for the one copied audit report under audit/; got {reports:?}"
    );
    assert_eq!(pages.len(), 19, "the gate A page set; got {pages:?}");
    let mut compared = 0;
    let mut refused = Vec::new();
    for page in &pages {
        let html = std::fs::read_to_string(page).unwrap();
        if page.file_name().is_some_and(|n| n == "audit.html") && !html.contains("id=\"tm-data\"") {
            continue;
        }
        for entry in tm_data(&html) {
            let query = entry["query"].as_str().unwrap();
            let args = args_for(query, &entry["params"]);
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let got = if entry.get("error").is_some() {
                let (exit, obj) = p.refused(&refs);
                assert_eq!(exit, 1, "a refused query exits 1; {obj}");
                refused.push(obj["code"].as_str().unwrap_or_default().to_owned());
                obj
            } else {
                p.json(&refs)
            };
            let want = entry.get("result").or_else(|| entry.get("error")).unwrap();
            assert_eq!(
                &got,
                want,
                "{}: tm {} --json differs from the page's {query} entry with params {}",
                page.display(),
                args.join(" "),
                entry["params"]
            );
            compared += 1;
        }
    }
    (compared, refused)
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

#[test]
fn probe_child_renames_the_probe_file() {
    let p = Project::empty();
    let from = p.tmp.path().join("probe.a");
    let to = p.tmp.path().join("probe.b");
    std::fs::write(&from, "probe\n").unwrap();
    p.tm()
        .arg("probe-child")
        .env("TM_PROBE_FROM", &from)
        .env("TM_PROBE_TO", &to)
        .assert()
        .success();
    assert!(to.is_file() && !from.exists(), "the child renamed the file");
}

/// The SHA-256 of a file as hex, for a checksum list.
fn sha256_hex(path: &Path) -> String {
    // The GNU line form is `<hex>  <name>`; tm-core's own hashing is the
    // reference, read back through `file show`'s fingerprint would need a
    // registration first, so a tiny SHA-256 is computed here by shelling
    // out to the system tool every smoke host has.
    let out = std::process::Command::new("sha256sum")
        .arg(path)
        .output()
        .expect("sha256sum is on the host");
    String::from_utf8(out.stdout)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned()
}

/// The repository boundary holds at every read, not only at registration:
/// a registered file swapped for a link to a file outside the repository
/// is `E3001` for `tm file hash` and for the status scan.
#[test]
fn a_registered_file_replaced_by_a_link_out_of_the_repository_is_e3001() {
    let p = Project::initialized();
    std::fs::write(p.repo.join("victim.tsv"), "k\tn\na\t1\n").unwrap();
    p.ok(&[
        "file",
        "register",
        "victim.tsv",
        "--title",
        "v",
        "--description",
        "d",
    ]);
    let outside = p.tmp.path().join("outside.tsv");
    std::fs::write(&outside, "k\tn\nb\t2\n").unwrap();
    std::fs::remove_file(p.repo.join("victim.tsv")).unwrap();
    std::os::unix::fs::symlink(&outside, p.repo.join("victim.tsv")).unwrap();
    let (exit, v) = p.refused(&["file", "hash", "F1", "--again"]);
    assert_eq!((exit, v["code"].as_str()), (1, Some("E3001")), "{v}");
    assert!(
        v["message"]
            .as_str()
            .unwrap_or("")
            .contains("outside the repository"),
        "{v}"
    );
    let (exit, v) = p.refused(&["status"]);
    assert_eq!((exit, v["code"].as_str()), (1, Some("E3001")), "{v}");
    let versions = p.json(&["file", "versions", "F1"]);
    assert_eq!(
        versions["versions"].as_array().map(Vec::len),
        Some(1),
        "no version of the outside bytes was recorded: {versions}"
    );
}

/// `tm init --attach` refuses a record inside the repository (`E2002`), as
/// `--record` does.
#[test]
fn attach_to_a_record_inside_the_repository_is_e2002() {
    let p = Project::initialized();
    let q = Project::empty();
    std::fs::rename(p.tmp.path().join("record"), q.repo.join("rec")).unwrap();
    let (exit, v) = q.refused(&["init", "--attach", "rec"]);
    assert_eq!((exit, v["code"].as_str()), (1, Some("E2002")), "{v}");
    assert!(!q.repo.join(".toulmin").exists(), "nothing was written");
}

/// A FIFO at `main/lock` is refused at once instead of blocking every
/// reader of the lock; an empty lock file is named as holding no holder.
#[test]
fn a_fifo_or_an_empty_file_at_the_lock_name_is_reported_not_waited_on() {
    let p = Project::initialized();
    let lock = p.tmp.path().join("record").join("main").join("lock");
    let made = std::process::Command::new("mkfifo")
        .arg(&lock)
        .status()
        .is_ok_and(|s| s.success());
    if made {
        // Polled with a deadline: without the fix the open blocks on the
        // FIFO for ever, and the test must fail, not hang.
        let mut child = p
            .tm_std()
            .args(["lock", "status"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            if std::time::Instant::now() > deadline {
                let _ = child.kill();
                panic!("tm lock status blocked on the FIFO at main/lock");
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let mut stderr = String::new();
        std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
        assert_eq!(status.code(), Some(1), "{stderr}");
        assert!(stderr.contains("not a regular file"), "{stderr}");
        std::fs::remove_file(&lock).unwrap();
    } else {
        eprintln!("skipped the FIFO half: mkfifo is not available");
    }
    std::fs::write(&lock, b"").unwrap();
    let text = p.ok(&["lock", "status"]);
    assert!(text.contains("names no holder"), "{text}");
    std::fs::remove_file(&lock).unwrap();
}

/// An action file whose `exported_at` is not a time is `E8103` before
/// anything else is checked (a crafted value carried terminal control
/// sequences that rewrote the listing the owner confirms).
#[test]
fn an_action_file_whose_exported_at_is_not_a_time_is_e8103() {
    let p = Project::initialized();
    let file = p.repo.join("act.json");
    std::fs::write(
        &file,
        concat!(
            "{\"actions\":1,\"exported_at\":\"2026-12-26T00:00:00Z\\u001b[3A\",",
            "\"chain_head\":\"sha256:",
            "0000000000000000000000000000000000000000000000000000000000000000\",",
            "\"items\":[]}"
        ),
    )
    .unwrap();
    let (exit, v) = p.refused(&["apply", file.to_str().unwrap()]);
    assert_eq!((exit, v["code"].as_str()), (1, Some("E8103")), "{v}");
    assert_eq!(v["field"].as_str(), Some("/exported_at"), "{v}");
}

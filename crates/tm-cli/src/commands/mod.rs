//! One module per `tm` object (item 84), and what they share: opening the
//! project from the working directory with the lock-wait message, and the
//! renderers for the values several commands print (flags, verdicts).

pub mod apply;
pub mod audit;
pub mod claim;
pub mod doctor;
pub mod file;
pub mod init;
pub mod lock;
pub mod report;
pub mod settings;
pub mod status;
pub mod table;
pub mod view;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Map, Value, json};
use tm_core::api::{LockHolder, SourceKind};
use tm_core::{Core, Dirs, Error, Result};

/// What a command prints: its `--json` value and its text.
pub struct Output {
    /// The `--json` rendering.
    pub json: Value,
    /// The text rendering (may be empty).
    pub text: String,
}

/// A command's outcome: what to print and the exit code: 0; 4 for an
/// audit that found an integrity failure; or, for `tm doctor`, the code of
/// the refusal its report names (1 for a catalog error), with the report
/// still printed.
pub struct Outcome {
    /// What to print.
    pub output: Output,
    /// The exit code.
    pub exit: i32,
}

/// Every command's result.
pub type Run = Result<Outcome>;

/// A successful command.
#[allow(
    clippy::unnecessary_wraps,
    reason = "every command returns `Run`; the helper keeps the call sites uniform"
)]
pub fn done(json: Value, text: impl Into<String>) -> Run {
    Ok(Outcome {
        output: Output {
            json,
            text: text.into(),
        },
        exit: 0,
    })
}

/// An owner verb's result (item 83: a verb that writes the record): as
/// [`done`], with the `possibly agent-issued` note first in the text when a
/// harness variable is set (5.6; item 72), from this one place for every
/// owner verb; a read verb prints none.
pub fn owner_done(core: &Core, json: Value, text: impl Into<String>) -> Run {
    let note = harness_note(core);
    done(json, format!("{note}{}", text.into()))
}

/// A read verb's result: the JSON is the query's result and the text is its
/// pretty form, so `--json` equals the page's `tm-data` entry (11.20, G9).
#[allow(
    clippy::unnecessary_wraps,
    reason = "every command returns `Run`; the helper keeps the call sites uniform"
)]
pub fn query(result: Value) -> Run {
    let text = pretty(&result);
    done(result, text)
}

/// Pretty JSON for the text form of a read verb.
pub fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string())
}

/// The second process of item 30a's rename probe (`tm probe-child`).
pub fn probe_child() -> Run {
    tm_core::api::rename_probe_child().map_err(|e| Error::Io {
        path: PathBuf::from("probe"),
        source: std::io::Error::other(e.to_string()),
    })?;
    done(Value::Null, "")
}

/// The working directory.
pub fn cwd() -> Result<PathBuf> {
    std::env::current_dir().map_err(|e| Error::Io {
        path: PathBuf::from("."),
        source: e,
    })
}

/// Open the project the working directory is in: the nearest ancestor with
/// `.toulmin/project.json`, else the directory itself (item 73's `E2004`
/// then says to run `tm init`). Paths the command was given resolve
/// against the working directory, and a wait for the lock prints
/// [`on_wait`]'s line (3.1).
pub fn open() -> Result<Core> {
    let cwd = cwd()?;
    let root = tm_core::project::find_repo_root(&cwd).unwrap_or_else(|| cwd.clone());
    let mut core = Core::open(&root, Dirs::from_env(), SourceKind::Cli)?;
    core.cwd = Some(cwd);
    core.on_wait = on_wait;
    Ok(core)
}

/// As [`open`] without the open-time index catch-up, for `tm audit`
/// (section 9's audit row: nothing that needs a sound chain runs before
/// the verification).
pub fn open_unsynced() -> Result<Core> {
    let cwd = cwd()?;
    let root = tm_core::project::find_repo_root(&cwd).unwrap_or_else(|| cwd.clone());
    let mut core = Core::open_unsynced(&root, Dirs::from_env(), SourceKind::Cli)?;
    core.cwd = Some(cwd);
    core.on_wait = on_wait;
    Ok(core)
}

/// As [`open`] for `tm doctor`: no index catch-up, and an in-memory index
/// when the real one cannot be opened, so the report is printed where
/// the open would have failed (`Core::open_for_doctor`).
pub fn open_for_doctor() -> Result<Core> {
    let cwd = cwd()?;
    let root = tm_core::project::find_repo_root(&cwd).unwrap_or_else(|| cwd.clone());
    let mut core = Core::open_for_doctor(&root, Dirs::from_env(), SourceKind::Cli)?;
    core.cwd = Some(cwd);
    core.on_wait = on_wait;
    Ok(core)
}

/// The lock-wait message (3.1): the holder's host and process ID and the
/// time until a takeover is allowed, on standard error.
pub fn on_wait(holder: &LockHolder, until_takeover: Duration) {
    eprintln!(
        "tm: waiting for the lock held by {}:{} (heartbeat {}); takeover allowed in {}s",
        holder.host,
        holder.pid,
        holder.heartbeat,
        until_takeover.as_secs()
    );
}

/// The `possibly agent-issued` note (5.6; item 72), when a harness
/// variable is set.
pub fn harness_note(core: &Core) -> String {
    if core.source.possibly_agent_issued() {
        match &core.source.harness_name {
            Some(name) => format!("note: possibly agent-issued (harness {name})\n"),
            None => "note: possibly agent-issued (a harness variable is set)\n".to_owned(),
        }
    } else {
        String::new()
    }
}

/// One line per flag or label, as `flags.list` returns them.
pub fn flags_text(flags: &[Value]) -> String {
    let mut out = String::new();
    for f in flags {
        let _ = writeln!(
            out,
            "{} `{}` on {} {}: {} (next: {})",
            str_of(f, "kind"),
            str_of(f, "name"),
            str_of(f, "subject_kind"),
            str_of(f, "subject"),
            str_of(f, "reason"),
            str_of(f, "next"),
        );
    }
    out
}

/// A member as text, `-` when absent or not a string.
pub fn str_of(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => "-".to_owned(),
        Some(other) => other.to_string(),
    }
}

/// A `claim.checked` body without its key map: the two outcomes, the
/// versions checked, the steps with their row counts, the hashes, the
/// error.
pub fn verdict_json(body: &Map<String, Value>) -> Value {
    let get = |k: &str| body.get(k).cloned().unwrap_or(Value::Null);
    json!({
        "evidence": get("evidence"),
        "assertion": get("assertion"),
        "against": get("against"),
        "steps": get("steps"),
        "final_rows_hash": get("final_rows_hash"),
        "key_map_hash": get("key_map_hash"),
        "error": get("error"),
    })
}

/// The verdict as text: each check with its outcome (an errored check's
/// assertion as `error` with its code, `shown_assertion`), then the
/// per-step row counts (CUJ 6). `unavailable` is the reason beside an
/// assertion check the Checker did not run
/// (`tm_core::read::claims::bytes_unavailable_reason`, the claim page's
/// clause), `None` for any other body.
pub fn verdict_text(body: &Map<String, Value>, unavailable: Option<&str>) -> String {
    let mut out = String::new();
    let evidence = body.get("evidence").and_then(|e| e.get("outcome"));
    let _ = write!(out, "evidence exists: {}", outcome_word(evidence));
    if let Some(detail) = body
        .get("evidence")
        .and_then(|e| e.get("detail"))
        .and_then(Value::as_str)
    {
        let _ = write!(out, " ({detail})");
    }
    out.push('\n');
    match body.get("assertion") {
        Some(Value::Object(a)) => {
            let _ = write!(out, "assertion: {}", outcome_word(a.get("outcome")));
            if let Some(reason) = unavailable {
                // The Checker did not run (7.2; 11.20): the reason, as the
                // claim page states it.
                let _ = write!(out, " ({reason})");
            } else if let Some(obs) = a.get("observed") {
                let _ = write!(out, " (observed {obs}");
                if let Some(exp) = a.get("expected").filter(|e| !e.is_null()) {
                    let _ = write!(out, ", expected {exp}");
                }
                out.push(')');
            }
            out.push('\n');
        }
        _ => match tm_core::read::claims::shown_assertion(None, body.get("error")) {
            Some(word) => {
                let code = body
                    .get("error")
                    .map_or_else(|| "-".to_owned(), |e| str_of(e, "code"));
                let _ = writeln!(out, "assertion: {word} ({code})");
            }
            None => out.push_str("assertion: no system check\n"),
        },
    }
    if let Some(Value::Object(e)) = body.get("error") {
        let _ = writeln!(
            out,
            "error: {} {}",
            str_of(&Value::Object(e.clone()), "code"),
            str_of(&Value::Object(e.clone()), "message")
        );
    }
    if let Some(Value::Array(steps)) = body.get("steps") {
        for (i, s) in steps.iter().enumerate() {
            let _ = writeln!(
                out,
                "step {}: {} -> {} rows ({})",
                i + 1,
                str_of(s, "op"),
                s.get("rows_out").and_then(Value::as_u64).unwrap_or(0),
                str_of(s, "description")
            );
        }
    }
    out
}

/// An outcome as its 7.3 word.
fn outcome_word(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.replace('_', " "),
        _ => "-".to_owned(),
    }
}

/// `--start` or `--limit` beside the 11.23 `cells` spelling is a usage
/// fault, exit 2, no catalog code (item 83): the keys name the rows, every
/// one. A bare version handle never holds a `#`, so the parser's check is
/// the presence of one.
pub fn range_flags_with_keys(
    verb: &str,
    cited: &[String],
    start: Option<u64>,
    limit: Option<usize>,
) {
    if cited.iter().any(|c| c.contains('#')) && (start.is_some() || limit.is_some()) {
        eprintln!(
            "tm {verb}: --start and --limit select a row range after a bare version handle; the #<column>=<value> spelling names its rows, so neither applies"
        );
        std::process::exit(2);
    }
}

/// Read a line of confirmation from standard input: `y` or `yes`.
pub fn confirmed(prompt: &str) -> bool {
    eprint!("{prompt} [y/N] ");
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim(), "y" | "Y" | "yes" | "YES" | "Yes")
}

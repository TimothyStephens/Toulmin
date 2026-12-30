//! `tm`, Toulmin's owner command line (design 4.1, section 12, items 83 to
//! 86). Thin by rule: each command parses its arguments, calls one Core
//! function, and renders the result. It holds no logic of its own, checks
//! no permission, and names no crate but `tm-core`, `tm-owner-cap`, `clap`,
//! `mimalloc`, and `serde_json`. It is the one binary that constructs an
//! `OwnerCap`, once per process (4.2 rule 4).
//!
//! The real entry point runs on a spawned thread with an 8 MiB stack,
//! since musl's default main-thread stack is too small for DuckDB's
//! planner (item 83; NFR Portability).
//!
//! Exit codes (item 83): 0 success, 1 refused by a catalog error (the code
//! printed), 2 usage, 3 lock not acquired (`E2201`), 4 integrity failure
//! found (`E2102`, `E2103`, or an audit whose integrity list is not
//! empty). `E2101`, a torn tail, is reported by the audit under exit 0
//! and refuses nothing (3.1).

// The 11.12 error shape is fixed and errors are the cold path, as in every
// other crate. The doc comments on the clap tree are the `--help` text the
// owner reads, so they carry no backticks.
#![allow(clippy::result_large_err, clippy::doc_markdown)]

mod commands;
mod doctor_report;

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use tm_core::Code;
use tm_core::api::{ClaimRef, EventId, Kind, ReportHandle, State, VersionHandle};
use tm_core::audit::Since;
use tm_owner_cap::OwnerCap;

use crate::commands::{Outcome, Run};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

// Item 83's one rule for a malformed argument: a value not of its form is
// a usage fault (exit 2, no catalog code), met by clap's value parsers
// here, each over the Core's own `parse`; whether a well-formed handle or
// ref names anything is the Core's to decide, with its catalog code. The
// CLI constructs no catalog error.

/// `F<n>@v<m>`.
fn version_handle(s: &str) -> Result<VersionHandle, String> {
    VersionHandle::parse(s).ok_or_else(|| format!("{s:?} is not a version handle F<n>@v<m>"))
}

/// `C<n>` (or `S<n>.<m>`, gate B).
fn claim_ref(s: &str) -> Result<ClaimRef, String> {
    ClaimRef::parse(s).ok_or_else(|| format!("{s:?} is not a claim ref C<n>"))
}

/// `T<n>`.
fn report_handle(s: &str) -> Result<ReportHandle, String> {
    ReportHandle::parse(s).ok_or_else(|| format!("{s:?} is not a report handle T<n>"))
}

/// A claim state word.
fn claim_state(s: &str) -> Result<State, String> {
    State::parse(s).ok_or_else(|| format!("{s:?} is not added, reviewed, retracted, or superseded"))
}

/// A claim kind word.
fn claim_kind(s: &str) -> Result<Kind, String> {
    Kind::parse(s).ok_or_else(|| format!("{s:?} is not quantitative, qualitative, or mixed"))
}

/// A `--types` entry, `COL:TYPE`: one without a colon is not of its form
/// (item 83). Whether the column and the type are valid is the Core's.
fn type_entry(s: &str) -> Result<String, String> {
    if s.contains(':') {
        Ok(s.to_owned())
    } else {
        Err(format!(
            "{s:?} is not COL:TYPE; --types takes COL:TYPE entries"
        ))
    }
}

/// `LAST` or an event ID; whether the ID is an `audit.completed` on the
/// chain is the Core's `E7201`.
fn since(s: &str) -> Result<Since, String> {
    if s == "LAST" {
        return Ok(Since::Last);
    }
    EventId::parse(s)
        .map(Since::Event)
        .ok_or_else(|| format!("{s:?} is not LAST or an event ID (sha256:<64 hex>)"))
}

/// Toulmin links every claim in a report to the exact evidence behind it.
#[derive(Parser)]
#[command(name = "tm", version, long_about = None)]
struct Cli {
    /// Print the result as JSON. For a read verb this is the query's
    /// result, the same JSON a static page's tm-data entry holds for the
    /// same query and parameters.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create the record and bind it to this repository, or attach an
    /// existing record to this checkout or machine
    Init(InitArgs),
    /// Read in, scan the registered inputs, and list the open flags with
    /// their next commands
    Status(StatusArgs),
    /// Registered and tracked files
    #[command(subcommand)]
    File(FileCmd),
    /// Parse specs and table previews
    #[command(subcommand)]
    Table(TableCmd),
    /// Claims: add, read, check, review, correct
    #[command(subcommand)]
    Claim(ClaimCmd),
    /// Registered reports and their spans
    #[command(subcommand)]
    Report(ReportCmd),
    /// Write the static view
    View(ViewArgs),
    /// Confirm and commit an action file the static view produced
    Apply(ApplyArgs),
    /// Re-hash everything, verify every chain, re-run every claim check
    Audit(AuditArgs),
    /// Environment checks on the record and cache directories
    Doctor,
    /// The main-chain lock
    #[command(subcommand)]
    Lock(LockCmd),
    /// Settings
    #[command(subcommand)]
    Settings(SettingsCmd),
    /// The second process of the rename-visibility probe (item 30a), run
    /// by tm init and tm doctor with this binary as the child
    #[command(hide = true, name = "probe-child")]
    ProbeChild,
}

#[derive(Args)]
pub struct InitArgs {
    /// Create the record at this path (outside the repository)
    #[arg(long, required_unless_present = "attach", conflicts_with = "attach")]
    pub record: Option<PathBuf>,
    /// Bind this checkout or machine to an existing record
    #[arg(long)]
    pub attach: Option<PathBuf>,
}

#[derive(Args)]
pub struct StatusArgs {
    /// Ignore the stat cache's snapshots: every registered input is looked
    /// at as if new (one above the inline threshold is left unconfirmed
    /// unless --hash is given too)
    #[arg(long)]
    pub refresh: bool,
    /// Hash stat-changed files above the inline threshold too
    #[arg(long)]
    pub hash: bool,
    /// List the open flags and labels (flags.list), a read that takes no
    /// lock and reads nothing in; its span flags are the last scan's
    #[arg(long, conflicts_with_all = ["refresh", "hash"])]
    pub flags: bool,
    /// With --flags: only the flags and labels of this name
    #[arg(long, requires = "flags")]
    pub name: Option<String>,
    /// With --flags: only this subject (a ref, a handle, a span)
    #[arg(long, requires = "flags")]
    pub subject: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum LevelArg {
    Tracked,
    Registered,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum FileKindArg {
    Input,
    Output,
}

#[derive(Subcommand)]
pub enum FileCmd {
    /// Register an input file or directory with a title and a description
    Register {
        /// The path inside the repository
        path: PathBuf,
        /// A short title for the file
        #[arg(long)]
        title: String,
        /// What the file is, in a sentence
        #[arg(long)]
        description: String,
        /// Where the file came from (free text, recorded with the identity)
        #[arg(long)]
        source: Option<String>,
        /// A provider checksum list (GNU or BSD form) compared once (not with --defer-hash: the comparison needs the hash)
        #[arg(long, conflicts_with = "defer_hash")]
        checksums: Option<PathBuf>,
        /// Register the identity without hashing (hash it later with tm file hash)
        #[arg(long)]
        defer_hash: bool,
    },
    /// Hash a deferred registration, or hash again
    Hash {
        /// F<n> or path
        handle: String,
        /// Hash a file already hashed, recording a new version when its bytes changed
        #[arg(long)]
        again: bool,
        /// A provider checksum list (GNU or BSD form) compared with the hash
        #[arg(long)]
        checksums: Option<PathBuf>,
    },
    /// A file's identity, versions, attributes, flags, parse spec, panels
    Show {
        /// F<n> or path
        handle: String,
    },
    /// The same as show (files.show)
    Versions {
        /// F<n> or path
        handle: String,
    },
    /// Every file identity (files.list)
    List {
        #[arg(long, value_enum)]
        level: Option<LevelArg>,
        /// input or output
        #[arg(long, value_enum)]
        kind: Option<FileKindArg>,
        /// Cited by at least one claim (true) or by none (false)
        #[arg(long)]
        cited: Option<bool>,
        #[arg(long)]
        retired: Option<bool>,
        /// An analysis handle (gate C)
        #[arg(long)]
        analysis: Option<String>,
        /// Text search over title, description, and path
        #[arg(long)]
        text: Option<String>,
    },
    /// Rows of a table version: a version handle for a row
    /// range, or F<n>@v<m>#<column>=<value> for rows by key
    Rows {
        #[arg(required = true, num_args = 1..)]
        cited: Vec<String>,
        /// First row of the range, 0-based
        #[arg(long)]
        start: Option<u64>,
        /// Rows in the range (default view.rows_per_page)
        #[arg(long)]
        limit: Option<usize>,
        /// Columns to return, comma-separated (all by default)
        #[arg(long, value_delimiter = ',')]
        columns: Option<Vec<String>>,
    },
    /// The tree from a version back to registered inputs (files.lineage)
    Lineage {
        /// F<n>@v<m>
        #[arg(value_parser = version_handle)]
        handle: VersionHandle,
        #[arg(long)]
        depth: Option<u64>,
    },
    /// Copy a version's bytes into the record
    Keep {
        /// F<n>@v<m>, or F<n> for its latest version
        handle: String,
        /// Keep only the fingerprint (the claims citing it are labeled
        /// "evidence not kept")
        #[arg(long)]
        fingerprint_only: bool,
    },
    /// Mark a file removable: the on-disk file may be deleted
    Removable {
        /// F<n> or path
        handle: String,
    },
    /// Restore a retired file (no file is retired before gate C, so until
    /// then it refuses every file with E3201)
    Restore {
        /// F<n> or path
        handle: String,
    },
    /// Rename an input, keeping its versions
    Rename {
        /// F<n> or path
        from: String,
        /// The new path inside the repository
        to: PathBuf,
    },
    /// Register panel names on an image version
    Panels {
        /// F<n>@v<m>, or F<n> for its latest version
        handle: String,
        /// The panel names, in order (A B ...)
        #[arg(required = true, num_args = 1..)]
        names: Vec<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SpecialArg {
    Missing,
    Value,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum FormatArg {
    Csv,
    Tsv,
    Parquet,
}

#[derive(Subcommand)]
pub enum TableCmd {
    /// Set a table's parse spec: key, column types, missing tokens
    Spec {
        /// F<n> or path
        path: String,
        /// Key column, or composite key as COL,COL
        #[arg(long, value_delimiter = ',', required = true)]
        key: Vec<String>,
        /// Column types in file order, as COL:TYPE,... (int, dec, str,
        /// bool, date, datetime, float64)
        #[arg(long, value_delimiter = ',', required = true, value_parser = type_entry)]
        types: Vec<String>,
        /// Missing tokens, as TOKENS (every column) or COL:TOKENS (one
        /// column), TOKENS comma-separated; repeatable
        #[arg(long)]
        missing: Vec<String>,
        /// What a NaN token is in a float64 column (default missing)
        #[arg(long, value_enum)]
        nan: Option<SpecialArg>,
        /// What an infinity token is in a float64 column (default missing)
        #[arg(long, value_enum)]
        inf: Option<SpecialArg>,
        /// The file has no header line
        #[arg(long)]
        no_header: bool,
        /// The delimiter (default: tab for tsv, comma for csv)
        #[arg(long)]
        delimiter: Option<char>,
        /// The format (default: from the file's extension)
        #[arg(long, value_enum)]
        format: Option<FormatArg>,
    },
    /// Rows of a table, or every step's output of a steps
    /// file over its own tables (with --steps)
    Preview {
        /// A version handle for a row range, or F<n>@v<m>#<column>=<value>
        /// for rows by key
        #[arg(num_args = 1.., required_unless_present = "steps", conflicts_with = "steps")]
        cited: Vec<String>,
        /// First row of the range, 0-based
        #[arg(long, conflicts_with = "steps")]
        start: Option<u64>,
        /// Rows per step or range (default view.rows_per_page)
        #[arg(long)]
        limit: Option<usize>,
        /// Columns to return, comma-separated
        #[arg(long, value_delimiter = ',', conflicts_with = "steps")]
        columns: Option<Vec<String>>,
        /// A steps file (docs/user/claims.md); its "tables" member names the versions read
        #[arg(long)]
        steps: Option<PathBuf>,
    },
    /// Validate a steps file and describe each step in plain language
    ///; no table is read
    Describe {
        #[arg(long)]
        steps: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum KindArg {
    Quantitative,
    Qualitative,
    Mixed,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum OutcomeArg {
    Confirmed,
    Disputed,
    Question,
}

#[derive(Args, Clone)]
pub struct ClaimAddArgs {
    /// The registered report (T<n> or its path) the claim's span is in
    #[arg(long)]
    pub report: String,
    /// The ref you expect to be allocated (refused when it is not the next C<n>)
    #[arg(long, value_name = "REF", value_parser = claim_ref)]
    pub r#ref: Option<ClaimRef>,
    /// The sentence as written in the report
    #[arg(long)]
    pub sentence: String,
    /// A cited version: F<n>@v<m>, F<n>@v<m>#<column>=<value> (one per key
    /// column, repeat --cited for another row), F<n>@v<m>#page=<p>, or
    /// F<n>@v<m>#panel=<name>
    #[arg(long, required = true, action = clap::ArgAction::Append)]
    pub cited: Vec<String>,
    /// The steps file (docs/user/claims.md)
    #[arg(long)]
    pub steps: Option<PathBuf>,
    /// The assertion file (docs/user/claims.md)
    #[arg(long = "assert", value_name = "FILE")]
    pub assert_file: Option<PathBuf>,
    #[arg(long, value_enum)]
    pub kind: KindArg,
    /// Free-text qualifiers ("in this dataset", "likely")
    #[arg(long)]
    pub qualifiers: Option<String>,
}

#[derive(Subcommand)]
pub enum ClaimCmd {
    /// Add an owner claim: allocate C<n>, run both checks, record the verdict
    Add(ClaimAddArgs),
    /// The full claim: revisions, verdicts, reviews, flags, spans
    Show {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
        /// Key map tuples per verdict (default view.rows_per_page)
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Claims with their current revision, verdict, flags, reviews (claims.list)
    List {
        #[arg(long)]
        ref_prefix: Option<String>,
        /// added (no review yet), reviewed (at least one review),
        /// retracted, superseded
        #[arg(long, value_parser = claim_state)]
        state: Option<State>,
        /// quantitative, qualitative, mixed
        #[arg(long, value_parser = claim_kind)]
        kind: Option<Kind>,
        /// A cited version F<n>@v<m>
        #[arg(long, value_parser = version_handle)]
        cited: Option<VersionHandle>,
        /// A flag name the claim carries
        #[arg(long)]
        flag: Option<String>,
        /// A report T<n>
        #[arg(long, value_parser = report_handle)]
        report: Option<ReportHandle>,
    },
    /// Every step's table, the highlighted rows, the assertion result,
    /// recomputed now (claims.evidence)
    Evidence {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
        /// Rows per step (default view.rows_per_page)
        #[arg(long)]
        limit: Option<usize>,
    },
    /// The claim's events in order (claims.history)
    History {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
    },
    /// The other claims citing the rows this claim's verdict cites
    /// (claims.citing_rows)
    CitingRows {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
        /// Rows (default view.rows_per_page)
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Re-run both checks on the current revision and record the verdict
    Check {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
    },
    /// Record a review: confirmed, disputed, or a question, with a note
    Review {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
        #[arg(long, value_enum)]
        outcome: OutcomeArg,
        /// A note recorded with the review
        #[arg(long)]
        note: Option<String>,
    },
    /// Record the span's current text as the claim's sentence and re-check
    UpdateText {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
    },
    /// Withdraw a claim with a reason; it stays visible
    Retract {
        #[arg(value_parser = claim_ref)]
        r#ref: ClaimRef,
        /// Why the claim is withdrawn (recorded with it)
        #[arg(long)]
        reason: String,
    },
    /// Replace a claim with a new one that points back at it
    Supersede {
        /// The claim replaced
        #[arg(value_parser = claim_ref)]
        old: ClaimRef,
        #[command(flatten)]
        add: ClaimAddArgs,
    },
}

#[derive(Subcommand)]
pub enum ReportCmd {
    /// Register a Markdown report and scan its spans
    Add { path: PathBuf },
    /// Registered reports with span and drift counts (reports.list)
    List,
    /// A report's spans in file order with their drift state (reports.spans)
    Spans {
        /// T<n> or path
        report: String,
    },
    /// Rescan every registered report and report drift per span
    Check {
        /// T<n> or path (every report by default)
        report: Option<String>,
    },
}

#[derive(Args)]
pub struct ViewArgs {
    /// The directory to write the pages into (absent, or empty apart from audit/)
    #[arg(long)]
    pub out: PathBuf,
}

#[derive(Args)]
pub struct ApplyArgs {
    /// The action file the static view produced
    pub file: PathBuf,
    /// Accept items that set an override
    #[arg(long)]
    pub yes_override: bool,
}

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct AuditArgs {
    #[command(subcommand)]
    pub sub: Option<AuditSub>,
    /// LAST, or an audit.completed event ID: skip re-hashing files confirmed
    /// at or after that audit
    #[arg(long, value_parser = since)]
    pub since: Option<Since>,
    /// Write the report under DIR/audit/ instead of the record's audit/
    #[arg(long)]
    pub out: Option<PathBuf>,
}

#[derive(Subcommand)]
pub enum AuditSub {
    /// The last completed audit's summary; a stopped audit
    /// records no event and is not shown, its report being on disk only
    Last,
}

#[derive(Subcommand, Clone, Copy)]
pub enum LockCmd {
    /// Who holds the main-chain lock
    Status,
    /// Take over a lock whose heartbeat stopped
    Break,
}

#[derive(Subcommand)]
pub enum SettingsCmd {
    /// Every setting with its value, default, and the event that set it
    Show,
    /// Set a setting; a list-valued key takes repeated values and the
    /// whole list is replaced
    Set {
        /// The setting's name (tm settings show lists them)
        key: String,
        /// The new value, or the values of a list-valued setting
        #[arg(required = true, num_args = 1..)]
        values: Vec<String>,
    },
    /// Back to the default
    Unset { key: String },
}

fn main() {
    let worker = std::thread::Builder::new()
        .name("tm".to_owned())
        .stack_size(8 * 1024 * 1024)
        .spawn(real_main);
    let code = match worker {
        Ok(handle) => handle.join().unwrap_or(1),
        Err(e) => {
            eprintln!("tm: cannot start the worker thread: {e}");
            1
        }
    };
    std::process::exit(code);
}

/// The entry point proper: parse, construct the one `OwnerCap`, dispatch,
/// render, and map the outcome to an exit code.
fn real_main() -> i32 {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => e.exit(),
    };
    let cap = OwnerCap::new_for_cli();
    let json = cli.json;
    match dispatch(&cap, cli.command) {
        Ok(Outcome { output, exit }) => {
            let line = if json {
                Some(output.json.to_string())
            } else if output.text.is_empty() {
                None
            } else {
                Some(output.text)
            };
            match line.map_or(Ok(()), |l| print_line(&l)) {
                Ok(()) => exit,
                // `tm ... | head`: the reader went away; the command itself
                // did its work, so its own exit code stands and nothing is
                // reported (a `println!` would panic here).
                Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => exit,
                Err(e) => {
                    eprintln!("tm: standard output: {e}");
                    1
                }
            }
        }
        Err(e) => {
            eprintln!("tm: {e}");
            if json && let Some(f) = e.as_format() {
                let _ = print_line(&f.to_json().to_string());
            }
            exit_code(e.catalog_code())
        }
    }
}

/// One line to standard output, as an error rather than a panic when the
/// output cannot be written.
fn print_line(text: &str) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    out.write_all(text.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}

/// Item 83's exit code for a refusal: 3 when the lock was not acquired
/// (`E2201`), 4 when an integrity failure was found (`E2102`, `E2103`;
/// `E2101`, a torn tail, is reported by the audit and refuses nothing,
/// 3.1), else 1 (the code is printed).
pub(crate) fn exit_code(code: Option<Code>) -> i32 {
    match code {
        Some(Code::E2201) => 3,
        Some(Code::E2102 | Code::E2103) => 4,
        _ => 1,
    }
}

fn dispatch(cap: &OwnerCap, command: Command) -> Run {
    match command {
        Command::Init(a) => commands::init::run(cap, &a),
        Command::Status(a) => commands::status::run(cap, &a),
        Command::File(c) => commands::file::run(cap, c),
        Command::Table(c) => commands::table::run(cap, c),
        Command::Claim(c) => commands::claim::run(cap, c),
        Command::Report(c) => commands::report::run(cap, c),
        Command::View(a) => commands::view::run(cap, &a),
        Command::Apply(a) => commands::apply::run(cap, &a),
        Command::Audit(a) => commands::audit::run(cap, &a),
        Command::Doctor => commands::doctor::run(cap),
        Command::Lock(c) => commands::lock::run(cap, c),
        Command::Settings(c) => commands::settings::run(cap, c),
        Command::ProbeChild => commands::probe_child(),
    }
}

//! The text renderer for the Core's `doctor` result (item 85): one block
//! per probed directory, then the kernel, glibc, and DuckDB facts and the
//! lock holder.

use std::fmt::Write as _;

use tm_core::ops::doctor::Report;

/// Render the report as text.
#[must_use]
pub fn render(r: &Report) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "doctor: {}",
        if r.ok() { "ok" } else { "problems found" }
    );
    for d in &r.dirs {
        let _ = writeln!(out, "{} directory {}", d.role, d.path.display());
        let _ = writeln!(
            out,
            "  filesystem {} ({}){}",
            d.fs_type.as_deref().unwrap_or("unknown"),
            if d.network { "network" } else { "local" },
            d.mount
                .as_ref()
                .map(|(s, o)| format!(", mounted from {s} with {o}"))
                .unwrap_or_default()
        );
        let _ = writeln!(out, "  writable: {}", yes(d.writable));
        let _ = writeln!(
            out,
            "  atomic exclusive create: {}",
            d.exclusive_create.map_or("not probed".to_owned(), yes)
        );
        let _ = writeln!(
            out,
            "  rename visible to a second process: {}",
            d.rename_visible.map_or("not probed".to_owned(), yes)
        );
        if d.role == "record" && d.network {
            out.push_str("  (a network filesystem is fine for the record when both probes pass)\n");
        }
        if d.role != "record" && d.network {
            out.push_str(
                "  problem: the index and the stat cache must be on a local filesystem (3.4)\n",
            );
        }
    }
    let _ = writeln!(out, "kernel: {}", r.kernel.as_deref().unwrap_or("unknown"));
    let _ = writeln!(
        out,
        "glibc: {}",
        r.glibc.as_deref().unwrap_or(if r.build == "musl" {
            "none (static musl binary)"
        } else {
            "unknown (getconf GNU_LIBC_VERSION failed)"
        })
    );
    match &r.duckdb {
        Some((v, ext, build)) => {
            let _ = writeln!(
                out,
                "DuckDB: {v} ({build} build; extensions: {})",
                if ext.is_empty() {
                    "none".to_owned()
                } else {
                    ext.join(", ")
                }
            );
        }
        None => out.push_str("DuckDB: did not open\n"),
    }
    match &r.lock_holder {
        Some(h) if h.get("unreadable").is_some() => {
            let _ = writeln!(
                out,
                "lock: unreadable ({})",
                h["unreadable"].as_str().unwrap_or_default()
            );
        }
        Some(h) => {
            let _ = writeln!(out, "lock: held ({h})");
        }
        None => out.push_str("lock: not held\n"),
    }
    if let Some(why) = &r.index_open_error {
        let _ = writeln!(
            out,
            "index: cannot be opened ({why}); this report ran on an in-memory index with default settings"
        );
    }
    if let Some(e) = r.refusal() {
        let _ = writeln!(out, "refused: {} {}", e.code, e.message);
    }
    out.trim_end().to_owned()
}

fn yes(b: bool) -> String {
    (if b { "yes" } else { "no" }).to_owned()
}

//! The scenario tests (item 82): the gate A exit criteria as executable
//! tests over the workspace `fixtures/` (item 82a). Every test here links
//! DuckDB through `tm-checker` and `tm-files`, so the suite runs on the
//! host (`cargo test -p tm-core --test scenarios`).
//!
//! Each assertion's message says what it looked for and shows a short
//! excerpt of what it found, so a failure reads from the host's output.

#![allow(
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::result_large_err,
    reason = "a test harness: panics report what was looked for, and the 11.12 error is the Core's"
)]

mod common;

mod apply_outdated_target;
mod apply_refused_untouched;
mod audit_idempotent;
mod audit_index_damage;
mod audit_tampering;
mod bytes_unavailable_reason;
mod checksum_list_unreadable;
mod claim_pages;
mod correct_claim;
mod heartbeat_lapse;
mod holds_scan;
mod human_writer;
mod index_rebuild_budget;
mod kept_object_integrity;
mod lock_settings_pair;
mod pinned_bytes_recheck;
mod rebuilt_index_equals_synced;
mod register_and_claim;
mod static_view_apply;
mod static_view_parity;
mod two_writers;

/// Every `.html` under `dir`, for the page scans.
pub fn static_view_parity_collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            static_view_parity_collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "html") {
            out.push(path);
        }
    }
}

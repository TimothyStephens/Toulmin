//! `tm view --out DIR` (section 9's `view.export`; 11.20).

use std::fmt::Write as _;

use serde_json::json;
use tm_core::ops::view_export;
use tm_owner_cap::OwnerCap;

use super::{Run, done, open};
use crate::ViewArgs;

pub fn run(cap: &OwnerCap, args: &ViewArgs) -> Run {
    let mut core = open()?;
    let w = view_export::export(&mut core, cap, &args.out)?;
    let mut text = format!(
        "wrote {} pages into {} at chain head {} ({} audit report files copied); open {}",
        w.pages.len(),
        w.dir.display(),
        w.chain_head,
        w.audit_copied.len(),
        w.dir.join("index.html").display()
    );
    for rel in &w.audit_skipped {
        let _ = write!(
            text,
            "\nnot in the export: {rel}; the record's report JSON is absent or does not hash to its name; the pages say the report is not in this export"
        );
    }
    done(
        json!({
            "dir": w.dir.to_string_lossy(),
            "chain_head": w.chain_head,
            "exported_at": w.exported_at,
            "pages": w.pages,
            "audit_copied": w.audit_copied,
            "audit_skipped": w.audit_skipped,
        }),
        text,
    )
}

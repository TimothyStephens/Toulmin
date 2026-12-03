//! `tm view --out DIR` (section 9's `view.export`; 11.20).

use serde_json::json;
use tm_core::ops::view_export;
use tm_owner_cap::OwnerCap;

use super::{Run, done, open};
use crate::ViewArgs;

pub fn run(cap: &OwnerCap, args: &ViewArgs) -> Run {
    let mut core = open()?;
    let w = view_export::export(&mut core, cap, &args.out)?;
    let text = format!(
        "wrote {} pages into {} at chain head {} ({} audit report files copied); open {}",
        w.pages.len(),
        w.dir.display(),
        w.chain_head,
        w.audit_copied.len(),
        w.dir.join("index.html").display()
    );
    done(
        json!({
            "dir": w.dir.to_string_lossy(),
            "chain_head": w.chain_head,
            "exported_at": w.exported_at,
            "pages": w.pages,
            "audit_copied": w.audit_copied,
        }),
        text,
    )
}

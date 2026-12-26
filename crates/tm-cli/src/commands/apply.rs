//! `tm apply FILE [--yes-override]` (section 9's `apply`; 11.15): print one
//! line per item, ask for confirmation, commit.

use serde_json::json;
use tm_core::api::EventId;
use tm_core::ops::apply;
use tm_owner_cap::OwnerCap;

use super::{Run, confirmed, open, owner_done};
use crate::ApplyArgs;

pub fn run(cap: &OwnerCap, args: &ApplyArgs) -> Run {
    let mut core = open()?;
    let plan = apply::plan(&mut core, &args.file)?;
    let lines = plan.lines();
    for l in &lines {
        eprintln!("{l}");
    }
    if plan.needs_override() && !args.yes_override {
        // Unreachable in gate A (no item sets an override, 11.15); kept as
        // item 83's rule: an override needs --yes-override.
        eprintln!("tm apply: an item sets an override; pass --yes-override to accept it");
        std::process::exit(2);
    }
    if lines.is_empty() {
        return owner_done(
            &core,
            json!({"applied": [], "items": lines, "chain_head": plan.chain_head, "confirmed": null}),
            "the action file holds no items; nothing applied",
        );
    }
    if !confirmed(&format!(
        "apply {} item(s) exported at {} against chain head {}?",
        lines.len(),
        apply::printable(&plan.exported_at),
        plan.chain_head
    )) {
        return owner_done(
            &core,
            json!({"applied": [], "items": lines, "chain_head": plan.chain_head, "confirmed": false}),
            "not confirmed; nothing applied",
        );
    }
    let ids = apply::commit(&mut core, cap, &plan)?;
    let text = format!(
        "applied {} item(s): {} event(s) written",
        lines.len(),
        ids.len()
    );
    owner_done(
        &core,
        json!({
            "applied": ids.iter().map(EventId::as_str).collect::<Vec<_>>(),
            "items": lines,
            "chain_head": plan.chain_head,
            "confirmed": true,
        }),
        text,
    )
}

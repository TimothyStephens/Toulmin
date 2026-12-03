//! `tm status [--refresh] [--hash]` and `tm status --flags [--name N]
//! [--subject S]` (section 9's `status` row; section 10's `flags.list`).

use std::fmt::Write as _;

use serde_json::Value;
use tm_core::ops::status;
use tm_core::read::Flag;
use tm_core::read::flags::flags_list;
use tm_owner_cap::OwnerCap;

use super::{Run, done, flags_text, harness_note, open, query};
use crate::StatusArgs;

pub fn run(cap: &OwnerCap, args: &StatusArgs) -> Run {
    let mut core = open()?;
    if args.flags {
        let flags = flags_list(&mut core, args.name.as_deref(), args.subject.as_deref())?;
        return query(Value::Array(flags.iter().map(Flag::to_json).collect()));
    }
    let st = status::status(&mut core, cap, args.refresh, args.hash)?;
    let mut text = harness_note(&core);
    if let Some(t) = &st.read_in.torn_tail {
        let _ = writeln!(text, "read in: a torn tail was truncated ({})", t.body());
    }
    if let Some(h) = &st.read_in.taken_over {
        let _ = writeln!(
            text,
            "read in: the lock was taken over from {}:{}",
            h.host, h.pid
        );
    }
    let _ = writeln!(
        text,
        "scanned {} registered inputs, hashed {}",
        st.scan.scanned, st.scan.hashed
    );
    for v in &st.scan.new_versions {
        let _ = writeln!(text, "new version {v} (changed outside a run)");
    }
    for p in &st.scan.unconfirmed {
        let _ = writeln!(text, "possibly changed (unconfirmed): {p}");
    }
    for p in &st.scan.missing {
        let _ = writeln!(text, "missing from disk: {p}");
    }
    let _ = writeln!(text, "{} spans across the registered reports", st.spans);
    if st.flags.is_empty() {
        text.push_str("no open flags\n");
    } else {
        let flags: Vec<Value> = st.flags.iter().map(Flag::to_json).collect();
        text.push_str(&flags_text(&flags));
    }
    done(st.to_json(), text.trim_end().to_owned())
}

//! `tm doctor` (section 9's `doctor` row; item 85).

use tm_core::ops::doctor;
use tm_owner_cap::OwnerCap;

use super::{Run, done, open};
use crate::doctor_report;

pub fn run(_cap: &OwnerCap) -> Run {
    let core = open()?;
    let mut probe = super::init::probe_command()?;
    let report = doctor::doctor(&core, Some(&mut probe))?;
    done(report.to_json(), doctor_report::render(&report))
}

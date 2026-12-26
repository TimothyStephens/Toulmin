//! `tm doctor` (section 9's `doctor` row; item 85): the full report is
//! printed whatever it finds; when a check the doctor row refuses fails (the
//! Core decides, `doctor::Report::refusal`), the Core's `E2003` is printed
//! on standard error too and the exit code is that refusal's, 1 (item 83);
//! a warning leaves it at 0.

use tm_core::ops::doctor;
use tm_owner_cap::OwnerCap;

use super::{Outcome, Output, Run, open_for_doctor};
use crate::doctor_report;

pub fn run(_cap: &OwnerCap) -> Run {
    let core = open_for_doctor()?;
    let mut probe = super::init::probe_command()?;
    let report = doctor::doctor(&core, Some(&mut probe))?;
    let exit = match report.refusal() {
        Some(e) => {
            eprintln!("tm: {e}");
            crate::exit_code(Some(e.code))
        }
        None => 0,
    };
    Ok(Outcome {
        output: Output {
            json: report.to_json(),
            text: doctor_report::render(&report),
        },
        exit,
    })
}

//! The object store as a check and a table read trust it (11.21 Objects;
//! 7.3 "a `claim.checked` is a recorded verdict and rests on the bytes"):
//! a kept object altered in the record is `E2103` at every whole read and
//! serves no verdict, and a claim's planned keeps are measured against
//! `keep.budget_mib` again under the lock.

use std::path::Path;

use tm_core::Code;
use tm_core::api::{ClaimRef, FileHandle, Registration, VersionHandle};
use tm_core::ops::file_attrs::KeepPlan;
use tm_core::ops::{
    self, claim_check, file_attrs, file_by_handle, file_register, settings_set, version_by_handle,
};

use crate::common::Fx;

fn checks(fx: &Fx) -> usize {
    fx.core
        .project
        .record
        .events_of_type("claim.checked")
        .unwrap()
        .count()
}

/// F1@v1's object replaced by a valid object of other bytes: `files.bytes`
/// and `tm claim check` are `E2103`, and nothing is recorded.
#[test]
fn an_altered_kept_object_serves_no_table_and_no_check() {
    let mut fx = Fx::with_claims();
    let (identity, row) = fx
        .core
        .read(|tx| {
            let file = file_by_handle(tx, FileHandle::parse("F1").unwrap())?.expect("F1");
            let row =
                version_by_handle(tx, &VersionHandle::parse("F1@v1").unwrap())?.expect("F1@v1");
            Ok((file.identity, row))
        })
        .unwrap();
    let object = fx.core.record().object_path(&row.fingerprint);
    assert!(object.is_file(), "C1's add kept F1@v1");
    let forged = std::fs::read_to_string(fx.repo.join("de.tsv"))
        .unwrap()
        .replace("1.90", "2.90");
    assert!(forged.contains("2.90"), "the forgery changes a value");
    let other = tm_fsfacts::hash::fingerprint_of(forged.as_bytes());
    fx.core
        .record()
        .keep(&mut forged.as_bytes(), &other)
        .unwrap();
    std::fs::rename(fx.core.record().object_path(&other), &object).unwrap();
    // The bytes now come from the object alone.
    std::fs::remove_file(fx.repo.join("de.tsv")).unwrap();
    let e = ops::version_bytes(fx.core.env(), &identity, &row).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E2103), "{e}");
    assert!(
        e.to_string().contains(other.as_str()),
        "the refusal names what the bytes hash to: {e}"
    );
    // The parse cache is a memo of the table and would serve it without
    // reading the object; wiped, the check reads the object.
    let cache = fx.core.project.parse_cache_dir();
    if cache.exists() {
        std::fs::remove_dir_all(&cache).unwrap();
    }
    let before = checks(&fx);
    let e =
        claim_check::recheck(&mut fx.core, &fx.cap, ClaimRef::parse("C1").unwrap()).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E2103), "{e}");
    assert_eq!(
        checks(&fx),
        before,
        "no verdict rests on the altered object"
    );
}

/// A keep planned under the budget is refused under the lock when another
/// keep took the budget in between.
#[test]
fn a_planned_keep_is_refused_under_the_lock_when_the_budget_went() {
    let mut fx = Fx::init();
    for (name, fill) in [("a.bin", b'a'), ("b.bin", b'b')] {
        std::fs::write(fx.repo.join(name), vec![fill; 700 * 1024]).unwrap();
        file_register::register(
            &mut fx.core,
            &fx.cap,
            &file_register::Args {
                path: Path::new(name),
                registration: Registration {
                    title: name.into(),
                    description: "700 KiB".into(),
                    source: None,
                },
                checksums: None,
                defer_hash: false,
            },
        )
        .unwrap();
    }
    settings_set::set(&mut fx.core, &fx.cap, "keep.budget_mib", &["1".to_owned()]).unwrap();
    let a = VersionHandle::parse("F1@v1").unwrap();
    let KeepPlan::Ready(planned) = file_attrs::plan_cited_keeps(&mut fx.core, &[a], false).unwrap()
    else {
        panic!("700 KiB is under keep.warn_mib")
    };
    assert_eq!(planned.len(), 1, "F1@v1 is planned");
    // Between the plan and the lock, another command keeps F2@v1: 700 KiB
    // of the 1 MiB budget.
    file_attrs::keep(&mut fx.core, &fx.cap, "F2@v1", false, false).unwrap();
    let mut locked = fx.core.lock(&fx.cap).unwrap();
    let e = file_attrs::keep_planned(&mut locked, planned).unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E3202), "{e}");
    locked.release().unwrap();
    let row = fx
        .core
        .read(|tx| version_by_handle(tx, &a))
        .unwrap()
        .expect("F1@v1");
    assert!(
        !fx.core.record().has_object(&row.fingerprint),
        "nothing of F1@v1 was copied"
    );
}

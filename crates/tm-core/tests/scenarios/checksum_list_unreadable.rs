//! Section 9's `file.register` row, `E3006` "checksum list unreadable"
//! (`file_register::compare_checksums`; CUJ 1's provider checksum list):
//! a `--checksums` list that is not there refuses the registration under
//! the lock, before the batch is committed, so the chain and the index
//! hold no trace of the file.

use std::path::Path;

use tm_core::Code;
use tm_core::api::Registration;
use tm_core::ops::{file_by_path, file_register};

use crate::common::Fx;

/// The refusal is `E3006` with a message saying the list cannot be read
/// and naming it; `HEAD` keeps its `seq`, `last_id` and `batch`; no file
/// row exists for the path; and the same registration without the list
/// then succeeds as `F1`, so the refusal left no half-registered state.
#[test]
fn a_checksum_list_that_cannot_be_read_is_e3006_and_registers_nothing() {
    let mut fx = Fx::init();
    let before = fx.core.record().head().unwrap();
    let absent = fx.tmp.path().join("absent.sha256");
    assert!(!absent.exists(), "the list is not there");
    let registration = Registration {
        title: "Differential expression, cold stress".into(),
        description: "Per-gene log2 fold change, adjusted p-value, and base mean".into(),
        source: Some("fixture".into()),
    };
    let e = file_register::register(
        &mut fx.core,
        &fx.cap,
        &file_register::Args {
            path: Path::new("de.tsv"),
            registration: registration.clone(),
            checksums: Some(&absent),
            defer_hash: false,
        },
    )
    .expect_err(
        "looked for a refusal from a checksum list that is not there; the registration succeeded",
    );
    assert_eq!(
        e.catalog_code(),
        Some(Code::E3006),
        "looked for E3006 from a checksum list that cannot be read; got {e}"
    );
    let message = e.to_string();
    assert!(
        message.contains("cannot be read") && message.contains("absent.sha256"),
        "looked for the message to say the list cannot be read and to name it; got {message}"
    );

    let after = fx.core.record().head().unwrap();
    assert_eq!(
        (after.seq, &after.last_id, after.batch),
        (before.seq, &before.last_id, before.batch),
        "looked for no event on the chain after the refusal; got HEAD {after:?} from {before:?}"
    );
    let row = {
        let mut tx = fx.core.tx().unwrap();
        let row = file_by_path(&mut tx, "de.tsv").unwrap();
        tx.rollback().unwrap();
        row
    };
    assert!(
        row.is_none(),
        "looked for no index row for de.tsv after the refusal; got {row:?}"
    );

    let registered = file_register::register(
        &mut fx.core,
        &fx.cap,
        &file_register::Args {
            path: Path::new("de.tsv"),
            registration,
            checksums: None,
            defer_hash: false,
        },
    )
    .unwrap_or_else(|e| panic!("looked for the registration without a list to succeed; got {e}"));
    assert_eq!(
        registered.identity.file.to_string(),
        "F1",
        "the refused registration took no handle; got {:?}",
        registered.identity
    );
    assert!(
        registered.checksum.is_none(),
        "no list was given; got {:?}",
        registered.checksum
    );
}

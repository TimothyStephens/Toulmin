//! The re-hash after a parse (`ops::still_pinned`, behind `parse_pinned`
//! and `table_spec::set`): a file on disk is located by its fingerprint
//! before it is parsed, and one rewritten in between is refused, not
//! cached or measured under the fingerprint of the bytes it replaced.

use tm_core::Code;
use tm_core::api::VersionHandle;
use tm_core::ops::{self, version_by_handle};

use crate::common::Fx;

/// de.tsv as F1@v1 passes; appended, or gone, it is `E3203` naming the
/// path and the command to run again.
#[test]
fn a_file_rewritten_after_it_was_located_is_e3203() {
    let mut fx = Fx::with_claims();
    let row = fx
        .core
        .read(|tx| {
            Ok(version_by_handle(tx, &VersionHandle::parse("F1@v1").unwrap())?.expect("F1@v1"))
        })
        .unwrap();
    let abs = fx.repo.join("de.tsv");
    ops::still_pinned(fx.core.env(), &abs, &row.fingerprint, "de.tsv").unwrap();
    let mut bytes = std::fs::read(&abs).unwrap();
    bytes.extend_from_slice(b"GX\t0.5\t0.5\n");
    std::fs::write(&abs, &bytes).unwrap();
    let e = ops::still_pinned(fx.core.env(), &abs, &row.fingerprint, "de.tsv").unwrap_err();
    assert_eq!(e.catalog_code(), Some(Code::E3203), "{e}");
    assert!(
        e.to_string()
            .contains("de.tsv changed while it was being read; run the command again"),
        "{e}"
    );
    std::fs::remove_file(&abs).unwrap();
    let e = ops::still_pinned(fx.core.env(), &abs, &row.fingerprint, "de.tsv").unwrap_err();
    assert_eq!(
        e.catalog_code(),
        Some(Code::E3203),
        "a file gone has changed too: {e}"
    );
}

//! Toulmin owner capability (design 4.1, 4.2 rule 4, item 43; D2).
//!
//! [`OwnerCap`] is the value every Core owner operation and the Record's
//! main-chain append take. It has a private field and no `Clone`, `Copy`,
//! `Debug`, or `Default`, so the only way to hold one is to construct it.
//! There are two constructors, each behind a cargo feature:
//! `OwnerCap::new_for_cli` (`construct`), which `tm-cli` enables and no
//! other crate does, and `OwnerCap::for_tests` (`test-support`), which a
//! crate enables only in its `[dev-dependencies]`, so it is in no binary.
//! `scripts/ci/check-owner-cap.sh` checks all three halves of that: no
//! crate but this one and `tm-cli` names `new_for_cli`; no manifest enables
//! `test-support` outside `[dev-dependencies]`; and every binary crate but
//! `tm-cli` (none in gate A; `tm-agent` and `tm-bridge` in gate B) builds
//! standalone without `construct`.

/// Proof that the caller is the owner's `tm` process. Every crate may name
/// this type; only `tm-cli` constructs it.
pub struct OwnerCap(());

#[cfg(feature = "construct")]
impl OwnerCap {
    /// The only constructor, available to `tm-cli` through the `construct`
    /// feature. One construction per process (item 83).
    #[must_use]
    pub fn new_for_cli() -> OwnerCap {
        OwnerCap(())
    }
}

#[cfg(feature = "test-support")]
impl OwnerCap {
    /// A capability for a crate's own tests, available through the
    /// `test-support` feature, which a crate enables only in its
    /// `[dev-dependencies]` (item 43). CI fails if any crate enables it
    /// elsewhere.
    #[must_use]
    pub fn for_tests() -> OwnerCap {
        OwnerCap(())
    }
}

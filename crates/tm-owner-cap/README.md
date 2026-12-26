# tm-owner-cap

The `OwnerCap` type of design 4.2 rule 4: a value with a private field and
no `Clone`, `Copy`, `Debug`, or `Default`, taken by reference by every
Core owner operation and by `tm-record`'s main-chain `append`. It has two
constructors, each behind a cargo feature:

- `OwnerCap::new_for_cli`, behind `construct`, which `tm-cli` enables and
  no other crate does;
- `OwnerCap::for_tests`, behind `test-support`, which a crate enables only
  in its `[dev-dependencies]` (item 43; P7 owner ruling 1), so it is in no
  binary. `tm-core` does, for its tests.

`scripts/ci/check-owner-cap.sh` runs three checks: no crate other than
this one and `tm-cli` names `new_for_cli`; no manifest enables
`test-support` outside a `[dev-dependencies]` table, and the workspace
manifest does not name it at all; and every binary crate other than
`tm-cli` builds standalone without `construct` (there is none in gate A;
`tm-agent` and `tm-bridge` arrive in gate B). `tm-record`'s own tests and
its generator hold no capability: they append through a crate-private path
behind the public `append` (items 40 and 42).

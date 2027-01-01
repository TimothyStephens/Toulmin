#!/usr/bin/env python3
"""Check that the fuzz crate pins what the root workspace pins.

crates/tm-checker/fuzz/Cargo.toml is its own workspace (cargo-fuzz expects
one), so it cannot write `workspace = true`; its versions are copied from
the root `[workspace.dependencies]`. For every dependency there that names
a version, the root must pin the same version, with the same
`default-features` and `features` where the fuzz entry states them.
Exit 1 with one line per difference.

Usage: scripts/ci/check-fuzz-pins.py [ROOT_CARGO_TOML] [FUZZ_CARGO_TOML]
"""

import sys
import tomllib
from pathlib import Path


def entry(spec):
    """A dependency table as (version, default-features, features)."""
    if isinstance(spec, str):
        return spec, None, None
    return spec.get("version"), spec.get("default-features"), spec.get("features")


def main(argv):
    here = Path(__file__).resolve().parents[2]
    root_path = Path(argv[1]) if len(argv) > 1 else here / "Cargo.toml"
    fuzz_path = Path(argv[2]) if len(argv) > 2 else here / "crates/tm-checker/fuzz/Cargo.toml"
    with open(root_path, "rb") as f:
        root = tomllib.load(f)["workspace"]["dependencies"]
    with open(fuzz_path, "rb") as f:
        fuzz = tomllib.load(f).get("dependencies", {})
    bad = []
    checked = 0
    for name, spec in fuzz.items():
        version, default_features, features = entry(spec)
        if version is None:
            continue  # a path dependency on a workspace crate
        checked += 1
        if name not in root:
            bad.append(f"{name}: pinned {version} in the fuzz crate, absent from the root workspace")
            continue
        root_version, root_default, root_features = entry(root[name])
        if version != root_version:
            bad.append(f"{name}: fuzz pins {version}, the root pins {root_version}")
        if default_features is not None and default_features != (root_default if root_default is not None else True):
            bad.append(f"{name}: fuzz default-features = {default_features}, the root's differ")
        if features is not None and sorted(features) != sorted(root_features or []):
            bad.append(f"{name}: fuzz features {features}, the root has {root_features or []}")
    if bad:
        print("FAIL: the fuzz crate's pins differ from the root workspace's:", file=sys.stderr)
        print("\n".join(bad), file=sys.stderr)
        return 1
    print(f"OK: {checked} fuzz pins equal the root workspace's")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

#!/usr/bin/env bash
# Item 8. Three checks that the OwnerCap constructor stays inside tm-cli
# (NFR Security and privacy; 4.2 rule 4):
#   1. no crate except tm-owner-cap and tm-cli mentions `new_for_cli`;
#   2. no crate's manifest enables tm-owner-cap's `test-support` feature
#      (`OwnerCap::for_tests`) outside its `[dev-dependencies]` table, in a
#      dependency entry or a `[features]` list (P7 owner ruling 1), and the
#      workspace manifest does not name the feature anywhere: a feature on
#      its `[workspace.dependencies]` entry would reach every crate's normal
#      build (P7 review m4, 2026-11-28);
#   3. every binary crate except tm-cli builds standalone, and its feature
#      graph does not enable tm-owner-cap's `construct` feature.
# In gate A the set of other binary crates is empty and check 3 passes.
set -euo pipefail
cd "$(dirname "$0")/../.."

if [ ! -d crates ]; then
  echo "FAIL: crates/ does not exist; the workspace is expected there" >&2
  exit 1
fi

status=0
# grep exits 1 for no match and 2 for an error; only the first is "no hits".
all_hits=$(grep -rn --include='*.rs' 'new_for_cli' crates) || [ $? -eq 1 ]
hits=$(printf '%s\n' "$all_hits" | grep -v '^crates/tm-owner-cap/' | grep -v '^crates/tm-cli/' | grep -v '^$' || true)
if [ -n "$hits" ]; then
  echo "FAIL: new_for_cli referenced outside tm-owner-cap and tm-cli:" >&2
  echo "$hits" >&2
  status=1
else
  echo "OK: new_for_cli only in tm-owner-cap and tm-cli"
fi

# Check 2: `test-support` only under a crate's [dev-dependencies] (or a
# target's), and nowhere in the workspace manifest. The manifests are
# arguments, so the check runs against negative manifests in CI too (see
# below). Crate manifests are parsed as TOML, so an entry split over
# several lines or a dependency renamed with `package = "tm-owner-cap"`
# is read as Cargo reads it; the workspace manifest (the one with a
# [workspace] table) must not name the feature on any line.
check_manifests() {
  python3 -I - "$@" <<'PY'
import sys, tomllib
bad = []
for path in sys.argv[1:]:
    if path.endswith("/tm-owner-cap/Cargo.toml"):
        continue  # declares the feature; enables nothing
    with open(path, "rb") as f:
        doc = tomllib.load(f)
    if "workspace" in doc:
        # Nothing in the workspace manifest may name the feature: its
        # [workspace.dependencies] entry is every crate's normal build.
        for n, raw in enumerate(open(path, encoding="utf-8"), 1):
            line = raw.split("#", 1)[0].rstrip()
            if "test-support" in line:
                bad.append(f"{path}:{n}: {line.strip()}")
        continue
    tables = [(k, doc.get(k, {})) for k in ("dependencies", "build-dependencies")]
    for target, t in doc.get("target", {}).items():
        for k in ("dependencies", "build-dependencies"):
            tables.append((f"target.{target}.{k}", t.get(k, {})))
    for where, deps in tables:
        for key, spec in deps.items():
            spec = spec if isinstance(spec, dict) else {}
            if spec.get("package", key) == "tm-owner-cap" and "test-support" in spec.get("features", []):
                bad.append(f"{path}: [{where}] {key} enables test-support")
    for feature, items in doc.get("features", {}).items():
        for item in items:
            if "test-support" in item:
                bad.append(f"{path}: [features] {feature} = {item!r}")
if bad:
    print("FAIL: tm-owner-cap/test-support enabled outside a crate's [dev-dependencies]:", file=sys.stderr)
    print("\n".join(bad), file=sys.stderr)
    sys.exit(1)
print("OK: test-support is enabled only under a crate's [dev-dependencies]:", *sys.argv[1:])
PY
}
if ! check_manifests Cargo.toml crates/*/Cargo.toml; then status=1; fi

# Check 2's own tests: manifests that enable the feature must fail, so the
# check is known to see the workspace manifest, an entry split over lines,
# and a renamed dependency.
negative=$(mktemp -d)
sed 's|^tm-owner-cap = { path = "crates/tm-owner-cap", version = "=0.1.0" }|tm-owner-cap = { path = "crates/tm-owner-cap", version = "=0.1.0", features = ["test-support"] }|' \
  Cargo.toml > "$negative/Cargo.toml"
cat > "$negative/split.toml" <<'TOML'
[package]
name = "split"

[dependencies]
tm-owner-cap = { workspace = true, features = [
    "test-support",
] }
TOML
cat > "$negative/renamed.toml" <<'TOML'
[package]
name = "renamed"

[dependencies.cap]
package = "tm-owner-cap"
workspace = true
features = ["test-support"]
TOML
if ! grep -q 'features = \["test-support"\]' "$negative/Cargo.toml"; then
  echo "FAIL: the negative manifest was not produced (the root tm-owner-cap entry changed shape?)" >&2
  status=1
fi
for m in Cargo.toml split.toml renamed.toml; do
  if check_manifests "$negative/$m" >/dev/null 2>&1; then
    echo "FAIL: check 2 accepted $m, which enables test-support" >&2
    status=1
  else
    echo "OK: check 2 refuses $m, which enables test-support"
  fi
done
rm -rf "$negative"

# Check 3. Binary crates: a crates/<name>/src/main.rs, a [[bin]] table, or
# a src/bin/ directory (Cargo's autobins; review f9-f12 addendum, f10).
bins=()
for manifest in crates/*/Cargo.toml; do
  dir=$(dirname "$manifest")
  name=$(basename "$dir")
  [ "$name" = tm-cli ] && continue
  if [ -f "$dir/src/main.rs" ] || [ -d "$dir/src/bin" ] || grep -q '^\[\[bin\]\]' "$manifest"; then
    bins+=("$name")
  fi
done
if [ ${#bins[@]} -eq 0 ]; then
  echo "OK: no binary crate other than tm-cli exists yet (gate A)"
  exit $status
fi
for name in "${bins[@]}"; do
  echo "building $name standalone"
  cargo build -p "$name" --locked
  # The tree is captured first: a failing `cargo tree` stops the script
  # under `set -e`, where a pipe into `grep -q` would read as "no match".
  tree=$(cargo tree -p "$name" -e features --locked)
  if grep -q 'tm-owner-cap feature "construct"' <<<"$tree"; then
    echo "FAIL: $name enables tm-owner-cap/construct" >&2
    status=1
  else
    echo "OK: $name does not enable tm-owner-cap/construct"
  fi
done
exit $status

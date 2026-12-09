#!/usr/bin/env bash
# Item 8. The Verification Plan's smoke list, run inside the CentOS 7,
# Rocky 8, and Rocky 9 containers once with the musl binary and once with
# the glibc fallback: tm init, tm file register, tm table spec, tm claim
# add, tm view --out, and tm audit exit 0 on the workspace fixture. The
# commands are the ones docs/user/getting-started.md shows.
#
#   scripts/ci/smoke.sh TM_BINARY [FIXTURE_DIR]
#
# Until the tm binary exists the script is a no-op that passes. It must
# stay bash 4.2 compatible (CentOS 7). The record, the config directory,
# and the cache live under one temporary directory, so nothing touches the
# host's ~/.config/toulmin or its cache.
set -euo pipefail
tm="${1:-}"
fixture="${2:-fixtures}"

if [ -z "$tm" ] || [ ! -x "$tm" ]; then
  echo "smoke: no-op, no tm binary given or built yet (P8)"
  exit 0
fi
if [ ! -d "$fixture/claims" ] || [ ! -f "$fixture/de.tsv" ]; then
  echo "smoke: no-op, fixture $fixture is not complete yet (P3)"
  exit 0
fi

case "$tm" in /*) ;; *) tm="$PWD/$tm" ;; esac
case "$fixture" in /*) ;; *) fixture="$PWD/$fixture" ;; esac
echo "smoke: $tm on $(cat /etc/redhat-release 2>/dev/null || uname -a)"
"$tm" --version
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export HOME="$work/home" XDG_CONFIG_HOME="$work/config" XDG_CACHE_HOME="$work/cache"
mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
unset AGENTBOX_SESSION CLAUDECODE AGENTBOX_AGENT || true
project="$work/project"
mkdir -p "$project/.git"
cp -r "$fixture"/. "$project"/
cd "$project"

"$tm" init --record "$work/record"
"$tm" file register de.tsv \
  --title "Differential expression, cold stress" \
  --description "Per-gene log2 fold change, adjusted p-value, and base mean" \
  --source fixture
"$tm" table spec de.tsv --key gene_id \
  --types gene_id:str,log2FoldChange:dec,padj:dec,baseMean:dec \
  --missing padj:NA
"$tm" report add report.md
"$tm" claim add --report report.md --ref C1 \
  --sentence "G05 has the fifth highest fold change among significant genes" \
  --cited F1@v1 --steps claims/1/steps.json --assert claims/1/assert.json \
  --kind quantitative
"$tm" view --out "$work/view"
"$tm" audit
"$tm" status --flags --json > "$work/flags.json"
test -f "$work/view/claims/C1.html"
echo "smoke: OK"

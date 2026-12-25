#!/usr/bin/env bash
# The musl cross toolchain of the static build (ci.yml musl-build, release.yml
# musl): one pinned cross-tools/musl-cross release (gcc 16.2, musl), verified
# by sha256, unpacked to $HOME/musl-cross, put on the job's PATH and named in
# the cargo environment of the next steps. Runs on a GitHub runner, where
# $GITHUB_PATH and $GITHUB_ENV exist; the two variables below may be
# overridden from the environment.
set -euo pipefail
MUSL_CROSS_URL=${MUSL_CROSS_URL:-https://github.com/cross-tools/musl-cross/releases/download/20261001/x86_64-unknown-linux-musl.tar.xz}
MUSL_CROSS_SHA256=${MUSL_CROSS_SHA256:-faeaf3c7c377cb4351490988d9a1c8fed7d403a5b8066e5103af5d4dd96450fe}
: "${GITHUB_PATH:?this script runs on a GitHub runner}" "${GITHUB_ENV:?this script runs on a GitHub runner}"

dest="$HOME/musl-cross"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -sSfL -o "$tmp/musl.tar.xz" "$MUSL_CROSS_URL"
echo "$MUSL_CROSS_SHA256  $tmp/musl.tar.xz" | sha256sum -c -
mkdir -p "$dest"
tar -xJf "$tmp/musl.tar.xz" -C "$dest" --strip-components=1
echo "$dest/bin" >> "$GITHUB_PATH"
{
  echo "CC_x86_64_unknown_linux_musl=x86_64-unknown-linux-musl-gcc"
  echo "CXX_x86_64_unknown_linux_musl=x86_64-unknown-linux-musl-g++"
  echo "AR_x86_64_unknown_linux_musl=x86_64-unknown-linux-musl-ar"
  echo "CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=x86_64-unknown-linux-musl-gcc"
} >> "$GITHUB_ENV"
echo "musl cross toolchain in $dest"

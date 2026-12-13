#!/usr/bin/env bash
# Builds the release binary on this machine and packages it: macOS on a Mac, Linux on Linux.
#
#   scripts/build-release.sh <version> [output dir]     (output dir defaults to dist/)
#
# The version is the build id the Co-op handshake compares (ZOMBIES_BUILD, see src/net/protocol.rs).
# The repo's .cargo/config.toml defaults to a Windows target for WSL, and your shell may set
# CARGO_BUILD_TARGET, so this always passes the host target explicitly.
set -euo pipefail

[ "$#" -ge 1 ] && [ "$#" -le 2 ] || { echo "usage: $0 <version> [output dir]" >&2; exit 2; }
version=$1
repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out=${2:-$repo/dist}

case "$(uname -s)" in
  Darwin) platform=macos ;;
  Linux) platform=linux ;;
  *) echo "unsupported OS $(uname -s); Windows has its own pipeline (see .github/workflows/release.yml)" >&2; exit 1 ;;
esac
target=$(rustc -vV | sed -n 's/^host: //p')

cd "$repo"
ZOMBIES_BUILD=$version cargo build --release --locked --bin zombies --target "$target"
"$repo/scripts/package.sh" "$platform" "$repo/target/$target/release/zombies" "$version" "$out"

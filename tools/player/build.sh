#!/usr/bin/env bash
# Rebuilds assets/players/survivor/, the body teammates are drawn with, from the same CC0 sources as the
# Zombies'. Run tools/zombie/build.sh first with the same work directory: it fetches them all and
# installs MPFB into its throwaway Blender profile.
#
#   tools/player/build.sh [work-dir]
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
work="${1:-${TMPDIR:-/tmp}/zombies-zombie}"
blender="${BLENDER:-$(command -v blender || echo /Applications/Blender.app/Contents/MacOS/Blender)}"
out="$repo/assets/players/survivor"
export BLENDER_USER_RESOURCES="$work/profile"

"$blender" -b --python "$repo/tools/zombie/build_bodies.py" -- --variant survivor \
  --ual2 "$work/ual2/Universal Animation Library 2 [Standard]/Unreal-Godot/UAL2_Standard.glb" \
  --clothes "$work/assets" --out "$out/survivor.glb"
"$blender" -b --python "$here/make_textures.py" -- --packs "$work/assets" --out "$work/player-tex"
for map in skin shirt pants; do
  (cd "$repo" && cargo run --release -q -p texpack -- --color "$work/player-tex/$map.png" --opacity "$work/player-tex/opaque.png" --out "assets/players/survivor/$map")
done

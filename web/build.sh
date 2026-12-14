#!/usr/bin/env bash
# Builds the web build (ADR 0012) into target/web/: the game as wasm, its JS glue, the page, and
# the assets beside it. Serve that folder over HTTP, for example:
#
#   web/build.sh && python3 -m http.server -d target/web 8080
#
# Needs the wasm32 target and the wasm-bindgen CLI at the version in Cargo.lock:
#
#   rustup target add wasm32-unknown-unknown
#   cargo install wasm-bindgen-cli --locked --version <the version this script asks for>
#
# PROFILE picks the cargo profile (release by default). Assets are linked, not copied, unless
# WEB_COPY_ASSETS=1, which a folder to upload somewhere needs.
set -euo pipefail

cd "$(dirname "$0")/.."
profile="${PROFILE:-release}"
target_dir="${CARGO_TARGET_DIR:-target}"
out="$target_dir/web"

wanted=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)
have=$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)
if [[ "$have" != "$wanted" ]]; then
  echo "wasm-bindgen $wanted is needed (found '${have:-none}'):" >&2
  echo "  cargo install wasm-bindgen-cli --locked --version $wanted" >&2
  exit 1
fi

# CARGO_BUILD_TARGET may name the native target (see the Mac's ~/.zshrc); --target wins over it.
cargo build --profile "$profile" --target wasm32-unknown-unknown
dir="$profile"
[[ "$profile" == "dev" ]] && dir=debug

rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name zombies \
  "$target_dir/wasm32-unknown-unknown/$dir/zombies.wasm"
if command -v wasm-opt >/dev/null && [[ "$profile" != "dev" ]]; then
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int \
    -o "$out/zombies_bg.wasm" "$out/zombies_bg.wasm"
fi
cp web/index.html "$out/"
if [[ "${WEB_COPY_ASSETS:-0}" == 1 ]]; then
  cp -R assets "$out/assets"
else
  ln -s "$PWD/assets" "$out/assets"
fi
echo "built $out ($(du -sh "$out/zombies_bg.wasm" | cut -f1) of wasm)"
if command -v brotli >/dev/null; then
  echo "  wasm over the wire with brotli: $(brotli -q 9 -c "$out/zombies_bg.wasm" | wc -c | awk '{ printf "%.1f MB", $1 / 1048576 }')"
fi

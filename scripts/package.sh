#!/usr/bin/env bash
# Packages an already-built release binary for macOS or Linux.
#
#   scripts/package.sh <macos|linux> <path to the zombies binary> <version> <output dir>
#
# macos  zombies-<version>-macos-<arch>.zip: Zombies.app, whose Contents/MacOS holds the binary and
#        assets/ (Bevy looks for assets/ beside the executable), plus the licences and README
#        in Contents/Resources. The app is not signed or notarised; see docs/distribution.md.
# linux  zombies-<version>-linux-<arch>.tar.gz: one folder with zombies, assets/, the licences and README.
#
# Each archive gets a `.sha256` file beside it. Run from anywhere; paths are taken from the arguments.
set -euo pipefail

if [ "$#" -ne 4 ]; then
  echo "usage: $0 <macos|linux> <zombies binary> <version> <output dir>" >&2
  exit 2
fi
platform=$1 binary=$2 version=$3 out=$4

case "$platform" in macos | linux) ;; *) echo "unknown platform '$platform' (macos or linux)" >&2; exit 2 ;; esac
# The version becomes part of file names and the plist, so allow only what a tag allows.
[[ "$version" =~ ^[0-9A-Za-z][0-9A-Za-z.+-]*$ ]] || { echo "bad version '$version'" >&2; exit 2; }
[ -f "$binary" ] || { echo "no binary at $binary" >&2; exit 1; }

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
for f in assets LICENSE-MIT LICENSE-APACHE README.md; do
  [ -e "$repo/$f" ] || { echo "missing $repo/$f" >&2; exit 1; }
done

arch=$(uname -m)
[ "$arch" = arm64 ] && [ "$platform" = linux ] && arch=aarch64
mkdir -p "$out"
out=$(cd "$out" && pwd)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

sha256() { if command -v shasum >/dev/null; then shasum -a 256 "$1"; else sha256sum "$1"; fi; }

if [ "$platform" = macos ]; then
  app="$stage/Zombies.app/Contents"
  mkdir -p "$app/MacOS" "$app/Resources"
  cp "$binary" "$app/MacOS/zombies"
  chmod +x "$app/MacOS/zombies"
  cp -R "$repo/assets" "$app/MacOS/assets"
  cp "$repo/LICENSE-MIT" "$repo/LICENSE-APACHE" "$repo/README.md" "$app/Resources/"
  cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Zombies</string>
  <key>CFBundleDisplayName</key><string>Zombies</string>
  <key>CFBundleIdentifier</key><string>io.github.jchevertonwynne.zombies</string>
  <key>CFBundleExecutable</key><string>zombies</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.games</string>
</dict>
</plist>
PLIST
  archive="zombies-$version-macos-$arch.zip"
  rm -f "$out/$archive"
  # ditto keeps the bundle's permissions and metadata, which plain zip can lose.
  (cd "$stage" && ditto -c -k --keepParent Zombies.app "$out/$archive")
else
  dir="zombies-$version-linux-$arch"
  mkdir -p "$stage/$dir"
  cp "$binary" "$stage/$dir/zombies"
  chmod +x "$stage/$dir/zombies"
  cp -R "$repo/assets" "$stage/$dir/assets"
  cp "$repo/LICENSE-MIT" "$repo/LICENSE-APACHE" "$repo/README.md" "$stage/$dir/"
  archive="$dir.tar.gz"
  tar -C "$stage" -czf "$out/$archive" "$dir"
fi

(cd "$out" && sha256 "$archive" > "$archive.sha256")
echo "$out/$archive"
cat "$out/$archive.sha256"

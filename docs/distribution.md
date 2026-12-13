# Distribution on macOS and Linux

Part of #412. Windows has its own pipeline (`.github/workflows/release.yml`, `zombies.ps1`).

## Build and package

On a Mac or a Linux machine with the Bevy build dependencies (on Linux: ALSA, udev, Wayland, xkbcommon and X11 development packages):

```sh
scripts/build-release.sh 0.3.0        # packages land in dist/
```

This builds `--release --locked` for the host target with `ZOMBIES_BUILD=<version>` (the build id the Co-op handshake compares), then calls `scripts/package.sh`, which can also package a binary you already built:

```sh
scripts/package.sh macos target/release/zombies 0.3.0 dist
scripts/package.sh linux target/release/zombies 0.3.0 dist
```

- macOS: `zombies-<version>-macos-<arch>.zip` holding `Zombies.app`. Bevy looks for `assets/` beside the executable, so they sit in `Contents/MacOS/assets`. Each archive has a `.sha256` file beside it.
- Linux: `zombies-<version>-linux-<arch>.tar.gz`, one folder with `zombies`, `assets/`, the licences and README. Run `./zombies` from anywhere.

Run Records and settings stay under `~/.zombies`, so replacing the app or folder keeps them.

## Release workflow

`.github/workflows/release-unix.yml` runs the same script on macOS and Linux runners, started by hand from the Actions tab. It keeps the packages as workflow artifacts and, given an existing release tag, attaches them to that release.

## Not done yet

- No signing or notarisation. An unsigned app is quarantined by Gatekeeper: right-click, Open, or `xattr -dr com.apple.quarantine Zombies.app`. Signing needs an Apple Developer ID and CI secrets.
- No icon.
- No install/update/remove script (the `zombies.ps1` equivalent) and no `release.json` for these platforms.
- The workflow is untested on GitHub's runners, and runs no smoke check (`ZOMBIES_SMOKE`); the Linux runner has no GPU.
- Linux is untested on a real machine; Co-op parity across platforms (matching build ids) is by the shared `ZOMBIES_BUILD`.

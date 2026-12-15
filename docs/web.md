# The web build: size, loading and hosting

Part of [#720](https://github.com/jchevertonwynne/zombies/issues/720); the design is [ADR 0012](adr/0012-the-web-build-is-the-same-crate-behind-cfg.md).

## What a player downloads

`web/build.sh` writes `target/web/`: the page, the JS glue, `zombies_bg.wasm` and `assets/`. The page fetches the wasm up front (with a progress bar, see `web/index.html`); every other file is fetched over HTTP when the game asks for it, so a visit downloads only what the chosen Map uses, not the whole folder.

Measured on `assets/` (455 MB on disk, about 820 files):

| Folder | Size | Notes |
| --- | --- | --- |
| `materials/` | 299 MB | 276 KTX2 textures, three per material |
| `models/` | 102 MB | glTF + `.bin` + KTX2 |
| `enemies/` | 20 MB | |
| `skies/` | 16 MB | 15 KTX2 |
| `audio/` | 5.8 MB | 216 Ogg |
| everything else | about 12 MB | props, sprites, decals, weapons, maps |

Per Map, the materials, models, props and skies its `map.ron` names add up to about (upper bound, by disk blocks): Cove 54 MB, Polder 63 MB, Village 62 MB, Quarry 60 MB, Refinery 71 MB, Dam 76 MB, Archive 79 MB, Greybox 99 MB, Sanatorium 126 MB. Enemies, weapons, audio and sprites come on top (about 30 MB).

### Compression

- **KTX2 (426 files, 425 MB) and Ogg are already compressed.** Brotli on a sample KTX2 saved 0.0%, on an Ogg 18%. Precompressing them is not worth it.
- **glTF and `.bin`**: the glTFs compress 19:1 (296 KB to 16 KB), the `.bin` buffers 2.4:1 (4.3 MB to 1.8 MB). Worth having, and every static host below does it on the fly for the usual text and binary types, so `build.sh` does not precompress.
- **The wasm** is the one big file the page waits on. `build.sh` runs `wasm-opt -Oz` when `wasm-opt` is installed (the CI workflow installs it) and prints the brotli size. Hosts compress `application/wasm` automatically.

### Asset subset: not done, and why

Every folder under `assets/` is named by some Shipped Map or by the code, so there is nothing unused to drop. A hand-picked subset would also have to agree with the file list `build.rs` bakes into the wasm (ADR 0012), or the game would ask for files that 404. The real levers, left to follow-up tickets:

1. Smaller textures for the web (a 1K or 512 variant of each material, built by the asset pipeline), which would cut the 425 MB of KTX2 by a factor of 2 to 4.
2. A per-Map manifest so a deploy can ship only some Maps (the Shipped Maps are already built into the wasm, see ADR 0012, so this needs the Map list made a build input).
3. Showing a real progress for the asset fetches in the game's own loading screen; the page only has the wasm to count.

## Building on a Mac

`ring` compiles C for wasm32, and Apple's `ar` and `ranlib` don't index wasm objects (and some Apple clangs have no wasm backend), so a plain `cargo build --target wasm32-unknown-unknown` fails at link time with undefined symbols such as `ring_core_0_17_14__limbs_mul_add_limb` (#719). `cargo check` never links, so it doesn't show this. Install Homebrew's LLVM once, `brew install llvm`; `web/build.sh` notices that it is on a Mac (or that the C compiler can't target wasm32) and sets `CC_wasm32_unknown_unknown` and `AR_wasm32_unknown_unknown` to `/opt/homebrew/opt/llvm/bin/clang` and `llvm-ar` (or `/usr/local/opt/llvm` on an Intel Mac) itself. Without LLVM it stops with that instruction. To run `cargo build --target wasm32-unknown-unknown` by hand, export those two variables yourself.

## Loading page

`web/index.html` fetches `zombies_bg.wasm` itself, counts the bytes as they stream through, and hands the stream to the wasm-bindgen `init` as a `Response`, so compilation still streams. The bar is determinate when the host sends `Content-Length` without `Content-Encoding`; otherwise (a compressing host reports the compressed length) it shows an indeterminate bar and the megabytes received. The page goes away when the last byte has arrived and Bevy takes the canvas. This is not tested in a browser yet.

## CI

`.github/workflows/web.yml`:

- **check**: on every push to `main` and every pull request (docs-only changes skipped), `cargo check --target wasm32-unknown-unknown --locked`.
- **link**: on every push to `main`, `cargo build --target wasm32-unknown-unknown --locked`, which links, so link errors like the Mac one above are caught (not on pull requests, to keep them fast). A manual run links too, through **build**.
- **build** (manual, from the Actions tab): installs the wasm-bindgen CLI at the `Cargo.lock` version, runs `web/build.sh` with `WEB_COPY_ASSETS=1`, and keeps `target/web` as the `web` workflow artifact. Tick **deploy** to also publish it.
- **build id**: the manual build takes a release **tag** (for example `v0.3.0`, or the tag it is run from) and builds that tag's source with `ZOMBIES_BUILD` set to it, as `release.yml` does for the Windows game, so a browser and the release share a Run (`Hello` refuses another `BUILD`, ADR 0014). With no tag it builds `dev`, which shares a Run only with another `dev`. The workflow checks the wasm carries the id.
- **deploy**: only when the **deploy** box is ticked; publishes to GitHub Pages.

The Windows release (`release.yml`) is untouched.

## Hosting decision: GitHub Pages

Chosen over Cloudflare Pages because it needs no account, token or secret, lives next to the code, and the site (about 460 MB, no file over 25 MB) fits its 1 GB site limit. Pages serves `.wasm` as `application/wasm` and compresses text, JS and wasm on the fly. What it cannot do is set response headers, so cross-origin isolation (`SharedArrayBuffer`, wasm threads) is unavailable; the game does not use threads on the web today.

Its limits to watch: a 1 GB published site (assets at 455 MB leave room for one doubling at most) and a soft 100 GB per month bandwidth. A player fetching one Map uses 55 to 160 MB, so roughly 600 to 1,800 plays a month. If that is outgrown, Cloudflare Pages (free egress; 20,000 files and 25 MiB per file) or R2 behind a custom domain is the move, and shrinking the textures (above) comes first.

### What the repo owner must do (nothing has been deployed)

1. Settings > Pages > Build and deployment > Source: **GitHub Actions**.
2. Settings > Environments > `github-pages`: leave the default branch rule, or add a reviewer if deploys should be approved.
3. Actions > Web > Run workflow, tick **deploy**. The URL is `https://jchevertonwynne.github.io/zombies/`; the page and assets use relative paths, so the sub-path works.
4. Open it in Chrome, Firefox and Safari: the first browser run of this build has not happened yet.

## Co-op from a browser: what is left (#742)

Done in code: the Pages build takes the release's `ZOMBIES_BUILD` (above); `farewell` sends its `DELETE` through `fetch` with `keepalive` so a closing page doesn't cancel it (`net::lobby::keepalive_delete`); a joined Room's Custom Map is checked a slice of a frame at a time (ADR 0014, #743).

### Needs the repo owner (server and measurements)

- [ ] **Lobby CORS** (play.jchevertonwynne.uk): answer `Access-Control-Allow-Origin` for the page's origin (`https://jchevertonwynne.github.io`), allow the `Authorization` and `Content-Type` headers and the `GET, POST, PUT, DELETE, OPTIONS` methods on the preflight, and answer `OPTIONS` on every route. Without it every list, register, beat and close from a browser fails.
- [ ] **Relay cadence** (ADR 0003): with 4 Players, measure ping, snapshot loss (32 Hz) and input lateness (64 Hz) for browser to native, native to browser and browser to browser, against a native pair forced onto a relay. If a relay can't keep the cadence, a native Host is recommended, not a different wire format.
- [ ] **Run it once** in Chrome, Firefox and Safari from the deployed page against a native game, both ways round (browser hosts, browser joins), including joining a Room on a Custom Map the browser lacks (the transfer and the sliced check).
- [ ] Deploy from the release tag (Actions > Web > Run workflow, tag `vX.Y.Z`, tick **deploy**).

### A real two-endpoint test in a browser (plan)

The native test is `transport::tests::real_endpoints_find_each_other_and_talk`: two endpoints in one process find each other by key and exchange messages. The browser version:

1. Add `wasm-bindgen-test` as a wasm-only dev-dependency and a `#[wasm_bindgen_test]` copy of that test that binds one endpoint in the browser and dials a **native** endpoint, because two browser endpoints can only meet through the public relays and pkarr, which a CI run shouldn't depend on without a server of its own.
2. The native side is a small `cargo test --ignored` helper (or an example) that binds an endpoint on a relay, prints its `EndpointId` and echoes what it is sent; the CI job starts it, then runs `wasm-pack test --headless --chrome` (or `wasm-bindgen-test-runner` with `CHROMEDRIVER`) with the id in an environment variable baked in at build time (`option_env!`).
3. The browser test asserts: it resolves the native endpoint by key (pkarr over `fetch`), connects, sends a `Hello` and reads the Host's answer, and `Quality::direct` is false.
4. A second test runs two browser endpoints in two pages once the relay's cadence has been measured; until then it is the manual check above.

This needs a browser and network in CI, so it is a separate, manually dispatched job; it is not part of `web.yml`'s check yet.

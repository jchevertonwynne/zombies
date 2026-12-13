# The web build is the same crate, with each subsystem a browser lacks behind `cfg`

The game also builds for the browser (`wasm32-unknown-unknown`), from the same crate and the same `main`, with no Cargo feature to turn on: `cargo check --target wasm32-unknown-unknown` is the whole switch. What a browser can't do is chosen by `cfg(target_arch = "wasm32")` at the few places that touch it, each swapping in a web version with the same interface, so the rest of the game, and every native build and test, is unchanged. `web/build.sh` runs `wasm-bindgen` and puts the wasm, `web/index.html` and the assets in `target/web/`. Decided in [Web build](https://github.com/jchevertonwynne/zombies/issues/529).

## What differs in the web build

- **Co-op is off, for now.** `net::transport` (iroh on tokio's threads) is native-only; on the web `net/transport_web.rs` stands in, and every end it opens fails at once with why. The lobby's `Http` answers every ask with the same reason. `iroh`, `reqwest`, `rustls` and `tokio` are native-only dependencies. This is a gap against the Co-op parity invariant, tracked in #716, not a decision that the browser is solo.
- **The Shipped Maps are built in.** A browser can't list or read `assets/maps/`, so the web build carries their `map.ron`s (`storage::map_file::load::SHIPPED`) and loads them to the same Map and hash as the folders do; a test keeps the list equal to the folder. A Shipped Map naming its own assets is refused there, as none do.
- **The rest of `assets/` is fetched over HTTP**, from `assets/` beside the page. Where the game asks whether an asset is there, or lists a folder of them (the audio slots), `storage::assets` answers from the list of files `build.rs` saw when the web build was made. A native build's `build.rs` lists nothing.
- **Saves go to `localStorage`.** A browser has no `HOME`, so `save_dir()` is a key prefix (`zombies`) and `save::load`/`store` read and write `localStorage` through `storage::kv`. Its rules (a missing key means defaults, a corrupt value is kept as `.bak`) are tested natively against an in-memory backend. Settings and Run Records persist (#717); no browser has run it yet (#719). Custom Maps and the Map Editor need a filesystem too (#718).
- **Clocks and threads.** `std`'s `SystemTime::now` and `Instant::now` and `std::thread::spawn` panic on wasm32-unknown-unknown, so code reached in a solo Run uses `web_time` or Bevy's own; the sites left are reached only through Co-op or the Map Editor, and are listed in their tickets.

## Why the same crate, behind `cfg`

A separate web crate, or a `web` Cargo feature, was the alternative. A feature would let a native build switch the web paths on, which is never wanted, and need remembering on every wasm build; the target already says which it is. A separate crate would split [ADR 0006](0006-modules-grouped-by-area-in-one-crate.md)'s one crate for no gain, as the web build is the whole game. Keeping each `cfg` at a module seam (`transport` is two files behind one path, `storage::assets` hides the folder) keeps them few and greppable.

The cost: the web paths are only compiled, not run, by `cargo test`, which runs natively. The one built-in table that could drift (the Shipped Maps) is checked by a native test; the rest wants a wasm check in CI (#720) and the browser spike (#719).

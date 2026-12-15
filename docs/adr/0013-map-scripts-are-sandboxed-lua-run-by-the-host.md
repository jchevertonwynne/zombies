# Map Scripts are sandboxed Lua, carried as Map assets and run only by the Host

A Map File may carry **Map Scripts**: Lua source that gives a Custom Map mechanics we didn't write. This supersedes the part of [ADR 0011](0011-maps-are-data-files.md) that said a Map carries "never code" and has "no scripting"; the rest of 0011 stands, and the built-in mechanics stay code we wrote, turned on by the Map File. Decided in [Lua scripting for Map mechanics](https://github.com/jchevertonwynne/zombies/issues/577).

## Where a Script lives, and the Map hash

A Script is a Custom asset of a new kind, `AssetKind::Script`, stored as `assets/<hash>.lua` and named in `map.ron`'s `assets` list like a model or a sound. The Scripts run in the order `assets` lists them, all in one VM, so a later Script sees what an earlier one left in its globals. Because a Script is an asset:

- **The Map hash covers it.** `MapHash::of` already hashes `map.ron` and every asset's hash, so changing one byte of a Script is another Map, with its own Records, and both machines in Co-op provably hold the same Scripts.
- **Co-op sends it with the Map**, by the asset transfer ADR 0011 describes, and caches it by hash. Nothing new is on the wire for this.
- **The caps hold**: a Script is at most 256 KiB, counts towards the Map's 64 MB, must be UTF-8, and must compile. Validation (on import, on save and on every load, on every machine) compiles a Script but never runs it; piccolo's parser has a recursion limit, so a hostile file can't overflow the stack while being checked.

No `format` bump: an older `map.ron` reads as it did, and a build that doesn't know `Script` can't meet a Map that has one in Co-op, as `Hello` refuses a different build.

## The VM: piccolo

We use [`piccolo`](https://github.com/kyren/piccolo) 0.3, a Lua VM in pure Rust. The alternatives:

- **`mlua`** binds the C Lua (or Luau) VM. It is mature and fast, but it needs a C toolchain and does not build for `wasm32-unknown-unknown`, which would break the web build ([ADR 0012](0012-the-web-build-is-the-same-crate-behind-cfg.md)) or need Scripts gated off there. Sandboxing C Lua is also a matter of removing globals from a VM built to have them.
- **WebAssembly** (`wasmtime`/`wasmi`) sandboxes best and takes any language, but a Map's author would need a compiler toolchain to make a Map, the Map Editor couldn't take a text file, and on the web build it means a wasm VM inside wasm. A Map maker writes a few lines of event handling; a text script language fits.
- **`piccolo`** builds everywhere the game does with no `cfg`, and is built to sandbox: it is stackless, so every run of Lua returns to us after a bounded amount of **fuel** (about one per instruction), its GC counts every allocation so we can cap memory, and it has no `io`, `os`, `require`, `load` or `debug` unless we add them. For the browser, the only cost is turning on the browser backends of the two older `getrandom`s it pulls in, through `ahash` and `rand` 0.8, as wasm-only dependencies; Scripts never read them. It is young and its API changes between minor versions, so it is pinned to `0.3` and wrapped in one module (`maps::script::vm`), and only that module names it.

## The sandbox

A Script's globals are Lua's `string`, `table`, `math` and `coroutine` libraries, the base functions, and a `game` table. Taken away: `collectgarbage`, and `math.random`/`math.randomseed` (seeded from the machine's entropy). piccolo has no `io` in the core set, which we don't load, and no `os`, `require`, `load`, `dofile` or `print` at all. So a Script cannot read or write a file, open a connection, read a clock, see another Player's saves, or load other code; a test keeps each of those names `nil`.

- **CPU**: each run of Lua (the Scripts' top level when the Run starts, or one event) may burn 1,000,000 fuel. It is stepped in slices and stopped when it goes over.
- **Memory**: the VM may hold 32 MiB, checked after every slice.
- **Effects**: a run may ask for at most 64 effects, each checked (a Points award is a whole number from 1 to 10,000).
- **Failure**: a Script that errors or goes over a cap is **broken**: the event's effects are thrown away (all or nothing), the Host logs why, every Player is told, and the Scripts are off for the rest of the Run. The Map Editor's Assets panel lists each Script with its run order and its compile error, and a trial Run shows a runtime failure as Players see it. The Run goes on as if the Map had none.

The gap this left (one Lua instruction can allocate a lot, since concatenating a string with itself doubles it) is closed inside the VM (#734): `piccolo` is vendored in `vendor/piccolo` with one patch, so string concatenation checks the VM's memory against the cap *before* it allocates, and a Script that would pass it fails with `OutOfMemory`. Concatenation is the only bulk allocator in the library we load (there is no `string.rep` or `string.format`), and everything else allocates a little per instruction, which the check between slices still bounds.

## The API: events in, effects out

A Script listens with `game.on(event, handler)` and acts by calling `game.*` functions, which record **effects**; it touches nothing in the game directly. The Host turns each effect into what the same thing done any other way would be (an award is a `BonusPoints` message per Player, so Last Stand and Double Points apply as they do to every bonus). `game.on` refuses an event name that doesn't exist, so a typo fails when the Run starts, not silently.

The events are `round_started(round)`, `door_bought(price)`, `power_on()`, `zombie_killed(headshot)`, `zone_entered(name)` (a Player's Zone changed to the Zone called `name`; the Zone a Player starts in doesn't count) and `buyable_used(price)` (any Buyable used, `price` 0 when it has none; a Door bought fires this and `door_bought`). The effects are `game.award_points(amount)` (every Player is paid), `game.open_all_doors()`, `game.switch_power_on()` and `game.spawn_zombies(count)` (1 to 8 Walkers through a Barrier in an Active Zone, outside the Horde and the Alive Cap), `game.show_text(text)` (every Player reads a line of 1 to 120 characters across the top of the screen for 5 seconds), `game.play_sound(name)` (every Player hears one of the game's own cues: `round_start`, `round_end`, `boon_offer`, `pact_offer`, `offer_pick`, `game_over`) and `game.random(n)`, which isn't an effect but a draw from the Script's own generator. Each effect is the Host doing what the Cheat of that name does, so it reaches clients through what the Host already tells them: a Door that opens is `WorldEvent::Door`, the Power coming on is `PowerOn`, Zombies are in the snapshot and Points are told as before. Text and sounds have no carriage in the snapshot, so they ride two new Host events, `WorldEvent::ScriptText` and `ScriptSound` (a place in `Cue::ALL`), told as they happen, which bumped the ALPN and `Hello` version; the Host shows and plays them itself, a client on hearing them. What remains of #577 (Buyable price and on/off, moving Props, a Map's own sound assets) has no carriage to clients yet, so none of it lands until it does (#733 stays open for them).

## Co-op: only the Host runs Scripts

Scripts run on the Host only, never on a client. The VM is made on entering `Playing` and fed in systems in `HostSimulation`, which a client never runs, so a client never runs a stranger's code, only compiles it while validating the Map. A Script's effects are the Host's own actions and reach clients through the snapshot and Host events like any other: an award is Points, which the Host already tells each Player (their own in `Own`, a teammate's by event). The one thing added to the wire is that the Scripts stopped (#735): `WorldEvent::ScriptsStopped(reason)`, told once and to a Player who comes back, so every Player reads "This Map's Scripts stopped: ..." and the Host's log is no longer the only sign. That bumped the ALPN and `Hello` version. An effect with no wire carriage yet (HUD text, a sound only a client should hear) is not added until it has one, so a Script never does something solo that a client can't see.

We chose Host-only over running Scripts deterministically on every machine because the game is already Host-authoritative (ADR 0003): lockstep would need every event to arrive in the same order on every machine and every Script to be bit-for-bit deterministic, and would run a stranger's code on every Player's machine. The cost is that a Script's state lives only on the Host, so a Rejoiner gets the Script's effects (the Points), not its state, which it never needs; if the Host leaves, the Run ends anyway.

## Determinism and tests

A Script sees nothing that differs between runs: no clock, no `math.random`, no file. Its effects are a function of the events it is given, in order, so headless tests drive a `ScriptHost` with events and compare effects, and a Bevy test plays a scripted Fork of the Greybox through `MapScriptPlugin`, solo and over the Co-op test network. The one exception is `pairs` over a table's hash part, whose order piccolo seeds per process; it doesn't matter on the Host alone, but a Script that wants the same order every time iterates arrays with `ipairs` or a numeric `for`. `game.random()` (a fraction below 1) and `game.random(n)` (a whole number from 1 to `n`) draw from a generator seeded when the Run starts; only the Host runs Scripts, so no other machine needs the same numbers, and a test gives a seed to get the same effects every time.

## Records, Scrip and Developer mode

Scripts only ever run on Custom Maps in practice, and Runs on Custom Maps earn no Scrip, Commendations or Heat (ADR 0011), so a Script can't buy progress. A Script's Points are Points the Run earned, not a Cheat, so they don't taint the Run ([ADR 0010](0010-developer-mode-is-a-layer-with-a-run-taint.md)); a Map's Records are kept per hash, so a Map whose Script hands out Points has Records of its own.

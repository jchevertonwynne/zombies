# Co-op in the browser is the same iroh link, carried by relays

The web build plays Co-op with the same `net::transport`, the same wire format and the same ALPN as the downloaded game, so a browser Player and a native Player can share a Run either way round: a browser can host and join, and so can a native game, with any mix of the two in one Room. Nothing about the Run knows which kind of machine a Player is on. This closes the gap [ADR 0012](0012-the-web-build-is-the-same-crate-behind-cfg.md) left open ("Co-op is off, for now"). Decided in [Web build: Co-op in the browser](https://github.com/jchevertonwynne/zombies/issues/716).

## How a browser reaches other games

iroh supports `wasm32-unknown-unknown` itself (its `wasm_browser` cfg, iroh 1.4). In a browser it has no UDP socket, so:

- **Every path is a relay path.** The endpoint opens one WebSocket to its home relay (iroh's public n0 relays, as natively) and all QUIC packets, datagrams included, go through it. There is no hole punching and no direct path, so `Quality::direct` is always false for a browser's peers, and a native game meeting a browser also talks to it through the relay. QUIC still runs end to end inside the relay (noq, iroh's QUIC, compiled without a socket runtime), so the relay sees only encrypted packets, as natively.
- **Finding a game by its key** uses iroh's `N0` preset as natively. A browser has no DNS resolver, so it publishes and resolves endpoint records with pkarr over HTTPS (`fetch`); a native game publishes to the same pkarr relay and resolves through n0's DNS server, which answers from it. So each finds the other's home relay from its `EndpointId`, the address the lobby lists.
- **TLS** is iroh's `tls-ring` provider, with `default-features = false` (no portmapper, no metrics, no Apple datapath). `ring` compiles for wasm32 with a clang that has the WebAssembly backend (Apple's clang and Ubuntu's both do); the CI wasm check already builds it. The relay's WebSocket uses the browser's own TLS.

### Cost

A relay adds its round trip to every packet, and a relay is shared, so a browser Player's ping is a relayed ping: what a native Player gets today when hole punching fails, and no worse. Snapshots (32 Hz, at most 1000 B) and inputs (64 Hz) already fit what a relayed native connection carries, and the datagram cap is unchanged. Whether a relay keeps ADR 0003's cadence with four browsers on it is measured from a real browser (#742); if it doesn't, the answer is a Host on native, not a different wire format.

## The same build on both sides

`Hello` carries the protocol version and `BUILD`, and the Host refuses any mismatch. That stays as it is: a browser and a native game share a Run only if they are the same build, so the web build that is deployed must be built with the same `ZOMBIES_BUILD` as the release it goes out with: the Pages workflow building from the release tag (#742). A web build without it is `dev`, which matches only `dev`, exactly as natively. The ALPN (`zombies/19`) and `PROTOCOL` are one constant each, shared by both targets, so they can't drift apart.

## The runtime: tokio threads natively, the event loop in a browser

`net::transport::spawn` runs the network's work off the frame: on the two-thread tokio `runtime` natively, and with `wasm_bindgen_futures::spawn_local` in a browser. Inside it, tasks, `sleep` and `timeout` come from `n0_future`, which is tokio natively and the browser's event loop on wasm (it is what iroh uses itself). The game still talks to it through the same channels and polls them each frame, so `Link` and everything above it is unchanged. `tokio` on wasm is only its `sync` channels and `select!`.

## The lobby over `fetch`

`lobby::Http` is one type on both targets: reqwest natively, and reqwest's wasm client in a browser, which is the browser's `fetch`. Its futures aren't `Send` there (a `fetch` belongs to the one thread), so `lobby::Reply` is `Send` natively and not in the web build; `LobbyClient` spawns it with `transport::spawn` either way. The lobby (play.jchevertonwynne.uk) must answer CORS for the game's origin: a server change, not the game's (#742). `ZOMBIES_LOBBY` is read natively only; a browser has no environment. `farewell` can't block a closing page, so in a browser it sends the close and lets go; if the page is gone first, the lobby drops the Room when its beats stop, as it does for a game that crashes.

## Custom Maps

- **The check when a Custom Map arrives** (`Room::check`, `library::here`) ran on a `std::thread`, which panics in a browser. Natively it still does. In a browser it is done a slice of each frame (#743): the check (`validate::inspect`, the path-node graph, `custom::check`) is written with `maps::pause::Pause` points in it, and a `Stepper` runs it for at most `CHECK_SLICE` (8 ms) of each `Joining::poll`, so a big Map's second is spread over many frames and none is held up. Natively and in `validate` the same code runs straight through (`Pause::never`). A Web Worker was not used: a worker is a second wasm instance with no `localStorage` (where the Map's files are, `storage::vfs`) and none of the process's statics (the checked Maps, the registered assets), so the Map and its result would have to be copied in and out, and the module loaded again. The cost of slicing is that a frame's slice runs over by the longest stretch between two points (one floor's grid, a few dozen nodes linked), and that the check takes more wall time than it would on a thread.
- **The transfer cache** (`net::transfer`: `incoming/`, `cache/`, the Host reading the assets it serves) goes through `storage::vfs` like the rest of the Custom Map files, so in a browser a received Map lands in `localStorage` and is listed and played as natively. The Host reads an asset it serves through `vfs::open`, a piece at a time natively as before. The one split is an asset on its way in: natively it is written to its `.part` file a piece at a time and renamed once it hashes right, so a big one is never held whole; a `localStorage` value can't be appended to, so in a browser it is held in memory and written once, whole. A browser's Maps are bounded by its ~3.5 MB of `localStorage` (ADR 0012), so that is small. A Map too big for the quota fails to be kept, and the Player is told the Map can't be had, as for any bad transfer.

## Considered

- **A WebRTC transport beside iroh for browsers.** It would give browsers direct paths, but needs a signalling server, and a second transport under `Link` that native games would also have to speak for parity. iroh's relays already join browser and native with no new server.
- **Browsers join, only natives host.** Simpler to reason about, but it is exactly the kind of one-sided gap the parity invariant rules out, and iroh doesn't need it: hosting is accepting on the same relayed endpoint.
- **A separate ALPN for browsers.** Nothing on the wire differs, so it would only split Rooms.

//! A Custom Map sent from a Host to a Player over real sockets.
//!
//! The Room's tests carry the transfer on `Memory`, a hub that never leaves the process. These run
//! the Host and the Player each on an `iroh` endpoint of their own (`Transport::host_local`,
//! `join_local`: QUIC over 127.0.0.1, no relay and no lookup, so no network is needed), through the
//! same `Hosting` and `Joining` the game runs, so the length-prefixed stream, the 32 KiB pieces and
//! the disconnects are the real ones. What stays untested is the real internet: relays, hole
//! punching and two machines' disks (see #665).
//!
//! The endpoints run on their own threads and so take a moment to carry anything; each wait is a
//! bounded number of rounds of polling both ends, never a clock, and ends the moment what is
//! waited for has happened.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::link::{Event, Link, Quality};
use super::protocol::{PIECE, Peer, Refusal, ToPlayer, Unlocks, Wanted, decode, encode, map_hash};
use super::room::{Hosting, Joined, Joining, Room};
use super::transport::Transport;
use crate::maps::custom_assets::fixtures::with_custom_assets;
use crate::maps::library::tests::pick;
use crate::maps::map::MapId;
use crate::run::mode::Mode;
use crate::storage::map_file::model::{AssetKind, AssetRef, MapFile};
use crate::storage::map_file::{MapHash, load};
use crate::storage::save::tests::TempDir;

/// Rounds a wait may take before the test says what it was waiting for. A round is a millisecond's
/// sleep, so this is generous (a minute) but is only ever spent by a test that is going to fail.
const ROUNDS: usize = 60_000;

/// A Host link that can alter what it sends: flips the last byte of every asset piece, or of the
/// Map File's.
struct Tamper {
    inner: Transport,
    assets: bool,
    ron: bool,
}

impl Link for Tamper {
    fn send(&mut self, to: Peer, mut bytes: Vec<u8>) {
        if let Ok(ToPlayer::Piece(mut piece)) = decode::<ToPlayer>(&bytes) {
            let hit = match piece.file {
                Wanted::Asset(_) => self.assets,
                Wanted::Ron => self.ron,
            };
            if hit && let Some(last) = piece.bytes.last_mut() {
                *last ^= 0xff;
                bytes = encode(&ToPlayer::Piece(piece));
            }
        }
        self.inner.send(to, bytes)
    }
    fn datagram(&mut self, to: Peer, bytes: Vec<u8>) {
        self.inner.datagram(to, bytes)
    }
    fn poll(&mut self) -> Option<Event> {
        self.inner.poll()
    }
    fn address(&self) -> Option<String> {
        self.inner.address()
    }
    fn quality(&self, peer: Peer) -> Option<Quality> {
        self.inner.quality(peer)
    }
    fn close(&mut self, peer: Peer) {
        self.inner.close(peer)
    }
}

/// Polls both ends until `done`, panicking with `what` after `ROUNDS`.
fn run_until<L: Link>(
    host: &mut Hosting<L>,
    joiner: &mut Joining<Transport>,
    what: &str,
    mut done: impl FnMut(&mut Hosting<L>, &mut Joining<Transport>) -> bool,
) {
    for _ in 0..ROUNDS {
        if let Some(why) = host.poll() {
            panic!("the Host's link failed while waiting for {what}: {why}");
        }
        joiner.poll();
        if done(host, joiner) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("gave up waiting for {what}: the joiner is {:?}", joiner.state);
}

/// Polls the Host alone until its endpoint says where it is.
fn address_of<L: Link>(host: &mut Hosting<L>) -> String {
    for _ in 0..ROUNDS {
        if let Some(why) = host.poll() {
            panic!("the Host's link failed: {why}");
        }
        if let Some(address) = host.address() {
            return address;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the Host never bound its endpoint");
}

fn hosting_with<L: Link>(link: L, map: MapId, save: &Path) -> Hosting<L> {
    let mut host = Hosting::new(link, Room::new("Hostess", Unlocks::default(), Mode::Classic)).with_maps(Some(save.to_path_buf()));
    host.room.set_map(map);
    host
}

fn joining(address: &str, save: &Path) -> Joining<Transport> {
    Joining::new(Transport::join_local(address), "Ada", "", Unlocks::default()).with_maps(Some(save.to_path_buf()))
}

/// A Map of the Greybox carrying a model, a texture and a sound, plus a Map Script and a sound of
/// several pieces and a ragged end, kept among the Host's Maps under `save` and picked.
fn big_custom_map(save: &Path, name: &str) -> (MapFile, MapId, Vec<(AssetRef, Vec<u8>)>) {
    let (mut file, _) = with_custom_assets(save, "Hostess", name);
    let dir = load::player_map_dir(save, file.id);
    let script = b"game.on('round_start', function() end)\n".to_vec();
    let mut big = b"OggS\0\x02".to_vec();
    big.extend((0..PIECE * 6 + 777).map(|n| (n * 7 % 253) as u8));
    for (kind, ext, bytes) in [(AssetKind::Script, "lua", script), (AssetKind::Sound, "ogg", big)] {
        file.assets.push(load::store_asset(&dir, kind, ext, &bytes).unwrap());
    }
    let map = pick(save, &file);
    let files = file
        .assets
        .iter()
        .map(|asset| (asset.clone(), fs::read(dir.join("assets").join(asset.file_name())).unwrap()))
        .collect();
    (file, map, files)
}

fn cache_of(save: &Path, hash: [u8; 32]) -> PathBuf {
    load::cache_map_dir(save, MapHash::from_bytes(hash))
}

fn incoming_of(save: &Path, hash: [u8; 32]) -> PathBuf {
    save.join("incoming").join(MapHash::from_bytes(hash).to_string())
}

#[test]
fn a_custom_map_with_every_kind_of_asset_travels_between_two_real_endpoints() {
    let (hosts, theirs) = (TempDir::new("loop-host"), TempDir::new("loop-joiner"));
    let (_, map, files) = big_custom_map(&hosts.0, "Over the wire");
    let hash = map_hash(map).unwrap();
    assert!(files.iter().any(|(_, bytes)| bytes.len() > PIECE * 6), "one asset takes several pieces");
    let mut host = hosting_with(Transport::host_local(), map, &hosts.0);
    let address = address_of(&mut host);
    let mut ada = joining(&address, &theirs.0);

    // As on another machine, this one has never checked the Map.
    crate::maps::map::custom::forget_checked(MapHash::from_bytes(hash));
    run_until(&mut host, &mut ada, "the Player to hold and check the Map", |_, ada| {
        assert!(!matches!(ada.state, Joined::Refused(_) | Joined::Lost(_)), "{:?}", ada.state);
        ada.map().is_some()
    });

    // Every file arrived byte for byte, into the cache named by the Map's hash, and nothing is left half done.
    assert_eq!(map_hash(ada.map().unwrap()), Some(hash));
    for (asset, bytes) in &files {
        let kept = fs::read(cache_of(&theirs.0, hash).join("assets").join(asset.file_name())).unwrap_or_else(|_| panic!("{} was cached", asset.file_name()));
        assert!(&kept == bytes, "{} differs", asset.file_name());
    }
    assert!(!incoming_of(&theirs.0, hash).exists());
    let custom = ada.map().unwrap().layout().custom;
    assert_eq!(custom.props.len(), 3);
    assert_eq!(ada.map().unwrap().layout().scripts.len(), 1, "the Script came with the Map");

    // The Room saw them through, and may start once they are Ready.
    ada.ready(true);
    run_until(&mut host, &mut ada, "the Room to start", |host, _| host.room.can_start());
    assert!(matches!(ada.state, Joined::In { .. }), "{:?}", ada.state);
}

#[test]
fn an_asset_changed_in_flight_is_refused_and_nothing_is_cached() {
    let (hosts, theirs) = (TempDir::new("loop-tamper-host"), TempDir::new("loop-tamper-joiner"));
    let (_, map, _) = big_custom_map(&hosts.0, "Tampered asset");
    let hash = map_hash(map).unwrap();
    let link = Tamper { inner: Transport::host_local(), assets: true, ron: false };
    let mut host = hosting_with(link, map, &hosts.0);
    let address = address_of(&mut host);
    let mut ada = joining(&address, &theirs.0);
    run_until(&mut host, &mut ada, "the Player to turn the Map away", |_, ada| {
        assert!(ada.map().is_none(), "a Map with a changed asset was taken");
        matches!(ada.state, Joined::Refused(_))
    });
    assert!(matches!(ada.state, Joined::Refused(Refusal::BadMap(_))), "{:?}", ada.state);
    assert!(!cache_of(&theirs.0, hash).exists(), "nothing was kept");
    assert!(!incoming_of(&theirs.0, hash).exists(), "nothing was left half done");
}

#[test]
fn a_map_file_changed_in_flight_is_refused_and_nothing_is_cached() {
    let (hosts, theirs) = (TempDir::new("loop-ron-host"), TempDir::new("loop-ron-joiner"));
    let (_, map, _) = big_custom_map(&hosts.0, "Tampered ron");
    let hash = map_hash(map).unwrap();
    let link = Tamper { inner: Transport::host_local(), assets: false, ron: true };
    let mut host = hosting_with(link, map, &hosts.0);
    let address = address_of(&mut host);
    let mut ada = joining(&address, &theirs.0);
    run_until(&mut host, &mut ada, "the Player to turn the Map away", |_, ada| matches!(ada.state, Joined::Refused(_)));
    assert!(matches!(ada.state, Joined::Refused(Refusal::BadMap(_))), "{:?}", ada.state);
    assert!(ada.map().is_none());
    assert!(!cache_of(&theirs.0, hash).exists());
    assert!(!incoming_of(&theirs.0, hash).exists());
}

#[test]
fn an_asset_changed_on_the_hosts_disk_is_never_sent() {
    let (hosts, theirs) = (TempDir::new("loop-disk-host"), TempDir::new("loop-disk-joiner"));
    let (file, map, files) = big_custom_map(&hosts.0, "Rotted");
    let hash = map_hash(map).unwrap();
    // After the Room picked it, a file of the Map goes bad on the Host's disk.
    let (asset, bytes) = files.iter().max_by_key(|(_, bytes)| bytes.len()).unwrap();
    let mut rotted = bytes.clone();
    rotted[bytes.len() / 2] ^= 1;
    fs::write(load::player_map_dir(&hosts.0, file.id).join("assets").join(asset.file_name()), rotted).unwrap();
    let mut host = hosting_with(Transport::host_local(), map, &hosts.0);
    let address = address_of(&mut host);
    let mut ada = joining(&address, &theirs.0);
    // The Host will not serve a Map whose file has changed since it was picked: the Player is told
    // plainly they can't have it (and is not left waiting), with nothing taken or kept.
    run_until(&mut host, &mut ada, "the Host to turn the Player away", |_, ada| {
        assert!(ada.map().is_none(), "a Map with a rotted asset was taken");
        matches!(ada.state, Joined::Refused(_))
    });
    assert!(matches!(ada.state, Joined::Refused(Refusal::NoMap(_))), "{:?}", ada.state);
    assert!(!cache_of(&theirs.0, hash).exists());
    assert!(!incoming_of(&theirs.0, hash).exists());
}

#[test]
fn a_player_who_drops_mid_transfer_leaves_nothing_and_can_come_back() {
    let (hosts, theirs) = (TempDir::new("loop-drop-host"), TempDir::new("loop-drop-joiner"));
    let (_, map, files) = big_custom_map(&hosts.0, "Dropped");
    let hash = map_hash(map).unwrap();
    let mut host = hosting_with(Transport::host_local(), map, &hosts.0);
    let address = address_of(&mut host);
    let mut ada = joining(&address, &theirs.0);
    // Until some of the big asset is in, but not all.
    run_until(&mut host, &mut ada, "the transfer to be part way", |_, ada| {
        assert!(ada.map().is_none(), "the transfer ended before it could be cut");
        incoming_of(&theirs.0, hash).join("assets").exists()
            && fs::read_dir(incoming_of(&theirs.0, hash).join("assets")).is_ok_and(|mut dir| dir.next().is_some())
    });
    drop(ada);
    // The Host hears they have gone: the Seat is free and nothing is still being sent.
    for _ in 0..ROUNDS {
        host.poll();
        if host.room.players() == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(host.room.players(), 1, "the Host never heard the Player go");
    assert!(!incoming_of(&theirs.0, hash).exists(), "the part-received Map is cleaned away");
    assert!(!cache_of(&theirs.0, hash).exists());

    // They dial again and get the whole of it.
    let mut again = joining(&address, &theirs.0);
    run_until(&mut host, &mut again, "the Player to hold the Map the second time", |_, again| again.map().is_some());
    for (asset, bytes) in &files {
        let kept = fs::read(cache_of(&theirs.0, hash).join("assets").join(asset.file_name())).unwrap();
        assert!(&kept == bytes, "{} differs", asset.file_name());
    }
    assert!(!incoming_of(&theirs.0, hash).exists());
}

#[test]
fn a_host_that_drops_mid_transfer_leaves_the_player_with_nothing_half_kept() {
    let (hosts, theirs) = (TempDir::new("loop-gone-host"), TempDir::new("loop-gone-joiner"));
    let (_, map, _) = big_custom_map(&hosts.0, "Vanished");
    let hash = map_hash(map).unwrap();
    let mut host = hosting_with(Transport::host_local(), map, &hosts.0);
    let address = address_of(&mut host);
    let mut ada = joining(&address, &theirs.0);
    run_until(&mut host, &mut ada, "the transfer to be part way", |_, ada| {
        assert!(ada.map().is_none(), "the transfer ended before it could be cut");
        fs::read_dir(incoming_of(&theirs.0, hash).join("assets")).is_ok_and(|mut dir| dir.next().is_some())
    });
    // The Host's game goes away without a word.
    drop(host);
    for _ in 0..ROUNDS {
        ada.poll();
        if ada.state.is_over() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(matches!(ada.state, Joined::Lost(_)), "{:?}", ada.state);
    assert!(ada.map().is_none());
    assert!(!cache_of(&theirs.0, hash).exists(), "a Map that never finished is never cached");
    // Leaving the Room lets go of what was half received.
    drop(ada);
    assert!(!incoming_of(&theirs.0, hash).exists());
}

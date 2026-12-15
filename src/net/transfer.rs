//! Sending a Custom Map to a Player who lacks it, and getting one.
//!
//! A Map File is `map.ron` and the assets it names by hash. The Host's `Sender` serves them in
//! `Piece`s over the reliable stream, a few each time the Room is polled so a big Map doesn't
//! flood the link and the Room can show progress. The Player's `Fetch` asks for `map.ron` first;
//! once that hashes to what the Room said, it knows which assets the Map names, keeps the ones it
//! already has from another Map and asks for only the rest. A Map's own models, textures and
//! sounds (#570) travel this way, so a Player who lacks them is sent them with the Map and plays it
//! as the Host does; nothing in the wire format is particular to them.
//!
//! Everything received is untrusted. Each file's size is capped before any of it is kept, its
//! pieces must arrive in order, it is hashed before it is used, nothing in it is ever a path (an
//! asset's file name is made from its hash and an allowed extension), and the whole Map is checked
//! again as a Map File before it enters the cache, which is named by hash. What each asset holds is
//! held to its caps (a texture's size, a model's triangles) when the Map is checked to be played,
//! which the Room does as soon as the transfer is done (`library::here`), so a Host can't send a
//! Player a file that is more than a Map may hold.
//!
//! Every file goes through `storage::vfs`, so the web build keeps its transfers in `localStorage`
//! as it does its own Custom Maps (ADR 0014). The one difference is an asset on its way in: natively
//! it is written to its `.part` file a piece at a time, and in a browser, where a key can't be
//! appended to, it is held in memory until it is whole.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::log::warn;

use super::protocol::{PIECE, Peer, Piece, RoomMap, Wanted};
use crate::maps::library;
use crate::storage::map_file::load::{self, ASSETS_DIR, MAP_RON, MAX_ASSET_BYTES, MAX_MAP_RON_BYTES, MapSource};
use crate::storage::map_file::model::{AssetRef, MapFile};
use crate::storage::map_file::{Hashing, MapHash};
use crate::storage::records::MapKey;
use crate::storage::vfs;

/// How many pieces one Player is sent each time the Room is polled.
pub const BURST: usize = 4;

/// The Map the Host serves: its `map.ron` as hashed, and where its assets are.
struct Served {
    hash: [u8; 32],
    ron: Arc<Vec<u8>>,
    dir: PathBuf,
    assets: Vec<AssetRef>,
}

impl Served {
    /// The Host's copy of the Room's Map, read afresh and checked to still be the version the Room
    /// names, as the Player will check what it gets.
    fn open(room: &RoomMap, save_dir: Option<&Path>) -> Option<Self> {
        let loaded = library::locate(room, save_dir)?;
        let ron = vfs::read(&loaded.dir.join(MAP_RON)).ok()?;
        let hashes = loaded.map.assets.iter().map(|asset| asset.hash.parse::<MapHash>()).collect::<Result<Vec<_>, _>>().ok()?;
        (MapHash::of(&ron, hashes) == loaded.hash).then(|| Served {
            hash: *loaded.hash.as_bytes(),
            ron: Arc::new(ron),
            dir: loaded.dir,
            assets: loaded.map.assets,
        })
    }
}

/// Where a file being sent is read from. `map.ron` is kept whole (it is small, and every Player
/// asks for it); an asset is read from disk a piece at a time, so a big one is never held in memory.
enum Source {
    Bytes(Arc<Vec<u8>>),
    Disk { file: Box<dyn Read + Send + Sync>, len: usize },
}

impl Source {
    fn len(&self) -> usize {
        match self {
            Source::Bytes(bytes) => bytes.len(),
            Source::Disk { len, .. } => *len,
        }
    }

    /// The next `count` bytes, which are in order from `at`.
    fn read(&mut self, at: usize, count: usize) -> std::io::Result<Vec<u8>> {
        match self {
            Source::Bytes(bytes) => Ok(bytes[at..at + count].to_vec()),
            Source::Disk { file, .. } => {
                let mut piece = vec![0; count];
                file.read_exact(&mut piece)?;
                Ok(piece)
            }
        }
    }
}

/// One file on its way to one Player.
struct Outgoing {
    map: [u8; 32],
    file: Wanted,
    source: Source,
    at: usize,
}

/// The Host's end of the transfer: what each Player has asked for and not yet been sent.
#[derive(Default)]
pub struct Sender {
    served: Option<Served>,
    queues: HashMap<Peer, VecDeque<Outgoing>>,
}

impl Sender {
    /// A Player asks for `map.ron` of `wanted`. Whether the Host has it to give: it must be the
    /// version the Room is on, which the Host still holds.
    pub fn want_map(&mut self, peer: Peer, room: &RoomMap, wanted: [u8; 32], save_dir: Option<&Path>) -> bool {
        if room.hash != Some(wanted) {
            return false;
        }
        if self.served.as_ref().is_none_or(|served| served.hash != wanted) {
            self.served = Served::open(room, save_dir);
        }
        let Some(served) = &self.served else { return false };
        let ron = Arc::clone(&served.ron);
        self.queue(peer, Outgoing { map: wanted, file: Wanted::Ron, source: Source::Bytes(ron), at: 0 });
        true
    }

    /// A Player asks for the assets `wanted` of the Map `map`. Only assets the Map names are sent.
    pub fn want_assets(&mut self, peer: Peer, map: [u8; 32], wanted: &[[u8; 32]]) {
        let Some(served) = self.served.as_ref().filter(|served| served.hash == map) else { return };
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        for hash in wanted.iter().filter(|hash| seen.insert(**hash)) {
            let Some(asset) = served.assets.iter().find(|asset| asset.hash.parse::<MapHash>().is_ok_and(|named| named.as_bytes() == hash)) else {
                continue;
            };
            // Hashed as it is wanted, a piece at a time, so a file changed since the Map was opened
            // isn't sent; then read from the start again as it is sent (the Player hashes it again).
            let path = served.dir.join(ASSETS_DIR).join(asset.file_name());
            let Ok((read, len)) = vfs::open(&path).and_then(MapHash::of_reader) else { continue };
            if read.as_bytes() == hash
                && len <= MAX_ASSET_BYTES
                && let Ok(file) = vfs::open(&path)
            {
                found.push(Outgoing { map, file: Wanted::Asset(*hash), source: Source::Disk { file, len: len as usize }, at: 0 });
            }
        }
        for outgoing in found {
            self.queue(peer, outgoing);
        }
    }

    fn queue(&mut self, peer: Peer, outgoing: Outgoing) {
        let queue = self.queues.entry(peer).or_default();
        if !queue.iter().any(|queued| queued.map == outgoing.map && queued.file == outgoing.file) {
            queue.push_back(outgoing);
        }
    }

    /// The next pieces to send, up to `BURST` to each Player.
    pub fn pump(&mut self) -> Vec<(Peer, Piece)> {
        let mut out = Vec::new();
        for (&peer, queue) in &mut self.queues {
            for _ in 0..BURST {
                let Some(front) = queue.front_mut() else { break };
                let total = front.source.len();
                let end = (front.at + PIECE).min(total);
                match front.source.read(front.at, end - front.at) {
                    Ok(bytes) => {
                        out.push((peer, Piece { map: front.map, file: front.file, total: total as u32, at: front.at as u32, bytes }));
                        front.at = end;
                        if end >= total {
                            queue.pop_front();
                        }
                    }
                    Err(error) => {
                        // The file went from under the Host: it can't be finished, and the Player's
                        // wait ends when they leave or the Room changes Map.
                        warn!("A file being sent couldn't be read: {error}");
                        queue.pop_front();
                    }
                }
            }
        }
        self.queues.retain(|_, queue| !queue.is_empty());
        out.sort_by_key(|(peer, _)| *peer);
        out
    }

    /// Whatever is waiting to go to `peer` is dropped: they have left.
    pub fn forget(&mut self, peer: Peer) {
        self.queues.remove(&peer);
    }

    /// The Room is on `map` now: whatever is waiting for another is no use.
    pub fn keep_only(&mut self, map: Option<[u8; 32]>) {
        for queue in self.queues.values_mut() {
            queue.retain(|outgoing| Some(outgoing.map) == map);
        }
        self.queues.retain(|_, queue| !queue.is_empty());
        if self.served.as_ref().is_some_and(|served| Some(served.hash) != map) {
            self.served = None;
        }
    }

    pub fn is_sending(&self, peer: Peer) -> bool {
        self.queues.contains_key(&peer)
    }
}

/// A file being put together from its pieces.
struct Part {
    bytes: Vec<u8>,
    total: Option<u32>,
}

/// An asset still to come. It is kept as its pieces arrive (`PartFile`) and hashed on the way.
struct Missing {
    asset: AssetRef,
    total: Option<u32>,
    got: u32,
    /// Opened when its first piece arrives.
    file: Option<PartFile>,
    hashing: Hashing,
}

/// An asset's bytes as they arrive. Natively they are written to its `.part` file at once, so a big
/// one is never held whole in memory.
#[cfg(not(target_arch = "wasm32"))]
struct PartFile(std::fs::File);

#[cfg(not(target_arch = "wasm32"))]
impl PartFile {
    fn create(part: &Path) -> std::io::Result<Self> {
        std::fs::File::create(part).map(PartFile)
    }

    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        std::io::Write::write_all(&mut self.0, bytes)
    }

    /// It is whole and has hashed right: it takes its own name.
    fn finish(self, part: &Path, whole: &Path) -> std::io::Result<()> {
        drop(self.0);
        vfs::rename(part, whole)
    }
}

/// An asset's bytes as they arrive. In a browser a file is one `localStorage` value, which can't be
/// appended to, so they are held here and written once, when whole (a browser's Maps are small).
#[cfg(target_arch = "wasm32")]
struct PartFile(Vec<u8>);

#[cfg(target_arch = "wasm32")]
impl PartFile {
    fn create(_part: &Path) -> std::io::Result<Self> {
        Ok(PartFile(Vec::new()))
    }

    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.0.extend_from_slice(bytes);
        Ok(())
    }

    fn finish(self, _part: &Path, whole: &Path) -> std::io::Result<()> {
        vfs::write(whole, &self.0)
    }
}

impl Missing {
    fn new(asset: AssetRef) -> Self {
        Missing { asset, total: None, got: 0, file: None, hashing: Hashing::default() }
    }
}

/// What a piece did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Fed {
    /// The assets to ask the Host for, now that `map.ron` is whole and says which are lacking.
    pub ask: Option<Vec<[u8; 32]>>,
    /// The progress in percent, if it changed.
    pub percent: Option<u8>,
    /// Everything is here, checked and cached.
    pub done: bool,
}

/// The Player's end of the transfer of one Map.
pub struct Fetch {
    room: RoomMap,
    hash: MapHash,
    save_dir: PathBuf,
    /// Where the Map is put together, until it is whole and moved to the cache.
    incoming: PathBuf,
    ron: Part,
    map: Option<MapFile>,
    missing: HashMap<MapHash, Missing>,
    /// The sizes the Host said the assets are, together.
    declared: u64,
    reported: u8,
}

impl Drop for Fetch {
    fn drop(&mut self) {
        // Nothing half-received is left behind: after a move to the cache there is nothing to remove.
        let _ = vfs::remove_dir_all(&self.incoming);
    }
}

impl Fetch {
    /// Begins getting the Map `room` names, which must have a hash.
    pub fn start(room: RoomMap, save_dir: &Path) -> Option<Self> {
        let hash = MapHash::from_bytes(room.hash?);
        let incoming = save_dir.join("incoming").join(hash.to_string());
        let _ = vfs::remove_dir_all(&incoming);
        Some(Fetch {
            room,
            hash,
            save_dir: save_dir.to_path_buf(),
            incoming,
            ron: Part { bytes: Vec::new(), total: None },
            map: None,
            missing: HashMap::new(),
            declared: 0,
            reported: 0,
        })
    }

    pub fn room(&self) -> &RoomMap {
        &self.room
    }

    pub fn hash(&self) -> [u8; 32] {
        *self.hash.as_bytes()
    }

    /// Takes a piece the Host sent. An error says why the Map can't be had and the Player should
    /// leave.
    pub fn feed(&mut self, piece: Piece) -> Result<Fed, String> {
        if piece.map != *self.hash.as_bytes() {
            // Something said for a Map the Room is no longer on.
            return Ok(Fed::default());
        }
        let mut fed = Fed::default();
        match piece.file {
            Wanted::Ron => {
                if self.map.is_some() {
                    return Ok(fed);
                }
                let (bytes, total) = append(&mut self.ron, &piece, MAX_MAP_RON_BYTES)?;
                if bytes == total {
                    fed.ask = self.ron_whole()?;
                    fed.done = fed.ask.is_none() && self.map.is_some();
                    if fed.done {
                        self.finish()?;
                    }
                }
            }
            Wanted::Asset(hash) => {
                let hash = MapHash::from_bytes(hash);
                let Some(missing) = self.missing.get_mut(&hash) else { return Ok(fed) };
                let before = missing.total;
                let (got, total) = append_to_disk(missing, &piece, &self.incoming, MAX_ASSET_BYTES)?;
                if before.is_none() {
                    self.declared += u64::from(total);
                    if self.declared > MAX_ASSET_BYTES {
                        return Err("the Map's assets are bigger than a Map may hold".into());
                    }
                }
                if got == total {
                    let missing = self.missing.remove(&hash).expect("it was just found");
                    if missing.hashing.finish() != hash {
                        return Err(format!("an asset didn't hash to {hash}"));
                    }
                    let (part, whole) = load::asset_paths(&self.incoming, &missing.asset).map_err(|error| error.to_string())?;
                    let file = missing.file.expect("its first piece opened it");
                    file.finish(&part, &whole).map_err(|error| error.to_string())?;
                    if self.missing.is_empty() {
                        self.finish()?;
                        fed.done = true;
                    }
                }
            }
        }
        if !fed.done {
            let percent = self.percent();
            if percent != self.reported {
                self.reported = percent;
                fed.percent = Some(percent);
            }
        }
        Ok(fed)
    }

    /// How much of what is known to be needed has arrived, never 100 before it is all here.
    fn percent(&self) -> u8 {
        let mut total = u64::from(self.ron.total.unwrap_or(0));
        let mut got = self.ron.bytes.len() as u64;
        for missing in self.missing.values() {
            total += u64::from(missing.total.unwrap_or(0));
            got += u64::from(missing.got);
        }
        (got * 100).checked_div(total).map_or(0, |percent| percent.min(99) as u8)
    }

    /// `map.ron` is all here: checks it is the Map the Room named, and finds which assets are
    /// still lacking, keeping those it has already. `None` if there are none to ask for.
    fn ron_whole(&mut self) -> Result<Option<Vec<[u8; 32]>>, String> {
        let text = std::str::from_utf8(&self.ron.bytes).map_err(|_| "map.ron isn't text".to_string())?;
        let map = load::parse(text).map_err(|error| error.to_string())?;
        let mut assets = Vec::new();
        for asset in &map.assets {
            assets.push(asset.hash.parse::<MapHash>().map_err(|error| error.to_string())?);
        }
        if MapHash::of(&self.ron.bytes, assets.iter().copied()) != self.hash {
            return Err("the Host's map.ron isn't the version the Room named".into());
        }
        if MapKey::of(&map) != self.room.key {
            return Err("the Host's map.ron is another Map than the Room named".into());
        }
        vfs::create_dir_all(&self.incoming.join(ASSETS_DIR)).map_err(|error| error.to_string())?;
        let mut ask = Vec::new();
        for (asset, hash) in map.assets.iter().zip(assets) {
            if self.missing.contains_key(&hash) {
                continue;
            }
            match self.have(asset) {
                Some(bytes) => {
                    load::store_asset(&self.incoming, asset.kind, &asset.ext, &bytes).map_err(|error| error.to_string())?;
                }
                None => {
                    ask.push(*hash.as_bytes());
                    self.missing.insert(hash, Missing::new(asset.clone()));
                }
            }
        }
        self.map = Some(map);
        Ok((!ask.is_empty()).then_some(ask))
    }

    /// An asset this machine has already, from the Player's own Maps or another received one, if
    /// its bytes are what its hash says.
    fn have(&self, asset: &AssetRef) -> Option<Vec<u8>> {
        let name = asset.file_name();
        let mut places = vec![load::player_map_dir(&self.save_dir, self.room.key.id)];
        if let Ok(cached) = vfs::list(&self.save_dir.join("cache")) {
            places.extend(cached);
        }
        places.into_iter().find_map(|place| {
            let path = place.join(ASSETS_DIR).join(&name);
            // Only a plain file (natively, not a link to one), and not one over the cap.
            if vfs::file_len(&path).ok()? > MAX_ASSET_BYTES {
                return None;
            }
            let bytes = vfs::read(&path).ok()?;
            (MapHash::of_bytes(&bytes).to_string() == asset.hash).then_some(bytes)
        })
    }

    /// Everything is here: `map.ron` exactly as sent, the assets, then the whole loaded as a Map
    /// File (which checks every hash again) and moved into the cache.
    fn finish(&mut self) -> Result<(), String> {
        let io = |error: std::io::Error| error.to_string();
        vfs::write(&self.incoming.join(MAP_RON), &self.ron.bytes).map_err(io)?;
        let loaded = load::load_dir(&self.incoming, MapSource::Cache).map_err(|error| error.to_string())?;
        if loaded.hash != self.hash {
            return Err("the Map received isn't the one the Room named".into());
        }
        let target = load::cache_map_dir(&self.save_dir, self.hash);
        if vfs::exists(&target) {
            // Already cached, by another route: the same version, which is all that is wanted.
            return Ok(());
        }
        vfs::create_dir_all(target.parent().expect("the cache is inside the save folder")).map_err(io)?;
        vfs::rename(&self.incoming, &target).map_err(io)
    }
}

/// Adds `piece` to `part`, if it is the next one and within `limit`. How many bytes there are now,
/// and how many there are to be.
fn append(part: &mut Part, piece: &Piece, limit: u64) -> Result<(u32, u32), String> {
    if u64::from(piece.total) > limit {
        return Err(format!("a file of {} bytes is over the {limit} byte limit", piece.total));
    }
    if *part.total.get_or_insert(piece.total) != piece.total {
        return Err("a file changed its size part way".into());
    }
    if piece.bytes.len() > PIECE || piece.at as usize != part.bytes.len() || part.bytes.len() + piece.bytes.len() > piece.total as usize {
        return Err("a piece of a file came out of order or too big".into());
    }
    part.bytes.extend_from_slice(&piece.bytes);
    Ok((part.bytes.len() as u32, piece.total))
}

/// Adds `piece` to the asset on its way, writing it to its file at once: if it is the next one and
/// within `limit`. How many bytes there are now, and how many there are to be.
fn append_to_disk(missing: &mut Missing, piece: &Piece, incoming: &Path, limit: u64) -> Result<(u32, u32), String> {
    if u64::from(piece.total) > limit {
        return Err(format!("a file of {} bytes is over the {limit} byte limit", piece.total));
    }
    if *missing.total.get_or_insert(piece.total) != piece.total {
        return Err("a file changed its size part way".into());
    }
    if piece.bytes.len() > PIECE || piece.at != missing.got || u64::from(missing.got) + piece.bytes.len() as u64 > u64::from(piece.total) {
        return Err("a piece of a file came out of order or too big".into());
    }
    if missing.file.is_none() {
        let (part, _) = load::asset_paths(incoming, &missing.asset).map_err(|error| error.to_string())?;
        missing.file = Some(PartFile::create(&part).map_err(|error| error.to_string())?);
    }
    let file = missing.file.as_mut().expect("it was just opened");
    file.write(&piece.bytes).map_err(|error| error.to_string())?;
    missing.hashing.update(&piece.bytes);
    missing.got += piece.bytes.len() as u32;
    Ok((missing.got, piece.total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use crate::maps::library::tests::fork_of_the_greybox;
    use crate::storage::map_file::model::AssetKind;
    use crate::storage::save::tests::TempDir;

    /// A Map that carries one asset, as its `map.ron`, hash and the asset's bytes and hash.
    struct Sample {
        file: MapFile,
        ron: Vec<u8>,
        map: [u8; 32],
        bytes: Vec<u8>,
        asset: [u8; 32],
    }

    fn sample(save: &Path) -> Sample {
        let scratch = save.join("scratch");
        let mut file = fork_of_the_greybox("Hostess", "Fetched");
        let bytes = b"hum".to_vec();
        file.assets.push(load::store_asset(&scratch, AssetKind::Sound, "ogg", &bytes).unwrap());
        let hash = load::store(&scratch, &file).unwrap();
        let ron = fs::read(scratch.join(MAP_RON)).unwrap();
        let asset = *MapHash::of_bytes(&bytes).as_bytes();
        Sample { file, ron, map: *hash.as_bytes(), bytes, asset }
    }

    fn room_of(sample: &Sample) -> RoomMap {
        RoomMap { key: MapKey::of(&sample.file), name: sample.file.name.clone(), hash: Some(sample.map) }
    }

    fn fetch_of(save: &Path) -> (Fetch, Sample) {
        let sample = sample(save);
        (Fetch::start(room_of(&sample), save).unwrap(), sample)
    }

    fn piece(map: [u8; 32], file: Wanted, total: usize, at: usize, bytes: &[u8]) -> Piece {
        Piece { map, file, total: total as u32, at: at as u32, bytes: bytes.to_vec() }
    }

    /// Feeds `bytes` of `file` in order, piece by piece; the last answer.
    fn feed_all(fetch: &mut Fetch, map: [u8; 32], file: Wanted, bytes: &[u8]) -> Result<Fed, String> {
        let mut at = 0;
        loop {
            let end = (at + PIECE).min(bytes.len());
            let fed = fetch.feed(piece(map, file, bytes.len(), at, &bytes[at..end]));
            if fed.is_err() || end >= bytes.len() {
                return fed;
            }
            at = end;
        }
    }

    #[test]
    fn a_map_arrives_whole_and_lands_in_the_cache_by_hash() {
        let save = TempDir::new("transfer-whole");
        let (mut fetch, s) = fetch_of(&save.0);
        let fed = feed_all(&mut fetch, s.map, Wanted::Ron, &s.ron).unwrap();
        assert_eq!(fed.ask, Some(vec![s.asset]));
        assert!(!fed.done);
        let fed = feed_all(&mut fetch, s.map, Wanted::Asset(s.asset), &s.bytes).unwrap();
        assert!(fed.done);
        drop(fetch);
        let kept = load::load_cached(&save.0, MapHash::from_bytes(s.map)).unwrap();
        assert_eq!(kept.map.assets.len(), 1);
        assert!(!save.0.join("incoming").join(MapHash::from_bytes(s.map).to_string()).exists());
    }

    #[test]
    fn a_file_over_its_cap_or_out_of_order_is_refused() {
        let save = TempDir::new("transfer-caps");
        let (mut fetch, s) = fetch_of(&save.0);
        assert!(fetch.feed(piece(s.map, Wanted::Ron, MAX_MAP_RON_BYTES as usize + 1, 0, b"x")).is_err());
        assert!(fetch.feed(piece(s.map, Wanted::Ron, s.ron.len(), 5, &s.ron[5..10])).is_err());
        assert!(fetch.feed(piece(s.map, Wanted::Ron, s.ron.len(), 0, &vec![b' '; PIECE + 1])).is_err());
        assert!(fetch.feed(piece(s.map, Wanted::Ron, 3, 0, b"abcd")).is_err());
        assert!(!save.0.join("cache").exists(), "nothing was kept");
    }

    #[test]
    fn a_map_ron_that_is_not_the_one_named_is_refused() {
        let save = TempDir::new("transfer-forged");
        let (mut fetch, mut s) = fetch_of(&save.0);
        // One letter of the name changed: still a valid Map File, and not the version the Room said.
        let at = s.ron.windows(7).position(|window| window == b"Fetched").unwrap();
        s.ron[at] = b'f';
        assert!(feed_all(&mut fetch, s.map, Wanted::Ron, &s.ron).is_err());
        let (mut fetch, s) = fetch_of(&TempDir::new("transfer-junk").0);
        assert!(feed_all(&mut fetch, s.map, Wanted::Ron, b"not a map at all").is_err());
        assert!(!save.0.join("cache").exists());
    }

    #[test]
    fn pieces_of_another_map_or_an_unasked_asset_change_nothing() {
        let save = TempDir::new("transfer-strays");
        let (mut fetch, s) = fetch_of(&save.0);
        assert_eq!(fetch.feed(piece([1; 32], Wanted::Ron, 3, 0, b"abc")), Ok(Fed::default()));
        feed_all(&mut fetch, s.map, Wanted::Ron, &s.ron).unwrap();
        let stray = *MapHash::of_bytes(b"other").as_bytes();
        assert_eq!(fetch.feed(piece(s.map, Wanted::Asset(stray), 5, 0, b"other")), Ok(Fed::default()));
    }

    #[test]
    fn an_asset_that_does_not_hash_to_its_name_or_is_too_big_is_refused() {
        let save = TempDir::new("transfer-asset");
        let (mut fetch, s) = fetch_of(&save.0);
        feed_all(&mut fetch, s.map, Wanted::Ron, &s.ron).unwrap();
        assert!(feed_all(&mut fetch, s.map, Wanted::Asset(s.asset), b"hu!").is_err());

        let other = TempDir::new("transfer-asset-big");
        let (mut fetch, s) = fetch_of(&other.0);
        feed_all(&mut fetch, s.map, Wanted::Ron, &s.ron).unwrap();
        assert!(fetch.feed(piece(s.map, Wanted::Asset(s.asset), MAX_ASSET_BYTES as usize + 1, 0, b"x")).is_err());
        assert!(!other.0.join("cache").exists());
    }

    /// A Host's Map naming two sounds, and the Sender and the room for it, driven straight into a
    /// Fetch on `theirs` the way the stream would carry it. What the Host started sending, and
    /// whether the Fetch finished.
    fn transfer(host: &Path, theirs: &Path) -> (Vec<Wanted>, bool, [u8; 32], Vec<AssetRef>) {
        let mut file = fork_of_the_greybox("Hostess", "Loud");
        let dir = load::player_map_dir(host, file.id);
        for bytes in [&b"hum"[..], b"buzz"] {
            file.assets.push(load::store_asset(&dir, AssetKind::Sound, "ogg", bytes).unwrap());
        }
        let hash = *load::store(&dir, &file).unwrap().as_bytes();
        let room = RoomMap { key: MapKey::of(&file), name: file.name.clone(), hash: Some(hash) };
        let mut sender = Sender::default();
        let mut fetch = Fetch::start(room.clone(), theirs).unwrap();
        assert!(sender.want_map(1, &room, hash, Some(host)));
        let (mut started, mut done) = (Vec::new(), false);
        for _ in 0..50 {
            for (_, piece) in sender.pump() {
                if piece.at == 0 {
                    started.push(piece.file);
                }
                let fed = fetch.feed(piece).unwrap();
                if let Some(ask) = fed.ask {
                    sender.want_assets(1, fetch.hash(), &ask);
                }
                done |= fed.done;
            }
        }
        (started, done, hash, file.assets)
    }

    #[test]
    fn only_missing_assets_are_sent() {
        let (host, theirs) = (TempDir::new("missing-host"), TempDir::new("missing-theirs"));
        // They hold one of the two already, kept for another Map: only the other is sent.
        let other = load::cache_map_dir(&theirs.0, MapHash::of_bytes(b"another map"));
        load::store_asset(&other, AssetKind::Sound, "ogg", b"hum").unwrap();
        let (started, done, hash, assets) = transfer(&host.0, &theirs.0);
        let buzz = *MapHash::of_bytes(b"buzz").as_bytes();
        assert_eq!(started, [Wanted::Ron, Wanted::Asset(buzz)]);
        assert!(done);
        let kept = load::load_cached(&theirs.0, MapHash::from_bytes(hash)).expect("whole, and every hash checks out");
        assert_eq!(kept.map.assets, assets);

        // With both already, nothing but `map.ron` is sent.
        let both = TempDir::new("missing-both");
        let other = load::cache_map_dir(&both.0, MapHash::of_bytes(b"another map"));
        load::store_asset(&other, AssetKind::Sound, "ogg", b"hum").unwrap();
        load::store_asset(&other, AssetKind::Sound, "ogg", b"buzz").unwrap();
        let (started, done, ..) = transfer(&TempDir::new("missing-host-2").0, &both.0);
        assert_eq!(started, [Wanted::Ron]);
        assert!(done);
    }

    #[test]
    fn a_received_asset_over_a_cap_is_refused_when_the_map_is_checked() {
        use crate::maps::custom_assets::fixtures::png;
        use crate::maps::map::custom;
        let save = TempDir::new("transfer-oversized");
        let scratch = save.0.join("scratch");
        let mut file = fork_of_the_greybox("Hostess", "Oversized");
        let big = png(4096, 4096);
        file.assets.push(load::store_asset(&scratch, AssetKind::Texture, "png", &big).unwrap());
        file.zones[0].material = Some(file.assets[0].hash.clone());
        let hash = *load::store(&scratch, &file).unwrap().as_bytes();
        let ron = fs::read(scratch.join(MAP_RON)).unwrap();
        let room = RoomMap { key: MapKey::of(&file), name: file.name.clone(), hash: Some(hash) };
        let mut fetch = Fetch::start(room, &save.0).unwrap();
        let fed = feed_all(&mut fetch, hash, Wanted::Ron, &ron).unwrap();
        assert_eq!(fed.ask.as_ref().map(Vec::len), Some(1));
        // It arrives whole and as named: the transfer's own checks are all passed.
        assert!(feed_all(&mut fetch, hash, Wanted::Asset(*MapHash::of_bytes(&big).as_bytes()), &big).unwrap().done);
        drop(fetch);
        // And the Map is not one that can be played: the reason is the texture's size.
        let received = load::load_cached(&save.0, MapHash::from_bytes(hash)).unwrap();
        let Err(reasons) = custom::check(received) else { panic!("an oversized texture was played") };
        let why = reasons.join("; ");
        assert!(why.contains("4096") && why.contains("2048"), "{why}");
    }

    #[test]
    fn a_sender_serves_only_the_room_map_and_only_what_it_names() {
        let host = TempDir::new("transfer-sender");
        let s = sample(&host.0);
        let dir = load::player_map_dir(&host.0, s.file.id);
        load::store_asset(&dir, AssetKind::Sound, "ogg", &s.bytes).unwrap();
        assert_eq!(load::store(&dir, &s.file).unwrap().as_bytes(), &s.map);
        let room = room_of(&s);
        let mut sender = Sender::default();
        // Another Map than the Room's, and one the Host doesn't have.
        assert!(!sender.want_map(1, &room, [3; 32], Some(&host.0)));
        assert!(!sender.want_map(1, &RoomMap { hash: Some([3; 32]), ..room.clone() }, [3; 32], Some(&host.0)));
        assert!(sender.want_map(1, &room, s.map, Some(&host.0)));
        // Assets it names, once; others never.
        sender.want_assets(1, s.map, &[s.asset, s.asset, [4; 32]]);
        sender.want_assets(1, [8; 32], &[s.asset]);
        let mut sent = Vec::new();
        while sender.is_sending(1) {
            sent.extend(sender.pump());
        }
        let files: Vec<_> = sent.iter().filter(|(_, piece)| piece.at == 0).map(|(_, piece)| piece.file).collect();
        assert_eq!(files, [Wanted::Ron, Wanted::Asset(s.asset)]);
        assert!(sent.iter().all(|(peer, piece)| *peer == 1 && piece.bytes.len() <= PIECE));
        let ron: usize = sent.iter().filter(|(_, piece)| piece.file == Wanted::Ron).map(|(_, piece)| piece.bytes.len()).sum();
        assert_eq!(ron, s.ron.len());
    }

    #[test]
    fn a_big_asset_travels_a_piece_at_a_time_and_arrives_on_disk() {
        let (host, theirs) = (TempDir::new("stream-host"), TempDir::new("stream-theirs"));
        let mut file = fork_of_the_greybox("Hostess", "Streamed");
        let dir = load::player_map_dir(&host.0, file.id);
        // Several pieces and a ragged end.
        let big: Vec<u8> = (0..PIECE * 5 + 123).map(|n| (n % 251) as u8).collect();
        file.assets.push(load::store_asset(&dir, AssetKind::Sound, "ogg", &big).unwrap());
        let hash = *load::store(&dir, &file).unwrap().as_bytes();
        let room = RoomMap { key: MapKey::of(&file), name: file.name.clone(), hash: Some(hash) };
        let mut sender = Sender::default();
        let mut fetch = Fetch::start(room.clone(), &theirs.0).unwrap();
        assert!(sender.want_map(1, &room, hash, Some(&host.0)));
        let (mut done, mut sizes) = (false, Vec::new());
        for _ in 0..200 {
            for (_, piece) in sender.pump() {
                if matches!(piece.file, Wanted::Asset(_)) {
                    sizes.push(piece.bytes.len());
                    assert!(
                        !theirs.0.join("cache").join(MapHash::from_bytes(hash).to_string()).exists(),
                        "the Map isn't cached before the asset is whole"
                    );
                }
                let fed = fetch.feed(piece).unwrap();
                if let Some(ask) = fed.ask {
                    sender.want_assets(1, fetch.hash(), &ask);
                }
                done |= fed.done;
            }
        }
        assert!(done);
        assert_eq!(sizes.len(), 6);
        assert!(sizes[..5].iter().all(|&len| len == PIECE) && sizes[5] == 123);
        drop(fetch);
        let kept = load::cache_map_dir(&theirs.0, MapHash::from_bytes(hash)).join("assets").join(file.assets[0].file_name());
        assert_eq!(fs::read(kept).unwrap(), big);
        assert!(fs::read_dir(load::cache_map_dir(&theirs.0, MapHash::from_bytes(hash)).join("assets")).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".part")));
    }

    #[test]
    fn an_asset_changed_on_the_hosts_disk_is_not_sent() {
        let host = TempDir::new("stream-changed");
        let s = sample(&host.0);
        let dir = load::player_map_dir(&host.0, s.file.id);
        let asset = load::store_asset(&dir, AssetKind::Sound, "ogg", &s.bytes).unwrap();
        load::store(&dir, &s.file).unwrap();
        let mut sender = Sender::default();
        assert!(sender.want_map(1, &room_of(&s), s.map, Some(&host.0)));
        fs::write(dir.join(ASSETS_DIR).join(asset.file_name()), b"tampered").unwrap();
        sender.want_assets(1, s.map, &[s.asset]);
        let mut sent = Vec::new();
        while sender.is_sending(1) {
            sent.extend(sender.pump());
        }
        assert!(sent.iter().all(|(_, piece)| piece.file == Wanted::Ron));
    }

    #[test]
    fn a_stray_part_file_never_stands_for_an_asset() {
        let save = TempDir::new("stream-part");
        let (mut fetch, s) = fetch_of(&save.0);
        feed_all(&mut fetch, s.map, Wanted::Ron, &s.ron).unwrap();
        // Half of it, then the Host stops: nothing is in the cache and dropping clears the rest.
        assert!(fetch.feed(piece(s.map, Wanted::Asset(s.asset), 3, 0, b"hu")).is_ok());
        let incoming = save.0.join("incoming").join(MapHash::from_bytes(s.map).to_string());
        assert!(incoming.join("assets").read_dir().unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".part")));
        drop(fetch);
        assert!(!incoming.exists());
        assert!(!save.0.join("cache").exists());
    }
}

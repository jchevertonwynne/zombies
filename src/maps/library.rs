//! The Maps on this machine, as the pickers and the Map Editor's menu list them: the Shipped Maps,
//! then the Player's own, then the ones received that they kept, and what can be done to each
//! (picked, saved to my Maps, deleted, made new).
//!
//! Listing reads each Map File but doesn't validate it. Whether a Custom Map can be played is
//! asked of `maps::map::custom`, which the lists do off the main thread.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::maps::map::{MapId, custom, loaded_maps};
use crate::maps::pause::Pause;
use crate::net::protocol::{RoomMap, map_hash};
use crate::storage::map_file::MapHash;
use crate::storage::map_file::load::{self, ASSETS_DIR, LoadedMap, MAP_RON, MapSource};
use crate::storage::map_file::model::{LineageEntry, MapFile};
use crate::storage::records::MapKey;
use crate::storage::vfs;

/// The name a new Map is given, with a number after it if the Player has one already.
const NEW_NAME: &str = "New Map";

/// A Custom Map as Settings remember it: by its key, and the version of it that was picked.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct CustomPick {
    pub key: MapKey,
    pub hash: MapHash,
}

/// The lists, in the order they're shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Shipped,
    /// In the Player's Maps folder, and made by them.
    Mine,
    /// By someone else: kept in the Player's Maps folder, or still only received (in the cache).
    Received,
}

impl Section {
    pub const ALL: [Section; 3] = [Section::Shipped, Section::Mine, Section::Received];

    pub fn heading(self) -> &'static str {
        match self {
            Section::Shipped => "Shipped Maps",
            Section::Mine => "Your Maps",
            Section::Received => "Received Maps",
        }
    }
}

/// Whether a listed Map can be picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Playable {
    Yes,
    /// Not yet known.
    Checking,
    /// Every reason it can't.
    No(Vec<String>),
}

/// One Map in a list.
#[derive(Debug, Clone)]
pub struct Entry {
    pub section: Section,
    pub name: String,
    pub creator: String,
    pub lineage: Vec<LineageEntry>,
    pub description: String,
    /// A Shipped Map's `MapId`.
    pub shipped: Option<MapId>,
    /// Its folder. A Shipped Map still built into the game has none.
    pub dir: Option<PathBuf>,
    pub source: MapSource,
    /// Its Map File, if it has one that could be read.
    pub file: Option<LoadedMap>,
    /// Why its folder couldn't be read as a Map File.
    unread: Option<String>,
}

impl Entry {
    fn custom(section: Section, loaded: LoadedMap) -> Self {
        Self {
            section,
            name: loaded.map.name.clone(),
            creator: loaded.map.creator.clone(),
            lineage: loaded.map.lineage.clone(),
            description: loaded.map.description.clone(),
            shipped: None,
            dir: Some(loaded.dir.clone()),
            source: loaded.source,
            file: Some(loaded),
            unread: None,
        }
    }

    fn broken(section: Section, source: MapSource, dir: PathBuf, why: String) -> Self {
        let folder = dir.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        Self {
            section,
            name: folder,
            creator: String::new(),
            lineage: Vec::new(),
            description: String::new(),
            shipped: None,
            dir: Some(dir),
            source,
            file: None,
            unread: Some(why),
        }
    }

    pub fn key(&self) -> Option<MapKey> {
        match self.shipped {
            Some(map) => Some(MapKey::shipped(map)),
            None => self.file.as_ref().map(|loaded| MapKey::of(&loaded.map)),
        }
    }

    /// The hash of the version listed. `None` for a Map built into the game, or one that couldn't
    /// be read.
    pub fn hash(&self) -> Option<MapHash> {
        match self.shipped {
            Some(map) => map_hash(map).map(MapHash::from_bytes),
            None => self.file.as_ref().map(|loaded| loaded.hash),
        }
    }

    /// What Settings remember this as, for a Custom Map.
    pub fn pick(&self) -> Option<CustomPick> {
        if self.shipped.is_some() {
            return None;
        }
        self.file.as_ref().map(|loaded| CustomPick { key: MapKey::of(&loaded.map), hash: loaded.hash })
    }

    /// Whether it is in the Player's Maps folder.
    pub fn in_my_maps(&self) -> bool {
        self.shipped.is_none() && self.source == MapSource::Player
    }

    /// Whether it has been received and not saved to the Player's Maps.
    pub fn only_received(&self) -> bool {
        self.source == MapSource::Cache
    }

    pub fn playable(&self) -> Playable {
        if self.shipped.is_some() {
            return Playable::Yes;
        }
        if let Some(why) = &self.unread {
            return Playable::No(vec![why.clone()]);
        }
        match self.hash().and_then(custom::checked) {
            None => Playable::Checking,
            Some(Ok(_)) => Playable::Yes,
            Some(Err(reasons)) => Playable::No(reasons),
        }
    }

    /// Checks it here and now, if it hasn't been.
    #[cfg(test)]
    pub fn check_now(&self) {
        if let Some(loaded) = &self.file
            && self.shipped.is_none()
        {
            let _ = custom::check(loaded.clone());
        }
    }

    /// The `MapId` that plays it, if it can be picked.
    pub fn map_id(&self) -> Result<MapId, String> {
        match (self.shipped, self.playable()) {
            (Some(map), _) => Ok(map),
            (None, Playable::Yes) => custom::map_id(self.hash().ok_or("the Map has no file")?),
            (None, Playable::Checking) => Err("the Map is still being checked".into()),
            (None, Playable::No(reasons)) => Err(reasons.join("; ")),
        }
    }
}

/// The lists as last read, and the checking under way.
#[derive(Resource, Default)]
pub struct Library {
    pub entries: Vec<Entry>,
    checking: Vec<Task<()>>,
}

impl Library {
    /// Reads every Map on this machine. `name` is the Player's Name, which says which are theirs.
    pub fn load(save_dir: Option<&Path>, assets: &Path, name: &str) -> Self {
        let mut shipped_files = load::load_shipped(assets);
        let mut entries: Vec<Entry> = loaded_maps()
            .iter()
            .map(|&map| {
                let key = MapKey::shipped(map);
                let found = shipped_files.iter().position(|(_, loaded)| loaded.as_ref().is_ok_and(|loaded| MapKey::of(&loaded.map) == key));
                let file = found.and_then(|at| shipped_files.swap_remove(at).1.ok());
                Entry {
                    section: Section::Shipped,
                    name: map.name().to_string(),
                    creator: key.creator,
                    lineage: Vec::new(),
                    description: map.blurb().to_string(),
                    shipped: Some(map),
                    dir: file.as_ref().map(|loaded| loaded.dir.clone()),
                    source: MapSource::Shipped,
                    file,
                    unread: None,
                }
            })
            .collect();
        let Some(save_dir) = save_dir else {
            return Self { entries, checking: Vec::new() };
        };
        let kept: Vec<Entry> = load::load_player_maps(save_dir)
            .into_iter()
            .map(|(dir, loaded)| match loaded {
                Ok(loaded) => {
                    let section = if loaded.map.creator == name { Section::Mine } else { Section::Received };
                    Entry::custom(section, loaded)
                }
                Err(error) => Entry::broken(Section::Mine, MapSource::Player, dir, error.to_string()),
            })
            .collect();
        // Of what was only received, the latest version of each Map that isn't saved already.
        let mut cached = load::load_all(&save_dir.join("cache"), MapSource::Cache);
        cached.sort_by_key(|(dir, _)| std::cmp::Reverse(vfs::modified(&dir.join(MAP_RON))));
        let mut received: Vec<Entry> = Vec::new();
        for (dir, loaded) in cached {
            match loaded {
                Ok(loaded) if dir.file_name().is_some_and(|folder| folder.to_string_lossy() == loaded.hash.to_string()) => {
                    let key = MapKey::of(&loaded.map);
                    let saved = kept.iter().any(|entry| entry.hash() == Some(loaded.hash));
                    if !saved && !received.iter().any(|entry| entry.key().as_ref() == Some(&key)) {
                        received.push(Entry::custom(Section::Received, loaded));
                    }
                }
                Ok(_) => received.push(Entry::broken(Section::Received, MapSource::Cache, dir, "it isn't the Map it is filed as".into())),
                Err(error) => received.push(Entry::broken(Section::Received, MapSource::Cache, dir, error.to_string())),
            }
        }
        let mut custom: Vec<Entry> = kept.into_iter().chain(received).collect();
        custom.sort_by_cached_key(|entry| (entry.section != Section::Mine, entry.only_received(), entry.name.to_lowercase(), entry.creator.clone()));
        entries.extend(custom);
        Self { entries, checking: Vec::new() }
    }

    /// The entry for what Settings remember: that version if it is still here, or else the Map of
    /// that key as it is now.
    pub fn find(&self, pick: &CustomPick) -> Option<usize> {
        let custom = |entry: &Entry| entry.shipped.is_none();
        self.entries
            .iter()
            .position(|entry| custom(entry) && entry.hash() == Some(pick.hash) && entry.key().as_ref() == Some(&pick.key))
            .or_else(|| self.entries.iter().position(|entry| custom(entry) && entry.key().as_ref() == Some(&pick.key)))
    }

    /// Starts checking, off the main thread, each Custom Map `wanted` that hasn't been checked.
    pub fn start_checks(&mut self, wanted: impl Fn(usize, &Entry) -> bool) {
        for (at, entry) in self.entries.iter().enumerate() {
            if wanted(at, entry)
                && entry.playable() == Playable::Checking
                && let Some(loaded) = entry.file.clone()
            {
                self.checking.push(AsyncComputeTaskPool::get().spawn(async move {
                    let _ = custom::check(loaded);
                }));
            }
        }
    }

    /// Forgets the checks that have finished, and says whether any had.
    pub fn poll(&mut self) -> bool {
        let before = self.checking.len();
        self.checking.retain(|task| !task.is_finished());
        self.checking.len() != before
    }

    #[cfg(test)]
    pub fn is_checking(&self) -> bool {
        !self.checking.is_empty()
    }
}

/// This machine's copy of the very version of the Custom Map a Room names, in the Player's own
/// Maps or the cache of received ones. Checked against its hash and key, not yet for playing.
pub fn locate(map: &RoomMap, save_dir: Option<&Path>) -> Option<LoadedMap> {
    let (save_dir, hash) = (save_dir?, MapHash::from_bytes(map.hash?));
    let mine = || load::load_dir(&load::player_map_dir(save_dir, map.key.id), MapSource::Player).ok();
    let received = || load::load_cached(save_dir, hash).ok();
    mine().filter(|loaded| loaded.hash == hash).or_else(received).filter(|loaded| MapKey::of(&loaded.map) == map.key)
}

/// Whether this machine holds a Custom Map whose hash starts with `digits` (as a lobby listing
/// gives it): among `library`'s Maps or the cache of received ones. Reads only folder names and
/// the library as already listed, so it is quick enough to ask for each Room on a list.
pub fn holds(digits: &str, library: &Library, save_dir: Option<&Path>) -> bool {
    let starts = |hash: String| hash.starts_with(digits);
    library.entries.iter().filter(|entry| entry.shipped.is_none()).filter_map(Entry::hash).any(|hash| starts(hash.to_string()))
        || save_dir.and_then(|dir| vfs::list(&dir.join("cache")).ok()).is_some_and(|cached| {
            cached.iter().any(|entry| entry.file_name().and_then(|name| name.to_str()).is_some_and(|name| MapHash::is_hex(name) && starts(name.to_string())))
        })
}

/// The `MapId` that plays, on this machine, the very version of the Map a Room names: a Shipped
/// Map as this build has it, or a copy of a Custom Map among the Player's own or received.
pub fn here(map: &RoomMap, save_dir: Option<&Path>) -> Option<MapId> {
    crate::maps::pause::finish(here_paused(&Pause::never(), map, save_dir))
}

/// `here`, giving up the rest of a frame at each `pause` point while it checks a Custom Map (#743).
pub async fn here_paused(pause: &Pause, map: &RoomMap, save_dir: Option<&Path>) -> Option<MapId> {
    if map.key.is_shipped() {
        let found = loaded_maps().iter().copied().find(|&here| MapKey::shipped(here) == map.key)?;
        return (map_hash(found) == map.hash).then_some(found);
    }
    let loaded = locate(map, save_dir)?;
    let hash = loaded.hash;
    match custom::check_paused(pause, loaded).await.map_err(|reasons| reasons.join("; ")).and_then(|_| custom::map_id(hash)) {
        Ok(found) => Some(found),
        Err(why) => {
            warn!("The copy of {} here can't be played: {why}", map.name);
            None
        }
    }
}

/// The first free name for a backup of `dir/map.ron`.
pub fn backup_path(dir: &Path) -> PathBuf {
    (1..).map(|n| dir.join(format!("{MAP_RON}.bak{n}"))).find(|path| !vfs::exists(path)).expect("some number is free")
}

/// "Save to my Maps": copies a received Map into the Player's Maps folder, byte for byte, so it is
/// the same version there. An earlier version of it that is there is kept as a backup; another
/// creator's Map of the same Map id, such as the Player's own Fork of it, is not replaced.
pub fn keep(received: &LoadedMap, save_dir: Option<&Path>) -> Result<PathBuf, String> {
    let save_dir = save_dir.ok_or("there is nowhere to save: the game doesn't know your home folder")?;
    let dir = load::player_map_dir(save_dir, received.map.id);
    let io = |error: std::io::Error| format!("couldn't save to {}: {error}", dir.display());
    if vfs::is_file(&dir.join(MAP_RON)) {
        match load::load_dir(&dir, MapSource::Player) {
            Ok(there) if there.hash == received.hash => return Ok(dir),
            Ok(there) if there.map.creator != received.map.creator => {
                return Err(format!(
                    "your Maps already hold {} by {}, which has the same Map id: delete it first",
                    there.map.name, there.map.creator
                ));
            }
            _ => {
                vfs::copy(&dir.join(MAP_RON), &backup_path(&dir)).map_err(io)?;
            }
        }
    }
    for asset in &received.map.assets {
        let bytes = vfs::read(&received.asset_path(asset)).map_err(io)?;
        load::store_asset(&dir, asset.kind, &asset.ext, &bytes).map_err(|error| error.to_string())?;
    }
    vfs::create_dir_all(&dir.join(ASSETS_DIR)).map_err(io)?;
    let temp = dir.join("map.tmp");
    vfs::copy(&received.dir.join(MAP_RON), &temp).map_err(io)?;
    vfs::rename(&temp, &dir.join(MAP_RON)).map_err(io)?;
    Ok(dir)
}

/// Deletes the Map in `dir`, which must be a folder of the Player's Maps.
pub fn delete(dir: &Path, save_dir: Option<&Path>) -> Result<(), String> {
    let maps = load::player_maps_dir(save_dir.ok_or("the game doesn't know your home folder")?);
    if dir.parent() != Some(maps.as_path()) {
        return Err(format!("{} isn't one of your Maps", dir.display()));
    }
    vfs::remove_dir_all(dir).map_err(|error| format!("couldn't delete {}: {error}", dir.display()))
}

/// Makes a new, blank Map File in the Player's Maps, with a fresh Map id and `name` as its
/// creator, and says where.
pub fn create(name: &str, save_dir: Option<&Path>) -> Result<PathBuf, String> {
    let save_dir = save_dir.ok_or("there is nowhere to save: the game doesn't know your home folder")?;
    let taken: Vec<String> = load::load_player_maps(save_dir).into_iter().filter_map(|(_, loaded)| loaded.ok()).map(|loaded| loaded.map.name).collect();
    let free = std::iter::once(NEW_NAME.to_string())
        .chain((2..).map(|n| format!("{NEW_NAME} {n}")))
        .find(|candidate| !taken.contains(candidate))
        .expect("some number is free");
    let map = MapFile::new(Uuid::new_v4(), name, free);
    let dir = load::player_map_dir(save_dir, map.id);
    load::store(&dir, &map).map_err(|error| error.to_string())?;
    Ok(dir)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;
    use crate::editor::doc::tests::greybox;
    use crate::storage::save::tests::TempDir;

    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")
    }

    /// The Greybox as `creator`'s Fork called `name`, which can be played.
    pub(crate) fn fork_of_the_greybox(creator: &str, name: &str) -> MapFile {
        let mut map = greybox().as_mine(creator);
        map.name = name.into();
        map
    }

    /// Files `map` as the Player's own under `save`, checks it and picks it: its `MapId`.
    pub(crate) fn pick(save: &Path, map: &MapFile) -> MapId {
        let dir = load::player_map_dir(save, map.id);
        load::store(&dir, map).unwrap();
        let loaded = load::load_dir(&dir, MapSource::Player).unwrap();
        let hash = loaded.hash;
        custom::check(loaded).unwrap_or_else(|why| panic!("{} can't be played: {why:?}", map.name));
        custom::map_id(hash).unwrap()
    }

    fn lines(library: &Library) -> Vec<(Section, String)> {
        library.entries.iter().filter(|entry| entry.shipped.is_none()).map(|entry| (entry.section, entry.name.clone())).collect()
    }

    fn receive(save: &Path, map: &MapFile) -> MapHash {
        let hash = load::store(&save.join("scratch"), map).unwrap();
        load::store(&load::cache_map_dir(save, hash), map).unwrap();
        hash
    }

    #[test]
    fn the_lists_are_shipped_maps_then_yours_then_received_ones() {
        let save = TempDir::new("library-lists");
        let mine = fork_of_the_greybox("Ana", "Zeta");
        load::store(&load::player_map_dir(&save.0, mine.id), &mine).unwrap();
        let mut theirs = MapFile::new(Uuid::from_u128(5), "Bo", "Alpha");
        load::store(&load::player_map_dir(&save.0, theirs.id), &theirs).unwrap();
        theirs.id = Uuid::from_u128(6);
        theirs.name = "Only received".into();
        receive(&save.0, &theirs);

        let library = Library::load(Some(&save.0), &assets(), "Ana");
        let shipped = loaded_maps().len();
        assert!(library.entries[..shipped].iter().all(|entry| entry.section == Section::Shipped && entry.playable() == Playable::Yes));
        assert_eq!(library.entries[0].name, "Greybox");
        assert!(library.entries[0].dir.is_some(), "the Greybox is a Map File, which can be Forked");
        assert_eq!(
            lines(&library),
            [(Section::Mine, "Zeta".into()), (Section::Received, "Alpha".into()), (Section::Received, "Only received".to_string())]
        );
        assert!(library.entries.last().unwrap().only_received());
    }

    #[test]
    fn a_map_with_errors_is_listed_but_cant_be_picked_and_says_why() {
        let save = TempDir::new("library-errors");
        create("Ana", Some(&save.0)).unwrap();
        let junk = load::player_map_dir(&save.0, Uuid::from_u128(9));
        fs::create_dir_all(&junk).unwrap();
        fs::write(junk.join(MAP_RON), "not a map").unwrap();

        let library = Library::load(Some(&save.0), &assets(), "Ana");
        let custom: Vec<&Entry> = library.entries.iter().filter(|entry| entry.shipped.is_none()).collect();
        assert_eq!(custom.len(), 2);
        for entry in custom {
            entry.check_now();
            let Playable::No(reasons) = entry.playable() else { panic!("{} can be picked", entry.name) };
            assert!(!reasons.is_empty() && reasons.iter().all(|why| !why.is_empty()), "{reasons:?}");
            assert!(entry.map_id().is_err());
        }
    }

    #[test]
    fn a_picked_custom_map_is_its_own_map_id_and_each_version_another() {
        let save = TempDir::new("library-pick");
        let mut map = fork_of_the_greybox("Ana", "Fort");
        load::store(&load::player_map_dir(&save.0, map.id), &map).unwrap();
        let pick_one = || {
            let library = Library::load(Some(&save.0), &assets(), "Ana");
            let at = library.entries.iter().position(|entry| entry.name == "Fort").unwrap();
            library.entries[at].check_now();
            (library.entries[at].map_id().unwrap(), library.entries[at].pick().unwrap(), library)
        };
        let (first, pick, _) = pick_one();
        assert!(!first.is_shipped() && !first.is_trial());
        assert_eq!(first.name(), "Fort");
        assert_eq!(pick_one().0, first, "the same version is the same MapId");
        map.description = "Edited.".into();
        load::store(&load::player_map_dir(&save.0, map.id), &map).unwrap();
        let (second, _, library) = pick_one();
        assert_ne!(second, first);
        assert_eq!(library.find(&pick).map(|at| library.entries[at].name.as_str()), Some("Fort"), "found again once edited");
    }

    #[test]
    fn a_received_map_saved_to_my_maps_is_the_same_version() {
        let save = TempDir::new("library-keep");
        let map = fork_of_the_greybox("Bo", "Keep");
        let hash = receive(&save.0, &map);
        let received = load::load_cached(&save.0, hash).unwrap();
        let dir = keep(&received, Some(&save.0)).unwrap();
        assert_eq!(load::load_dir(&dir, MapSource::Player).unwrap().hash, hash);
        assert_eq!(keep(&received, Some(&save.0)).unwrap(), dir);
        let library = Library::load(Some(&save.0), &assets(), "Ana");
        assert_eq!(lines(&library), [(Section::Received, "Keep".to_string())], "listed once");
        assert!(library.entries.last().unwrap().in_my_maps());

        // A newer version replaces it, and the one there is kept.
        let mut newer = map.clone();
        newer.name = "Keep II".into();
        let newer = load::load_cached(&save.0, receive(&save.0, &newer)).unwrap();
        keep(&newer, Some(&save.0)).unwrap();
        assert!(dir.join(format!("{MAP_RON}.bak1")).is_file());

        // The Player's own Fork of it has the same Map id, and is not replaced.
        let mine = fork_of_the_greybox("Ana", "Mine");
        load::store(&dir, &mine).unwrap();
        assert!(keep(&received, Some(&save.0)).unwrap_err().contains("Mine by Ana"));
        assert_eq!(load::load_dir(&dir, MapSource::Player).unwrap().map, mine);
    }

    #[test]
    fn new_maps_are_blank_and_yours_and_only_your_maps_can_be_deleted() {
        let save = TempDir::new("library-new");
        let (one, two) = (create("Ana", Some(&save.0)).unwrap(), create("Ana", Some(&save.0)).unwrap());
        let load = |dir: &Path| load::load_dir(dir, MapSource::Player).unwrap().map;
        assert_ne!(load(&one).id, load(&two).id);
        assert_eq!((load(&one).name, load(&two).name), ("New Map".into(), "New Map 2".to_string()));
        assert_eq!(load(&one).creator, "Ana");
        assert!(delete(&assets().join("maps/greybox"), Some(&save.0)).is_err());
        delete(&one, Some(&save.0)).unwrap();
        assert!(!one.exists() && two.exists());
    }

    #[test]
    fn a_listed_hash_is_held_if_the_map_is_among_mine_or_received() {
        let save = TempDir::new("library-holds");
        let mine = fork_of_the_greybox("Ana", "Held mine");
        let mine_hash = load::store(&load::player_map_dir(&save.0, mine.id), &mine).unwrap();
        let mut theirs = MapFile::new(Uuid::from_u128(7), "Bo", "Held theirs");
        let theirs_hash = receive(&save.0, &theirs);
        theirs.name = "Not held".into();
        let absent = load::store(&save.0.join("scratch2"), &theirs).unwrap();

        let library = Library::load(Some(&save.0), &assets(), "Ana");
        let digits = |hash: MapHash| hash.to_string()[..16].to_string();
        assert!(holds(&digits(mine_hash), &library, Some(&save.0)));
        assert!(holds(&digits(theirs_hash), &library, Some(&save.0)));
        assert!(!holds(&digits(absent), &library, Some(&save.0)));
        // With nowhere to keep Maps, nothing is held.
        let none = Library::load(None, &assets(), "Ana");
        assert!(!holds(&digits(mine_hash), &none, None));
        assert!(!holds(&digits(theirs_hash), &none, None));
    }
}

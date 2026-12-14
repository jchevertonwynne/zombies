//! The Map being edited: the owned `MapFile`, its undo and redo, and saving it. Saving only ever
//! writes into the Player's own Maps folder, and editing a Map that isn't yours Forks it.

use std::io;
use std::path::{Path, PathBuf};

use crate::maps::library;
use crate::storage::vfs;
use crate::storage::map_file::load::{self, ASSETS_DIR, MAP_RON, MapFileError, MapSource};
use crate::storage::map_file::model::{AssetKind, LineageEntry, MapFile};

/// The most steps that can be undone. Each is a copy of the Map, so this bounds what undo holds.
pub const MOST_UNDO: usize = 200;

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("you need a Name before you can save a Map")]
    NoName,
    #[error("there is nowhere to save: the game doesn't know your home folder")]
    NoSaveDir,
    #[error("this Map isn't yours and you haven't changed it, so there is nothing to Fork")]
    NothingToFork,
    #[error("this Map is still the Shipped or a downloaded one, so it has no folder of yours to keep a picture in: change something and save it first, which makes it yours")]
    NoFolderOfYours,
    #[error(transparent)]
    File(#[from] MapFileError),
    #[error("couldn't {what}: {source}")]
    Io {
        what: String,
        #[source]
        source: io::Error,
    },
}

/// What a save did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// The folder the Map is in now.
    pub dir: PathBuf,
    /// Whether this save made a Fork.
    pub forked: bool,
    /// Where a `map.ron` that was already there, and that this editor hadn't read, was kept.
    pub backup: Option<PathBuf>,
}

/// A Map File open in the editor.
pub struct Document {
    map: MapFile,
    /// The Map as it was opened or last saved.
    saved: MapFile,
    /// The folder it was opened from or last saved to, where its assets are.
    dir: PathBuf,
    source: MapSource,
    /// The `map.ron` this session last read from or wrote to `dir`.
    on_disk: Option<Vec<u8>>,
    undo: Vec<MapFile>,
    redo: Vec<MapFile>,
    /// The Map as it was before the step being made now, such as a drag.
    pending: Option<MapFile>,
    /// Goes up with every change to `map`, so whatever draws or checks it knows to look again.
    revision: u64,
}

impl Document {
    /// Opens the Map File in `dir`.
    pub fn open(dir: &Path, source: MapSource) -> Result<Self, MapFileError> {
        let loaded = load::load_dir(dir, source)?;
        Ok(Self {
            map: loaded.map.clone(),
            saved: loaded.map,
            dir: loaded.dir,
            source,
            on_disk: vfs::read(&dir.join(MAP_RON)).ok(),
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
            revision: 1,
        })
    }

    pub fn map(&self) -> &MapFile {
        &self.map
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    #[cfg(test)]
    pub fn source(&self) -> MapSource {
        self.source
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether there is anything to save.
    pub fn dirty(&self) -> bool {
        self.map != self.saved
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || self.pending.as_ref().is_some_and(|before| *before != self.map)
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Starts a step, if none is under way: every `change` until `commit` is undone together.
    pub fn begin(&mut self) {
        if self.pending.is_none() {
            self.pending = Some(self.map.clone());
        }
    }

    /// The Map as it was before the step under way, or as it is.
    pub fn before(&self) -> &MapFile {
        self.pending.as_ref().unwrap_or(&self.map)
    }

    /// Replaces the Map as part of the step under way, starting one if need be.
    pub fn replace(&mut self, map: MapFile) {
        if map != self.map {
            self.begin();
            self.map = map;
            self.revision += 1;
        }
    }

    /// Ends the step under way. A step that changed nothing leaves no trace.
    pub fn commit(&mut self) {
        let Some(before) = self.pending.take() else { return };
        if before == self.map {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > MOST_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// One whole edit: one step of undo.
    pub fn edit<T>(&mut self, change: impl FnOnce(&mut MapFile) -> T) -> T {
        self.commit();
        let mut map = self.map.clone();
        let out = change(&mut map);
        self.replace(map);
        self.commit();
        out
    }

    pub fn undo(&mut self) -> bool {
        self.commit();
        let Some(before) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.map, before));
        self.revision += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.commit();
        let Some(after) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.map, after));
        self.revision += 1;
        true
    }

    /// Makes the PNG `png` the Map's thumbnail: it is kept as a texture asset in the Map's folder
    /// (so only a Map that has been saved as the Player's can have one) and named by `thumbnail`.
    /// The picture it replaces is let go of unless something else of the Map uses it. One step of
    /// undo.
    pub fn set_thumbnail(&mut self, png: &[u8]) -> Result<(), SaveError> {
        if self.source != MapSource::Player {
            return Err(SaveError::NoFolderOfYours);
        }
        let asset = load::store_asset(&self.dir, AssetKind::Texture, "png", png)?;
        self.edit(|map| {
            if let Some(old) = map.thumbnail.take() {
                // Its hash is in `assets` once, and again wherever else the Map names it.
                let uses = ron::ser::to_string(&*map).map_or(2, |text| text.matches(old.as_str()).count());
                if uses <= 1 {
                    map.assets.retain(|known| known.hash != old);
                }
            }
            if !map.assets.contains(&asset) {
                map.assets.push(asset.clone());
            }
            map.thumbnail = Some(asset.hash);
        });
        Ok(())
    }

    /// The folder the Map's assets are imported into: its own under `save_dir`. A Map that came
    /// from elsewhere (a Shipped or a received one) gets one by being saved first, which Forks it
    /// if it isn't `name`'s, so an import never writes anywhere but the Player's own Maps.
    pub fn assets_home(&mut self, name: &str, save_dir: Option<&Path>) -> Result<PathBuf, SaveError> {
        self.commit();
        if self.source != MapSource::Player {
            self.write(name, save_dir)?;
        }
        Ok(self.dir.clone())
    }

    /// Whether the Map is `name`'s own, so editing it is not Forking it.
    pub fn is_mine(&self, name: &str) -> bool {
        self.map.creator == name
    }

    /// The Map as it would be saved by `name`: as it is if it's theirs, otherwise a Fork of it,
    /// which keeps the Map id, takes their Name as creator and adds the Map it came from to the
    /// Lineage.
    pub fn as_mine(&self, name: &str) -> MapFile {
        let mut map = self.map.clone();
        if !self.is_mine(name) {
            map.lineage.push(LineageEntry { id: self.saved.id, creator: self.saved.creator.clone(), name: self.saved.name.clone() });
            map.creator = name.to_string();
        }
        map
    }

    /// Saves into `name`'s own Maps folder under `save_dir`, Forking a Map that isn't theirs. The
    /// folder it was opened from is never written to unless it is that one. Saving is always
    /// allowed, whatever validation says of the Map.
    pub fn save(&mut self, name: &str, save_dir: Option<&Path>) -> Result<Saved, SaveError> {
        self.commit();
        if !name.trim().is_empty() && !self.is_mine(name) && !self.dirty() {
            return Err(SaveError::NothingToFork);
        }
        self.write(name, save_dir)
    }

    /// Forks a Map that isn't `name`'s into their Maps folder as it stands, changed or not: what
    /// the Map Editor's menu does when asked to Fork.
    pub fn fork(&mut self, name: &str, save_dir: Option<&Path>) -> Result<Saved, SaveError> {
        self.commit();
        if self.is_mine(name) {
            return Err(SaveError::NothingToFork);
        }
        self.write(name, save_dir)
    }

    fn write(&mut self, name: &str, save_dir: Option<&Path>) -> Result<Saved, SaveError> {
        if name.trim().is_empty() {
            return Err(SaveError::NoName);
        }
        let save_dir = save_dir.ok_or(SaveError::NoSaveDir)?;
        let forked = !self.is_mine(name);
        let map = self.as_mine(name);
        load::check(&map)?;
        let dir = load::player_map_dir(save_dir, map.id);
        let io = |what: String| move |source| SaveError::Io { what, source };

        // A Map already filed there that isn't the one being edited (an earlier Fork of the same
        // Map, or one from before a change of Name), or that this save Forks, is kept beside the
        // new one.
        let there = vfs::read(&dir.join(MAP_RON)).ok();
        let known = dir == self.dir && there == self.on_disk && !forked;
        let backup = match &there {
            Some(bytes) if !known => {
                let path = library::backup_path(&dir);
                vfs::write(&path, bytes).map_err(io(format!("keep a copy of the Map already in {}", dir.display())))?;
                Some(path)
            }
            _ => None,
        };

        if dir != self.dir {
            for asset in &map.assets {
                let from = self.dir.join(ASSETS_DIR).join(asset.file_name());
                let bytes = vfs::read(&from).map_err(io(format!("read the asset {}", from.display())))?;
                load::store_asset(&dir, asset.kind, &asset.ext, &bytes)?;
            }
        }
        load::store(&dir, &map)?;

        // Who the Map is by is not an edit: undo never gives it back to its parent's creator.
        for old in self.undo.iter_mut().chain(&mut self.redo) {
            old.creator.clone_from(&map.creator);
            old.lineage.clone_from(&map.lineage);
        }
        self.on_disk = vfs::read(&dir.join(MAP_RON)).ok();
        self.saved = map.clone();
        self.map = map;
        self.dir.clone_from(&dir);
        self.source = MapSource::Player;
        self.revision += 1;
        Ok(Saved { dir, forked, backup })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;
    use crate::editor::catalogue::{self, Entry};
    use crate::editor::item::Item;
    use crate::editor::ops;
    use crate::maps::geometry::Geometry;
    use crate::maps::map::PropKind;
    use crate::maps::validate::MachineList;
    use crate::storage::records::SHIPPED_CREATOR;
    use crate::storage::save::tests::TempDir;
    use bevy::prelude::*;
    use std::f32::consts::FRAC_PI_2;

    pub(crate) fn greybox_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/greybox")
    }

    pub(crate) fn greybox() -> Document {
        Document::open(&greybox_dir(), MapSource::Shipped).unwrap()
    }

    /// Ana's own copy of the Greybox, filed as hers under `save`.
    fn anas(save: &Path) -> Document {
        let mut map = greybox().map.clone();
        map.creator = "Ana".into();
        map.name = "Keep".into();
        let dir = load::player_map_dir(save, map.id);
        load::store(&dir, &map).unwrap();
        Document::open(&dir, MapSource::Player).unwrap()
    }

    fn nudge(doc: &mut Document) {
        doc.edit(|map| ops::translate(map, Item::Prop(0), Vec3::new(1.0, 0.0, 0.0)));
    }

    #[test]
    fn undo_reverts_each_kind_of_edit() {
        type Edit = (&'static str, Box<dyn Fn(&mut MapFile)>);
        let moved = |item: Item| -> Box<dyn Fn(&mut MapFile)> { Box::new(move |map| ops::translate(map, item, Vec3::new(0.5, 0.0, -0.5))) };
        let turned = |item: Item| -> Box<dyn Fn(&mut MapFile)> { Box::new(move |map| ops::rotate(map, item, FRAC_PI_2)) };
        let sized = |item: Item| -> Box<dyn Fn(&mut MapFile)> { Box::new(move |map| ops::scale(map, item, Vec3::new(1.5, 1.25, 1.5))) };
        let gone = |item: Item| -> Box<dyn Fn(&mut MapFile)> { Box::new(move |map| ops::delete(map, item)) };
        let put = |entry: Entry, at: Vec3| -> Box<dyn Fn(&mut MapFile)> {
            Box::new(move |map| {
                let geometry = Geometry::new(map);
                catalogue::place(map, &geometry, entry, at, None, 0.25).unwrap_or_else(|why| panic!("{entry:?}: {why}"));
            })
        };
        let yard = Vec3::new(2.0, 0.0, 3.0);
        let perk = Item::Machine(MachineList::PerkMachine, 0);
        let mut edits: Vec<Edit> = vec![
            ("move a Prop", moved(Item::Prop(0))),
            ("move a lamp", moved(Item::Lamp(0))),
            ("move a Spawn Point", moved(Item::SpawnPoint(0))),
            ("move a Seat", moved(Item::Seat(0))),
            ("move a Wall", moved(Item::Wall(0))),
            ("move a window", moved(Item::Window(0))),
            ("move a Door", moved(Item::Door(0))),
            ("move a Zone", moved(Item::Zone(0))),
            ("move a Perk Machine", moved(perk)),
            ("move a Wall Weapon", moved(Item::Machine(MachineList::WallWeapon, 0))),
            ("move a Trap", moved(Item::Machine(MachineList::Trap, 0))),
            ("move the Mainframe", moved(Item::Mainframe)),
            ("turn a Prop", turned(Item::Prop(0))),
            ("turn a Perk Machine", turned(perk)),
            ("flip a window", turned(Item::Window(0))),
            ("turn a Zone", turned(Item::Zone(0))),
            ("scale a Prop", sized(Item::Prop(0))),
            ("scale a Wall", sized(Item::Wall(0))),
            ("scale a Zone", sized(Item::Zone(0))),
            ("delete a Prop", gone(Item::Prop(0))),
            ("delete a Wall and what is on it", gone(Item::Wall(0))),
            ("delete a Zone", gone(Item::Zone(1))),
            ("delete the Power Switch", gone(Item::Machine(MachineList::PowerSwitch, 0))),
            ("set a Door's cost", Box::new(|map| map.doors[0].cost += 250)),
            ("place a Prop", put(Entry::Prop(PropKind::Crate), yard)),
            ("place an Infill", put(Entry::Infill, yard)),
            ("place a lamp", put(Entry::Lamp, yard)),
            ("place a Box Location", put(Entry::BoxLocation, yard)),
            ("move Pack-a-Punch from the catalogue", put(Entry::PackAPunch, yard)),
        ];
        for entry in catalogue::spawn_entries() {
            edits.push(("place a Spawn Point", put(entry, yard)));
        }

        let mut doc = greybox();
        let original = doc.map.clone();
        let mut after = Vec::new();
        for (what, edit) in &edits {
            let before = doc.map.clone();
            doc.edit(|map| edit(map));
            assert_ne!(doc.map, before, "{what} changes the Map");
            // Alone, it undoes and redoes.
            let changed = doc.map.clone();
            assert!(doc.undo(), "{what}");
            assert_eq!(doc.map, before, "undoing: {what}");
            assert!(doc.redo(), "{what}");
            assert_eq!(doc.map, changed, "redoing: {what}");
            assert!(doc.undo());
            after.push(changed);
            // And on a fresh copy again, so one edit never depends on another's.
            assert_eq!(doc.map, original, "{what}");
        }
        // A whole stack of them comes off in order.
        let mut stack = vec![doc.map.clone()];
        for (_, edit) in edits.iter().take(6) {
            doc.edit(|map| edit(map));
            stack.push(doc.map.clone());
        }
        for expected in stack.iter().rev().skip(1) {
            assert!(doc.undo());
            assert_eq!(doc.map, *expected);
        }
        assert!(!doc.dirty());
    }

    #[test]
    fn a_drag_is_one_step_and_a_step_that_changes_nothing_is_none() {
        let mut doc = greybox();
        let original = doc.map.clone();
        doc.begin();
        for step in 1..=5 {
            let mut map = doc.before().clone();
            ops::translate(&mut map, Item::Prop(0), Vec3::X * step as f32 * 0.25);
            doc.replace(map);
        }
        doc.commit();
        assert_eq!(doc.map.props[0].at.at[0], original.props[0].at.at[0] + 1.25);
        assert!(doc.undo() && !doc.can_undo());
        assert_eq!(doc.map, original);
        doc.edit(|_| ());
        assert!(!doc.can_undo() && doc.can_redo(), "an empty step doesn't lose what could be redone");
    }

    #[test]
    fn editing_someone_elses_map_forks_it() {
        let temp = TempDir::new("editor-fork");
        let shipped = fs::read(greybox_dir().join(MAP_RON)).unwrap();
        let mut doc = greybox();
        assert!(matches!(doc.save("Bo", Some(&temp.0)), Err(SaveError::NothingToFork)), "an unchanged Map isn't Forked");
        assert!(matches!(doc.save("", Some(&temp.0)), Err(SaveError::NoName)));
        let (id, creator) = (doc.map.id, doc.map.creator.clone());
        assert_eq!(creator, SHIPPED_CREATOR);

        nudge(&mut doc);
        let saved = doc.save("Bo", Some(&temp.0)).unwrap();
        assert!(saved.forked && saved.backup.is_none());
        assert_eq!(saved.dir, load::player_map_dir(&temp.0, id));
        assert_eq!(fs::read(greybox_dir().join(MAP_RON)).unwrap(), shipped, "the Shipped file is never written");
        let found = load::load_player_maps(&temp.0);
        let fork = found[0].1.as_ref().unwrap();
        assert_eq!((fork.map.id, fork.map.creator.as_str()), (id, "Bo"), "a Fork keeps the Map id");
        assert!(!doc.dirty() && doc.source() == MapSource::Player);

        // Now it is Bo's, saving it again Forks nothing, and undo doesn't give it back.
        assert!(doc.undo());
        assert_eq!(doc.map.creator, "Bo");
        let again = doc.save("Bo", Some(&temp.0)).unwrap();
        assert!(!again.forked && again.backup.is_none());
        assert_eq!(doc.map.lineage.len(), 1);

        // Another Fork of the Shipped Map would land in the same folder: the first is kept.
        let mut other = greybox();
        nudge(&mut other);
        let first = fs::read(saved.dir.join(MAP_RON)).unwrap();
        let backup = other.save("Bo", Some(&temp.0)).unwrap().backup.expect("the Fork already there is kept");
        assert_eq!(fs::read(backup).unwrap(), first);
    }

    #[test]
    fn fork_appends_the_parent_to_the_lineage() {
        let temp = TempDir::new("editor-lineage");
        let mut doc = anas(&temp.0);
        let id = doc.map.id;
        // Ana editing her own Map Forks nothing.
        nudge(&mut doc);
        assert!(!doc.save("Ana", Some(&temp.0)).unwrap().forked);
        assert!(doc.map.lineage.is_empty());

        let theirs = TempDir::new("editor-lineage-bo");
        nudge(&mut doc);
        // Renamed in the editor before the Fork: the Lineage names the parent as it was.
        doc.edit(|map| map.name = "Fort".into());
        assert!(doc.save("Bo", Some(&theirs.0)).unwrap().forked);
        assert_eq!(doc.map.lineage, vec![LineageEntry { id, creator: "Ana".into(), name: "Keep".into() }]);

        // And a Fork of the Fork keeps every earlier creator, oldest first.
        nudge(&mut doc);
        doc.save("Cy", Some(&theirs.0)).unwrap();
        assert_eq!(doc.map.lineage, vec![
            LineageEntry { id, creator: "Ana".into(), name: "Keep".into() },
            LineageEntry { id, creator: "Bo".into(), name: "Fort".into() },
        ]);
        assert_eq!(doc.map.creator, "Cy");
        assert_eq!(load::load_dir(doc.dir(), MapSource::Player).unwrap().map, doc.map);
    }

    #[test]
    fn a_forks_assets_go_with_it() {
        use crate::storage::map_file::model::AssetKind;
        let temp = TempDir::new("editor-assets");
        let source = temp.0.join("source");
        let mut map = greybox().map.clone();
        map.assets.push(load::store_asset(&source, AssetKind::Sound, "ogg", b"hum").unwrap());
        load::store(&source, &map).unwrap();
        let mut doc = Document::open(&source, MapSource::Cache).unwrap();
        nudge(&mut doc);
        let saved = doc.save("Bo", Some(&temp.0.join("save"))).unwrap();
        assert!(load::load_dir(&saved.dir, MapSource::Player).is_ok());
    }
}

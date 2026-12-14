//! The editor's Assets section: a Player brings their own models, textures and sounds into the
//! Map from files on their machine (never code: see `maps::custom_assets`), and puts them to use.
//!
//! - A model is placed as a Prop, and given a box, a convex hull or no collider.
//! - Textures make a Material Set (a colour map, and perhaps a normal map and an ORM map) that a
//!   Zone's floor wears, a name of hashes like any catalogue material's name.
//! - A sound fills an ambient slot: the bed that loops, or a sting that sounds now and then.
//!
//! An import is refused with its reason when the file is over a cap or isn't what its extension
//! says, and the Map is saved first if it isn't a Player's own yet, so there is a folder to keep
//! the asset in.

#[cfg(not(target_arch = "wasm32"))]
use std::fs::File;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Read;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use bevy::prelude::*;
use bevy_egui::egui;

use crate::audio::cues::FloorFamily;
use crate::maps::custom_assets::{self, Choice};
#[cfg(not(target_arch = "wasm32"))]
use crate::storage::map_file::load::MAX_ASSET_BYTES;
use crate::storage::map_file::model::{AssetKind, AssetRef, MapFile, MaterialSetDef, Placement, Prop};

use super::Editor;
use super::catalogue::Entry;
use super::item::Item;
use super::ops::{snap, tidy};
use crate::maps::geometry::Geometry;

/// How far ahead of the camera, along the ground, a model is put when the camera looks at no ground.
const AHEAD: f32 = 5.0;

#[cfg(not(target_arch = "wasm32"))]
/// The extensions an import takes.
const IMPORTABLE: [&str; 5] = ["gltf", "glb", "png", "ktx2", "ogg"];

#[cfg(not(target_arch = "wasm32"))]
/// What the file browser shows in `dir`: its folders, then the files an import takes, each sorted
/// by name, hidden entries left out. `None` when the folder can't be read.
pub fn browse(dir: &Path) -> Option<(Vec<String>, Vec<String>)> {
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            folders.push(name);
        } else if path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| IMPORTABLE.contains(&ext.to_ascii_lowercase().as_str())) {
            files.push(name);
        }
    }
    folders.sort_by_key(|name| name.to_lowercase());
    files.sort_by_key(|name| name.to_lowercase());
    Some((folders, files))
}

#[cfg(not(target_arch = "wasm32"))]
/// Where the browser opens: the home folder, else the working folder.
fn browse_start() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(not(target_arch = "wasm32"))]
/// What a typed path holds, as `(extension, bytes)`: a plain file within the cap, read no further.
pub fn read_file(typed: &str) -> Result<(String, Vec<u8>), String> {
    let path = Path::new(typed.trim().trim_matches('"'));
    let ext = path.extension().and_then(|ext| ext.to_str()).ok_or("that file has no extension: it should end .gltf, .glb, .png, .ktx2 or .ogg")?.to_string();
    let meta = std::fs::metadata(path).map_err(|error| format!("couldn't open {}: {error}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} isn't a file", path.display()));
    }
    if meta.len() > MAX_ASSET_BYTES {
        return Err(format!("{} is {} bytes, over the cap of {MAX_ASSET_BYTES} for a Map's assets", path.display(), meta.len()));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path).and_then(|file| file.take(MAX_ASSET_BYTES + 1).read_to_end(&mut bytes)).map_err(|error| format!("couldn't read {}: {error}", path.display()))?;
    Ok((ext, bytes))
}

/// Imports the file at `typed` into the open Map, and says what it came to. The Map is saved
/// first if it has no folder of its own (a Map not the Player's is Forked).
#[cfg(not(target_arch = "wasm32"))]
pub fn import(editor: &mut Editor, name: &str, save_dir: Option<&Path>, typed: &str) -> Result<AssetRef, String> {
    let (ext, bytes) = read_file(typed)?;
    import_bytes(editor, name, save_dir, &ext, &bytes)
}

/// Imports a file already read, with the extension it had, into the open Map: the same as
/// [`import`] once the bytes are in hand, which is all a browser's file picker gives.
pub fn import_bytes(editor: &mut Editor, name: &str, save_dir: Option<&Path>, ext: &str, bytes: &[u8]) -> Result<AssetRef, String> {
    let (kind, ext) = custom_assets::kind_of(ext).ok_or_else(|| format!("{ext:?} isn't a model (gltf, glb), texture (png, ktx2), sound (ogg) or Script (lua)"))?;
    // Refused before anything is saved, if it is going to be.
    crate::maps::validate::assets::vet(kind, bytes)?;
    let dir = editor.doc.assets_home(name, save_dir).map_err(|error| error.to_string())?;
    let asset = custom_assets::import(&dir, editor.doc.map(), &ext, bytes)?;
    editor.doc.edit(|map| {
        if !map.assets.contains(&asset) {
            map.assets.push(asset.clone());
        }
    });
    Ok(asset)
}

/// Puts the model `asset` into `map` where the camera looks at the ground, as a Prop solid as a
/// box, and says which. `Err` for a model that can't be read.
pub fn place_model(map: &mut MapFile, dir: &Path, asset: &AssetRef, at: Vec3) -> Result<Item, String> {
    let shape = custom_assets::read(dir, asset).and_then(|bytes| custom_assets::model_shape(&bytes))?;
    let (_, size) = custom_assets::bounds(&shape, 1.0, 0.0);
    map.props.push(Prop { model: asset.hash.clone(), at: Placement { at: at.to_array(), yaw: 0.0 }, scale: 1.0, collider: Some("box".into()), size: Some(size.to_array()) });
    Ok(Item::Prop(map.props.len() - 1))
}

/// Drops the `n`th asset of `map`, a model, at `point` (snapped to `grid`) on a floor, as
/// dragging it from the catalogue does. `Err` if that isn't a model, can't be read, or the spot
/// is in no Zone.
pub fn place_at(map: &mut MapFile, geometry: &Geometry, dir: &Path, n: usize, point: Vec3, grid: f32) -> Result<Item, String> {
    let asset = map.assets.get(n).filter(|asset| asset.kind == AssetKind::Model).cloned().ok_or("that isn't one of the Map's models")?;
    let point = Vec3::new(snap(point.x, grid), tidy(point.y), snap(point.z, grid));
    geometry.zone_at(point + Vec3::Y * 0.1).ok_or("that spot is in no Zone")?;
    place_model(map, dir, &asset, point)
}

/// Gives the custom model Prop `i` the collider `choice` says. The box round it (which path nodes
/// steer clear of) is kept for a box or a hull and dropped for none.
pub fn set_collider(map: &mut MapFile, dir: &Path, i: usize, choice: Choice) -> Result<(), String> {
    let prop = map.props.get(i).ok_or("there is no such Prop")?;
    let asset = custom_assets::model_asset(map, &prop.model).ok_or("that Prop isn't a custom model")?.clone();
    let shape = custom_assets::read(dir, &asset).and_then(|bytes| custom_assets::model_shape(&bytes))?;
    let prop = &mut map.props[i];
    prop.collider = choice.name().map(str::to_string);
    // Its box before its scale and before the Prop's turn: path nodes turn it with the model.
    prop.size = (choice != Choice::None).then(|| custom_assets::bounds(&shape, 1.0, 0.0).1.to_array());
    Ok(())
}

/// The spot on the ground the camera looks at, `level` up, or a few metres ahead of it.
pub fn spot(eye: Vec3, rotation: Quat, level: f32) -> Vec3 {
    let forward = rotation * Vec3::NEG_Z;
    if forward.y < -0.05 {
        let t = (level - eye.y) / forward.y;
        if t > 0.0 && t < 200.0 {
            let hit = eye + forward * t;
            return Vec3::new(hit.x, level, hit.z);
        }
    }
    let flat = Vec3::new(forward.x, 0.0, forward.z).normalize_or(Vec3::NEG_Z);
    let ahead = eye + flat * AHEAD;
    Vec3::new(ahead.x, level, ahead.z)
}

/// What the section keeps between frames.
#[derive(Clone, Default)]
struct Typing {
    #[cfg(not(target_arch = "wasm32"))]
    path: String,
    /// The folder the file browser is open on, when it is open.
    #[cfg(not(target_arch = "wasm32"))]
    browsing: Option<PathBuf>,
    /// The colour, normal and ORM textures chosen for a Material Set, as hashes.
    set: [Option<String>; 3],
}

fn short(hash: &str) -> &str {
    hash.get(..8).unwrap_or(hash)
}

fn kind_label(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Model => "model",
        AssetKind::Texture => "texture",
        AssetKind::Sound => "sound",
        AssetKind::Script => "script",
    }
}

/// A hash is a texture's, or a model's: the name its slot gives it in the Map.
fn name(asset: &AssetRef) -> String {
    format!("{} {}.{}", kind_label(asset.kind), short(&asset.hash), asset.ext)
}

/// The native import controls: a typed path, and a file browser over the folders.
#[cfg(not(target_arch = "wasm32"))]
fn import_ui(ui: &mut egui::Ui, editor: &mut Editor, player: &str, save_dir: Option<&Path>, typing: &mut Typing) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut typing.path).hint_text("path to a file").desired_width(170.0));
        if ui.add_enabled(!typing.path.trim().is_empty(), egui::Button::new("Import")).clicked() {
            match import(editor, player, save_dir, &typing.path) {
                Ok(asset) => {
                    editor.say(format!("Imported the {}.", name(&asset)));
                    typing.path.clear();
                }
                Err(why) => editor.say(format!("Couldn't import that: {why}")),
            }
        }
    });
    if ui.button(if typing.browsing.is_some() { "Close browser" } else { "Browse..." }).clicked() {
        typing.browsing = if typing.browsing.is_some() { None } else { Some(browse_start()) };
    }
    if let Some(folder) = typing.browsing.clone() {
        let mut go = None;
        let mut chosen = None;
        ui.horizontal(|ui| {
            if ui.add_enabled(folder.parent().is_some(), egui::Button::new("Up")).clicked() {
                go = folder.parent().map(Path::to_path_buf);
            }
            ui.weak(folder.display().to_string());
        });
        egui::ScrollArea::vertical().id_salt("import-browser").max_height(180.0).show(ui, |ui| match browse(&folder) {
            Some((folders, files)) => {
                for name in folders {
                    if ui.selectable_label(false, format!("{name}/")).clicked() {
                        go = Some(folder.join(name));
                    }
                }
                for name in files {
                    if ui.selectable_label(false, &name).on_hover_text("Import this file").clicked() {
                        chosen = Some(folder.join(name));
                    }
                }
            }
            None => {
                ui.weak("Couldn't read that folder.");
            }
        });
        if let Some(path) = chosen {
            match import(editor, player, save_dir, &path.to_string_lossy()) {
                Ok(asset) => editor.say(format!("Imported the {}.", name(&asset))),
                Err(why) => editor.say(format!("Couldn't import that: {why}")),
            }
        }
        if let Some(next) = go {
            typing.browsing = Some(next);
        }
    }
}

/// The web import controls: a browser has no folders to browse, so the browser's own file picker
/// brings in an asset or a whole Map file, and a download takes the open Map out.
#[cfg(target_arch = "wasm32")]
fn import_ui(ui: &mut egui::Ui, editor: &mut Editor, player: &str, save_dir: Option<&Path>, _typing: &mut Typing) {
    use super::web_file::{self, Purpose};
    for picked in web_file::take() {
        match picked.purpose {
            Purpose::Asset => {
                let ext = Path::new(&picked.name).extension().and_then(|ext| ext.to_str()).unwrap_or_default().to_string();
                match import_bytes(editor, player, save_dir, &ext, &picked.bytes) {
                    Ok(asset) => editor.say(format!("Imported the {}.", name(&asset))),
                    Err(why) => editor.say(format!("Couldn't import {}: {why}", picked.name)),
                }
            }
            Purpose::MapFile => match crate::storage::map_file::bundle::import(&picked.bytes, save_dir) {
                Ok(dir) => editor.say(format!("Added the Map to your Maps ({}). Open it from the Map list.", dir.display())),
                Err(why) => editor.say(format!("Couldn't add {}: {why}", picked.name)),
            },
        }
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Import a file...").on_hover_text("A model, texture or sound from your computer").clicked() {
            if let Err(why) = web_file::pick(Purpose::Asset, ".gltf,.glb,.png,.ktx2,.ogg") {
                editor.say(format!("Couldn't open the file picker: {why}"));
            }
        }
        if ui.button("Add a Map file...").on_hover_text("A Map you downloaded from here or got from someone").clicked() {
            if let Err(why) = web_file::pick(Purpose::MapFile, ".zombiesmap") {
                editor.say(format!("Couldn't open the file picker: {why}"));
            }
        }
        if ui.button("Download this Map").on_hover_text("The saved version, as one file you can keep, send, or add back").clicked() {
            let result = editor
                .doc
                .assets_home(player, save_dir)
                .map_err(|error| error.to_string())
                .and_then(|dir| crate::storage::map_file::bundle::pack(&dir))
                .and_then(|bundle| web_file::download(&format!("{}.zombiesmap", editor.doc.map().name), &bundle));
            match result {
                Ok(()) => editor.say("Downloaded the Map."),
                Err(why) => editor.say(format!("Couldn't download the Map: {why}")),
            }
        }
    });
}

/// The Assets section of the right-hand panel.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, player: &str, save_dir: Option<&Path>) {
    let id = ui.id().with("editor-assets");
    let mut typing: Typing = ui.data_mut(|data| data.get_temp(id).unwrap_or_default());
    ui.strong("Assets");
    ui.weak("Your own models (.gltf, .glb), textures (.png, .ktx2) and sounds (.ogg), within 64 MB, 20,000 triangles a model and 2048 pixels a texture. Never code.");
    import_ui(ui, editor, player, save_dir, &mut typing);
    let assets = editor.doc.map().assets.clone();
    let dir = editor.doc.dir().to_path_buf();
    let mut remove = None;
    for (n, asset) in assets.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(name(asset));
            match asset.kind {
                AssetKind::Model => {
                    if ui.small_button("Drag in").on_hover_text("Then click on a floor to put it down; shift keeps placing").clicked() {
                        editor.placing = Some(Entry::Model(n));
                        editor.sketch = None;
                        editor.path_tool = None;
                        editor.edge_from = None;
                    }
                    if ui.small_button("Place").clicked() {
                        let fly = editor.camera;
                        let at = spot(fly.at, fly.rotation(), editor.level);
                        let mut map = editor.doc.map().clone();
                        match place_model(&mut map, &dir, asset, at) {
                            Ok(item) => {
                                editor.doc.edit(|doc| *doc = map);
                                editor.selected = Some(item);
                                editor.say("Placed the model.");
                            }
                            Err(why) => editor.say(format!("Couldn't place that: {why}")),
                        }
                    }
                }
                AssetKind::Texture => {
                    for (slot, label) in ["colour", "normal", "ORM"].into_iter().enumerate() {
                        if ui.selectable_label(typing.set[slot].as_deref() == Some(&asset.hash), label).clicked() {
                            typing.set[slot] = if typing.set[slot].as_deref() == Some(&asset.hash) { None } else { Some(asset.hash.clone()) };
                        }
                    }
                }
                AssetKind::Sound => {
                    if ui.small_button("Bed").clicked() {
                        let hash = asset.hash.clone();
                        editor.doc.edit(|map| map.ambient.bed = Some(hash));
                    }
                    if ui.small_button("Sting").clicked() {
                        let hash = asset.hash.clone();
                        editor.doc.edit(|map| {
                            if !map.ambient.stings.contains(&hash) {
                                map.ambient.stings.push(hash);
                            }
                        });
                    }
                }
                // A Map Script runs on its own, in the order the list holds it (ADR 0013).
                AssetKind::Script => {
                    let order = assets[..n].iter().filter(|before| before.kind == AssetKind::Script).count() + 1;
                    ui.label(format!("runs {} when the Run starts", ordinal(order)));
                    // Compiled once per Script, not per frame; a trial Run shows a runtime failure
                    // as the Players see it (`maps::script::notice`).
                    let id = egui::Id::new(("script-check", &asset.hash));
                    let problem: Option<String> = ui.data_mut(|data| {
                        data.get_temp_mut_or_insert_with(id, || {
                            let source = crate::maps::custom_assets::read(&dir, asset);
                            match source {
                                Ok(bytes) => crate::maps::script::check_source("this Script", &bytes).err().map(|why| why.to_string()),
                                Err(why) => Some(format!("can't be read: {why}")),
                            }
                        })
                        .clone()
                    });
                    if let Some(problem) = problem {
                        ui.colored_label(egui::Color32::LIGHT_RED, problem);
                    }
                }
            }
            if ui.small_button("Remove").clicked() {
                remove = Some(n);
            }
        });
    }
    if let Some(n) = remove {
        let gone = assets[n].clone();
        // Entries name assets by place, which shifts.
        if matches!(editor.placing, Some(Entry::Model(_))) {
            editor.placing = None;
        }
        editor.doc.edit(|map| map.assets.retain(|asset| *asset != gone));
        editor.say(format!("Removed the {}: whatever used it is flagged below.", name(&gone)));
    }
    material_set(ui, editor, &typing);
    set_feel(ui, editor);
    ambient(ui, editor);
    custom_prop(ui, editor, &dir);
    ui.data_mut(|data| data.insert_temp(id, typing));
}

/// `1` as "first", and so on, for how the Scripts are ordered.
fn ordinal(n: usize) -> String {
    match n {
        1 => "first".into(),
        2 => "second".into(),
        3 => "third".into(),
        n => format!("{n}th"),
    }
}

/// The Material Set being built: its textures, and the Zone whose floor it goes on.
fn material_set(ui: &mut egui::Ui, editor: &mut Editor, typing: &Typing) {
    let Some(color) = typing.set[0].clone() else {
        if typing.set.iter().any(Option::is_some) {
            ui.weak("A Material Set needs a colour texture.");
        }
        return;
    };
    let name = std::iter::once(color).chain(typing.set[1..].iter().flatten().cloned()).collect::<Vec<_>>().join("+");
    // A normal or ORM map without the one before it can't be told from the other.
    if typing.set[1].is_none() && typing.set[2].is_some() {
        ui.weak("An ORM map goes after a normal map: pick one for the normal too.");
        return;
    }
    let Some(Item::Zone(zone)) = editor.selected else {
        ui.weak("Select a Zone to put this Material Set on its floor.");
        return;
    };
    if ui.button("Use as the selected Zone's floor").clicked() {
        editor.doc.edit(|map| {
            if let Some(zone) = map.zones.get_mut(zone) {
                zone.material = Some(name);
            }
        });
    }
}

/// The tile size and footsteps of the selected Zone's floor, when that is a Material Set of the
/// Map's own textures.
fn set_feel(ui: &mut egui::Ui, editor: &mut Editor) {
    let Some(Item::Zone(zone)) = editor.selected else { return };
    let Some(name) = editor.doc.map().zones.get(zone).and_then(|zone| zone.material.clone()) else { return };
    if crate::maps::map::textures::Material::named(&name).is_some() {
        return;
    }
    let def = editor.doc.map().material_sets.iter().find(|def| def.name == name).cloned();
    let mut tile = def.as_ref().and_then(|def| def.tile).unwrap_or(custom_assets::DEFAULT_TILE);
    let mut family = def.as_ref().and_then(|def| def.footsteps.as_deref()).and_then(FloorFamily::named).unwrap_or(FloorFamily::Concrete);
    let (before_tile, before_family) = (tile, family);
    ui.horizontal(|ui| {
        ui.label("Tile");
        ui.add(egui::DragValue::new(&mut tile).speed(0.05).range(custom_assets::TILE_RANGE.0..=custom_assets::TILE_RANGE.1).suffix(" m"));
        egui::ComboBox::from_label("Footsteps").selected_text(family.name()).show_ui(ui, |ui| {
            for option in FloorFamily::ALL {
                ui.selectable_value(&mut family, option, option.name());
            }
        });
    });
    if tile != before_tile || family != before_family {
        editor.doc.edit(|map| set_set_feel(map, &name, tile, family));
    }
}

/// Records `tile` and `family` for the Material Set `name`.
pub fn set_set_feel(map: &mut MapFile, name: &str, tile: f32, family: FloorFamily) {
    let (tile, footsteps) = ((tile != custom_assets::DEFAULT_TILE).then_some(tile), (family != FloorFamily::Concrete).then(|| family.name().to_string()));
    map.material_sets.retain(|def| def.name != name);
    if tile.is_some() || footsteps.is_some() {
        map.material_sets.push(MaterialSetDef { name: name.to_string(), tile, footsteps });
    }
}

/// The Map's ambient slots, and what fills them.
fn ambient(ui: &mut egui::Ui, editor: &mut Editor) {
    let map = editor.doc.map();
    let (bed, stings) = (map.ambient.bed.clone(), map.ambient.stings.clone());
    if bed.is_none() && stings.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Bed: {}. Stings: {}.", bed.as_deref().map_or("none", short), stings.len()));
        if ui.small_button("Clear sounds").clicked() {
            editor.doc.edit(|map| {
                map.ambient.bed = None;
                map.ambient.stings.clear();
            });
        }
    });
}

/// The collider of the selected custom model.
fn custom_prop(ui: &mut egui::Ui, editor: &mut Editor, dir: &Path) {
    let Some(Item::Prop(i)) = editor.selected else { return };
    let map = editor.doc.map();
    let Some(prop) = map.props.get(i) else { return };
    if custom_assets::model_asset(map, &prop.model).is_none() {
        return;
    }
    let now = Choice::of(prop.collider.as_deref()).unwrap_or(Choice::None);
    ui.horizontal(|ui| {
        ui.label("Collider");
        for (choice, label) in [(Choice::Box, "Box"), (Choice::Hull, "Convex hull"), (Choice::None, "None")] {
            if ui.selectable_label(now == choice, label).clicked() && now != choice {
                let mut map = editor.doc.map().clone();
                match set_collider(&mut map, dir, i, choice) {
                    Ok(()) => editor.doc.edit(|doc| *doc = map),
                    Err(why) => editor.say(format!("Couldn't change that: {why}")),
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;
    use crate::maps::custom_assets::fixtures::{ogg, png, pyramid};
    use crate::storage::save::tests::TempDir;

    fn editor_of() -> Editor {
        let mut doc = greybox();
        doc.edit(|map| map.name = "Mine".into());
        Editor::new(doc)
    }

    fn file(dir: &Path, name: &str, bytes: &[u8]) -> String {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn the_browser_lists_folders_then_importable_files_and_hides_the_rest() {
        let temp = TempDir::new("editor-browse");
        let root = temp.0.as_path();
        std::fs::create_dir(root.join("zeta")).unwrap();
        std::fs::create_dir(root.join(".hidden")).unwrap();
        for name in ["b.GLB", "a.png", "notes.txt", "c.ogg"] {
            std::fs::write(root.join(name), b"x").unwrap();
        }
        let (folders, files) = browse(root).unwrap();
        assert_eq!(folders, ["zeta"]);
        assert_eq!(files, ["a.png", "b.GLB", "c.ogg"]);
        assert!(browse(&root.join("missing")).is_none());
    }

    #[test]
    fn a_model_texture_and_sound_are_imported_and_kept_by_hash() {
        let temp = TempDir::new("editor-import");
        let saves = temp.0.join("saves");
        let mut editor = editor_of();
        let hashes: Vec<String> = [("a.glb", pyramid(2.0, 3.0)), ("b.png", png(64, 64)), ("c.ogg", ogg())]
            .into_iter()
            .map(|(name, bytes)| {
                let typed = file(&temp.0, name, &bytes);
                import(&mut editor, "Ana", Some(&saves), &typed).unwrap().hash
            })
            .collect();
        // The Map was saved to give it a folder, and the files are in it under their hashes.
        let dir = editor.doc.dir().to_path_buf();
        assert!(dir.starts_with(&saves));
        assert_eq!(editor.doc.map().assets.len(), 3);
        for (asset, hash) in editor.doc.map().assets.iter().zip(hashes) {
            assert_eq!(asset.hash, hash);
            assert!(dir.join("assets").join(asset.file_name()).is_file());
        }
        // Too big a texture says so and changes nothing.
        let typed = file(&temp.0, "huge.png", &png(4096, 4096));
        let why = import(&mut editor, "Ana", Some(&saves), &typed).unwrap_err();
        assert!(why.contains("4096"), "{why}");
        assert_eq!(editor.doc.map().assets.len(), 3);
    }

    #[test]
    fn a_custom_model_is_placed_and_given_the_collider_chosen() {
        let temp = TempDir::new("editor-collider");
        let saves = temp.0.join("saves");
        let mut editor = editor_of();
        let typed = file(&temp.0, "pyramid.glb", &pyramid(2.0, 3.0));
        let asset = import(&mut editor, "Ana", Some(&saves), &typed).unwrap();
        let dir = editor.doc.dir().to_path_buf();
        let mut map = editor.doc.map().clone();
        let Ok(Item::Prop(i)) = place_model(&mut map, &dir, &asset, Vec3::new(1.0, 0.0, 2.0)) else { panic!("placed") };
        assert_eq!((map.props[i].collider.as_deref(), map.props[i].size), (Some("box"), Some([2.0, 3.0, 2.0])));
        set_collider(&mut map, &dir, i, Choice::Hull).unwrap();
        assert_eq!(map.props[i].collider.as_deref(), Some("hull"));
        assert!(map.props[i].size.is_some());
        set_collider(&mut map, &dir, i, Choice::None).unwrap();
        assert_eq!((map.props[i].collider.clone(), map.props[i].size), (None, None));
        // A Prop that isn't a custom model has no such choice.
        assert!(set_collider(&mut map, &dir, 0, Choice::Hull).is_err());
    }

    #[test]
    fn a_model_dragged_from_the_catalogue_lands_on_the_floor_it_is_dropped_on() {
        let temp = TempDir::new("editor-drag");
        let saves = temp.0.join("saves");
        let mut editor = editor_of();
        let typed = file(&temp.0, "pyramid.glb", &pyramid(2.0, 3.0));
        import(&mut editor, "Ana", Some(&saves), &typed).unwrap();
        let typed = file(&temp.0, "b.png", &png(64, 64));
        import(&mut editor, "Ana", Some(&saves), &typed).unwrap();
        let dir = editor.doc.dir().to_path_buf();
        let mut map = editor.doc.map().clone();
        let geometry = Geometry::new(&map);
        let before = map.props.len();
        let Ok(Item::Prop(i)) = place_at(&mut map, &geometry, &dir, 0, Vec3::new(1.03, 0.0, 2.0), 0.25) else { panic!("placed") };
        assert_eq!((i, map.props.len()), (before, before + 1));
        assert_eq!(map.props[i].at.at, [1.0, 0.0, 2.0]);
        // A texture isn't a model, an index past the end is nothing, and a spot outside is refused.
        assert!(place_at(&mut map, &geometry, &dir, 1, Vec3::ZERO, 0.25).is_err());
        assert!(place_at(&mut map, &geometry, &dir, 9, Vec3::ZERO, 0.25).is_err());
        assert!(place_at(&mut map, &geometry, &dir, 0, Vec3::new(5000.0, 0.0, 5000.0), 0.25).is_err());
        assert_eq!(map.props.len(), before + 1);
    }

    #[test]
    fn a_file_that_is_missing_or_too_big_is_refused_before_it_is_read() {
        assert!(read_file("/nonexistent/file.png").is_err());
        assert!(read_file("/tmp").is_err());
        assert!(read_file("noextension").is_err());
    }

    #[test]
    fn the_spot_is_where_the_camera_looks_on_the_ground() {
        let down = Quat::from_euler(EulerRot::YXZ, 0.0, -std::f32::consts::FRAC_PI_4, 0.0);
        let at = spot(Vec3::new(0.0, 4.0, 0.0), down, 0.0);
        assert!((at - Vec3::new(0.0, 0.0, -4.0)).length() < 1e-4, "{at}");
        // Level, it is a few metres ahead.
        let at = spot(Vec3::new(0.0, 4.0, 0.0), Quat::IDENTITY, 0.0);
        assert!((at - Vec3::new(0.0, 0.0, -AHEAD)).length() < 1e-4, "{at}");
    }

    #[test]
    fn a_sets_tile_and_footsteps_are_kept_and_the_defaults_are_not_written() {
        let mut map = greybox().map().clone();
        set_set_feel(&mut map, "abc", 1.5, FloorFamily::Dirt);
        assert_eq!(map.material_sets, vec![MaterialSetDef { name: "abc".into(), tile: Some(1.5), footsteps: Some("dirt".into()) }]);
        set_set_feel(&mut map, "abc", 3.0, FloorFamily::Concrete);
        assert_eq!(map.material_sets[0].footsteps, None);
        set_set_feel(&mut map, "abc", custom_assets::DEFAULT_TILE, FloorFamily::Concrete);
        assert!(map.material_sets.is_empty());
    }
}

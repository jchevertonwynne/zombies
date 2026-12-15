//! Custom assets in a Map File (ADR 0011): a Player's own glTF/GLB models, PNG/KTX2 textures and
//! OGG sounds, never code, kept by content hash in the Map's `assets/`.
//!
//! Every file is untrusted, whether the Player imports it or the Host sends it. It is held to the
//! caps (64 MB for the Map, a triangle cap for each model, 2048 across for each texture) when it
//! is imported and again whenever the Map is loaded (`validate`), only its header is read for a
//! texture, a model is only ever parsed as JSON and the numbers it holds, and no name in any file
//! becomes a path: the game finds an asset by its hash, in a table made when the Map was loaded
//! (see [`register`]), and the Bevy asset source `map://` reads only from that table, checking
//! the bytes against the hash as it does.
//!
//! A custom model is given a collider in the editor: a box, a convex hull or none. The collider
//! is worked out from the model's own vertices, here, the same on every machine.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use bevy::asset::io::{AssetReader, AssetReaderError, AssetSourceBuilder, PathStream, VecReader};
use bevy::prelude::*;
use serde_json::Value;

use crate::audio::cues::FloorFamily;
use crate::maps::validate::assets::{chunks, data_uri, index, list, vet};
use crate::maps::zone::ZoneId;
use crate::storage::map_file::MapHash;
use crate::storage::vfs;
use crate::storage::map_file::load::{self, ASSETS_DIR, MAX_ASSET_BYTES};
use crate::storage::map_file::model::{AssetKind, AssetRef, MapFile};

/// The name of the Bevy asset source that reads custom assets: `map://<hash>.<ext>`.
pub const SOURCE: &str = "map";
/// How many points of a model are looked at: more is refused, as is anything that isn't a finite
/// number within [`FAR`].
const MOST_POINTS: usize = 600_000;
/// A model is no further than this from its own origin, in either direction on any axis.
const FAR: f32 = 10_000.0;
/// How many nodes of a model are walked, and how deep.
const MOST_NODES: usize = 20_000;
const MOST_DEPTH: usize = 64;
/// How many points a convex hull is built from.
const HULL_POINTS: usize = 256;
/// The thinnest a box collider is on any axis.
const THIN: f32 = 0.02;

/// How many Material Sets of custom textures can be picked in one launch of the game.
pub const MOST_SETS: usize = 128;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

// ---- importing ----

/// The kind of asset a file with this extension is, and the extension as it is kept.
pub fn kind_of(ext: &str) -> Option<(AssetKind, String)> {
    let ext = ext.to_ascii_lowercase();
    [AssetKind::Model, AssetKind::Texture, AssetKind::Sound, AssetKind::Script].into_iter().find(|kind| kind.extensions().contains(&ext.as_str())).map(|kind| (kind, ext))
}

/// How many bytes `map`'s assets come to in `dir`.
fn held(dir: &Path, map: &MapFile) -> u64 {
    map.assets.iter().filter_map(|asset| vfs::file_len(&dir.join(ASSETS_DIR).join(asset.file_name())).ok()).sum()
}

/// Imports a file into the Map whose folder is `dir`: the asset is checked (its caps and that it
/// is what its extension says), kept in `dir/assets` under its hash, and returned, ready for the
/// caller to add to `map.assets`. The reason it can't be, otherwise. Nothing is written for a
/// file that is refused.
pub fn import(dir: &Path, map: &MapFile, ext: &str, bytes: &[u8]) -> Result<AssetRef, String> {
    let (kind, ext) = kind_of(ext).ok_or_else(|| format!("{ext:?} isn't a model (gltf, glb), texture (png, ktx2), sound (ogg) or Script (lua)"))?;
    if bytes.len() as u64 > MAX_ASSET_BYTES {
        return Err(too_big(bytes.len() as u64));
    }
    vet(kind, bytes)?;
    let hash = MapHash::of_bytes(bytes).to_string();
    if let Some(already) = map.assets.iter().find(|asset| asset.hash == hash && asset.kind == kind && asset.ext == ext) {
        return Ok(already.clone());
    }
    let total = held(dir, map) + bytes.len() as u64;
    if total > MAX_ASSET_BYTES {
        return Err(too_big(total));
    }
    load::store_asset(dir, kind, &ext, bytes).map_err(|error| error.to_string())
}

fn too_big(size: u64) -> String {
    format!("the Map's assets would be {size} bytes, over the cap of {MAX_ASSET_BYTES}")
}

/// Reads at most `MAX_ASSET_BYTES` of the asset's file in `dir`, if it is a plain file there.
pub fn read(dir: &Path, asset: &AssetRef) -> Result<Vec<u8>, String> {
    if !MapHash::is_hex(&asset.hash) || !asset.kind.extensions().contains(&asset.ext.as_str()) {
        return Err("the asset's name isn't a hash and an extension".into());
    }
    let path = dir.join(ASSETS_DIR).join(asset.file_name());
    let len = vfs::file_len(&path).map_err(|error| error.to_string())?;
    if len > MAX_ASSET_BYTES {
        return Err("the asset isn't a plain file within the cap".into());
    }
    let mut bytes = Vec::with_capacity(len as usize);
    vfs::open(&path).and_then(|file| file.take(MAX_ASSET_BYTES).read_to_end(&mut bytes)).map_err(|error| error.to_string())?;
    Ok(bytes)
}

// ---- finding assets ----

/// Where each asset of the Maps loaded so far is, by its file name (hash and extension). An asset
/// is its content, so two Maps that hold the same file hold the same entry.
static FILES: LazyLock<Mutex<HashMap<String, PathBuf>>> = LazyLock::new(Mutex::default);

/// Makes the assets of `assets`, in `dir`, readable through `map://`.
pub fn register(dir: &Path, assets: &[AssetRef]) {
    let mut files = locked(&FILES);
    for asset in assets {
        if MapHash::is_hex(&asset.hash) && asset.kind.extensions().contains(&asset.ext.as_str()) {
            files.insert(asset.file_name(), dir.join(ASSETS_DIR).join(asset.file_name()));
        }
    }
}

/// The asset path (as Bevy names it) of `asset`.
pub fn path_of(asset: &AssetRef) -> String {
    format!("{SOURCE}://{}", asset.file_name())
}

/// Whether the asset at `path`, which starts `map://`, is one a loaded Map holds.
pub fn is_registered(path: &str) -> bool {
    path.strip_prefix("map://").is_some_and(|name| locked(&FILES).contains_key(name))
}

/// The Bevy asset source behind `map://`: reads only what [`register`] was given, and only if
/// the bytes are still what their name says.
struct Customs;

impl Customs {
    fn bytes(path: &Path) -> Result<Vec<u8>, AssetReaderError> {
        let missing = || AssetReaderError::NotFound(path.to_path_buf());
        // One plain name, and one that was registered: nothing here is a path to follow.
        let name = path.to_str().filter(|name| !name.contains(['/', '\\'])).ok_or_else(missing)?;
        let file = locked(&FILES).get(name).cloned().ok_or_else(missing)?;
        if vfs::file_len(&file).map_or(true, |len| len > MAX_ASSET_BYTES) {
            return Err(missing());
        }
        let bytes = vfs::read(&file).map_err(|error| AssetReaderError::Io(error.into()))?;
        let hash = name.split('.').next().unwrap_or_default();
        if MapHash::of_bytes(&bytes).to_string() != hash {
            return Err(missing());
        }
        Ok(bytes)
    }
}

impl AssetReader for Customs {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl bevy::asset::io::Reader + 'a, AssetReaderError> {
        Self::bytes(path).map(VecReader::new)
    }

    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl bevy::asset::io::Reader + 'a, AssetReaderError> {
        // An asset has no settings of its own: the loader's defaults are used.
        Err::<VecReader, _>(AssetReaderError::NotFound(path.to_path_buf()))
    }

    async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
        Err(AssetReaderError::NotFound(path.to_path_buf()))
    }

    async fn is_directory<'a>(&'a self, _path: &'a Path) -> Result<bool, AssetReaderError> {
        Ok(false)
    }
}

/// Registers `map://`, which must be done before the asset plugin is added.
pub fn register_source(app: &mut App) {
    use bevy::asset::AssetApp;
    app.register_asset_source(SOURCE, AssetSourceBuilder::new(|| Box::new(Customs)));
}

// ---- a model's shape ----

/// What a model's vertices come to, in its own units, with its transforms applied.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelShape {
    pub min: Vec3,
    pub max: Vec3,
    pub points: Vec<Vec3>,
}

/// What a glTF accessor of positions holds: its points. Only FLOAT VEC3s are positions.
fn positions(gltf: &Value, buffers: &[Cow<[u8]>], accessor: usize) -> Result<Vec<Vec3>, String> {
    let bad = || "the model has positions it can't read".to_string();
    let accessor = list(gltf, "accessors").get(accessor).ok_or_else(bad)?;
    if accessor["componentType"].as_u64() != Some(5126) || accessor["type"].as_str() != Some("VEC3") {
        return Err(bad());
    }
    let count = index(&accessor["count"]).ok_or_else(bad)?;
    if count > MOST_POINTS {
        return Err("the model has too many vertices to look at".into());
    }
    let view = index(&accessor["bufferView"]).and_then(|i| list(gltf, "bufferViews").get(i)).ok_or_else(bad)?;
    let buffer = index(&view["buffer"]).and_then(|i| buffers.get(i)).ok_or_else(bad)?;
    let start = index(&view["byteOffset"]).unwrap_or(0).checked_add(index(&accessor["byteOffset"]).unwrap_or(0)).ok_or_else(bad)?;
    let stride = index(&view["byteStride"]).filter(|&stride| stride != 0).unwrap_or(12);
    if stride < 12 {
        return Err(bad());
    }
    let mut out = Vec::with_capacity(count);
    for n in 0..count {
        let at = n.checked_mul(stride).and_then(|offset| start.checked_add(offset)).ok_or_else(bad)?;
        let bytes = buffer.get(at..at.checked_add(12).ok_or_else(bad)?).ok_or_else(bad)?;
        let word = |i: usize| f32::from_le_bytes([bytes[i * 4], bytes[i * 4 + 1], bytes[i * 4 + 2], bytes[i * 4 + 3]]);
        let point = Vec3::new(word(0), word(1), word(2));
        if !point.is_finite() || point.abs().max_element() > FAR {
            return Err("the model has a vertex that is out of range".into());
        }
        out.push(point);
    }
    Ok(out)
}

fn numbers<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let array = value.as_array().filter(|array| array.len() == N)?;
    let mut out = [0.0; N];
    for (slot, number) in out.iter_mut().zip(array) {
        *slot = number.as_f64()? as f32;
    }
    Some(out)
}

/// A node's own transform.
fn local(node: &Value) -> Mat4 {
    if let Some(matrix) = numbers::<16>(&node["matrix"]) {
        return Mat4::from_cols_array(&matrix);
    }
    let translation = numbers::<3>(&node["translation"]).map_or(Vec3::ZERO, Vec3::from);
    let rotation = numbers::<4>(&node["rotation"]).map_or(Quat::IDENTITY, |q| Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize());
    let scale = numbers::<3>(&node["scale"]).map_or(Vec3::ONE, Vec3::from);
    Mat4::from_scale_rotation_translation(scale, rotation, translation)
}

struct Walk<'a> {
    gltf: &'a Value,
    buffers: Vec<Cow<'a, [u8]>>,
    points: Vec<Vec3>,
    visited: usize,
}

impl Walk<'_> {
    fn node(&mut self, at: usize, above: Mat4, depth: usize) -> Result<(), String> {
        self.visited += 1;
        if self.visited > MOST_NODES || depth > MOST_DEPTH {
            return Err("the model has too many nodes".into());
        }
        let gltf = self.gltf;
        let node = list(gltf, "nodes").get(at).ok_or("the model names a node that isn't there")?;
        let here = above * local(node);
        if let Some(mesh) = index(&node["mesh"]) {
            let mesh = list(gltf, "meshes").get(mesh).ok_or("the model names a mesh that isn't there")?;
            for primitive in list(mesh, "primitives") {
                // Triangles only: points and lines have nothing to stand behind.
                if !matches!(primitive["mode"].as_u64().unwrap_or(4), 4..=6) {
                    continue;
                }
                let Some(accessor) = index(&primitive["attributes"]["POSITION"]) else { continue };
                for point in positions(gltf, &self.buffers, accessor)? {
                    if self.points.len() >= MOST_POINTS {
                        return Err("the model has too many vertices to look at".into());
                    }
                    self.points.push(here.transform_point3(point));
                }
            }
        }
        for child in list(node, "children") {
            self.node(index(child).ok_or("the model names a node that isn't there")?, here, depth + 1)?;
        }
        Ok(())
    }
}

/// The vertices of the model `bytes` (a glTF or GLB) draws in its default scene.
pub fn model_shape(bytes: &[u8]) -> Result<ModelShape, String> {
    const NOT: &str = "the model isn't a glTF or GLB";
    let (json, bin) = chunks(bytes).ok_or(NOT)?;
    let gltf: Value = serde_json::from_slice(json).map_err(|_| NOT)?;
    let mut buffers: Vec<Cow<[u8]>> = Vec::new();
    for buffer in list(&gltf, "buffers") {
        buffers.push(match buffer["uri"].as_str() {
            Some(uri) => Cow::Owned(data_uri(uri).ok_or("the model names a file outside the Map")?),
            None => Cow::Borrowed(bin),
        });
    }
    let mut walk = Walk { gltf: &gltf, buffers, points: Vec::new(), visited: 0 };
    let scenes = list(&gltf, "scenes");
    let scene = scenes.get(index(&gltf["scene"]).unwrap_or(0));
    match scene {
        Some(scene) => {
            for root in list(scene, "nodes") {
                walk.node(index(root).ok_or(NOT)?, Mat4::IDENTITY, 0)?;
            }
        }
        // No scene: every node that nothing is a child of.
        None => {
            let nodes = list(&gltf, "nodes");
            let children: Vec<usize> = nodes.iter().flat_map(|node| list(node, "children")).filter_map(index).collect();
            for root in (0..nodes.len()).filter(|n| !children.contains(n)) {
                walk.node(root, Mat4::IDENTITY, 0)?;
            }
        }
    }
    let points = walk.points;
    let first = *points.first().ok_or("the model has nothing to draw")?;
    let (min, max) = points.iter().fold((first, first), |(min, max), &point| (min.min(point), max.max(point)));
    Ok(ModelShape { min, max, points })
}

// ---- colliders ----

/// What a custom model is solid as, chosen in the editor. Never an arbitrary mesh collider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Box,
    Hull,
    None,
}

impl Choice {
    /// What a Prop's `collider` says.
    pub fn of(collider: Option<&str>) -> Option<Self> {
        match collider {
            Some("box") => Some(Choice::Box),
            Some("hull") => Some(Choice::Hull),
            None | Some("none") => Some(Choice::None),
            Some(_) => None,
        }
    }

    pub fn name(self) -> Option<&'static str> {
        match self {
            Choice::Box => Some("box"),
            Choice::Hull => Some("hull"),
            Choice::None => None,
        }
    }
}

/// What a placed custom model is solid as, in the world's axes, relative to where it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Solid {
    None,
    /// The box that holds it, turned to the world's axes however the model is turned.
    Box { centre: Vec3, size: Vec3 },
    /// The convex hull of (a share of) its vertices.
    Hull(&'static [Vec3]),
}

/// The points of `shape` as placed: scaled, then turned `yaw` about Y.
fn placed(shape: &ModelShape, scale: f32, yaw: f32) -> impl Iterator<Item = Vec3> + '_ {
    let turn = Quat::from_rotation_y(yaw);
    shape.points.iter().map(move |&point| turn * (point * scale))
}

/// The box that holds `shape` once it is `scale`d and turned, as its middle and size.
pub fn bounds(shape: &ModelShape, scale: f32, yaw: f32) -> (Vec3, Vec3) {
    let mut points = placed(shape, scale, yaw);
    let first = points.next().unwrap_or(Vec3::ZERO);
    let (min, max) = points.fold((first, first), |(min, max), point| (min.min(point), max.max(point)));
    ((min + max) / 2.0, (max - min).max(Vec3::splat(THIN)))
}

/// A share of `points` the hull is built from: every `n`th, and the extreme in each direction,
/// so the same points are picked on every machine.
fn thinned(points: Vec<Vec3>) -> Vec<Vec3> {
    if points.len() <= HULL_POINTS {
        return points;
    }
    let stride = points.len().div_ceil(HULL_POINTS - 26);
    let mut picked: Vec<Vec3> = points.iter().copied().step_by(stride).collect();
    for x in [-1.0f32, 0.0, 1.0] {
        for y in [-1.0f32, 0.0, 1.0] {
            for z in [-1.0f32, 0.0, 1.0] {
                let direction = Vec3::new(x, y, z);
                if direction != Vec3::ZERO && let Some(far) = points.iter().copied().max_by(|a, b| a.dot(direction).total_cmp(&b.dot(direction))) {
                    picked.push(far);
                }
            }
        }
    }
    picked
}

/// What `shape` is solid as when `choice` says so, `scale`d and turned `yaw`.
pub fn solid(shape: &ModelShape, choice: Choice, scale: f32, yaw: f32) -> Solid {
    match choice {
        Choice::None => Solid::None,
        Choice::Box => {
            let (centre, size) = bounds(shape, scale, yaw);
            Solid::Box { centre, size }
        }
        Choice::Hull => Solid::Hull(Box::leak(thinned(placed(shape, scale, yaw).collect()).into_boxed_slice())),
    }
}

impl Solid {
    /// The collider, and where its middle is from the model's origin. `None` for no collider, or a
    /// hull that is flat (which no solid is).
    pub fn collider(&self) -> Option<(avian3d::prelude::Collider, Vec3)> {
        use avian3d::prelude::Collider;
        match *self {
            Solid::None => None,
            Solid::Box { centre, size } => Some((Collider::cuboid(size.x, size.y, size.z), centre)),
            Solid::Hull(points) => Collider::convex_hull(points).map(|hull| (hull, Vec3::ZERO)),
        }
    }
}

// ---- what a Layout holds ----

/// A custom model placed in a Map, and how it is solid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomProp {
    pub zone: ZoneId,
    /// Where the model's origin stands.
    pub at: Vec3,
    pub yaw: f32,
    pub scale: f32,
    /// The model's asset path (see [`path_of`]).
    pub model: &'static str,
    pub solid: Solid,
}

/// A sound slot: one of the game's sounds, or a custom one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slot {
    Cue(crate::audio::cues::Cue),
    /// A custom sound's asset path.
    Asset(&'static str),
}

/// What a Layout holds of a Map's custom assets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CustomAssets {
    pub props: &'static [CustomProp],
    /// A sound that loops under the whole Map, if it isn't one of the flat beds of its soundscape.
    pub bed: Option<&'static str>,
    /// Sounds that play now and then, from nowhere.
    pub stings: &'static [Slot],
    /// Every sound the Map carries, in the order `assets` lists them: what `game.play_sound` can
    /// name by hash, and what Co-op tells a client by place in this list (ADR 0013).
    pub sounds: &'static [CustomSound],
}

/// One of a Map's own sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomSound {
    pub hash: &'static str,
    /// The asset path (see [`path_of`]).
    pub path: &'static str,
}

/// The model asset of `map` that `name` (a Prop's `model`) names by hash, if it is one.
pub fn model_asset<'a>(map: &'a MapFile, name: &str) -> Option<&'a AssetRef> {
    map.assets.iter().find(|asset| asset.kind == AssetKind::Model && asset.hash == name)
}

/// Whether `name` (a Prop's `model`) names one of the models in `assets`.
pub fn is_custom_model(assets: &[AssetRef], name: &str) -> bool {
    assets.iter().any(|asset| asset.kind == AssetKind::Model && asset.hash == name)
}

/// The asset of `kind` that `name` names by hash, if `map` has one.
pub fn asset_of<'a>(map: &'a MapFile, kind: AssetKind, name: &str) -> Option<&'a AssetRef> {
    map.assets.iter().find(|asset| asset.kind == kind && asset.hash == name)
}

// ---- Material Sets of custom textures ----

/// The textures of a Material Set a Player made: a colour map, and perhaps a normal map and a map
/// of occlusion, roughness and metal (ORM), each a PNG or KTX2 of the Map.
#[derive(Debug, Clone, PartialEq)]
pub struct Set {
    /// How a Zone names it: the hashes, joined with `+`.
    pub name: &'static str,
    pub color: String,
    pub normal: Option<String>,
    pub orm: Option<String>,
    /// How many metres one repeat covers.
    pub tile: f32,
    /// What it sounds like underfoot.
    pub family: FloorFamily,
}

/// How many metres one repeat of a Player's own texture covers, unless its Map says.
pub const DEFAULT_TILE: f32 = 2.0;
/// The smallest and largest tile a Map File may ask for.
pub const TILE_RANGE: (f32, f32) = (0.1, 50.0);

/// What is wrong with the Map's `material_sets`, one line each.
pub fn material_set_problems(map: &MapFile) -> Vec<String> {
    let mut wrong = Vec::new();
    for (i, def) in map.material_sets.iter().enumerate() {
        if map.material_sets[..i].iter().any(|other| other.name == def.name) {
            wrong.push(format!("the Material Set {:?} is described twice", def.name));
        }
        if let Some(tile) = def.tile.filter(|tile| !(TILE_RANGE.0..=TILE_RANGE.1).contains(tile)) {
            wrong.push(format!("the Material Set {:?} has a tile of {tile} m: it must be {} to {} m", def.name, TILE_RANGE.0, TILE_RANGE.1));
        }
        if let Some(family) = def.footsteps.as_deref().filter(|family| FloorFamily::named(family).is_none()) {
            wrong.push(format!("the Material Set {:?} has footsteps of {family:?}, which isn't a family the game has", def.name));
        }
    }
    wrong
}

static SETS: Mutex<Vec<Set>> = Mutex::new(Vec::new());

/// The number of the Material Set a Zone's `name` makes: one to three hashes of the Map's
/// textures, joined with `+`, as colour, normal and ORM. `None` if it isn't one.
pub fn material_set(map: &MapFile, name: &str) -> Option<Result<u8, String>> {
    let hashes: Vec<&str> = name.split('+').collect();
    if hashes.len() > 3 || !hashes.iter().all(|hash| MapHash::is_hex(hash)) {
        return None;
    }
    let found: Option<Vec<String>> = hashes.iter().map(|hash| asset_of(map, AssetKind::Texture, hash).map(path_of)).collect();
    let Some(mut paths) = found else { return Some(Err(format!("the material {name:?} names a texture the Map doesn't hold"))) };
    let def = map.material_sets.iter().find(|def| def.name == name);
    let tile = def.and_then(|def| def.tile).filter(|tile| (TILE_RANGE.0..=TILE_RANGE.1).contains(tile)).unwrap_or(DEFAULT_TILE);
    let family = def.and_then(|def| def.footsteps.as_deref()).and_then(FloorFamily::named).unwrap_or(FloorFamily::Concrete);
    let mut sets = locked(&SETS);
    let set = Set { name: Box::leak(name.to_string().into_boxed_str()), color: paths.remove(0), normal: (!paths.is_empty()).then(|| paths.remove(0)), orm: paths.pop(), tile, family };
    // The same textures tiled or sounding differently are another set.
    if let Some(at) = sets.iter().position(|known| known.name == name && known.tile == tile && known.family == family && known.color == set.color && known.normal == set.normal && known.orm == set.orm) {
        return Some(Ok(at as u8));
    }
    if sets.len() >= MOST_SETS {
        return Some(Err(format!("{MOST_SETS} Material Sets of custom textures have been used since the game started: start it again")));
    }
    sets.push(set);
    Some(Ok((sets.len() - 1) as u8))
}

/// The Material Set numbered `n`, which [`material_set`] made.
pub fn set(n: u8) -> Set {
    locked(&SETS)[usize::from(n)].clone()
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! Small files made in code: nothing here is a binary in the repository.

    pub fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(width.to_be_bytes());
        bytes.extend(height.to_be_bytes());
        bytes.extend([8, 6, 0, 0, 0]);
        bytes
    }

    pub fn ogg() -> Vec<u8> {
        b"OggS\0\x02 a few bytes of what would be a sound".to_vec()
    }

    /// A GLB of one mesh: a square pyramid on the origin, `base` across and `height` tall, so its
    /// box and its hull are not the same.
    pub fn pyramid(base: f32, height: f32) -> Vec<u8> {
        let h = base / 2.0;
        let points: [[f32; 3]; 5] = [[-h, 0.0, -h], [h, 0.0, -h], [h, 0.0, h], [-h, 0.0, h], [0.0, height, 0.0]];
        let indices: [u16; 18] = [0, 1, 4, 1, 2, 4, 2, 3, 4, 3, 0, 4, 0, 2, 1, 0, 3, 2];
        let mut bin: Vec<u8> = points.iter().flatten().flat_map(|n| n.to_le_bytes()).collect();
        let at = bin.len();
        bin.extend(indices.iter().flat_map(|n| n.to_le_bytes()));
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":5,"type":"VEC3"}},{{"bufferView":1,"componentType":5123,"count":18,"type":"SCALAR"}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{at}}},{{"buffer":0,"byteOffset":{at},"byteLength":36}}],"buffers":[{{"byteLength":{}}}]}}"#,
            bin.len()
        );
        glb(&json, &bin)
    }

    /// A fork of the Greybox called `name` by `creator`, kept under `save` with a model (a pyramid,
    /// placed three times with a box, a hull and no collider), a texture its first Zone's floor
    /// wears and a sound that is its bed and its sting. The Map File and its three assets.
    pub fn with_custom_assets(save: &std::path::Path, creator: &str, name: &str) -> (crate::storage::map_file::model::MapFile, [crate::storage::map_file::model::AssetRef; 3]) {
        use crate::maps::library::tests::fork_of_the_greybox;
        use crate::storage::map_file::model::{Placement, Prop};
        let mut map = fork_of_the_greybox(creator, name);
        let dir = crate::storage::map_file::load::player_map_dir(save, map.id);
        let model = super::import(&dir, &map, "glb", &pyramid(1.0, 1.5)).unwrap();
        let texture = super::import(&dir, &map, "png", &png(64, 64)).unwrap();
        let sound = super::import(&dir, &map, "ogg", &ogg()).unwrap();
        map.assets = vec![model.clone(), texture.clone(), sound.clone()];
        for (n, collider) in [Some("box"), Some("hull"), None].into_iter().enumerate() {
            map.props.push(Prop {
                model: model.hash.clone(),
                at: Placement { at: [-1.0 + n as f32 * 1.5, 0.0, 22.0], yaw: 0.0 },
                scale: 1.0,
                collider: collider.map(str::to_string),
                size: collider.map(|_| [1.0, 1.5, 1.0]),
            });
        }
        map.zones[0].material = Some(texture.hash.clone());
        map.ambient.bed = Some(sound.hash.clone());
        map.ambient.stings = vec![sound.hash.clone()];
        (map, [model, texture, sound])
    }

    /// `json` and `bin` as a GLB.
    pub fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut bin = bin.to_vec();
        bin.resize(bin.len().next_multiple_of(4), 0);
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut out = b"glTF".to_vec();
        out.extend(2u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::storage::save::tests::TempDir;
    use avian3d::parry::shape::ShapeType;

    fn map() -> MapFile {
        MapFile::new(uuid::Uuid::from_u128(7), "Ana", "Assets")
    }

    #[test]
    fn an_oversized_texture_is_refused() {
        let temp = TempDir::new("custom-oversized-texture");
        let map = map();
        for (ext, bytes) in [("png", png(2049, 16)), ("png", png(16, 4096)), ("PNG", png(4096, 4096))] {
            let why = import(&temp.0, &map, ext, &bytes).unwrap_err();
            assert!(why.contains("pixels across") && why.contains("2048"), "{why}");
        }
        assert!(!temp.0.join(ASSETS_DIR).exists(), "nothing of it was kept");
        // At the cap it is fine, in either format.
        assert!(import(&temp.0, &map, "png", &png(2048, 2048)).is_ok());
        // A model's own texture counts as one.
        let image = png(16, 4096);
        let embedded = format!(r#"{{"asset":{{"version":"2.0"}},"images":[{{"bufferView":0}}],"bufferViews":[{{"buffer":0,"byteLength":{}}}],"buffers":[{{"byteLength":{}}}]}}"#, image.len(), image.len());
        assert!(import(&temp.0, &map, "glb", &glb(&embedded, &image)).unwrap_err().contains("4096"));
    }

    #[test]
    fn a_file_that_is_not_what_it_says_is_refused() {
        let temp = TempDir::new("custom-not-what-it-says");
        let map = map();
        for (ext, bytes) in [("png", b"nope".to_vec()), ("glb", b"nope".to_vec()), ("gltf", b"{}".to_vec()), ("ogg", b"RIFF....".to_vec()), ("exe", b"MZ".to_vec()), ("rs", b"fn main() {}".to_vec())] {
            assert!(import(&temp.0, &map, ext, &bytes).is_err(), "{ext}");
        }
        // A model that names a file of its own can't be followed, so it is refused.
        let external = br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"../../etc/passwd","byteLength":4}]}"#;
        assert!(import(&temp.0, &map, "gltf", external).unwrap_err().contains("outside the Map"));
        assert!(!temp.0.join(ASSETS_DIR).exists());
    }

    #[test]
    fn a_map_over_64_mb_is_refused() {
        let temp = TempDir::new("custom-over-64mb");
        let mut map = map();
        // One file over the cap, on its own.
        let mut sound = ogg();
        sound.resize(MAX_ASSET_BYTES as usize + 1, 0);
        assert!(import(&temp.0, &map, "ogg", &sound).unwrap_err().contains("over the cap"));
        // Two that are fine alone and not together.
        let half = |tag: u8| {
            let mut bytes = ogg();
            bytes.resize(MAX_ASSET_BYTES as usize / 2 + 1, tag);
            bytes
        };
        map.assets.push(import(&temp.0, &map, "ogg", &half(1)).unwrap());
        let why = import(&temp.0, &map, "ogg", &half(2)).unwrap_err();
        assert!(why.contains("over the cap"), "{why}");
        // The same file again is not another copy of it.
        assert_eq!(import(&temp.0, &map, "ogg", &half(1)).unwrap(), map.assets[0]);
        // And a Map File that arrives over the cap is refused on load, with the reason.
        let other = TempDir::new("custom-over-64mb-load");
        let mut big = self::map();
        for tag in [1u8, 2] {
            big.assets.push(load::store_asset(&other.0, AssetKind::Sound, "ogg", &half(tag)).unwrap());
        }
        load::store(&other.0, &big).unwrap();
        let why = load::load_dir(&other.0, load::MapSource::Player).unwrap_err().to_string();
        assert!(why.contains("assets"), "{why}");
    }

    #[test]
    fn a_model_is_read_for_its_vertices_only() {
        let shape = model_shape(&pyramid(2.0, 3.0)).unwrap();
        assert_eq!((shape.min, shape.max), (Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 3.0, 1.0)));
        assert_eq!(shape.points.len(), 5);
        assert!(model_shape(b"nope").is_err());
        // An accessor that reaches past its buffer is an error, not a panic.
        let short = br#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"accessors":[{"bufferView":0,"componentType":5126,"count":999999,"type":"VEC3"}],"bufferViews":[{"buffer":0,"byteLength":12}],"buffers":[{"byteLength":12}]}"#;
        assert!(model_shape(&glb(std::str::from_utf8(short).unwrap(), &[0; 12])).is_err());
    }

    #[test]
    fn a_custom_model_gets_its_chosen_collider() {
        let shape = model_shape(&pyramid(2.0, 3.0)).unwrap();
        // A box holds it all, at its middle.
        let (collider, offset) = solid(&shape, Choice::Box, 1.0, 0.0).collider().expect("a box");
        assert_eq!(collider.shape().shape_type(), ShapeType::Cuboid);
        let half = collider.shape().as_cuboid().unwrap().half_extents;
        assert!((Vec3::new(half.x, half.y, half.z) - Vec3::new(1.0, 1.5, 1.0)).length() < 1e-5);
        assert!((offset - Vec3::new(0.0, 1.5, 0.0)).length() < 1e-5);
        // A hull is not a box: it comes to a point.
        let (hull, offset) = solid(&shape, Choice::Hull, 1.0, 0.0).collider().expect("a hull");
        assert_eq!(hull.shape().shape_type(), ShapeType::ConvexPolyhedron);
        assert_eq!(offset, Vec3::ZERO);
        assert!(hull.shape().as_convex_polyhedron().unwrap().points().len() == 5);
        // Or no collider at all.
        assert_eq!(solid(&shape, Choice::None, 1.0, 0.0), Solid::None);
        assert!(Solid::None.collider().is_none());
        // Scale and turn are in it: twice as big, a quarter turn, the box is the same box.
        let (centre, size) = bounds(&shape, 2.0, std::f32::consts::FRAC_PI_2);
        assert!((size - Vec3::new(4.0, 6.0, 4.0)).length() < 1e-4 && (centre - Vec3::new(0.0, 3.0, 0.0)).length() < 1e-4);
        // The choice is what a Prop's `collider` says, and nothing else is a choice.
        assert_eq!(Choice::of(Some("box")), Some(Choice::Box));
        assert_eq!(Choice::of(Some("hull")), Some(Choice::Hull));
        assert_eq!([Choice::of(None), Choice::of(Some("none"))], [Some(Choice::None); 2]);
        assert_eq!(Choice::of(Some("mesh")), None);
    }

    /// What a played Map File with a model, a texture and a sound comes to in its Layout.
    #[test]
    fn a_played_map_holds_its_custom_assets_and_each_model_its_collider() {
        use crate::maps::map::textures::Material;
        let temp = TempDir::new("custom-played");
        let (map, [model, texture, sound]) = with_custom_assets(&temp.0, "Ana", "Dressed");
        let id = crate::maps::library::tests::pick(&temp.0, &map);
        let custom = id.layout().custom;
        // Each placing of the model is solid as its Map File chose.
        let solids: Vec<&Solid> = custom.props.iter().map(|prop| &prop.solid).collect();
        assert!(matches!(solids[..], [Solid::Box { .. }, Solid::Hull(_), Solid::None]), "{solids:?}");
        let Solid::Box { centre, size } = *solids[0] else { panic!("a box") };
        assert!((size - Vec3::new(1.0, 1.5, 1.0)).length() < 1e-5 && (centre - Vec3::new(0.0, 0.75, 0.0)).length() < 1e-5);
        assert!(custom.props.iter().all(|prop| prop.model == path_of(&model) && is_registered(prop.model)));
        assert_eq!(custom.props[1].at, Vec3::new(0.5, 0.0, 22.0));
        // The texture is the floor of the first Zone, and the sound its bed and its sting.
        let floor = id.layout().dressing.materials.iter().find(|(zone, _)| zone.0 == 0).map(|(_, set)| set.floor);
        assert!(matches!(floor, Some(Material::Custom(_))), "{floor:?}");
        assert_eq!(floor.unwrap().files()[0], path_of(&texture));
        assert_eq!((custom.bed, custom.stings), (Some(path_of(&sound).as_str()), &[Slot::Asset(path_of(&sound).leak())][..]));
    }

    #[test]
    fn the_map_source_reads_only_what_a_loaded_map_holds_and_only_if_it_is_still_what_it_says() {
        let temp = TempDir::new("custom-source");
        // Nothing is readable until a Map holding it is loaded.
        let held = temp.0.join("held");
        let asset = import(&held, &map(), "glb", &pyramid(2.0, 2.0)).unwrap();
        assert!(Customs::bytes(Path::new(&asset.file_name())).is_err());
        register(&held, std::slice::from_ref(&asset));
        let bytes = Customs::bytes(Path::new(&asset.file_name())).unwrap();
        assert_eq!(MapHash::of_bytes(&bytes).to_string(), asset.hash);
        // No name that is a path is ever followed, however it is spelt.
        for path in [format!("../{}", asset.file_name()), format!("a/{}", asset.file_name()), "..".to_string(), String::new(), format!("{}\\x", asset.file_name())] {
            assert!(Customs::bytes(Path::new(&path)).is_err(), "{path}");
        }
        // A file changed since it was loaded is not served.
        std::fs::write(held.join(ASSETS_DIR).join(asset.file_name()), b"changed").unwrap();
        assert!(Customs::bytes(Path::new(&asset.file_name())).is_err());
    }

    #[test]
    fn a_hull_of_a_big_model_is_built_from_a_few_points_the_same_way_each_time() {
        let points: Vec<Vec3> = (0..5000).map(|n| Vec3::new((n % 17) as f32, (n % 23) as f32 * 0.1, (n % 31) as f32)).collect();
        let shape = ModelShape { min: Vec3::ZERO, max: Vec3::splat(31.0), points };
        let (a, b) = (solid(&shape, Choice::Hull, 1.0, 0.3), solid(&shape, Choice::Hull, 1.0, 0.3));
        assert_eq!(a, b);
        let Solid::Hull(points) = a else { panic!("a hull") };
        assert!(points.len() <= HULL_POINTS + 26, "{}", points.len());
        assert!(a.collider().is_some());
    }

    #[test]
    fn a_material_set_is_one_to_three_textures_of_the_map() {
        let temp = TempDir::new("custom-material-set");
        let mut map = map();
        let mut names = Vec::new();
        for side in [16, 32, 64] {
            let asset = import(&temp.0, &map, "png", &png(side, side)).unwrap();
            names.push(asset.hash.clone());
            map.assets.push(asset);
        }
        let one = material_set(&map, &names[0]).unwrap().unwrap();
        let three = material_set(&map, &names.join("+")).unwrap().unwrap();
        assert_ne!(one, three);
        assert_eq!(material_set(&map, &names[0]).unwrap().unwrap(), one);
        assert_eq!(set(three).normal, Some(format!("map://{}.png", names[1])));
        assert_eq!(set(one).normal, None);
        // A name that is no hash is a name in the catalogue, not a set; a hash the Map lacks is wrong.
        assert!(material_set(&map, "dark_wooden_planks").is_none());
        assert!(material_set(&map, &"0".repeat(64)).unwrap().is_err());
        assert!(material_set(&map, &names.iter().cycle().take(4).cloned().collect::<Vec<_>>().join("+")).is_none());
    }

    #[test]
    fn a_material_set_takes_its_tile_and_footsteps_from_the_map() {
        use crate::storage::map_file::model::MaterialSetDef;
        let temp = TempDir::new("custom-material-feel");
        let mut map = map();
        let asset = import(&temp.0, &map, "png", &png(16, 16)).unwrap();
        let name = asset.hash.clone();
        map.assets.push(asset);
        // No entry: 2 m and Concrete, as before.
        let plain = set(material_set(&map, &name).unwrap().unwrap());
        assert_eq!((plain.tile, plain.family), (DEFAULT_TILE, FloorFamily::Concrete));
        map.material_sets.push(MaterialSetDef { name: name.clone(), tile: Some(0.75), footsteps: Some("wood".into()) });
        assert!(material_set_problems(&map).is_empty());
        let n = material_set(&map, &name).unwrap().unwrap();
        let feel = set(n);
        assert_eq!((feel.tile, feel.family), (0.75, FloorFamily::Wood));
        // Another Map with the same texture and no entry keeps its own numbers.
        map.material_sets.clear();
        assert_ne!(material_set(&map, &name).unwrap().unwrap(), n);
        assert_eq!(crate::maps::map::textures::Material::Custom(n).tile(), 0.75);
        assert_eq!(crate::maps::map::textures::Material::Custom(n).family(), FloorFamily::Wood);
    }

    #[test]
    fn a_bad_tile_or_family_or_a_twice_described_set_is_refused() {
        use crate::storage::map_file::model::MaterialSetDef;
        let mut map = map();
        let def = |tile, footsteps: Option<&str>| MaterialSetDef { name: "a".into(), tile, footsteps: footsteps.map(str::to_string) };
        map.material_sets = vec![def(Some(0.0), None), def(Some(f32::NAN), Some("lava"))];
        let wrong = material_set_problems(&map).join("\n");
        assert!(wrong.contains("twice") && wrong.contains("tile of 0") && wrong.contains("tile of NaN") && wrong.contains("lava"), "{wrong}");
        map.material_sets = vec![def(Some(3.0), Some("metal"))];
        assert!(material_set_problems(&map).is_empty());
    }
}

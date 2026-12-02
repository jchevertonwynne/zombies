//! Playing the Map being edited: one key plays it solo from where the camera is, the same key
//! comes back.
//!
//! The game reads a Map as a `&'static Layout`, which is never freed (some of what the game works
//! out from a Layout is cached by its address). So the editor draws the Map from its own copy, and
//! a `Layout` is only made when a version of the Map is played: once for each version, each under
//! its own `MapId`, so nothing cached by `MapId` is ever of another version. [`MOST_TRIALS`] bounds
//! how many versions one launch of the game can play.
//!
//! A trial Run starts wherever the camera was, so it is Tainted: it saves no Run Record and earns
//! nothing.

use std::path::Path;
use std::sync::Mutex;

use bevy::prelude::*;

use crate::maps::geometry::Geometry;
use crate::maps::map::file::{self, Unplayable};
use crate::maps::map::{Layout, MOST_TRIALS, MapId};
use crate::maps::validate;
use crate::maps::zone::PlayerZone;
use crate::players::player::{LocalPlayer, PlayerCamera, Teleport};
use crate::run::mode::Mode;
use crate::storage::map_file::MapHash;
use crate::storage::map_file::load::{self, LoadedMap, MapSource};
use crate::storage::map_file::model::MapFile;
use crate::storage::records::TaintRun;

use super::item;

/// The key that plays the Map from where the camera is, and comes back.
pub const KEY: KeyCode = KeyCode::KeyP;
/// The same, as the screen names it.
pub const KEY_NAME: &str = "P";

/// The versions played so far, each with its place as its `MapId`.
static PLAYED: Mutex<Vec<(MapHash, &'static Layout)>> = Mutex::new(Vec::new());

/// The `Layout` of the version in `slot`. Only a `MapId` made by [`build`] asks.
pub fn layout(slot: u8) -> &'static Layout {
    PLAYED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)[usize::from(slot)].1
}

/// The hash `map` has once saved, and so what names this version of it.
fn hash(map: &MapFile) -> Result<MapHash, String> {
    let text = ron::ser::to_string_pretty(map, ron::ser::PrettyConfig::default()).map_err(|error| error.to_string())?;
    let assets: Result<Vec<MapHash>, _> = map.assets.iter().map(|asset| asset.hash.parse()).collect();
    Ok(MapHash::of(text.as_bytes(), assets.map_err(|_| "an asset's hash isn't one".to_string())?))
}

/// The `MapId` that plays `map`, a Player's own whose assets are in `dir`, or every reason it
/// can't be played.
pub fn build(map: &MapFile, dir: &Path) -> Result<MapId, Vec<String>> {
    let one = |why: String| vec![why];
    load::check(map).map_err(|error| one(error.to_string()))?;
    let hash = hash(map).map_err(one)?;
    let mut played = PLAYED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(slot) = played.iter().position(|(known, _)| *known == hash) {
        return Ok(MapId::trial(slot as u8));
    }
    if played.len() >= MOST_TRIALS {
        return Err(one(format!("{MOST_TRIALS} versions have been played since the game started: save, and start the game again")));
    }
    let (report, built) = validate::inspect(map, MapSource::Player, dir);
    let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
    let Some((geometry, graph)) = built.filter(|_| errors.is_empty()) else { return Err(errors) };
    let loaded = LoadedMap { map: map.clone(), hash, dir: dir.to_path_buf(), source: MapSource::Player };
    let layout = file::layout_of(loaded, geometry, &graph).map_err(|Unplayable(reasons)| reasons)?;
    played.push((hash, layout));
    Ok(MapId::trial((played.len() - 1) as u8))
}

/// Where a trial starts the Player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    pub feet: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// There was no Zone under the camera, so this is the first Seat.
    pub at_seat: bool,
}

/// Where to stand a Player for a camera at `eye` looking `yaw` and `pitch`: on the highest floor
/// of a Zone under it, or failing one, in the first Seat.
pub fn stand(map: &MapFile, eye: Vec3, yaw: f32, pitch: f32) -> Stand {
    let geometry = Geometry::new(map);
    let under = item::floors(map)
        .filter_map(|triangle| item::strikes(&triangle, eye + Vec3::Y * 0.1, Vec3::NEG_Y).map(|down| eye.y + 0.1 - down))
        .filter(|&floor| geometry.zone_at(Vec3::new(eye.x, floor + 0.1, eye.z)).is_some())
        .reduce(f32::max);
    let (feet, at_seat) = match under {
        Some(floor) => (Vec3::new(eye.x, floor, eye.z), false),
        None => (map.seats.first().map_or(Vec3::ZERO, |seat| Vec3::from(seat.at)), true),
    };
    Stand { feet, yaw, pitch, at_seat }
}

/// A trial: the version played, what to go back to, and where it starts.
#[derive(Debug, Clone, Copy)]
pub struct Active {
    pub playing: MapId,
    pub stand: Stand,
    pub previous_map: MapId,
    pub previous_mode: Mode,
}

#[derive(Resource, Default)]
pub struct Trial {
    pub active: Option<Active>,
    /// Asked for and not yet started: the Run starts from the Main Menu, as every Run does.
    pub starting: bool,
}

/// Stands the Player where the trial says, as the Run starts, and Taints it.
pub fn arrive(
    mut commands: Commands,
    trial: Res<Trial>,
    mut player: Single<(Entity, &mut PlayerZone), With<LocalPlayer>>,
    mut cameras: Query<&mut Transform, With<PlayerCamera>>,
    map: Res<MapId>,
    mut teleports: MessageWriter<Teleport>,
    mut taint: MessageWriter<TaintRun>,
) {
    let Some(active) = trial.active else { return };
    let Stand { feet, yaw, pitch, .. } = active.stand;
    let (entity, zone) = &mut *player;
    teleports.write(Teleport { player: *entity, feet, facing: Some(Quat::from_rotation_y(yaw)) });
    if let Some(found) = map.layout().file.and_then(|file| file.geometry.zone_at(feet + Vec3::Y * 0.1)) {
        zone.0 = found;
    }
    for mut camera in &mut cameras {
        camera.rotation = Quat::from_rotation_x(pitch);
    }
    taint.write(TaintRun);
    commands.spawn((
        crate::state::InRun,
        Text::new(format!("Trying the Map: {KEY_NAME} goes back to the Map Editor")),
        TextFont { font_size: FontSize::Px(16.0), ..default() },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
        Node { position_type: PositionType::Absolute, top: px(8.0), left: percent(38.0), ..default() },
        GlobalZIndex(5),
    ));
}

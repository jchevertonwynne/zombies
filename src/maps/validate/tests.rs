//! A Map for each error and warning that trips it, each made by spoiling one small Map that has
//! nothing wrong with it.

use std::fs;
use std::path::Path;

use bevy::prelude::*;
use uuid::Uuid;

use super::*;
// Over Bevy's of the same name.
use super::Severity;
use crate::storage::map_file::load::{ASSETS_DIR, MAX_ASSET_BYTES, store, store_asset};
use crate::storage::map_file::model::{
    AssetKind, Door, DoorKind, Footprint, Ground, Lamp, Machine, MapFile, Mechanic, Mount, OnWall, Opening, Placement, Prop, Ramp, SpawnPoint,
    Wall, Window, Zone,
};
use crate::storage::records::SHIPPED_CREATOR;
use crate::storage::save::tests::TempDir;

fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

fn rect(min: Vec2, max: Vec2) -> Footprint {
    Footprint::rect(min, max, 0.0)
}

fn room(name: &str, min: Vec2, max: Vec2) -> Zone {
    Zone { name: name.into(), floor: rect(min, max), top: 4.0, ..default() }
}

fn wall(from: Vec2, to: Vec2) -> Wall {
    Wall { from: from.to_array(), to: to.to_array(), base: [0.0; 2], height: 4.0, thickness: 0.4, ..default() }
}

fn on(wall: u32, at: f32) -> OnWall {
    OnWall { wall, at }
}

fn lamp(x: f32, z: f32) -> Lamp {
    Lamp { at: [x, 3.0, z], range: 12.0, ..default() }
}

fn at(x: f32, z: f32) -> Placement {
    Placement { at: [x, 0.0, z], yaw: 0.0 }
}

fn machine(kind: &str, x: f32, z: f32) -> Machine {
    Machine { at: at(x, z), kind: kind.into(), ..default() }
}

fn pad(pair: &str, x: f32, z: f32) -> Machine {
    Machine { settings: vec![("pair".into(), pair.into())], ..machine("", x, z) }
}

/// The west Wall, with the window; and the middle one, with the Door.
const WEST: u32 = 2;
const MIDDLE: u32 = 4;

/// Two rooms either side of a Wall with a Door in it, a window in the west one's outer Wall and
/// ground outside it. Nothing is wrong with it.
fn clean() -> MapFile {
    let mut map = MapFile::new(Uuid::from_u128(1), "Ada", "Two Rooms");
    map.zones = vec![room("West", v(-8.0, -4.0), v(0.0, 4.0)), room("East", v(0.0, -4.0), v(8.0, 4.0))];
    // Ground the same width beyond the east Wall keeps the Map on the world's middle.
    map.ground = [(-12.0, -8.0), (8.0, 12.0)].map(|(from, to)| Ground { footprint: rect(v(from, -4.0), v(to, 4.0)), material: None }).to_vec();
    map.walls = vec![
        wall(v(-8.0, -4.0), v(8.0, -4.0)),
        wall(v(-8.0, 4.0), v(8.0, 4.0)),
        wall(v(-8.0, -4.0), v(-8.0, 4.0)),
        wall(v(8.0, -4.0), v(8.0, 4.0)),
        wall(v(0.0, -4.0), v(0.0, 4.0)),
    ];
    map.windows = vec![Window { on: on(WEST, 4.0), boards: 6, ..default() }];
    map.doors = vec![Door { on: on(MIDDLE, 4.0), cost: 750, ..default() }];
    map.seats = vec![at(-5.0, -2.0), at(-5.0, 2.0), at(-3.0, -2.0), at(-3.0, 2.0)];
    map.lamps = vec![lamp(-4.0, 0.0), lamp(4.0, 0.0)];
    map
}

fn report(map: &MapFile) -> Report {
    validate(map, MapSource::Player, Path::new("/nonexistent"))
}

/// The places `check` was found at.
fn places(report: &Report, check: Check) -> Vec<Place> {
    report.findings.iter().filter(|finding| finding.check == check).map(|finding| finding.place).collect()
}

#[track_caller]
fn trips(map: &MapFile, check: Check, place: Place) {
    let report = report(map);
    assert!(places(&report, check.clone()).contains(&place), "no {check:?} at {place:?}: {:#?}", report.findings);
}

#[track_caller]
fn spared(map: &MapFile, check: Check) {
    let report = report(map);
    assert_eq!(places(&report, check.clone()), [], "{check:?}: {:#?}", report.findings);
}

#[test]
fn a_map_with_nothing_wrong_has_no_findings() {
    let report = report(&clean());
    assert_eq!(report.findings, [], "{:#?}", report.findings);
    assert!(report.playable());
}

// ---- errors ----

#[test]
fn a_map_without_a_first_zone_is_refused() {
    let mut map = clean();
    map.zones.clear();
    trips(&map, Check::NoStartZone, Place::Map);
    let mut map = clean();
    map.zones[0].floor = Footprint::default();
    trips(&map, Check::NoStartZone, Place::Map);
    trips(&MapFile::new(Uuid::nil(), "Ada", "Empty"), Check::NoStartZone, Place::Map);
}

#[test]
fn a_map_needs_a_seat_for_every_player() {
    let mut map = clean();
    map.seats.pop();
    trips(&map, Check::TooFewSeats(3), Place::Map);
}

#[test]
fn a_seat_outside_the_first_zone_is_refused() {
    let mut map = clean();
    map.seats[2] = at(4.0, 0.0);
    trips(&map, Check::SeatOutsideStart, Place::Seat(2));
    map.seats[2] = at(-10.0, 0.0);
    trips(&map, Check::SeatOutsideStart, Place::Seat(2));
}

#[test]
fn a_zone_nothing_leads_to_is_refused() {
    let mut map = clean();
    map.doors.clear();
    trips(&map, Check::ZoneUnreachable, Place::Zone(1));
    assert!(!report(&map).playable());
}

#[test]
fn a_zone_with_no_floor_is_unreachable() {
    let mut map = clean();
    map.zones.push(Zone { name: "Nowhere".into(), top: 4.0, ..default() });
    trips(&map, Check::ZoneUnreachable, Place::Zone(2));
}

#[test]
fn a_pit_with_no_way_out_is_unreachable() {
    let mut map = clean();
    // East's floor three metres down, dropped into through an open gap.
    map.zones[1].floor = Footprint::rect(v(0.0, -4.0), v(8.0, 4.0), -3.0);
    map.doors.clear();
    map.walls.remove(MIDDLE as usize);
    map.lamps[1].at[1] = 0.0;
    trips(&map, Check::ZoneUnreachable, Place::Zone(1));
}

#[test]
fn a_power_door_needs_a_power_switch_that_can_be_got_to() {
    let mut map = clean();
    map.doors[0].kind = DoorKind::Power;
    trips(&map, Check::ZoneUnreachable, Place::Zone(1));
    // Behind the very Door it opens.
    map.machines.power_switch = Some(machine("", 4.0, 0.0));
    trips(&map, Check::ZoneUnreachable, Place::Zone(1));
    map.machines.power_switch = Some(machine("", -4.0, 0.0));
    spared(&map, Check::ZoneUnreachable);
}

#[test]
fn a_linked_door_needs_a_pair_of_teleporter_pads() {
    let mut map = clean();
    map.doors[0].kind = DoorKind::Linked;
    trips(&map, Check::ZoneUnreachable, Place::Zone(1));
    map.machines.teleporters = vec![pad("a", -6.0, -2.0), pad("a", -6.0, 2.0)];
    spared(&map, Check::ZoneUnreachable);
}

#[test]
fn a_path_node_with_no_way_to_the_start_is_refused() {
    let mut map = clean();
    map.nav.added_nodes.push([30.0, 0.0, 0.0]);
    let report = report(&map);
    let stranded: Vec<_> = report.findings.iter().filter(|f| f.check == Check::StrandedNode).collect();
    assert_eq!(stranded.len(), 1, "{:#?}", report.findings);
    assert_eq!((stranded[0].place, stranded[0].at), (Place::Spot, Some(Vec3::new(30.0, 0.0, 0.0))));
}

#[test]
fn a_window_without_a_riser_is_refused() {
    // The default Riser, over nothing.
    let mut map = clean();
    map.ground.clear();
    trips(&map, Check::WindowWithoutRiser, Place::Window(0));
    // A Riser that is no Footprint at all.
    let mut map = clean();
    map.windows[0].riser = Some(Footprint::default());
    trips(&map, Check::WindowWithoutRiser, Place::Window(0));
    // A Riser of its own that floats.
    map.windows[0].riser = Some(Footprint::rect(v(-11.0, -1.0), v(-10.0, 1.0), 2.0));
    trips(&map, Check::WindowWithoutRiser, Place::Window(0));
    map.windows[0].riser = Some(rect(v(-11.0, -1.0), v(-10.0, 1.0)));
    spared(&map, Check::WindowWithoutRiser);
}

#[test]
fn a_riser_in_another_zone_is_refused() {
    let mut map = clean();
    map.windows[0].riser = Some(rect(v(3.0, -1.0), v(4.0, 1.0)));
    trips(&map, Check::RiserInAnotherZone, Place::Window(0));
}

#[test]
fn a_blocked_window_is_refused() {
    // A Wall just outside it.
    let mut map = clean();
    map.walls.push(wall(v(-8.6, -2.0), v(-8.6, 2.0)));
    trips(&map, Check::WindowBlocked, Place::Window(0));
    // No room to stand inside it.
    let mut map = clean();
    map.zones[0].infills = vec![rect(v(-7.8, -3.0), v(-5.0, 3.0))];
    trips(&map, Check::WindowBlocked, Place::Window(0));
}

#[test]
fn anything_outside_the_world_bounds_is_refused() {
    let far = MAP_BOUND + 1.0;
    let mut map = clean();
    map.lamps.push(lamp(far, 0.0));
    trips(&map, Check::OutOfBounds, Place::Lamp(2));
    let mut map = clean();
    map.zones[1].floor = rect(v(0.0, -4.0), v(far, 4.0));
    trips(&map, Check::OutOfBounds, Place::Zone(1));
    let mut map = clean();
    map.walls.push(wall(v(0.0, -far), v(1.0, -far)));
    trips(&map, Check::OutOfBounds, Place::Wall(5));
    let mut map = clean();
    map.seats[1].at[1] = f32::NAN;
    trips(&map, Check::OutOfBounds, Place::Seat(1));
    let mut map = clean();
    map.props.push(Prop { model: "crate".into(), at: at(0.0, far), ..default() });
    trips(&map, Check::OutOfBounds, Place::Prop(0));
    let mut map = clean();
    map.ground.push(Ground { footprint: Footprint::rect(v(0.0, 0.0), v(1.0, 1.0), -far), material: None });
    trips(&map, Check::OutOfBounds, Place::Ground(2));
    let mut map = clean();
    map.machines.perk_machines.push(machine("Juggernog", -far, 0.0));
    trips(&map, Check::OutOfBounds, Place::Machine(MachineList::PerkMachine, 0));
    let mut map = clean();
    map.nav.removed_nodes.push([far, 0.0, 0.0]);
    trips(&map, Check::OutOfBounds, Place::NavEdit);
    let mut map = clean();
    map.mechanics.shifting = Some(Mechanic { parts: vec![at(far, 0.0)], ..default() });
    trips(&map, Check::OutOfBounds, Place::Mechanic);
}

#[test]
fn a_map_of_more_than_255_zones_is_refused() {
    let mut map = clean();
    map.zones.resize(256, Zone::default());
    trips(&map, Check::TooManyZones(256), Place::Map);
    map.zones.truncate(255);
    assert!(!report(&map).findings.iter().any(|f| matches!(f.check, Check::TooManyZones(_))));
}

#[test]
fn a_map_of_more_windows_than_can_be_numbered_is_refused() {
    let mut map = clean();
    map.windows.resize(257, Window { on: on(99, 0.0), ..default() });
    trips(&map, Check::TooManyWindows(257), Place::Map);
}

#[test]
fn a_floor_too_steep_to_walk_is_refused() {
    let steep = Footprint::quad([Vec3::new(4.0, 0.0, -1.0), Vec3::new(4.0, 0.0, 1.0), Vec3::new(5.0, 3.0, 1.0), Vec3::new(5.0, 3.0, -1.0)]);
    let mut map = clean();
    map.zones[1].ramps = vec![Ramp { footprint: steep.clone(), ..default() }];
    trips(&map, Check::SteepFloor, Place::Zone(1));
    let mut map = clean();
    map.ground.push(Ground { footprint: steep, material: None });
    trips(&map, Check::SteepFloor, Place::Ground(2));
}

#[test]
fn what_cannot_be_built_is_refused() {
    let mut map = clean();
    map.walls.push(wall(v(1.0, 1.0), v(1.0, 1.0)));
    trips(&map, Check::BadWall, Place::Wall(5));

    let mut map = clean();
    map.windows.push(Window { on: on(WEST, 100.0), ..default() });
    map.doors.push(Door { on: on(99, 1.0), ..default() });
    map.openings.push(Opening { on: on(MIDDLE, 4.0), width: 2.0, height: None });
    trips(&map, Check::DoesNotFit, Place::Window(1));
    trips(&map, Check::DoesNotFit, Place::Door(1));
    trips(&map, Check::DoesNotFit, Place::Opening(0));

    // On outer Walls there is no Zone beyond; across a Zone, there are Zones on both faces.
    let mut map = clean();
    map.walls.push(wall(v(-6.0, -1.0), v(-6.0, 1.0)));
    map.windows.push(Window { on: on(5, 1.0), ..default() });
    map.doors.push(Door { on: on(0, 2.0), ..default() });
    map.openings.push(Opening { on: on(0, 12.0), width: 2.0, height: None });
    trips(&map, Check::NoZonesBeside, Place::Window(1));
    trips(&map, Check::NoZonesBeside, Place::Door(1));
    trips(&map, Check::NoZonesBeside, Place::Opening(0));
    // An Opening in a Wall with no Zone either side.
    let mut map = clean();
    map.walls.push(wall(v(-11.0, -3.0), v(-11.0, 3.0)));
    map.openings.push(Opening { on: on(5, 3.0), width: 2.0, height: None });
    trips(&map, Check::NoZonesBeside, Place::Opening(0));
}

#[test]
fn an_opening_out_of_every_zone_is_warned_about() {
    // East's outer Wall, onto a landing that is no Zone's.
    let mut map = clean();
    map.openings.push(Opening { on: on(3, 4.0), width: 2.0, height: None });
    trips(&map, Check::OpeningOutOfZones, Place::Opening(0));
    spared(&map, Check::NoZonesBeside);
    assert!(report(&map).playable());
}

#[test]
fn an_opening_onto_a_drop_into_a_zone_is_fine() {
    // East three metres up, its middle Wall a parapet with a gap to drop to West by.
    let mut map = clean();
    map.zones[1] = Zone { floor: Footprint::rect(v(0.0, -4.0), v(8.0, 4.0), 5.0), top: 9.0, ..room("East", v(0.0, -4.0), v(8.0, 4.0)) };
    map.zones[0].top = 4.0;
    map.walls[MIDDLE as usize] = Wall { base: [5.0; 2], height: 1.1, ..wall(v(0.0, -4.0), v(0.0, 4.0)) };
    map.doors.clear();
    map.openings.push(Opening { on: on(MIDDLE, 4.0), width: 2.0, height: Some(1.1) });
    spared(&map, Check::NoZonesBeside);
    spared(&map, Check::OpeningOutOfZones);
}

#[test]
fn a_wall_mount_with_no_zone_in_front_is_refused() {
    let mut map = clean();
    let mount = |back| Machine { mount: Some(Mount { on: on(WEST, 2.0), back, height: None }), ..machine("MP40", 0.0, 0.0) };
    map.machines.wall_weapons = vec![mount(true)];
    map.machines.equipment_walls = vec![mount(true)];
    trips(&map, Check::BadMount, Place::Machine(MachineList::WallWeapon, 0));
    trips(&map, Check::BadMount, Place::Machine(MachineList::EquipmentWall, 0));
    map.machines.wall_weapons = vec![mount(false)];
    map.machines.equipment_walls.clear();
    assert_eq!(report(&map).findings, []);
}

#[test]
fn a_map_with_generators_and_a_power_switch_is_refused() {
    let mut map = clean();
    map.machines.generators = vec![machine("", -6.0, 0.0)];
    spared(&map, Check::GeneratorsAndPowerSwitch);
    map.machines.power_switch = Some(machine("", -2.0, 0.0));
    trips(&map, Check::GeneratorsAndPowerSwitch, Place::Machine(MachineList::PowerSwitch, 0));
}

#[test]
fn a_teleporter_pad_without_its_pair_is_refused() {
    let mut map = clean();
    map.machines.teleporters = vec![pad("a", -6.0, -2.0)];
    trips(&map, Check::UnpairedTeleporter, Place::Machine(MachineList::Teleporter, 0));
    map.machines.teleporters.push(pad("b", -6.0, 2.0));
    trips(&map, Check::UnpairedTeleporter, Place::Machine(MachineList::Teleporter, 1));
    // Three of a name are no pair either.
    map.machines.teleporters = vec![pad("a", -6.0, -2.0), pad("a", -6.0, 2.0), pad("a", -2.0, 0.0)];
    trips(&map, Check::UnpairedTeleporter, Place::Machine(MachineList::Teleporter, 2));
    map.machines.teleporters.pop();
    spared(&map, Check::UnpairedTeleporter);
}

#[test]
fn a_second_pair_of_teleporter_pads_is_refused() {
    let mut map = clean();
    map.machines.teleporters = vec![pad("a", -6.0, -2.0), pad("a", -6.0, 2.0), pad("b", -2.0, 0.0), pad("b", 4.0, 0.0)];
    trips(&map, Check::ExtraTeleporterPair, Place::Machine(MachineList::Teleporter, 2));
}

#[test]
fn a_spawn_point_outside_its_zone_is_refused() {
    let mut map = clean();
    map.spawn_points = vec![SpawnPoint { at: at(-4.0, 0.0), zone: 0, kind: Default::default() }];
    spared(&map, Check::SpawnPointOutsideZone);
    map.spawn_points.push(SpawnPoint { at: at(-4.0, 0.0), zone: 1, kind: Default::default() });
    trips(&map, Check::SpawnPointOutsideZone, Place::SpawnPoint(1));
    map.spawn_points[1].zone = 9;
    trips(&map, Check::SpawnPointOutsideZone, Place::SpawnPoint(1));
}

#[test]
fn a_map_too_big_for_path_nodes_is_refused() {
    let mut map = clean();
    map.ground.push(Ground { footprint: rect(v(-300.0, 10.0), v(300.0, 300.0)), material: None });
    trips(&map, Check::TooBigForPaths, Place::Map);
}

#[test]
fn a_players_map_claiming_the_shipped_creator_is_refused() {
    let mut map = clean();
    map.creator = SHIPPED_CREATOR.into();
    for source in [MapSource::Player, MapSource::Cache] {
        let report = validate(&map, source, Path::new("/nonexistent"));
        assert_eq!(places(&report, Check::ClaimsShippedCreator), [Place::Map]);
        assert!(!report.playable());
    }
    assert_eq!(validate(&map, MapSource::Shipped, Path::new("/nonexistent")).findings, []);
}

// ---- assets ----

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0]);
    bytes
}

fn ktx2(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\xabKTX 20\xbb\r\n\x1a\n".to_vec();
    bytes.extend([0u32, 1, width, height].iter().flat_map(|n| n.to_le_bytes()));
    bytes
}

/// A glTF of one mesh of `triangles`, used by `nodes` nodes.
fn gltf(triangles: u64, nodes: usize) -> String {
    let nodes = vec![r#"{"mesh":0}"#; nodes].join(",");
    format!(r#"{{"asset":{{"version":"2.0"}},"nodes":[{nodes}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"accessors":[{{"count":3}},{{"count":{}}}]}}"#, triangles * 3)
}

/// `json` and `bin` as a GLB.
fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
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

/// The clean Map with these assets, saved in a folder of its own.
fn with_assets(name: &str, assets: &[(AssetKind, &str, Vec<u8>)]) -> (TempDir, MapFile) {
    let temp = TempDir::new(name);
    let mut map = clean();
    for (kind, ext, bytes) in assets {
        map.assets.push(store_asset(&temp.0, *kind, ext, bytes).unwrap());
    }
    store(&temp.0, &map).unwrap();
    (temp, map)
}

#[test]
fn assets_within_their_caps_are_fine() {
    let image = png(2048, 2048);
    let embedded = format!(r#"{{"asset":{{"version":"2.0"}},"images":[{{"bufferView":0}}],"bufferViews":[{{"buffer":0,"byteLength":{}}}],"buffers":[{{"byteLength":{}}}]}}"#, image.len(), image.len());
    let (temp, map) = with_assets(
        "validate-fine",
        &[
            (AssetKind::Texture, "png", png(2048, 16)),
            (AssetKind::Texture, "ktx2", ktx2(16, 2048)),
            (AssetKind::Model, "gltf", gltf(MODEL_TRIANGLE_CAP, 1).into_bytes()),
            (AssetKind::Model, "glb", glb(&embedded, &image)),
            (AssetKind::Sound, "ogg", b"OggS".to_vec()),
        ],
    );
    assert_eq!(validate(&map, MapSource::Player, &temp.0).findings, []);
}

#[test]
fn a_texture_over_the_cap_is_refused() {
    let image = png(16, 4096);
    let embedded = format!(r#"{{"asset":{{"version":"2.0"}},"images":[{{"bufferView":0}}],"bufferViews":[{{"buffer":0,"byteLength":{}}}],"buffers":[{{"byteLength":{}}}]}}"#, image.len(), image.len());
    // "\x89PNG\r\n\x1a\n", a 13 byte IHDR of 4096 by 16, in base64.
    let uri = r#"{"asset":{"version":"2.0"},"images":[{"uri":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAEAAAAAAQCAYAAAA="}]}"#;
    let (temp, map) = with_assets(
        "validate-texture",
        &[
            (AssetKind::Texture, "png", png(2049, 16)),
            (AssetKind::Texture, "ktx2", ktx2(16, 4096)),
            (AssetKind::Model, "glb", glb(&embedded, &image)),
            (AssetKind::Model, "gltf", uri.as_bytes().to_vec()),
        ],
    );
    let report = validate(&map, MapSource::Player, &temp.0);
    let over = |size| Check::AssetOverCap { what: Cap::TextureSide, size, cap: u64::from(TEXTURE_SIDE_CAP) };
    assert_eq!(places(&report, over(2049)), [Place::Asset(0)], "{:#?}", report.findings);
    assert_eq!(places(&report, over(4096)), [Place::Asset(1), Place::Asset(2), Place::Asset(3)], "{:#?}", report.findings);
    assert_eq!(report.findings.len(), 4);
}

#[test]
fn a_model_over_the_triangle_cap_is_refused() {
    // One mesh within the cap, but placed twice in the model.
    let each = MODEL_TRIANGLE_CAP / 2 + 1;
    let (temp, map) = with_assets("validate-model", &[(AssetKind::Model, "gltf", gltf(each, 2).into_bytes()), (AssetKind::Model, "glb", glb(&gltf(MODEL_TRIANGLE_CAP + 1, 0), &[]))]);
    let report = validate(&map, MapSource::Player, &temp.0);
    let over = |size| Check::AssetOverCap { what: Cap::ModelTriangles, size, cap: MODEL_TRIANGLE_CAP };
    assert_eq!(places(&report, over(each * 2)), [Place::Asset(0)], "{:#?}", report.findings);
    assert_eq!(places(&report, over(MODEL_TRIANGLE_CAP + 1)), [Place::Asset(1)], "{:#?}", report.findings);
}

#[test]
fn assets_over_the_cap_together_are_refused() {
    let (temp, map) = with_assets("validate-total", &[(AssetKind::Sound, "ogg", b"OggS".to_vec())]);
    let file = fs::OpenOptions::new().write(true).open(temp.0.join(ASSETS_DIR).join(map.assets[0].file_name())).unwrap();
    file.set_len(MAX_ASSET_BYTES + 1).unwrap();
    let report = validate(&map, MapSource::Player, &temp.0);
    let over = Check::AssetOverCap { what: Cap::TotalBytes, size: MAX_ASSET_BYTES + 1, cap: MAX_ASSET_BYTES };
    assert_eq!(places(&report, over), [Place::Map], "{:#?}", report.findings);
}

#[test]
fn an_asset_that_is_missing_or_unreadable_is_refused() {
    let external = r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"mesh.bin","byteLength":4}]}"#;
    let (temp, mut map) = with_assets(
        "validate-bad",
        &[
            (AssetKind::Texture, "png", b"not a png".to_vec()),
            (AssetKind::Model, "glb", b"not a model".to_vec()),
            (AssetKind::Model, "gltf", external.as_bytes().to_vec()),
            (AssetKind::Sound, "ogg", b"OggS".to_vec()),
        ],
    );
    fs::remove_file(temp.0.join(ASSETS_DIR).join(map.assets[3].file_name())).unwrap();
    // And a name that is no hash never becomes a path.
    map.assets.push(crate::storage::map_file::model::AssetRef { hash: "../../x".into(), kind: AssetKind::Sound, ext: "ogg".into() });
    let report = validate(&map, MapSource::Player, &temp.0);
    let bad: Vec<_> = report.findings.iter().filter(|f| matches!(f.check, Check::BadAsset(_))).map(|f| f.place).collect();
    assert_eq!(bad, (0..5).map(Place::Asset).collect::<Vec<_>>(), "{:#?}", report.findings);
}

// ---- warnings ----

#[track_caller]
fn warns(map: &MapFile, check: Check, place: Place) {
    trips(map, check.clone(), place);
    assert_eq!(check.severity(), Severity::Warning);
    let report = report(map);
    assert!(report.playable(), "{:#?}", report.findings);
}

#[test]
fn a_zone_without_lamps_is_warned_about() {
    let mut map = clean();
    map.lamps.pop();
    warns(&map, Check::ZoneWithoutLamps, Place::Zone(1));
    // A lamp hung a little over the Zone's top is still its lamp.
    map.lamps.push(Lamp { at: [4.0, 7.0, 0.0], ..default() });
    spared(&map, Check::ZoneWithoutLamps);
}

#[test]
fn a_buyable_nobody_can_get_to_is_warned_about() {
    // Off the Map.
    let mut map = clean();
    map.machines.perk_machines = vec![machine("Juggernog", 30.0, 0.0)];
    warns(&map, Check::UnreachableBuyable, Place::Machine(MachineList::PerkMachine, 0));
    // Walled off inside a Zone.
    let mut map = clean();
    map.walls.extend([wall(v(3.0, -4.0), v(3.0, 4.0))]);
    map.machines.box_locations = vec![machine("", 6.0, 0.0)];
    map.lamps.push(lamp(1.5, 0.0));
    warns(&map, Check::UnreachableBuyable, Place::Machine(MachineList::BoxLocation, 0));
    // Within reach.
    let mut map = clean();
    map.machines.box_locations = vec![machine("", 6.0, 0.0)];
    map.machines.pack_a_punch = vec![machine("", -6.0, 3.5)];
    spared(&map, Check::UnreachableBuyable);
}

#[test]
fn a_wall_weapon_on_the_far_face_of_a_wall_is_warned_about() {
    // A free-standing Wall across East, nobody beyond it.
    let mut map = clean();
    map.walls.push(wall(v(3.0, -4.0), v(3.0, 4.0)));
    map.lamps.push(lamp(1.5, 0.0));
    let hung = |back| Machine { mount: Some(Mount { on: on(5, 4.0), back, height: None }), ..machine("MP40", 0.0, 0.0) };
    // West of it, where Players are, is its back face or its front.
    map.machines.wall_weapons = vec![hung(false), hung(true)];
    let report = report(&map);
    assert_eq!(places(&report, Check::UnreachableBuyable), [Place::Machine(MachineList::WallWeapon, 0)], "{:#?}", report.findings);
}

#[test]
fn a_second_machine_of_a_perk_is_warned_about() {
    let mut map = clean();
    map.machines.perk_machines = vec![machine("Juggernog", -6.0, -2.0), machine("Speed Cola", -6.0, 2.0)];
    assert_eq!(report(&map).findings, []);
    map.machines.perk_machines.push(machine("Juggernog", 4.0, 2.0));
    warns(&map, Check::PerkMachineTwice("Juggernog".into()), Place::Machine(MachineList::PerkMachine, 2));
}

#[test]
fn a_door_no_zombie_can_walk_through_is_warned_about() {
    let mut map = clean();
    // A second Door, from West into a closet that is solid.
    map.walls.push(wall(v(-4.0, 1.0), v(0.0, 1.0)));
    map.zones[0].infills = vec![rect(v(-4.0, 1.0), v(0.0, 4.0))];
    map.doors.push(Door { on: on(5, 2.0), joins: Some((0, 0)), cost: 500, ..default() });
    trips(&map, Check::BlockedDoor, Place::Door(1));
    assert_eq!(Check::BlockedDoor.severity(), Severity::Warning);
}

#[test]
fn a_solid_prop_of_no_size_is_warned_about() {
    let mut map = clean();
    map.props.push(Prop { model: "crate".into(), at: at(-6.0, 3.0), collider: Some("box".into()), ..default() });
    warns(&map, Check::UnsizedProp, Place::Prop(0));
    map.props[0].size = Some([0.5, 0.5, 0.5]);
    spared(&map, Check::UnsizedProp);
}

#[test]
fn a_hand_added_edge_through_a_wall_is_warned_about() {
    let mut map = clean();
    map.nav.added_edges.push(([-1.0, 0.0, 3.0], [1.0, 0.0, 3.0]));
    warns(&map, Check::BlockedEdit, Place::NavEdit);
}

#[test]
fn a_map_off_centre_is_warned_about() {
    let mut map = clean();
    spared(&map, Check::OffCentre(0.0));
    map.zones.push(room("Far", v(8.0, -4.0), v(18.0, 4.0)));
    map.walls.remove(3);
    map.walls.insert(3, wall(v(18.0, -4.0), v(18.0, 4.0)));
    map.lamps.push(lamp(13.0, 0.0));
    warns(&map, Check::OffCentre(3.0), Place::Map);
}

/// The clean Map with a model of `triangles` placed `instances` times along its north Wall.
fn with_model(name: &str, triangles: u64, instances: usize) -> (TempDir, MapFile) {
    let (temp, mut map) = with_assets(name, &[(AssetKind::Model, "gltf", gltf(triangles, 1).into_bytes())]);
    let model = map.assets[0].hash.clone();
    map.props = vec![Prop { model, at: at(-6.0, -3.5), ..default() }; instances];
    (temp, map)
}

#[test]
fn a_map_over_the_triangle_budget_is_warned_about() {
    let copies = (MAP_TRIANGLE_BUDGET / MODEL_TRIANGLE_CAP) as usize + 1;
    let (temp, map) = with_model("validate-budget", MODEL_TRIANGLE_CAP, copies);
    let report = validate(&map, MapSource::Player, &temp.0);
    assert!(report.playable(), "{:#?}", report.findings);
    let found = report.findings.iter().find_map(|f| if let Check::OverTriangleBudget { triangles, budget } = f.check { Some((triangles, budget)) } else { None });
    let (triangles, budget) = found.expect("over budget");
    assert!(triangles > copies as u64 * MODEL_TRIANGLE_CAP && budget == MAP_TRIANGLE_BUDGET, "{triangles}");
}

#[test]
fn a_map_over_the_prop_budget_is_warned_about() {
    let mut map = clean();
    map.props = vec![Prop { model: "bottle".into(), at: at(-6.0, -3.0), ..default() }; MAP_PROP_BUDGET];
    spared(&map, Check::OverPropBudget { props: MAP_PROP_BUDGET, budget: MAP_PROP_BUDGET });
    map.props.push(map.props[0].clone());
    warns(&map, Check::OverPropBudget { props: MAP_PROP_BUDGET + 1, budget: MAP_PROP_BUDGET }, Place::Map);
}

#[test]
fn more_shadowed_lamps_in_a_zone_than_cast_shadows_are_warned_about() {
    let mut map = clean();
    map.lamps = (0..SHADOWED_LAMPS).map(|i| Lamp { shadows: true, ..lamp(-6.0 + i as f32, 0.0) }).collect();
    map.lamps.push(lamp(4.0, 0.0));
    assert_eq!(report(&map).findings, []);
    map.lamps.push(Lamp { shadows: true, ..lamp(-2.0, 0.0) });
    warns(&map, Check::TooManyShadowedLamps { lamps: SHADOWED_LAMPS + 1, cap: SHADOWED_LAMPS }, Place::Zone(0));
}

#[test]
fn too_many_lamps_in_sight_of_one_spot_are_warned_about() {
    let mut map = clean();
    let many = MAP_LAMPS_IN_SIGHT_BUDGET + 1;
    // All in West, under its roof: East's side of the middle Wall sees none of them.
    map.lamps = (0..many).map(|i| lamp(-7.0 + i as f32 * 0.1, 0.0)).collect();
    map.lamps.push(lamp(4.0, 0.0));
    let report = report(&map);
    let found: Vec<_> = report.findings.iter().filter(|f| matches!(f.check, Check::TooManyLampsInSight { .. })).collect();
    // Said once, for the worst spot.
    assert_eq!(found.len(), 1, "{:#?}", report.findings);
    assert!(matches!(found[0].check, Check::TooManyLampsInSight { lamps, .. } if lamps >= many));
    assert!(found[0].at.is_some_and(|spot| spot.x < 0.5), "{:?}", found[0]);
    assert!(report.playable());
}

#[test]
fn lamps_behind_a_wall_are_not_seen() {
    let mut map = clean();
    map.doors.clear();
    map.openings.clear();
    map.walls.push(wall(v(-8.0, 20.0), v(8.0, 20.0)));
    let half = MAP_LAMPS_IN_SIGHT_BUDGET / 2 + 4;
    map.lamps = (0..half).map(|i| lamp(-6.0 + i as f32 * 0.1, 0.0)).chain((0..half).map(|i| lamp(4.0 + i as f32 * 0.1, 0.0))).collect();
    assert!(!report(&map).findings.iter().any(|f| matches!(f.check, Check::TooManyLampsInSight { .. })));
}

#[test]
fn far_too_many_lamps_are_warned_about_without_counting_sight() {
    let mut map = clean();
    map.lamps = vec![lamp(-4.0, 0.0); MAP_LAMP_BUDGET + 1];
    map.lamps.push(lamp(4.0, 0.0));
    warns(&map, Check::OverLampBudget { lamps: MAP_LAMP_BUDGET + 2, budget: MAP_LAMP_BUDGET }, Place::Map);
    assert!(!report(&map).findings.iter().any(|f| matches!(f.check, Check::TooManyLampsInSight { .. })));
}

// ---- the whole ----

#[test]
fn a_map_that_cant_be_played_can_still_be_saved_and_loads_with_the_same_findings() {
    let temp = TempDir::new("validate-save");
    let mut map = clean();
    map.seats.clear();
    store(&temp.0, &map).unwrap();
    let loaded = crate::storage::map_file::load::load_dir(&temp.0, MapSource::Player).unwrap();
    assert_eq!(loaded.validate(), validate(&map, MapSource::Player, &temp.0));
    assert!(!loaded.validate().playable());
}

#[test]
fn a_report_keeps_errors_and_warnings_apart() {
    let mut map = clean();
    map.seats.pop();
    map.lamps.pop();
    let report = report(&map);
    assert_eq!(report.errors().map(|f| f.check.clone()).collect::<Vec<_>>(), [Check::TooFewSeats(3)]);
    assert_eq!(report.warnings().map(|f| f.check.clone()).collect::<Vec<_>>(), [Check::ZoneWithoutLamps]);
}

#[test]
fn findings_say_where_they_are_and_repeat() {
    let mut map = clean();
    map.doors.clear();
    map.seats[0] = at(4.0, 0.0);
    let first = report(&map);
    assert_eq!(first, report(&map));
    let seat = first.findings.iter().find(|f| f.check == Check::SeatOutsideStart).unwrap();
    assert_eq!(seat.at, Some(Vec3::new(4.0, 0.0, 0.0)));
    assert_eq!(seat.to_string(), "Seat(0) at (4.0, 0.0, 0.0): the Seat isn't in the first Zone");
    let zone = first.findings.iter().find(|f| f.check == Check::ZoneUnreachable).unwrap();
    assert!(zone.at.is_some_and(|spot| spot.x > 0.0), "{zone}");
}

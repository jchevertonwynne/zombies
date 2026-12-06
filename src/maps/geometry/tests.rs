use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use uuid::Uuid;

use super::convert::{from_layout, ramp};
use super::*;
use crate::economy::buy::Buyable;
use crate::enemies::nav::zone_at;
use crate::layers::GameLayer;
use crate::maps::door::{Door, OpensOnLinks};
use crate::maps::map::{BoxGap, MapId, SpawnKind, SpawnPoint, porting};
use crate::players::player::headless::{Sample, Sim};
use crate::storage::map_file::model::{self, DoorKind, Mount, Opening, Wall, Window, Zone};
use crate::tuning::*;

const A: ZoneId = ZoneId(0);
const B: ZoneId = ZoneId(1);

fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

/// A Zone over the box `min`..`max` with its floor at `floor` and its top at `top`.
fn room(min: Vec2, max: Vec2, floor: f32, top: f32) -> Zone {
    Zone { name: "Room".into(), floor: Footprint::rect(min, max, floor), top, ..default() }
}

fn wall(from: Vec2, to: Vec2) -> Wall {
    Wall { from: from.to_array(), to: to.to_array(), base: [0.0; 2], height: 4.0, thickness: 0.4, ..default() }
}

fn on(wall: u32, at: f32) -> OnWall {
    OnWall { wall, at }
}

fn map_of(zones: Vec<Zone>) -> MapFile {
    let mut map = MapFile::new(Uuid::nil(), "Ada", "Test");
    map.zones = zones;
    map
}

/// A world with physics and nothing in it.
fn bare_world() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin, PhysicsPlugins::default()))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>();
    app.finish();
    app.cleanup();
    app
}

fn build_into(world: &mut World, map: &MapFile) {
    let geometry = Geometry::new(map);
    let map = map.clone();
    world
        .run_system_once(move |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
            spawn::spawn(&mut commands, &mut meshes, &mut materials, &map, &geometry);
        })
        .unwrap();
}

/// `map` built, with its colliders ready to be asked about.
fn built(map: &MapFile) -> App {
    let mut app = bare_world();
    build_into(app.world_mut(), map);
    app.update();
    app
}

/// How far a ray from `from` toward `toward` goes before it hits something on `layers`.
fn ray(app: &mut App, from: Vec3, toward: Dir3, layers: impl Into<LayerMask>) -> Option<f32> {
    let filter = SpatialQueryFilter::from_mask(layers.into());
    app.world_mut()
        .run_system_once(move |spatial: SpatialQuery| spatial.cast_ray(from, toward, 100.0, true, &filter).map(|hit| hit.distance))
        .unwrap()
}

/// The height of the first floor under `from`.
fn floor_under(app: &mut App, from: Vec3) -> Option<f32> {
    ray(app, from, Dir3::NEG_Y, GameLayer::World).map(|distance| from.y - distance)
}

/// Sample coordinates from `lo` to `hi`, `step` apart and clear of round numbers.
fn along(lo: f32, hi: f32, step: f32) -> impl Iterator<Item = f32> {
    (0..((hi - lo) / step) as usize + 1).map(move |i| lo + 0.0137 + i as f32 * step)
}

#[test]
fn a_box_footprint_matches_the_old_box() {
    for map in MapId::ALL {
        let layout = map.layout();
        let file = from_layout(map);
        let index = ZoneIndex::new(&file.zones);
        // Every height anything is at: round each Zone's floor, its volume's foot and its top.
        let mut heights: Vec<f32> = layout
            .zone_ids()
            .flat_map(|zone| {
                let (floor, (lo, hi)) = (layout.floor(zone), layout.volume(zone));
                [floor - 0.2, floor + 0.05, floor + 0.9, floor + 2.5, floor - 0.55, lo.y + 0.01, hi.y - 0.01, hi.y + 0.01]
            })
            .collect();
        heights.sort_by(f32::total_cmp);
        heights.dedup_by(|a, b| (*a - *b).abs() < 0.005);
        let (min, max) = layout.plan;
        let half = Vec3::new(PLAYER_RADIUS, 0.9, PLAYER_RADIUS);
        let mut found = 0;
        for x in along(min.x, max.x, 0.83) {
            for z in along(min.y, max.y, 0.83) {
                for &y in &heights {
                    let at = Vec3::new(x, y, z);
                    let (old, new) = (zone_at(map, at), index.zone_at(at));
                    // The old box reaches down by its deepest well all over; a Footprint only
                    // where the well is. Below the floor elsewhere is inside the floor itself.
                    let buried = old.is_some_and(|zone| {
                        let over = layout.sunken.iter().filter(|s| s.zone == zone && at.xz().cmpge(s.min).all() && at.xz().cmple(s.max).all());
                        y < layout.floor(zone) - over.map(|s| s.depth).fold(0.0, f32::max) - zones::FLOOR_SLACK
                    });
                    if buried {
                        assert!(new.is_none() || new == old, "{at} on the {}: {old:?} became {new:?}", map.name());
                        continue;
                    }
                    assert_eq!(new, old, "at {at} on the {}", map.name());
                    let Some(zone) = old else { continue };
                    found += 1;
                    // A whole body is in the Zone alike, standing on its floor.
                    let (lo, hi) = (at - half.with_y(0.0), at + half.with_y(1.8));
                    if y >= layout.floor(zone) {
                        assert_eq!(index.holds(zone, lo, hi), layout.holds(zone, lo, hi), "a body at {at} in {} on the {}", layout.zone_name(zone), map.name());
                    }
                }
            }
        }
        assert!(found > 100, "hardly sampled the {}", map.name());
    }
}

#[test]
fn zone_at_finds_the_triangle() {
    // Two Zones that share a slanted edge, the second climbing away from it.
    let first = Zone {
        floor: Footprint { vertices: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]], triangles: vec![[0, 1, 2]] },
        top: 3.0,
        ..default()
    };
    let second = Zone {
        floor: Footprint { vertices: vec![[10.0, 0.0, 0.0], [10.0, 10.0, 4.0], [0.0, 10.0, 0.0]], triangles: vec![[0, 1, 2]] },
        top: 8.0,
        ..default()
    };
    let geometry = Geometry::new(&map_of(vec![first, second]));
    assert_eq!(geometry.zone_at(Vec3::new(2.0, 1.0, 2.0)), Some(A));
    assert_eq!(geometry.zone_at(Vec3::new(8.0, 3.0, 8.0)), Some(B));
    // Inside the box round the first triangle, but not the triangle.
    assert_eq!(geometry.zone_at(Vec3::new(6.0, 0.1, 6.0)), None, "under the second's sloped floor");
    // The second's floor is 3.2 m up there.
    assert_eq!(geometry.zone_at(Vec3::new(9.0, 2.0, 9.0)), None);
    assert_eq!(geometry.zone_at(Vec3::new(9.0, 3.5, 9.0)), Some(B));
    assert_eq!(geometry.zone_at(Vec3::new(2.0, 3.5, 2.0)), None, "over the first's top");
    assert_eq!(geometry.zone_at(Vec3::new(-0.5, 1.0, 5.0)), None);
    assert_eq!(geometry.zone_at(Vec3::new(500.0, 1.0, 500.0)), None);
    // A body is in a Zone once all the ground it covers is the Zone's.
    let body = |x: f32, z: f32| (Vec3::new(x - 0.35, 0.0, z - 0.35), Vec3::new(x + 0.35, 1.8, z + 0.35));
    let (lo, hi) = body(3.0, 3.0);
    assert!(geometry.zones.holds(A, lo, hi));
    let (lo, hi) = body(5.0, 5.0);
    assert!(!geometry.zones.holds(A, lo, hi) && !geometry.zones.holds(B, lo, hi));
    assert_eq!(geometry.zones.track(B, body(3.0, 3.0).0, body(3.0, 3.0).1), A);
    assert_eq!(geometry.zones.track(B, lo, hi), B, "straddling, they stay");
}

#[test]
fn zone_at_looks_past_a_huge_triangle_and_a_crowd_of_small_ones() {
    let mut zones: Vec<Zone> = (0..200).map(|i| room(v(i as f32, 0.0), v(i as f32 + 1.0, 1.0), 0.0, 3.0)).collect();
    zones.push(room(v(-9000.0, 5.0), v(9000.0, 9000.0), 0.0, 3.0));
    let index = ZoneIndex::new(&zones);
    assert_eq!(index.zone_at(Vec3::new(123.5, 1.0, 0.5)), Some(ZoneId(123)));
    assert_eq!(index.zone_at(Vec3::new(4000.0, 1.0, 4000.0)), Some(ZoneId(200)));
}

#[test]
fn a_window_cuts_its_wall_and_faces_out() {
    // A room south of z = 0, its north wall drawn each way round.
    for (from, to) in [(v(0.0, 0.0), v(10.0, 0.0)), (v(10.0, 0.0), v(0.0, 0.0))] {
        let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 8.0), 0.0, 4.0)]);
        map.walls = vec![wall(from, to)];
        map.windows = vec![Window { on: on(0, 5.0), riser: None, boards: 3, out_back: None }];
        let geometry = Geometry::new(&map);
        assert_eq!(geometry.problems, []);
        let window = &geometry.windows[0];
        assert_eq!((window.barrier, window.zone, window.out), (BarrierId(0), A, v(0.0, -1.0)));
        assert!(window.centre.distance(Vec3::new(5.0, 0.0, 0.0)) < 1e-4);
        // The default Riser is outside it, on the floor it lets onto.
        assert!(window.spawn.distance(Vec3::new(5.0, 0.0, -2.0)) < 1e-4, "{}", window.spawn);
        assert!(window.riser.height_at(v(5.0, -2.0)).is_some());
        assert!(geometry.zone_at(window.spawn + Vec3::Y).is_none());

        let mut app = built(&map);
        let north = |app: &mut App, x: f32, y: f32, layer: GameLayer| ray(app, Vec3::new(x, y, 3.0), Dir3::NEG_Z, layer);
        // The Sill is wall; the opening above it stops only the Player; over it is wall again.
        assert!(north(&mut app, 5.0, 0.5, GameLayer::World).is_some(), "no Sill");
        assert_eq!(north(&mut app, 5.0, 1.5, GameLayer::World), None, "the Wall isn't cut");
        assert!(north(&mut app, 5.0, 1.5, GameLayer::Window).is_some(), "the Player can get out");
        assert!(north(&mut app, 5.0, 3.0, GameLayer::World).is_some(), "nothing over the window");
        assert!(north(&mut app, 2.0, 1.5, GameLayer::World).is_some(), "no Wall beside it");
        let spawns: Vec<_> = app.world_mut().query::<(&SpawnPoint, &Transform)>().iter(app.world()).map(|(s, t)| (s.zone, s.kind, t.translation)).collect();
        assert_eq!(spawns.len(), 1);
        assert_eq!((spawns[0].0, spawns[0].1), (A, SpawnKind::Window(BarrierId(0))));
    }
}

#[test]
fn a_window_keeps_the_riser_the_map_gives_it() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 8.0), 0.0, 4.0)]);
    map.walls = vec![wall(v(0.0, 0.0), v(10.0, 0.0))];
    let riser = Footprint::rect(v(2.0, -6.0), v(4.0, -4.0), -1.0);
    map.windows = vec![Window { on: on(0, 5.0), riser: Some(riser.clone()), boards: 6, out_back: None }];
    let window = &Geometry::new(&map).windows[0];
    assert_eq!(window.riser, riser);
    assert!(window.spawn.distance(Vec3::new(3.0, -1.0, -5.0)) < 1e-4);
}

#[test]
fn a_door_joins_the_zones_either_side() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(8.0, 10.0), 0.0, 4.0), room(v(8.0, 0.0), v(16.0, 10.0), 0.0, 4.0)]);
    map.walls = vec![wall(v(8.0, 0.0), v(8.0, 10.0))];
    map.doors = vec![model::Door { on: on(0, 3.0), cost: 750, kind: DoorKind::Bought, joins: None, gate: false }];
    map.openings = vec![Opening { on: on(0, 7.5), width: 2.0, height: None }];
    let geometry = Geometry::new(&map);
    assert_eq!(geometry.problems, []);
    let joins = geometry.doors[0].joins.unwrap();
    assert!(joins == (A, B) || joins == (B, A), "{joins:?}");
    assert_eq!(geometry.fixed_joins.len(), 1);

    let mut app = built(&map);
    let east = |app: &mut App, z: f32, y: f32| ray(app, Vec3::new(6.0, y, z), Dir3::X, GameLayer::World);
    let door = east(&mut app, 3.0, 1.0).expect("the Door is solid while shut");
    assert!((door - 1.875).abs() < 1e-3, "the Door's slab is thinner than the Wall: {door}");
    assert_eq!(east(&mut app, 7.5, 1.0), None, "the Opening is open");
    assert!((east(&mut app, 7.5, 3.5).unwrap() - 1.8).abs() < 1e-3, "no Wall over the Opening");
    let doors: Vec<_> = app.world_mut().query::<(&Door, &Buyable)>().iter(app.world()).map(|(d, b)| (d.joins, d.price, d.open, b.price)).collect();
    assert_eq!(doors, [(Some(joins), Some(750), false, Some(750))]);
}

#[test]
fn a_door_onto_stairs_outside_every_zone_names_what_it_joins() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(8.0, 10.0), 0.0, 4.0), room(v(12.0, 0.0), v(16.0, 10.0), 4.0, 8.0)]);
    map.walls = vec![wall(v(8.0, 0.0), v(8.0, 10.0))];
    let door = |joins| model::Door { on: on(0, 5.0), cost: 500, kind: DoorKind::Bought, joins, gate: false };
    map.doors = vec![door(Some((0, 1)))];
    let geometry = Geometry::new(&map);
    assert_eq!((geometry.doors[0].joins, geometry.problems), (Some((A, B)), vec![]));
    map.doors = vec![door(Some((0, 9)))];
    assert_eq!(Geometry::new(&map).problems, [Problem::DoorSides(0)]);
}

#[test]
fn power_and_linked_doors_cannot_be_bought() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(8.0, 10.0), 0.0, 4.0), room(v(8.0, 0.0), v(16.0, 10.0), 0.0, 4.0)]);
    map.walls = vec![wall(v(8.0, 0.0), v(8.0, 10.0))];
    map.doors = vec![model::Door { on: on(0, 2.0), cost: 0, kind: DoorKind::Power, joins: None, gate: false }, model::Door { on: on(0, 7.0), cost: 0, kind: DoorKind::Linked, joins: None , gate: false }];
    let mut app = built(&map);
    let mut doors: Vec<_> = app.world_mut().query::<(&Door, Has<Buyable>, Has<OpensOnLinks>)>().iter(app.world()).map(|(d, buyable, linked)| (d.price, buyable, linked)).collect();
    doors.sort();
    assert_eq!(doors, [(None, false, false), (None, true, true)]);
}

#[test]
fn stacked_zones_each_get_their_floor() {
    // A room, and another a storey over half of it.
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 10.0), 0.0, 4.0), room(v(0.0, 0.0), v(5.0, 10.0), 4.0, 8.0)]);
    map.zones[0].indoor = true;
    let geometry = Geometry::new(&map);
    for (at, zone) in [((2.0, 0.0, 5.0), A), ((2.0, 3.5, 5.0), A), ((2.0, 3.8, 5.0), B), ((2.0, 4.0, 5.0), B), ((2.0, 7.0, 5.0), B), ((8.0, 3.9, 5.0), A)] {
        assert_eq!(geometry.zone_at(at.into()), Some(zone), "at {at:?}");
    }
    assert_eq!(geometry.zone_at(Vec3::new(8.0, 5.0, 5.0)), None);
    let mut app = built(&map);
    assert!((floor_under(&mut app, Vec3::new(2.0, 2.0, 5.0)).unwrap() - 0.0).abs() < 1e-3);
    assert!((floor_under(&mut app, Vec3::new(2.0, 6.0, 5.0)).unwrap() - 4.0).abs() < 1e-3);
    // The ceiling is only drawn, so the one floor overhead is the upper Zone's.
    assert!((ray(&mut app, Vec3::new(8.0, 1.0, 5.0), Dir3::Y, GameLayer::World)).is_none());

    // And a Player stands on each.
    let mut sim = Sim::build(MapId::Greybox, 144.0, |world| build_into(world, &map));
    for floor in [0.0, 4.0] {
        sim.place(Vec3::new(2.0, floor, 5.0), 0.0);
        let still = sim.run_secs(0.5);
        let last = still.last().unwrap();
        assert!(last.grounded && (feet(last) - floor).abs() < 0.05, "not standing at {floor}: {}", last.pos);
    }
}

fn feet(sample: &Sample) -> f32 {
    sample.pos.y - (PLAYER_RADIUS + PLAYER_CAPSULE_LENGTH / 2.0)
}

#[test]
fn raised_sunken_and_infill_footprints_are_solid() {
    let mut zone = room(v(0.0, 0.0), v(4.0, 12.0), 0.0, 4.0);
    // A floor with a Sunken area in the hole it leaves.
    zone.sunken = vec![Footprint::rect(v(4.0, 0.0), v(8.0, 12.0), -1.0)];
    zone.raised = vec![Footprint { vertices: vec![[0.5, 1.0, 0.6], [3.5, 1.0, 0.6], [0.5, 4.0, 0.6]], triangles: vec![[0, 1, 2]] }];
    zone.infills = vec![Footprint::rect(v(0.5, 8.0), v(2.0, 10.0), 0.0)];
    let map = map_of(vec![zone]);
    assert_eq!(Geometry::new(&map).zone_at(Vec3::new(6.0, -0.9, 5.0)), Some(A));
    let mut app = built(&map);
    for (x, z, floor) in [(3.0, 6.0, 0.0), (6.0, 6.0, -1.0), (1.0, 1.5, 0.6), (3.0, 3.5, 0.0), (1.0, 9.0, 4.0)] {
        let hit = floor_under(&mut app, Vec3::new(x, 5.0, z)).unwrap();
        assert!((hit - floor).abs() < 1e-3, "at {x}, {z}: {hit}, not {floor}");
    }
    // The well's side is solid.
    assert!(ray(&mut app, Vec3::new(6.0, -0.5, 6.0), Dir3::NEG_X, GameLayer::World).is_some_and(|d| (d - 2.0).abs() < 1e-3));
}

#[test]
fn a_sloped_wall_climbs_with_its_base() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 8.0), 0.0, 6.0)]);
    map.walls = vec![Wall { base: [0.0, 2.0], height: 3.0, ..wall(v(0.0, 0.0), v(10.0, 0.0)) }];
    map.openings = vec![Opening { on: on(0, 5.0), width: 2.0, height: Some(2.0) }];
    let mut app = built(&map);
    let north = |app: &mut App, x: f32, y: f32| ray(app, Vec3::new(x, y, 3.0), Dir3::NEG_Z, GameLayer::World).is_some();
    assert!(north(&mut app, 1.0, 0.3) && !north(&mut app, 1.0, 0.1), "the base at x = 1 is 0.2 m up");
    assert!(north(&mut app, 9.0, 4.7) && !north(&mut app, 9.0, 4.9), "the top at x = 9 is 4.8 m up");
    assert!(!north(&mut app, 5.0, 2.0), "the Opening");
    assert!(north(&mut app, 5.0, 3.5), "over the Opening");
}

#[test]
fn a_wall_weapon_hangs_on_the_face_it_is_mounted_on() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 8.0), 0.0, 4.0)]);
    map.walls = vec![wall(v(0.0, 0.0), v(10.0, 0.0))];
    // The front of this Wall looks north, out of the room.
    let mount = |back| model::Machine { kind: "Olympia".into(), cost: 500, mount: Some(Mount { on: on(0, 3.0), back, height: None }), ..default() };
    map.machines.wall_weapons = vec![mount(true), mount(false)];
    map.machines.equipment_walls = vec![model::Machine { mount: Some(Mount { on: on(0, 7.0), back: true, height: Some(1.0) }), ..default() }];
    let geometry = Geometry::new(&map);
    let hung = &geometry.wall_weapons[0];
    assert_eq!((hung.zone, hung.facing, hung.kind.as_str()), (A, v(0.0, 1.0), "Olympia"));
    assert!(hung.centre.distance(Vec3::new(3.0, MOUNT_HEIGHT, 0.2)) < 1e-4, "{}", hung.centre);
    assert!(geometry.equipment_walls[0].centre.distance(Vec3::new(7.0, 1.0, 0.2)) < 1e-4);
    assert_eq!(geometry.problems, [Problem::BadWallWeapon(1)]);
}

#[test]
fn a_mount_high_on_a_tall_wall_hangs_in_the_zone_at_its_height() {
    // Two rooms one over the other, and one Wall climbing past both from the lower floor.
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 8.0), 0.0, 4.0), room(v(0.0, 0.0), v(10.0, 8.0), 4.0, 8.0)]);
    map.walls = vec![Wall { height: 8.0, ..wall(v(10.0, 0.0), v(0.0, 0.0)) }];
    let mount = |height| model::Machine { mount: Some(Mount { on: on(0, 5.0), back: false, height: Some(height) }), ..default() };
    map.machines.wall_weapons = vec![mount(1.5), mount(5.5)];
    let geometry = Geometry::new(&map);
    assert_eq!(geometry.wall_weapons.iter().map(|hung| hung.zone).collect::<Vec<_>>(), [A, ZoneId(1)]);
}

#[test]
fn what_cannot_be_built_is_listed_not_panicked_over() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 8.0), 0.0, 4.0)]);
    map.zones[0].raised = vec![
        Footprint { vertices: vec![[f32::NAN, 0.0, 0.0]; 3], triangles: vec![[0, 1, 2], [7, 8, 9]] },
        Footprint { vertices: vec![[1.0, 1.0, 0.0], [2.0, 1.0, 0.0], [3.0, 1.0, 0.0]], triangles: vec![[0, 1, 2]] },
    ];
    // Steeper than the movement step climbs.
    map.zones[0].ramps = vec![model::Ramp { footprint: Footprint { vertices: vec![[1.0, 1.0, 0.0], [2.0, 1.0, 3.0], [1.0, 2.0, 0.0]], triangles: vec![[0, 1, 2]] }, ..default() }];
    map.walls = vec![wall(v(0.0, 0.0), v(10.0, 0.0)), wall(v(1.0, 1.0), v(1.0, 1.0)), Wall { height: f32::INFINITY, ..wall(v(0.0, 8.0), v(10.0, 8.0)) }];
    map.windows = vec![
        Window { on: on(0, 3.0), ..default() },
        Window { on: on(0, 3.5), ..default() },
        Window { on: on(0, 9.9), ..default() },
        Window { on: on(40, 1.0), ..default() },
        Window { on: on(0, f32::NAN), ..default() },
        Window { on: on(0, 7.0), ..default() },
    ];
    map.doors = vec![model::Door { on: on(0, 5.0), cost: 10, ..default() }];
    let geometry = Geometry::new(&map);
    use Problem::*;
    assert_eq!(
        geometry.problems,
        [SteepFloor(A), BadWall(1), BadWall(2), WindowDoesNotFit(1), WindowDoesNotFit(2), WindowDoesNotFit(3), WindowDoesNotFit(4), DoorSides(0)]
    );
    // Barriers keep the numbers the file gives them.
    assert_eq!(geometry.windows.iter().map(|w| w.barrier).collect::<Vec<_>>(), [BarrierId(0), BarrierId(5)]);
    let _ = built(&map);
}

// ---- converted box Maps ----

#[test]
fn a_converted_maps_floors_match_the_box_floors() {
    for map in MapId::ALL {
        let layout = map.layout();
        let mut file = from_layout(map);
        file.walls.clear();
        file.windows.clear();
        file.doors.clear();
        file.openings.clear();
        let mut old = bare_world();
        porting::spawn_floors(old.world_mut(), map);
        old.update();
        let mut new = built(&file);
        let mut compared = 0;
        for zone in layout.zone_ids() {
            let (lo, hi) = layout.volume(zone);
            let floor = layout.floor(zone);
            for x in along(lo.x, hi.x, 1.37) {
                for z in along(lo.z, hi.z, 1.37) {
                    for up in [0.5, 3.0] {
                        let from = Vec3::new(x, floor + up, z);
                        let (a, b) = (floor_under(&mut old, from), floor_under(&mut new, from));
                        // A ramp's slab ends square to its face in a box Map and upright here,
                        // which differs only under its foot.
                        let same = match (a, b) {
                            (Some(a), Some(b)) => (a - b).abs() < 0.01,
                            (a, b) => a == b,
                        };
                        assert!(same, "from {from} on the {}: {a:?} became {b:?}", map.name());
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 100);
    }
}

/// Every collider's box and layers, rounded to millimetres and sorted.
fn colliders(app: &mut App) -> Vec<(u32, [i64; 6])> {
    let world = app.world_mut();
    let mut out: Vec<_> = world
        .query::<(&Collider, &Transform, &CollisionLayers)>()
        .iter(world)
        .map(|(collider, at, layers)| {
            let aabb = collider.aabb(at.translation, at.rotation, 0.0);
            let mm = |v: f32| (v * 1000.0).round() as i64;
            (layers.memberships.0, [mm(aabb.min.x), mm(aabb.min.y), mm(aabb.min.z), mm(aabb.max.x), mm(aabb.max.y), mm(aabb.max.z)])
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_converted_maps_walls_match_the_box_walls() {
    for map in MapId::ALL {
        let calls = porting::wall_calls(map);
        let mut old = bare_world();
        porting::spawn_walls(old.world_mut(), map, &calls);
        let mut file = from_layout(map);
        file.zones.iter_mut().for_each(|zone| *zone = Zone { floor: zone.floor.clone(), sunken: zone.sunken.clone(), top: zone.top, ..default() });
        let geometry = Geometry::new(&file);
        let unbuilt: Vec<_> = geometry.problems.iter().filter(|p| matches!(p, Problem::BadWall(_) | Problem::WindowDoesNotFit(_) | Problem::DoorDoesNotFit(_) | Problem::OpeningDoesNotFit(_) | Problem::WindowSides(_))).collect();
        assert!(unbuilt.is_empty(), "on the {}: {unbuilt:?}", map.name());
        // The walls alone: no floors, and no Zones to build them for.
        let mut new = bare_world();
        let alone = file.clone();
        let walls = Geometry { zones: default(), ..geometry };
        new.world_mut()
            .run_system_once(move |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
                let mut walls_only = alone.clone();
                walls_only.zones.clear();
                walls_only.ground.clear();
                spawn::spawn(&mut commands, &mut meshes, &mut materials, &walls_only, &walls);
            })
            .unwrap();
        let (a, b) = (colliders(&mut old), colliders(&mut new));
        assert!(a.len() > 20, "no walls on the {}", map.name());
        // Within a couple of millimetres, box for box.
        assert_eq!(a.len(), b.len(), "on the {}", map.name());
        let mut left = b.clone();
        for wanted in &a {
            let found = left.iter().position(|got| got.0 == wanted.0 && got.1.iter().zip(wanted.1).all(|(x, y)| (x - y).abs() <= 2));
            let found = found.unwrap_or_else(|| panic!("no collider {wanted:?} on the {}", map.name()));
            left.swap_remove(found);
        }
    }
}

#[test]
fn a_converted_maps_windows_face_out_and_its_doors_join_the_same_zones() {
    for map in MapId::ALL {
        let layout = map.layout();
        let geometry = Geometry::new(&from_layout(map));
        assert_eq!(geometry.windows.len(), layout.windows.len(), "on the {}: {:?}", map.name(), geometry.problems);
        for window in &geometry.windows {
            let (zone, centre, out) = layout.windows[usize::from(window.barrier.0)];
            assert_eq!(window.zone, zone, "window {} on the {}", window.barrier.0, map.name());
            assert!(window.centre.distance(centre) < 1e-3 && window.out.distance(out) < 1e-3, "window {} on the {}", window.barrier.0, map.name());
        }
        let wanted: Vec<_> = porting::wall_calls(map)
            .iter()
            .flat_map(|call| call.gaps.iter())
            .filter_map(|&(_, gap)| match gap {
                BoxGap::Door(joins, _) | BoxGap::LinkedDoor(joins) => Some(joins),
                BoxGap::Gate(..) | BoxGap::PowerGate(_) => Some(None),
                _ => None,
            })
            .collect();
        assert_eq!(wanted.len(), geometry.doors.len(), "on the {}", map.name());
        for (door, wanted) in geometry.doors.iter().zip(wanted) {
            // A Swing Bridge's and a Lock Gate's gates join nothing of their own (the bridge's
            // Rest does), which is the mechanics' to say.
            let Some((a, b)) = wanted else { continue };
            let got = door.joins;
            assert!(got == Some((a, b)) || got == Some((b, a)), "the Door at {} on the {}: {got:?}, not {:?}", door.run.point(door.cut.middle(), 0.0), map.name(), (a, b));
        }
    }
}

// ---- movement ----

/// The same inputs on a box-built `slope` and on its Footprint, each with a floor at its foot and
/// a landing at its head: up at a walk and back down at a sprint.
fn walk_a_slope(mut sim: Sim, slope: &crate::maps::map::Slope) -> Vec<Sample> {
    let up = Vec3::new(slope.up.x, 0.0, slope.up.y);
    let yaw = f32::atan2(-up.x, -up.z);
    sim.place(slope.foot - up * 1.5, yaw);
    sim.hold(&[KeyCode::KeyW]);
    let mut samples = sim.run_secs((slope.run + 2.5) / PLAYER_WALK_SPEED);
    sim.place(slope.foot + up * (slope.run + 1.5) + Vec3::Y * slope.rise, yaw + std::f32::consts::PI);
    sim.hold(&[KeyCode::KeyW, KeyCode::ShiftLeft]);
    samples.extend(sim.run_secs((slope.run + 2.5) / PLAYER_SPRINT_SPEED));
    samples
}

#[test]
fn movement_on_a_sloped_footprint_matches_movement_on_the_old_slope() {
    let mut walked = 0;
    for map in MapId::ALL {
        for slope in map.layout().slopes {
            let along = slope.up;
            let across = Vec2::new(along.y.abs(), along.x.abs()) * (slope.width + 1.0) / 2.0;
            let foot = v(slope.foot.x, slope.foot.z);
            // Four metres of floor at the foot and of landing at the head.
            let flats = [(foot - along * 4.0, foot, slope.foot.y), (foot + along * slope.run, foot + along * (slope.run + 4.0), slope.foot.y + slope.rise)]
                .map(|(a, b, y)| (a.min(b) - across, a.max(b) + across, y));
            let blocks = flats.map(|(min, max, y)| (Vec3::new(max.x - min.x, 0.2, max.y - min.y), Vec3::new((min.x + max.x) / 2.0, y - 0.1, (min.y + max.y) / 2.0)));
            let old = Sim::build(MapId::Greybox, 144.0, |world| porting::spawn_slope(world, map, slope, &blocks));
            let mut file = map_of(vec![Zone { ramps: vec![ramp(slope)], top: 50.0, ..default() }]);
            file.ground = flats.map(|(min, max, y)| model::Ground { footprint: Footprint::rect(min, max, y), material: None }).to_vec();
            assert_eq!(Geometry::new(&file).problems, [], "the slope at {} on the {}", slope.foot, map.name());
            let new = Sim::build(MapId::Greybox, 144.0, |world| build_into(world, &file));
            let (old, new) = (walk_a_slope(old, slope), walk_a_slope(new, slope));
            let apart = old.iter().zip(&new).map(|(a, b)| a.pos.distance(b.pos)).fold(0.0, f32::max);
            // A frame at a crest can differ by the physics' rounding.
            assert!(apart < 0.03, "{apart} m apart on the slope at {} on the {}", slope.foot, map.name());
            assert!(old.iter().zip(&new).all(|(a, b)| a.grounded == b.grounded && a.sprinting == b.sprinting), "grounded differently on the slope at {} on the {}", slope.foot, map.name());
            // And it was really climbed.
            let top = new.iter().map(feet).fold(f32::MIN, f32::max);
            assert!((top - (slope.foot.y + slope.rise)).abs() < 0.1, "only reached {top} on the slope at {} on the {}", slope.foot, map.name());
            walked += 1;
        }
    }
    assert!(walked > 20, "{walked}");
}

/// Every Jump Pad of every box Map, on the Map's floors and walls as Footprints and Walls: it
/// throws, and lands the Player where it aims, as on the boxes.
#[test]
fn a_jump_pad_throws_between_footprint_floors() {
    let mut thrown = 0;
    for map in MapId::ALL {
        for pad in map.layout().jump_pads {
            let file = from_layout(map);
            // Some pads land on decks the Map's `build` lays by hand, which are the ports' to
            // draw as Footprints.
            if floor_under(&mut built(&file), pad.to + Vec3::Y * 0.5).is_none_or(|floor| (floor - pad.to.y).abs() > 0.05) {
                continue;
            }
            let mut sim = Sim::build(map, 144.0, |world| build_into(world, &file));
            sim.place(pad.at, 0.0);
            let still = sim.run_secs(0.5);
            assert!(still.iter().all(|s| s.grounded), "no floor under the pad at {} on the {}", pad.at, map.name());
            sim.power_on();
            let flight = sim.run_secs(3.0);
            let landed = flight.last().unwrap();
            let at = landed.pos.with_y(feet(landed));
            assert!(landed.grounded && at.distance(pad.to) < 1.0, "the throw from {} on the {} landed at {at}, not {}", pad.at, map.name(), pad.to);
            thrown += 1;
        }
    }
    assert!(thrown > 0);
}

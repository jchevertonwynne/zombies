//! TEMPORARY: writes `assets/maps/archive/map.ron` from the Archive's Rust data and holds the two
//! to each other. Deleted with that data.

use std::path::PathBuf;

use bevy::ecs::system::SystemState;
use bevy::prelude::*;

use crate::economy::buy::Buyable;
use crate::enemies::nav::Gate;
use crate::maps::geometry::convert::from_layout;
use crate::storage::map_file::load;
use crate::storage::map_file::model::{self as m, Block, Footprint, Ground, Look, Machine, MapFile, Mount, OnWall, Paint, Placement, ZoneDressing};
use crate::storage::records::shipped_key;

use super::build::port_log::{BLOCKS, PLAYER_WALLS};
use super::build::{Builder, Gap};
use super::textures::Material;
use super::*;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/maps/archive")
}

fn rgb(colour: Color) -> [f32; 3] {
    let c = colour.to_srgba();
    [c.red, c.green, c.blue]
}

fn paint(p: Palette) -> Paint {
    Paint { floor: rgb(p.floor), wall: rgb(p.wall), trim: rgb(p.trim), light: rgb(p.light) }
}

fn name_of(material: Material) -> String {
    material.def().0.to_string()
}

fn placement(at: Vec3, yaw: f32) -> Placement {
    Placement { at: at.to_array(), yaw }
}

fn yaw(x: f32, z: f32) -> f32 {
    let yaw = x.atan2(z);
    if yaw == 0.0 { 0.0 } else { yaw }
}

fn machine(at: Vec3, yaw: f32, kind: &str) -> Machine {
    Machine { at: placement(at, yaw), kind: kind.to_string(), ..default() }
}

/// Where on a Wall of `file` something with its centre at `centre`, facing `facing`, hangs.
fn mount(file: &MapFile, centre: Vec3, facing: Vec2) -> Mount {
    for (i, wall) in file.walls.iter().enumerate() {
        let (a, b) = (Vec2::from(wall.from), Vec2::from(wall.to));
        let along = (b - a).normalize();
        let normal = crate::maps::geometry::Run::new(wall).unwrap().normal();
        if facing.dot(normal).abs() < 0.99 {
            continue;
        }
        let ground = Vec2::new(centre.x, centre.z) - facing * (wall.thickness / 2.0) - a;
        let (at, off) = (ground.dot(along), ground.perp_dot(along));
        let height = centre.y - wall.base[0];
        if off.abs() < 0.01 && (0.0..=a.distance(b)).contains(&at) && (0.0..wall.height).contains(&height) {
            return Mount { on: OnWall { wall: i as u32, at }, back: facing.dot(normal) < 0.0, height: Some(height) };
        }
    }
    panic!("nothing to hang at {centre} facing {facing}");
}

type Blocks = Vec<(Vec3, Vec3, Color, Option<Material>)>;

/// What `layout` lays besides floors: its blocks, with what they are painted, its Player-only
/// walls, and everything it made, said as text.
fn laid(layout: &'static Layout) -> (Blocks, Vec<(Vec3, Vec3)>, Vec<String>) {
    BLOCKS.with(|log| log.borrow_mut().clear());
    PLAYER_WALLS.with(|log| log.borrow_mut().clear());
    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    let mut state: SystemState<(Commands, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>)> = SystemState::new(&mut world);
    {
        let (mut commands, mut meshes, mut materials) = state.get_mut(&mut world).unwrap();
        let mut b = Builder::new(&mut commands, &mut meshes, &mut materials, layout.windows, MapId::Archive);
        b.outside_floor = layout.outside.map(|o| o.floor);
        b.outside_wall = layout.outside.map(|o| o.wall);
        layout.lay(&mut b);
    }
    state.apply(&mut world);
    let mut things = Vec::new();
    let mut query = world.query::<Entity>();
    let entities: Vec<Entity> = query.iter(&world).collect();
    for e in entities {
        let r = world.entity(e);
        let Some(t) = r.get::<Transform>() else { continue };
        let mut said = format!("{:?} {:?} {:?}", t.translation, t.rotation, t.scale);
        if let Some(c) = r.get::<avian3d::prelude::Collider>() {
            let aabb = c.shape_scaled().compute_local_aabb();
            said += &format!(" solid {:?} {:?}", aabb, r.get::<avian3d::prelude::CollisionLayers>());
        }
        if let Some(handle) = r.get::<MeshMaterial3d<StandardMaterial>>() {
            let colour = world.resource::<Assets<StandardMaterial>>().get(&handle.0).unwrap().base_color.to_srgba().to_u8_array();
            said += &format!(" paint {colour:?}");
        }
        if let Some(textured) = r.get::<textures::Textured>() {
            said += &format!(" wears {:?}", textured.material);
        }
        if let Some(veneer) = r.get::<textures::Veneer>() {
            said += &format!(" veneer {:?}", veneer.0);
        }
        if let Some(mesh) = r.get::<Mesh3d>() {
            let mesh = world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
            said += &format!(" mesh {}", mesh.count_vertices());
        }
        if let Some(door) = r.get::<crate::maps::door::Door>() {
            said += &format!(" door {:?} {:?}", door.joins, door.price);
        }
        if let Some(buy) = r.get::<Buyable>() {
            said += &format!(" buy {:?} {:?} {:?}", buy.use_point, buy.price, buy.prompt);
        }
        things.push(rounded(said));
    }
    things.sort();
    (BLOCKS.with(|log| log.take()), PLAYER_WALLS.with(|log| log.take()), things)
}

fn convert() -> MapFile {
    let map = MapId::Archive;
    let layout: &'static Layout = &archive::ARCHIVE;
    assert!(map.layout().file.is_none(), "the converter runs against the Rust data");
    let mut file = from_layout(map);
    let key = shipped_key("Archive").unwrap();
    file.id = key.id;
    file.creator = key.creator;
    file.name = layout.name.to_string();
    file.description = layout.blurb.to_string();
    file.seats = layout.seats.iter().map(|&at| placement(at, 0.0)).collect();
    file.plan = Some((layout.plan.0.to_array(), layout.plan.1.to_array()));
    file.look = Look {
        preset: Some("lamplight".into()),
        sun: Some(layout.sun.to_array()),
        roofed: layout.roofed,
        outside: layout.outside.map(|o| m::Outside { floor: name_of(o.floor), wall: name_of(o.wall) }),
        ..default()
    };
    assert_eq!(format!("{:?}", layout.look), format!("{:?}", crate::maps::look::LAMPLIGHT));

    for (i, id) in layout.zone_ids().enumerate() {
        let palette = layout.dressing.palettes.iter().find(|(z, _)| *z == id).unwrap().1;
        let set = layout.dressing.materials.iter().find(|(z, _)| *z == id).unwrap().1;
        let rims = layout.sunken.iter().filter(|s| s.zone == id).enumerate().filter(|(_, s)| s.rim).map(|(n, _)| n as u32).collect();
        let props = set
            .props
            .iter()
            .map(|(kind, variants)| {
                let names = variants
                    .iter()
                    .map(|&variant| match variant.model {
                        None => name_of(variant.material),
                        Some(_) => NAMED_VARIANTS.iter().chain(&archive::dress::VARIANTS).find(|(_, known)| *known == variant).unwrap().0.to_string(),
                    })
                    .collect();
                (format!("{kind:?}"), names)
            })
            .collect();
        let zone = &mut file.zones[i];
        zone.material = Some(name_of(set.floor));
        zone.dressing = Some(ZoneDressing {
            paint: paint(palette),
            wall_material: Some(name_of(set.wall)),
            decals: set.decals.map(|family| format!("{family:?}")),
            props,
            raised: layout.raised_floors.iter().filter(|r| r.zone == id).map(|r| rgb(r.colour)).collect(),
            rims,
        });
        for (ramp, slope) in zone.ramps.iter_mut().zip(layout.slopes.iter().filter(|s| s.zone == id)) {
            ramp.paint = Some(rgb(slope.colour));
        }
    }

    // Each Door names its Zones in the order the Map always has: the first picks its frame's
    // paint.
    let mut doors = file.doors.iter_mut();
    for call in super::build::porting::wall_calls(map) {
        for (_, gap) in call.gaps {
            match gap {
                Gap::Door(joins, _) => doors.next().unwrap().joins = joins.map(|(a, b)| (a.0, b.0)),
                Gap::Gate(guards, _) => {
                    let door = doors.next().unwrap();
                    door.joins = Some((guards.0.0, guards.1.0));
                    door.gate = true;
                }
                Gap::Window | Gap::Open { .. } => {}
                _ => panic!("the Archive has only plain Doors and gates"),
            }
        }
    }
    assert!(doors.next().is_none());

    // The floors laid by hand outside every Zone: the thin slabs are ground, and the masses of
    // rock, parapets, decks and the rest are blocks.
    let (blocks, player_walls, _) = laid(layout);
    assert!(layout.outside.is_none(), "the Archive has no outside, so no ground");
    for (size, at, colour, material) in blocks {
        file.blocks.push(Block { at: at.to_array(), size: size.to_array(), paint: rgb(colour), material: material.map(name_of) });
    }
    file.player_walls = player_walls.into_iter().map(|(size, at)| m::PlayerWall { at: at.to_array(), size: size.to_array() }).collect();

    let spawns = [
        (layout.risers, m::SpawnKind::Riser),
        (layout.hellhound_spawns, m::SpawnKind::Hellhound),
        (layout.special_spawns, m::SpawnKind::Special),
        (layout.vents, m::SpawnKind::Vent),
        (layout.wading, m::SpawnKind::Wading),
    ];
    file.spawn_points = spawns.iter().flat_map(|&(list, kind)| list.iter().map(move |&(zone, at)| m::SpawnPoint { at: placement(at, 0.0), zone: zone.0, kind })).collect();
    file.props = layout
        .props
        .iter()
        .map(|prop| m::Prop { model: format!("{:?}", prop.kind), at: placement(prop.at, f32::from(prop.turn) * std::f32::consts::FRAC_PI_2), scale: 1.0, collider: Some("box".into()), size: Some(prop.size.to_array()) })
        .collect();
    file.lamps = layout.lamps.iter().map(|&(zone, at)| m::Lamp { at: at.to_array(), zone: Some(zone.0), ..default() }).collect();

    let machines = &layout.machines;
    assert!(machines.teleporter.is_none() && layout.ziplines.is_empty() && layout.generators.is_empty() && layout.jump_pads.is_empty());
    let switch = machines.power_switch.unwrap();
    file.machines = m::Machines {
        perk_machines: machines.perk_machines.iter().map(|&(perk, at, facing)| machine(at, yaw(facing.x, facing.z), perk.name())).collect(),
        pack_a_punch: vec![machine(machines.pack_a_punch, 0.0, "")],
        power_switch: Some(machine(switch.0, yaw(switch.1.x, switch.1.z), "")),
        box_locations: layout.box_locations.iter().map(|&(_, at, front)| machine(at, yaw(front.x, front.y), "")).collect(),
        wall_weapons: layout
            .wall_weapons
            .iter()
            .map(|&(weapon, _, centre, facing)| Machine { kind: format!("{weapon:?}"), mount: Some(mount(&file, centre, facing)), ..default() })
            .collect(),
        equipment_walls: machines
            .equipment_walls
            .iter()
            .map(|&(wall, _, centre, facing)| Machine { kind: format!("{wall:?}"), mount: Some(mount(&file, centre, Vec2::new(facing.x, facing.z))), ..default() })
            .collect(),
        traps: machines
            .traps
            .iter()
            .map(|&((from, to), doorway, switch)| Machine { at: placement(doorway, 0.0), settings: vec![("from".into(), from.0.to_string()), ("to".into(), to.0.to_string()), ("switch".into(), switch.to_string())], ..default() })
            .collect(),
        ..default()
    };
    shifting(&mut file, layout);
    file
}

/// The five Ranges as Pieces, and the hand nodes and Rest edges that make their Aisles ways through.
fn shifting(file: &mut MapFile, layout: &'static Layout) {
    use crate::maps::shifting::{Driver, Motion};
    file.mechanics.shifting = Some(m::Mechanic::default());
    file.mechanics.pieces = layout
        .shifting
        .iter()
        .map(|piece| m::Piece {
            zone: piece.zone.0,
            leaves: piece
                .leaves
                .iter()
                .map(|leaf| {
                    let Motion::Rail(rail) = leaf.motion else { panic!("a Range's Bookcases slide") };
                    m::Leaf { hinge: leaf.hinge.to_array(), size: leaf.size.to_array(), offset: leaf.offset.to_array(), rail: rail.to_array() }
                })
                .collect(),
            rests: piece.rests.iter().map(|rest| m::Rest { at: rest.at.to_vec(), joins: rest.joins.iter().map(|&(a, b)| (a.0, b.0)).collect() }).collect(),
            start: piece.start,
            wheels: match piece.driver {
                Driver::Wheels(wheels) => wheels.iter().map(|wheel| m::Wheel { zone: wheel.zone.0, at: wheel.at.to_array(), facing: wheel.facing.to_array(), rest: wheel.rest }).collect(),
                _ => panic!("a Range is rolled by Wheels"),
            },
            door: piece.door.map(|(a, b)| (a.0, b.0)),
        })
        .collect();
    // The hand graph's nodes in each Range (its mouths, its Aisles and the spot beyond its gate) are kept; the edges through the Aisles
    // are gated by their Rest, and the gate's Door edge comes from the Door in the wall. Everything else is the generator's.
    let names = ["r0", "ra", "rb", "rc", "rd"];
    let ranged = |name: &str| names.iter().position(|range| name.strip_prefix(range).is_some_and(|rest| rest.starts_with('_')));
    let at = |name: &str| layout.nav_nodes.iter().find(|(n, ..)| *n == name).map(|&(_, x, y, z)| [x, y, z]).unwrap();
    for &(name, x, y, z) in layout.nav_nodes {
        if ranged(name).is_some() {
            file.nav.added_nodes.push([x, y, z]);
        }
    }
    for &(a, b, gate) in layout.nav_edges {
        match gate {
            Gate::Rest(piece, rest) => file.nav.rest_edges.push(m::RestEdge { a: at(a), b: at(b), piece: piece.0, rest }),
            Gate::Door(..) if ranged(a).is_some() || ranged(b).is_some() => file.nav.added_edges.push((at(a), at(b))),
            _ => {}
        }
    }
}

#[test]
fn write_the_archive() {
    load::store(&dir(), &convert()).unwrap();
}

/// A debug print with every number rounded, so two that differ in the last bits read alike.
fn rounded(value: impl std::fmt::Debug) -> String {
    let text = format!("{value:?}");
    let mut out = String::new();
    let mut number = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || (c == '-' && number.is_empty()) || (!number.is_empty() && (c == '.' || c == 'e' || (c == '-' && number.ends_with('e')))) {
            number.push(c);
            continue;
        }
        if !number.is_empty() {
            match number.parse::<f64>() {
                Ok(n) if number.contains('.') => {
                    let n = (n * 1000.0).round() / 1000.0;
                    out.push_str(&format!("{:.3}", if n == 0.0 { 0.0 } else { n }));
                }
                _ => out.push_str(&number),
            }
            number.clear();
        }
        out.push(c);
    }
    out
}

#[test]
fn the_file_says_what_the_rust_did() {
    let old: &'static Layout = &archive::ARCHIVE;
    let new = file::load(&dir(), load::MapSource::Shipped).unwrap_or_else(|why| panic!("{why}"));
    let mut wrong = Vec::new();
    macro_rules! same {
        ($($field:expr => $of:ident),*) => {$(
            let (a, b) = { let $of = old; let a = rounded($field); let $of = new; (a, rounded($field)) };
            if a != b { let at = a.chars().zip(b.chars()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len())); let cut = |s: &str| s.chars().skip(at.saturating_sub(150)).take(300).collect::<String>(); wrong.push(format!("{} (len {} {})\n old {}\n new {}", stringify!($field), a.len(), b.len(), cut(&a), cut(&b))); }
        )*};
    }
    same!(l.name => l, l.blurb => l, l.seats => l, l.wall_weapons => l, l.windows => l, l.box_locations => l, l.risers => l, l.wading => l, l.hellhound_spawns => l, l.special_spawns => l, l.vents => l);
    same!(l.sunken => l, l.props => l, l.lamps => l, l.roofed => l, l.outside => l, l.sun => l, l.plan => l, l.jump_pads => l, l.water => l, l.shifting => l, l.raised_floors.len() => l);
    same!(l.look => l, l.lamp_style => l, l.rail_style => l, l.bulb_zones => l, format!("{:?}", l.sapper) => l, l.charging => l, l.tour.len() => l);
    fn sorted<T: std::fmt::Debug>(list: &[T]) -> Vec<String> {
        let mut out: Vec<String> = list.iter().map(rounded).collect();
        out.sort();
        out
    }
    same!(sorted(l.raised_floors) => l, sorted(l.infills) => l, sorted(l.slopes) => l, sorted(l.outdoor) => l, sorted(l.dressing.palettes) => l, sorted(l.dressing.materials) => l);
    same!(l.machines.perk_machines => l, l.machines.pack_a_punch => l, l.machines.power_switch => l, l.machines.traps => l, l.machines.equipment_walls => l, l.machines.teleporter.is_some() => l);
    same!(l.zones.iter().map(|z| (z.name, z.floor, z.min, z.max, z.notches, z.sinks)).collect::<Vec<_>>() => l);
    let joins = |l: &Layout| {
        let mut joins: Vec<(u8, u8)> = l.fixed_joins.iter().map(|&(a, b)| (a.0.min(b.0), a.0.max(b.0))).collect();
        joins.sort_unstable();
        joins.dedup();
        joins
    };
    if joins(old) != joins(new) {
        let at = |name: &str| new.nav_nodes.iter().find(|(n, ..)| *n == name).map(|&(_, x, y, z)| Vec3::new(x, y, z)).unwrap();
        for &(a, b, gate) in new.nav_edges {
            let (za, zb) = (new.file.unwrap().geometry.zone_at(at(a) + Vec3::Y * 0.1), new.file.unwrap().geometry.zone_at(at(b) + Vec3::Y * 0.1));
            if za != zb && matches!(gate, Gate::Open | Gate::OneWay) && za.is_some() && zb.is_some() {
                println!("cross {a} {:?} -> {b} {:?} {gate:?} zones {za:?} {zb:?}", at(a), at(b));
            }
        }
        wrong.push(format!("fixed_joins old {:?} new {:?}", joins(old), joins(new)));
    }
    let ((_, pa, a), (_, pb, b)) = (laid(old), laid(new));
    assert_eq!(pa.len(), pb.len(), "Player walls");
    let only = |x: &[String], y: &[String]| {
        let mut y = y.to_vec();
        x.iter()
            .filter(|s| match y.iter().position(|t| t == *s) {
                Some(i) => {
                    y.remove(i);
                    false
                }
                None => true,
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let (old_only, new_only) = (only(&a, &b), only(&b, &a));
    if !old_only.is_empty() || !new_only.is_empty() {
        wrong.push(format!("built: {} old, {} new\n only old {:#?}\n only new {:#?}", a.len(), b.len(), old_only, new_only));
    }
    println!("built {} things ({} Player walls); nav: {} nodes {} edges (by hand: {} and {})", a.len(), pa.len(), new.nav_nodes.len(), new.nav_edges.len(), old.nav_nodes.len(), old.nav_edges.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

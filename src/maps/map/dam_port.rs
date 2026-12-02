//! TEMPORARY: writes `assets/maps/dam/map.ron` from the Dam's Rust data and holds the two to each
//! other. Deleted with that data.

use std::fmt::Write as _;
use std::path::PathBuf;

use bevy::ecs::system::SystemState;
use bevy::prelude::*;

use crate::maps::generator::SectionId;
use crate::maps::geometry::convert::from_layout;
use crate::state::InRun;
use crate::storage::map_file::load;
use crate::storage::map_file::model::{self as m, Block, Look, Machine, MapFile, Mechanic, Mount, OnWall, Paint, Placement, ZoneDressing};
use crate::storage::records::shipped_key;

use super::build::{Builder, Gap, porting};
use super::textures::Material;
use super::*;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/maps/dam")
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

fn numbers(list: &[(&str, f32)]) -> Option<Mechanic> {
    Some(Mechanic { numbers: list.iter().map(|&(key, value)| (key.to_string(), value)).collect(), parts: Vec::new() })
}

/// Every box the Dam's `build` lays by hand, as it lays it.
fn laid(layout: &Layout) -> Vec<(Vec3, Vec3, Color, Option<Material>)> {
    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    let mut state: SystemState<(Commands, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>)> = SystemState::new(&mut world);
    let (mut commands, mut meshes, mut materials) = state.get_mut(&mut world).unwrap();
    let mut b = Builder::new(&mut commands, &mut meshes, &mut materials, layout.windows, MapId::Dam);
    b.outside_floor = layout.outside.map(|o| o.floor);
    b.outside_wall = layout.outside.map(|o| o.wall);
    layout.lay(&mut b);
    std::mem::take(&mut b.laid)
}

fn convert() -> MapFile {
    let map = MapId::Dam;
    assert!(map.layout().file.is_none(), "the converter runs against the Rust data");
    let layout: &Layout = map.layout();
    let mut file = from_layout(map);
    let key = shipped_key("Dam").unwrap();
    file.id = key.id;
    file.creator = key.creator;
    file.name = layout.name.to_string();
    file.description = layout.blurb.to_string();
    file.seats = layout.seats.iter().map(|&at| placement(at, 0.0)).collect();
    file.plan = Some((layout.plan.0.to_array(), layout.plan.1.to_array()));
    file.look = Look {
        preset: Some("dam_night".into()),
        sun: Some(layout.sun.to_array()),
        roofed: layout.roofed,
        outside: layout.outside.map(|o| m::Outside { floor: name_of(o.floor), wall: name_of(o.wall) }),
        ..default()
    };
    assert_eq!(format!("{:?}", layout.look), format!("{:?}", crate::maps::look::DAM_NIGHT));

    for (i, id) in layout.zone_ids().enumerate() {
        let palette = layout.dressing.palettes.iter().find(|(z, _)| *z == id).unwrap().1;
        let set = layout.dressing.materials.iter().find(|(z, _)| *z == id).unwrap().1;
        let props = set
            .props
            .iter()
            .map(|(kind, variants)| {
                let names = variants
                    .iter()
                    .map(|&variant| match variant.model {
                        None => name_of(variant.material),
                        Some(_) => NAMED_VARIANTS.iter().find(|(_, known)| *known == variant).unwrap().0.to_string(),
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
            rims: Vec::new(),
        });
        for (ramp, slope) in zone.ramps.iter_mut().zip(layout.slopes.iter().filter(|s| s.zone == id)) {
            ramp.paint = Some(rgb(slope.colour));
        }
    }

    // Every Door names its Zones in the order that paints its frame.
    let joins: Vec<Option<(u8, u8)>> = porting::wall_calls(map)
        .iter()
        .flat_map(|call| &call.gaps)
        .filter_map(|(_, gap)| match gap {
            Gap::Door(joins, _) => Some(joins.map(|(a, b)| (a.0, b.0))),
            Gap::Window => None,
            _ => panic!("the Dam has only bought Doors and windows"),
        })
        .collect();
    assert_eq!(joins.len(), file.doors.len());
    for (door, joins) in file.doors.iter_mut().zip(joins) {
        door.joins = joins;
    }

    // The boxes laid by hand: the dam's body, the grates, the boxing under the stairs, the
    // ceilings and the pockets outside the windows.
    file.blocks = laid(layout)
        .into_iter()
        .map(|(size, at, colour, material)| Block { at: at.to_array(), size: size.to_array(), paint: rgb(colour), material: material.map(name_of) })
        .collect();

    let spawns = [(layout.hellhound_spawns, m::SpawnKind::Hellhound), (layout.special_spawns, m::SpawnKind::Special)];
    file.spawn_points = spawns.iter().flat_map(|&(list, kind)| list.iter().map(move |&(zone, at)| m::SpawnPoint { at: placement(at, 0.0), zone: zone.0, kind })).collect();
    file.props = layout
        .props
        .iter()
        .map(|prop| m::Prop { model: format!("{:?}", prop.kind), at: placement(prop.at, f32::from(prop.turn) * std::f32::consts::FRAC_PI_2), scale: 1.0, collider: Some("box".into()), size: Some(prop.size.to_array()) })
        .collect();
    file.lamps = layout.lamps.iter().map(|&(zone, at)| m::Lamp { at: at.to_array(), zone: Some(zone.0), ..default() }).collect();

    let machines = &layout.machines;
    assert!(machines.power_switch.is_none() && machines.teleporter.is_none());
    file.machines = m::Machines {
        perk_machines: machines.perk_machines.iter().map(|&(perk, at, facing)| machine(at, yaw(facing.x, facing.z), perk.name())).collect(),
        pack_a_punch: vec![machine(machines.pack_a_punch, 0.0, "")],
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
        generators: layout
            .generators
            .iter()
            .map(|generator| {
                let zones: Vec<String> = layout.zones_of(generator.section).iter().map(|zone| zone.0.to_string()).collect();
                Machine {
                    cost: generator.price as u32,
                    settings: vec![("zones".into(), zones.join(" "))],
                    ..machine(generator.at, yaw(generator.facing.x, generator.facing.z), generator.section.name())
                }
            })
            .collect(),
        ..default()
    };
    let dark = layout.darkness.unwrap();
    let surge = layout.surge.unwrap();
    file.mechanics.sections = numbers(&[("claim_secs", layout.charging.claim_secs), ("reclaim_secs", layout.charging.reclaim_secs)]);
    file.mechanics.darkness = numbers(&[("fog_start", dark.fog_start), ("fog_end", dark.fog_end)]);
    file.mechanics.surge = numbers(&[("gap_secs", surge.gap_secs), ("alive_max", surge.alive_max as f32), ("per_extra_player", surge.per_extra_player as f32)]);
    file.mechanics.sapper = numbers(&[
        ("first_from", *layout.sapper.first.start() as f32),
        ("first_to", *layout.sapper.first.end() as f32),
        ("gap_from", *layout.sapper.gaps.start() as f32),
        ("gap_to", *layout.sapper.gaps.end() as f32),
    ]);
    let _ = SectionId::IntakeTower;
    file
}

#[test]
fn write_the_dam() {
    load::store(&dir(), &convert()).unwrap();
}

/// Numbers rounded to the millimetre in text already printed.
fn rounded_text(text: &str) -> String {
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
                    let _ = write!(out, "{:.3}", if n == 0.0 { 0.0 } else { n });
                }
                _ => out.push_str(&number),
            }
            number.clear();
        }
        out.push(c);
    }
    out
}

/// A debug print with every number rounded, so two that differ in the last bits read alike.
fn rounded(value: impl std::fmt::Debug) -> String {
    rounded_text(&format!("{value:?}"))
}

fn sorted<T: std::fmt::Debug>(list: &[T]) -> Vec<String> {
    let mut out: Vec<String> = list.iter().map(rounded).collect();
    out.sort();
    out
}

/// Run before the switch, while `MapId::Dam` is still the Rust data.
#[test]
fn the_file_says_what_the_rust_did() {
    let old: &Layout = MapId::Dam.layout();
    assert!(old.file.is_none());
    let new = file::load(&dir(), load::MapSource::Shipped).unwrap_or_else(|why| panic!("{why}"));
    let mut wrong = Vec::new();
    macro_rules! same {
        ($($field:expr => $of:ident),*) => {$(
            let (a, b) = { let $of = old; let a = rounded($field); let $of = new; (a, rounded($field)) };
            if a != b { let at = a.chars().zip(b.chars()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len())); let cut = |s: &str| s.chars().skip(at.saturating_sub(150)).take(300).collect::<String>(); wrong.push(format!("{} (len {} {})\n old {}\n new {}", stringify!($field), a.len(), b.len(), cut(&a), cut(&b))); }
        )*};
    }
    same!(l.name => l, l.blurb => l, l.seats => l, l.wall_weapons => l, l.windows => l, l.box_locations => l, l.risers => l, l.wading => l, l.hellhound_spawns => l, l.special_spawns => l, l.vents => l);
    same!(l.sunken => l, l.props => l, l.lamps => l, l.roofed => l, l.outside => l, l.sun => l, l.plan => l);
    same!(l.look => l, l.lamp_style => l, l.rail_style => l, l.bulb_zones => l);
    same!(l.sections => l, l.generators => l, l.darkness => l, l.surge => l, l.charging => l, &l.sapper => l);
    same!(sorted(l.raised_floors) => l, sorted(l.infills) => l, sorted(l.slopes) => l, sorted(l.outdoor) => l, sorted(l.dressing.palettes) => l, sorted(l.dressing.materials) => l);
    same!(l.dressing.ground_roof => l, l.dressing.raised_materials => l, l.dressing.steady_lamps => l, l.dressing.pendant_drops => l, l.dressing.probes_reach_stairwells => l);
    same!(l.machines.perk_machines => l, l.machines.pack_a_punch => l, l.machines.power_switch => l, l.machines.traps => l, l.machines.equipment_walls => l);
    same!(l.machines.teleporter.is_some() => l);
    same!(l.zones.iter().map(|z| (z.name, z.floor, z.min, z.max, z.notches, z.sinks)).collect::<Vec<_>>() => l);
    let joins = |l: &Layout| {
        let mut joins: Vec<(u8, u8)> = l.fixed_joins.iter().map(|&(a, b)| (a.0.min(b.0), a.0.max(b.0))).collect();
        joins.sort_unstable();
        joins.dedup();
        joins
    };
    if joins(old) != joins(new) {
        wrong.push(format!("fixed_joins old {:?} new {:?}", joins(old), joins(new)));
    }
    println!("nav: {} nodes {} edges (by hand: {} and {})", new.nav_nodes.len(), new.nav_edges.len(), old.nav_nodes.len(), old.nav_edges.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Everything `spawn_map` puts in the world for the Dam, and the Zone at every spot of a grid:
/// run before and after the switch, and compared.
#[test]
fn dump_the_built_dam() {
    use avian3d::prelude::*;

    use crate::economy::buy::Buyable;
    use crate::enemies::zombie::headless::Sim;
    use crate::maps::darkness::{Chalk, Lamp};
    use crate::maps::door::Door;

    let Ok(out) = std::env::var("DAM_DUMP") else { return };
    let mut sim = Sim::on(MapId::Dam, 60.0, |_| {});
    let world = sim.world_mut();
    let mut query = world.query_filtered::<Entity, With<InRun>>();
    let mut stack: Vec<Entity> = query.iter(world).collect();
    let mut lines: Vec<String> = Vec::new();
    while let Some(id) = stack.pop() {
        let entity = world.entity(id);
        let mut line = String::new();
        if let Some(t) = entity.get::<Transform>() {
            let _ = write!(line, "at {:?} turn {:?} scale {:?};", t.translation, t.rotation, t.scale);
        }
        if let Some(c) = entity.get::<Collider>() {
            let aabb = c.aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
            let _ = write!(line, " collider {:?} {:?} {:?};", aabb.min, aabb.max, entity.get::<CollisionLayers>());
        }
        if let Some(handle) = entity.get::<MeshMaterial3d<StandardMaterial>>() {
            let material = world.resource::<Assets<StandardMaterial>>().get(&handle.0).unwrap();
            let _ = write!(line, " paint {:?} {:?};", material.base_color.to_srgba().to_u8_array(), material.emissive);
        }
        if let Some(mesh) = entity.get::<Mesh3d>() {
            let mesh = world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
            let _ = write!(line, " mesh {};", mesh.count_vertices());
        }
        if let Some(t) = entity.get::<textures::Textured>() {
            let _ = write!(line, " textured {:?};", t.material);
        }
        if let Some(d) = entity.get::<Door>() {
            let _ = write!(line, " door {:?} {:?};", d.joins, d.price);
        }
        if let Some(b) = entity.get::<Buyable>() {
            let _ = write!(line, " buy {:?} {:?} {:?} {};", b.use_point, b.price, b.range, b.prompt);
        }
        if let Some(s) = entity.get::<SpawnPoint>() {
            let _ = write!(line, " spawn {:?} {:?};", s.zone, s.kind);
        }
        if let Some(c) = entity.get::<Chalk>() {
            let _ = write!(line, " chalk {:?};", c.0);
        }
        if let Some(l) = entity.get::<Lamp>() {
            let _ = write!(line, " lamp {:?};", l.zone);
        }
        if let Some(l) = entity.get::<SpotLight>() {
            let _ = write!(line, " spot {} {} {:?} {};", l.intensity, l.range, l.color, l.shadow_maps_enabled);
        }
        if let Some(l) = entity.get::<PointLight>() {
            let _ = write!(line, " point {} {} {:?};", l.intensity, l.range, l.color);
        }
        if let Some(name) = entity.get::<Name>() {
            let _ = write!(line, " name {name};");
        }
        if let Some(children) = entity.get::<Children>() {
            stack.extend(children.iter());
        }
        lines.push(rounded_text(&line));
    }
    lines.sort();
    for iy in 0..26 {
        for ix in 0..200 {
            for iz in 0..200 {
                let at = Vec3::new(-50.0 + ix as f32 * 0.5 + 0.13, -0.5 + iy as f32 * 0.5, -66.0 + iz as f32 * 0.5 + 0.17);
                if let Some(zone) = crate::enemies::nav::zone_at(MapId::Dam, at) {
                    lines.push(format!("zone {at} {zone:?}"));
                }
            }
        }
    }
    std::fs::write(out, lines.join("\n")).unwrap();
}

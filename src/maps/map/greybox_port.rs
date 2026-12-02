//! TEMPORARY: writes `assets/maps/greybox/map.ron` from the Greybox's Rust data and holds the two
//! to each other. Deleted with that data.

use std::path::PathBuf;

use bevy::ecs::system::SystemState;
use bevy::prelude::*;

use crate::maps::geometry::convert::from_layout;
use crate::storage::map_file::load;
use crate::storage::map_file::model::{self as m, Block, Footprint, Ground, Look, Machine, Mainframe, MapFile, Mount, OnWall, Paint, Placement, ZoneDressing};
use crate::storage::records::shipped_key;
use crate::tuning::*;

use super::textures::Material;
use super::*;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/maps/greybox")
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

fn convert() -> MapFile {
    let map = MapId::Greybox;
    let layout: &Layout = &greybox::GREYBOX;
    assert!(map.layout().file.is_none(), "the converter runs against the Rust data");
    let mut file = from_layout(map);
    let key = shipped_key("Greybox").unwrap();
    file.id = key.id;
    file.creator = key.creator;
    file.name = layout.name.to_string();
    file.description = layout.blurb.to_string();
    file.seats = layout.seats.iter().map(|&at| placement(at, 0.0)).collect();
    file.plan = Some((layout.plan.0.to_array(), layout.plan.1.to_array()));
    file.look = Look {
        preset: Some("dusk".into()),
        sun: Some(layout.sun.to_array()),
        roofed: layout.roofed,
        outside: layout.outside.map(|o| m::Outside { floor: name_of(o.floor), wall: name_of(o.wall) }),
        ..default()
    };
    assert_eq!(format!("{:?}", layout.look), format!("{:?}", crate::maps::look::DUSK));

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
            rims,
        });
        for (ramp, slope) in zone.ramps.iter_mut().zip(layout.slopes.iter().filter(|s| s.zone == id)) {
            ramp.paint = Some(rgb(slope.colour));
        }
    }

    // The Gazebo's walls are painted its own way.
    let mut painted = 0;
    for wall in &mut file.walls {
        let within = |[x, z]: [f32; 2]| (2.0..=8.0).contains(&x) && (-10.0..=-4.0).contains(&z);
        if within(wall.from) && within(wall.to) && wall.height == DOOR_HEIGHT {
            wall.paint = Some(paint(greybox::GAZEBO));
            wall.material = Some(name_of(Material::RockWall08));
            painted += 1;
        }
    }
    assert_eq!(painted, 4);

    // The ground outside the outer walls.
    for (size, centre) in [
        (Vec3::new(60.0, 0.2, 4.0), Vec3::new(0.0, -0.1, 28.0)),
        (Vec3::new(4.0, 0.2, 52.0), Vec3::new(-28.0, -0.1, 0.0)),
        (Vec3::new(4.0, 0.2, 52.0), Vec3::new(28.0, -0.1, 0.0)),
        (Vec3::new(50.5, 0.2, 12.0), Vec3::new(-12.75, -0.11, -32.0)),
        (Vec3::new(22.5, 0.2, 12.0), Vec3::new(26.75, -0.11, -32.0)),
        (Vec3::new(76.0, 0.2, 4.0), Vec3::new(0.0, -0.1, -52.0)),
        (Vec3::new(4.0, 0.2, 12.0), Vec3::new(-36.0, -0.1, -44.0)),
        (Vec3::new(4.0, 0.2, 12.0), Vec3::new(36.0, -0.1, -44.0)),
    ] {
        let (half, middle) = (Vec2::new(size.x, size.z) / 2.0, Vec2::new(centre.x, centre.z));
        file.ground.push(Ground { footprint: Footprint::rect(middle - half, middle + half, centre.y + size.y / 2.0), material: None });
    }

    // The blocks laid by hand. (The Balcony's floor, which the old `build` laid a second time over
    // the Zone's own, is not one.)
    let colours = |zone: Option<ZoneId>| palette(map, zone);
    let mut block = |size: Vec3, at: Vec3, colour: Color, material: Option<Material>| {
        file.blocks.push(Block { at: at.to_array(), size: size.to_array(), paint: rgb(colour), material: material.map(name_of) });
    };
    block(Vec3::new(3.0, 0.2, 4.0), Vec3::new(-15.7, STOREY - 0.1, -2.0), colours(Some(zones::greybox::WEST_HALL)).floor, None);
    for z in [-11.0, -2.0, 7.0] {
        block(Vec3::new(0.5, STOREY, 0.5), Vec3::new(-10.3, STOREY / 2.0, z), colours(Some(zones::greybox::YARD)).trim, None);
    }
    let (roof_min, roof_max) = greybox::BALCONY_ROOF;
    let (roof, roof_mid) = (roof_max - roof_min, (roof_min + roof_max) / 2.0);
    block(Vec3::new(roof.x, 0.2, roof.y), Vec3::new(roof_mid.x, STOREY - 0.1, roof_mid.y), colours(None).floor, Some(Material::DamagedConcreteFloor03));
    let parapet = Some(Material::ConcreteSlabWall02);
    let thick = PARAPET_THICKNESS;
    let rise = Vec3::Y * (STOREY + RAIL_HEIGHT / 2.0);
    for x in [roof_min.x + thick / 2.0, roof_max.x - thick / 2.0] {
        block(Vec3::new(thick, RAIL_HEIGHT, roof.y), Vec3::new(x, 0.0, roof_mid.y) + rise, colours(None).trim, parapet);
    }
    block(Vec3::new(roof.x, RAIL_HEIGHT, thick), Vec3::new(roof_mid.x, 0.0, roof_min.y + thick / 2.0) + rise, colours(None).trim, parapet);
    block(Vec3::new(6.8, 0.2, 6.8), Vec3::new(5.0, DOOR_HEIGHT + 0.1, -7.0), greybox::GAZEBO.trim, Some(Material::RockWall08));

    let spawns = [
        (layout.risers, m::SpawnKind::Riser),
        (layout.hellhound_spawns, m::SpawnKind::Hellhound),
        (layout.special_spawns, m::SpawnKind::Special),
        (layout.vents, m::SpawnKind::Vent),
    ];
    file.spawn_points = spawns.iter().flat_map(|&(list, kind)| list.iter().map(move |&(zone, at)| m::SpawnPoint { at: placement(at, 0.0), zone: zone.0, kind })).collect();
    file.props = layout
        .props
        .iter()
        .map(|prop| m::Prop { model: format!("{:?}", prop.kind), at: placement(prop.at, f32::from(prop.turn) * std::f32::consts::FRAC_PI_2), scale: 1.0, collider: Some("box".into()), size: Some(prop.size.to_array()) })
        .collect();
    file.lamps = layout.lamps.iter().map(|&(zone, at)| m::Lamp { at: at.to_array(), zone: Some(zone.0), ..default() }).collect();

    let machines = &layout.machines;
    let teleporter = machines.teleporter.unwrap();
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
        teleporters: teleporter.pads.iter().map(|&at| machine(at, 0.0, "")).collect(),
        mainframe: Some(Mainframe {
            at: placement(teleporter.mainframe_at, yaw(teleporter.mainframe_facing.x, teleporter.mainframe_facing.z)),
            arrival: teleporter.arrival_at.to_array(),
            hounds: teleporter.hounds_around.to_array(),
            holding: teleporter.holding_at.to_array(),
        }),
        ..default()
    };
    file
}

#[test]
fn write_the_greybox() {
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

fn blocks_of(layout: &Layout) -> Vec<String> {
    let mut world = World::new();
    world.init_resource::<Assets<Mesh>>();
    world.init_resource::<Assets<StandardMaterial>>();
    let mut state: SystemState<(Commands, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>)> = SystemState::new(&mut world);
    let (mut commands, mut meshes, mut materials) = state.get_mut(&mut world).unwrap();
    let mut b = Builder::new(&mut commands, &mut meshes, &mut materials, layout.windows, MapId::Greybox);
    b.outside_floor = layout.outside.map(|o| o.floor);
    b.outside_wall = layout.outside.map(|o| o.wall);
    layout.lay(&mut b);
    let mut out: Vec<String> = b.blocks.iter().map(rounded).collect();
    out.sort();
    out
}

#[test]
fn the_file_says_what_the_rust_did() {
    let old: &Layout = &greybox::GREYBOX;
    let new = file::load(&dir(), load::MapSource::Shipped).unwrap_or_else(|why| panic!("{why}"));
    let mut wrong = Vec::new();
    macro_rules! same {
        ($($field:expr => $of:ident),*) => {$(
            let (a, b) = { let $of = old; let a = rounded($field); let $of = new; (a, rounded($field)) };
            if a != b { let at = a.chars().zip(b.chars()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len())); let cut = |s: &str| s.chars().skip(at.saturating_sub(150)).take(300).collect::<String>(); wrong.push(format!("{} (len {} {})\n old {}\n new {}", stringify!($field), a.len(), b.len(), cut(&a), cut(&b))); }
        )*};
    }
    same!(l.name => l, l.blurb => l, l.seats => l, l.wall_weapons => l, l.windows => l, l.box_locations => l, l.risers => l, l.wading => l, l.hellhound_spawns => l, l.special_spawns => l, l.vents => l);
    same!(l.raised_floors => l, l.sunken => l, l.props => l, l.lamps => l, l.roofed => l, l.outside => l, l.sun => l, l.plan => l);
    same!(l.look => l, l.lamp_style => l, l.rail_style => l);
    fn sorted<T: std::fmt::Debug>(list: &[T]) -> Vec<String> {
        let mut out: Vec<String> = list.iter().map(rounded).collect();
        out.sort();
        out
    }
    same!(sorted(l.infills) => l, sorted(l.slopes) => l, sorted(l.outdoor) => l, sorted(l.dressing.palettes) => l, sorted(l.dressing.materials) => l);
    same!(l.machines.perk_machines => l, l.machines.pack_a_punch => l, l.machines.power_switch => l, l.machines.traps => l, l.machines.equipment_walls => l);
    same!(l.machines.teleporter.map(|t| (t.pads, t.mainframe_at, t.mainframe_facing, t.arrival_at, t.arrival_zone, t.hounds_around, t.holding_at)) => l);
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
    let (a, b) = (blocks_of(old), blocks_of(new));
    let only = |x: &[String], y: &[String]| x.iter().filter(|s| !y.contains(s)).cloned().collect::<Vec<_>>();
    if a.len() != b.len() + 1 || !only(&b, &a).is_empty() {
        wrong.push(format!("blocks: {} old, {} new\n only old {:?}\n only new {:?}", a.len(), b.len(), only(&a, &b), only(&b, &a)));
    }
    println!("nav: {} nodes {} edges (by hand: {} and {})", new.nav_nodes.len(), new.nav_edges.len(), old.nav_nodes.len(), old.nav_edges.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

//! TEMPORARY: writes `assets/maps/refinery/map.ron` from the Refinery's Rust data and holds the two
//! to each other. Deleted with that data.

use std::path::PathBuf;

use bevy::ecs::system::SystemState;
use bevy::prelude::*;

use crate::economy::buy::Buyable;
use crate::maps::geometry::convert::from_layout;
use crate::storage::map_file::load;
use crate::storage::map_file::model::{self as m, Block, Footprint, Ground, Look, Machine, MapFile, Mount, OnWall, Paint, Placement, ZoneDressing};
use crate::storage::records::shipped_key;

use super::build::port_log::{BLOCKS, PLAYER_WALLS};
use super::build::{Builder, Gap};
use super::textures::Material;
use super::*;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/maps/refinery")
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
        let mut b = Builder::new(&mut commands, &mut meshes, &mut materials, layout.windows, MapId::Refinery);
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

fn zones_text(zones: &[ZoneId]) -> String {
    zones.iter().map(|zone| format!(" {}", zone.0)).collect()
}

/// `layout`'s soundscape as the lines of a Map File's `ambient.scape`.
fn scape(layout: &Layout) -> Vec<String> {
    use crate::audio::ambience::BedRule;
    let sound = &layout.sound;
    let mut lines = Vec::new();
    for (cue, rule) in sound.beds {
        lines.push(match rule {
            BedRule::Everywhere => format!("bed {cue:?} Everywhere"),
            BedRule::Indoors => format!("bed {cue:?} Indoors"),
            BedRule::Outdoors => format!("bed {cue:?} Outdoors"),
            BedRule::In(zones) => format!("bed {cue:?} In{}", zones_text(zones)),
            BedRule::NotIn(zones) => format!("bed {cue:?} NotIn{}", zones_text(zones)),
        });
    }
    if sound.hums {
        lines.push("hums".into());
    }
    for (name, zone) in [("boilers", sound.boilers), ("engines", sound.engines), ("monitors", sound.monitors), ("pump_sets", sound.pump_sets), ("fans", sound.fans)] {
        lines.extend(zone.map(|zone| format!("{name} {}", zone.0)));
    }
    for (name, zones) in [("squeaks", sound.squeaks), ("rustles", sound.rustles), ("groans", sound.groans)] {
        if !zones.is_empty() {
            lines.push(format!("{name}{}", zones_text(zones)));
        }
    }
    assert!(!sound.stack_creaks && sound.drips.is_empty());
    if !sound.flares.is_empty() {
        lines.push(format!("flares{}", sound.flares.iter().map(|at| format!(" {} {} {}", at.x, at.y, at.z)).collect::<String>()));
    }
    if let Some((zone, zs)) = sound.clanks {
        lines.push(format!("clanks {}{}", zone.0, zs.iter().map(|z| format!(" {z}")).collect::<String>()));
    }
    lines
}

fn convert() -> MapFile {
    let map = MapId::Refinery;
    let layout: &'static Layout = &refinery::REFINERY;
    assert!(map.layout().file.is_none(), "the converter runs against the Rust data");
    let mut file = from_layout(map);
    let key = shipped_key("Refinery").unwrap();
    file.id = key.id;
    file.creator = key.creator;
    file.name = layout.name.to_string();
    file.description = layout.blurb.to_string();
    file.seats = layout.seats.iter().map(|&at| placement(at, 0.0)).collect();
    file.plan = Some((layout.plan.0.to_array(), layout.plan.1.to_array()));
    file.look = Look {
        preset: Some("flare_night".into()),
        lamp_style: Some("sodium".into()),
        ground_roof: layout.dressing.ground_roof,
        bare_trees: layout.dressing.bare_trees,
        sun: Some(layout.sun.to_array()),
        roofed: layout.roofed,
        outside: layout.outside.map(|o| m::Outside { floor: name_of(o.floor), wall: name_of(o.wall) }),
        ..default()
    };
    assert_eq!(format!("{:?}", layout.look), format!("{:?}", crate::maps::look::FLARE_NIGHT));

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
                        Some(_) => NAMED_VARIANTS.iter().chain(file::variants::VARIANTS.iter()).chain(file::refinery::VARIANTS.iter()).find(|(_, known)| *known == variant).unwrap().0.to_string(),
                    })
                    .collect();
                (format!("{kind:?}"), names)
            })
            .collect();
        let zone = &mut file.zones[i];
        let def = layout.zone(id);
        let corners = zone.floor.vertices.iter().chain(zone.ramps.iter().flat_map(|_| [].iter()));
        let (lo, hi) = corners.fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), v| ([lo[0].min(v[0]), lo[1].min(v[1])], [hi[0].max(v[0]), hi[1].max(v[1])]));
        if lo != [def.min.x, def.min.z] || hi != [def.max.x, def.max.z] {
            zone.bounds = Some(([def.min.x, def.min.z], [def.max.x, def.max.z]));
        }
        if layout.indoor(id) && layout.floor(id) == 0.0 {
            zone.ceiling = Some(layout.wall_top(0.0, layout.volume(id).1.y));
        }
        zone.material = Some(name_of(set.floor));
        zone.dressing = Some(ZoneDressing {
            paint: paint(palette),
            wall_material: Some(name_of(set.wall)),
            decals: set.decals.map(|family| format!("{family:?}")),
            props,
            raised: layout.raised_floors.iter().filter(|r| r.zone == id).map(|r| rgb(r.colour)).collect(),
            rims,
            bulb_lamps: layout.bulb_zones.contains(&id),
            steady_lamps: layout.dressing.steady_lamps.contains(&id),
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
                Gap::Gate((a, b), _) => doors.next().unwrap().joins = Some((a.0, b.0)),
                Gap::Window | Gap::Open { .. } => {}
                _ => panic!("the Refinery has only plain and gate Doors"),
            }
        }
    }
    assert!(doors.next().is_none());

    // The floors laid by hand outside every Zone: the thin slabs are ground, and the masses of
    // rock, parapets, decks and the rest are blocks.
    let (blocks, player_walls, _) = laid(layout);
    let outside = layout.outside.unwrap();
    for (size, at, colour, material) in blocks {
        let slab = (size.y - 0.2).abs() < 1e-6 && (at.y + 0.1).abs() < 1e-6;
        if slab && material == Some(outside.floor) && rgb(colour) == rgb(OUTSIDE_PALETTE.floor) {
            let (half, middle) = (Vec2::new(size.x, size.z) / 2.0, Vec2::new(at.x, at.z));
            file.ground.push(Ground { footprint: Footprint::rect(middle - half, middle + half, at.y + size.y / 2.0), material: None });
        } else {
            file.blocks.push(Block { at: at.to_array(), size: size.to_array(), paint: rgb(colour), material: material.map(name_of) });
        }
    }
    file.player_walls = player_walls.into_iter().map(|(size, at)| m::PlayerWall { at: at.to_array(), size: size.to_array() }).collect();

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
    assert!(machines.teleporter.is_none() && layout.ziplines.is_empty() && layout.generators.is_empty() && layout.water.is_empty() && layout.tide.is_none());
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
    assert!(layout.jump_pads.is_empty());
    file.ambient.scape = scape(layout);
    file.mechanics.fuel_lines = layout
        .fuel_lines
        .iter()
        .map(|line| m::FuelLine {
            name: line.name.to_string(),
            blazes: line.blazes.iter().map(|b| m::Blaze { zone: b.zone.0, min: b.min.to_array(), max: b.max.to_array(), floor: b.floor }).collect(),
            valves: line.valves.iter().map(|&(zone, at, face)| m::Valve { zone: zone.0, at: placement(at, yaw(face.x, face.y)) }).collect(),
        })
        .collect();
    file.mechanics.floods = layout.floods.iter().map(|f| m::Flood { zone: f.zone.0, at: f.at.to_array(), aim: f.aim.to_array() }).collect();
    file
}

#[test]
fn write_the_refinery() {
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
    let old: &'static Layout = &refinery::REFINERY;
    let new = file::load(&dir(), load::MapSource::Shipped).unwrap_or_else(|why| panic!("{why}"));
    let mut wrong = Vec::new();
    macro_rules! same {
        ($($field:expr => $of:ident),*) => {$(
            let (a, b) = { let $of = old; let a = rounded($field); let $of = new; (a, rounded($field)) };
            if a != b { let at = a.chars().zip(b.chars()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len())); let cut = |s: &str| s.chars().skip(at.saturating_sub(150)).take(300).collect::<String>(); wrong.push(format!("{} (len {} {})\n old {}\n new {}", stringify!($field), a.len(), b.len(), cut(&a), cut(&b))); }
        )*};
    }
    same!(l.name => l, l.blurb => l, l.seats => l, l.wall_weapons => l, l.windows => l, l.box_locations => l, l.risers => l, l.wading => l, l.hellhound_spawns => l, l.special_spawns => l, l.vents => l);
    same!(l.sunken => l, l.props => l, l.lamps => l, l.roofed => l, l.outside => l, l.sun => l, l.plan => l, l.jump_pads => l, l.water.len() => l);
    same!(l.shifting => l, format!("{:?}", l.quarantine) => l, l.fuel_lines => l, l.floods => l, l.dressing.soot => l, l.dressing.grated_fires => l, l.dressing.ground_roof => l, format!("{:?}", l.sound) => l, l.dressing.bare_trees => l, l.dressing.steady_lamps => l, l.zones.iter().map(|z| z.sinks).collect::<Vec<_>>() => l);
    same!(l.look => l, l.lamp_style => l, l.rail_style => l, l.bulb_zones => l, format!("{:?}", l.sapper) => l, l.charging => l, l.tour.len() => l);
    fn sorted<T: std::fmt::Debug>(list: &[T]) -> Vec<String> {
        let mut out: Vec<String> = list.iter().map(rounded).collect();
        out.sort();
        out
    }
    same!(sorted(l.raised_floors) => l, sorted(l.infills) => l, sorted(l.slopes) => l, sorted(l.outdoor) => l, sorted(l.dressing.palettes) => l, sorted(l.dressing.materials) => l);
    same!(l.machines.perk_machines => l, l.machines.pack_a_punch => l, l.machines.power_switch => l, l.machines.traps => l, l.machines.equipment_walls => l, l.machines.teleporter.is_some() => l);
    same!(l.zones.iter().map(|z| (z.name, z.floor, z.min, z.max, { let mut open = Vec::new(); let mut x = z.min.x + 0.25; while x < z.max.x { let mut y = z.min.z + 0.25; while y < z.max.z { if z.notches.iter().any(|&(a, b)| x > a.x && x < b.x && y > a.y && y < b.y) { open.push((x, y)); } y += 0.5; } x += 0.5; } open }, z.sinks)).collect::<Vec<_>>() => l);
    let joins = |l: &Layout| {
        let mut joins: Vec<(u8, u8)> = l.fixed_joins.iter().map(|&(a, b)| (a.0.min(b.0), a.0.max(b.0))).collect();
        joins.sort_unstable();
        joins.dedup();
        joins
    };
    if joins(old) != joins(new) {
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

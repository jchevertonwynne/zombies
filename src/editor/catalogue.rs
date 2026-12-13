//! The catalogue: what can be placed in a Map, and where each goes when it is. What stands on a
//! floor is first turned to face away from the nearest Wall.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::geometry::footprint::flat;
use crate::maps::geometry::{Geometry, Run};
use crate::maps::map::PropKind;
use crate::maps::validate::MachineList;
use crate::storage::map_file::model::{DoorKind, Footprint, Lamp, Machine, Mainframe, Mount, OnWall, Placement, Prop, SpawnKind, SpawnPoint};
use crate::storage::map_file::model::MapFile;
use crate::tuning::*;
use crate::weapons::arsenal::WeaponId;
use crate::weapons::equipment::EquipmentWall;
use crate::weapons::wall_weapon::wall_price;

use super::cuts::{self, Gap};
use super::item::{Item, Part};
use super::ops::{self, MOUNT_WIDTH, snap, tidy};

/// How far under its Zone's ceiling a lamp is hung.
const LAMP_DROP: f32 = 0.5;
/// How big a new Infill is across.
const INFILL: f32 = 1.6;
/// How far beside the middle of its doorway a new Trap's switch is.
const SWITCH_BESIDE: f32 = 2.2;
/// How near a Door or Opening a Trap has to be placed.
const DOORWAY: f32 = 3.0;
/// How high above the floor a new Power Switch is.
const SWITCH_UP: f32 = 1.3;

/// Something the catalogue can place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Entry {
    Prop(PropKind),
    /// The Player's own model: the `n`th of the Map's assets, which is a model.
    Model(usize),
    Infill,
    Lamp,
    Spawn(SpawnKind),
    Seat,
    Perk(Perk),
    /// A Map has one, so this moves it.
    PackAPunch,
    /// Likewise.
    PowerSwitch,
    BoxLocation,
    Trap,
    TeleporterPad,
    /// Powers a Section of the Map: its first Zone is the one it stands in.
    Generator,
    /// A Map has at most one, so this moves it if there is one.
    Mainframe,
    WallWeapon(WeaponId),
    EquipmentWall(EquipmentWall),
    /// Cut into a Wall with one click, as is a Door or an Opening.
    Cut(Gap),
}

pub const EQUIPMENT: [EquipmentWall; 3] = [EquipmentWall::Frags, EquipmentWall::Claymore, EquipmentWall::BowieKnife];

pub fn spawn_entries() -> [Entry; 5] {
    use SpawnKind::*;
    [Riser, Wading, Hellhound, Special, Vent].map(Entry::Spawn)
}

/// The catalogue, section by section.
pub fn sections() -> Vec<(&'static str, Vec<Entry>)> {
    let mut machines: Vec<Entry> = Perk::ALL.into_iter().map(Entry::Perk).collect();
    machines.extend([Entry::PackAPunch, Entry::PowerSwitch, Entry::BoxLocation, Entry::Trap, Entry::TeleporterPad, Entry::Generator, Entry::Mainframe]);
    let mut buyables: Vec<Entry> = WeaponId::ALL.into_iter().filter(|&weapon| wall_price(weapon).is_some()).map(Entry::WallWeapon).collect();
    buyables.extend(EQUIPMENT.map(Entry::EquipmentWall));
    let mut spawns = spawn_entries().to_vec();
    spawns.push(Entry::Seat);
    vec![
        ("Props", PropKind::ALL.into_iter().map(Entry::Prop).collect()),
        ("Infills and lamps", vec![Entry::Infill, Entry::Lamp]),
        ("Spawn Points and Seats", spawns),
        ("Machines", machines),
        ("Buyables (click a Wall's face)", buyables),
    ]
}

/// What is cut into a Wall with a click, shown in the catalogue beside the Buyables.
pub fn cut_entries() -> Vec<Entry> {
    Gap::ALL.map(Entry::Cut).to_vec()
}

/// Every section of the catalogue the editor shows.
pub fn all_sections() -> Vec<(&'static str, Vec<Entry>)> {
    let mut sections = sections();
    sections.push(("Windows, Doors and Openings (click a Wall's face)", cut_entries()));
    sections
}

pub fn label(entry: Entry) -> String {
    match entry {
        Entry::Prop(kind) => format!("{kind:?}"),
        Entry::Model(_) => "Your model".into(),
        Entry::Infill => "Infill".into(),
        Entry::Lamp => "Lamp".into(),
        Entry::Spawn(kind) => format!("{kind:?} Spawn Point"),
        Entry::Seat => "Seat".into(),
        Entry::Perk(perk) => perk.name().to_string(),
        Entry::PackAPunch => "Pack-a-Punch (move)".into(),
        Entry::PowerSwitch => "Power Switch (move)".into(),
        Entry::BoxLocation => "Box Location".into(),
        Entry::Trap => "Trap (at a Door or Opening)".into(),
        Entry::TeleporterPad => "Teleporter Pad".into(),
        Entry::Generator => "Generator (a Section)".into(),
        Entry::Mainframe => "Mainframe".into(),
        Entry::WallWeapon(weapon) => format!("Wall Weapon: {weapon:?}"),
        Entry::EquipmentWall(wall) => format!("Equipment wall: {wall:?}"),
        Entry::Cut(gap) => match gap {
            Gap::Window => "Window (with ground outside)".into(),
            Gap::Door => "Door".into(),
            Gap::Opening => "Opening".into(),
        },
    }
}

/// Whether the entry hangs on a Wall's face.
pub fn on_wall(entry: Entry) -> bool {
    matches!(entry, Entry::WallWeapon(_) | Entry::EquipmentWall(_) | Entry::Cut(_))
}

/// How big a new Prop of each kind is: along its length, up, and through.
pub fn prop_size(kind: PropKind) -> Vec3 {
    use PropKind::*;
    let (length, height, depth) = match kind {
        Crate => (1.1, 1.06, 1.1),
        Table => (2.5, 0.8, 1.1),
        Bench => (2.6, 0.5, 0.5),
        Counter => (3.6, 1.05, 0.8),
        Altar => (2.4, 1.1, 1.0),
        Pillar => (0.8, 4.0, 0.8),
        Shelf => (1.2, 2.3, 0.6),
        Rubble => (1.8, 0.7, 1.4),
        Sandbags => (2.0, 0.63, 0.8),
        Barrel => (0.65, 0.95, 0.65),
        Machine => (2.4, 2.0, 1.4),
        Tree => (0.7, 4.0, 0.7),
        Headstone => (0.8, 0.9, 0.25),
        Bed => (2.0, 1.1, 0.9),
        Trolley => (1.2, 0.95, 0.75),
        Locker => (1.2, 1.8, 0.5),
        Tub => (1.75, 0.72, 0.82),
        Sign => (0.4, 0.65, 0.3),
        Stack => (2.4, 2.4, 0.9),
        Catalogue => (2.0, 1.3, 0.7),
        Ladder => (1.0, 1.35, 0.5),
        Globe => (1.0, 1.5, 1.0),
        Case => (1.6, 1.0, 0.8),
        Safe => (0.9, 1.4, 0.8),
        Pipe => (2.5, 0.8, 0.8),
        Vehicle => (6.0, 2.4, 2.4),
    };
    Vec3::new(length, height, depth)
}

/// The way something standing at `point` faces when it is put down: away from the nearest Wall
/// beside it, or south where there is none.
pub fn away_from_wall(map: &MapFile, point: Vec3) -> Vec2 {
    // At the knee, so a Wall that only starts above the floor is not counted.
    let spot = ops::nearest_wall(map, point + Vec3::Y * 0.5);
    let Some(spot) = spot else { return Vec2::Y };
    let from = flat(point) - spot.run.point(spot.at, 0.0);
    // Beside its middle, square off its face; past its end, away from the end.
    let beside = spot.at > 0.0 && spot.at < spot.run.length;
    let way = if beside {
        spot.run.normal() * if spot.back { -1.0 } else { 1.0 }
    } else {
        from.normalize_or(Vec2::Y)
    };
    way.normalize_or(Vec2::Y)
}

/// The yaw that faces `way`.
pub fn yaw_of(way: Vec2) -> f32 {
    way.x.atan2(way.y)
}

/// The size and yaw that stand a Prop `size` (length, height, depth) with its back to the way it
/// doesn't face: squared to the world, as the game keeps Props.
pub fn faced(size: Vec3, way: Vec2) -> (Vec3, f32) {
    let quarter = (yaw_of(way) / FRAC_PI_2).round().rem_euclid(4.0) as u8;
    let square = (size.x - size.z).abs() < 1e-3;
    if square {
        let yaw = f32::from(quarter) * FRAC_PI_2;
        return (size, if quarter == 3 { -FRAC_PI_2 } else { yaw });
    }
    let (long, across) = (size.x.max(size.z), size.x.min(size.z));
    match quarter {
        0 => (Vec3::new(long, size.y, across), 0.0),
        1 => (Vec3::new(across, size.y, long), 0.0),
        2 => (Vec3::new(long, size.y, across), std::f32::consts::PI),
        _ => (Vec3::new(across, size.y, long), std::f32::consts::PI),
    }
}

fn machine(at: Vec3, yaw: f32, kind: impl Into<String>) -> Machine {
    Machine { at: Placement { at: at.to_array(), yaw }, kind: kind.into(), ..Default::default() }
}

/// Places `entry` at `point`, a spot on a floor (or for a Buyable, on the Wall `wall` at the face
/// the spot is before), and says what it made. `grid` is the snap.
pub fn place(map: &mut MapFile, geometry: &Geometry, entry: Entry, point: Vec3, wall: Option<usize>, grid: f32) -> Result<Item, String> {
    if let Entry::Cut(gap) = entry {
        return cuts::place(map, geometry, gap, point, wall, grid);
    }
    if let Entry::Model(_) = entry {
        return Err("a model of your own is placed by the editor, which knows where its files are".into());
    }
    if let Entry::WallWeapon(_) | Entry::EquipmentWall(_) = entry {
        return hang(map, entry, point, wall, grid);
    }
    let point = Vec3::new(snap(point.x, grid), tidy(point.y), snap(point.z, grid));
    let zone = geometry.zone_at(point + Vec3::Y * 0.1).ok_or("that spot is in no Zone")?;
    let z = usize::from(zone.0);
    let way = away_from_wall(map, point);
    let yaw = yaw_of(way);
    let pushed = |len: usize, item: fn(usize) -> Item| item(len - 1);
    Ok(match entry {
        Entry::Prop(kind) => {
            let (size, yaw) = faced(prop_size(kind), way);
            map.props.push(Prop {
                model: format!("{kind:?}"),
                at: Placement { at: point.to_array(), yaw },
                scale: 1.0,
                collider: Some("box".into()),
                size: Some(size.to_array()),
            });
            pushed(map.props.len(), Item::Prop)
        }
        Entry::Infill => {
            let half = Vec2::splat(INFILL / 2.0);
            let infills = &mut map.zones[z].infills;
            infills.push(Footprint::rect(flat(point) - half, flat(point) + half, point.y));
            Item::Part(z, Part::Infill, infills.len() - 1)
        }
        Entry::Lamp => {
            let ceiling = map.zones[z].ceiling.unwrap_or(map.zones[z].top);
            let at = point.with_y(tidy((ceiling - LAMP_DROP).max(point.y + 1.0)));
            map.lamps.push(Lamp { at: at.to_array(), zone: Some(zone.0), ..Default::default() });
            pushed(map.lamps.len(), Item::Lamp)
        }
        Entry::Spawn(kind) => {
            map.spawn_points.push(SpawnPoint { at: Placement { at: point.to_array(), yaw }, zone: zone.0, kind });
            pushed(map.spawn_points.len(), Item::SpawnPoint)
        }
        Entry::Seat => {
            if map.seats.len() >= ROOM_SEATS {
                return Err(format!("a Map has {ROOM_SEATS} Seats: move one"));
            }
            map.seats.push(Placement { at: point.to_array(), yaw });
            pushed(map.seats.len(), Item::Seat)
        }
        Entry::Perk(perk) => {
            map.machines.perk_machines.push(machine(point, yaw, perk.name()));
            Item::Machine(MachineList::PerkMachine, map.machines.perk_machines.len() - 1)
        }
        Entry::PackAPunch => {
            map.machines.pack_a_punch = vec![machine(point, 0.0, "")];
            Item::Machine(MachineList::PackAPunch, 0)
        }
        Entry::PowerSwitch => {
            map.machines.power_switch = Some(machine(point + Vec3::Y * SWITCH_UP, yaw, ""));
            Item::Machine(MachineList::PowerSwitch, 0)
        }
        Entry::BoxLocation => {
            map.machines.box_locations.push(machine(point, yaw, ""));
            Item::Machine(MachineList::BoxLocation, map.machines.box_locations.len() - 1)
        }
        Entry::Trap => {
            let way_through = |on: &OnWall, joins: Option<(u8, u8)>| -> Option<(Vec3, (u8, u8))> {
                let run = Run::new(map.walls.get(on.wall as usize)?)?;
                let ground = run.point(on.at, 0.0);
                let middle = Vec3::new(ground.x, run.base_at(on.at), ground.y);
                let sides = [1.0, -1.0].map(|side| {
                    let p = run.point(on.at, side * (run.thickness / 2.0 + 0.1));
                    geometry.zone_at(Vec3::new(p.x, middle.y + 1.0, p.y)).map(|zone| zone.0)
                });
                Some((middle, joins.or(sides[0].zip(sides[1]))?))
            };
            let doors = map.doors.iter().filter(|door| door.kind != DoorKind::Linked).filter_map(|door| way_through(&door.on, door.joins));
            let openings = map.openings.iter().filter_map(|opening| way_through(&opening.on, None));
            let (middle, (from, to)) = doors
                .chain(openings)
                .filter(|(middle, _)| middle.distance(point) <= DOORWAY)
                .min_by(|a, b| a.0.distance(point).total_cmp(&b.0.distance(point)))
                .ok_or("a Trap goes in a doorway: click by a Door or an Opening")?;
            let mut trap = machine(middle, 0.0, "");
            trap.settings = vec![("from".into(), from.to_string()), ("to".into(), to.to_string()), ("switch".into(), tidy(middle.x + SWITCH_BESIDE).to_string())];
            map.machines.traps.push(trap);
            Item::Machine(MachineList::Trap, map.machines.traps.len() - 1)
        }
        Entry::TeleporterPad => {
            if map.machines.teleporters.len() >= 2 {
                return Err("a Map has one pair of Teleporter Pads: move one".into());
            }
            map.machines.teleporters.push(machine(point, 0.0, ""));
            Item::Machine(MachineList::Teleporter, map.machines.teleporters.len() - 1)
        }
        Entry::Generator => {
            let n = super::mechanics::add_generator(map, z, point, yaw)?;
            Item::Machine(MachineList::Generator, n)
        }
        Entry::Mainframe => {
            let front = Vec3::new(way.x, 0.0, way.y);
            let arrival = (point + front * 2.4).to_array().map(tidy);
            let holding = map.machines.mainframe.as_ref().map_or([0.0, 0.0, 300.0], |mainframe| mainframe.holding);
            map.machines.mainframe = Some(Mainframe { at: Placement { at: point.to_array(), yaw }, arrival, hounds: arrival, holding });
            Item::Mainframe
        }
        Entry::WallWeapon(_) | Entry::EquipmentWall(_) | Entry::Cut(_) | Entry::Model(_) => unreachable!("hung, cut or a model, above"),
    })
}

/// Hangs a Buyable on the Wall nearest `point`, or `wall`, facing the side `point` is on.
fn hang(map: &mut MapFile, entry: Entry, point: Vec3, wall: Option<usize>, grid: f32) -> Result<Item, String> {
    let (index, run) = match wall {
        Some(i) => (i, map.walls.get(i).and_then(Run::new).ok_or("there is no such Wall")?),
        None => ops::nearest_wall(map, point).map(|spot| (spot.wall, spot.run)).ok_or("there is no Wall there")?,
    };
    if run.length < MOUNT_WIDTH {
        return Err(format!("Wall {index} is too short for it"));
    }
    let along = (flat(point) - run.from).dot(run.along);
    let back = (flat(point) - run.point(along, 0.0)).dot(run.normal()) < 0.0;
    let at = ops::along(run, along, MOUNT_WIDTH, grid);
    let (low, high) = (at - MOUNT_WIDTH / 2.0, at + MOUNT_WIDTH / 2.0);
    if let Some((other, ..)) = cuts::taken(map, index).into_iter().find(|&(_, start, end)| low < end && start < high) {
        return Err(format!("that spot on Wall {index} is taken by {other}: click on a clear part of the Wall"));
    }
    let crowded = map.machines.wall_weapons.iter().chain(&map.machines.equipment_walls).filter_map(|machine| machine.mount.as_ref());
    if crowded.into_iter().any(|mount| mount.on.wall as usize == index && mount.back == back && (mount.on.at - at).abs() < MOUNT_WIDTH) {
        return Err(format!("something is already hung there on Wall {index}: click on a clear part of it"));
    }
    let before = run.point(at, if back { -1.0 } else { 1.0 } * (run.thickness / 2.0 + 0.1));
    let geometry = Geometry::new(map);
    if geometry.zone_at(Vec3::new(before.x, run.base_at(at) + 1.0, before.y)).is_none() {
        return Err("that face of the Wall looks into no Zone".into());
    }
    let mount = Some(Mount { on: OnWall { wall: index as u32, at }, back, height: Some(crate::maps::geometry::MOUNT_HEIGHT) });
    let (list, kind, item) = match entry {
        Entry::WallWeapon(weapon) => (&mut map.machines.wall_weapons, format!("{weapon:?}"), MachineList::WallWeapon),
        Entry::EquipmentWall(wall) => (&mut map.machines.equipment_walls, format!("{wall:?}"), MachineList::EquipmentWall),
        _ => return Err("that doesn't hang on a Wall".into()),
    };
    list.push(Machine { kind, mount, ..Default::default() });
    Ok(Item::Machine(item, list.len() - 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;
    use crate::editor::item;

    #[test]
    fn floor_pieces_face_away_from_the_nearest_wall() {
        let doc = greybox();
        let mut map = doc.map().clone();
        let geometry = Geometry::new(&map);
        // The Start Room's west end and its south side.
        for (at, way) in [(Vec3::new(-13.0, 0.0, 19.0), Vec2::X), (Vec3::new(6.0, 0.0, 25.0), Vec2::NEG_Y)] {
            let item = place(&mut map, &geometry, Entry::Prop(PropKind::Shelf), at, None, 0.25).unwrap();
            let Item::Prop(i) = item else { panic!("{item:?}") };
            assert_eq!(ops::prop_facing(&map.props[i]), way, "at {at}");
            let size = map.props[i].size.unwrap();
            // Its length runs along the Wall at its back.
            assert_eq!(size[0] > size[2], way.x == 0.0, "{size:?}");
            let item = place(&mut map, &geometry, Entry::Perk(Perk::Juggernog), at, None, 0.25).unwrap();
            let Item::Machine(list, i) = item else { panic!("{item:?}") };
            let yaw = item::machine(&map, list, i).unwrap().at.yaw;
            assert!(Vec2::new(yaw.sin(), yaw.cos()).abs_diff_eq(way, 1e-4), "{yaw}");
        }
    }

    #[test]
    fn everything_in_the_catalogue_can_be_placed_in_the_greybox_or_says_why_not() {
        let doc = greybox();
        let geometry = Geometry::new(doc.map());
        let yard = Vec3::new(2.0, 0.0, 3.0);
        for entry in sections().into_iter().flat_map(|(_, entries)| entries) {
            let mut map = doc.map().clone();
            let placed = place(&mut map, &geometry, entry, yard, None, 0.25);
            match placed {
                Ok(item) => {
                    assert_ne!(map, *doc.map(), "{entry:?}");
                    assert!(item::bounds(&map, &Geometry::new(&map), item).is_some(), "{entry:?}");
                }
                // The Greybox has its Seats and its Pads, and the middle of the Yard is no doorway.
                Err(why) => assert!(matches!(entry, Entry::Seat | Entry::TeleporterPad | Entry::Trap), "{entry:?}: {why}"),
            }
        }
        let mut map = doc.map().clone();
        let door = item::bounds(&map, &geometry, Item::Door(0)).unwrap().centre.with_y(0.0);
        place(&mut map, &geometry, Entry::Trap, door, None, 0.25).unwrap();
    }
}

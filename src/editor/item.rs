//! Everything in a Map that can be selected: what there is, what it's called, the box it takes up
//! in the world and which one a ray strikes.

use bevy::prelude::*;

use crate::maps::geometry::footprint::Triangle;
use crate::maps::geometry::{Cut, Geometry, Run};
use crate::maps::validate::{MachineList, Place};
use crate::storage::map_file::model::{Footprint, Machine, MapFile, Zone};
use crate::tuning::*;

/// The parts of a Zone's floor that are their own Footprints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Sunken,
    Raised,
    Ramp,
    Infill,
    Pool,
    Well,
}

impl Part {
    pub const ALL: [Part; 6] = [Part::Sunken, Part::Raised, Part::Ramp, Part::Infill, Part::Pool, Part::Well];

    pub fn label(self) -> &'static str {
        match self {
            Part::Sunken => "Sunken area",
            Part::Raised => "Raised Floor",
            Part::Ramp => "Ramp",
            Part::Infill => "Infill",
            Part::Pool => "Pool",
            Part::Well => "Well",
        }
    }

    pub fn count(self, zone: &Zone) -> usize {
        match self {
            Part::Sunken => zone.sunken.len(),
            Part::Raised => zone.raised.len(),
            Part::Ramp => zone.ramps.len(),
            Part::Infill => zone.infills.len(),
            Part::Pool => zone.pools.len(),
            Part::Well => zone.wells.len(),
        }
    }

    pub fn footprint(self, zone: &Zone, i: usize) -> Option<&Footprint> {
        match self {
            Part::Sunken => zone.sunken.get(i),
            Part::Raised => zone.raised.get(i),
            Part::Ramp => zone.ramps.get(i).map(|ramp| &ramp.footprint),
            Part::Infill => zone.infills.get(i),
            Part::Pool => zone.pools.get(i).map(|pool| &pool.footprint),
            Part::Well => zone.wells.get(i),
        }
    }

    pub fn footprint_mut(self, zone: &mut Zone, i: usize) -> Option<&mut Footprint> {
        match self {
            Part::Sunken => zone.sunken.get_mut(i),
            Part::Raised => zone.raised.get_mut(i),
            Part::Ramp => zone.ramps.get_mut(i).map(|ramp| &mut ramp.footprint),
            Part::Infill => zone.infills.get_mut(i),
            Part::Pool => zone.pools.get_mut(i).map(|pool| &mut pool.footprint),
            Part::Well => zone.wells.get_mut(i),
        }
    }
}

/// Which list of hand edits a path node is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavList {
    Pinned,
    Added,
    Removed,
}

impl NavList {
    pub const ALL: [NavList; 3] = [NavList::Pinned, NavList::Added, NavList::Removed];

    pub fn label(self) -> &'static str {
        match self {
            NavList::Pinned => "Pinned node",
            NavList::Added => "Added node",
            NavList::Removed => "Removed node",
        }
    }

    pub fn nodes(self, map: &MapFile) -> &Vec<[f32; 3]> {
        match self {
            NavList::Pinned => &map.nav.pinned_nodes,
            NavList::Added => &map.nav.added_nodes,
            NavList::Removed => &map.nav.removed_nodes,
        }
    }

    pub fn nodes_mut(self, map: &mut MapFile) -> &mut Vec<[f32; 3]> {
        match self {
            NavList::Pinned => &mut map.nav.pinned_nodes,
            NavList::Added => &mut map.nav.added_nodes,
            NavList::Removed => &mut map.nav.removed_nodes,
        }
    }
}

/// One thing in a Map, by its place in its list. The Power Switch is `Machine(PowerSwitch, 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Zone(usize),
    Part(usize, Part, usize),
    Ground(usize),
    Wall(usize),
    Block(usize),
    Window(usize),
    Door(usize),
    Opening(usize),
    SpawnPoint(usize),
    Seat(usize),
    Prop(usize),
    Lamp(usize),
    Machine(MachineList, usize),
    Mainframe,
    Node(NavList, usize),
}

pub const MACHINE_LISTS: [MachineList; 11] = {
    use MachineList::*;
    [PerkMachine, PackAPunch, PowerSwitch, BoxLocation, WallWeapon, EquipmentWall, Trap, Teleporter, Zipline, JumpPad, Generator]
};

pub fn machine_label(list: MachineList) -> &'static str {
    match list {
        MachineList::PerkMachine => "Perk Machine",
        MachineList::PackAPunch => "Pack-a-Punch",
        MachineList::PowerSwitch => "Power Switch",
        MachineList::BoxLocation => "Box Location",
        MachineList::WallWeapon => "Wall Weapon",
        MachineList::EquipmentWall => "Equipment wall",
        MachineList::Trap => "Trap",
        MachineList::Teleporter => "Teleporter Pad",
        MachineList::Zipline => "Zipline",
        MachineList::JumpPad => "Jump Pad",
        MachineList::Generator => "Generator",
    }
}

pub fn machines(map: &MapFile, list: MachineList) -> &[Machine] {
    let machines = &map.machines;
    match list {
        MachineList::PerkMachine => &machines.perk_machines,
        MachineList::PackAPunch => &machines.pack_a_punch,
        MachineList::PowerSwitch => machines.power_switch.as_slice(),
        MachineList::BoxLocation => &machines.box_locations,
        MachineList::WallWeapon => &machines.wall_weapons,
        MachineList::EquipmentWall => &machines.equipment_walls,
        MachineList::Trap => &machines.traps,
        MachineList::Teleporter => &machines.teleporters,
        MachineList::Zipline => &machines.ziplines,
        MachineList::JumpPad => &machines.jump_pads,
        MachineList::Generator => &machines.generators,
    }
}

/// The list `list` names, or `None` for the Power Switch, which isn't one.
pub fn machines_mut(map: &mut MapFile, list: MachineList) -> Option<&mut Vec<Machine>> {
    let machines = &mut map.machines;
    Some(match list {
        MachineList::PerkMachine => &mut machines.perk_machines,
        MachineList::PackAPunch => &mut machines.pack_a_punch,
        MachineList::PowerSwitch => return None,
        MachineList::BoxLocation => &mut machines.box_locations,
        MachineList::WallWeapon => &mut machines.wall_weapons,
        MachineList::EquipmentWall => &mut machines.equipment_walls,
        MachineList::Trap => &mut machines.traps,
        MachineList::Teleporter => &mut machines.teleporters,
        MachineList::Zipline => &mut machines.ziplines,
        MachineList::JumpPad => &mut machines.jump_pads,
        MachineList::Generator => &mut machines.generators,
    })
}

pub fn machine(map: &MapFile, list: MachineList, i: usize) -> Option<&Machine> {
    machines(map, list).get(i)
}

pub fn machine_mut(map: &mut MapFile, list: MachineList, i: usize) -> Option<&mut Machine> {
    match list {
        MachineList::PowerSwitch => map.machines.power_switch.as_mut().filter(|_| i == 0),
        _ => machines_mut(map, list)?.get_mut(i),
    }
}

/// A box in the world, turned `yaw` radians about the vertical.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub centre: Vec3,
    pub half: Vec3,
    pub yaw: f32,
}

impl Bounds {
    pub fn new(centre: Vec3, size: Vec3, yaw: f32) -> Self {
        Self { centre, half: size / 2.0, yaw }
    }

    /// A box standing on `foot`.
    pub fn standing(foot: Vec3, size: Vec3, yaw: f32) -> Self {
        Self::new(foot + Vec3::Y * size.y / 2.0, size, yaw)
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw)
    }

    /// How far along the ray from `origin` towards `direction` (one unit long) it strikes the box.
    pub fn struck(&self, origin: Vec3, direction: Vec3) -> Option<f32> {
        let back = self.rotation().inverse();
        let (origin, direction) = (back * (origin - self.centre), back * direction);
        let (mut near, mut far) = (0.0_f32, f32::INFINITY);
        for axis in 0..3 {
            if direction[axis].abs() < 1e-8 {
                if origin[axis].abs() > self.half[axis] {
                    return None;
                }
                continue;
            }
            let a = (-self.half[axis] - origin[axis]) / direction[axis];
            let b = (self.half[axis] - origin[axis]) / direction[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near <= far).then_some(near)
    }
}

/// How far along a ray it strikes a triangle.
pub fn strikes(triangle: &Triangle, origin: Vec3, direction: Vec3) -> Option<f32> {
    let [a, b, c] = triangle.0;
    let (ab, ac) = (b - a, c - a);
    let p = direction.cross(ac);
    let det = ab.dot(p);
    if det.abs() < 1e-8 {
        return None;
    }
    let from = origin - a;
    let u = from.dot(p) / det;
    let q = from.cross(ab);
    let v = direction.dot(q) / det;
    let along = ac.dot(q) / det;
    (u >= -1e-4 && v >= -1e-4 && u + v <= 1.0 + 1e-4 && along > 0.0).then_some(along)
}

/// The lowest and highest corner of some Footprints.
pub fn extent<'a>(footprints: impl Iterator<Item = &'a Footprint>) -> Option<(Vec3, Vec3)> {
    let corners = footprints.flat_map(Footprint::solid_triangles).flat_map(|triangle| triangle.0);
    let (min, max) = corners.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), c| (lo.min(c), hi.max(c)));
    (min.x <= max.x).then_some((min, max))
}

fn between(min: Vec3, max: Vec3) -> Bounds {
    Bounds::new((min + max) / 2.0, (max - min).max(Vec3::splat(0.05)), 0.0)
}

/// The Wall `on` names and where `cut` takes it, as a box.
fn gap(map: &MapFile, wall: u32, cut: impl FnOnce(&Run) -> Option<Cut>, at: f32) -> Option<Bounds> {
    let run = Run::new(map.walls.get(wall as usize)?)?;
    // One that doesn't fit still shows where it is, so it can be picked and moved.
    let (middle, width, low, high) = cut(&run).map_or_else(
        || (at, 1.0, run.base_at(at), run.base_at(at) + 2.0),
        |cut| (cut.middle(), cut.width(), cut.bottom, cut.head),
    );
    let ground = run.point(middle, 0.0);
    let centre = Vec3::new(ground.x, (low + high) / 2.0, ground.y);
    Some(Bounds::new(centre, Vec3::new(width, high - low, run.thickness + 0.12), yaw_of(&run)))
}

fn yaw_of(run: &Run) -> f32 {
    f32::atan2(-run.along.y, run.along.x)
}

/// The box a machine takes up.
fn machine_bounds(geometry: &Geometry, list: MachineList, i: usize, machine: &Machine) -> Option<Bounds> {
    let at = Vec3::from(machine.at.at);
    let yaw = machine.at.yaw;
    Some(match list {
        MachineList::WallWeapon | MachineList::EquipmentWall if machine.mount.is_some() => {
            let hung = if list == MachineList::WallWeapon { &geometry.wall_weapons } else { &geometry.equipment_walls };
            let mount = hung.iter().find(|mount| mount.index == i)?;
            Bounds::new(mount.centre + Vec3::new(mount.facing.x, 0.0, mount.facing.y) * 0.04, Vec3::new(1.2, 0.5, 0.08), mount.facing.x.atan2(mount.facing.y))
        }
        MachineList::PerkMachine => Bounds::standing(at, PERK_MACHINE_SIZE, yaw),
        MachineList::PackAPunch => Bounds::standing(at, PACK_A_PUNCH_SIZE, 0.0),
        MachineList::BoxLocation => Bounds::standing(at, MYSTERY_BOX_SIZE, yaw),
        MachineList::PowerSwitch => Bounds::new(at, Vec3::new(0.5, 0.7, 0.3), yaw),
        MachineList::Teleporter => Bounds::standing(at, Vec3::new(2.0 * TELEPORTER_PAD_RADIUS, 0.15, 2.0 * TELEPORTER_PAD_RADIUS), 0.0),
        MachineList::Trap => Bounds::standing(at, Vec3::new(2.4, 0.12, 0.6), 0.0),
        _ => Bounds::standing(at, Vec3::ONE, yaw),
    })
}

/// The box `item` takes up in `map`, whose geometry is `geometry`. `None` for one that isn't
/// there, or has no shape.
pub fn bounds(map: &MapFile, geometry: &Geometry, item: Item) -> Option<Bounds> {
    match item {
        Item::Zone(i) => {
            let zone = map.zones.get(i)?;
            let (min, max) = extent(std::iter::once(&zone.floor).chain(&zone.sunken))?;
            Some(between(min, max.with_y(zone.top.max(max.y))))
        }
        Item::Part(zone, part, i) => {
            let zone = map.zones.get(zone)?;
            let (mut min, mut max) = extent(std::iter::once(part.footprint(zone, i)?))?;
            match part {
                Part::Infill => max.y = zone.ceiling.unwrap_or(zone.top).max(min.y),
                Part::Raised => min.y = zone.floor.lowest().unwrap_or(min.y).min(min.y),
                _ => {}
            }
            Some(between(min, max))
        }
        Item::Ground(i) => extent(std::iter::once(&map.ground.get(i)?.footprint)).map(|(min, max)| between(min, max)),
        Item::Wall(i) => {
            let run = Run::new(map.walls.get(i)?)?;
            let middle = run.point(run.length / 2.0, 0.0);
            let base = run.base_at(run.length / 2.0);
            Some(Bounds::standing(Vec3::new(middle.x, base, middle.y), Vec3::new(run.length, run.height, run.thickness), yaw_of(&run)))
        }
        Item::Block(i) => map.blocks.get(i).map(|block| Bounds::new(Vec3::from(block.at), Vec3::from(block.size), 0.0)),
        Item::Window(i) => map.windows.get(i).and_then(|window| gap(map, window.on.wall, |run| Cut::window(run, window.on.at), window.on.at)),
        Item::Door(i) => map.doors.get(i).and_then(|door| gap(map, door.on.wall, |run| Cut::door(run, door.on.at), door.on.at)),
        Item::Opening(i) => map.openings.get(i).and_then(|opening| gap(map, opening.on.wall, |run| Cut::opening(run, opening.on.at, opening.width, opening.height), opening.on.at)),
        Item::SpawnPoint(i) => map.spawn_points.get(i).map(|spawn| Bounds::standing(Vec3::from(spawn.at.at), Vec3::new(0.5, 0.8, 0.5), spawn.at.yaw)),
        Item::Seat(i) => map.seats.get(i).map(|seat| Bounds::standing(Vec3::from(seat.at), Vec3::new(0.6, 1.8, 0.6), seat.yaw)),
        Item::Prop(i) => {
            let prop = map.props.get(i)?;
            let scale = if prop.scale > 0.0 { prop.scale } else { 1.0 };
            // The game keeps a Prop's box square to the world: turning one swaps its sides.
            Some(Bounds::standing(Vec3::from(prop.at.at), Vec3::from(prop.size.unwrap_or([1.0; 3])) * scale, 0.0))
        }
        Item::Lamp(i) => map.lamps.get(i).map(|lamp| Bounds::new(Vec3::from(lamp.at), Vec3::splat(0.4), 0.0)),
        Item::Machine(list, i) => machine_bounds(geometry, list, i, machine(map, list, i)?),
        Item::Mainframe => map.machines.mainframe.as_ref().map(|mainframe| Bounds::standing(Vec3::from(mainframe.at.at), MAINFRAME_SIZE, mainframe.at.yaw)),
        Item::Node(list, i) => list.nodes(map).get(i).map(|&at| Bounds::new(Vec3::from(at) + Vec3::Y * 0.15, Vec3::splat(0.3), 0.0)),
    }
}

/// Every item of a Map, kind by kind, as the outliner lists them.
pub fn all(map: &MapFile) -> Vec<(&'static str, Vec<Item>)> {
    let mut zones = Vec::new();
    for (z, zone) in map.zones.iter().enumerate() {
        zones.push(Item::Zone(z));
        for part in Part::ALL {
            zones.extend((0..part.count(zone)).map(|i| Item::Part(z, part, i)));
        }
    }
    let mut groups: Vec<(&'static str, Vec<Item>)> = vec![
        ("Zones", zones),
        ("Ground", (0..map.ground.len()).map(Item::Ground).collect()),
        ("Walls", (0..map.walls.len()).map(Item::Wall).collect()),
        ("Blocks", (0..map.blocks.len()).map(Item::Block).collect()),
        ("Windows", (0..map.windows.len()).map(Item::Window).collect()),
        ("Doors", (0..map.doors.len()).map(Item::Door).collect()),
        ("Openings", (0..map.openings.len()).map(Item::Opening).collect()),
        ("Spawn Points", (0..map.spawn_points.len()).map(Item::SpawnPoint).collect()),
        ("Seats", (0..map.seats.len()).map(Item::Seat).collect()),
        ("Props", (0..map.props.len()).map(Item::Prop).collect()),
        ("Lamps", (0..map.lamps.len()).map(Item::Lamp).collect()),
    ];
    let mut placed: Vec<Item> = MACHINE_LISTS.into_iter().flat_map(|list| (0..machines(map, list).len()).map(move |i| Item::Machine(list, i))).collect();
    placed.extend(map.machines.mainframe.as_ref().map(|_| Item::Mainframe));
    groups.push(("Machines and Buyables", placed));
    groups.push(("Path edits", NavList::ALL.into_iter().flat_map(|list| (0..list.nodes(map).len()).map(move |i| Item::Node(list, i))).collect()));
    groups
}

/// How `item` reads in the outliner.
pub fn label(map: &MapFile, item: Item) -> String {
    let zone_name = |i: usize| map.zones.get(i).map_or("?", |zone| zone.name.as_str());
    match item {
        Item::Zone(i) => zone_name(i).to_string(),
        Item::Part(zone, part, i) => format!("  {} {i} of {}", part.label(), zone_name(zone)),
        Item::Ground(i) => format!("Ground {i}"),
        Item::Wall(i) => format!("Wall {i}"),
        Item::Block(i) => format!("Block {i}"),
        Item::Window(i) => format!("Window {i}"),
        Item::Door(i) => format!("Door {i}"),
        Item::Opening(i) => format!("Opening {i}"),
        Item::SpawnPoint(i) => map.spawn_points.get(i).map_or_else(String::new, |spawn| format!("{:?} {i} in {}", spawn.kind, zone_name(spawn.zone.into()))),
        Item::Seat(i) => format!("Seat {}", i + 1),
        Item::Prop(i) => map.props.get(i).map_or_else(String::new, |prop| format!("{} {i}", prop.model)),
        Item::Lamp(i) => format!("Lamp {i}"),
        Item::Machine(list, i) => match machine(map, list, i).map(|machine| machine.kind.as_str()) {
            Some(kind) if !kind.is_empty() => format!("{}: {kind}", machine_label(list)),
            _ => format!("{} {i}", machine_label(list)),
        },
        Item::Mainframe => "Mainframe".into(),
        Item::Node(list, i) => format!("{} {i}", list.label()),
    }
}

/// The item a validation finding is about, if it is about one.
pub fn of_place(place: Place) -> Option<Item> {
    Some(match place {
        Place::Zone(i) => Item::Zone(i),
        Place::Ground(i) => Item::Ground(i),
        Place::Wall(i) => Item::Wall(i),
        Place::Window(i) => Item::Window(i),
        Place::Door(i) => Item::Door(i),
        Place::Opening(i) => Item::Opening(i),
        Place::Seat(i) => Item::Seat(i),
        Place::SpawnPoint(i) => Item::SpawnPoint(i),
        Place::Prop(i) => Item::Prop(i),
        Place::Lamp(i) => Item::Lamp(i),
        Place::Machine(list, i) => Item::Machine(list, i),
        Place::Map | Place::NavEdit | Place::Mechanic | Place::Asset(_) | Place::Spot => return None,
    })
}

/// The triangles of every floor of a Map that could be stood on or built on.
pub fn floors(map: &MapFile) -> impl Iterator<Item = Triangle> + '_ {
    let zones = map.zones.iter().flat_map(|zone| std::iter::once(&zone.floor).chain(&zone.sunken).chain(&zone.raised).chain(zone.ramps.iter().map(|ramp| &ramp.footprint)));
    let footprints = zones.chain(map.ground.iter().map(|ground| &ground.footprint)).flat_map(Footprint::solid_triangles);
    let tops = map.blocks.iter().flat_map(|block| {
        let (at, half) = (Vec3::from(block.at), Vec3::from(block.size) / 2.0);
        let flat = Vec2::new(at.x, at.z);
        let reach = Vec2::new(half.x, half.z);
        Footprint::rect(flat - reach, flat + reach, at.y + half.y).solid_triangles().collect::<Vec<_>>()
    });
    footprints.chain(tops)
}

/// Where a ray first strikes a floor.
pub fn floor_struck(map: &MapFile, origin: Vec3, direction: Vec3) -> Option<(f32, Vec3)> {
    floors(map).filter_map(|triangle| strikes(&triangle, origin, direction)).min_by(f32::total_cmp).map(|along| (along, origin + direction * along))
}

/// What a click along a ray picks: the nearest thing it strikes, or failing any, the Zone or
/// ground whose floor it strikes. Floors don't hide things behind them from a click, nor do Zones'
/// volumes.
pub fn pick(map: &MapFile, geometry: &Geometry, origin: Vec3, direction: Vec3) -> Option<Item> {
    let things = all(map)
        .into_iter()
        .flat_map(|(_, items)| items)
        .filter(|item| !matches!(item, Item::Zone(_) | Item::Ground(_) | Item::Part(_, Part::Well | Part::Pool, _)))
        .filter_map(|item| {
            let shape = bounds(map, geometry, item)?;
            let along = shape.struck(origin, direction)?;
            // A Wall gives way to what is cut into it or hangs on it.
            let along = if matches!(item, Item::Wall(_)) { along + 0.2 } else { along };
            Some((along, item))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let floor = floor_struck(map, origin, direction);
    match (things, floor) {
        // Something behind the floor that was clicked is under it, out of sight.
        (Some((along, item)), Some((ground, _))) if along <= ground + 0.3 => Some(item),
        (Some((_, item)), None) => Some(item),
        (_, Some((_, at))) => geometry
            .zone_at(at + Vec3::Y * 0.1)
            .map(|zone| Item::Zone(zone.0.into()))
            .or_else(|| map.ground.iter().position(|ground| ground.footprint.height_at(Vec2::new(at.x, at.z)).is_some_and(|y| (y - at.y).abs() < 0.05)).map(Item::Ground)),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;

    #[test]
    fn everything_in_the_greybox_is_listed_and_has_a_box() {
        let doc = greybox();
        let map = doc.map();
        let geometry = Geometry::new(map);
        let groups = all(map);
        let count: usize = groups.iter().map(|(_, items)| items.len()).sum();
        assert!(count > 200, "{count}");
        for item in groups.into_iter().flat_map(|(_, items)| items) {
            assert!(bounds(map, &geometry, item).is_some(), "{item:?}");
            assert!(!label(map, item).is_empty(), "{item:?}");
        }
    }

    #[test]
    fn a_ray_down_onto_a_prop_picks_it_and_one_onto_bare_floor_its_zone() {
        let doc = greybox();
        let map = doc.map();
        let geometry = Geometry::new(map);
        // A crate in the Yard.
        let at = Vec3::from(map.props[2].at.at);
        assert_eq!(pick(map, &geometry, at + Vec3::Y * 3.0, Vec3::NEG_Y), Some(Item::Prop(2)));
        let bare = Vec3::new(2.0, 3.0, 3.0);
        let yard = geometry.zone_at(bare.with_y(0.1)).unwrap();
        assert_eq!(pick(map, &geometry, bare, Vec3::NEG_Y), Some(Item::Zone(yard.0.into())));
    }
}

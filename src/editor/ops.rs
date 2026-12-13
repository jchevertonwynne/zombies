//! What can be done to the things in a Map: moving, turning, resizing and deleting them. Each is
//! plain arithmetic on the `MapFile`, and keeps it the kind of Map the game plays: Props stay boxes
//! square to the world, and what hangs on a Wall stays on one.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use crate::maps::geometry::{Cut, Geometry, Run};
use crate::maps::validate::MachineList;
use crate::storage::map_file::model::{Footprint, MapFile, Mount, OnWall, Prop};

use super::item::{self, Item, Part};

/// How near another Wall a thing being slid has to be to leave the one it's on.
const LEAP: f32 = 0.35;
/// The least a thing can be resized to.
pub const LEAST_SIZE: f32 = 0.1;
/// How far apart two sides may be and still count as a square.
const SQUARE: f32 = 1e-3;

/// Turns an angle to within a half turn either way of north.
fn wrap(angle: f32) -> f32 {
    let turned = angle.rem_euclid(TAU);
    if turned > PI + 1e-4 { turned - TAU } else { turned }
}

/// A number with the rounding error of arithmetic on it taken off: to a tenth of a millimetre.
pub fn tidy(value: f32) -> f32 {
    (value * 10_000.0).round() / 10_000.0
}

fn add(at: &mut [f32; 3], delta: Vec3) {
    *at = (Vec3::from(*at) + delta).to_array().map(tidy);
}

fn shift(footprint: &mut Footprint, delta: Vec3) {
    for vertex in &mut footprint.vertices {
        *vertex = [tidy(vertex[0] + delta.x), tidy(vertex[1] + delta.z), tidy(vertex[2] + delta.y)];
    }
}

/// The Zone a thing standing at `at` is in.
fn zone_at(map: &MapFile, at: [f32; 3]) -> Option<u8> {
    Geometry::new(map).zone_at(Vec3::from(at) + Vec3::Y * 0.1).map(|zone| zone.0)
}

/// The place on a Wall nearest a spot: which Wall, how far along it and which face the spot is
/// before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallSpot {
    pub wall: usize,
    pub at: f32,
    /// Whether the spot is before the Wall's back face.
    pub back: bool,
    /// How far the spot is from the Wall's line.
    pub away: f32,
    pub run: Run,
}

fn spot_on(wall: usize, run: Run, point: Vec3) -> WallSpot {
    let flat = Vec2::new(point.x, point.z);
    let at = (flat - run.from).dot(run.along).clamp(0.0, run.length);
    let off = (flat - run.point(at, 0.0)).dot(run.normal());
    WallSpot { wall, at, back: off < 0.0, away: flat.distance(run.point(at, 0.0)), run }
}

/// The Wall nearest `point` among those that stand beside its height.
pub fn nearest_wall(map: &MapFile, point: Vec3) -> Option<WallSpot> {
    map.walls
        .iter()
        .enumerate()
        .filter_map(|(i, wall)| Some((i, Run::new(wall)?)))
        .map(|(i, run)| spot_on(i, run, point))
        .filter(|spot| {
            let base = spot.run.base_at(spot.at);
            (base - 0.5..base + spot.run.height + 0.1).contains(&point.y)
        })
        .min_by(|a, b| a.away.total_cmp(&b.away))
}

/// Where a `width` wide thing hung or cut at `on` comes to when it is slid by `delta`: along its
/// own Wall, or onto another that is clearly nearer.
fn slid(map: &MapFile, on: &OnWall, height: f32, width: f32, delta: Vec3, grid: f32) -> Option<WallSpot> {
    let own = Run::new(map.walls.get(on.wall as usize)?)?;
    let ground = own.point(on.at, 0.0);
    let target = Vec3::new(ground.x, own.base_at(on.at) + height, ground.y) + delta;
    let mut spot = spot_on(on.wall as usize, own, target);
    if let Some(other) = nearest_wall(map, target)
        && other.wall != spot.wall
        && other.away + LEAP < spot.away
    {
        spot = other;
    }
    spot.at = along(spot.run, spot.at, width, grid);
    Some(spot)
}

/// `at` snapped to `grid` and kept where a `width` wide thing fits on `run`.
pub fn along(run: Run, at: f32, width: f32, grid: f32) -> f32 {
    let half = (width / 2.0).min(run.length / 2.0);
    tidy(snap(at, grid).clamp(half, run.length - half))
}

/// `value` to the nearest multiple of `step`, or left alone for no step.
pub fn snap(value: f32, step: f32) -> f32 {
    if step > 0.0 { tidy((value / step).round() * step) } else { value }
}

/// The width a thing on a Wall takes up.
fn cut_width(cut: impl FnOnce(&Run) -> Option<Cut>, map: &MapFile, on: &OnWall) -> f32 {
    map.walls.get(on.wall as usize).and_then(Run::new).and_then(|run| cut(&run)).map_or(1.2, |cut| cut.width())
}

/// How wide a wall mount's outline is.
pub const MOUNT_WIDTH: f32 = 1.2;

/// Moves `item` by `delta`. What is cut into or hung on a Wall slides along it (or onto a nearer
/// one) instead; a Spawn Point and a lamp take the Zone they come to.
pub fn translate(map: &mut MapFile, item: Item, delta: Vec3) {
    translate_snapped(map, item, delta, 0.0);
}

/// [`translate`], with places along Walls snapped to `grid`.
pub fn translate_snapped(map: &mut MapFile, item: Item, delta: Vec3, grid: f32) {
    if delta == Vec3::ZERO {
        return;
    }
    match item {
        Item::Zone(i) => {
            let Some(zone) = map.zones.get_mut(i) else { return };
            shift(&mut zone.floor, delta);
            for list in [&mut zone.sunken, &mut zone.wells, &mut zone.raised, &mut zone.infills] {
                list.iter_mut().for_each(|footprint| shift(footprint, delta));
            }
            zone.ramps.iter_mut().for_each(|ramp| shift(&mut ramp.footprint, delta));
            for pool in &mut zone.pools {
                shift(&mut pool.footprint, delta);
                pool.surface += delta.y;
            }
            zone.top = tidy(zone.top + delta.y);
            zone.ceiling = zone.ceiling.map(|ceiling| tidy(ceiling + delta.y));
        }
        Item::Part(zone, part, i) => {
            if let Some(footprint) = map.zones.get_mut(zone).and_then(|zone| part.footprint_mut(zone, i)) {
                shift(footprint, delta);
            }
        }
        Item::Ground(i) => {
            if let Some(ground) = map.ground.get_mut(i) {
                shift(&mut ground.footprint, delta);
            }
        }
        Item::Wall(i) => {
            if let Some(wall) = map.walls.get_mut(i) {
                wall.from = [tidy(wall.from[0] + delta.x), tidy(wall.from[1] + delta.z)];
                wall.to = [tidy(wall.to[0] + delta.x), tidy(wall.to[1] + delta.z)];
                wall.base = wall.base.map(|base| tidy(base + delta.y));
            }
        }
        Item::Block(i) => {
            if let Some(block) = map.blocks.get_mut(i) {
                add(&mut block.at, delta);
            }
        }
        Item::Window(i) => {
            let Some(on) = map.windows.get(i).map(|window| window.on.clone()) else { return };
            let width = cut_width(|run| Cut::window(run, run.length / 2.0), map, &on);
            if let Some(spot) = slid(map, &on, 1.5, width, delta, grid) {
                let window = &mut map.windows[i];
                if spot.wall != on.wall as usize {
                    // Which face looks out is worked out afresh on another Wall.
                    window.out_back = None;
                }
                window.on = OnWall { wall: spot.wall as u32, at: spot.at };
            }
        }
        Item::Door(i) => {
            let Some(on) = map.doors.get(i).map(|door| door.on.clone()) else { return };
            let width = cut_width(|run| Cut::door(run, run.length / 2.0), map, &on);
            if let Some(spot) = slid(map, &on, 1.5, width, delta, grid) {
                map.doors[i].on = OnWall { wall: spot.wall as u32, at: spot.at };
            }
        }
        Item::Opening(i) => {
            let Some(opening) = map.openings.get(i) else { return };
            let (on, width) = (opening.on.clone(), opening.width);
            if let Some(spot) = slid(map, &on, 1.5, width, delta, grid) {
                map.openings[i].on = OnWall { wall: spot.wall as u32, at: spot.at };
            }
        }
        Item::SpawnPoint(i) => {
            let Some(spawn) = map.spawn_points.get_mut(i) else { return };
            add(&mut spawn.at.at, delta);
            let at = spawn.at.at;
            if let Some(zone) = zone_at(map, at) {
                map.spawn_points[i].zone = zone;
            }
        }
        Item::Seat(i) => {
            if let Some(seat) = map.seats.get_mut(i) {
                add(&mut seat.at, delta);
            }
        }
        Item::Prop(i) => {
            if let Some(prop) = map.props.get_mut(i) {
                add(&mut prop.at.at, delta);
            }
        }
        Item::Lamp(i) => {
            let Some(lamp) = map.lamps.get_mut(i) else { return };
            add(&mut lamp.at, delta);
            let at = lamp.at;
            // One that names a Zone follows into another's volume; above them all, it keeps its own.
            if map.lamps[i].zone.is_some()
                && let Some(zone) = Geometry::new(map).zone_at(Vec3::from(at))
            {
                map.lamps[i].zone = Some(zone.0);
            }
        }
        Item::Machine(list, i) => {
            let Some(machine) = item::machine(map, list, i) else { return };
            if let Some(mount) = machine.mount.clone() {
                let height = mount.height.unwrap_or(crate::maps::geometry::MOUNT_HEIGHT);
                let Some(spot) = slid(map, &mount.on, height, MOUNT_WIDTH, delta, grid) else { return };
                let same = spot.wall == mount.on.wall as usize;
                // Along its own Wall it keeps its face; onto another, it takes the one it came from.
                let back = if same { mount.back } else { spot.back };
                let lifted = if delta.y == 0.0 { mount.height } else { Some(tidy((height + delta.y).max(0.3))) };
                if let Some(machine) = item::machine_mut(map, list, i) {
                    machine.mount = Some(Mount { on: OnWall { wall: spot.wall as u32, at: spot.at }, back, height: lifted });
                }
                return;
            }
            let Some(machine) = item::machine_mut(map, list, i) else { return };
            add(&mut machine.at.at, delta);
            // A Trap's switch stands beside its doorway, and goes with it.
            if list == MachineList::Trap {
                for (key, value) in &mut machine.settings {
                    if key == "switch"
                        && let Ok(x) = value.parse::<f32>()
                    {
                        *value = tidy(x + delta.x).to_string();
                    }
                }
            }
        }
        Item::Mainframe => {
            if let Some(mainframe) = &mut map.machines.mainframe {
                add(&mut mainframe.at.at, delta);
                add(&mut mainframe.arrival, delta);
                add(&mut mainframe.hounds, delta);
            }
        }
        Item::Node(list, i) => {
            if let Some(node) = list.nodes_mut(map).get_mut(i) {
                add(node, delta);
            }
        }
    }
}

/// How an item can be turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turning {
    /// Not at all.
    None,
    /// By quarter turns.
    Quarter,
    /// By any angle.
    Free,
}

pub fn turning(map: &MapFile, item: Item) -> Turning {
    match item {
        // A Prop turns freely (the game turns its box, nav and model with it); the quarters keep its box square, swapping its sides.
        Item::Prop(_) => Turning::Free,
        Item::Wall(_) | Item::Block(_) | Item::Zone(_) | Item::Part(..) | Item::Ground(_) | Item::Window(_) => Turning::Quarter,
        Item::SpawnPoint(_) | Item::Seat(_) | Item::Mainframe => Turning::Free,
        Item::Machine(list, i) => match list {
            _ if item::machine(map, list, i).is_some_and(|machine| machine.mount.is_some()) => Turning::Quarter,
            // A Pad and a Trap have no front.
            MachineList::Teleporter | MachineList::Trap => Turning::None,
            _ => Turning::Free,
        },
        Item::Door(_) | Item::Opening(_) | Item::Lamp(_) | Item::Node(..) => Turning::None,
    }
}

/// How many quarter turns `angle` comes to, 0 to 3.
fn quarters(angle: f32) -> u32 {
    (angle / FRAC_PI_2).round().rem_euclid(4.0) as u32
}

/// Turns a Prop a quarter. Its box stays square to the world, so one longer one way than the
/// other swaps its sides, and faces the model with its yaw the way the game lays it.
fn turn_prop(prop: &mut Prop) {
    let size = prop.size.unwrap_or([1.0; 3]);
    let yaw = prop.at.yaw;
    if (size[0] - size[2]).abs() < SQUARE {
        prop.at.yaw = wrap(yaw + FRAC_PI_2);
    } else {
        // Facing south (long along x) turns to east (long along z), east to north, north to west.
        if size[2] > size[0] {
            prop.at.yaw = wrap(yaw + PI);
        }
        prop.size = Some([size[2], size[1], size[0]]);
    }
}

/// Which way a Prop's front looks.
pub fn prop_facing(prop: &Prop) -> Vec2 {
    let size = prop.size.unwrap_or([1.0; 3]);
    let long_along_z = size[2] - size[0] > SQUARE;
    let yaw = prop.at.yaw + if long_along_z { FRAC_PI_2 } else { 0.0 };
    Vec2::new(yaw.sin().round(), yaw.cos().round())
}

fn spin(point: Vec2, about: Vec2, quarter_turns: u32) -> Vec2 {
    let mut off = point - about;
    for _ in 0..quarter_turns {
        // Anticlockwise from above, as a yaw turns.
        off = Vec2::new(off.y, -off.x);
    }
    about + off
}

fn spin_footprint(footprint: &mut Footprint, about: Vec2, quarter_turns: u32) {
    for vertex in &mut footprint.vertices {
        let turned = spin(Vec2::new(vertex[0], vertex[1]), about, quarter_turns);
        (vertex[0], vertex[1]) = (tidy(turned.x), tidy(turned.y));
    }
}

fn middle<'a>(footprints: impl Iterator<Item = &'a Footprint>) -> Option<Vec2> {
    item::extent(footprints).map(|(min, max)| Vec2::new((min.x + max.x) / 2.0, (min.z + max.z) / 2.0))
}

fn zone_footprints(zone: &mut crate::storage::map_file::model::Zone) -> impl Iterator<Item = &mut Footprint> {
    std::iter::once(&mut zone.floor)
        .chain(&mut zone.sunken)
        .chain(&mut zone.wells)
        .chain(&mut zone.raised)
        .chain(zone.ramps.iter_mut().map(|ramp| &mut ramp.footprint))
        .chain(&mut zone.infills)
        .chain(zone.pools.iter_mut().map(|pool| &mut pool.footprint))
}

/// Turns `item` by `angle` radians about the vertical, as near as it can be turned (see
/// [`turning`]). A window and what hangs on a Wall turn to the other face.
pub fn rotate(map: &mut MapFile, item: Item, angle: f32) {
    let turn = turning(map, item);
    let quarter = quarters(angle);
    if turn == Turning::None || angle == 0.0 || (turn == Turning::Quarter && quarter == 0) {
        return;
    }
    let yawed = |yaw: &mut f32| *yaw = wrap(*yaw + angle);
    match item {
        Item::Prop(i) => {
            let custom = map.props.get(i).is_some_and(|prop| crate::maps::custom_assets::is_custom_model(&map.assets, &prop.model));
            if let Some(prop) = map.props.get_mut(i) {
                // One of the Player's own models turns as it is: its yaw, and the box round it with it.
                let whole = (angle / FRAC_PI_2 - (angle / FRAC_PI_2).round()).abs() < 1e-3;
                if custom {
                    prop.at.yaw = wrap(prop.at.yaw + angle);
                } else if whole {
                    (0..quarter).for_each(|_| turn_prop(prop));
                } else {
                    // Off the quarters the game turns its box by what is left of the yaw past the nearest quarter, so the box's
                    // sides swap where that quarter changes: the box then turns on with the yaw, not jumping a quarter.
                    let before = crate::maps::map::file::prop_turn(prop.at.yaw).0;
                    prop.at.yaw = wrap(prop.at.yaw + angle);
                    let after = crate::maps::map::file::prop_turn(prop.at.yaw).0;
                    if before.abs_diff(after) % 2 == 1 && let Some([x, y, z]) = prop.size {
                        prop.size = Some([z, y, x]);
                    }
                }
            }
        }
        Item::Wall(i) => {
            let Some(wall) = map.walls.get_mut(i) else { return };
            let about = (Vec2::from(wall.from) + Vec2::from(wall.to)) / 2.0;
            wall.from = spin(wall.from.into(), about, quarter).to_array().map(tidy);
            wall.to = spin(wall.to.into(), about, quarter).to_array().map(tidy);
        }
        Item::Block(i) => {
            if let Some(block) = map.blocks.get_mut(i)
                && quarter % 2 == 1
            {
                block.size.swap(0, 2);
            }
        }
        Item::Zone(i) => {
            let Some(zone) = map.zones.get_mut(i) else { return };
            let Some(about) = middle(std::iter::once(&zone.floor).chain(&zone.sunken)) else { return };
            zone_footprints(zone).for_each(|footprint| spin_footprint(footprint, about, quarter));
        }
        Item::Part(zone, part, i) => {
            if let Some(footprint) = map.zones.get_mut(zone).and_then(|zone| part.footprint_mut(zone, i))
                && let Some(about) = middle(std::iter::once(&*footprint))
            {
                spin_footprint(footprint, about, quarter);
            }
        }
        Item::Ground(i) => {
            if let Some(ground) = map.ground.get_mut(i)
                && let Some(about) = middle(std::iter::once(&ground.footprint))
            {
                spin_footprint(&mut ground.footprint, about, quarter);
            }
        }
        Item::Window(i) => {
            if quarter == 0 {
                return;
            }
            // The face it looks out of now, said or worked out, and the other.
            let geometry = Geometry::new(map);
            let now = map.windows.get(i).and_then(|window| window.out_back).or_else(|| {
                let built = geometry.windows.iter().find(|built| usize::from(built.barrier.0) == i)?;
                Some(built.out.dot(built.run.normal()) < 0.0)
            });
            if let Some(window) = map.windows.get_mut(i) {
                window.out_back = Some(!now.unwrap_or(false));
            }
        }
        Item::SpawnPoint(i) => {
            if let Some(spawn) = map.spawn_points.get_mut(i) {
                yawed(&mut spawn.at.yaw);
            }
        }
        Item::Seat(i) => {
            if let Some(seat) = map.seats.get_mut(i) {
                yawed(&mut seat.yaw);
            }
        }
        Item::Machine(list, i) => {
            if let Some(machine) = item::machine_mut(map, list, i) {
                match &mut machine.mount {
                    Some(mount) if quarter != 0 => mount.back = !mount.back,
                    Some(_) => {}
                    None => yawed(&mut machine.at.yaw),
                }
            }
        }
        Item::Mainframe => {
            if let Some(mainframe) = &mut map.machines.mainframe {
                yawed(&mut mainframe.at.yaw);
                let about = Vec3::from(mainframe.at.at);
                for spot in [&mut mainframe.arrival, &mut mainframe.hounds] {
                    *spot = (about + Quat::from_rotation_y(angle) * (Vec3::from(*spot) - about)).to_array().map(tidy);
                }
            }
        }
        Item::Door(_) | Item::Opening(_) | Item::Lamp(_) | Item::Node(..) => {}
    }
}

/// Which of its sides an item can be resized along.
pub fn scaling(item: Item) -> [bool; 3] {
    match item {
        Item::Prop(_) | Item::Block(_) | Item::Zone(_) | Item::Wall(_) => [true; 3],
        Item::Part(_, Part::Infill, _) | Item::Ground(_) => [true, false, true],
        Item::Part(..) => [true, true, true],
        Item::Opening(_) => [true, true, true],
        _ => [false; 3],
    }
}

/// Stretches a Footprint's corners about `about` on the ground, and its heights above `foot`.
fn stretch(footprint: &mut Footprint, about: Vec2, foot: f32, factor: Vec3) {
    for vertex in &mut footprint.vertices {
        *vertex = [
            tidy(about.x + (vertex[0] - about.x) * factor.x),
            tidy(about.y + (vertex[1] - about.y) * factor.z),
            tidy(foot + (vertex[2] - foot) * factor.y),
        ];
    }
}

fn grown(size: f32, factor: f32) -> f32 {
    tidy((size * factor).max(LEAST_SIZE))
}

/// Resizes `item` by `factor` along the world's axes, about its middle on the ground and from its
/// foot upwards. A Wall's length takes whichever of x and z it runs along.
pub fn scale(map: &mut MapFile, item: Item, factor: Vec3) {
    if factor == Vec3::ONE || !factor.is_finite() || factor.min_element() <= 0.0 {
        return;
    }
    match item {
        Item::Prop(i) => {
            if let Some(prop) = map.props.get_mut(i) {
                let size = prop.size.unwrap_or([1.0; 3]);
                prop.size = Some([grown(size[0], factor.x), grown(size[1], factor.y), grown(size[2], factor.z)]);
            }
        }
        Item::Block(i) => {
            if let Some(block) = map.blocks.get_mut(i) {
                let foot = block.at[1] - block.size[1] / 2.0;
                block.size = [grown(block.size[0], factor.x), grown(block.size[1], factor.y), grown(block.size[2], factor.z)];
                block.at[1] = tidy(foot + block.size[1] / 2.0);
            }
        }
        Item::Wall(i) => {
            if let Some(wall) = map.walls.get_mut(i) {
                let (from, to) = (Vec2::from(wall.from), Vec2::from(wall.to));
                let along = (to - from).normalize_or_zero();
                let lengthen = if along.x.abs() >= along.y.abs() { factor.x } else { factor.z };
                let middle = (from + to) / 2.0;
                let half = (to - from) / 2.0 * lengthen;
                wall.from = (middle - half).to_array().map(tidy);
                wall.to = (middle + half).to_array().map(tidy);
                wall.height = grown(wall.height, factor.y);
            }
        }
        Item::Zone(i) => {
            let Some(zone) = map.zones.get_mut(i) else { return };
            let Some(about) = middle(std::iter::once(&zone.floor).chain(&zone.sunken)) else { return };
            let foot = zone.floor.lowest().unwrap_or(0.0);
            zone_footprints(zone).for_each(|footprint| stretch(footprint, about, foot, factor));
            zone.pools.iter_mut().for_each(|pool| pool.surface = tidy(foot + (pool.surface - foot) * factor.y));
            zone.top = tidy(foot + (zone.top - foot) * factor.y);
            zone.ceiling = zone.ceiling.map(|ceiling| tidy(foot + (ceiling - foot) * factor.y));
        }
        Item::Part(zone, part, i) => {
            let Some(zone) = map.zones.get_mut(zone) else { return };
            let foot = zone.floor.lowest().unwrap_or(0.0);
            if let Some(footprint) = part.footprint_mut(zone, i)
                && let Some(about) = middle(std::iter::once(&*footprint))
            {
                let factor = if part == Part::Infill { factor.with_y(1.0) } else { factor };
                stretch(footprint, about, foot, factor);
            }
        }
        Item::Ground(i) => {
            if let Some(ground) = map.ground.get_mut(i)
                && let Some(about) = middle(std::iter::once(&ground.footprint))
            {
                let foot = ground.footprint.lowest().unwrap_or(0.0);
                stretch(&mut ground.footprint, about, foot, factor.with_y(1.0));
            }
        }
        Item::Opening(i) => {
            if let Some(opening) = map.openings.get_mut(i) {
                // Across the Wall is whichever of x and z the gizmo was pulled along.
                let across = if factor.x != 1.0 { factor.x } else { factor.z };
                opening.width = grown(opening.width, across);
                if factor.y != 1.0 {
                    opening.height = Some(grown(opening.height.unwrap_or(crate::maps::map::DOOR_HEIGHT), factor.y));
                }
            }
        }
        _ => {}
    }
}

/// Takes the Walls' numbers down past the one removed.
fn unhang(map: &mut MapFile, gone: usize) {
    let gone = gone as u32;
    let renumber = |on: &mut OnWall| {
        if on.wall > gone {
            on.wall -= 1;
        }
    };
    map.windows.retain(|window| window.on.wall != gone);
    map.doors.retain(|door| door.on.wall != gone);
    map.openings.retain(|opening| opening.on.wall != gone);
    map.windows.iter_mut().for_each(|window| renumber(&mut window.on));
    map.doors.iter_mut().for_each(|door| renumber(&mut door.on));
    map.openings.iter_mut().for_each(|opening| renumber(&mut opening.on));
    for list in [&mut map.machines.wall_weapons, &mut map.machines.equipment_walls] {
        list.retain(|machine| machine.mount.as_ref().is_none_or(|mount| mount.on.wall != gone));
        list.iter_mut().filter_map(|machine| machine.mount.as_mut()).for_each(|mount| renumber(&mut mount.on));
    }
}

/// Takes the Zones' numbers down past the one removed: what was in it goes, or forgets it.
fn dezone(map: &mut MapFile, gone: usize) {
    let Ok(gone) = u8::try_from(gone) else { return };
    let lower = |zone: u8| if zone > gone { zone - 1 } else { zone };
    map.spawn_points.retain(|spawn| spawn.zone != gone);
    map.spawn_points.iter_mut().for_each(|spawn| spawn.zone = lower(spawn.zone));
    for lamp in &mut map.lamps {
        lamp.zone = lamp.zone.filter(|&zone| zone != gone).map(lower);
    }
    for door in &mut map.doors {
        door.joins = door.joins.filter(|&(a, b)| a != gone && b != gone).map(|(a, b)| (lower(a), lower(b)));
    }
    let names = |value: &str| value.parse::<u8>().ok();
    // A Section keeps its other Zones; a Generator left with none stays, and the checks say so.
    for i in 0..map.machines.generators.len() {
        let zones: Vec<u8> = super::mechanics::section_zones(&map.machines.generators[i]).into_iter().filter(|&zone| zone != gone).map(lower).collect();
        super::mechanics::set_section_zones(map, i, &zones);
    }
    map.machines.traps.retain(|trap| !trap.settings.iter().any(|(key, value)| (key == "from" || key == "to") && names(value) == Some(gone)));
    for trap in &mut map.machines.traps {
        for (key, value) in &mut trap.settings {
            if (key == "from" || key == "to")
                && let Some(zone) = names(value)
            {
                *value = lower(zone).to_string();
            }
        }
    }
}

fn remove<T>(list: &mut Vec<T>, i: usize) -> bool {
    let there = i < list.len();
    if there {
        list.remove(i);
    }
    there
}

/// Takes `item` out of the Map. A Wall takes what is cut into or hung on it; a Zone takes its
/// Spawn Points and Traps, and what is left stops naming it.
pub fn delete(map: &mut MapFile, item: Item) {
    match item {
        Item::Zone(i) => {
            if remove(&mut map.zones, i) {
                dezone(map, i);
            }
        }
        Item::Part(zone, part, i) => {
            let Some(zone) = map.zones.get_mut(zone) else { return };
            match part {
                Part::Sunken => {
                    if remove(&mut zone.sunken, i)
                        && let Some(dressing) = &mut zone.dressing
                    {
                        dressing.rims.retain(|&n| n as usize != i);
                        dressing.rims.iter_mut().filter(|n| **n as usize > i).for_each(|n| *n -= 1);
                    }
                }
                Part::Raised => {
                    if remove(&mut zone.raised, i)
                        && let Some(dressing) = &mut zone.dressing
                    {
                        remove(&mut dressing.raised, i);
                    }
                }
                Part::Ramp => {
                    remove(&mut zone.ramps, i);
                }
                Part::Infill => {
                    remove(&mut zone.infills, i);
                }
                Part::Pool => {
                    remove(&mut zone.pools, i);
                }
                Part::Well => {
                    remove(&mut zone.wells, i);
                }
            }
        }
        Item::Ground(i) => {
            remove(&mut map.ground, i);
        }
        Item::Wall(i) => {
            if remove(&mut map.walls, i) {
                unhang(map, i);
            }
        }
        Item::Block(i) => {
            remove(&mut map.blocks, i);
        }
        Item::Window(i) => {
            remove(&mut map.windows, i);
        }
        Item::Door(i) => {
            remove(&mut map.doors, i);
        }
        Item::Opening(i) => {
            remove(&mut map.openings, i);
        }
        Item::SpawnPoint(i) => {
            remove(&mut map.spawn_points, i);
        }
        Item::Seat(i) => {
            remove(&mut map.seats, i);
        }
        Item::Prop(i) => {
            remove(&mut map.props, i);
        }
        Item::Lamp(i) => {
            remove(&mut map.lamps, i);
        }
        Item::Machine(list, i) => match item::machines_mut(map, list) {
            Some(machines) => {
                remove(machines, i);
                if list == MachineList::Generator {
                    super::mechanics::generators_removed(map);
                }
            }
            None => map.machines.power_switch = None,
        },
        Item::Mainframe => map.machines.mainframe = None,
        Item::Node(list, i) => {
            remove(list.nodes_mut(map), i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;

    #[test]
    fn four_quarter_turns_bring_a_prop_back_and_each_faces_the_next_way_round() {
        let doc = greybox();
        for size in [[2.6, 0.5, 0.5], [0.9, 0.7, 0.9]] {
            let mut map = doc.map().clone();
            map.props[0].size = Some(size);
            map.props[0].at.yaw = 0.0;
            let mut faced = vec![prop_facing(&map.props[0])];
            for _ in 0..4 {
                rotate(&mut map, Item::Prop(0), FRAC_PI_2);
                faced.push(prop_facing(&map.props[0]));
            }
            // South, east, north, west, south, as a yaw turns.
            assert_eq!(faced, [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X, Vec2::Y], "{size:?}");
            assert_eq!(map.props[0].size, Some(size));
            assert!(map.props[0].at.yaw.abs() < 1e-4);
        }
    }

    #[test]
    fn deleting_a_wall_takes_what_is_on_it_and_the_rest_still_name_their_walls() {
        let doc = greybox();
        let mut map = doc.map().clone();
        let wall = map.windows[3].on.wall as usize;
        let named = |map: &MapFile| -> Vec<[f32; 2]> { map.doors.iter().filter(|door| door.on.wall as usize != wall).map(|door| map.walls[door.on.wall as usize].from).collect() };
        let before = named(&map);
        delete(&mut map, Item::Wall(wall));
        assert!(map.windows.len() < doc.map().windows.len());
        assert_eq!(map.doors.iter().map(|door| map.walls[door.on.wall as usize].from).collect::<Vec<_>>(), before);
    }

    #[test]
    fn deleting_a_zone_renumbers_what_names_the_zones_after_it() {
        let doc = greybox();
        let mut map = doc.map().clone();
        let names = |map: &MapFile| -> Vec<String> { map.spawn_points.iter().map(|spawn| map.zones[usize::from(spawn.zone)].name.clone()).collect() };
        let gone = map.zones[1].name.clone();
        let before: Vec<String> = names(&map).into_iter().filter(|name| *name != gone).collect();
        delete(&mut map, Item::Zone(1));
        assert_eq!(names(&map), before);
        assert!(map.lamps.iter().filter_map(|lamp| lamp.zone).all(|zone| usize::from(zone) < map.zones.len()));
        assert!(map.machines.traps.len() < doc.map().machines.traps.len(), "the Trap into it goes");
    }

    #[test]
    fn what_is_on_a_wall_slides_along_it() {
        let doc = greybox();
        let mut map = doc.map().clone();
        // A window with room on its Wall to go a metre further along.
        let (i, run) = (0..map.windows.len())
            .map(|i| (i, Run::new(&map.walls[map.windows[i].on.wall as usize]).unwrap()))
            .find(|(i, run)| run.length - map.windows[*i].on.at > 3.0)
            .unwrap();
        let before = map.windows[i].on.clone();
        translate_snapped(&mut map, Item::Window(i), Vec3::new(run.along.x, 0.0, run.along.y), 0.25);
        assert_eq!(map.windows[i].on.wall, before.wall);
        assert!((map.windows[i].on.at - before.at - 1.0).abs() < 0.26, "{} {}", before.at, map.windows[i].on.at);
        // Dragged far past the end it stops where it still fits.
        translate_snapped(&mut map, Item::Window(i), Vec3::new(run.along.x, 0.0, run.along.y) * 500.0, 0.25);
        let on = &map.windows[i].on;
        assert!(on.at <= Run::new(&map.walls[on.wall as usize]).unwrap().length);
    }
}

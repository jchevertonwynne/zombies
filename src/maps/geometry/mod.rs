//! A Map's geometry as a Map File has it (ADR 0011): Footprints of triangles for the floors and
//! the Zones, hand-drawn Walls, and the windows, Doors, Openings and wall mounts placed on them.
//!
//! `Geometry::new` works out everything the file doesn't say (where each Wall is cut, which Zone
//! is on each side, which way a window faces and where its Zombies come from) without touching
//! the world, so every machine in Co-op, reading the same file, numbers and places it alike.
//! `spawn` then builds it: colliders and meshes. A Map File is untrusted, so nothing here panics
//! on one: what can't be built is left out and listed in `Geometry::problems`.
//!
//! No Run plays a Map File yet; the Shipped Maps are still their `Layout`s until they are ported.

use bevy::prelude::*;

use crate::maps::map::{BarrierId, WINDOW_SPAWN_OUT};
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{DoorKind, Footprint, Machine, MapFile, OnWall};

pub mod footprint;
pub mod paths;
pub mod spawn;
pub mod wall;
pub mod zones;

#[cfg(test)]
pub(crate) mod convert;
#[cfg(test)]
mod tests;

pub use wall::{Cut, Piece, Run};
pub use zones::ZoneIndex;

/// How far out of a Wall's face the Zone on that side is sampled.
const SIDE_OUT: f32 = 0.1;
/// How high above a Wall's base the Zones either side of it are sampled.
const SIDE_UP: f32 = 1.0;
/// How high above a Wall's base a wall mount's centre sits unless it says: a chalk outline's.
pub const MOUNT_HEIGHT: f32 = 1.5;
/// How far across the default Riser outside a window is.
const RISER_SIZE: f32 = 1.0;

/// Something in a Map File that couldn't be built, or shouldn't be played, by its place in its
/// list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// More Zones, windows or Barriers than the game can number.
    TooMany,
    /// A Wall with no length or height, or a number no Map can have.
    BadWall(usize),
    /// A window, Door or Opening on no Wall, off the end of its Wall, or over another.
    WindowDoesNotFit(usize),
    DoorDoesNotFit(usize),
    OpeningDoesNotFit(usize),
    /// A window with no Zone to let into, or with Zones on both faces and no `out_back`.
    WindowSides(usize),
    /// A Door or an Opening without a Zone on both sides, or a Door naming a Zone the Map hasn't.
    DoorSides(usize),
    OpeningSides(usize),
    /// A Wall Weapon or Equipment wall on no Wall, or on a face with no Zone.
    BadWallWeapon(usize),
    BadEquipmentWall(usize),
    /// A floor of this Zone is too steep to walk.
    SteepFloor(ZoneId),
    /// A floor outside every Zone is too steep to walk.
    SteepGround(usize),
}

/// A Wall, cut.
#[derive(Debug, Clone)]
pub struct BuiltWall {
    /// Its place in `MapFile::walls`.
    pub index: usize,
    pub run: Run,
    pub pieces: Vec<Piece>,
}

/// A window on a Wall: a Barrier and the Spawn Point outside it.
#[derive(Debug, Clone)]
pub struct BuiltWindow {
    /// Its number: its place in `MapFile::windows`.
    pub barrier: BarrierId,
    pub run: Run,
    pub cut: Cut,
    /// The Zone it lets into.
    pub zone: ZoneId,
    /// Its middle on the Wall's line, at the Wall's base.
    pub centre: Vec3,
    /// The way out, (x, z).
    pub out: Vec2,
    /// The Riser outside it: the file's, or the default.
    pub riser: Footprint,
    /// Where its Zombies come from: the middle of the Riser.
    pub spawn: Vec3,
}

#[derive(Debug, Clone)]
pub struct BuiltDoor {
    /// Its place in `MapFile::doors`.
    pub index: usize,
    pub run: Run,
    pub cut: Cut,
    pub kind: DoorKind,
    pub cost: u32,
    /// The Zones either side, the front face's first, or the two the file names. `None` unless
    /// there are two.
    pub joins: Option<(ZoneId, ZoneId)>,
}

#[derive(Debug, Clone)]
pub struct BuiltOpening {
    pub run: Run,
    pub cut: Cut,
}

/// Where something hung on a Wall is: its centre on the face, the way the face looks, and the
/// Zone it looks into.
#[derive(Debug, Clone, PartialEq)]
pub struct Mounted {
    /// Its place in its list in `Machines`.
    pub index: usize,
    pub kind: String,
    pub cost: u32,
    pub zone: ZoneId,
    pub centre: Vec3,
    pub facing: Vec2,
}

#[derive(Debug, Clone, Default)]
pub struct Geometry {
    pub zones: ZoneIndex,
    pub walls: Vec<BuiltWall>,
    pub windows: Vec<BuiltWindow>,
    /// In file order.
    pub doors: Vec<BuiltDoor>,
    pub openings: Vec<BuiltOpening>,
    pub wall_weapons: Vec<Mounted>,
    pub equipment_walls: Vec<Mounted>,
    /// The joins that never close: the Zones either side of each Opening.
    pub fixed_joins: Vec<(ZoneId, ZoneId)>,
    pub problems: Vec<Problem>,
}

/// The Zones on the two faces of `run`, `at` metres along it: the front's, then the back's.
fn sides(zones: &ZoneIndex, run: &Run, at: f32) -> [Option<ZoneId>; 2] {
    [1.0, -1.0].map(|side| {
        let ground = run.point(at, side * (run.thickness / 2.0 + SIDE_OUT));
        zones.zone_at(Vec3::new(ground.x, run.base_at(at) + SIDE_UP, ground.y))
    })
}

/// The Wall that `on` names, if it can be built.
fn run_of(runs: &[Option<Run>], on: &OnWall) -> Option<Run> {
    runs.get(on.wall as usize).copied().flatten()
}

/// Makes the cut `cut` works out for `on`'s Wall, if it fits and nothing is there already.
fn take(runs: &[Option<Run>], cuts: &mut [Vec<Cut>], on: &OnWall, cut: impl FnOnce(&Run) -> Option<Cut>) -> Option<(Run, Cut)> {
    let run = run_of(runs, on)?;
    let cut = cut(&run)?;
    let taken = cuts.get_mut(on.wall as usize)?;
    if taken.iter().any(|other| cut.overlaps(other)) {
        return None;
    }
    taken.push(cut);
    Some((run, cut))
}

fn mounted(zones: &ZoneIndex, runs: &[Option<Run>], index: usize, machine: &Machine) -> Option<Mounted> {
    let mount = machine.mount.as_ref()?;
    let run = run_of(runs, &mount.on)?;
    let at = mount.on.at;
    let height = mount.height.unwrap_or(MOUNT_HEIGHT);
    if !(footprint::sensible(height) && (0.0..=run.length).contains(&at)) {
        return None;
    }
    let facing = if mount.back { -run.normal() } else { run.normal() };
    let ground = run.from + run.along * at + facing * (run.thickness / 2.0);
    let centre = Vec3::new(ground.x, run.base_at(at) + height, ground.y);
    // The Zone it hangs in, which on a Wall that climbs past a storey isn't that at the Wall's foot.
    let before = ground + facing * SIDE_OUT;
    let zone = zones.zone_at(Vec3::new(before.x, centre.y, before.y))?;
    Some(Mounted { index, kind: machine.kind.clone(), cost: machine.cost, zone, centre, facing })
}

/// The mounts among `machines`, with a `problem` for each that can't hang.
fn hung(zones: &ZoneIndex, runs: &[Option<Run>], machines: &[Machine], problem: fn(usize) -> Problem, problems: &mut Vec<Problem>) -> Vec<Mounted> {
    let mut out = Vec::new();
    for (i, machine) in machines.iter().enumerate().filter(|(_, machine)| machine.mount.is_some()) {
        match mounted(zones, runs, i, machine) {
            Some(mount) => out.push(mount),
            None => problems.push(problem(i)),
        }
    }
    out
}

impl Geometry {
    pub fn new(map: &MapFile) -> Self {
        let zones = ZoneIndex::new(&map.zones);
        let mut problems = Vec::new();
        if map.zones.len() > usize::from(u8::MAX) || map.windows.len() > BarrierId::COUNT {
            problems.push(Problem::TooMany);
        }
        for (i, zone) in map.zones.iter().enumerate().take(usize::from(u8::MAX) + 1) {
            let floors = std::iter::once(&zone.floor).chain(&zone.sunken).chain(&zone.raised).chain(zone.ramps.iter().map(|ramp| &ramp.footprint));
            if floors.flat_map(Footprint::solid_triangles).any(|triangle| !triangle.walkable()) {
                problems.push(Problem::SteepFloor(ZoneId(i as u8)));
            }
        }
        for (i, ground) in map.ground.iter().enumerate() {
            if ground.footprint.solid_triangles().any(|triangle| !triangle.walkable()) {
                problems.push(Problem::SteepGround(i));
            }
        }

        let runs: Vec<Option<Run>> = map.walls.iter().map(Run::new).collect();
        problems.extend(runs.iter().enumerate().filter(|(_, run)| run.is_none()).map(|(i, _)| Problem::BadWall(i)));
        let mut cuts: Vec<Vec<Cut>> = vec![Vec::new(); runs.len()];

        let mut windows = Vec::new();
        for (i, window) in map.windows.iter().enumerate().take(BarrierId::COUNT) {
            let Some((run, cut)) = take(&runs, &mut cuts, &window.on, |run| Cut::window(run, window.on.at)) else {
                problems.push(Problem::WindowDoesNotFit(i));
                continue;
            };
            // It faces out of the face with no Zone, or the one it names, and lets into the other.
            let faces = sides(&zones, &run, cut.middle());
            let out_back = window.out_back.or(match faces {
                [Some(_), None] => Some(true),
                [None, Some(_)] => Some(false),
                _ => None,
            });
            let Some((back, zone)) = out_back.and_then(|back| Some((back, faces[usize::from(!back)]?))) else {
                problems.push(Problem::WindowSides(i));
                continue;
            };
            let out = if back { -run.normal() } else { run.normal() };
            let ground = run.point(cut.middle(), 0.0);
            let centre = Vec3::new(ground.x, run.base_at(cut.middle()), ground.y);
            let default_spawn = centre + Vec3::new(out.x, 0.0, out.y) * WINDOW_SPAWN_OUT;
            let own = window.riser.as_ref().and_then(|riser| Some((riser.clone(), riser.centre()?)));
            let (riser, spawn) = own.unwrap_or_else(|| {
                let (at, half) = (footprint::flat(default_spawn), Vec2::splat(RISER_SIZE / 2.0));
                (Footprint::rect(at - half, at + half, default_spawn.y), default_spawn)
            });
            windows.push(BuiltWindow { barrier: BarrierId(i as u8), run, cut, zone, centre, out, riser, spawn });
        }

        let mut doors = Vec::new();
        for (i, door) in map.doors.iter().enumerate() {
            let Some((run, cut)) = take(&runs, &mut cuts, &door.on, |run| Cut::door(run, door.on.at)) else {
                problems.push(Problem::DoorDoesNotFit(i));
                continue;
            };
            let joins = match (door.joins, sides(&zones, &run, cut.middle())) {
                (Some((a, b)), _) => (usize::from(a.max(b)) < map.zones.len()).then_some((ZoneId(a), ZoneId(b))),
                (None, [front, back]) => front.zip(back),
            };
            if joins.is_none() {
                problems.push(Problem::DoorSides(i));
            }
            doors.push(BuiltDoor { index: i, run, cut, kind: door.kind, cost: door.cost, joins });
        }

        let mut openings = Vec::new();
        let mut fixed_joins: Vec<(ZoneId, ZoneId)> = Vec::new();
        for (i, opening) in map.openings.iter().enumerate() {
            let Some((run, cut)) = take(&runs, &mut cuts, &opening.on, |run| Cut::opening(run, opening.on.at, opening.width, opening.height)) else {
                problems.push(Problem::OpeningDoesNotFit(i));
                continue;
            };
            match sides(&zones, &run, cut.middle()) {
                [Some(front), Some(back)] => {
                    // A Piece's Bookcases fill their opening at every Rest but the Aisle's, which its gate guards.
                    let middle = run.point(cut.middle(), 0.0);
                    let filled = map.mechanics.pieces.iter().flat_map(|piece| piece.sweeps()).any(|(at, size)| (middle.x - at[0]).abs() < size[0] / 2.0 && (middle.y - at[2]).abs() < size[2] / 2.0);
                    if front != back && !filled && !fixed_joins.contains(&(front, back)) && !fixed_joins.contains(&(back, front)) {
                        fixed_joins.push((front, back));
                    }
                }
                _ => problems.push(Problem::OpeningSides(i)),
            }
            openings.push(BuiltOpening { run, cut });
        }

        let wall_weapons = hung(&zones, &runs, &map.machines.wall_weapons, Problem::BadWallWeapon, &mut problems);
        let equipment_walls = hung(&zones, &runs, &map.machines.equipment_walls, Problem::BadEquipmentWall, &mut problems);

        let walls = runs
            .iter()
            .zip(&cuts)
            .enumerate()
            .filter_map(|(index, (run, cuts))| run.map(|run| BuiltWall { index, run, pieces: wall::pieces(&run, cuts) }))
            .collect();
        Self { zones, walls, windows, doors, openings, wall_weapons, equipment_walls, fixed_joins, problems }
    }

    /// The Zone `point` is in, or `None` outside every Zone.
    pub fn zone_at(&self, point: Vec3) -> Option<ZoneId> {
        self.zones.zone_at(point)
    }
}

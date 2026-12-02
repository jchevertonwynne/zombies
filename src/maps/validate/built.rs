//! What building the Map says: what couldn't be built or walked, and the Spawn Points and windows
//! held to the floors they stand on.

use std::collections::BTreeSet;

use bevy::prelude::*;

use crate::maps::geometry::footprint::flat;
use crate::maps::geometry::paths::{PathGraph, PathProblem, Scene};
use crate::maps::geometry::{Geometry, Problem};
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::MapFile;

use super::{Check, MachineList, Place, Report};

/// How far under a window's Spawn Point and over it its floor can be.
const RISER_BELOW: f32 = 0.2;
const RISER_ABOVE: f32 = 0.5;
/// How far either side of a window's Wall the way through it is looked along, and how high over
/// its Sill.
const WINDOW_LOOK: f32 = 1.0;
const WINDOW_EYE: f32 = 0.5;
/// How far out of a Wall's face what an Opening comes to is looked for.
const BESIDE: f32 = 0.3;

/// Where along the Wall a window, Door or Opening was meant to be.
fn on_wall(geometry: &Geometry, wall: u32, at: f32) -> Option<Vec3> {
    let run = geometry.walls.iter().find(|built| built.index == wall as usize)?.run;
    let ground = run.point(at, 0.0);
    Some(Vec3::new(ground.x, run.base_at(at), ground.y)).filter(|at| at.is_finite())
}

/// What `Geometry` couldn't build.
fn geometry_problems(map: &MapFile, geometry: &Geometry, report: &mut Report) {
    let mounted = |list: &[crate::storage::map_file::model::Machine], i: usize| list.get(i).and_then(|machine| machine.mount.as_ref()).and_then(|mount| on_wall(geometry, mount.on.wall, mount.on.at));
    for &problem in &geometry.problems {
        let window = |i: usize| map.windows.get(i).and_then(|w| on_wall(geometry, w.on.wall, w.on.at));
        let door = |i: usize| map.doors.get(i).and_then(|d| on_wall(geometry, d.on.wall, d.on.at));
        let opening = |i: usize| map.openings.get(i).and_then(|o| on_wall(geometry, o.on.wall, o.on.at));
        let (check, place, at) = match problem {
            // Counted from the file.
            Problem::TooMany => continue,
            Problem::BadWall(i) => (Check::BadWall, Place::Wall(i), None),
            Problem::WindowDoesNotFit(i) => (Check::DoesNotFit, Place::Window(i), window(i)),
            Problem::DoorDoesNotFit(i) => (Check::DoesNotFit, Place::Door(i), door(i)),
            Problem::OpeningDoesNotFit(i) => (Check::DoesNotFit, Place::Opening(i), opening(i)),
            Problem::WindowSides(i) => (Check::NoZonesBeside, Place::Window(i), window(i)),
            Problem::DoorSides(i) => (Check::NoZonesBeside, Place::Door(i), door(i)),
            // Judged with the floors (see `openings`).
            Problem::OpeningSides(_) => continue,
            Problem::BadWallWeapon(i) => (Check::BadMount, Place::Machine(MachineList::WallWeapon, i), mounted(&map.machines.wall_weapons, i)),
            Problem::BadEquipmentWall(i) => (Check::BadMount, Place::Machine(MachineList::EquipmentWall, i), mounted(&map.machines.equipment_walls, i)),
            Problem::SteepFloor(zone) => {
                let i = usize::from(zone.0);
                (Check::SteepFloor, Place::Zone(i), map.zones.get(i).and_then(|zone| zone.floor.centre()))
            }
            Problem::SteepGround(i) => (Check::SteepFloor, Place::Ground(i), map.ground.get(i).and_then(|ground| ground.footprint.centre())),
        };
        report.add(check, place, at);
    }
}

/// An Opening the geometry found no Zone beyond may still be a way somewhere: a drop into the
/// Zone below, which is fine, or a floor outside every Zone, such as a stair's bay, which is worth
/// saying. With no Zone beside it at all, or nothing to come to beyond it, it is refused.
fn openings(map: &MapFile, geometry: &Geometry, scene: &Scene, report: &mut Report) {
    for &problem in &geometry.problems {
        let Problem::OpeningSides(i) = problem else { continue };
        let Some(opening) = map.openings.get(i) else { continue };
        let at = on_wall(geometry, opening.on.wall, opening.on.at);
        let Some(run) = geometry.walls.iter().find(|built| built.index == opening.on.wall as usize).map(|built| built.run) else { continue };
        let foot = run.base_at(opening.on.at);
        // What each face comes to: a Zone, a floor outside every Zone, or nothing.
        let faces = [1.0, -1.0].map(|side| {
            let p = run.point(opening.on.at, side * (run.thickness / 2.0 + BESIDE));
            if let Some(zone) = geometry.zone_at(Vec3::new(p.x, foot + 1.0, p.y)) {
                return Some(Some(zone));
            }
            let floor = scene.floor_near(p, foot).or_else(|| scene.floor_under(p, foot))?;
            Some(geometry.zone_at(Vec3::new(p.x, floor + 0.1, p.y)))
        });
        match faces {
            [Some(a), Some(b)] if a.is_some() || b.is_some() => {
                if a.is_none() || b.is_none() {
                    report.add(Check::OpeningOutOfZones, Place::Opening(i), at);
                }
            }
            _ => report.add(Check::NoZonesBeside, Place::Opening(i), at),
        }
    }
}

/// Each Seat is in the first Zone.
fn seats(map: &MapFile, geometry: &Geometry, report: &mut Report) {
    for (i, seat) in map.seats.iter().enumerate() {
        let at = Vec3::from(seat.at);
        if geometry.zone_at(at + Vec3::Y * 0.1) != Some(ZoneId(0)) {
            report.add(Check::SeatOutsideStart, Place::Seat(i), Some(at).filter(|at| at.is_finite()));
        }
    }
}

/// Each Spawn Point stands in the Zone it names.
fn spawn_points(map: &MapFile, geometry: &Geometry, report: &mut Report) {
    for (i, spawn) in map.spawn_points.iter().enumerate() {
        let at = Vec3::from(spawn.at.at);
        let zone = ZoneId(spawn.zone);
        if usize::from(spawn.zone) >= map.zones.len() || geometry.zones.floor_of(zone, flat(at)).is_none() || geometry.zone_at(at + Vec3::Y * 0.1) != Some(zone) {
            report.add(Check::SpawnPointOutsideZone, Place::SpawnPoint(i), Some(at).filter(|at| at.is_finite()));
        }
    }
}

/// Each window has a Riser on a floor, outside every Zone but its own, and nothing across it.
/// Returns the windows found blocked.
fn windows(map: &MapFile, geometry: &Geometry, scene: &Scene, report: &mut Report) -> BTreeSet<usize> {
    let mut blocked = BTreeSet::new();
    for window in &geometry.windows {
        let i = usize::from(window.barrier.0);
        let spawn = window.spawn;
        // A file's Riser that is no Footprint was replaced by the default one: it says it has
        // one and hasn't.
        let empty = map.windows[i].riser.as_ref().is_some_and(|riser| riser.centre().is_none());
        let floor = scene.floors_about(flat(spawn), spawn.y, RISER_ABOVE).into_iter().any(|y| y >= spawn.y - RISER_BELOW);
        if empty || !floor {
            report.add(Check::WindowWithoutRiser, Place::Window(i), Some(spawn));
        }
        if geometry.zone_at(spawn + Vec3::Y * 0.1).is_some_and(|zone| zone != window.zone) {
            report.add(Check::RiserInAnotherZone, Place::Window(i), Some(spawn));
        }
        let eye = Vec3::new(window.centre.x, window.cut.bottom + WINDOW_EYE, window.centre.z);
        let out = Vec3::new(window.out.x, 0.0, window.out.y) * WINDOW_LOOK;
        if !scene.sight(eye - out, eye + out) {
            blocked.insert(i);
            report.add(Check::WindowBlocked, Place::Window(i), Some(window.centre));
        }
    }
    blocked
}

/// What the path-node generator couldn't do.
fn path_problems(map: &MapFile, geometry: &Geometry, graph: &PathGraph, blocked: &BTreeSet<usize>, report: &mut Report) {
    for &problem in &graph.problems {
        let (check, place, at) = match problem {
            PathProblem::TooBig => (Check::TooBigForPaths, Place::Map, None),
            PathProblem::BlockedDoor(i) => {
                let door = &geometry.doors[i];
                (Check::BlockedDoor, Place::Door(door.index), on_wall(geometry, map.doors[door.index].on.wall, door.cut.middle()))
            }
            PathProblem::BlockedWindow(i) => {
                if blocked.contains(&i) {
                    continue;
                }
                (Check::WindowBlocked, Place::Window(i), geometry.windows.iter().find(|w| usize::from(w.barrier.0) == i).map(|w| w.centre))
            }
            PathProblem::UnsizedProp(i) => (Check::UnsizedProp, Place::Prop(i), map.props.get(i).map(|prop| Vec3::from(prop.at.at))),
            PathProblem::BlockedEdit(i) => (Check::BlockedEdit, Place::NavEdit, map.nav.added_edges.get(i).map(|&(from, _)| Vec3::from(from))),
        };
        report.add(check, place, at);
    }
}

pub fn check(map: &MapFile, geometry: &Geometry, scene: &Scene, graph: &PathGraph, report: &mut Report) {
    geometry_problems(map, geometry, report);
    openings(map, geometry, scene, report);
    seats(map, geometry, report);
    spawn_points(map, geometry, report);
    let blocked = windows(map, geometry, scene, report);
    path_problems(map, geometry, graph, &blocked, report);
}

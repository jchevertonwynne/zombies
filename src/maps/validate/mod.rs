//! Map validation: the one set of checks a Map File is held to, in the editor and when it is
//! loaded to be played or shared (ADR 0011).
//!
//! [`validate`] returns every [`Finding`], each an error or a warning and each saying where it is.
//! Errors block playing and sharing, never saving (`load::store` asks nothing here). Warnings,
//! the performance budget among them, block nothing.
//!
//! It reads only the Map File and its assets, goes through both in file order and builds on the
//! same geometry and path-node generation every machine runs, so Host and clients agree on whether
//! a Map can be played.
//!
//! It is not cheap: it generates the path-node graph, a second or more on a Map the size of a
//! Shipped one. So listing Maps (`load::load_all`) doesn't run it; whatever is about to play or
//! share a Map calls [`LoadedMap::validate`].
//!

use std::path::Path;

use crate::maps::geometry::Geometry;
use crate::maps::geometry::paths::{self, PathGraph, PathProblem, Scene};
use crate::maps::pause::Pause;
use crate::storage::map_file::load::{LoadedMap, MapSource};
use crate::storage::map_file::model::{Machine, Machines, MapFile};
use crate::tuning::*;

pub(crate) mod assets;
mod budget;
mod built;
mod data;
mod reach;
mod report;

#[cfg(test)]
mod shipped_tests;
#[cfg(test)]
mod tests;

#[allow(unused_imports, reason = "the public face of the module; the editor reads it")]
pub use report::{Cap, Check, Finding, MachineList, Place, Report, Severity};

/// Validates `map`, which came from `source` and has its assets in `dir/assets`.
pub fn validate(map: &MapFile, source: MapSource, dir: &Path) -> Report {
    inspect(map, source, dir).0
}

/// `validate`, and the geometry and path-node graph it built to judge by, for whatever goes on to
/// play the Map. There is none past the last number a Zone can have.
pub fn inspect(map: &MapFile, source: MapSource, dir: &Path) -> (Report, Option<(Geometry, PathGraph)>) {
    crate::maps::pause::finish(inspect_paused(&Pause::never(), map, source, dir))
}

/// `inspect`, giving up the rest of a frame at each `pause` point (#743).
pub async fn inspect_paused(pause: &Pause, map: &MapFile, source: MapSource, dir: &Path) -> (Report, Option<(Geometry, PathGraph)>) {
    let mut report = Report::default();
    data::check(map, source, &mut report);
    let models = assets::check(map, dir, &mut report);
    pause.point().await;
    // Past the last number a Zone can have, nothing built from the file would mean anything.
    if map.zones.len() > MAP_MOST_ZONES {
        return (report, None);
    }
    let geometry = Geometry::new(map);
    let (scene, unsized_props) = Scene::new(map, &geometry);
    let problems = unsized_props.into_iter().map(PathProblem::UnsizedProp).collect();
    pause.point().await;
    let graph = paths::generate_over_paused(pause, &scene, map, &geometry, problems).await;
    built::check(map, &geometry, &scene, &graph, &mut report);
    pause.point().await;
    if !graph.problems.contains(&PathProblem::TooBig) {
        reach::check(map, &geometry, &scene, &graph, &mut report);
    }
    pause.point().await;
    budget::check(map, &geometry, &scene, &graph, &models, &mut report);
    (report, Some((geometry, graph)))
}

/// Every placed machine, with its list and its place in it.
fn machines(machines: &Machines) -> impl Iterator<Item = (MachineList, usize, &Machine)> {
    use MachineList::*;
    let lists: [(MachineList, &[Machine]); 11] = [
        (PerkMachine, &machines.perk_machines),
        (PackAPunch, &machines.pack_a_punch),
        (PowerSwitch, machines.power_switch.as_slice()),
        (BoxLocation, &machines.box_locations),
        (WallWeapon, &machines.wall_weapons),
        (EquipmentWall, &machines.equipment_walls),
        (Trap, &machines.traps),
        (Teleporter, &machines.teleporters),
        (Zipline, &machines.ziplines),
        (JumpPad, &machines.jump_pads),
        (Generator, &machines.generators),
    ];
    lists.into_iter().flat_map(|(list, machines)| machines.iter().enumerate().map(move |(i, machine)| (list, i, machine)))
}

impl LoadedMap {
    /// What is wrong with this Map: ask before playing or sharing it.
    pub fn validate(&self) -> Report {
        validate(&self.map, self.source, &self.dir)
    }
}

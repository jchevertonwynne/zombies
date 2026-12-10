//! Validation as the Map is edited: the shared checks (`maps::validate`), run off the main thread
//! since they take a second or so on a big Map, and what the game can't yet play from a Map File
//! that an edit can bring about.

use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

use crate::maps::geometry::Geometry;
use crate::maps::validate::{self, MachineList, Report};
use crate::storage::map_file::load::MapSource;
use crate::storage::map_file::model::MapFile;

use super::item::Item;

/// Something an edit can leave a Map with that stops the game playing it, which validation
/// doesn't ask about: what is outside every Zone, and Props the game can't stand.
pub fn unplayable(map: &MapFile, geometry: &Geometry) -> Vec<(Item, String)> {
    let mut out = Vec::new();
    let nowhere = |at: [f32; 3]| geometry.zone_at(Vec3::from(at) + Vec3::Y * 0.1).is_none();
    for (i, prop) in map.props.iter().enumerate() {
        if nowhere(prop.at.at) {
            out.push((Item::Prop(i), format!("the {} is in no Zone", prop.model)));
        }
        if prop.collider.as_deref() != Some("box") || prop.size.is_none() {
            out.push((Item::Prop(i), format!("the {} needs a box collider and its size", prop.model)));
        }
        let quarters = prop.at.yaw / FRAC_PI_2;
        if (quarters - quarters.round()).abs() > 1e-3 {
            out.push((Item::Prop(i), format!("the {} is turned by other than quarter turns", prop.model)));
        }
    }
    for (i, lamp) in map.lamps.iter().enumerate() {
        if lamp.zone.is_none_or(|zone| usize::from(zone) >= map.zones.len()) && nowhere(lamp.at) {
            out.push((Item::Lamp(i), "the lamp is in no Zone".into()));
        }
    }
    for (i, machine) in map.machines.box_locations.iter().enumerate() {
        if nowhere(machine.at.at) {
            out.push((Item::Machine(MachineList::BoxLocation, i), "the Box Location is in no Zone".into()));
        }
    }
    if map.machines.pack_a_punch.len() != 1 {
        out.push((Item::Machine(MachineList::PackAPunch, 0), "a Map needs exactly one Pack-a-Punch".into()));
    }
    if map.machines.box_locations.is_empty() {
        out.push((Item::Machine(MachineList::BoxLocation, 0), "a Map needs a Box Location".into()));
    }
    out
}

/// What was found of one version of the Map.
pub struct Checked {
    pub revision: u64,
    pub report: Report,
    pub unplayable: Vec<(Item, String)>,
    /// The path-node graph the generator made of this version, to draw and to edit.
    pub paths: super::paths::Shown,
}

/// The checking under way, and what the last one found.
#[derive(Default)]
pub struct Checker {
    running: Option<Task<Checked>>,
    pub found: Option<Checked>,
}

impl Checker {
    /// Takes in a check that has finished, and starts one of `revision` of the Map `make` gives if
    /// that hasn't been looked at and none is under way.
    pub fn poll(&mut self, revision: u64, make: impl FnOnce() -> (MapFile, PathBuf)) {
        if let Some(task) = &mut self.running
            && task.is_finished()
        {
            self.found = block_on(poll_once(task));
            self.running = None;
        }
        if self.running.is_some() || self.found.as_ref().is_some_and(|found| found.revision == revision) {
            return;
        }
        let (map, dir) = make();
        self.running = Some(AsyncComputeTaskPool::get().spawn(async move { check(revision, &map, &dir) }));
    }

    /// Whether what is shown is of an older version than `revision`.
    pub fn stale(&self, revision: u64) -> bool {
        self.found.as_ref().is_none_or(|found| found.revision != revision)
    }
}

/// Checks `map` as the Player's own, which is how it would be saved and played.
pub fn check(revision: u64, map: &MapFile, dir: &std::path::Path) -> Checked {
    let (report, built) = validate::inspect(map, MapSource::Player, dir);
    let paths = built.map_or_else(super::paths::Shown::default, |(_, graph)| super::paths::Shown {
        nodes: graph.nodes.iter().map(|node| node.at).collect(),
        edges: graph.edges.iter().map(|edge| (edge.from, edge.to)).collect(),
    });
    let unplayable = unplayable(map, &Geometry::new(map));
    Checked { revision, report, unplayable, paths }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;
    use crate::editor::ops;

    #[test]
    fn the_greybox_as_forked_is_clean_and_a_prop_pushed_out_of_its_zone_is_said() {
        let doc = greybox();
        let found = check(1, &doc.as_mine("Bo"), doc.dir());
        assert!(found.report.playable(), "{:?}", found.report.errors().collect::<Vec<_>>());
        assert!(found.unplayable.is_empty(), "{:?}", found.unplayable);

        let mut map = doc.as_mine("Bo");
        ops::translate(&mut map, Item::Prop(0), Vec3::X * 500.0);
        assert_eq!(check(2, &map, doc.dir()).unplayable.first().map(|(item, _)| *item), Some(Item::Prop(0)));
    }
}

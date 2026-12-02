//! What can be told from a Map File as it is written, before anything is built from it.

use std::collections::BTreeMap;

use bevy::prelude::*;

use crate::maps::map::BarrierId;
use crate::storage::map_file::load::MapSource;
use crate::storage::map_file::model::{Footprint, MapFile, Xyz, Zone};
use crate::storage::records::SHIPPED_CREATOR;
use crate::tuning::*;

use super::{Check, MachineList, Place, Report, machines};

/// Whether a coordinate is within the world bounds.
fn within(value: f32) -> bool {
    value.is_finite() && value.abs() <= MAP_BOUND
}

/// Says the thing at `place` is out of bounds if any of `spots` or `heights` is, once.
fn bound(report: &mut Report, place: Place, spots: impl IntoIterator<Item = Xyz>, heights: impl IntoIterator<Item = f32>) {
    let spot = spots.into_iter().find(|spot| !spot.iter().all(|&value| within(value)));
    if spot.is_some() || !heights.into_iter().all(within) {
        let at = spot.map(Vec3::from).filter(|at| at.is_finite());
        report.add(Check::OutOfBounds, place, at);
    }
}

/// A Footprint's corners as spots in the world.
fn corners(footprint: &Footprint) -> impl Iterator<Item = Xyz> + '_ {
    footprint.vertices.iter().map(|&[x, z, y]| [x, y, z])
}

/// Everything the file places, held to the world bounds.
fn bounds(map: &MapFile, report: &mut Report) {
    for (i, zone) in map.zones.iter().enumerate() {
        bound(report, Place::Zone(i), zone.footprints().flat_map(corners), std::iter::once(zone.top).chain(zone.ceiling).chain(zone.pools.iter().map(|pool| pool.surface)));
    }
    for (i, ground) in map.ground.iter().enumerate() {
        bound(report, Place::Ground(i), corners(&ground.footprint), []);
    }
    for (i, wall) in map.walls.iter().enumerate() {
        let ends = [(wall.from, wall.base[0]), (wall.to, wall.base[1])];
        bound(report, Place::Wall(i), ends.map(|([x, z], y)| [x, y, z]), ends.map(|(_, y)| y + wall.height));
    }
    let solids = map.blocks.iter().map(|block| (block.at, block.size));
    for (at, size) in solids.chain(map.player_walls.iter().map(|wall| (wall.at, wall.size))) {
        let (at, size) = (Vec3::from(at), Vec3::from(size));
        bound(report, Place::Map, [(at - size / 2.0).to_array(), (at + size / 2.0).to_array()], []);
    }
    if let Some((min, max)) = map.plan {
        bound(report, Place::Map, [[min[0], 0.0, min[1]], [max[0], 0.0, max[1]]], []);
    }
    if let Some(mainframe) = &map.machines.mainframe {
        bound(report, Place::Map, [mainframe.at.at, mainframe.arrival, mainframe.hounds, mainframe.holding], []);
    }
    for (i, window) in map.windows.iter().enumerate() {
        bound(report, Place::Window(i), window.riser.iter().flat_map(corners), []);
    }
    for (i, spawn) in map.spawn_points.iter().enumerate() {
        bound(report, Place::SpawnPoint(i), [spawn.at.at], []);
    }
    for (i, seat) in map.seats.iter().enumerate() {
        bound(report, Place::Seat(i), [seat.at], []);
    }
    for (i, prop) in map.props.iter().enumerate() {
        bound(report, Place::Prop(i), [prop.at.at], []);
    }
    for (i, lamp) in map.lamps.iter().enumerate() {
        bound(report, Place::Lamp(i), [lamp.at], []);
    }
    for (list, i, machine) in machines(&map.machines) {
        // One hung on a Wall is where its Wall is.
        if machine.mount.is_none() {
            bound(report, Place::Machine(list, i), [machine.at.at], []);
        }
    }
    let nav = &map.nav;
    let nodes = nav.pinned_nodes.iter().chain(&nav.added_nodes).chain(&nav.removed_nodes).copied();
    let edges = nav.added_edges.iter().chain(&nav.removed_edges).flat_map(|&(a, b)| [a, b]);
    for spot in nodes.chain(edges) {
        bound(report, Place::NavEdit, [spot], []);
    }
    let mechanics = &map.mechanics;
    let each = [&mechanics.darkness, &mechanics.tide, &mechanics.shifting, &mechanics.sections, &mechanics.sapper, &mechanics.quarantine, &mechanics.surge];
    for part in each.into_iter().flatten().flat_map(|mechanic| &mechanic.parts) {
        bound(report, Place::Mechanic, [part.at], []);
    }
}

/// The pairs of Teleporter Pads: the Pads of each name that has exactly two, in the order of
/// their first. Pads say their pair's name in their `pair` setting; ones that say none share one.
pub fn teleporter_pairs(map: &MapFile) -> (Vec<[usize; 2]>, Vec<usize>) {
    let mut named: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, pad) in map.machines.teleporters.iter().enumerate() {
        let name = pad.settings.iter().find(|(key, _)| key == "pair").map_or("", |(_, name)| name.as_str());
        named.entry(name).or_default().push(i);
    }
    let (mut pairs, mut odd) = (Vec::new(), Vec::new());
    for pads in named.into_values() {
        match pads[..] {
            [a, b] => pairs.push([a, b]),
            _ => odd.extend(pads),
        }
    }
    pairs.sort_unstable();
    odd.sort_unstable();
    (pairs, odd)
}

/// The Map's middle along x: that of everything it has a floor or a Wall over.
fn middle(map: &MapFile) -> Option<f32> {
    let floors = map.zones.iter().flat_map(Zone::footprints).chain(map.ground.iter().map(|ground| &ground.footprint));
    let corners = floors.flat_map(Footprint::solid_triangles).flat_map(|triangle| triangle.0).map(|corner| corner.x);
    let walls = map.walls.iter().flat_map(|wall| [wall.from[0], wall.to[0]]).filter(|x| x.is_finite());
    let (lo, hi) = corners.chain(walls).fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
    (lo <= hi).then_some((lo + hi) / 2.0)
}

/// The checks that read only the file.
pub fn check(map: &MapFile, source: MapSource, report: &mut Report) {
    if source != MapSource::Shipped && map.creator == SHIPPED_CREATOR {
        report.add(Check::ClaimsShippedCreator, Place::Map, None);
    }
    bounds(map, report);
    if map.zones.len() > MAP_MOST_ZONES {
        report.add(Check::TooManyZones(map.zones.len()), Place::Map, None);
    }
    if map.windows.len() > BarrierId::COUNT {
        report.add(Check::TooManyWindows(map.windows.len()), Place::Map, None);
    }
    if map.zones.first().is_none_or(|zone| zone.floor.solid_triangles().next().is_none()) {
        report.add(Check::NoStartZone, Place::Map, None);
    }
    if map.seats.len() < ROOM_SEATS {
        report.add(Check::TooFewSeats(map.seats.len()), Place::Map, None);
    }
    if let Some(switch) = &map.machines.power_switch
        && !map.machines.generators.is_empty()
    {
        report.add(Check::GeneratorsAndPowerSwitch, Place::Machine(MachineList::PowerSwitch, 0), Some(Vec3::from(switch.at.at)));
    }
    let pads = |i: usize| (Place::Machine(MachineList::Teleporter, i), Some(Vec3::from(map.machines.teleporters[i].at.at)));
    let (pairs, odd) = teleporter_pairs(map);
    for i in odd {
        let (place, at) = pads(i);
        report.add(Check::UnpairedTeleporter, place, at);
    }
    for pair in pairs.iter().skip(1) {
        let (place, at) = pads(pair[0]);
        report.add(Check::ExtraTeleporterPair, place, at);
    }
    if let Some(x) = middle(map)
        && x.abs() > MAP_OFF_CENTRE
    {
        report.add(Check::OffCentre(x), Place::Map, None);
    }
    for (i, perk) in map.machines.perk_machines.iter().enumerate() {
        if map.machines.perk_machines[..i].iter().any(|other| other.kind == perk.kind) {
            report.add(Check::PerkMachineTwice(perk.kind.clone()), Place::Machine(MachineList::PerkMachine, i), Some(Vec3::from(perk.at.at)));
        }
    }
}

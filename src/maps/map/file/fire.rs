//! Fire in a Map File: the Refinery's Fuel Lines (`mechanics.fuel_lines`) and its floodlights
//! (`mechanics.floods`).
//!
//! A Fuel Line is a name, its Blazes (a level rectangle in a Zone, on the height of the floor it
//! burns on) and its Valves (where each stands and, by `yaw`, which way its face looks). They are
//! at most `MAX_LINES`, numbered in the order the file lists them, the same on every machine.
//!
//! The generated path graph knows nothing of fire: no node may stand in a Blaze, so those are
//! taken out, and every edge whose straight walk crosses a Blaze is gated `Gate::Fire` of that
//! line, so Zombies route round a Lit line and across a Shut one. Edges across a Blaze that the
//! generator doesn't make are the file's `nav` edits.

use bevy::prelude::*;

use crate::enemies::nav::{Edge, Gate};
use crate::maps::fire::{Blaze, FuelLine, FuelLineId, LitMask, MAX_LINES, walk_crosses_in};
use crate::maps::geometry::paths::PathGraph;
use crate::maps::map::Flood;
use crate::maps::zone::ZoneId;

use super::{Resolve, facing, leak, leak_str};

impl Resolve<'_> {
    fn fire_zone(&mut self, zone: u8, what: &str) -> ZoneId {
        if usize::from(zone) >= self.map.zones.len() {
            self.refuse(format!("{what} is in Zone {zone}, which isn't one"));
        }
        ZoneId(zone)
    }

    pub(super) fn fuel_lines(&mut self) -> &'static [FuelLine] {
        let map = self.map;
        if map.mechanics.fuel_lines.len() > MAX_LINES {
            self.refuse(format!("it has {} Fuel Lines, and the game can have {MAX_LINES}", map.mechanics.fuel_lines.len()));
            return &[];
        }
        let mut lines = Vec::new();
        for line in &map.mechanics.fuel_lines {
            let mut blazes = Vec::new();
            for blaze in &line.blazes {
                let (min, max) = (Vec2::from(blaze.min), Vec2::from(blaze.max));
                if min.x >= max.x || min.y >= max.y {
                    self.refuse(format!("a Blaze of the {} has no area", line.name));
                }
                blazes.push(Blaze { zone: self.fire_zone(blaze.zone, "a Blaze"), min, max, floor: blaze.floor });
            }
            let mut valves = Vec::new();
            for valve in &line.valves {
                let front = facing(valve.at.yaw);
                valves.push((self.fire_zone(valve.zone, "a Valve"), Vec3::from(valve.at.at), Vec2::new(front.x, front.z)));
            }
            lines.push(FuelLine { name: leak_str(&line.name), blazes: leak(blazes), valves: leak(valves) });
        }
        leak(lines)
    }

    pub(super) fn floods(&mut self) -> &'static [Flood] {
        let map = self.map;
        let floods: Vec<Flood> = map.mechanics.floods.iter().map(|flood| Flood { zone: self.fire_zone(flood.zone, "a floodlight"), at: Vec3::from(flood.at), aim: Vec3::from(flood.aim) }).collect();
        leak(floods)
    }
}

/// `graph` for a Map with `lines`: no node in a Blaze, and each edge that crosses one gated by its
/// line.
pub(super) fn with_fire(graph: &PathGraph, lines: &[FuelLine]) -> PathGraph {
    if lines.is_empty() {
        return graph.clone();
    }
    let lit = LitMask::first(lines.len());
    let burning = |at: Vec3| lines.iter().any(|line| line.blazes.iter().any(|blaze| blaze.holds(at, 0.0)));
    let mut out = graph.clone();
    let mut kept = Vec::new();
    let mut moved = vec![usize::MAX; graph.nodes.len()];
    for (i, node) in graph.nodes.iter().enumerate() {
        if !burning(node.at) {
            moved[i] = kept.len();
            kept.push(node.clone());
        }
    }
    out.nodes = kept;
    out.edges = graph
        .edges
        .iter()
        .filter(|edge| moved[edge.from] != usize::MAX && moved[edge.to] != usize::MAX)
        .map(|edge| {
            let (from, to) = (moved[edge.from], moved[edge.to]);
            let gate = match (edge.gate, walk_crosses_in(lines, lit, out.nodes[from].at, out.nodes[to].at, 0.0)) {
                (Gate::Open, Some(FuelLineId(line))) => Gate::Fire(FuelLineId(line)),
                (gate, _) => gate,
            };
            Edge { from, to, gate }
        })
        .collect();
    out
}

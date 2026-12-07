//! The hand edits a Map File pins on its generated graph. They name nodes and edges by where they
//! are, not by number, so they find them again after the graph is generated afresh.
//!
//! A node taken away goes, with its edges. A pinned or added node stands where it was put, moving
//! a generated one there or made anew and joined to what it can walk to, and is never pruned. An
//! added edge is there whether or not the generator would make it; one taken away is not.

use bevy::prelude::*;

use crate::enemies::nav::Gate;
use crate::maps::shifting::PieceId;
use crate::maps::tide::TideMask;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{NavEdits, NavGate, Xyz};
use crate::tuning::*;

use super::super::footprint::{flat, sensible};
use super::{CLEAR, Kind, Making, PathProblem, Rules, SQUEEZE, pair};

/// How near an edit's spot a node has to be to be the one meant.
const MATCH: f32 = 0.5;

fn spot(at: Xyz) -> Option<Vec3> {
    at.into_iter().all(sensible).then(|| Vec3::from(at))
}

impl Making<'_> {
    /// The node an edit at `at` means.
    fn meant(&self, at: Vec3) -> Option<usize> {
        self.around(flat(at), MATCH)
            .into_iter()
            .filter(|&i| self.nodes[i].at.distance(at) <= MATCH)
            .min_by(|&a, &b| self.nodes[a].at.distance(at).total_cmp(&self.nodes[b].at.distance(at)).then(a.cmp(&b)))
    }

    fn unlink(&mut self, a: usize, b: usize) {
        if self.linked.remove(&pair(a, b)) {
            self.edges.retain(|&(from, to, _)| pair(from, to) != pair(a, b));
        }
    }

    /// Puts a node at exactly `at`.
    fn place(&mut self, at: Vec3) -> usize {
        match self.meant(at) {
            Some(i) => {
                if self.nodes[i].at != at {
                    // Its edges were judged from where it stood.
                    let others: Vec<usize> = self.edges.iter().filter(|&&(a, b, gate)| (a == i || b == i) && matches!(gate, Gate::Open | Gate::OneWay)).map(|&(a, b, _)| a + b - i).collect();
                    others.iter().for_each(|&other| self.unlink(i, other));
                    self.nodes[i].at = at;
                    self.spots.entry(super::square(flat(at))).or_default().push(i);
                    others.into_iter().for_each(|other| {
                        self.link(i, other);
                    });
                    if self.dry(at) {
                        self.link_around(i);
                    }
                }
                self.nodes[i].kept = true;
                i
            }
            None => {
                let i = self.push(at, Kind::Plain);
                self.nodes[i].kept = true;
                // What is under water at some Tide is joined by hand, with the gates it needs.
                if self.dry(at) {
                    self.link_around(i);
                }
                i
            }
        }
    }

    /// A node at exactly `at`, with no edges of its own.
    fn place_bare(&mut self, at: Vec3) -> usize {
        let i = self.push(at, Kind::Plain);
        self.nodes[i].kept = true;
        i
    }

    /// The gate of a hand-drawn edge from `a` to `b`, which way round it runs, and whether a
    /// Zombie could walk it.
    fn judged(&self, a: usize, b: usize) -> (usize, usize, Gate, bool) {
        let (from, to) = (self.nodes[a].at, self.nodes[b].at);
        // Through a window: in from outside.
        for window in &self.geometry.windows {
            let (middle, half) = (flat(window.centre), window.run.along * window.cut.width() / 2.0);
            if (from.y - window.centre.y).abs() < 1.0 && crosses(flat(from), flat(to), middle - half, middle + half) {
                let outward = |p: Vec3| (flat(p) - middle).dot(window.out);
                let (out, within) = if outward(from) >= outward(to) { (a, b) } else { (b, a) };
                return (out, within, Gate::Barrier(window.barrier), true);
            }
        }
        for (i, door) in self.geometry.doors.iter().enumerate() {
            let (start, end) = (door.run.point(door.cut.start, 0.0), door.run.point(door.cut.end, 0.0));
            if let Some(joins) = door.joins
                && (from.y - door.cut.bottom).abs() < 1.0
                && crosses(flat(from), flat(to), start, end)
            {
                let walked = self.scene.walk(from, to, Rules { door: Some(i), ..Rules::walk(SQUEEZE) });
                return (a, b, Gate::Door(joins.0, joins.1), walked);
            }
        }
        if self.scene.both_ways(from, to, Rules::walk(SQUEEZE)) {
            return (a, b, Gate::Open, true);
        }
        let (high, low) = if from.y >= to.y { (a, b) } else { (b, a) };
        let (from, to) = (self.nodes[high].at, self.nodes[low].at);
        if from.y - to.y > ZOMBIE_STEP_UP {
            let walked = self.scene.walk(from, to, Rules { drop: true, ..Rules::walk(CLEAR.min(SQUEEZE)) });
            return (high, low, Gate::OneWay, walked);
        }
        (a, b, Gate::Open, false)
    }
}

/// The gate a hand-drawn edge says it has.
fn gate_of(gate: NavGate) -> Gate {
    match gate {
        NavGate::Open => Gate::Open,
        NavGate::OneWay => Gate::OneWay,
        NavGate::Door(a, b) => Gate::Door(ZoneId(a), ZoneId(b)),
        NavGate::DoorDrop(a, b) => Gate::DoorDrop(ZoneId(a), ZoneId(b)),
        NavGate::Tide(levels) => Gate::Tide(TideMask(levels)),
    }
}

/// Whether the walk `a`..`b` crosses the line `c`..`d`.
fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |from: Vec2, to: Vec2, p: Vec2| (to - from).perp_dot(p - from);
    side(a, b, c) * side(a, b, d) <= 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

pub(super) fn apply(making: &mut Making, edits: &NavEdits, problems: &mut Vec<PathProblem>) {
    for at in edits.removed_nodes.iter().copied().filter_map(spot) {
        if let Some(i) = making.meant(at) {
            let others: Vec<usize> = making.edges.iter().filter(|&&(a, b, _)| a == i || b == i).map(|&(a, b, _)| a + b - i).collect();
            others.into_iter().for_each(|other| making.unlink(i, other));
            making.nodes[i].removed = true;
        }
    }
    for at in edits.pinned_nodes.iter().chain(&edits.added_nodes).copied().filter_map(spot) {
        making.place(at);
    }
    for (index, &(a, b)) in edits.added_edges.iter().enumerate() {
        let (Some(a), Some(b)) = (spot(a), spot(b)) else { continue };
        let ends = [a, b].map(|at| {
            let i = making.meant(at).unwrap_or_else(|| making.place(at));
            making.nodes[i].kept = true;
            i
        });
        if ends[0] == ends[1] {
            continue;
        }
        let (from, to, gate, walkable) = making.judged(ends[0], ends[1]);
        making.unlink(from, to);
        making.join(from, to, gate);
        if !walkable {
            problems.push(PathProblem::BlockedEdit(index));
        }
    }
    // An Aisle's two ends: open only while its Piece stands at that Rest.
    for edge in &edits.rest_edges {
        let (Some(a), Some(b)) = (spot(edge.a), spot(edge.b)) else { continue };
        let ends = [a, b].map(|at| {
            let i = making.meant(at).unwrap_or_else(|| making.place(at));
            making.nodes[i].kept = true;
            i
        });
        if ends[0] != ends[1] {
            making.unlink(ends[0], ends[1]);
            making.join(ends[0], ends[1], Gate::Rest(PieceId(edge.piece), edge.rest));
        }
    }
    for edge in &edits.gated_edges {
        let (Some(a), Some(b)) = (spot(edge.from), spot(edge.to)) else { continue };
        // A node made for a Tide edge stands in the water's way: it is joined by hand alone.
        let tidal = matches!(edge.gate, NavGate::Tide(_));
        let ends = [a, b].map(|at| {
            let i = making.meant(at).unwrap_or_else(|| if tidal { making.place_bare(at) } else { making.place(at) });
            making.nodes[i].kept = true;
            i
        });
        if ends[0] != ends[1] {
            making.unlink(ends[0], ends[1]);
            making.join(ends[0], ends[1], gate_of(edge.gate));
        }
    }
    for &(a, b) in &edits.removed_edges {
        if let (Some(a), Some(b)) = (spot(a).and_then(|at| making.meant(at)), spot(b).and_then(|at| making.meant(at))) {
            making.unlink(a, b);
        }
    }
}

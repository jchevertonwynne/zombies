//! The path-node graph of a Map File, generated from its geometry (ADR 0001 as amended by ADR
//! 0011): a grid of nodes over each Zone's floors, and an edge wherever the straight walk between
//! two clears the Walls, Props and Infills. Doors and windows gate the edges through them, a Ledge
//! is walked only downward, and the Zones a Zombie can pass between with nothing to open are
//! joined. The Map File's hand edits are applied on top.
//!
//! It reads nothing but the Map File and goes through it in file order, so Host and clients
//! generate the same graph.
//!
//! No Run plays a Map File yet; the ports build their `NavGraph` from this.

use std::collections::BTreeSet;

use bevy::prelude::*;
use pathfinding::prelude::{dijkstra, strongly_connected_components};

use crate::enemies::nav::{Edge, Gate, Node};
use crate::maps::map::BarrierId;
use crate::maps::pause::Pause;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{SpawnKind, Footprint, MapFile};
use crate::tuning::*;

use super::Geometry;
use super::footprint::{Triangle, flat, ground_area, sensible};

mod edits;
mod scene;

#[cfg(test)]
pub(crate) mod shipped_tests;
#[cfg(test)]
mod tests;

pub use scene::{Rules, Scene};

/// How far apart, at most, the grid's nodes are.
const GRID: f32 = 3.5;
/// How far in from the edge of a floor the grid starts.
const INSET: f32 = 0.8;
/// The furthest two nodes are joined: past the grid's diagonal.
const LINK: f32 = 5.6;
/// The furthest a drop reaches across the ground.
const DROP_LINK: f32 = 4.0;
/// How far out from a low Ledge's lip a drop lands: further than a Zombie stops to swing from,
/// so one after a Player standing there walks off the lip instead of swinging down from it.
const DROP_OUT: f32 = 1.35;
/// The least a generated drop carries on past the lip, wherever its two nodes come from.
const LANDING: f32 = 1.1;
/// How far a node placed for something (a Door, a window, a stair) looks for others when none
/// are within `LINK`.
const FAR_LINK: f32 = 12.0;
/// How far anything solid stays from the line of an edge: a body and a little over.
const CLEAR: f32 = ZOMBIE_RADIUS + 0.1;
/// And from a node.
const NODE_CLEAR: f32 = ZOMBIE_RADIUS + 0.2;
/// The least a way too narrow for the grid is given: a body, barely.
const SQUEEZE: f32 = ZOMBIE_RADIUS + 0.02;
/// How far apart the fine lattice that finds those ways is.
const FINE: f32 = 0.5;
/// The longest way the fine lattice looks for, in metres.
const FINE_REACH: f32 = 30.0;
/// How far from the fine lattice a node can be stepped onto.
const FINE_ONTO: f32 = 1.2;
/// How far under a gap's foot the floor beside it can be, on a flight running up to it.
const FLIGHT: f32 = 1.2;
/// Two nodes closer than this are one.
const SAME: f32 = 0.3;
/// The most nodes the grid may come to.
pub const MOST_NODES: usize = 8000;

/// Something the generator couldn't do as the Map File asks, by its place in its list (for
/// validation to show).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathProblem {
    /// The Map covers too much ground for a graph.
    TooBig,
    /// A Door no Zombie can walk through, even open.
    BlockedDoor(usize),
    /// A window with nowhere to stand inside it.
    BlockedWindow(usize),
    /// A solid Prop that doesn't say how big it is, so edges may run through it.
    UnsizedProp(usize),
    /// A hand-added edge no Zombie could walk. It is kept as drawn.
    BlockedEdit(usize),
}

/// A Map File's path-node graph, and what generating it found out.
#[derive(Debug, Clone, Default)]
pub struct PathGraph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// The Zones that are joined with nothing to open: touching, through an Opening, up a stair
    /// or by a drop. Each pair once, the lower number first.
    pub joins: Vec<(ZoneId, ZoneId)>,
    /// The Zones with a floor but no node: no Zombie can get from there to the rest of the Map,
    /// or there from it.
    pub unreached: Vec<ZoneId>,
    pub problems: Vec<PathProblem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Plain,
    /// Outside a window: only ever left, by climbing in.
    Outside,
    /// A Vent's opening: only ever dropped from.
    Vent,
}

#[derive(Debug, Clone, Copy)]
struct Draft {
    at: Vec3,
    kind: Kind,
    /// Placed by hand, so never pruned.
    kept: bool,
    removed: bool,
}

/// The graph as it is being made.
struct Making<'a> {
    scene: &'a Scene,
    geometry: &'a Geometry,
    nodes: Vec<Draft>,
    edges: Vec<(usize, usize, Gate)>,
    /// The pairs of nodes with an edge, lower first.
    linked: BTreeSet<(usize, usize)>,
    /// Nodes by the metre square they stand in.
    spots: std::collections::HashMap<(i32, i32), Vec<usize>>,
    /// The ground each pool of water covers, with the highest its surface ever stands: a spot
    /// under that is under water at some Tide, and nothing is laid there (a Ford, a Canal's bed:
    /// what crosses them is drawn by hand).
    pools: Vec<(Vec<Triangle>, f32)>,
}

fn square(p: Vec2) -> (i32, i32) {
    (p.x.floor() as i32, p.y.floor() as i32)
}

fn pair(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

impl<'a> Making<'a> {
    fn new(scene: &'a Scene, geometry: &'a Geometry) -> Self {
        Self { scene, geometry, nodes: Vec::new(), edges: Vec::new(), linked: BTreeSet::new(), spots: Default::default(), pools: Vec::new() }
    }

    /// Whether `at` stays dry at every Tide.
    fn dry(&self, at: Vec3) -> bool {
        let p = flat(at);
        !self.pools.iter().any(|(triangles, top)| at.y < *top && triangles.iter().any(|triangle| triangle.covers(p)))
    }

    /// The nodes within `reach` of `p` on the ground plane, in the order they were made.
    fn around(&self, p: Vec2, reach: f32) -> Vec<usize> {
        let (lo, hi) = (square(p - Vec2::splat(reach)), square(p + Vec2::splat(reach)));
        let mut found: Vec<usize> = (lo.0..=hi.0)
            .flat_map(|x| (lo.1..=hi.1).map(move |z| (x, z)))
            .filter_map(|key| self.spots.get(&key))
            .flatten()
            .copied()
            .filter(|&i| !self.nodes[i].removed && flat(self.nodes[i].at).distance(p) <= reach)
            .collect();
        found.sort_unstable();
        found
    }

    fn push(&mut self, at: Vec3, kind: Kind) -> usize {
        let index = self.nodes.len();
        self.nodes.push(Draft { at, kind, kept: false, removed: false });
        self.spots.entry(square(flat(at))).or_default().push(index);
        index
    }

    /// A node at `at`, or the plain one already there.
    fn node(&mut self, at: Vec3) -> usize {
        let same = self.around(flat(at), SAME).into_iter().find(|&i| self.nodes[i].kind == Kind::Plain && self.nodes[i].at.distance(at) <= SAME);
        same.unwrap_or_else(|| self.push(at, Kind::Plain))
    }

    fn join(&mut self, from: usize, to: usize, gate: Gate) {
        if from != to && self.linked.insert(pair(from, to)) {
            self.edges.push((from, to, gate));
        }
    }

    /// Joins `a` and `b` if there is a way: walked both ways, or dropped from the higher.
    fn link(&mut self, a: usize, b: usize) -> bool {
        if a == b || self.linked.contains(&pair(a, b)) || [a, b].iter().any(|&i| self.nodes[i].kind != Kind::Plain) {
            return false;
        }
        let (from, to) = (self.nodes[a].at, self.nodes[b].at);
        if self.scene.both_ways(from, to, Rules::walk(CLEAR)) {
            self.join(a, b, Gate::Open);
            return true;
        }
        let (high, low) = if from.y >= to.y { (a, b) } else { (b, a) };
        let (from, to) = (self.nodes[high].at, self.nodes[low].at);
        if from.y - to.y > ZOMBIE_STEP_UP
            && flat(from).distance(flat(to)) <= DROP_LINK
            && self.scene.walk(from, to, Rules { drop: true, landing: LANDING, ..Rules::walk(CLEAR) })
        {
            self.join(high, low, Gate::OneWay);
            return true;
        }
        false
    }

    /// Joins node `i` to the others in reach.
    fn link_around(&mut self, i: usize) {
        let at = self.nodes[i].at;
        for other in self.around(flat(at), LINK) {
            self.link(i, other);
        }
        let walked = self.edges.iter().any(|&(a, b, gate)| (a == i || b == i) && gate == Gate::Open);
        if !walked {
            let mut far = self.around(flat(at), FAR_LINK);
            far.sort_by(|&a, &b| self.nodes[a].at.distance(at).total_cmp(&self.nodes[b].at.distance(at)).then(a.cmp(&b)));
            far.into_iter().filter(|&other| self.link(i, other)).take(3).count();
        }
    }

    /// The grid over the floor `footprint`.
    fn grid(&mut self, footprint: &Footprint) {
        let triangles: Vec<Triangle> = footprint.solid_triangles().filter(Triangle::walkable).collect();
        let (lo, hi) = triangles.iter().map(Triangle::bounds).fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
        if triangles.is_empty() {
            return;
        }
        let spread = |lo: f32, hi: f32| {
            let (from, to) = (lo + INSET, hi - INSET);
            if to <= from {
                return vec![(lo + hi) / 2.0];
            }
            let spans = ((to - from) / GRID).ceil().max(1.0);
            (0..=spans as usize).map(|k| from + (to - from) * k as f32 / spans).collect()
        };
        let (xs, zs) = (spread(lo.x, hi.x), spread(lo.y, hi.y));
        if xs.len().saturating_mul(zs.len()) > 4 * MOST_NODES {
            return;
        }
        for &x in &xs {
            for &z in &zs {
                let p = Vec2::new(x, z);
                for y in triangles.iter().filter(|triangle| triangle.covers(p)).map(|triangle| triangle.height(p)) {
                    let at = Vec3::new(x, y, z);
                    if self.dry(at) && self.scene.stands(at, NODE_CLEAR) {
                        self.node(at);
                    }
                }
            }
        }
    }

    /// A node at the foot of each Ledge round `footprint` and one at its top, every `GRID` along.
    fn ledges(&mut self, footprint: &Footprint) {
        for [a, b, inside] in footprint.rim() {
            let length = flat(a).distance(flat(b));
            if !(length > 0.5 && length < GRID * MOST_NODES as f32) {
                continue;
            }
            let along = (flat(b) - flat(a)) / length;
            let inward = along.perp() * along.perp().dot(flat(inside) - flat(a)).signum();
            let count = (length / GRID).ceil() as usize;
            for k in 0..count {
                let share = (k as f32 + 0.5) / count as f32;
                self.drop_over(a.lerp(b, share), inward);
            }
        }
    }

    /// The drop off the Ledge's lip at `lip`, `inward` being up on top of it, if one can be made
    /// there. Whether it could.
    fn drop_over(&mut self, lip: Vec3, inward: Vec2) -> bool {
        let top = flat(lip) + inward * 0.7;
        let top = Vec3::new(top.x, lip.y, top.y);
        let Some(under) = self.scene.floor_under(flat(lip) - inward * 0.9, lip.y) else { return false };
        // Off a Ledge low enough to swing down from, the drop lands further out.
        let foot = flat(lip) - inward * if lip.y - under < ZOMBIE_SWING_RISE { DROP_OUT } else { 0.9 };
        let Some(y) = self.scene.floor_under(foot, lip.y) else { return false };
        let foot = Vec3::new(foot.x, y, foot.y);
        let made = self.dry(top) && self.dry(foot) && self.scene.stands(top, CLEAR) && self.scene.stands(foot, CLEAR) && self.scene.walk(top, foot, Rules { drop: true, landing: LANDING, ..Rules::walk(CLEAR) });
        if made {
            let (top, foot) = (self.node(top), self.node(foot));
            self.join(top, foot, Gate::OneWay);
        }
        made
    }

    /// Nodes at the foot, the middle and the top of a ramp.
    fn ramp(&mut self, footprint: &Footprint) {
        let corners: Vec<Vec3> = footprint.solid_triangles().flat_map(|triangle| triangle.0).collect();
        let Some((low, high)) = corners.iter().map(|c| c.y).fold(None, |range: Option<(f32, f32)>, y| Some(range.map_or((y, y), |(lo, hi)| (lo.min(y), hi.max(y))))) else {
            return;
        };
        let middle_at = |y: f32| {
            let ends: Vec<Vec2> = corners.iter().filter(|c| (c.y - y).abs() < 0.05).map(|&c| flat(c)).collect();
            let (lo, hi) = ends.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), &c| (lo.min(c), hi.max(c)));
            (lo + hi) / 2.0
        };
        let (foot, top) = (middle_at(low), middle_at(high));
        let up = (top - foot).normalize_or_zero();
        if high - low < 0.05 || up == Vec2::ZERO {
            return;
        }
        let middle = foot.midpoint(top);
        let spots = [(foot - up * 0.8, low), (middle, footprint.height_at(middle).unwrap_or(low)), (top + up * 0.8, high)];
        let mut made = Vec::new();
        for (p, y) in spots {
            if let Some(y) = self.scene.floor_near(p, y) {
                let at = Vec3::new(p.x, y, p.y);
                if self.dry(at) && self.scene.stands(at, CLEAR) {
                    made.push(self.node(at));
                }
            }
        }
        for ends in made.windows(2) {
            self.link(ends[0], ends[1]);
        }
    }

    /// A pair of nodes either side of the gap at `middle` on the ground plane, `normal` out of it,
    /// about at height `y`, that can be walked between with `door` open.
    fn through(&mut self, middle: Vec2, normal: Vec2, y: f32, door: Option<usize>) -> Option<(usize, usize)> {
        for off in [1.4, 1.1, 0.8, 0.6] {
            // A flight can run right up to a gap, so a side's floor can be well off its foot.
            let side = |sign: f32| -> Vec<Vec3> {
                let p = middle + normal * off * sign;
                self.scene.floors_about(p, y, FLIGHT).into_iter().map(|y| Vec3::new(p.x, y, p.y)).filter(|&at| self.dry(at) && self.scene.stands(at, CLEAR)).collect()
            };
            let back = side(-1.0);
            let way = side(1.0).into_iter().flat_map(|front| back.iter().map(move |&back| (front, back))).find(|&(front, back)| self.scene.both_ways(front, back, Rules { door, ..Rules::walk(CLEAR) }));
            if let Some((front, back)) = way {
                return Some((self.node(front), self.node(back)));
            }
        }
        None
    }

    fn doors(&mut self, problems: &mut Vec<PathProblem>) {
        for (i, door) in self.geometry.doors.iter().enumerate() {
            let Some((a, b)) = door.joins else { continue };
            let middle = door.run.point(door.cut.middle(), 0.0);
            match self.through(middle, door.run.normal(), door.cut.bottom, Some(i)) {
                Some((front, back)) => self.join(front, back, Gate::Door(a, b)),
                None => problems.push(PathProblem::BlockedDoor(i)),
            }
        }
    }

    fn openings(&mut self) {
        for opening in &self.geometry.openings {
            let middle = opening.run.point(opening.cut.middle(), 0.0);
            let normal = opening.run.normal();
            if let Some((front, back)) = self.through(middle, normal, opening.cut.bottom, None) {
                self.join(front, back, Gate::Open);
                continue;
            }
            // A gap in a Ledge's railing, with no way back up: a drop through it, from whichever
            // side is the higher.
            let lip = Vec3::new(middle.x, opening.cut.bottom, middle.y);
            if !self.drop_over(lip, normal) {
                self.drop_over(lip, -normal);
            }
        }
    }

    fn windows(&mut self, problems: &mut Vec<PathProblem>) {
        for window in &self.geometry.windows {
            let (middle, out) = (flat(window.centre), window.out);
            let sill = middle - out * (window.run.thickness / 2.0 + CLEAR + 0.05);
            let inside = [1.8, 1.4, 1.0].into_iter().find_map(|off| {
                let p = middle - out * off;
                let at = Vec3::new(p.x, self.scene.floor_near(p, window.centre.y)?, p.y);
                let from = Vec3::new(sill.x, self.scene.floor_near(sill, at.y)?, sill.y);
                (self.dry(at) && self.scene.stands(at, CLEAR) && self.scene.walk(from, at, Rules::walk(SQUEEZE))).then_some(at)
            });
            let Some(inside) = inside else {
                problems.push(PathProblem::BlockedWindow(usize::from(window.barrier.0)));
                continue;
            };
            let inside = self.node(inside);
            let outside = self.push(window.spawn, Kind::Outside);
            self.join(outside, inside, Gate::Barrier(window.barrier));
        }
    }

    /// The nodes joined by edges walked both ways, as a number for each: the same number, the
    /// same piece of floor.
    fn pieces(&self) -> Vec<usize> {
        let mut parent: Vec<usize> = (0..self.nodes.len()).collect();
        for &(a, b, gate) in &self.edges {
            if matches!(gate, Gate::Open | Gate::Tide(_) | Gate::Rest(..) | Gate::Fire(_)) {
                union(&mut parent, a, b);
            }
        }
        (0..self.nodes.len()).map(|i| root(&mut parent, i)).collect()
    }

    /// Finds the ways the grid missed (a gap between two Props, a passage off the grid): from each
    /// piece of floor, the smallest first, the shortest way on a fine lattice to any other.
    fn repair(&mut self) {
        let mut done = BTreeSet::new();
        loop {
            let pieces = self.pieces();
            let mut members: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
            for (i, &piece) in pieces.iter().enumerate() {
                if self.nodes[i].kind == Kind::Plain && !self.nodes[i].removed {
                    members.entry(piece).or_default().push(i);
                }
            }
            if members.len() < 2 {
                return;
            }
            let next = members.values().filter(|nodes| !nodes.iter().any(|i| done.contains(i))).min_by_key(|nodes| (nodes.len(), nodes[0]));
            let Some(nodes) = next else { return };
            match self.way_out(nodes, &pieces) {
                Some((from, way, to)) => self.lay(from, &way, to),
                None => done.extend(nodes.iter().copied()),
            }
        }
    }

    /// The shortest way on the fine lattice from the piece of floor `nodes` to a node of another:
    /// the node it leaves, the spots it goes by, and the node it comes to.
    fn way_out(&self, nodes: &[usize], pieces: &[usize]) -> Option<(usize, Vec<Vec3>, usize)> {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        enum Spot {
            Start,
            Node(usize),
            /// A lattice square and the floor's height there, in centimetres.
            At(i32, i32, i32),
            End(usize),
        }
        let own = pieces[nodes[0]];
        let place = |spot: Spot| match spot {
            Spot::At(x, z, y) => Vec3::new(x as f32 * FINE, y as f32 / 100.0, z as f32 * FINE),
            Spot::Node(i) | Spot::End(i) => self.nodes[i].at,
            Spot::Start => Vec3::ZERO,
        };
        let cm = |metres: f32| (metres * 100.0) as u32;
        let step = |from: Vec3, x: i32, z: i32| {
            let p = Vec2::new(x as f32 * FINE, z as f32 * FINE);
            let y = self.scene.floor_near(p, from.y)?;
            let to = Vec3::new(p.x, y, p.y);
            if !self.dry(to) || !self.scene.both_ways(from, to, Rules::walk(SQUEEZE)) {
                return None;
            }
            Some((Spot::At(x, z, (y * 100.0).round() as i32), cm(from.distance(to))))
        };
        let successors = |&spot: &Spot| -> Vec<(Spot, u32)> {
            match spot {
                Spot::Start => nodes.iter().map(|&i| (Spot::Node(i), 0)).collect(),
                Spot::End(_) => Vec::new(),
                Spot::Node(i) => {
                    let at = self.nodes[i].at;
                    let (x, z) = ((at.x / FINE).round() as i32, (at.z / FINE).round() as i32);
                    (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz))).filter_map(|(x, z)| step(at, x, z)).collect()
                }
                Spot::At(x, z, _) => {
                    let at = place(spot);
                    let mut next: Vec<(Spot, u32)> = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (dx, dz))).filter(|&(dx, dz)| (dx, dz) != (0, 0)).filter_map(|(dx, dz)| step(at, x + dx, z + dz)).collect();
                    for i in self.around(flat(at), FINE_ONTO) {
                        let node = self.nodes[i];
                        if pieces[i] != own && node.kind == Kind::Plain && (node.at.y - at.y).abs() <= 1.0 && self.scene.both_ways(at, node.at, Rules::walk(SQUEEZE)) {
                            next.push((Spot::End(i), cm(at.distance(node.at))));
                        }
                    }
                    next
                }
            }
        };
        // Give up past `FINE_REACH`.
        let within = |spot: &Spot| successors(spot);
        let reached = |spot: &Spot| matches!(spot, Spot::End(_));
        let mut far = std::collections::HashMap::new();
        far.insert(Spot::Start, 0u32);
        let (path, _) = dijkstra(
            &Spot::Start,
            |spot| {
                let so_far = far.get(spot).copied().unwrap_or(0);
                let next: Vec<(Spot, u32)> = within(spot).into_iter().filter(|&(_, cost)| so_far + cost <= cm(FINE_REACH)).collect();
                for &(to, cost) in &next {
                    let best = far.entry(to).or_insert(u32::MAX);
                    *best = (*best).min(so_far + cost);
                }
                next
            },
            reached,
        )?;
        let &[_, Spot::Node(from), ref way @ .., Spot::End(to)] = path.as_slice() else { return None };
        Some((from, way.iter().map(|&spot| place(spot)).collect(), to))
    }

    /// Lays a way found on the fine lattice, pulled as straight as it goes.
    fn lay(&mut self, from: usize, way: &[Vec3], to: usize) {
        let mut spots = vec![self.nodes[from].at];
        spots.extend_from_slice(way);
        spots.push(self.nodes[to].at);
        let (mut here, mut last) = (0, from);
        while here + 1 < spots.len() {
            let mut next = spots.len() - 1;
            while next > here + 1 && !self.scene.both_ways(spots[here], spots[next], Rules::walk(SQUEEZE)) {
                next -= 1;
            }
            let node = if next == spots.len() - 1 { to } else { self.push(spots[next], Kind::Plain) };
            self.join(last, node, Gate::Open);
            (here, last) = (next, node);
        }
    }

    /// The Zone node `i` is in.
    fn zone_of(&self, i: usize) -> Option<ZoneId> {
        self.geometry.zone_at(self.nodes[i].at + Vec3::Y * 0.1)
    }

    /// The Zones that join with nothing to open.
    fn joins(&self) -> Vec<(ZoneId, ZoneId)> {
        let zones: Vec<Option<ZoneId>> = (0..self.nodes.len()).map(|i| self.zone_of(i)).collect();
        // Floors outside every Zone (a stair's bay) join whatever they lead between.
        let mut parent: Vec<usize> = (0..self.nodes.len()).collect();
        let open = || self.edges.iter().filter(|(.., gate)| matches!(gate, Gate::Open | Gate::OneWay));
        for &(a, b, _) in open() {
            if zones[a].is_none() && zones[b].is_none() {
                union(&mut parent, a, b);
            }
        }
        let mut joins = BTreeSet::new();
        let mut add = |a: ZoneId, b: ZoneId| {
            if a != b {
                joins.insert((a.min(b), a.max(b)));
            }
        };
        let mut beside: std::collections::BTreeMap<usize, BTreeSet<ZoneId>> = Default::default();
        for &(a, b, _) in open() {
            match (zones[a], zones[b]) {
                (Some(x), Some(y)) => add(x, y),
                (Some(zone), None) => {
                    beside.entry(root(&mut parent, b)).or_default().insert(zone);
                }
                (None, Some(zone)) => {
                    beside.entry(root(&mut parent, a)).or_default().insert(zone);
                }
                (None, None) => {}
            }
        }
        for zones in beside.values() {
            for &a in zones {
                for &b in zones {
                    add(a, b);
                }
            }
        }
        for &(a, b) in &self.geometry.fixed_joins {
            add(a, b);
        }
        joins.into_iter().collect()
    }

    /// A drop between two Zones that a Door stands between, and nothing else joins, waits for the
    /// Door: a Zombie never drops into a Zone no Player can reach yet.
    fn gate_drops(&mut self) {
        let walked: BTreeSet<(ZoneId, ZoneId)> = {
            let mut walked: BTreeSet<_> = self
                .edges
                .iter()
                .filter(|(.., gate)| *gate == Gate::Open)
                .filter_map(|&(a, b, _)| Some((self.zone_of(a)?, self.zone_of(b)?)))
                .collect();
            walked.extend(self.geometry.fixed_joins.iter().copied());
            walked.into_iter().flat_map(|(a, b)| [(a, b), (b, a)]).collect()
        };
        let doors: BTreeSet<(ZoneId, ZoneId)> = self.geometry.doors.iter().filter_map(|door| door.joins).flat_map(|(a, b)| [(a, b), (b, a)]).collect();
        let gates: Vec<(usize, Gate)> = self
            .edges
            .iter()
            .enumerate()
            .filter(|(_, (.., gate))| *gate == Gate::OneWay)
            .filter_map(|(i, &(from, to, _))| {
                let (a, b) = (self.zone_of(from)?, self.zone_of(to)?);
                (a != b && doors.contains(&(a, b)) && !walked.contains(&(a, b))).then_some((i, Gate::DoorDrop(a, b)))
            })
            .collect();
        for (i, gate) in gates {
            self.edges[i].2 = gate;
        }
    }

    /// Which nodes to keep: those a Zombie can get from to the heart of the Map (the biggest set
    /// of nodes that all reach each other, with everything open, that has one in the first Zone),
    /// and either to from it or to from where Zombies come in (outside a window, a Vent); and
    /// everything placed by hand.
    fn worth_keeping(&self) -> Vec<bool> {
        let count = self.nodes.len();
        let (mut out, mut back) = (vec![Vec::new(); count], vec![Vec::new(); count]);
        for &(a, b, gate) in &self.edges {
            out[a].push(b);
            back[b].push(a);
            if !matches!(gate, Gate::OneWay | Gate::Barrier(_) | Gate::DoorDrop(..)) {
                out[b].push(a);
                back[a].push(b);
            }
        }
        let every: Vec<usize> = (0..count).filter(|&i| !self.nodes[i].removed).collect();
        let hearts = strongly_connected_components(&every, |&i| out[i].clone());
        let starts = |nodes: &Vec<usize>| nodes.iter().any(|&i| self.zone_of(i) == Some(ZoneId(0)));
        let first = |nodes: &Vec<usize>| nodes.iter().copied().min().unwrap_or(count);
        let heart = hearts.iter().max_by_key(|nodes| (starts(nodes), nodes.len(), std::cmp::Reverse(first(nodes))));
        let reach = |edges: &[Vec<usize>], from: Vec<usize>| {
            let mut seen = vec![false; count];
            let mut queue = from;
            queue.iter().for_each(|&i| seen[i] = true);
            while let Some(i) = queue.pop() {
                for &next in &edges[i] {
                    if !std::mem::replace(&mut seen[next], true) {
                        queue.push(next);
                    }
                }
            }
            seen
        };
        let heart: Vec<usize> = heart.cloned().unwrap_or_default();
        let ways_in: Vec<usize> = every.iter().copied().filter(|&i| self.nodes[i].kind != Kind::Plain).collect();
        let (from_heart, to_heart, from_outside) = (reach(&out, heart.clone()), reach(&back, heart), reach(&out, ways_in));
        self.nodes.iter().enumerate().map(|(i, node)| !node.removed && (node.kept || (to_heart[i] && (from_heart[i] || from_outside[i])))).collect()
    }

    fn finish(mut self, map: &MapFile, mut problems: Vec<PathProblem>) -> PathGraph {
        let keep = self.worth_keeping();
        self.edges.retain(|&(a, b, _)| keep[a] && keep[b]);
        let joins = self.joins();
        let mut new_index = vec![usize::MAX; self.nodes.len()];
        let mut nodes = Vec::new();
        for i in (0..self.nodes.len()).filter(|&i| keep[i]) {
            new_index[i] = nodes.len();
            let draft = self.nodes[i];
            let zone = if draft.kind == Kind::Outside { self.geometry.zone_at(draft.at + Vec3::Y * 0.1) } else { self.zone_of(i) };
            nodes.push(Node { name: "", at: draft.at, zone, vent: draft.kind == Kind::Vent });
        }
        let edges = self.edges.iter().map(|&(a, b, gate)| Edge { from: new_index[a], to: new_index[b], gate }).collect();
        let unreached = (0..map.zones.len().min(usize::from(u8::MAX) + 1))
            .map(|i| ZoneId(i as u8))
            .filter(|&zone| map.zones[usize::from(zone.0)].floor.solid_triangles().next().is_some() && !nodes.iter().any(|node| node.zone == Some(zone)))
            .collect();
        problems.dedup();
        PathGraph { nodes, edges, joins, unreached, problems }
    }
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

fn union(parent: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root(parent, a), root(parent, b));
    parent[a.max(b)] = a.min(b);
}

/// The floors a grid is laid over.
fn floors(map: &MapFile) -> impl Iterator<Item = &Footprint> {
    let zones = map.zones.iter().take(usize::from(u8::MAX) + 1);
    zones.flat_map(|zone| std::iter::once(&zone.floor).chain(&zone.sunken).chain(&zone.raised)).chain(map.ground.iter().map(|ground| &ground.footprint))
}

/// The ground of each pool of `map`, with the highest its surface reaches.
fn wet_ground(map: &MapFile) -> Vec<(Vec<Triangle>, f32)> {
    let canals = map.mechanics.tide.as_ref().map_or(&[][..], |tide| &tide.canals);
    map.zones
        .iter()
        .take(usize::from(u8::MAX) + 1)
        .flat_map(|zone| &zone.pools)
        // Still water is waded; it is the Tide's that comes and goes, and is hand-joined.
        .filter(|pool| pool.canal.is_some())
        .map(|pool| {
            let top = match pool.canal.and_then(|canal| canals.get(usize::from(canal))) {
                Some(canal) => canal.low.max(canal.mid).max(canal.high),
                None => pool.surface,
            };
            (pool.footprint.solid_triangles().collect(), top)
        })
        .collect()
}

/// `map`'s path-node graph. `geometry` is its own.
pub fn generate(map: &MapFile, geometry: &Geometry) -> PathGraph {
    let (scene, unsized_props) = Scene::new(map, geometry);
    let problems = unsized_props.into_iter().map(PathProblem::UnsizedProp).collect();
    generate_over(&scene, map, geometry, problems)
}

/// `map`'s graph over `scene`, which is `Scene::new`'s and whatever more the caller put in it.
pub fn generate_over(scene: &Scene, map: &MapFile, geometry: &Geometry, problems: Vec<PathProblem>) -> PathGraph {
    crate::maps::pause::finish(generate_over_paused(&Pause::never(), scene, map, geometry, problems))
}

/// `generate_over`, giving up the rest of a frame at each `pause` point (#743): after each floor's
/// grid and ledges, and every few nodes linked, which is where the time goes.
pub async fn generate_over_paused(pause: &Pause, scene: &Scene, map: &MapFile, geometry: &Geometry, mut problems: Vec<PathProblem>) -> PathGraph {
    let covered: f32 = floors(map).flat_map(Footprint::solid_triangles).map(|triangle| ground_area(&triangle.0)).sum();
    if covered > MOST_NODES as f32 * GRID * GRID {
        problems.push(PathProblem::TooBig);
        return PathGraph { problems, ..default() };
    }
    let mut making = Making::new(scene, geometry);
    making.pools = wet_ground(map);
    making.doors(&mut problems);
    making.windows(&mut problems);
    making.openings();
    for zone in map.zones.iter().take(usize::from(u8::MAX) + 1) {
        zone.ramps.iter().for_each(|ramp| making.ramp(&ramp.footprint));
    }
    for footprint in floors(map) {
        making.grid(footprint);
        pause.point().await;
    }
    for footprint in floors(map) {
        making.ledges(footprint);
        pause.point().await;
    }
    let mut vents = Vec::new();
    let under_vents = map.spawn_points.iter().filter(|spawn| spawn.kind == SpawnKind::Vent).map(|spawn| Vec3::from(spawn.at.at));
    for at in under_vents.filter(|at| sensible(at.x) && sensible(at.y) && sensible(at.z)) {
        let floor = making.node(at);
        vents.push((floor, at + Vec3::Y * NOVA_VENT_HEIGHT));
    }
    if making.nodes.len() > MOST_NODES {
        problems.push(PathProblem::TooBig);
        return PathGraph { problems, ..default() };
    }
    for i in 0..making.nodes.len() {
        making.link_around(i);
        if i % 32 == 31 {
            pause.point().await;
        }
    }
    pause.point().await;
    making.repair();
    pause.point().await;
    for (floor, at) in vents {
        let vent = making.push(at, Kind::Vent);
        making.join(vent, floor, Gate::OneWay);
    }
    edits::apply(&mut making, &map.nav, &mut problems);
    // After the edits, so a drop drawn by hand waits for its Door as a generated one does.
    making.gate_drops();
    making.finish(map, problems)
}

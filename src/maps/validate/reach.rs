//! What can be got to, judged on the generated path-node graph: the Zones from the first one with
//! every Door that can open open, and each thing a Player buys or uses.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use crate::enemies::nav::{Gate, Node};
use crate::maps::geometry::paths::{PathGraph, Scene};
use crate::maps::geometry::{Geometry, Mounted};
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{DoorKind, Machine, MapFile};
use crate::tuning::*;

use super::data::teleporter_pairs;
use super::{Check, MachineList, Place, Report, machines};

/// How far under and over a node's feet the spot of something it reaches can be.
const REACH_BELOW: f32 = 1.0;
const REACH_ABOVE: f32 = 3.0;
/// The height the way to a thing is looked along, above the node's feet.
const REACH_EYE: f32 = 1.2;
/// How far short of a thing standing on a floor the look stops, as it may stand against a wall,
/// and how far out from its face the look at a thing hung on a Wall goes.
const REACH_SHORT: f32 = 0.4;

fn cell(at: Vec3) -> (i32, i32) {
    ((at.x / MAP_BUY_REACH).floor() as i32, (at.z / MAP_BUY_REACH).floor() as i32)
}

/// The nodes marked in a graph, looked up by where they are.
struct Reached<'a> {
    scene: &'a Scene,
    nodes: HashMap<(i32, i32), Vec<Vec3>>,
}

impl<'a> Reached<'a> {
    fn new(scene: &'a Scene, graph: &PathGraph, marked: &[bool]) -> Self {
        let mut nodes: HashMap<(i32, i32), Vec<Vec3>> = HashMap::new();
        for node in graph.nodes.iter().zip(marked).filter_map(|(node, &marked)| marked.then_some(node)) {
            nodes.entry(cell(node.at)).or_default().push(node.at);
        }
        Self { scene, nodes }
    }

    /// Whether the thing at `spot` can be walked up to from one of the nodes, looked at from
    /// there to `short` of it.
    fn thing(&self, spot: Vec3, short: f32) -> bool {
        if !spot.is_finite() || spot.abs().max_element() > MAP_BOUND {
            return false;
        }
        let (x, z) = cell(spot);
        let near = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz))).filter_map(|key| self.nodes.get(&key)).flatten();
        near.copied().any(|node| {
            let across = Vec2::new(spot.x - node.x, spot.z - node.z);
            let length = across.length();
            if length > MAP_BUY_REACH || !(-REACH_BELOW..=REACH_ABOVE).contains(&(spot.y - node.y)) {
                return false;
            }
            let to = across * ((length - short).max(0.0) / length.max(1e-6));
            let eye = node + Vec3::Y * REACH_EYE;
            self.scene.sight(eye, eye + Vec3::new(to.x, 0.0, to.y))
        })
    }
}

/// Which nodes can be got to from `from` along `graph`, with the Doors between the `open` Zones
/// open and every window climbable, or with `back`, which nodes can get to `from`.
fn walked(graph: &PathGraph, from: &[usize], open: &HashSet<(ZoneId, ZoneId)>, back: bool) -> Vec<bool> {
    let mut next = vec![Vec::new(); graph.nodes.len()];
    for edge in &graph.edges {
        let passable = match edge.gate {
            Gate::Door(a, b) | Gate::DoorDrop(a, b) => open.contains(&(a, b)) || open.contains(&(b, a)),
            _ => true,
        };
        if !passable {
            continue;
        }
        let (mut a, mut b) = (edge.from, edge.to);
        if back {
            (a, b) = (b, a);
        }
        next[a].push(b);
        if !matches!(edge.gate, Gate::OneWay | Gate::DoorDrop(..) | Gate::Barrier(_)) {
            next[b].push(a);
        }
    }
    let mut seen = vec![false; graph.nodes.len()];
    let mut queue = from.to_vec();
    queue.iter().for_each(|&i| seen[i] = true);
    while let Some(i) = queue.pop() {
        for &j in &next[i] {
            if !std::mem::replace(&mut seen[j], true) {
                queue.push(j);
            }
        }
    }
    seen
}

fn start(nodes: &[Node]) -> Vec<usize> {
    (0..nodes.len()).filter(|&i| nodes[i].zone == Some(ZoneId(0))).collect()
}

/// The Doors of `geometry` of the `kinds`, as the pairs of Zones they join.
fn doors(geometry: &Geometry, kinds: &[DoorKind]) -> HashSet<(ZoneId, ZoneId)> {
    geometry.doors.iter().filter(|door| kinds.contains(&door.kind)).filter_map(|door| door.joins).collect()
}

/// Which nodes a Player gets to from the first Zone, opening every Door they can: Bought Doors,
/// Power Doors once the Power Switch is got to, Linked Doors once both Teleporter Pads are.
fn opened(map: &MapFile, geometry: &Geometry, scene: &Scene, graph: &PathGraph) -> Vec<bool> {
    let from = start(&graph.nodes);
    let mut kinds = vec![DoorKind::Bought];
    loop {
        let seen = walked(graph, &from, &doors(geometry, &kinds), false);
        let reached = Reached::new(scene, graph, &seen);
        let thing = |machine: &Machine| reached.thing(Vec3::from(machine.at.at), REACH_SHORT);
        let mut more = Vec::new();
        if !kinds.contains(&DoorKind::Power) && map.machines.power_switch.as_ref().is_some_and(thing) {
            more.push(DoorKind::Power);
        }
        let linked = teleporter_pairs(map).0.iter().any(|pair| pair.iter().all(|&pad| thing(&map.machines.teleporters[pad])));
        if !kinds.contains(&DoorKind::Linked) && linked {
            more.push(DoorKind::Linked);
        }
        if more.is_empty() {
            return seen;
        }
        kinds.extend(more);
    }
}

/// Where `machine` is looked for, and how far short of that: where it stands, or out in front of
/// its mount. `None` for one that couldn't be hung, which is already refused.
fn spot(list: MachineList, index: usize, machine: &Machine, geometry: &Geometry) -> Option<(Vec3, f32)> {
    let mounts: &[Mounted] = match list {
        MachineList::WallWeapon => &geometry.wall_weapons,
        MachineList::EquipmentWall => &geometry.equipment_walls,
        _ => &[],
    };
    if machine.mount.is_none() || !matches!(list, MachineList::WallWeapon | MachineList::EquipmentWall) {
        // One that stands solid on the floor is looked at as far as its own sides.
        let body = match list {
            MachineList::PerkMachine => Some(PERK_MACHINE_SIZE),
            MachineList::PackAPunch => Some(PACK_A_PUNCH_SIZE),
            MachineList::BoxLocation => Some(MYSTERY_BOX_SIZE),
            _ => None,
        };
        let own = body.map_or(0.0, |size| size.x.max(size.z) / 2.0);
        return Some((Vec3::from(machine.at.at), own + REACH_SHORT));
    }
    let mount = mounts.iter().find(|mount| mount.index == index)?;
    let out = mount.facing * REACH_SHORT;
    Some((mount.centre + Vec3::new(out.x, 0.0, out.y), 0.0))
}

/// The Zones nothing gets to, the nodes with no way to the first Zone, and the things to buy or
/// use that can't be got to.
pub fn check(map: &MapFile, geometry: &Geometry, scene: &Scene, graph: &PathGraph, report: &mut Report) {
    // The way back is judged with every Door open.
    let every = doors(geometry, &[DoorKind::Bought, DoorKind::Power, DoorKind::Linked]);
    let back = walked(graph, &start(&graph.nodes), &every, true);
    let seen = opened(map, geometry, scene, graph);

    let reached: HashSet<ZoneId> = (0..graph.nodes.len()).filter(|&i| seen[i] && back[i]).filter_map(|i| graph.nodes[i].zone).collect();
    for (i, zone) in map.zones.iter().enumerate() {
        let id = ZoneId(i as u8);
        let floorless = zone.floor.solid_triangles().next().is_none();
        // A first Zone with no floor is already refused.
        if !reached.contains(&id) && !(i == 0 && floorless) {
            report.add(Check::ZoneUnreachable, Place::Zone(i), zone.floor.centre());
        }
    }
    // A node in a Zone that can't be got back from at all is the Zone's finding.
    let returning: HashSet<Option<ZoneId>> = (0..graph.nodes.len()).filter(|&i| back[i]).map(|i| graph.nodes[i].zone).collect();
    for (i, node) in graph.nodes.iter().enumerate() {
        let told = node.zone.is_some() && !returning.contains(&node.zone);
        if !back[i] && !told {
            report.add(Check::StrandedNode, Place::Spot, Some(node.at));
        }
    }

    let can = Reached::new(scene, graph, &seen);
    for door in &geometry.doors {
        let Some((a, b)) = door.joins.filter(|_| door.kind == DoorKind::Bought) else { continue };
        if !reached.contains(&a) && !reached.contains(&b) {
            let middle = door.run.point(door.cut.middle(), 0.0);
            report.add(Check::UnreachableBuyable, Place::Door(door.index), Some(Vec3::new(middle.x, door.cut.bottom, middle.y)));
        }
    }
    for (list, i, machine) in machines(&map.machines) {
        // Ziplines and Jump Pads are neither bought nor needed.
        if matches!(list, MachineList::Zipline | MachineList::JumpPad) {
            continue;
        }
        if let Some((at, short)) = spot(list, i, machine, geometry)
            && !can.thing(at, short)
        {
            report.add(Check::UnreachableBuyable, Place::Machine(list, i), Some(at));
        }
    }
}

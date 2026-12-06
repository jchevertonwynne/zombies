//! The Quarantine in a Map File: the Sanatorium's six Quarantine Doors, two to a Wing.
//!
//! The `quarantine` mechanic's `parts` are the doorways, each placed at the middle of its gap, on
//! the floor, its `yaw` the way the outside looks at it (out of the wall, along x or z). A Wing is
//! two doorways in a row, `names` its names in order, and its Zones are the Zones inside its
//! doorways. Each doorway is a Door of the file (bought, naming the Zones outside then inside it)
//! that guards the Quarantine Door behind it: a gate Door, which joins nothing itself. The two
//! Leaves, hinged either side of the gap and swinging through the outside, and the Rests they
//! turn between (Open, folded against the outside wall, then Sealed, shut across the gap) are
//! worked out from that. `numbers` sets the stages' times, as `all_clear_secs`, `warning_secs`,
//! `sealed_secs` and `release_secs`.
//!
//! The generated path graph knows nothing of Rests: each Quarantine Door's edge is split by a node
//! in the doorway, the Door gating the walk to it and the Door's Rest 0 (Open) the walk on.

use bevy::prelude::*;

use crate::enemies::nav::{Edge, Gate, Node};
use crate::maps::geometry::paths::PathGraph;
use crate::maps::geometry::{BuiltDoor, Geometry};
use crate::maps::map::Wing;
use crate::maps::quarantine::{Isolation, QuarantineTimes, WingId};
use crate::maps::shifting::{Driver, Leaf, Motion, Piece, PieceId, Rest};
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::DoorKind;
use crate::tuning::QUARANTINE_LEAF_SIZE;

use super::{Resolve, SAME, facing, leak, leak_str};

/// How far a hinge stands out from the doorway's centre line: past the wall's outside face and
/// half a Leaf's thickness, so a shut Leaf lies flush against the face.
const HINGE_OUT: f32 = 0.23;
/// How far a hinge stands from the doorway's centre along the wall: half the doorway.
const HINGE_ALONG: f32 = 1.2;
/// How far out of the doorway's centre the node that joins its Door's edge to its Rest's stands:
/// clear of a shut Leaf.
const NODE_OUT: f32 = 0.45;
/// The most Wings a Map has.
const MOST_WINGS: usize = 8;
/// How long a stage can be set to last.
const MOST_SECS: f32 = 100_000.0;
/// How near a Door's middle is to the doorway placed for it.
const NEAR: f32 = 0.1;

/// Where one Quarantine Door stands.
pub(super) struct Doorway {
    pub at: Vec3,
    pub out: Vec2,
    pub outside: ZoneId,
    pub inside: ZoneId,
}

/// What the file's Quarantine comes to.
pub(super) struct Quarantined {
    pub shifting: &'static [Piece],
    pub quarantine: Option<Isolation>,
    pub doorways: Vec<Doorway>,
}

fn leaf(hinge: Vec3) -> Leaf {
    let (width, height, thick) = QUARANTINE_LEAF_SIZE;
    Leaf { hinge, size: Vec3::new(width, height, thick), offset: Vec3::new(width / 2.0, height / 2.0, 0.0), motion: Motion::Hinge }
}

/// Where a hinge stands: `side` (-1 or 1) of the doorway's centre `at` along the wall, out past
/// the wall's face the way `out` looks.
fn hinge(at: Vec3, out: Vec2, side: f32) -> Vec3 {
    let (along_x, along_z) = if out.x == 0.0 { (1.0, 0.0) } else { (0.0, 1.0) };
    Vec3::new(at.x + side * along_x * HINGE_ALONG + out.x * HINGE_OUT, at.y, at.z + side * along_z * HINGE_ALONG + out.y * HINGE_OUT)
}

/// The yaws of the two Leaves, the lower hinge's first, when Sealed and when Open. Both swing
/// through the outside, a half turn between the Rests.
fn rests(out: Vec2) -> ([f32; 2], [f32; 2]) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let sealed = if out.x == 0.0 { [0.0, PI] } else { [-FRAC_PI_2, FRAC_PI_2] };
    // The turn is a half one up from Sealed if a quarter turn up stands the lower Leaf out.
    let middle = sealed[0] + FRAC_PI_2;
    let up = (middle.cos() - out.x).abs() < SAME && (-middle.sin() - out.y).abs() < SAME;
    let half = if up { PI } else { -PI };
    (sealed, [sealed[0] + half, sealed[1] - half])
}

/// The middle of `door`'s gap, on the floor.
fn doorway(door: &BuiltDoor) -> Vec3 {
    let middle = door.run.point(door.cut.middle(), 0.0);
    Vec3::new(middle.x, door.cut.bottom, middle.y)
}

impl Resolve<'_> {
    /// The stages' times: each of the four as the file sets it, or as it stands.
    fn quarantine_times(&mut self, numbers: &[(String, f32)]) -> QuarantineTimes {
        let usual = QuarantineTimes::DEFAULT;
        let keys = [("all_clear_secs", usual.all_clear_secs), ("warning_secs", usual.warning_secs), ("sealed_secs", usual.sealed_secs), ("release_secs", usual.release_secs)];
        for (i, (key, value)) in numbers.iter().enumerate() {
            if !keys.iter().any(|(known, _)| known == key) || numbers[..i].iter().any(|(other, _)| other == key) {
                self.refuse(format!("the quarantine mechanic can't be set {key:?}, or not twice"));
            }
            if !(0.0..=MOST_SECS).contains(value) {
                self.refuse(format!("the quarantine mechanic's {key:?} is {value}"));
            }
        }
        let [all_clear_secs, warning_secs, sealed_secs, release_secs] = keys.map(|(key, usual)| numbers.iter().find(|(set, _)| set == key).map_or(usual, |&(_, value)| value));
        QuarantineTimes { all_clear_secs, warning_secs, sealed_secs, release_secs }
    }

    pub(super) fn quarantine(&mut self, geometry: &Geometry) -> Quarantined {
        let none = Quarantined { shifting: &[], quarantine: None, doorways: Vec::new() };
        let Some(mechanic) = self.map.mechanics.quarantine.as_ref() else { return none };
        let times = self.quarantine_times(&mechanic.numbers);
        let parts = &mechanic.parts;
        if parts.is_empty() || parts.len() % 2 != 0 || parts.len() > 2 * MOST_WINGS || mechanic.names.len() != parts.len() / 2 {
            self.refuse("the quarantine mechanic needs two doorways, and a name, for each Wing");
            return none;
        }
        let mut doorways = Vec::new();
        for (n, part) in parts.iter().enumerate() {
            let (at, front) = (Vec3::from(part.at), facing(part.yaw));
            let out = Vec2::new(front.x, front.z);
            if (out.x.abs() + out.y.abs() - 1.0).abs() > SAME || (out.x != 0.0 && out.y != 0.0) {
                self.refuse(format!("Quarantine doorway {n} doesn't look out along x or z"));
                return none;
            }
            let Some(door) = geometry.doors.iter().find(|door| doorway(door).distance(at) < NEAR) else {
                self.refuse(format!("Quarantine doorway {n} is where no Door is"));
                return none;
            };
            let Some((outside, inside)) = door.joins.filter(|_| door.kind == DoorKind::Bought) else {
                self.refuse(format!("the Door at Quarantine doorway {n} must be bought and name the Zones outside and inside it"));
                return none;
            };
            doorways.push(Doorway { at, out, outside, inside });
        }
        let pieces: Vec<Piece> = doorways
            .iter()
            .enumerate()
            .map(|(n, doorway)| {
                let (sealed, open) = rests(doorway.out);
                let (outside, inside) = (doorway.outside, doorway.inside);
                Piece {
                    zone: outside,
                    leaves: leak(vec![leaf(hinge(doorway.at, doorway.out, -1.0)), leaf(hinge(doorway.at, doorway.out, 1.0))]),
                    rests: leak(vec![Rest { at: leak(open.to_vec()), joins: leak(vec![(outside, inside)]) }, Rest { at: leak(sealed.to_vec()), joins: &[] }]),
                    start: 0,
                    driver: Driver::Quarantine(WingId((n / 2) as u8)),
                    door: Some((outside, inside)),
                }
            })
            .collect();
        let wings: Vec<Wing> = doorways.chunks(2).zip(&mechanic.names).map(|(pair, name)| Wing { name: leak_str(name), zones: leak(pair.iter().map(|doorway| doorway.inside).collect()) }).collect();
        Quarantined { shifting: leak(pieces), quarantine: Some(Isolation { wings: leak(wings), times }), doorways }
    }

    /// Whether `door` is the gate Door of a Quarantine Door.
    pub(super) fn is_gate(&self, door: &BuiltDoor) -> bool {
        let at = doorway(door);
        self.map.mechanics.quarantine.as_ref().is_some_and(|mechanic| mechanic.parts.iter().any(|part| Vec3::from(part.at).distance(at) < NEAR))
    }
}

/// `graph` with each Quarantine Door's edge split: from the outside, the Door, to a node in the
/// doorway, and from it the Door's Rest 0 (Open) on to the inside.
pub(super) fn with_rests(graph: &PathGraph, doorways: &[Doorway]) -> PathGraph {
    let mut out = graph.clone();
    for (n, doorway) in doorways.iter().enumerate() {
        let gate = Gate::Door(doorway.outside, doorway.inside);
        let Some(found) = out.edges.iter().position(|edge| edge.gate == gate) else { continue };
        let Edge { from, to, .. } = out.edges[found];
        let (outside, inside) = if out.nodes[from].zone == Some(doorway.outside) { (from, to) } else { (to, from) };
        let at = doorway.at + Vec3::new(doorway.out.x, 0.0, doorway.out.y) * NODE_OUT;
        out.nodes.push(Node { name: "", at, zone: Some(doorway.outside), vent: false });
        let middle = out.nodes.len() - 1;
        out.edges[found] = Edge { from: outside, to: middle, gate };
        out.edges.push(Edge { from: middle, to: inside, gate: Gate::Rest(PieceId(n as u8), 0) });
    }
    out
}

//! The Archive's machines, Buyables and dressing, as its data.

use bevy::prelude::*;


use crate::maps::map::{Layout, Prop, ProbeSpec, ENCYCLOPEDIAS, MARBLE_BUST, READING_LAMP, SCHOOL_CHAIR, PropKind};
use crate::maps::map::garnish::{Garnished, candles};
use crate::tuning::*;
use std::f32::consts::FRAC_PI_2;


use super::zones;

/// How far a candle lectern's flanking pair stands each side of its middle, and how far back from its front edge.
const LECTERN_CANDLE: Vec3 = Vec3::new(0.26, 0.0, -0.2);
/// How far a chair is tucked in from the edge of its table's box, to the near side of its seat.
const CHAIR_TUCK: f32 = 0.02;
/// A reading table's length: the issue desk is longer and has no chairs, lamps or books of its own.
pub(crate) const READING_TABLE_MAX: f32 = 5.0;

/// What dresses `prop`: nothing for most. A reading table (a Table in the Reading Room shorter than the issue desk) has four chairs
/// tucked in, two a side, two reading lamps with their light pools and a set of encyclopedias; a plinth (a Pillar in the Catalogue Hall
/// or Reading Room) carries a bust, which faces the way the Prop's `turn` says.
pub(super) fn garnish(prop: &Prop) -> Vec<Garnished> {
    let top = prop.at + Vec3::Y * prop.size.y;
    match (prop.zone, prop.kind) {
        (zones::READING_ROOM, PropKind::Table) if prop.size.x < READING_TABLE_MAX => {
            let mut out = Vec::new();
            // Chairs: two to a long side, facing the table (the unit's front is +z), inside the table's box.
            let off = prop.size.z / 2.0 - SCHOOL_CHAIR.1.z / 2.0 - CHAIR_TUCK;
            for side in [-1.0_f32, 1.0] {
                for x in [-1.0_f32, 1.0] {
                    let at = prop.at + Vec3::new(x * prop.size.x * 0.22, 0.0, side * off);
                    out.push(Garnished::Model { path: SCHOOL_CHAIR.0, at, yaw: if side < 0.0 { 0.0 } else { std::f32::consts::PI } });
                }
            }
            // A lamp at each end of the table top, with its pool, and a set of encyclopedias between them.
            for x in [-1.0_f32, 1.0] {
                let at = top + Vec3::new(x * prop.size.x * 0.34, 0.0, 0.0);
                out.push(Garnished::Model { path: READING_LAMP.0, at, yaw: 0.0 });
                out.push(Garnished::Pool { at });
            }
            out.push(Garnished::Model { path: ENCYCLOPEDIAS.0, at: top + Vec3::new(0.0, 0.0, 0.12), yaw: 0.0 });
            out
        }
        (zones::CATALOGUE_HALL | zones::READING_ROOM, PropKind::Pillar) => {
            vec![Garnished::Model { path: MARBLE_BUST.0, at: top, yaw: f32::from(prop.turn) * FRAC_PI_2 }]
        }
        // The Theatre's lectern (the projector is wider): a candle cluster at each end of its back ledge, a hair under its top.
        (zones::LECTURE_THEATRE, PropKind::Table) if prop.size.x < 0.8 => {
            let yaw = f32::from(prop.turn) * FRAC_PI_2;
            let turn = Quat::from_rotation_y(yaw);
            [-1.0_f32, 1.0].into_iter().flat_map(|side| candles(top - Vec3::Y * 0.04 + turn * (LECTERN_CANDLE * Vec3::new(side, 0.0, 1.0)), yaw)).collect()
        }
        // The Undercroft's deed-box racks, the Strong Room's deed-box stacks (by Pack-a-Punch's plinth) and its display case: one cluster on
        // top of each.
        (zones::UNDERCROFT | zones::STRONG_ROOM, PropKind::Crate) | (zones::STRONG_ROOM, PropKind::Case) => candles(top, f32::from(prop.turn) * FRAC_PI_2),
        _ => Vec::new(),
    }
}


/// The light probe under the Reading Room's lantern.
pub(super) fn lantern() -> ProbeSpec {
    let (lo, hi, colour) = super::daylight::lantern_probe();
    ProbeSpec { zone: None, lo, hi, colour, brightness: INDOOR_PROBE_BRIGHTNESS * super::daylight::LANTERN_PROBE_FACTOR }
}

/// The daylight through the lantern, and the flood.
pub(super) fn scenery(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, layout: &'static Layout, _: Option<&AssetServer>) {
    super::daylight::spawn(commands, meshes, materials);
    super::flood::spawn(commands, meshes, materials, layout);
}

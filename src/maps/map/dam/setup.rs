//! The Dam's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Switchgear Room's south wall, at the foot of the dam.
    (Perk::Juggernog, Vec3::new(18.0, 0.0, -51.2), Vec3::Z),
    // The Spillway Gatehouse's north wall.
    (Perk::SpeedCola, Vec3::new(38.0, 2.0 * STOREY, 31.2), Vec3::NEG_Z),
    // The Tower Head's north wall.
    (Perk::DoubleTap, Vec3::new(-38.0, 2.0 * STOREY, 31.2), Vec3::NEG_Z),
    // The Crest Road's reservoir parapet, between the two cheap guns.
    (Perk::QuickRevive, Vec3::new(0.0, 2.0 * STOREY, 29.2), Vec3::NEG_Z),
];

/// The doorways down from the Gate Shaft into the Intake Gallery and from the Spillway
/// Gallery onto the Spillway Stair, a storey up, and from the Turbine Hall out to the
/// Drainage Gallery: one in each Section.
const TRAPS: &[TrapSpot] = &[
    ((zones::GATE_SHAFT, zones::INTAKE_GALLERY), Vec3::new(-41.0, STOREY, 2.0), -38.8),
    ((zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR), Vec3::new(41.0, STOREY, -32.0), 38.8),
    ((zones::TURBINE_HALL, zones::DRAINAGE_GALLERY), Vec3::new(0.0, 0.0, -56.0), 2.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Tower Head's west wall, beside its window.
    (EquipmentWall::Frags, zones::TOWER_HEAD, Vec3::new(-45.8, 2.0 * STOREY + 1.5, 30.0), Vec3::X),
    // In the Spillway Gallery, on its south wall.
    (EquipmentWall::Claymore, zones::SPILLWAY_GALLERY, Vec3::new(30.0, STOREY + 1.5, -3.8), Vec3::Z),
    // On the Control Room's north wall, beside the mimic panel.
    (EquipmentWall::BowieKnife, zones::CONTROL_ROOM, Vec3::new(-7.5, STOREY + 1.5, 7.8), Vec3::NEG_Z),
];

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // Up on the Control Room's dais from its south end.
    pack_a_punch: Vec3::new(0.0, STOREY + 0.45, -0.8),
    power_switch: None,
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

//! The Quarry's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Crusher Shed's back wall, against the terrace above.
    (Perk::Juggernog, Vec3::new(-15.0, STOREY, 15.2), Vec3::NEG_Z),
    // The Winding House's south wall, beside the Door up from the Rail Yard.
    (Perk::SpeedCola, Vec3::new(8.0, 2.0 * STOREY, 16.8), Vec3::Z),
    // The Offices' north wall.
    (Perk::DoubleTap, Vec3::new(-5.0, 2.0 * STOREY, 27.2), Vec3::NEG_Z),
    // The Pump House's east wall.
    (Perk::QuickRevive, Vec3::new(7.2, 0.0, -25.0), Vec3::NEG_X),
];

/// The Pump House's Door out to the pit floor.
const TRAPS: &[TrapSpot] = &[
    ((zones::PUMP_HOUSE, zones::QUARRY_FLOOR), Vec3::new(0.0, 0.0, -20.0), 2.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the face of the terrace, across the pit floor from the Pump House.
    (EquipmentWall::Frags, zones::QUARRY_FLOOR, Vec3::new(-1.0, 1.5, 1.8), Vec3::NEG_Z),
    // On the Crusher Shed's back wall.
    (EquipmentWall::Claymore, zones::CRUSHER_SHED, Vec3::new(-5.0, STOREY + 1.5, 15.8), Vec3::NEG_Z),
    // Up on the Headframe's deck, on its east wall.
    (EquipmentWall::BowieKnife, zones::HEADFRAME, Vec3::new(5.8, 3.0 * STOREY + 1.5, 38.0), Vec3::NEG_X),
];

/// On the Offices' south wall, at hand height: the top of the climb but the Headframe.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(-10.0, 2.0 * STOREY + 1.3, 16.4), Vec3::Z);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // Along the Headframe's deck from just behind its front rail.
    pack_a_punch: Vec3::new(2.0, 3.0 * STOREY, 35.2),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

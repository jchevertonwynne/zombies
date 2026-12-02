//! The Sanatorium's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Boiler House's south wall, on the Power route.
    (Perk::Juggernog, Vec3::new(-66.0, 0.0, -13.2), Vec3::Z),
    // The Refectory's south wall, west of the Garden Court's Door.
    (Perk::SpeedCola, Vec3::new(-14.0, 0.0, 42.8), Vec3::Z),
    // The Bath Hall's east wall, inside the East Wing.
    (Perk::DoubleTap, Vec3::new(49.2, 0.0, 27.0), Vec3::NEG_X),
    // The Entrance Hall's north wall.
    (Perk::QuickRevive, Vec3::new(5.0, 0.0, 13.2), Vec3::NEG_Z),
];

/// The Hall's front doors, the West Corridor's way into the Garden Court and the Court's way
/// into the Refectory, all in walls along x.
const TRAPS: &[TrapSpot] = &[
    ((zones::ENTRANCE_HALL, zones::FORECOURT), Vec3::new(0.0, 0.0, 0.0), -2.2),
    ((zones::WEST_CORRIDOR, zones::GARDEN_COURT), Vec3::new(-18.0, 0.0, 14.0), -15.8),
    ((zones::GARDEN_COURT, zones::REFECTORY), Vec3::new(0.0, 0.0, 42.0), 2.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Forecourt's lodge wall, west of the front doors.
    (EquipmentWall::Frags, zones::FORECOURT, Vec3::new(-30.0, 1.5, -0.2), Vec3::NEG_Z),
    // On the Garden Court's south wall, by the bandstand.
    (EquipmentWall::Claymore, zones::GARDEN_COURT, Vec3::new(0.0, 1.5, 14.2), Vec3::Z),
    // On the Mortuary's east wall.
    (EquipmentWall::BowieKnife, zones::MORTUARY, Vec3::new(71.8, 1.5, 8.0), Vec3::NEG_X),
];

/// On the Boiler House's north wall, at hand height, on the boiler front.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(-66.0, 1.3, 13.6), Vec3::NEG_Z);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // On the Operating Theatre's floor from its south end, where the operating table stood.
    pack_a_punch: Vec3::new(22.0, STOREY, 46.0),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

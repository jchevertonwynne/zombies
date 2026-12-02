//! The Village's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Schoolhouse's back wall, east of the Market.
    (Perk::Juggernog, Vec3::new(37.5, 0.0, 21.2), Vec3::NEG_Z),
    // The Smithy's back wall, west of the Market.
    (Perk::SpeedCola, Vec3::new(-37.0, 0.0, 21.2), Vec3::NEG_Z),
    // The front of the mausoleum, out in the Graveyard.
    (Perk::DoubleTap, Vec3::new(56.0, 0.0, 39.9), Vec3::NEG_Z),
    // The Inn's back wall.
    (Perk::QuickRevive, Vec3::new(5.0, 0.0, 21.2), Vec3::NEG_Z),
];

/// The Doors off the High Street into the Smithy and the Schoolhouse, the cut-throughs to
/// the lanes nearest the Market.
const TRAPS: &[TrapSpot] = &[
    ((zones::WEST_END, zones::SMITHY), Vec3::new(-32.0, 0.0, 6.0), -29.8),
    ((zones::EAST_END, zones::SCHOOLHOUSE), Vec3::new(32.0, 0.0, 6.0), 34.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Market's south wall, behind the cross.
    (EquipmentWall::Frags, zones::MARKET, Vec3::new(0.0, 1.5, -21.8), Vec3::Z),
    // On the Mill's front wall, beside the Door in from the street.
    (EquipmentWall::Claymore, zones::MILL, Vec3::new(-67.0, 1.5, 6.2), Vec3::Z),
    // On the back of the mausoleum.
    (EquipmentWall::BowieKnife, zones::GRAVEYARD, Vec3::new(56.0, 1.5, 45.7), Vec3::Z),
];

/// On the Mill's west wall, at the far end of the village from Pack-a-Punch.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(-71.6, 1.3, 19.0), Vec3::X);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // Along the Church's chancel from its south end.
    pack_a_punch: Vec3::new(69.0, 0.45, 9.0),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

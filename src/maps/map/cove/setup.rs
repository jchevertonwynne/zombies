//! The Cove's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Piazza's north wall, the town hall's front.
    (Perk::Juggernog, Vec3::new(-17.0, 2.0 * STOREY, 39.2), Vec3::NEG_Z),
    // The Taverna's north wall.
    (Perk::SpeedCola, Vec3::new(14.0, STOREY, 19.2), Vec3::NEG_Z),
    // The Keeper's Cottage's west wall.
    (Perk::DoubleTap, Vec3::new(-11.2, 3.0 * STOREY, 58.5), Vec3::X),
    // The Strand's sea wall, between the two cheap guns.
    (Perk::QuickRevive, Vec3::new(-1.0, 0.0, -13.2), Vec3::Z),
];

/// The foot of the Chapel Stair, the Long Stair and the Cliff Stair: each Door has a landing
/// before its stairs begin, where the switches are.
const TRAPS: &[TrapSpot] = &[
    ((zones::WASHHOUSE, zones::CHAPEL), Vec3::new(-50.0, STOREY, 24.0), -47.8),
    ((zones::FISH_MARKET, zones::PIAZZA), Vec3::new(-12.0, STOREY, 24.0), -9.8),
    ((zones::UPPER_LANE, zones::BATTERY), Vec3::new(12.0, 2.0 * STOREY, 44.0), 14.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Fish Market's east wall, beside the Door to the Taverna.
    (EquipmentWall::Frags, zones::FISH_MARKET, Vec3::new(5.8, STOREY + 1.5, 19.0), Vec3::NEG_X),
    // On the Battery's east wall, behind the guns.
    (EquipmentWall::Claymore, zones::BATTERY, Vec3::new(33.8, 3.0 * STOREY + 1.5, 58.0), Vec3::NEG_X),
    // On the Chapel's east wall.
    (EquipmentWall::BowieKnife, zones::CHAPEL, Vec3::new(-30.2, 2.0 * STOREY + 1.5, 27.0), Vec3::NEG_X),
];

/// On the Lighthouse's south wall, at hand height, at the foot of its stairs.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(-48.0, 3.0 * STOREY + 1.3, 44.4), Vec3::Z);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // On the Sea Cave's rock shelf from its south end.
    pack_a_punch: Vec3::new(-50.25, 0.6, -10.3),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

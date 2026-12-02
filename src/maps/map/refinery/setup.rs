//! The Refinery's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Rack Walk's south end wall, on the Power route.
    (Perk::Juggernog, Vec3::new(0.0, STOREY, 20.8), Vec3::Z),
    // The Fitting Shop's south wall.
    (Perk::SpeedCola, Vec3::new(50.0, 0.0, 0.8), Vec3::Z),
    // The Substation's north blast wall.
    (Perk::DoubleTap, Vec3::new(40.0, 0.0, 89.2), Vec3::NEG_Z),
    // The Gatehouse's south blast wall, between the two cheap guns.
    (Perk::QuickRevive, Vec3::new(0.0, 0.0, 0.8), Vec3::Z),
];

/// The inner gate (D3) from the Gatehouse to the Rack Road, the Rack Road's door to the Column Yard (D9) and the Compressor House's to the
/// Substation (D10), all in fire walls along x. None is at a Blaze, and a Valve is not a Trap.
const TRAPS: &[TrapSpot] = &[
    ((zones::GATEHOUSE, zones::RACK_ROAD), Vec3::new(-10.5, 0.0, 20.0), -8.3),
    ((zones::RACK_ROAD, zones::COLUMN_YARD), Vec3::new(11.5, 0.0, 60.0), 13.7),
    ((zones::COMPRESSOR_HOUSE, zones::SUBSTATION), Vec3::new(40.0, 0.0, 60.0), 42.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Fitting Shop's east wall.
    (EquipmentWall::Frags, zones::FITTING_SHOP, Vec3::new(59.8, 1.5, 6.0), Vec3::NEG_X),
    // On the Girder Ring's west cage wall (a narrow catwalk).
    (EquipmentWall::Claymore, zones::TANK_WALK, Vec3::new(-57.8, STOREY + 1.5, 36.0), Vec3::X),
    // On the Flare Yard's north blast wall.
    (EquipmentWall::BowieKnife, zones::FLARE_YARD, Vec3::new(-38.0, 1.5, 89.8), Vec3::NEG_Z),
];

/// On the Control House's east wall, at hand height, on the main board.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(55.6, STOREY + 1.3, 80.0), Vec3::NEG_X);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // On the Tower Deck against the north side of the cracking column.
    pack_a_punch: Vec3::new(0.0, 2.0 * STOREY, 79.6),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

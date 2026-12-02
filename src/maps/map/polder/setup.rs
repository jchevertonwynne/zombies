//! The Polder's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Herring Quay's front on the dyke, on the cheap way to the Power.
    (Perk::Juggernog, Vec3::new(-8.0, 0.0, 47.2), Vec3::NEG_Z),
    // The Warehouse's north wall.
    (Perk::SpeedCola, Vec3::new(-38.0, 0.0, 23.2), Vec3::NEG_Z),
    // The Shipyard's west wall, on the east axis.
    (Perk::DoubleTap, Vec3::new(34.8, 0.0, 20.0), Vec3::X),
    // The Square's south wall, between the two cheap guns.
    (Perk::QuickRevive, Vec3::new(5.0, 0.0, -39.2), Vec3::Z),
];

/// The Square's way into the Almshouse Court, the foot of the Dyke Steps and the foot of
/// the Coal Stair, all in walls along x.
const TRAPS: &[TrapSpot] = &[
    ((zones::TOWN_SQUARE, zones::ALMSHOUSE_COURT), Vec3::new(-6.0, 0.0, -40.0), -3.8),
    ((zones::HERRING_QUAY, zones::DYKE_ROAD), Vec3::new(-20.0, 0.0, 48.0), -17.8),
    ((zones::COAL_YARD, zones::PUMPING_STATION), Vec3::new(68.0, 0.0, 48.0), 70.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Cheese Market's east wall.
    (EquipmentWall::Frags, zones::CHEESE_MARKET, Vec3::new(53.8, 1.5, -20.0), Vec3::NEG_X),
    // On the Dyke Road's west end wall.
    (EquipmentWall::Claymore, zones::DYKE_ROAD, Vec3::new(-79.8, STOREY + 1.5, 54.0), Vec3::X),
    // On the Windmill's west wall.
    (EquipmentWall::BowieKnife, zones::WINDMILL, Vec3::new(-79.8, 1.5, 40.0), Vec3::X),
];

/// On the Pumping Station's seaward wall, at hand height, by the beam engine.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(62.0, STOREY + 1.3, 59.6), Vec3::NEG_Z);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // On the Sluice House's winch platform from its south end.
    pack_a_punch: Vec3::new(0.0, 0.6, 7.8),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

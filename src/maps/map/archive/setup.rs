//! The Archive's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Bindery's south wall, beside D4, on the Power route.
    (Perk::Juggernog, Vec3::new(30.0, STOREY, 24.8), Vec3::Z),
    // The Reading Room's west wall.
    (Perk::SpeedCola, Vec3::new(-19.2, 2.0 * STOREY, 17.0), Vec3::X),
    // The Undercroft's east wall, off the flood.
    (Perk::DoubleTap, Vec3::new(-0.8, 0.0, 28.0), Vec3::NEG_X),
    // The Catalogue Hall's east wall.
    (Perk::QuickRevive, Vec3::new(19.2, 2.0 * STOREY, 7.0), Vec3::NEG_X),
];

/// The Theatre's dais to the Bindery on the Power route (D4), the Flooded Cellar to the Undercroft (D10) and the vault door into the
/// Strong Room (PD), all in walls along x. None is at a Range, because a Range is never a Trap.
const TRAPS: &[TrapSpot] = &[
    ((zones::LECTURE_THEATRE, zones::BINDERY), Vec3::new(26.0, STOREY, 24.0), 28.2),
    ((zones::FLOODED_CELLAR, zones::UNDERCROFT), Vec3::new(-10.0, 0.0, 20.0), -7.8),
    ((zones::FLOODED_CELLAR, zones::STRONG_ROOM), Vec3::new(10.0, 0.0, 20.0), 12.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Lecture Theatre's east wall, at the dais.
    (EquipmentWall::Frags, zones::LECTURE_THEATRE, Vec3::new(35.8, STOREY + 1.5, 19.6), Vec3::NEG_X),
    // On the New Stacks' north wall, beside RC's Aisle mouth, which plays well with slamming the stacks.
    (EquipmentWall::Claymore, zones::NEW_STACKS, Vec3::new(16.5, STOREY + 1.5, 19.8), Vec3::NEG_Z),
    // On the Undercroft's north wall.
    (EquipmentWall::BowieKnife, zones::UNDERCROFT, Vec3::new(-10.0, 1.5, 35.8), Vec3::NEG_Z),
];

/// On the Pump Room's east wall, at hand height, on the pump engine's control panel.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(35.6, 1.3, 12.0), Vec3::NEG_X);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // On the Strong Room's reading plinth against its south wall, west of the vault door.
    pack_a_punch: Vec3::new(4.0, 0.0, 21.0),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

//! The Greybox's machines and Buyables, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::teleporter::TeleporterPlacement;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // West Hall's outer wall.
    (Perk::Juggernog, Vec3::new(-25.2, 0.0, 10.0), Vec3::X),
    // The Dining Room's south wall, west of the Passage Door.
    (Perk::SpeedCola, Vec3::new(-23.0, 0.0, -25.2), Vec3::Z),
    // The Power Room's south wall, east of the Tunnel Door.
    (Perk::DoubleTap, Vec3::new(24.0, 0.0, -25.2), Vec3::Z),
    // The Start Room's north wall, away from its Spawn Points.
    (Perk::QuickRevive, Vec3::new(11.5, 0.0, 25.2), Vec3::NEG_Z),
];

/// The Traps.
const TRAPS: &[TrapSpot] = &[
    ((zones::WEST_HALL, zones::DINING_ROOM), Vec3::new(-20.0, 0.0, -14.0), -17.8),
    ((zones::EAST_HALL, zones::POWER_ROOM), Vec3::new(20.0, 0.0, -14.0), 17.8),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Dining Room's north wall, east of the Yard Door.
    (EquipmentWall::Frags, zones::DINING_ROOM, Vec3::new(-3.0, 1.5, -14.2), Vec3::NEG_Z),
    // On the Power Room's north wall, the far side of the Yard's AK-74u.
    (EquipmentWall::Claymore, zones::POWER_ROOM, Vec3::new(6.0, 1.5, -14.2), Vec3::NEG_Z),
    // On the West Hall wall along the Balcony, a storey up, between the window and the ramp.
    (EquipmentWall::BowieKnife, zones::BALCONY, Vec3::new(-13.8, 5.5, -8.0), Vec3::X),
];

/// The Power Switch: on the Power Room's east wall, at hand height over the control platform it's
/// thrown from.
pub(crate) const SWITCH_AT: Vec3 = Vec3::new(25.6, super::CONTROL_PLATFORM.height + 1.3, -20.0);
pub(crate) const SWITCH_FACING: Vec3 = Vec3::NEG_X;

/// The Pads' centres on the floor, in `PadId` order: the far corners of the south wing, a long walk
/// from the Mainframe and each other.
const PADS: [Vec3; 2] = [Vec3::new(-28.0, 0.0, -44.5), Vec3::new(28.0, 0.0, -44.5)];
/// The Mainframe's centre on the floor, against the Start Room's north wall, facing into the room.
pub(crate) const MAINFRAME_AT: Vec3 = Vec3::new(-10.5, 0.0, 25.4);
const MAINFRAME_FACING: Vec3 = Vec3::NEG_Z;
/// Where the Player lands, in front of the Mainframe.
pub(crate) const ARRIVAL_AT: Vec3 = Vec3::new(-10.5, 0.0, 23.0);
/// Teleporter hounds land in a ring round this point, which keeps the whole ring in the Start Room.
pub(crate) const HOUNDS_AROUND: Vec3 = Vec3::new(-8.0, 0.0, 20.0);
/// The holding space's floor centre: a sealed black box far outside the Map.
pub(crate) const HOLDING_AT: Vec3 = Vec3::new(0.0, 0.0, 300.0);

pub(crate) const TELEPORTER: TeleporterPlacement = TeleporterPlacement {
    pads: PADS,
    mainframe_at: MAINFRAME_AT,
    mainframe_facing: MAINFRAME_FACING,
    arrival_at: ARRIVAL_AT,
    arrival_zone: zones::START_ROOM,
    hounds_around: HOUNDS_AROUND,
    holding_at: HOLDING_AT,
};

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // Out of the Gazebo's Door.
    pack_a_punch: Vec3::new(5.0, 0.0, -9.2),
    power_switch: Some((SWITCH_AT, SWITCH_FACING)),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: Some(&TELEPORTER),
};

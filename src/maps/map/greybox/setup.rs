//! The Greybox's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::teleporter::TeleporterPlacement;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{boxed, Dressing, MaterialSet, Palette, paints, wears, PropKind, PropVariant, BARREL_01, BARREL_03, BOOKSHELF, CABINET, DRAWER, METAL_RACK, OFFICE_DESK, PAINTED_TABLE, WINE_BARREL, WOODEN_TABLE};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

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

/// Workbenches, racks and counters are steel in the Workshop.
const WORKSHOP_PROPS: &[(PropKind, &[PropVariant])] = &[
    (PropKind::Table, &[boxed(Material::RustyMetal02)]),
    (PropKind::Shelf, &[METAL_RACK]),
    (PropKind::Counter, &[boxed(Material::RustyMetal02)]),
];

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // An entrance hall: dark oak, ochre plaster, oxblood skirting, warm lamps.
    (zones::START_ROOM, paints((0.3, 0.19, 0.12), (0.62, 0.5, 0.3), (0.42, 0.11, 0.09), (1.0, 0.78, 0.5))),
    // A library: slate floor, sage-green walls, cream trim.
    (zones::WEST_HALL, paints((0.2, 0.22, 0.26), (0.34, 0.45, 0.34), (0.76, 0.71, 0.56), (1.0, 0.86, 0.62))),
    // A timber walkway with iron rails, under the moon.
    (zones::BALCONY, paints((0.42, 0.32, 0.21), (0.27, 0.3, 0.27), (0.12, 0.13, 0.14), (0.75, 0.82, 1.0))),
    // A chapel: blue-grey flags, pale stone, deep blue trim, candlelight.
    (zones::EAST_HALL, paints((0.29, 0.31, 0.36), (0.63, 0.61, 0.55), (0.15, 0.21, 0.42), (1.0, 0.72, 0.42))),
    // Parquet, burgundy walls and gilt.
    (zones::DINING_ROOM, paints((0.37, 0.24, 0.14), (0.47, 0.16, 0.18), (0.74, 0.57, 0.22), (1.0, 0.8, 0.52))),
    // Oil-stained concrete, battleship grey, hazard yellow, cold light.
    (zones::POWER_ROOM, paints((0.16, 0.16, 0.17), (0.38, 0.42, 0.48), (0.86, 0.68, 0.1), (0.78, 0.9, 1.0))),
    // Grass and dirt between brick walls with stone copings, under the moon.
    (zones::YARD, paints((0.19, 0.24, 0.13), (0.45, 0.27, 0.19), (0.56, 0.54, 0.48), (0.7, 0.8, 1.0))),
    // Flagstones and sooty brick.
    (zones::PASSAGE, paints((0.31, 0.29, 0.26), (0.33, 0.2, 0.15), (0.14, 0.12, 0.11), (1.0, 0.64, 0.34))),
    // Bare concrete, tan board walls, safety orange.
    (zones::WORKSHOP, paints((0.33, 0.32, 0.3), (0.55, 0.45, 0.31), (0.82, 0.4, 0.1), (1.0, 0.84, 0.58))),
    // Dusty boards, whitewash, olive drab.
    (zones::STOREROOM, paints((0.29, 0.25, 0.19), (0.66, 0.66, 0.6), (0.31, 0.35, 0.19), (0.95, 0.9, 0.76))),
    // Steel plate, teal walls, red trim, sodium light.
    (zones::GENERATOR_ROOM, paints((0.24, 0.26, 0.28), (0.17, 0.35, 0.33), (0.62, 0.13, 0.11), (1.0, 0.6, 0.26))),
    // Wet concrete, blue-grey walls, green pipework, a sickly light.
    (zones::TUNNEL, paints((0.17, 0.18, 0.19), (0.29, 0.33, 0.38), (0.25, 0.55, 0.3), (0.82, 0.92, 1.0))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // Ruined: bare dark boards and plaster coming off the lath, streaked with damp.
        (zones::START_ROOM, wears(DarkWoodenPlanks, DamagedPlaster, Some(Leaks), &[(PropKind::Counter, &[DRAWER])])),
        // Tiled: chequered tiles under damp, mossy plaster.
        (zones::WEST_HALL, wears(FloorTiles06, WornMossyPlasterwall, Some(Leaks), &[(PropKind::Table, &[PAINTED_TABLE]), (PropKind::Shelf, &[BOOKSHELF, CABINET])])),
        // Peeling: diagonal parquet, cracked red paint.
        (zones::DINING_ROOM, wears(DiagonalParquet, PeelingPaintedWall, Some(Leaks), &[(PropKind::Table, &[PAINTED_TABLE, WOODEN_TABLE])])),
        // Brick underfoot and either side.
        (zones::PASSAGE, wears(WornBrickFloor, BrickWall001, None, &[])),
        // Rusty tin: concrete with oil on it, and corrugated iron.
        (zones::WORKSHOP, wears(ConcreteFloor02, RustyCorrugatedIron, Some(OilStains), WORKSHOP_PROPS)),
        // Cobbled: mossy cobbles (the sunken garden too), and the house's plastered stone outer faces.
        (zones::YARD, wears(MossyCobblestone, PlasteredStoneWall, None, &[(PropKind::Barrel, &[WINE_BARREL])])),
        // The Greybox's far side. East Hall is a chapel: mosaic under pale sandstone blocks, damp
        // coming through. The Power Room is steel plate over oily hangar concrete, to set it off
        // from the chapel and the Dining Room beside it. The Tunnel is wet, mossy poured concrete.
        (zones::EAST_HALL, wears(OldMosaicFloor, WhiteSandstoneBricks03, Some(Leaks), &[])),
        (zones::POWER_ROOM, wears(HangarConcreteFloor, BlueMetalPlate, Some(OilStains), &[(PropKind::Barrel, &[BARREL_03])])),
        (zones::TUNNEL, wears(WornConcreteFloor, ConcreteMoss, Some(Leaks), &[])),
        // The south wing, Workshop (tin) to Storeroom (whitewash on boards) to Generator Room (steel
        // plate under rusted green panels).
        (zones::STOREROOM, wears(WeatheredPlanks, WhitePlasterRough01, None, &[(PropKind::Shelf, &[CABINET, METAL_RACK])])),
        (zones::GENERATOR_ROOM, wears(MetalPlate02, GreenMetalRust, None, &[(PropKind::Table, &[OFFICE_DESK]), (PropKind::Barrel, &[BARREL_03, BARREL_01])])),
        // The Balcony: boards under broken render, open to the night.
        (zones::BALCONY, wears(WeatheredPlanks, BrokenWall, None, &[])),
    ]
};

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    ..Dressing::PLAIN
};

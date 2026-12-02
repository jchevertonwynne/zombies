//! The Quarry's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, BARREL_01, BARREL_03, METAL_RACK};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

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

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // Red brick, slate flags, pale stone dressings.
    (zones::PUMP_HOUSE, paints((0.25, 0.27, 0.3), (0.55, 0.3, 0.24), (0.82, 0.78, 0.66), (1.0, 0.82, 0.55))),
    // Pale grit under raw grey rock faces.
    (zones::QUARRY_FLOOR, paints((0.48, 0.44, 0.36), (0.42, 0.41, 0.4), (0.3, 0.26, 0.22), (0.72, 0.8, 1.0))),
    // Rusty ballast and soot-black timber.
    (zones::RAIL_YARD, paints((0.3, 0.22, 0.16), (0.16, 0.14, 0.13), (0.55, 0.3, 0.14), (0.75, 0.82, 1.0))),
    // Corrugated iron, rust-red, with stone dust on everything.
    (zones::CRUSHER_SHED, paints((0.55, 0.53, 0.5), (0.5, 0.24, 0.16), (0.86, 0.84, 0.78), (1.0, 0.86, 0.6))),
    // Polished brass and black-and-cream tiles in an engine house.
    (zones::WINDING_HOUSE, paints((0.16, 0.15, 0.14), (0.76, 0.7, 0.55), (0.62, 0.47, 0.16), (1.0, 0.75, 0.45))),
    // Brown linoleum, duck-egg blue walls, dark varnished wood.
    (zones::OFFICES, paints((0.33, 0.24, 0.17), (0.48, 0.64, 0.66), (0.22, 0.13, 0.08), (0.95, 0.92, 0.78))),
    // Black steel deck and red-oxide girders against the sky.
    (zones::HEADFRAME, paints((0.09, 0.09, 0.1), (0.5, 0.16, 0.12), (0.84, 0.82, 0.76), (0.7, 0.78, 1.0))),
    // Trodden clay between ochre rock walls shored with pale timber, by lantern light.
    (zones::INCLINE, paints((0.28, 0.2, 0.14), (0.58, 0.42, 0.22), (0.86, 0.74, 0.52), (1.0, 0.68, 0.38))),
    // Oily concrete, green-painted corrugated sheeting, hazard yellow, cold floodlight.
    (zones::LOADING_DOCK, paints((0.4, 0.4, 0.38), (0.2, 0.36, 0.26), (0.9, 0.76, 0.12), (0.82, 0.92, 1.0))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Quarry, pit to headframe: raw rock over pale grit, ballast under soot-black timber,
        // corrugated iron and brass tile in the sheds, the offices' parquet, clay-grey rock cutting.
        (zones::PUMP_HOUSE, wears(CrackedConcrete, BrickWall001, Some(Leaks), &[])),
        (zones::QUARRY_FLOOR, wears(GravelGround01, DarkRock, None, &[(PropKind::Barrel, &[BARREL_03, BARREL_01])])),
        (zones::RAIL_YARD, wears(GrayRocks, BlackPaintedPlanks, None, &[])),
        (zones::CRUSHER_SHED, wears(HangarConcreteFloor, RustyCorrugatedIron, Some(OilStains), &[(PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Shelf, &[METAL_RACK])])),
        (zones::WINDING_HOUSE, wears(CheckeredPavementTiles, ConcreteTileFacade, None, &[])),
        (zones::OFFICES, wears(DiagonalParquet, PeelingPaintedWall, Some(Leaks), &[])),
        (zones::HEADFRAME, wears(MetalPlate02, BlueMetalPlate, None, &[])),
        (zones::INCLINE, wears(WeatheredPlanks, RockWall08, None, &[(PropKind::Barrel, &[BARREL_03, BARREL_01])])),
        (zones::LOADING_DOCK, wears(WornConcreteFloor, GreenMetalRust, Some(OilStains), &[])),
    ]
};

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    ..Dressing::PLAIN
};

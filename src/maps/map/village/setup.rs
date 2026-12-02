//! The Village's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, BARREL_01, DRAWER, PAINTED_TABLE, WINE_BARREL, WOODEN_TABLE};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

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

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // Wide dark boards, plaster gone the colour of pipe smoke, oak beams, a fire's glow.
    (zones::INN, paints((0.24, 0.16, 0.1), (0.7, 0.56, 0.4), (0.2, 0.12, 0.07), (1.0, 0.7, 0.4))),
    // Cobbles between cream-rendered, black-beamed house fronts, under gas lamps.
    (zones::MARKET, paints((0.36, 0.34, 0.32), (0.82, 0.74, 0.56), (0.14, 0.11, 0.09), (1.0, 0.78, 0.5))),
    // A rutted road between ochre house fronts with brick dressings.
    (zones::WEST_END, paints((0.27, 0.22, 0.16), (0.72, 0.58, 0.26), (0.5, 0.2, 0.14), (1.0, 0.9, 0.74))),
    // A rutted road between dusty pink house fronts with white dressings.
    (zones::EAST_END, paints((0.3, 0.27, 0.22), (0.72, 0.5, 0.5), (0.92, 0.9, 0.84), (1.0, 0.9, 0.76))),
    // A grassy track between flint walls with pale copings, under the moon.
    (zones::BACK_LANE, paints((0.24, 0.3, 0.14), (0.3, 0.31, 0.36), (0.62, 0.6, 0.52), (1.0, 0.78, 0.5))),
    // A cart track between old brick walls.
    (zones::MILL_LANE, paints((0.32, 0.26, 0.18), (0.42, 0.3, 0.22), (0.7, 0.68, 0.6), (1.0, 0.88, 0.7))),
    // Gravel between clipped yew hedges.
    (zones::CHURCH_LANE, paints((0.42, 0.4, 0.36), (0.14, 0.24, 0.15), (0.6, 0.58, 0.5), (1.0, 0.78, 0.5))),
    // Worn flags, limewashed boards, tarred timber, by lantern.
    (zones::MILL, paints((0.4, 0.38, 0.33), (0.6, 0.55, 0.44), (0.36, 0.24, 0.13), (1.0, 0.8, 0.55))),
    // Beaten earth and soot-black stone, lit orange by the forge.
    (zones::SMITHY, paints((0.1, 0.09, 0.09), (0.24, 0.24, 0.27), (0.85, 0.38, 0.08), (1.0, 0.55, 0.25))),
    // Terracotta tiles, flour-white walls, blue-grey woodwork.
    (zones::BAKERY, paints((0.5, 0.28, 0.18), (0.85, 0.82, 0.74), (0.3, 0.36, 0.46), (1.0, 0.85, 0.6))),
    // Pine boards, pale green walls, a blackboard-dark dado.
    (zones::SCHOOLHOUSE, paints((0.52, 0.4, 0.26), (0.6, 0.7, 0.58), (0.12, 0.18, 0.14), (0.95, 0.95, 0.85))),
    // Stone flags, pale limestone, altar-cloth red, candlelight.
    (zones::CHURCH, paints((0.45, 0.45, 0.48), (0.78, 0.76, 0.7), (0.5, 0.08, 0.1), (0.96, 0.88, 0.78))),
    // Long grass inside dry-stone walls, under the moon.
    (zones::ORCHARD, paints((0.16, 0.22, 0.1), (0.5, 0.47, 0.4), (0.3, 0.22, 0.14), (1.0, 0.78, 0.5))),
    // Dark churchyard grass inside lichened grey walls, under a cold moon.
    (zones::GRAVEYARD, paints((0.12, 0.17, 0.11), (0.52, 0.5, 0.56), (0.2, 0.2, 0.24), (1.0, 0.78, 0.5))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Village, in families that change from street to street: cobbles in the Market,
        // rutted mud in the Ends (between rendered fronts, the beams being trim), grass and flint
        // in the Back Lane, brick along the Mill Lane, hedges along the Church Lane; dark boards in
        // the Inn, flags in the Church, grass over the Orchard and the Graveyard.
        (zones::INN, wears(DarkWoodenPlanks, WeatheredPlanks, None, &[(PropKind::Counter, &[DRAWER])])),
        (zones::MARKET, wears(MossyCobblestone, PlasteredStoneWall, None, &[])),
        (zones::WEST_END, wears(MuddyTracks, DamagedPlaster, None, &[(PropKind::Barrel, &[BARREL_01, WINE_BARREL])])),
        (zones::EAST_END, wears(MuddyTracks, PeelingPaintedWall, None, &[(PropKind::Barrel, &[BARREL_01, WINE_BARREL])])),
        (zones::BACK_LANE, wears(LeafyGrass, RockWall05, None, &[(PropKind::Barrel, &[WINE_BARREL])])),
        (zones::MILL_LANE, wears(MuddyTracks, BrickWall001, None, &[])),
        (zones::CHURCH_LANE, wears(MossyCobblestone, LeafyGrass, None, &[(PropKind::Barrel, &[WINE_BARREL])])),
        (zones::MILL, wears(ConcreteFloor02, WornMossyPlasterwall, Some(Leaks), &[])),
        (zones::SMITHY, wears(DamagedConcreteFloor03, RockWall08, None, &[])),
        (zones::BAKERY, wears(WornBrickFloor, PlasteredStoneWall, None, &[(PropKind::Table, &[PAINTED_TABLE, WOODEN_TABLE])])),
        (zones::SCHOOLHOUSE, wears(DiagonalParquet, DamagedPlaster, None, &[(PropKind::Table, &[WOODEN_TABLE])])),
        (zones::CHURCH, wears(SlateFloor02, RockWall08, Some(Leaks), &[])),
        (zones::ORCHARD, wears(LeafyGrass, RockWall05, None, &[])),
        (zones::GRAVEYARD, wears(GrassGround, RockWall08, None, &[])),
    ]
};

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    ..Dressing::PLAIN
};

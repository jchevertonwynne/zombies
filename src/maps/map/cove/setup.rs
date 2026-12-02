//! The Cove's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, DRAWER, WOODEN_TABLE};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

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

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // Sun-bleached sand and shell under the cave's wet grey rock, a green tide line.
    (zones::SEA_CAVE, paints((0.52, 0.47, 0.38), (0.24, 0.27, 0.3), (0.15, 0.42, 0.4), (0.55, 0.85, 0.95))),
    // Grey pebbles against the tarred planks of the fishermen's huts.
    (zones::SHINGLE, paints((0.4, 0.4, 0.4), (0.3, 0.22, 0.16), (0.8, 0.78, 0.7), (0.7, 0.82, 1.0))),
    // Pale sand under a whitewashed sea wall, with a blue band.
    (zones::STRAND, paints((0.75, 0.67, 0.5), (0.9, 0.88, 0.82), (0.16, 0.38, 0.62), (0.8, 0.88, 1.0))),
    // Weathered boards, red-ochre planking, rope-pale trim.
    (zones::BOATHOUSE, paints((0.28, 0.33, 0.4), (0.74, 0.8, 0.82), (0.78, 0.45, 0.2), (1.0, 0.82, 0.55))),
    // Wet flags, sea-green plaster and white limewash.
    (zones::WASHHOUSE, paints((0.34, 0.4, 0.4), (0.5, 0.66, 0.55), (0.88, 0.9, 0.86), (0.9, 1.0, 0.9))),
    // Worn cobbles between rose-pink house fronts.
    (zones::LOWER_LANE, paints((0.43, 0.38, 0.34), (0.82, 0.55, 0.5), (0.35, 0.2, 0.18), (1.0, 0.78, 0.55))),
    // Marble slabs and ice-wet stone under a slate-blue loggia.
    (zones::FISH_MARKET, paints((0.6, 0.62, 0.64), (0.4, 0.5, 0.64), (0.85, 0.85, 0.8), (0.85, 0.92, 1.0))),
    // Terracotta tiles, mustard walls, dark vine-green trim.
    (zones::TAVERNA, paints((0.6, 0.35, 0.22), (0.86, 0.68, 0.28), (0.2, 0.3, 0.16), (1.0, 0.72, 0.4))),
    // Cold stone flags, honey limestone, oxblood trim, candles.
    (zones::CHAPEL, paints((0.4, 0.4, 0.42), (0.62, 0.6, 0.7), (0.4, 0.1, 0.12), (1.0, 0.75, 0.45))),
    // Pale paving round the fountain, sun-baked ochre frontages.
    (zones::PIAZZA, paints((0.7, 0.66, 0.58), (0.84, 0.64, 0.38), (0.5, 0.25, 0.15), (1.0, 0.82, 0.55))),
    // Packed earth between lilac-grey house fronts.
    (zones::UPPER_LANE, paints((0.5, 0.42, 0.34), (0.62, 0.58, 0.7), (0.9, 0.88, 0.8), (1.0, 0.8, 0.55))),
    // Polished boards, apricot plaster, teal shutters.
    (zones::PENSIONE, paints((0.46, 0.32, 0.2), (0.92, 0.72, 0.55), (0.14, 0.46, 0.46), (1.0, 0.85, 0.6))),
    // White-painted concrete tower with a red band, a cold lamp.
    (zones::LIGHTHOUSE, paints((0.38, 0.38, 0.4), (0.94, 0.94, 0.92), (0.8, 0.12, 0.1), (0.9, 0.95, 1.0))),
    // Short wind-flattened grass and grey flags between pale stone walls.
    (zones::LIGHTHOUSE_YARD, paints((0.26, 0.32, 0.2), (0.7, 0.72, 0.7), (0.35, 0.35, 0.38), (0.75, 0.85, 1.0))),
    // Scrubbed boards and slate-green walls, brass trim.
    (zones::KEEPERS_COTTAGE, paints((0.4, 0.3, 0.2), (0.34, 0.5, 0.48), (0.7, 0.55, 0.2), (1.0, 0.78, 0.5))),
    // Dark flags, pale sandstone ramparts and black iron.
    (zones::BATTERY, paints((0.3, 0.3, 0.33), (0.28, 0.26, 0.42), (0.86, 0.82, 0.7), (0.8, 0.88, 1.0))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Cove, a Mediterranean fishing town, in families that change from Zone to Zone: sand,
        // shingle and cave rock on the Shore; weathered timber in the Boathouse; whitewash and ochre
        // render over cobbles and terracotta in the town; whitewashed towers and grey headland stone.
        (zones::STRAND, wears(CoastSand04, PlasteredStoneWall, None, &[])),
        (zones::SEA_CAVE, wears(RockWall08, RockWall08, Some(Leaks), &[])),
        (zones::SHINGLE, wears(SandyGravel02, WornMossyPlasterwall, None, &[])),
        (zones::BOATHOUSE, wears(WeatheredPlanks, WeatheredPlanks, None, &[])),
        (zones::WASHHOUSE, wears(MossyCobblestone, WhiteStucco, Some(Leaks), &[])),
        (zones::LOWER_LANE, wears(CobblestoneFloor02, WhiteStucco, None, &[])),
        (zones::FISH_MARKET, wears(WornBrickFloor, PlasteredStoneWall, None, &[(PropKind::Counter, &[DRAWER])])),
        (zones::TAVERNA, wears(TerracottaFloorTiles, YellowStoneWall, None, &[(PropKind::Table, &[WOODEN_TABLE])])),
        (zones::CHAPEL, wears(FloorTiles06, RockWall08, Some(Leaks), &[])),
        (zones::PIAZZA, wears(MossyCobblestone, YellowStoneWall, None, &[])),
        (zones::UPPER_LANE, wears(CobblestoneFloor02, PlasteredStoneWall, None, &[])),
        (zones::PENSIONE, wears(DiagonalParquet, YellowStoneWall, None, &[])),
        (zones::LIGHTHOUSE, wears(OldMosaicFloor, WhiteStucco, Some(Leaks), &[])),
        (zones::LIGHTHOUSE_YARD, wears(SandyGravel02, RockWall08, None, &[])),
        (zones::KEEPERS_COTTAGE, wears(DarkWoodenPlanks, WhiteStucco, None, &[(PropKind::Table, &[WOODEN_TABLE])])),
        (zones::BATTERY, wears(CobblestoneFloor02, RockWall08, None, &[])),
    ]
};

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    ..Dressing::PLAIN
};

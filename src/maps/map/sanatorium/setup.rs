//! The Sanatorium's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, AMBULANCE, BARREL_01, BARREL_03, BATH_TUB, BOILER_BOX, COAL_BOX, COT, DAY_BED, DRAWER, DRAWER_CABINET, DRESSING_TROLLEY, FABRIC_BOX, GURNEY, LOCKER_BANK, MORTUARY_SLAB, OLD_BED, PAINTED_TABLE, PIANO_BOX, PLANK_BOX, PLATE_BOX, ROCKING_HORSE, STEEL_SHELVES, STONE_BOX, TOOL_CART, WET_FLOOR_SIGN, WHEELCHAIR};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

use crate::audio::ambience::{BedRule, Soundscape};
use crate::audio::cues::Cue;

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Boiler House's south wall, on the Power route.
    (Perk::Juggernog, Vec3::new(-66.0, 0.0, -13.2), Vec3::Z),
    // The Refectory's south wall, west of the Garden Court's Door.
    (Perk::SpeedCola, Vec3::new(-14.0, 0.0, 42.8), Vec3::Z),
    // The Bath Hall's east wall, inside the East Wing.
    (Perk::DoubleTap, Vec3::new(49.2, 0.0, 27.0), Vec3::NEG_X),
    // The Entrance Hall's north wall.
    (Perk::QuickRevive, Vec3::new(5.0, 0.0, 13.2), Vec3::NEG_Z),
];

/// The Hall's front doors, the West Corridor's way into the Garden Court and the Court's way
/// into the Refectory, all in walls along x.
const TRAPS: &[TrapSpot] = &[
    ((zones::ENTRANCE_HALL, zones::FORECOURT), Vec3::new(0.0, 0.0, 0.0), -2.2),
    ((zones::WEST_CORRIDOR, zones::GARDEN_COURT), Vec3::new(-18.0, 0.0, 14.0), -15.8),
    ((zones::GARDEN_COURT, zones::REFECTORY), Vec3::new(0.0, 0.0, 42.0), 2.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Forecourt's lodge wall, west of the front doors.
    (EquipmentWall::Frags, zones::FORECOURT, Vec3::new(-30.0, 1.5, -0.2), Vec3::NEG_Z),
    // On the Garden Court's south wall, by the bandstand.
    (EquipmentWall::Claymore, zones::GARDEN_COURT, Vec3::new(0.0, 1.5, 14.2), Vec3::Z),
    // On the Mortuary's east wall.
    (EquipmentWall::BowieKnife, zones::MORTUARY, Vec3::new(71.8, 1.5, 8.0), Vec3::NEG_X),
];

/// On the Boiler House's north wall, at hand height, on the boiler front.
const POWER_SWITCH: (Vec3, Vec3) = (Vec3::new(-66.0, 1.3, 13.6), Vec3::NEG_Z);

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // On the Operating Theatre's floor from its south end, where the operating table stood.
    pack_a_punch: Vec3::new(22.0, STOREY, 46.0),
    power_switch: Some(POWER_SWITCH),
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // The Sanatorium: ward green in the west half, tile gone green-grey in the east, strip-lit.
    // Buff mosaic, plaster, dark wood trim, a warm-white lamp.
    (zones::ENTRANCE_HALL, paints((0.46, 0.4, 0.3), (0.9, 0.86, 0.74), (0.3, 0.2, 0.12), (0.95, 0.93, 0.85))),
    // Gravel and weathered render under the fog.
    (zones::FORECOURT, paints((0.5, 0.46, 0.36), (0.5, 0.6, 0.8), (0.2, 0.22, 0.2), (0.75, 0.85, 0.8))),
    // Green linoleum and hospital-green gloss paint.
    (zones::WEST_CORRIDOR, paints((0.4, 0.5, 0.34), (0.4, 0.66, 0.5), (0.9, 0.92, 0.85), (0.82, 0.95, 0.88))),
    // Dirty tile and stained white wall tile.
    (zones::EAST_CORRIDOR, paints((0.55, 0.58, 0.54), (0.78, 0.84, 0.8), (0.2, 0.35, 0.3), (0.82, 0.95, 0.88))),
    // Lawn, and the pale mossy render of the wards round it.
    (zones::GARDEN_COURT, paints((0.2, 0.32, 0.1), (0.45, 0.62, 0.45), (0.85, 0.85, 0.8), (0.8, 0.9, 0.8))),
    // Dining tiles under tan plaster.
    (zones::REFECTORY, paints((0.5, 0.52, 0.45), (0.6, 0.52, 0.4), (0.25, 0.3, 0.22), (0.88, 0.95, 0.85))),
    // Black iron floor, sooty red brick, caged amber light.
    (zones::BOILER_HOUSE, paints((0.1, 0.08, 0.12), (0.62, 0.22, 0.12), (0.8, 0.45, 0.1), (1.0, 0.66, 0.34))),
    // Cold slab and broken white tile.
    (zones::MORTUARY, paints((0.45, 0.5, 0.52), (0.86, 0.9, 0.92), (0.15, 0.25, 0.3), (0.75, 0.9, 1.0))),
    // Parquet and mossy green plaster.
    (zones::LONG_WARD, paints((0.42, 0.3, 0.18), (0.3, 0.64, 0.34), (0.85, 0.85, 0.78), (0.82, 0.95, 0.88))),
    // Dark boards and faded wallpaper.
    (zones::DAY_ROOM, paints((0.25, 0.18, 0.34), (0.6, 0.46, 0.64), (0.88, 0.82, 0.6), (0.82, 0.95, 0.88))),
    // Blue mosaic and blue broken tile.
    (zones::BATH_HALL, paints((0.2, 0.4, 0.5), (0.46, 0.62, 0.78), (0.9, 0.92, 0.95), (0.82, 0.95, 0.88))),
    // Pale worn tile under long white wall tiles.
    (zones::TREATMENT_ROOM, paints((0.62, 0.66, 0.6), (0.9, 0.92, 0.88), (0.45, 0.15, 0.12), (0.82, 0.95, 0.88))),
    // Linoleum and peeling cream paint.
    (zones::UPPER_LANDING, paints((0.3, 0.46, 0.4), (0.76, 0.82, 0.62), (0.2, 0.25, 0.22), (0.82, 0.95, 0.88))),
    // Slate floor, white tile, blood-red trim, a cold lamp.
    (zones::OPERATING_THEATRE, paints((0.25, 0.3, 0.34), (0.92, 0.94, 0.96), (0.6, 0.1, 0.1), (0.9, 0.97, 1.0))),
    // Asphalt and moss-streaked concrete.
    (zones::SUN_ROOF, paints((0.12, 0.13, 0.16), (0.36, 0.54, 0.4), (0.9, 0.9, 0.86), (0.8, 0.9, 0.8))),
    // Grey concrete and small green tile.
    (zones::ISOLATION_WARD, paints((0.5, 0.5, 0.52), (0.3, 0.55, 0.5), (0.85, 0.88, 0.85), (0.82, 0.95, 0.88))),
    // Pine boards and warm nursery wallpaper.
    (zones::CHILDRENS_WARD, paints((0.6, 0.45, 0.28), (0.9, 0.72, 0.5), (0.3, 0.4, 0.6), (0.95, 0.9, 0.75))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Sanatorium: the west half ward green (green gloss paint, linoleum, wood), the east half
        // white tile gone green-grey, each Zone differing from its joined neighbours in the family of
        // its floor or wall.
        (zones::ENTRANCE_HALL, wears(OldMosaicFloor, WhiteSandstoneBricks03, Some(Leaks), &[(PropKind::Counter, &[DRAWER]), (PropKind::Trolley, &[WHEELCHAIR])])),
        (zones::FORECOURT, wears(GravelGround01, PlasteredStoneWall, None, &[(PropKind::Pillar, &[STONE_BOX]), (PropKind::Machine, &[AMBULANCE])])),
        (zones::WEST_CORRIDOR, wears(OldLinoleumFlooring01, PaintedPlaster003, None, &[(PropKind::Trolley, &[WHEELCHAIR, DRESSING_TROLLEY]), (PropKind::Sign, &[WET_FLOOR_SIGN])])),
        (zones::EAST_CORRIDOR, wears(DirtyTiles, LongWhiteTiles, None, &[(PropKind::Trolley, &[WHEELCHAIR, DRESSING_TROLLEY]), (PropKind::Sign, &[WET_FLOOR_SIGN])])),
        (zones::GARDEN_COURT, wears(LeafyGrass, WornMossyPlasterwall, None, &[(PropKind::Pillar, &[PLANK_BOX])])),
        (zones::REFECTORY, wears(FloorTiles06, DamagedPlaster, Some(Leaks), &[(PropKind::Table, &[PAINTED_TABLE])])),
        (zones::BOILER_HOUSE, wears(HangarConcreteFloor, BrickWall001, Some(OilStains), &[(PropKind::Machine, &[BOILER_BOX]), (PropKind::Rubble, &[COAL_BOX]), (PropKind::Barrel, &[BARREL_03, BARREL_01]), (PropKind::Trolley, &[TOOL_CART])])),
        (zones::MORTUARY, wears(SmoothConcreteFloor, Tiles133D, Some(Leaks), &[(PropKind::Bed, &[MORTUARY_SLAB]), (PropKind::Locker, &[DRAWER_CABINET, LOCKER_BANK])])),
        (zones::LONG_WARD, wears(SmoothConcreteFloor, WornMossyPlasterwall, Some(Leaks), &[(PropKind::Bed, &[OLD_BED]), (PropKind::Shelf, &[FABRIC_BOX])])),
        (zones::DAY_ROOM, wears(DarkWoodenPlanks, DecrepitWallpaper, Some(Leaks), &[(PropKind::Bed, &[DAY_BED]), (PropKind::Bench, &[FABRIC_BOX]), (PropKind::Counter, &[PIANO_BOX])])),
        (zones::BATH_HALL, wears(WornConcreteFloor, Tiles132D, Some(Leaks), &[(PropKind::Tub, &[BATH_TUB])])),
        (zones::TREATMENT_ROOM, wears(WornTileFloor, LongWhiteTiles, None, &[(PropKind::Machine, &[PLATE_BOX]), (PropKind::Bed, &[GURNEY])])),
        (zones::UPPER_LANDING, wears(DiagonalParquet, PeelingPaintedWall, None, &[(PropKind::Shelf, &[STEEL_SHELVES]), (PropKind::Trolley, &[WHEELCHAIR])])),
        (zones::OPERATING_THEATRE, wears(OldMosaicFloor, Tiles133D, None, &[(PropKind::Trolley, &[DRESSING_TROLLEY])])),
        (zones::SUN_ROOF, wears(AsphaltFloor, ConcreteMoss, None, &[(PropKind::Bed, &[OLD_BED]), (PropKind::Shelf, &[FABRIC_BOX])])),
        (zones::ISOLATION_WARD, wears(SmoothConcreteFloor, Tiles053, Some(Leaks), &[(PropKind::Bed, &[OLD_BED]), (PropKind::Shelf, &[FABRIC_BOX])])),
        (zones::CHILDRENS_WARD, wears(WeatheredPlanks, DecrepitWallpaper, Some(Leaks), &[(PropKind::Bed, &[COT]), (PropKind::Bench, &[ROCKING_HORSE])])),
    ]
};

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    // Its trees are dead.
    bare_trees: true,
    steady_lamps: &[zones::OPERATING_THEATRE],
    ..Dressing::PLAIN
};

/// The corridors and wards, where a phantom trolley squeaks.
const WARDS: &[ZoneId] = &[zones::WEST_CORRIDOR, zones::EAST_CORRIDOR, zones::LONG_WARD, zones::ISOLATION_WARD, zones::CHILDRENS_WARD];

/// A room tone indoors and the wind out of doors; strip lights humming, the boilers, the electrotherapy machine and a trolley no one
/// pushes (#505 section 8).
pub(super) const SOUND: Soundscape = Soundscape {
    beds: &[(Cue::RoomTone, BedRule::Indoors), (Cue::FogWind, BedRule::Outdoors)],
    hums: true,
    boilers: Some(zones::BOILER_HOUSE),
    monitors: Some(zones::TREATMENT_ROOM),
    squeaks: WARDS,
    ..Soundscape::SILENT
};

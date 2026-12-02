//! The Polder's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, DRAWER, WINE_BARREL};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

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

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // Wet setts round the pump, between grey-brick frontages with white-painted sills.
    (zones::TOWN_SQUARE, paints((0.34, 0.34, 0.36), (0.42, 0.4, 0.42), (0.85, 0.84, 0.78), (1.0, 0.8, 0.52))),
    // Scrubbed boards, whitewash, black beams, lamp-yellow light.
    (zones::WEIGH_HOUSE, paints((0.38, 0.3, 0.22), (0.78, 0.76, 0.68), (0.12, 0.1, 0.09), (1.0, 0.82, 0.55))),
    // Tarred floorboards, dark red brick, copper-green trim.
    (zones::BREWERY, paints((0.1, 0.08, 0.14), (0.52, 0.14, 0.3), (0.3, 0.5, 0.42), (1.0, 0.72, 0.4))),
    // Flags under pale-blue shutters on cream render.
    (zones::CHEESE_MARKET, paints((0.45, 0.43, 0.4), (0.78, 0.74, 0.58), (0.3, 0.45, 0.6), (1.0, 0.82, 0.55))),
    // Moss between the setts, almshouse brick the colour of weak tea.
    (zones::ALMSHOUSE_COURT, paints((0.3, 0.34, 0.26), (0.5, 0.7, 0.34), (0.82, 0.8, 0.72), (1.0, 0.8, 0.5))),
    // Trodden clay round a limewashed mill, tarred timber sails.
    (zones::WINDMILL, paints((0.3, 0.2, 0.3), (0.72, 0.5, 0.78), (0.16, 0.12, 0.09), (1.0, 0.78, 0.5))),
    // Plank floor, sooty tiles and grey brick, hoist beams.
    (zones::WAREHOUSE, paints((0.3, 0.24, 0.18), (0.4, 0.38, 0.38), (0.2, 0.15, 0.1), (1.0, 0.78, 0.5))),
    // Wet quay stone and the keeper's tarred hut.
    (zones::LOCK_YARD, paints((0.22, 0.27, 0.32), (0.3, 0.36, 0.22), (0.7, 0.68, 0.6), (0.85, 0.9, 1.0))),
    // Black iron plate and green-painted sluice brick.
    (zones::SLUICE_HOUSE, paints((0.1, 0.13, 0.13), (0.16, 0.44, 0.4), (0.8, 0.7, 0.3), (0.8, 0.95, 1.0))),
    // Wet cobbles and tarred planking, a blue-grey tollhouse.
    (zones::TOLL_QUAY, paints((0.42, 0.3, 0.22), (0.7, 0.3, 0.5), (0.85, 0.82, 0.7), (1.0, 0.82, 0.58))),
    // Tarred timber stocks, rough brick sheds, wood shavings.
    (zones::SHIPYARD, paints((0.2, 0.2, 0.17), (0.58, 0.32, 0.12), (0.12, 0.1, 0.09), (1.0, 0.75, 0.45))),
    // Black coal dust and soot-dark brick.
    (zones::COAL_YARD, paints((0.17, 0.16, 0.12), (0.22, 0.42, 0.62), (0.62, 0.3, 0.14), (1.0, 0.68, 0.38))),
    // Fish-scaled quay stones against tarred smokehouse boards.
    (zones::HERRING_QUAY, paints((0.28, 0.33, 0.4), (0.27, 0.2, 0.14), (0.75, 0.74, 0.7), (1.0, 0.8, 0.52))),
    // Polished boards, bonded-store brick, brass.
    (zones::CUSTOMS_HOUSE, paints((0.4, 0.3, 0.2), (0.6, 0.32, 0.26), (0.78, 0.6, 0.22), (1.0, 0.85, 0.6))),
    // Dyke-top gravel between sandbag-grey parapets.
    (zones::DYKE_ROAD, paints((0.4, 0.36, 0.3), (0.72, 0.64, 0.76), (0.2, 0.2, 0.2), (0.85, 0.9, 1.0))),
    // Engine-room plate, white-glazed brick, brass and red.
    (zones::PUMPING_STATION, paints((0.2, 0.2, 0.25), (0.62, 0.84, 0.9), (0.62, 0.16, 0.12), (1.0, 0.88, 0.7))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Polder: stone setts, grey and red brick, tarred timber and whitewash, each Zone
        // differing from its neighbours by family.
        (zones::TOWN_SQUARE, wears(CobblestoneFloor06, DarkBrickWall, None, &[(PropKind::Counter, &[DRAWER])])),
        (zones::WEIGH_HOUSE, wears(DarkWoodenPlanks, BeigeWall001, None, &[])),
        (zones::BREWERY, wears(WornBrickFloor, CastleBrick02Red, None, &[])),
        (zones::CHEESE_MARKET, wears(MossyCobblestone, BeigeWall001, None, &[])),
        (zones::ALMSHOUSE_COURT, wears(MossyCobblestone, BrickWall001, None, &[])),
        (zones::WINDMILL, wears(WornBrickFloor, PlasteredStoneWall, None, &[])),
        (zones::WAREHOUSE, wears(WeatheredPlanks, BlackPaintedPlanks, Some(Leaks), &[])),
        (zones::LOCK_YARD, wears(WornConcreteFloor, BlackPaintedPlanks, None, &[(PropKind::Barrel, &[WINE_BARREL])])),
        (zones::SLUICE_HOUSE, wears(MetalPlate02, FloorTiles06, None, &[])),
        (zones::TOLL_QUAY, wears(DarkWoodenPlanks, BlackPaintedPlanks, None, &[])),
        (zones::SHIPYARD, wears(WeatheredPlanks, CastleBrick02Red, None, &[])),
        (zones::COAL_YARD, wears(AsphaltFloor, DarkBrickWall, None, &[])),
        (zones::HERRING_QUAY, wears(BlackPaintedPlanks, WeatheredPlanks, None, &[])),
        (zones::CUSTOMS_HOUSE, wears(DiagonalParquet, BrickWall001, None, &[])),
        (zones::DYKE_ROAD, wears(WornConcreteFloor, ConcreteBlockWall02, None, &[])),
        (zones::PUMPING_STATION, wears(HangarConcreteFloor, ConcreteTileFacade, Some(OilStains), &[])),
    ]
};

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    ..Dressing::PLAIN
};

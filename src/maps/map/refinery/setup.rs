//! The Refinery's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, Layout, BARREL_01, BARREL_03, CAGE_LADDER, COMPRESSOR, JERRYCAN, JERSEY_BARRIER, LOADING_ARM, METAL_RACK, OFFICE_DESK, PIPE_MANIFOLD, PIPE_RUN, PUMP_SET, TANKER, TRANSFORMER, UTILITY_BOX, WELDING_CART};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

use crate::audio::ambience::{BedRule, Soundscape};
use crate::audio::cues::Cue;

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

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // The Refinery, at night under sodium and flare light: dark ground, assorted steel and paint, hazard trim, a cold control house.
    (zones::GATEHOUSE, paints((0.11, 0.08, 0.17), (0.13, 0.31, 0.25), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28))),
    (zones::TANKER_DOCK, paints((0.17, 0.12, 0.15), (0.13, 0.12, 0.18), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28))),
    (zones::FITTING_SHOP, paints((0.08, 0.14, 0.06), (0.37, 0.41, 0.33), (0.85, 0.5, 0.1), (1.0, 0.8, 0.55))),
    (zones::TANK_FARM, paints((0.12, 0.22, 0.23), (0.16, 0.17, 0.19), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28))),
    (zones::RACK_ROAD, paints((0.15, 0.06, 0.15), (0.49, 0.45, 0.38), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28))),
    (zones::COMPRESSOR_HOUSE, paints((0.1, 0.12, 0.08), (0.41, 0.31, 0.41), (0.85, 0.5, 0.1), (1.0, 0.8, 0.55))),
    (zones::FLARE_YARD, paints((0.16, 0.22, 0.13), (0.47, 0.3, 0.31), (0.85, 0.5, 0.1), (1.0, 0.58, 0.25))),
    (zones::COLUMN_YARD, paints((0.19, 0.05, 0.16), (0.28, 0.11, 0.23), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28))),
    (zones::SUBSTATION, paints((0.06, 0.1, 0.18), (0.38, 0.37, 0.22), (0.85, 0.5, 0.1), (1.0, 0.62, 0.28))),
    (zones::RACK_WALK, paints((0.24, 0.1, 0.17), (0.22, 0.32, 0.26), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4))),
    (zones::TANK_WALK, paints((0.18, 0.23, 0.09), (0.11, 0.24, 0.27), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4))),
    (zones::PIPE_BRIDGE, paints((0.23, 0.11, 0.21), (0.19, 0.19, 0.4), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4))),
    (zones::CONTROL_HOUSE, paints((0.23, 0.09, 0.12), (0.43, 0.43, 0.27), (0.85, 0.5, 0.1), (0.85, 0.95, 1.0))),
    (zones::COLUMN_PLATFORM, paints((0.11, 0.1, 0.23), (0.35, 0.2, 0.39), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4))),
    (zones::TOWER_DECK, paints((0.22, 0.1, 0.09), (0.22, 0.38, 0.44), (0.85, 0.5, 0.1), (1.0, 0.72, 0.4))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Refinery (#510 §1): the blast wall is one rebar concrete all round, so the nine yards and sheds checkerboard across their Doors
        // by their floors (Concrete over Dirt over Concrete...) and the sheds by their walls (steel). The catwalk web is all steel, so there
        // joined Zones differ by material, not family. Oil on the yards' and Compressor House's floors, damp in the Tank Farm, soot where the
        // flare and the furnace burn.
        (zones::GATEHOUSE, wears(AsphaltFloor, RebarReinforcedConcrete, Some(OilStains), &[(PropKind::Sandbags, &[JERSEY_BARRIER]), (PropKind::Machine, &[UTILITY_BOX]), (PropKind::Barrel, &[BARREL_03, BARREL_01])])),
        (zones::TANKER_DOCK, wears(TarredGravel, RebarReinforcedConcrete, Some(OilStains), &[(PropKind::Vehicle, &[TANKER]), (PropKind::Machine, &[LOADING_ARM]), (PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Crate, &[JERRYCAN])])),
        (zones::FITTING_SHOP, wears(ConcreteFloor02, CorrugatedIron03, Some(OilStains), &[(PropKind::Machine, &[WELDING_CART, COMPRESSOR]), (PropKind::Shelf, &[METAL_RACK]), (PropKind::Table, &[OFFICE_DESK]), (PropKind::Crate, &[JERRYCAN])])),
        (zones::TANK_FARM, wears(CrackedConcrete, RebarReinforcedConcrete, Some(Leaks), &[(PropKind::Barrel, &[BARREL_03, BARREL_01]), (PropKind::Ladder, &[CAGE_LADDER]), (PropKind::Machine, &[UTILITY_BOX])])),
        (zones::RACK_ROAD, wears(TarredGravel, RebarReinforcedConcrete, Some(OilStains), &[(PropKind::Pipe, &[PIPE_MANIFOLD, PIPE_RUN]), (PropKind::Barrel, &[BARREL_03, BARREL_01]), (PropKind::Machine, &[UTILITY_BOX])])),
        (zones::COMPRESSOR_HOUSE, wears(MetalPlate, RustyCorrugatedIron, Some(OilStains), &[(PropKind::Machine, &[PUMP_SET]), (PropKind::Pipe, &[PIPE_MANIFOLD]), (PropKind::Shelf, &[METAL_RACK])])),
        (zones::FLARE_YARD, wears(BurnedGround01, RebarReinforcedConcrete, Some(Soot), &[(PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Sandbags, &[JERSEY_BARRIER]), (PropKind::Pipe, &[PIPE_MANIFOLD])])),
        (zones::COLUMN_YARD, wears(WornConcreteFloor, RebarReinforcedConcrete, Some(Soot), &[(PropKind::Pipe, &[PIPE_MANIFOLD]), (PropKind::Machine, &[UTILITY_BOX, COMPRESSOR]), (PropKind::Barrel, &[BARREL_03, BARREL_01])])),
        (zones::SUBSTATION, wears(GravelGround01, RebarReinforcedConcrete, None, &[(PropKind::Machine, &[TRANSFORMER, UTILITY_BOX])])),
        (zones::RACK_WALK, wears(MetalPlate, RustyMetal04, None, &[])),
        (zones::TANK_WALK, wears(MetalGrateRusty, RustyMetal02, None, &[])),
        (zones::PIPE_BRIDGE, wears(MetalGrateRusty, GreenMetalRust, None, &[])),
        (zones::COLUMN_PLATFORM, wears(MetalGrateRusty, RustyMetal04, None, &[(PropKind::Machine, &[UTILITY_BOX])])),
        (zones::TOWER_DECK, wears(MetalPlate, BlueMetalPlate, None, &[])),
        (zones::CONTROL_HOUSE, wears(PaintedConcrete, ContainerSide, None, &[(PropKind::Table, &[OFFICE_DESK]), (PropKind::Machine, &[UTILITY_BOX])])),
    ]
};

/// The Flare Line's and the Furnace Line's Blazes (`BLAZE_RECTS` in `refinery.rs`) and the heater's body (x 8..16, z 70..82).
const SOOT: &[(Vec2, Vec2)] = &[(Vec2::new(-34.0, 85.0), Vec2::new(-30.0, 90.0)), (Vec2::new(3.0, 74.0), Vec2::new(8.0, 78.0)), (Vec2::new(8.0, 70.0), Vec2::new(16.0, 82.0))];

/// The sky: the flare stack, its flame and plume, and the plant past the wall.
fn scenery(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, _: &'static Layout, assets: Option<&AssetServer>) {
    let sprites = super::sky::load_sprites(assets);
    super::sky::spawn(commands, meshes, materials, sprites);
}

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    // The sheds' walls and roofs are 3.6 m, not a storey: their roofs sit under the Pipe Bridge's deck.
    ground_roof: Some(super::FIRE_WALL),
    // The plant is dressed by hand (`refinery::plant`).
    hand_dressed: super::plant::dressed,
    soot: SOOT,
    // The Furnace burns under the Column Platform's grating.
    grated_fires: &[zones::COLUMN_YARD],
    scenery: Some(scenery),
    ..Dressing::PLAIN
};

/// The catwalk Zones a phantom groan sounds in.
const CATWALKS: &[ZoneId] = &[zones::RACK_WALK, zones::TANK_WALK, zones::PIPE_BRIDGE, zones::COLUMN_PLATFORM, zones::TOWER_DECK];

/// One hum under everything, the flare's roar, the Compressor House's pumps, the Control House's fans, and the steel and the pipes
/// complaining (#575).
pub(super) const SOUND: Soundscape = Soundscape {
    beds: &[(Cue::RefineryHum, BedRule::Everywhere)],
    pump_sets: Some(zones::COMPRESSOR_HOUSE),
    flares: &[super::sky::FLARE_LIGHT_AT],
    fans: Some(zones::CONTROL_HOUSE),
    groans: CATWALKS,
    // Off the pipe rack, along the Rack Road's middle.
    clanks: Some((zones::RACK_ROAD, &[23.0, 29.0, 35.0, 41.0, 47.0, 53.0])),
    ..Soundscape::SILENT
};

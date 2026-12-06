//! The Archive's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, Layout, Prop, ProbeSpec, BARREL_01, BARREL_03, BLOCK_COLUMN, BOOKSHELF, BOOK_PILE, BOOK_PRESS, BOOK_TROLLEY, BRICK_PIER, BUCKET, CARD_CATALOGUE, CHALKBOARD, DEED_BOXES, DINING_TABLE, DISPLAY_CASE, DRAWER, ENCYCLOPEDIAS, GLOBE, GOTHIC_CABINET, GRANDFATHER_CLOCK, GUILLOTINE, ISSUE_DESK, LECTERN, MARBLE_BUST, METAL_RACK, PANEL_BOX, PROJECTOR, PUMP_ENGINE, READING_LAMP, SAFE, SCHOOL_CHAIR, THEATRE_TIERS, WOODEN_LADDER, WOODEN_TABLE};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::map::door_look::DoorLook;
use crate::maps::map::garnish::{Garnished, candles};
use crate::tuning::*;
use std::f32::consts::FRAC_PI_2;
use crate::maps::zone::ZoneId;

use crate::audio::ambience::{BedRule, Soundscape};
use crate::audio::cues::Cue;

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

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // The Archive: a warm, dusty library going down to a flooded cellar.
    // Worn flagstone, oak card-catalogue drawers and brass pulls, a warm lamp.
    (zones::CATALOGUE_HALL, paints((0.35, 0.38, 0.23), (0.62, 0.43, 0.11), (0.82, 0.66, 0.30), (1.00, 0.80, 0.55))),
    // Herringbone parquet under sage-green panelling, brass and green-shaded lamps.
    (zones::READING_ROOM, paints((0.41, 0.20, 0.09), (0.23, 0.33, 0.22), (0.80, 0.72, 0.40), (1.00, 0.84, 0.60))),
    // Boards, parchment plaster and dark oak plan chests.
    (zones::MAP_ROOM, paints((0.54, 0.35, 0.27), (0.70, 0.64, 0.37), (0.30, 0.16, 0.10), (1.00, 0.82, 0.55))),
    // Dark raked boards, oak panelling and brass rails.
    (zones::LECTURE_THEATRE, paints((0.37, 0.11, 0.24), (0.39, 0.20, 0.11), (0.72, 0.62, 0.45), (1.00, 0.78, 0.50))),
    // Oak boards, oxblood brick and a lamp at the end of each lane.
    (zones::OLD_STACKS, paints((0.44, 0.20, 0.13), (0.34, 0.11, 0.07), (0.78, 0.70, 0.50), (1.00, 0.76, 0.50))),
    // Dark boards under pale plaster, cooled by the book-lift core.
    (zones::FOLIO_STACKS, paints((0.34, 0.18, 0.10), (0.55, 0.58, 0.46), (0.28, 0.20, 0.16), (1.00, 0.76, 0.50))),
    // Olive linoleum under claret brick.
    (zones::PERIODICAL_STACKS, paints((0.32, 0.40, 0.14), (0.47, 0.12, 0.21), (0.80, 0.72, 0.50), (1.00, 0.76, 0.50))),
    // The 1930s wing: pale concrete under cream plaster, a whiter lamp.
    (zones::NEW_STACKS, paints((0.51, 0.50, 0.51), (0.91, 0.87, 0.69), (0.28, 0.30, 0.32), (0.95, 0.88, 0.72))),
    // Brown boards, glue-stained plaster, black iron presses.
    (zones::BINDERY, paints((0.47, 0.25, 0.12), (0.61, 0.52, 0.32), (0.10, 0.10, 0.12), (1.00, 0.78, 0.50))),
    // Cold stone and damp stone, lit from below.
    (zones::WELL_STAIR, paints((0.37, 0.42, 0.41), (0.36, 0.30, 0.29), (0.68, 0.64, 0.56), (1.00, 0.66, 0.38))),
    // Black water over a teal bed, dark brick, a low amber bulb.
    (zones::FLOODED_CELLAR, paints((0.09, 0.21, 0.22), (0.15, 0.22, 0.34), (0.55, 0.52, 0.40), (1.00, 0.66, 0.38))),
    // Olive flags under sooty vault stone.
    (zones::UNDERCROFT, paints((0.30, 0.28, 0.14), (0.45, 0.51, 0.29), (0.15, 0.12, 0.10), (1.00, 0.66, 0.38))),
    // Steel-green floor, violet-grey vault steel and brass.
    (zones::STRONG_ROOM, paints((0.37, 0.37, 0.21), (0.32, 0.20, 0.40), (0.78, 0.62, 0.30), (1.00, 0.72, 0.45))),
    // Greasy plate under bottle-green brick and brass.
    (zones::PUMP_ROOM, paints((0.25, 0.26, 0.11), (0.27, 0.38, 0.21), (0.72, 0.50, 0.20), (1.00, 0.62, 0.32))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Archive (#515 §1): old wood, stone and plaster, each Zone differing from its joined neighbours in the family of its
        // floor or wall. Pages (loose sheets of Paper006) lie on the reading halls' and stack halls' floors, ink spills in the Bindery,
        // damp runs down the cellar's walls.
        (zones::CATALOGUE_HALL, wears(MonasteryStoneFloor, DarkPaneledWood, Some(Pages), &[(PropKind::Catalogue, &[CARD_CATALOGUE]), (PropKind::Shelf, &[GRANDFATHER_CLOCK]), (PropKind::Trolley, &[BOOK_TROLLEY]), (PropKind::Pillar, &[PANEL_BOX])])),
        (zones::READING_ROOM, wears(HerringboneParquet, DarkPaneledWood, Some(Pages), &[(PropKind::Table, &[DINING_TABLE, ISSUE_DESK]), (PropKind::Pillar, &[PANEL_BOX]), (PropKind::Case, &[DISPLAY_CASE]), (PropKind::Shelf, &[GRANDFATHER_CLOCK]), (PropKind::Ladder, &[WOODEN_LADDER])])),
        (zones::MAP_ROOM, wears(OldWoodenFloor02, WornPlasterWall, Some(Pages), &[(PropKind::Counter, &[DRAWER]), (PropKind::Globe, &[GLOBE]), (PropKind::Table, &[LECTERN]), (PropKind::Shelf, &[GOTHIC_CABINET, BOOKSHELF])])),
        (zones::LECTURE_THEATRE, wears(DarkWoodenPlanks, PlasteredStoneWall, Some(Pages), &[(PropKind::Bench, &[THEATRE_TIERS]), (PropKind::Table, &[LECTERN, PROJECTOR]), (PropKind::Sign, &[CHALKBOARD])])),
        (zones::OLD_STACKS, wears(OldWoodenFloor02, CastleBrick02Red, Some(Pages), &[(PropKind::Ladder, &[WOODEN_LADDER]), (PropKind::Trolley, &[BOOK_TROLLEY]), (PropKind::Crate, &[BOOK_PILE])])),
        // Slate, not the plan's diagonal parquet: the Map Room above has wood over the same plaster, and D3 joins them.
        (zones::FOLIO_STACKS, wears(SlateFloor02, WornPlasterWall, Some(Pages), &[(PropKind::Ladder, &[WOODEN_LADDER]), (PropKind::Trolley, &[BOOK_TROLLEY]), (PropKind::Crate, &[BOOK_PILE])])),
        (zones::PERIODICAL_STACKS, wears(OldWoodenFloor02, CastleBrick02Red, Some(Pages), &[(PropKind::Ladder, &[WOODEN_LADDER]), (PropKind::Trolley, &[BOOK_TROLLEY]), (PropKind::Crate, &[BOOK_PILE])])),
        (zones::NEW_STACKS, wears(SmoothConcreteFloor, WhitePlasterRough01, Some(Pages), &[(PropKind::Ladder, &[WOODEN_LADDER]), (PropKind::Trolley, &[BOOK_TROLLEY]), (PropKind::Crate, &[BOOK_PILE])])),
        (zones::BINDERY, wears(WornBrickFloor, DamagedPlaster, Some(OilStains), &[(PropKind::Machine, &[BOOK_PRESS, GUILLOTINE]), (PropKind::Bench, &[WOODEN_TABLE]), (PropKind::Shelf, &[METAL_RACK])])),
        (zones::WELL_STAIR, wears(MonasteryStoneFloor, MedievalBlocks05, Some(Leaks), &[(PropKind::Crate, &[BOOK_PILE])])),
        (zones::FLOODED_CELLAR, wears(WornBrickFloor, DarkBrickWall, Some(Leaks), &[(PropKind::Pillar, &[BRICK_PIER]), (PropKind::Barrel, &[BUCKET])])),
        (zones::UNDERCROFT, wears(SlateFloor02, MedievalBlocks05, Some(Leaks), &[(PropKind::Pillar, &[BLOCK_COLUMN]), (PropKind::Crate, &[DEED_BOXES])])),
        (zones::STRONG_ROOM, wears(SmoothConcreteFloor, MetalPlate02, None, &[(PropKind::Safe, &[SAFE]), (PropKind::Crate, &[DEED_BOXES]), (PropKind::Case, &[DISPLAY_CASE])])),
        (zones::PUMP_ROOM, wears(HangarConcreteFloor, BrickWall001, Some(OilStains), &[(PropKind::Machine, &[PUMP_ENGINE]), (PropKind::Barrel, &[BARREL_01, BARREL_03]), (PropKind::Shelf, &[METAL_RACK])])),
    ]
};

/// How far a candle lectern's flanking pair stands each side of its middle, and how far back from its front edge.
const LECTERN_CANDLE: Vec3 = Vec3::new(0.26, 0.0, -0.2);
/// How far a chair is tucked in from the edge of its table's box, to the near side of its seat.
const CHAIR_TUCK: f32 = 0.02;
/// A reading table's length: the issue desk is longer and has no chairs, lamps or books of its own.
pub(crate) const READING_TABLE_MAX: f32 = 5.0;

/// What dresses `prop`: nothing for most. A reading table (a Table in the Reading Room shorter than the issue desk) has four chairs
/// tucked in, two a side, two reading lamps with their light pools and a set of encyclopedias; a plinth (a Pillar in the Catalogue Hall
/// or Reading Room) carries a bust, which faces the way the Prop's `turn` says.
pub(super) fn garnish(prop: &Prop) -> Vec<Garnished> {
    let top = prop.at + Vec3::Y * prop.size.y;
    match (prop.zone, prop.kind) {
        (zones::READING_ROOM, PropKind::Table) if prop.size.x < READING_TABLE_MAX => {
            let mut out = Vec::new();
            // Chairs: two to a long side, facing the table (the unit's front is +z), inside the table's box.
            let off = prop.size.z / 2.0 - SCHOOL_CHAIR.1.z / 2.0 - CHAIR_TUCK;
            for side in [-1.0_f32, 1.0] {
                for x in [-1.0_f32, 1.0] {
                    let at = prop.at + Vec3::new(x * prop.size.x * 0.22, 0.0, side * off);
                    out.push(Garnished::Model { path: SCHOOL_CHAIR.0, at, yaw: if side < 0.0 { 0.0 } else { std::f32::consts::PI } });
                }
            }
            // A lamp at each end of the table top, with its pool, and a set of encyclopedias between them.
            for x in [-1.0_f32, 1.0] {
                let at = top + Vec3::new(x * prop.size.x * 0.34, 0.0, 0.0);
                out.push(Garnished::Model { path: READING_LAMP.0, at, yaw: 0.0 });
                out.push(Garnished::Pool { at });
            }
            out.push(Garnished::Model { path: ENCYCLOPEDIAS.0, at: top + Vec3::new(0.0, 0.0, 0.12), yaw: 0.0 });
            out
        }
        (zones::CATALOGUE_HALL | zones::READING_ROOM, PropKind::Pillar) => {
            vec![Garnished::Model { path: MARBLE_BUST.0, at: top, yaw: f32::from(prop.turn) * FRAC_PI_2 }]
        }
        // The Theatre's lectern (the projector is wider): a candle cluster at each end of its back ledge, a hair under its top.
        (zones::LECTURE_THEATRE, PropKind::Table) if prop.size.x < 0.8 => {
            let yaw = f32::from(prop.turn) * FRAC_PI_2;
            let turn = Quat::from_rotation_y(yaw);
            [-1.0_f32, 1.0].into_iter().flat_map(|side| candles(top - Vec3::Y * 0.04 + turn * (LECTERN_CANDLE * Vec3::new(side, 0.0, 1.0)), yaw)).collect()
        }
        // The Undercroft's deed-box racks, the Strong Room's deed-box stacks (by Pack-a-Punch's plinth) and its display case: one cluster on
        // top of each.
        (zones::UNDERCROFT | zones::STRONG_ROOM, PropKind::Crate) | (zones::STRONG_ROOM, PropKind::Case) => candles(top, f32::from(prop.turn) * FRAC_PI_2),
        _ => Vec::new(),
    }
}


/// Where no page may lie on a floor at `height`: each of the Ranges' sweeps and mouth strips on that level, which a Bookcase would
/// roll over.
fn page_keep_out(height: f32) -> Vec<(Vec2, Vec2)> {
    super::RANGES
        .iter()
        .filter(|range| (range.floor - height).abs() < 1.0)
        .flat_map(|range| [range.sweep(), range.mouth_strips()[0], range.mouth_strips()[1]])
        .collect()
}

/// The light probe under the Reading Room's lantern.
pub(super) fn lantern() -> ProbeSpec {
    let (lo, hi, colour) = super::daylight::lantern_probe();
    ProbeSpec { zone: None, lo, hi, colour, brightness: INDOOR_PROBE_BRIGHTNESS * super::daylight::LANTERN_PROBE_FACTOR }
}

/// The daylight through the lantern, and the flood.
pub(super) fn scenery(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, layout: &'static Layout, _: Option<&AssetServer>) {
    super::daylight::spawn(commands, meshes, materials);
    super::flood::spawn(commands, meshes, materials, layout);
}

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    // The Causeway is a stone path over the Cellar's brick bed.
    raised_materials: &[(zones::FLOODED_CELLAR, Material::MonasteryStoneFloor)],
    iron_windows: true,
    grated_windows: &[zones::FLOODED_CELLAR],
    // A Range's gate is a brass grille (#537).
    gate_doors: DoorLook::Grille,
    garnish,
    page_keep_out,
    // The Reading Room is 6 m high.
    pendant_drops: &[(zones::READING_ROOM, 2.5)],
    // The stairwells run below their Zone's floor (the Map Room's, the Theatre's).
    probes_reach_stairwells: true,
    // A small cool one under the Reading Room's lantern.
    extra_probe: Some(lantern),
    scenery: Some(scenery),
    ..Dressing::PLAIN
};

/// The five Zones below the stacks: the cellar, where the bed plays in place of the tone.
pub(crate) const CELLAR_ZONES: &[ZoneId] = &[zones::WELL_STAIR, zones::FLOODED_CELLAR, zones::UNDERCROFT, zones::STRONG_ROOM, zones::PUMP_ROOM];
/// The Zones a phantom page turn sounds in: the four stack halls and the Reading Room.
const STACK_HALLS: &[ZoneId] = &[zones::OLD_STACKS, zones::FOLIO_STACKS, zones::PERIODICAL_STACKS, zones::NEW_STACKS, zones::READING_ROOM];

/// A tone above and a bed in the cellar, the cellar's drips, the Pump Room's engines, and pages and books that move on their own (#542).
pub(super) const SOUND: Soundscape = Soundscape {
    beds: &[(Cue::ArchiveTone, BedRule::NotIn(CELLAR_ZONES)), (Cue::CellarBed, BedRule::In(CELLAR_ZONES))],
    engines: Some(zones::PUMP_ROOM),
    rustles: STACK_HALLS,
    stack_creaks: true,
    drips: &super::flood::DRIPS,
    ..Soundscape::SILENT
};

//! The Dam's machines, Buyables and dressing, as its data.

use bevy::prelude::*;

use crate::economy::perk::Perk;
use crate::maps::map::Machines;
use crate::maps::map::STOREY;
use crate::maps::trap::TrapSpot;
use crate::weapons::equipment::{EquipmentSpot, EquipmentWall};

use crate::maps::map::{Dressing, MaterialSet, Palette, paints, wears, PropKind, BOOKSHELF, CABINET, DRAWER, METAL_RACK};
use crate::maps::map::textures::Material;
use crate::maps::map::decals::DecalFamily;
use crate::maps::zone::ZoneId;

use super::zones;

/// Where each Perk Machine stands, against a wall of its Zone, and the way it faces.
const PERK_MACHINES: &[(Perk, Vec3, Vec3)] = &[
    // The Switchgear Room's south wall, at the foot of the dam.
    (Perk::Juggernog, Vec3::new(18.0, 0.0, -51.2), Vec3::Z),
    // The Spillway Gatehouse's north wall.
    (Perk::SpeedCola, Vec3::new(38.0, 2.0 * STOREY, 31.2), Vec3::NEG_Z),
    // The Tower Head's north wall.
    (Perk::DoubleTap, Vec3::new(-38.0, 2.0 * STOREY, 31.2), Vec3::NEG_Z),
    // The Crest Road's reservoir parapet, between the two cheap guns.
    (Perk::QuickRevive, Vec3::new(0.0, 2.0 * STOREY, 29.2), Vec3::NEG_Z),
];

/// The doorways down from the Gate Shaft into the Intake Gallery and from the Spillway
/// Gallery onto the Spillway Stair, a storey up, and from the Turbine Hall out to the
/// Drainage Gallery: one in each Section.
const TRAPS: &[TrapSpot] = &[
    ((zones::GATE_SHAFT, zones::INTAKE_GALLERY), Vec3::new(-41.0, STOREY, 2.0), -38.8),
    ((zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR), Vec3::new(41.0, STOREY, -32.0), 38.8),
    ((zones::TURBINE_HALL, zones::DRAINAGE_GALLERY), Vec3::new(0.0, 0.0, -56.0), 2.2),
];

/// The Equipment walls' chalk.
const EQUIPMENT_WALLS: &[EquipmentSpot] = &[
    // On the Tower Head's west wall, beside its window.
    (EquipmentWall::Frags, zones::TOWER_HEAD, Vec3::new(-45.8, 2.0 * STOREY + 1.5, 30.0), Vec3::X),
    // In the Spillway Gallery, on its south wall.
    (EquipmentWall::Claymore, zones::SPILLWAY_GALLERY, Vec3::new(30.0, STOREY + 1.5, -3.8), Vec3::Z),
    // On the Control Room's north wall, beside the mimic panel.
    (EquipmentWall::BowieKnife, zones::CONTROL_ROOM, Vec3::new(-7.5, STOREY + 1.5, 7.8), Vec3::NEG_Z),
];

pub(super) const MACHINES: Machines = Machines {
    perk_machines: PERK_MACHINES,
    // Up on the Control Room's dais from its south end.
    pack_a_punch: Vec3::new(0.0, STOREY + 0.45, -0.8),
    power_switch: None,
    traps: TRAPS,
    equipment_walls: EQUIPMENT_WALLS,
    teleporter: None,
};

/// Each Zone's paints: floor, walls, trim and lamp light.
const PALETTES: &[(ZoneId, Palette)] = &[
    // Asphalt between pale concrete parapets with hazard-yellow kerbs, under the moon.
    (zones::CREST_ROAD, paints((0.08, 0.08, 0.1), (0.66, 0.64, 0.58), (0.85, 0.75, 0.1), (0.75, 0.82, 1.0))),
    // Chequer plate and steel-blue panelling, white trim.
    (zones::TOWER_HEAD, paints((0.35, 0.33, 0.3), (0.45, 0.52, 0.6), (0.9, 0.9, 0.88), (1.0, 0.85, 0.6))),
    // Grimy concrete steps between green-grey walls, black handrail paint.
    (zones::GATE_SHAFT, paints((0.25, 0.25, 0.22), (0.55, 0.62, 0.45), (0.2, 0.2, 0.2), (0.9, 1.0, 0.8))),
    // Wet concrete and teal-blue walls, a pale stripe at waist height.
    (zones::INTAKE_GALLERY, paints((0.2, 0.24, 0.26), (0.3, 0.42, 0.48), (0.75, 0.7, 0.6), (0.7, 0.9, 1.0))),
    // Worn boards and terracotta render, dark timber.
    (zones::SPILLWAY_GATEHOUSE, paints((0.38, 0.3, 0.24), (0.68, 0.45, 0.37), (0.2, 0.15, 0.1), (1.0, 0.8, 0.55))),
    // Stained concrete and faded mauve walls, cream trim.
    (zones::SPILLWAY_GALLERY, paints((0.26, 0.22, 0.2), (0.5, 0.38, 0.5), (0.85, 0.85, 0.8), (1.0, 0.85, 0.75))),
    // Ochre safety paint over bare concrete, black edging.
    (zones::SPILLWAY_STAIR, paints((0.4, 0.38, 0.34), (0.7, 0.68, 0.45), (0.15, 0.15, 0.18), (1.0, 0.95, 0.8))),
    // Green linoleum and off-white walls, a dark green dado.
    (zones::CONTROL_ROOM, paints((0.15, 0.25, 0.2), (0.8, 0.82, 0.78), (0.1, 0.3, 0.25), (0.9, 0.95, 1.0))),
    // Black mud on the floor and walls stained a rusty maroon.
    (zones::PENSTOCK_TUNNEL, paints((0.18, 0.15, 0.13), (0.38, 0.21, 0.3), (0.7, 0.55, 0.3), (0.92, 0.9, 0.85))),
    // Grey floor paint, machine-blue walls, safety orange.
    (zones::TURBINE_HALL, paints((0.3, 0.32, 0.36), (0.3, 0.36, 0.5), (0.9, 0.45, 0.1), (0.85, 0.9, 1.0))),
    // Rubber matting and switchgear green, yellow warning trim.
    (zones::SWITCHGEAR_ROOM, paints((0.12, 0.12, 0.14), (0.25, 0.42, 0.28), (0.9, 0.8, 0.2), (0.8, 1.0, 0.85))),
    // Silt on the floor and damp, pale blue-grey walls, a teal tide line.
    (zones::DRAINAGE_GALLERY, paints((0.22, 0.2, 0.16), (0.6, 0.72, 0.72), (0.15, 0.4, 0.45), (0.75, 1.0, 0.9))),
];

/// Each Zone's floor and wall materials, decals and Prop variants.
const MATERIALS: &[(ZoneId, MaterialSet)] = {
    use DecalFamily::*;
    use Material::*;
    &[
        // The Dam, in families that change from Zone to Zone: asphalt and precast slab on the crest,
        // poured concrete in the galleries (ribbed, layered, mossy), painted steel in the Control
        // Room and Switchgear Room, oily slab and tile in the Turbine Hall, rough-cast in the rest.
        (zones::CREST_ROAD, wears(AsphaltFloor, ConcreteSlabWall02, None, &[])),
        (zones::TOWER_HEAD, wears(ConcreteFloor02, ConcreteWall006, None, &[])),
        (zones::SPILLWAY_GATEHOUSE, wears(PaintedConcrete, ConcreteWall007, None, &[(PropKind::Shelf, &[BOOKSHELF])])),
        (zones::GATE_SHAFT, wears(DamagedConcreteFloor03, RibbedConcreteWall, Some(Leaks), &[])),
        (zones::INTAKE_GALLERY, wears(SmoothConcreteFloor, ConcreteLayers02, Some(Leaks), &[])),
        (zones::SPILLWAY_GALLERY, wears(BrushedConcrete04, ConcreteWall008, Some(Leaks), &[])),
        (zones::CONTROL_ROOM, wears(OldMosaicFloor, BlueMetalPlate, None, &[(PropKind::Counter, &[DRAWER]), (PropKind::Shelf, &[BOOKSHELF, CABINET])])),
        (zones::SWITCHGEAR_ROOM, wears(MetalPlate02, GreenMetalRust, None, &[(PropKind::Shelf, &[METAL_RACK, CABINET])])),
        (zones::PENSTOCK_TUNNEL, wears(GranularConcrete, RockEmbeddedConcreteWall, None, &[])),
        (zones::TURBINE_HALL, wears(HangarConcreteFloor, ConcreteTileFacade, Some(OilStains), &[])),
        (zones::SPILLWAY_STAIR, wears(WornConcreteFloor, ConcreteBlockWall02, None, &[])),
        (zones::DRAINAGE_GALLERY, wears(CrackedConcrete, ConcreteMoss, Some(Leaks), &[])),
    ]
};

pub(super) const DRESSING: Dressing = Dressing {
    palettes: PALETTES,
    materials: MATERIALS,
    ..Dressing::PLAIN
};

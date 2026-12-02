//! The Dam Map: a concrete dam on three levels, with the reservoir to the north and the valley to
//! the south. A Run starts on the Crest Road along the top, the only Zone out of doors, which has
//! two ways off it: the Tower Head at its west end and the Spillway Gatehouse at its east end.
//!
//! From the Tower Head the Gate Shaft's stairs go down a storey into the Intake Gallery, and from
//! the Gatehouse the Spillway Gallery's own steps do the same. The two galleries run inside the dam
//! to the Control Room in its middle, where Pack-a-Punch stands on a dais, and on down the dam's
//! sides. The Penstock Tunnel's stairs go down from the Control Room to the Turbine Hall at the
//! foot, round its turbine deck, with the Switchgear Room off it. The Drainage Gallery runs along
//! the dam's toe under them all: from the foot of the Intake Gallery's west side, past the Turbine
//! Hall, to the foot of the Spillway Stair, so it closes a Train loop round the Control Room each
//! side.
//!
//! Every Zone but the Crest Road has a ceiling. There are no Risers: Zombies come in through
//! Barriers in the parapets, drain grates and cable ducts, each a pocket of floor walled in outside
//! its window. The Dam has no Power Switch; its Perks (but Quick Revive), Traps and Pack-a-Punch
//! wait for the Generators.
//!
//! The whole Map is centred on the world's origin along x (ADR 0009).

pub mod zones;
pub(crate) mod setup;
use crate::maps::map::MapId;
use bevy::prelude::*;

use crate::enemies::nav::Gate;
use crate::enemies::sapper::SapperTiming;
use crate::maps::generator::{Generator, SectionId};
use crate::maps::map::BarrierId;
use crate::maps::zone::ZoneId;
use crate::tuning::*;
use crate::weapons::arsenal::WeaponId;

use crate::maps::darkness::Darkness;
use crate::maps::surge::SurgeRules;

use super::build::{Builder, Gap};
use super::textures::Material;
use super::{Infill, Layout, Prop, PropKind, RaisedFloor, STOREY, Slope, door, infill, materials, palette, prop};

/// The three levels: the foot, the gallery a storey up, and the crest.
const FOOT: f32 = 0.0;
const GALLERY: f32 = STOREY;
const CREST: f32 = 2.0 * STOREY;

/// How high a chalk outline's centre sits over its floor.
const CHALK: f32 = 1.5;

/// How wide a flight of stairs is: the width of the 6 m stairwells and galleries, inside their
/// walls.
const FLIGHT_WIDTH: f32 = 5.6;

/// A point in the Dam, `x` along from its middle.
const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A spot on a wall or a floor's plan in the Dam, `x` along from its middle.
const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

/// The three Sections. The Crest Road and the Control Room are in none.
const SECTIONS: [(SectionId, &[ZoneId]); 3] = {
    [
        (SectionId::IntakeTower, &[zones::TOWER_HEAD, zones::GATE_SHAFT, zones::INTAKE_GALLERY]),
        (SectionId::SpillwayGallery, &[zones::SPILLWAY_GATEHOUSE, zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR]),
        (SectionId::TurbineHall, &[zones::PENSTOCK_TUNNEL, zones::TURBINE_HALL, zones::SWITCHGEAR_ROOM, zones::DRAINAGE_GALLERY]),
    ]
};

/// The Generators: in the Intake Gallery and the Spillway Gallery, each against a wall of its
/// corridor down the dam's side, and on the Turbine Hall's deck, its console at the deck's east edge.
const GENERATORS: [Generator; 3] = [
    Generator {
        section: SectionId::IntakeTower,
        zone: zones::INTAKE_GALLERY,
        at: at(-40.5, GALLERY, -22.0),
        facing: Vec3::NEG_X,
        price: GENERATOR_PRICE_INTAKE_TOWER,
    },
    Generator {
        section: SectionId::SpillwayGallery,
        zone: zones::SPILLWAY_GALLERY,
        at: at(40.5, GALLERY, -26.0),
        facing: Vec3::X,
        price: GENERATOR_PRICE_SPILLWAY_GALLERY,
    },
    Generator {
        section: SectionId::TurbineHall,
        zone: zones::TURBINE_HALL,
        at: at(2.5, TURBINE_DECK.height, -40.5),
        facing: Vec3::NEG_X,
        price: GENERATOR_PRICE_TURBINE_HALL,
    },
];

const fn barrier(i: u8) -> Gate {
    Gate::Barrier(BarrierId(i))
}

pub(super) const DAM: Layout = Layout {
    name: "Dam",
    blurb: "A dam's crest, its galleries and the turbine hall at its foot.",
    tour: crate::tour::DAM,
    zones: zones::ZONES,
    machines: setup::MACHINES,
    dressing: setup::DRESSING,
    sound: crate::audio::ambience::Soundscape::SILENT,
    // In the middle of the Crest Road, in a row facing Quick Revive.
    seats: [at(-4.5, CREST, 25.0), at(-1.5, CREST, 25.0), at(1.5, CREST, 25.0), at(4.5, CREST, 25.0)],
    wall_weapons: &WALL_WEAPONS,
    windows: &WINDOWS,
    box_locations: &BOX_LOCATIONS,
    risers: &[],
    wading: &[],
    hellhound_spawns: &HELLHOUND_SPAWNS,
    special_spawns: &SPECIAL_SPAWNS,
    vents: &[],
    raised_floors: &RAISED_FLOORS,
    infills: &INFILLS,
    slopes: &SLOPES,
    sunken: &[],
    water: &[],
    tide: None,
    props: PROPS,
    lamps: &LAMPS,
    fixed_joins: &[],
    shifting: &[],
    quarantine: None,
    fuel_lines: &[],
    floods: &[],
    nav_nodes: NODES,
    nav_edges: EDGES,
    jump_pads: &[],
    ziplines: &[],
    sapper: SapperTiming { first: DAM_SAPPER_FIRST_ROUNDS, gaps: DAM_SAPPER_ROUND_GAPS },
    sections: &SECTIONS,
    generators: &GENERATORS,
    darkness: Some(Darkness::DEFAULT),
    surge: Some(SurgeRules::DEFAULT),
    charging: crate::maps::generator::ChargeRules::DEFAULT,
    outdoor: &[zones::CREST_ROAD],
    roofed: true,
    outside: Some(super::Outside { floor: super::textures::Material::AsphaltFloor, wall: super::textures::Material::ConcreteWall006 }),
    sun: Vec3::new(1.0, -3.0, -1.0),
    look: crate::maps::look::DAM_NIGHT,
    lamp_style: super::LampStyle::Bulb,
    rail_style: super::RailStyle::Solid,
    bulb_zones: &[],
    plan: (Vec2::new(-52.0, -68.0), Vec2::new(52.0, 36.0)),
    build,
    file: None,
};

/// The chalk outlines: the cheap guns on the Crest Road either side of Quick Revive, an SMG and a
/// shotgun at either end of the crest, and the AK-74u down in the Turbine Hall.
const WALL_WEAPONS: [(WeaponId, ZoneId, Vec3, Vec2); 5] = [
    (WeaponId::M14, zones::CREST_ROAD, at(-3.5, CREST + CHALK, 29.8), Vec2::NEG_Y),
    (WeaponId::Olympia, zones::CREST_ROAD, at(3.5, CREST + CHALK, 29.8), Vec2::NEG_Y),
    (WeaponId::Mp40, zones::TOWER_HEAD, at(-34.0, CREST + CHALK, 31.8), Vec2::NEG_Y),
    (WeaponId::TrenchGun, zones::SPILLWAY_GATEHOUSE, at(34.0, CREST + CHALK, 31.8), Vec2::NEG_Y),
    (WeaponId::Ak74u, zones::TURBINE_HALL, at(9.8, FOOT + CHALK, -38.0), Vec2::NEG_X),
];

/// The Box Locations, in order. Every Run starts the Box at the first, at the foot of the Gate
/// Shaft, two Doors from the Crest Road. None is on the crest or in the Control Room.
const BOX_LOCATIONS: [(ZoneId, Vec3, Vec2); 6] = [
    // Against the Gate Shaft's east wall, at the foot of its stairs.
    (zones::GATE_SHAFT, at(-38.65, GALLERY, 4.5), Vec2::NEG_X),
    // Against the Spillway Gallery's north wall.
    (zones::SPILLWAY_GALLERY, at(24.0, GALLERY, 1.35), Vec2::NEG_Y),
    // Against the Spillway Stair's west wall, at the foot of its stairs.
    (zones::SPILLWAY_STAIR, at(38.65, FOOT, -51.0), Vec2::X),
    // Against the Turbine Hall's west wall, beside the deck.
    (zones::TURBINE_HALL, at(-9.35, FOOT, -42.0), Vec2::X),
    // Against the Drainage Gallery's south wall.
    (zones::DRAINAGE_GALLERY, at(-8.0, FOOT, -61.35), Vec2::Y),
    // Against the Switchgear Room's north wall.
    (zones::SWITCHGEAR_ROOM, at(20.0, FOOT, -40.65), Vec2::NEG_Y),
];

/// The 20 windows, each opening onto a pocket of floor walled in outside it: the Crest Road's in
/// its parapets, two onto the reservoir side and two onto the valley side; the rest drain grates,
/// cable ducts and inspection hatches.
pub(super) const WINDOWS: [(ZoneId, Vec3, Vec2); 20] = [
    // 0-3: the Crest Road's parapets.
    (zones::CREST_ROAD, at(-18.0, CREST, 30.0), Vec2::Y),
    (zones::CREST_ROAD, at(18.0, CREST, 30.0), Vec2::Y),
    (zones::CREST_ROAD, at(-18.0, CREST, 22.0), Vec2::NEG_Y),
    (zones::CREST_ROAD, at(18.0, CREST, 22.0), Vec2::NEG_Y),
    // 4-5: the ends of the crest.
    (zones::TOWER_HEAD, at(-46.0, CREST, 26.0), Vec2::NEG_X),
    (zones::SPILLWAY_GATEHOUSE, at(46.0, CREST, 26.0), Vec2::X),
    // 6-10: the gallery level.
    (zones::GATE_SHAFT, at(-44.0, GALLERY, 4.0), Vec2::NEG_X),
    (zones::INTAKE_GALLERY, at(-24.0, GALLERY, 2.0), Vec2::Y),
    (zones::INTAKE_GALLERY, at(-44.0, GALLERY, -30.0), Vec2::NEG_X),
    (zones::SPILLWAY_GALLERY, at(44.0, GALLERY, -18.0), Vec2::X),
    (zones::CONTROL_ROOM, at(7.0, GALLERY, 8.0), Vec2::Y),
    // 11-19: the foot.
    (zones::PENSTOCK_TUNNEL, at(-3.0, FOOT, -22.0), Vec2::NEG_X),
    (zones::TURBINE_HALL, at(-7.0, FOOT, -28.0), Vec2::Y),
    (zones::TURBINE_HALL, at(-10.0, FOOT, -34.0), Vec2::NEG_X),
    (zones::TURBINE_HALL, at(-10.0, FOOT, -50.0), Vec2::NEG_X),
    (zones::TURBINE_HALL, at(10.0, FOOT, -32.0), Vec2::X),
    (zones::SWITCHGEAR_ROOM, at(26.0, FOOT, -46.0), Vec2::X),
    (zones::SPILLWAY_STAIR, at(44.0, FOOT, -50.0), Vec2::X),
    (zones::DRAINAGE_GALLERY, at(-20.0, FOOT, -62.0), Vec2::NEG_Y),
    (zones::DRAINAGE_GALLERY, at(20.0, FOOT, -62.0), Vec2::NEG_Y),
];

/// The Hellhound Spawn Points: one in every Zone, two on the Crest Road, in the Turbine Hall and
/// in the Drainage Gallery.
const HELLHOUND_SPAWNS: [(ZoneId, Vec3); 15] = [
    (zones::CREST_ROAD, at(-12.0, CREST, 27.0)),
    (zones::CREST_ROAD, at(12.0, CREST, 27.0)),
    (zones::TOWER_HEAD, at(-36.0, CREST, 21.5)),
    (zones::SPILLWAY_GATEHOUSE, at(36.0, CREST, 21.5)),
    (zones::GATE_SHAFT, at(-41.0, GALLERY, 4.5)),
    (zones::INTAKE_GALLERY, at(-30.0, GALLERY, -0.5)),
    (zones::SPILLWAY_GALLERY, at(20.0, GALLERY, -1.0)),
    (zones::CONTROL_ROOM, at(-8.0, GALLERY, 6.0)),
    (zones::PENSTOCK_TUNNEL, at(0.0, FOOT, -24.0)),
    (zones::TURBINE_HALL, at(-7.5, FOOT, -40.0)),
    (zones::TURBINE_HALL, at(7.5, FOOT, -40.0)),
    (zones::SWITCHGEAR_ROOM, at(13.0, FOOT, -50.0)),
    (zones::SPILLWAY_STAIR, at(41.0, FOOT, -48.0)),
    (zones::DRAINAGE_GALLERY, at(-14.0, FOOT, -59.0)),
    (zones::DRAINAGE_GALLERY, at(26.0, FOOT, -59.0)),
];

/// The Special Spawn Points: only on the Crest Road, in the Turbine Hall and in the Drainage
/// Gallery.
const SPECIAL_SPAWNS: [(ZoneId, Vec3); 6] = [
    (zones::CREST_ROAD, at(-12.0, CREST, 27.0)),
    (zones::CREST_ROAD, at(12.0, CREST, 27.0)),
    (zones::TURBINE_HALL, at(-7.5, FOOT, -40.0)),
    (zones::TURBINE_HALL, at(7.5, FOOT, -40.0)),
    (zones::DRAINAGE_GALLERY, at(-14.0, FOOT, -59.0)),
    (zones::DRAINAGE_GALLERY, at(26.0, FOOT, -59.0)),
];

/// The lamps: floodlights over the Crest Road, and under every ceiling enough that no point of an
/// indoor floor is further than `LAMP_REACH` from one in its Zone (a test checks).
const LAMPS: [(ZoneId, Vec3); 52] = [
    (zones::CREST_ROAD, at(-15.0, CREST + STOREY - 0.5, 26.0)),
    (zones::CREST_ROAD, at(15.0, CREST + STOREY - 0.5, 26.0)),
    (zones::TOWER_HEAD, at(-41.5, CREST + STOREY - 0.5, 22.0)),
    (zones::TOWER_HEAD, at(-41.5, CREST + STOREY - 0.5, 28.0)),
    (zones::TOWER_HEAD, at(-34.5, CREST + STOREY - 0.5, 22.0)),
    (zones::TOWER_HEAD, at(-34.5, CREST + STOREY - 0.5, 28.0)),
    (zones::SPILLWAY_GATEHOUSE, at(34.5, CREST + STOREY - 0.5, 22.0)),
    (zones::SPILLWAY_GATEHOUSE, at(34.5, CREST + STOREY - 0.5, 28.0)),
    (zones::SPILLWAY_GATEHOUSE, at(41.5, CREST + STOREY - 0.5, 22.0)),
    (zones::SPILLWAY_GATEHOUSE, at(41.5, CREST + STOREY - 0.5, 28.0)),
    (zones::GATE_SHAFT, at(-41.0, CREST - 0.5, 6.0)),
    (zones::GATE_SHAFT, at(-41.0, CREST + STOREY - 0.5, 13.0)),
    (zones::INTAKE_GALLERY, at(-37.0, CREST - 0.5, -1.0)),
    (zones::INTAKE_GALLERY, at(-25.0, CREST - 0.5, -1.0)),
    (zones::INTAKE_GALLERY, at(-14.0, CREST - 0.5, -1.0)),
    (zones::INTAKE_GALLERY, at(-41.0, CREST - 0.5, -8.0)),
    (zones::INTAKE_GALLERY, at(-41.0, CREST - 0.5, -20.0)),
    (zones::INTAKE_GALLERY, at(-41.0, CREST - 0.5, -32.0)),
    (zones::INTAKE_GALLERY, at(-41.0, CREST - 0.5, -44.0)),
    (zones::INTAKE_GALLERY, at(-41.0, CREST - 0.5, -54.0)),
    (zones::CONTROL_ROOM, at(-4.5, CREST - 0.5, -2.0)),
    (zones::CONTROL_ROOM, at(-4.5, CREST - 0.5, 4.0)),
    (zones::CONTROL_ROOM, at(4.5, CREST - 0.5, -2.0)),
    (zones::CONTROL_ROOM, at(4.5, CREST - 0.5, 4.0)),
    (zones::SPILLWAY_GALLERY, at(15.0, CREST - 0.5, -1.0)),
    (zones::SPILLWAY_GALLERY, at(27.0, CREST - 0.5, -1.0)),
    (zones::SPILLWAY_GALLERY, at(38.0, CREST - 0.5, -1.0)),
    (zones::SPILLWAY_GALLERY, at(41.0, CREST - 0.5, -11.0)),
    (zones::SPILLWAY_GALLERY, at(41.0, CREST - 0.5, -22.0)),
    (zones::SPILLWAY_GALLERY, at(41.0, CREST - 0.5, -31.0)),
    (zones::SPILLWAY_GALLERY, at(41.0, CREST + STOREY - 0.5, 6.0)),
    (zones::SPILLWAY_GALLERY, at(41.0, CREST + STOREY - 0.5, 14.0)),
    (zones::PENSTOCK_TUNNEL, at(0.0, CREST - 0.5, -12.0)),
    (zones::PENSTOCK_TUNNEL, at(0.0, CREST - 0.5, -22.0)),
    (zones::TURBINE_HALL, at(-4.5, CREST - 0.5, -33.0)),
    (zones::TURBINE_HALL, at(4.5, CREST - 0.5, -33.0)),
    (zones::TURBINE_HALL, at(-4.5, CREST - 0.5, -42.0)),
    (zones::TURBINE_HALL, at(4.5, CREST - 0.5, -42.0)),
    (zones::TURBINE_HALL, at(-4.5, CREST - 0.5, -51.0)),
    (zones::TURBINE_HALL, at(4.5, CREST - 0.5, -51.0)),
    (zones::SWITCHGEAR_ROOM, at(14.5, GALLERY - 0.5, -46.0)),
    (zones::SWITCHGEAR_ROOM, at(21.5, GALLERY - 0.5, -46.0)),
    (zones::SPILLWAY_STAIR, at(41.0, CREST - 0.5, -38.0)),
    (zones::SPILLWAY_STAIR, at(41.0, CREST - 0.5, -50.0)),
    (zones::DRAINAGE_GALLERY, at(-40.2, CREST - 0.5, -59.0)),
    (zones::DRAINAGE_GALLERY, at(-28.8, CREST - 0.5, -59.0)),
    (zones::DRAINAGE_GALLERY, at(-17.2, CREST - 0.5, -59.0)),
    (zones::DRAINAGE_GALLERY, at(-5.8, CREST - 0.5, -59.0)),
    (zones::DRAINAGE_GALLERY, at(5.8, CREST - 0.5, -59.0)),
    (zones::DRAINAGE_GALLERY, at(17.2, CREST - 0.5, -59.0)),
    (zones::DRAINAGE_GALLERY, at(28.8, CREST - 0.5, -59.0)),
    (zones::DRAINAGE_GALLERY, at(40.2, CREST - 0.5, -59.0)),
];

/// The Infills, one to three in each indoor Zone, so no two rooms share a shape. Each keeps clear
/// of the Doors, windows, Buyables, Generators and Spawn Points, and of every path-node edge, and
/// none comes more than 1.6 m out of a wall, so the Training loops stay wide.
const INFILLS: [Infill; 27] = {
    [
        // The Tower Head: a hoist-motor cupboard in the south-west corner, and a stop-log nib out
        // of the east wall beside the Door.
        infill(zones::TOWER_HEAD, (-46.0, 18.0), (-44.4, 19.6)),
        infill(zones::TOWER_HEAD, (-30.9, 29.8), (-30.0, 32.0)),
        // The Gatehouse: a gate-control cupboard in the north-east corner, and a pier in the
        // north wall by the winch.
        infill(zones::SPILLWAY_GATEHOUSE, (44.0, 30.2), (46.0, 32.0)),
        infill(zones::SPILLWAY_GATEHOUSE, (41.0, 31.2), (42.4, 32.0)),
        // A cable riser against the Gate Shaft's top landing.
        infill(zones::GATE_SHAFT, (-38.9, 16.4), (-38.0, 18.0)),
        // The Intake Gallery: a pier in the north wall, a nib between the window and the Generator
        // down the west side, and a buttress further along the east side.
        infill(zones::INTAKE_GALLERY, (-31.0, 1.0), (-29.6, 2.0)),
        infill(zones::INTAKE_GALLERY, (-44.0, -40.5), (-42.8, -38.0)),
        infill(zones::INTAKE_GALLERY, (-39.6, -35.0), (-38.0, -33.4)),
        // The Spillway Gallery: a pier in the north wall past the Box, a nib out of the south wall,
        // and a buttress on the east side's corner.
        infill(zones::SPILLWAY_GALLERY, (30.0, 1.0), (32.2, 2.0)),
        infill(zones::SPILLWAY_GALLERY, (19.0, -4.0), (20.4, -3.0)),
        infill(zones::SPILLWAY_GALLERY, (43.0, -8.0), (44.0, -6.0)),
        // The Control Room: piers in its west wall, and a nib in the south wall.
        infill(zones::CONTROL_ROOM, (-10.0, 3.0), (-9.1, 4.6)),
        infill(zones::CONTROL_ROOM, (4.6, -6.0), (6.0, -5.2)),
        infill(zones::CONTROL_ROOM, (-10.0, -5.0), (-9.1, -3.6)),
        // The Penstock Tunnel: a nib by the foot of the stairs, and a cupboard on the top landing.
        infill(zones::PENSTOCK_TUNNEL, (-3.0, -26.5), (-2.2, -24.9)),
        infill(zones::PENSTOCK_TUNNEL, (2.2, -8.2), (3.0, -6.4)),
        // The Turbine Hall: a bearing housing in the south-west corner, and piers in the north
        // and south walls.
        infill(zones::TURBINE_HALL, (-10.0, -56.0), (-8.6, -54.4)),
        infill(zones::TURBINE_HALL, (4.0, -29.2), (6.0, -28.0)),
        infill(zones::TURBINE_HALL, (-5.0, -56.0), (-3.2, -55.0)),
        // The Switchgear Room: a transformer cupboard in the north-west corner, a nib out of the
        // south wall and a pier in the east wall.
        infill(zones::SWITCHGEAR_ROOM, (10.0, -41.6), (11.6, -40.0)),
        infill(zones::SWITCHGEAR_ROOM, (22.4, -52.0), (24.4, -51.0)),
        infill(zones::SWITCHGEAR_ROOM, (25.2, -51.0), (26.0, -49.4)),
        // The Spillway Stair: a nib at the foot, and a pier on the east wall.
        infill(zones::SPILLWAY_STAIR, (38.0, -55.0), (39.0, -53.0)),
        infill(zones::SPILLWAY_STAIR, (43.0, -47.0), (44.0, -45.5)),
        // The Drainage Gallery: three nibs along the toe, so it doesn't run as one straight pipe.
        infill(zones::DRAINAGE_GALLERY, (-3.0, -62.0), (-1.4, -60.8)),
        infill(zones::DRAINAGE_GALLERY, (28.0, -57.2), (30.2, -56.0)),
        infill(zones::DRAINAGE_GALLERY, (33.0, -62.0), (34.4, -60.6)),
    ]
};

/// Concrete, for the stairs and landings; steel plate, for the turbine deck; and dark terrazzo,
/// for the Control Room's dais.
const CONCRETE: Color = Color::srgb(0.5, 0.49, 0.46);
const STEEL_PLATE: Color = Color::srgb(0.32, 0.34, 0.36);
const TERRAZZO: Color = Color::srgb(0.28, 0.3, 0.3);

/// The landings at the top of each flight of stairs, solid down to their Zone's floor.
const GATE_SHAFT_TOP: RaisedFloor = RaisedFloor { zone: zones::GATE_SHAFT, min: v(-44.0, 15.0), max: v(-38.0, 18.0), height: CREST, colour: CONCRETE };
const SPILLWAY_GALLERY_TOP: RaisedFloor = RaisedFloor { zone: zones::SPILLWAY_GALLERY, min: v(38.0, 15.0), max: v(44.0, 18.0), height: CREST, colour: CONCRETE };
const PENSTOCK_TOP: RaisedFloor = RaisedFloor { zone: zones::PENSTOCK_TUNNEL, min: v(-3.0, -9.0), max: v(3.0, -6.0), height: GALLERY, colour: CONCRETE };
const SPILLWAY_STAIR_TOP: RaisedFloor = RaisedFloor { zone: zones::SPILLWAY_STAIR, min: v(38.0, -35.0), max: v(44.0, -32.0), height: GALLERY, colour: CONCRETE };
const DRAINAGE_TOP: RaisedFloor = RaisedFloor { zone: zones::DRAINAGE_GALLERY, min: v(-44.0, -62.0), max: v(-38.0, -56.0), height: GALLERY, colour: CONCRETE };
/// The turbine deck in the middle of the Turbine Hall: steps at its north end, a Ledge along its
/// other sides that a Player can scramble up and Zombies only drop from.
const TURBINE_DECK: RaisedFloor = RaisedFloor { zone: zones::TURBINE_HALL, min: v(-5.0, -48.0), max: v(5.0, -36.0), height: 1.0, colour: STEEL_PLATE };
/// The low dais in the Control Room that Pack-a-Punch stands on, steps up at its north end.
const DAIS: RaisedFloor = RaisedFloor { zone: zones::CONTROL_ROOM, min: v(-3.0, -2.0), max: v(3.0, 4.0), height: GALLERY + 0.45, colour: TERRAZZO };

const RAISED_FLOORS: [RaisedFloor; 7] = [GATE_SHAFT_TOP, SPILLWAY_GALLERY_TOP, PENSTOCK_TOP, SPILLWAY_STAIR_TOP, DRAINAGE_TOP, TURBINE_DECK, DAIS];

/// The stairs between the levels, and the steps up onto the deck and the dais. The storeys are
/// joined only by stairs: down the Gate Shaft, the Spillway Gallery's end, the Penstock Tunnel,
/// the Spillway Stair and the west end of the Drainage Gallery.
const SLOPES: [Slope; 7] = [
    Slope { zone: zones::GATE_SHAFT, foot: at(-41.0, GALLERY, 7.0), up: Vec2::Y, run: 8.0, rise: STOREY, width: FLIGHT_WIDTH, steps: true, colour: CONCRETE },
    Slope { zone: zones::SPILLWAY_GALLERY, foot: at(41.0, GALLERY, 7.0), up: Vec2::Y, run: 8.0, rise: STOREY, width: FLIGHT_WIDTH, steps: true, colour: CONCRETE },
    Slope { zone: zones::PENSTOCK_TUNNEL, foot: at(0.0, FOOT, -17.0), up: Vec2::Y, run: 8.0, rise: STOREY, width: FLIGHT_WIDTH, steps: true, colour: CONCRETE },
    Slope { zone: zones::SPILLWAY_STAIR, foot: at(41.0, FOOT, -43.0), up: Vec2::Y, run: 8.0, rise: STOREY, width: FLIGHT_WIDTH, steps: true, colour: CONCRETE },
    Slope { zone: zones::DRAINAGE_GALLERY, foot: at(-30.0, FOOT, -59.0), up: Vec2::NEG_X, run: 8.0, rise: STOREY, width: FLIGHT_WIDTH, steps: true, colour: CONCRETE },
    Slope { zone: zones::TURBINE_HALL, foot: at(0.0, FOOT, -34.0), up: Vec2::NEG_Y, run: 2.0, rise: TURBINE_DECK.height, width: 3.0, steps: true, colour: STEEL_PLATE },
    Slope { zone: zones::CONTROL_ROOM, foot: at(0.0, GALLERY, 5.2), up: Vec2::NEG_Y, run: 1.2, rise: 0.45, width: 3.0, steps: true, colour: TERRAZZO },
];

/// The Props. Most stand flush against a wall; the islands to run round are the hoist winches in
/// the Tower Head and the Gatehouse, the turbine deck, the ring of dial desks round the dais, the
/// spare runner, and the Switchgear Room's breaker cabinets.
const PROPS: &[Prop] = {
    use PropKind::*;
    &[
        // The Crest Road: a maintenance truck by the valley parapet, the gate hoist housings by
        // the reservoir parapet, and bollards.
        prop(Machine, zones::CREST_ROAD, (-10.0, CREST, 23.1), (4.0, 2.2, 1.8)),
        prop(Machine, zones::CREST_ROAD, (-24.0, CREST, 29.0), (2.0, 2.2, 1.6)),
        prop(Machine, zones::CREST_ROAD, (24.0, CREST, 29.0), (2.0, 2.2, 1.6)),
        prop(Pillar, zones::CREST_ROAD, (-6.0, CREST, 29.4), (0.4, 0.9, 0.4)),
        prop(Pillar, zones::CREST_ROAD, (6.0, CREST, 29.4), (0.4, 0.9, 0.4)),
        prop(Pillar, zones::CREST_ROAD, (-4.0, CREST, 22.6), (0.4, 0.9, 0.4)),
        prop(Pillar, zones::CREST_ROAD, (4.0, CREST, 22.6), (0.4, 0.9, 0.4)),
        // The Tower Head: a hoist winch, and stop-log beams stacked by the wall.
        prop(Machine, zones::TOWER_HEAD, (-37.0, CREST, 25.0), (2.4, 2.2, 1.6)),
        prop(Crate, zones::TOWER_HEAD, (-34.0, CREST, 18.6), (3.0, 0.6, 0.8)),
        // The Gate Shaft: cable trays up the wall of its top landing.
        prop(Shelf, zones::GATE_SHAFT, (-43.65, CREST, 16.5), (0.3, 2.4, 2.0)),
        // The Intake Gallery: trash-rack sections against its walls, and a rake cart.
        prop(Shelf, zones::INTAKE_GALLERY, (-30.0, GALLERY, -3.55), (3.0, 2.4, 0.5)),
        prop(Shelf, zones::INTAKE_GALLERY, (-38.45, GALLERY, -45.0), (0.5, 2.4, 3.0)),
        prop(Machine, zones::INTAKE_GALLERY, (-43.0, GALLERY, -15.0), (1.4, 1.2, 2.0)),
        // The Spillway Gatehouse: the radial-gate winch, and a tool rack.
        prop(Machine, zones::SPILLWAY_GATEHOUSE, (37.0, CREST, 25.0), (2.4, 2.2, 1.6)),
        prop(Shelf, zones::SPILLWAY_GATEHOUSE, (34.0, CREST, 18.5), (2.4, 2.2, 0.6)),
        // The Spillway Gallery: a valve wheel on its stand, and a waist-high pipe run.
        prop(Machine, zones::SPILLWAY_GALLERY, (16.0, GALLERY, -3.5), (0.6, 1.4, 0.6)),
        prop(Machine, zones::SPILLWAY_GALLERY, (38.5, GALLERY, -16.0), (0.6, 1.0, 8.0)),
        // The Control Room: a ring of dial desks round the dais, and the mimic panel.
        prop(Counter, zones::CONTROL_ROOM, (-6.0, GALLERY, -2.5), (0.9, 1.0, 2.4)),
        prop(Counter, zones::CONTROL_ROOM, (6.0, GALLERY, -2.5), (0.9, 1.0, 2.4)),
        prop(Counter, zones::CONTROL_ROOM, (-6.0, GALLERY, 3.5), (0.9, 1.0, 2.4)),
        prop(Counter, zones::CONTROL_ROOM, (6.0, GALLERY, 3.5), (0.9, 1.0, 2.4)),
        prop(Shelf, zones::CONTROL_ROOM, (-3.0, GALLERY, 7.5), (5.0, 2.4, 0.6)),
        // The Penstock Tunnel: the penstock alongside.
        prop(Machine, zones::PENSTOCK_TUNNEL, (2.1, FOOT, -22.5), (1.2, 1.2, 7.0)),
        // The Turbine Hall: a spare runner on its stand, and the crane's hook block let down
        // onto the deck.
        prop(Machine, zones::TURBINE_HALL, (6.5, FOOT, -50.5), (2.4, 2.2, 2.4)),
        prop(Machine, zones::TURBINE_HALL, (3.0, TURBINE_DECK.height, -46.0), (1.0, 1.2, 1.0)),
        // The Switchgear Room: two rows of breaker cabinets.
        prop(Shelf, zones::SWITCHGEAR_ROOM, (15.5, FOOT, -46.0), (0.6, 2.2, 3.0)),
        prop(Shelf, zones::SWITCHGEAR_ROOM, (21.0, FOOT, -46.0), (0.6, 2.2, 3.0)),
        // The Drainage Gallery: the sump pump.
        prop(Machine, zones::DRAINAGE_GALLERY, (8.0, FOOT, -61.1), (2.0, 1.4, 1.4)),
    ]
};

/// The walls, the Doors, the ceilings, the pockets outside the windows and the dam's body.
fn build(b: &mut Builder) {
    const H: f32 = STOREY;
    let body = palette(MapId::Dam, Some(zones::CREST_ROAD)).wall;

    // The crest: the Crest Road's parapets, and the Tower Head and the Gatehouse either end.
    b.outer_wall(v(-30.0, 30.0), v(30.0, 30.0), CREST, H);
    b.outer_wall(v(-30.0, 22.0), v(30.0, 22.0), CREST, H);
    b.wall(v(-30.0, 18.0), v(-30.0, 32.0), CREST, H, &[(8.0, door(zones::CREST_ROAD, zones::TOWER_HEAD, DOOR_PRICE_CREST_TOWER_HEAD))]);
    b.wall(v(30.0, 18.0), v(30.0, 32.0), CREST, H, &[(8.0, door(zones::CREST_ROAD, zones::SPILLWAY_GATEHOUSE, DOOR_PRICE_CREST_GATEHOUSE))]);
    b.outer_wall(v(-46.0, 32.0), v(-30.0, 32.0), CREST, H);
    b.outer_wall(v(-46.0, 18.0), v(-46.0, 32.0), CREST, H);
    b.wall(v(-46.0, 18.0), v(-30.0, 18.0), CREST, H, &[(5.0, door(zones::TOWER_HEAD, zones::GATE_SHAFT, DOOR_PRICE_TOWER_HEAD_GATE_SHAFT))]);
    b.outer_wall(v(30.0, 32.0), v(46.0, 32.0), CREST, H);
    b.outer_wall(v(46.0, 18.0), v(46.0, 32.0), CREST, H);
    b.wall(v(30.0, 18.0), v(46.0, 18.0), CREST, H, &[(11.0, door(zones::SPILLWAY_GATEHOUSE, zones::SPILLWAY_GALLERY, DOOR_PRICE_GATEHOUSE_SPILLWAY_GALLERY))]);

    // The Gate Shaft, two storeys tall.
    b.outer_wall(v(-44.0, 2.0), v(-44.0, 18.0), GALLERY, 2.0 * H);
    b.wall(v(-38.0, 2.0), v(-38.0, 18.0), GALLERY, 2.0 * H, &[]);
    b.wall(v(-44.0, 2.0), v(-38.0, 2.0), GALLERY, 2.0 * H, &[(3.0, door(zones::GATE_SHAFT, zones::INTAKE_GALLERY, DOOR_PRICE_GATE_SHAFT_INTAKE))]);

    // The Intake Gallery: along to the Control Room, and down the dam's west side, with the dam's
    // body solid inside the bend.
    b.outer_wall(v(-38.0, 2.0), v(-10.0, 2.0), GALLERY, H);
    b.outer_wall(v(-44.0, -56.0), v(-44.0, 2.0), GALLERY, H);
    b.wall(v(-38.0, -4.0), v(-10.0, -4.0), GALLERY, H, &[]);
    b.wall(v(-38.0, -56.0), v(-38.0, -4.0), GALLERY, H, &[]);
    solid(b, v(-38.0, -56.0), v(-10.0, -4.0), GALLERY, CREST, body);
    b.wall(v(-44.0, -56.0), v(-38.0, -56.0), GALLERY, H, &[(3.0, door(zones::DRAINAGE_GALLERY, zones::INTAKE_GALLERY, DOOR_PRICE_DRAINAGE_INTAKE))]);

    // The Control Room.
    b.wall(v(-10.0, -6.0), v(-10.0, 8.0), GALLERY, H, &[(5.0, door(zones::INTAKE_GALLERY, zones::CONTROL_ROOM, DOOR_PRICE_INTAKE_CONTROL))]);
    b.wall(v(10.0, -6.0), v(10.0, 8.0), GALLERY, H, &[(5.0, door(zones::SPILLWAY_GALLERY, zones::CONTROL_ROOM, DOOR_PRICE_SPILLWAY_GALLERY_CONTROL))]);
    b.outer_wall(v(-10.0, 8.0), v(10.0, 8.0), GALLERY, H);
    b.wall(v(-10.0, -6.0), v(10.0, -6.0), GALLERY, H, &[(10.0, door(zones::CONTROL_ROOM, zones::PENSTOCK_TUNNEL, DOOR_PRICE_CONTROL_PENSTOCK))]);

    // The Spillway Gallery: along from the Control Room, up its steps to the Gatehouse, and down
    // the dam's east side, the body solid either side.
    b.wall(v(10.0, 2.0), v(38.0, 2.0), GALLERY, 2.0 * H, &[]);
    b.wall(v(10.0, -4.0), v(38.0, -4.0), GALLERY, H, &[]);
    b.wall(v(38.0, -32.0), v(38.0, -4.0), GALLERY, H, &[]);
    b.wall(v(38.0, 2.0), v(38.0, 18.0), GALLERY, 2.0 * H, &[]);
    b.outer_wall(v(44.0, -32.0), v(44.0, 2.0), GALLERY, H);
    b.outer_wall(v(44.0, 2.0), v(44.0, 18.0), GALLERY, 2.0 * H);
    b.wall(v(38.0, -32.0), v(44.0, -32.0), GALLERY, H, &[(3.0, door(zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR, DOOR_PRICE_SPILLWAY_GALLERY_STAIR))]);
    solid(b, v(10.0, -32.0), v(38.0, -4.0), GALLERY, CREST, body);
    solid(b, v(10.0, 2.0), v(38.0, 18.0), GALLERY, CREST + STOREY, body);
    solid(b, v(10.0, -32.0), v(44.0, 2.0), CREST, CREST + STOREY, body);

    // The Penstock Tunnel.
    b.outer_wall(v(-3.0, -28.0), v(-3.0, -6.0), FOOT, 2.0 * H);
    b.wall(v(3.0, -28.0), v(3.0, -6.0), FOOT, 2.0 * H, &[]);

    // The Turbine Hall, two storeys tall, and the Switchgear Room off it.
    b.wall(
        v(-10.0, -28.0),
        v(10.0, -28.0),
        FOOT,
        2.0 * H,
        &[(3.0, Gap::Window), (10.0, door(zones::PENSTOCK_TUNNEL, zones::TURBINE_HALL, DOOR_PRICE_PENSTOCK_TURBINE_HALL))],
    );
    b.outer_wall(v(-10.0, -56.0), v(-10.0, -28.0), FOOT, 2.0 * H);
    b.wall(
        v(10.0, -56.0),
        v(10.0, -28.0),
        FOOT,
        2.0 * H,
        &[(10.0, door(zones::TURBINE_HALL, zones::SWITCHGEAR_ROOM, DOOR_PRICE_TURBINE_HALL_SWITCHGEAR)), (24.0, Gap::Window)],
    );
    b.wall(v(10.0, -40.0), v(26.0, -40.0), FOOT, H, &[]);
    b.wall(v(10.0, -52.0), v(26.0, -52.0), FOOT, H, &[]);
    b.outer_wall(v(26.0, -52.0), v(26.0, -40.0), FOOT, H);

    // The Spillway Stair.
    b.wall(v(38.0, -56.0), v(38.0, -32.0), FOOT, 2.0 * H, &[]);
    b.outer_wall(v(44.0, -56.0), v(44.0, -32.0), FOOT, 2.0 * H);

    // The Drainage Gallery, along the toe: the Doors up from it into the Turbine Hall and the
    // Spillway Stair on the ground, and the one into the Intake Gallery up at the top of its
    // stairs (built with the Intake Gallery).
    b.outer_wall(v(-44.0, -62.0), v(44.0, -62.0), FOOT, 2.0 * H);
    b.outer_wall(v(-44.0, -62.0), v(-44.0, -56.0), FOOT, 2.0 * H);
    b.outer_wall(v(44.0, -62.0), v(44.0, -56.0), FOOT, 2.0 * H);
    b.wall(
        v(-38.0, -56.0),
        v(44.0, -56.0),
        FOOT,
        H,
        &[
            (38.0, door(zones::TURBINE_HALL, zones::DRAINAGE_GALLERY, DOOR_PRICE_TURBINE_HALL_DRAINAGE)),
            (79.0, door(zones::SPILLWAY_STAIR, zones::DRAINAGE_GALLERY, DOOR_PRICE_SPILLWAY_STAIR_DRAINAGE)),
        ],
    );
    b.wall(v(-38.0, -56.0), v(44.0, -56.0), GALLERY, H, &[]);
    // Sump grates in its floor.
    let grate = palette(MapId::Dam, Some(zones::DRAINAGE_GALLERY)).trim;
    for x in [-4.0, 14.0, 34.0] {
        b.block(Vec3::new(1.2, 0.02, 1.2), at(x, 0.01, -59.0), grate);
    }

    // The space under the upper half of each flight between storeys is boxed in solid, so nothing
    // is ever lost under the stairs.
    for slope in SLOPES.iter().filter(|slope| slope.rise >= STOREY) {
        let along = Vec3::new(slope.up.x, 0.0, slope.up.y);
        let across = Vec3::new(slope.up.y.abs(), 0.0, slope.up.x.abs());
        let tall = slope.rise / 2.0 - 0.4;
        let middle = slope.foot + along * slope.run * 0.75 + Vec3::Y * tall / 2.0;
        let size = across * slope.width + along.abs() * slope.run / 2.0 + Vec3::Y * tall;
        b.block_in(size, middle, slope.colour, materials(MapId::Dam, Some(slope.zone)).map(|set| set.floor));
    }

    // The ceilings over every Zone but the Crest Road.
    for (zone, min, max, y) in [
        (zones::TOWER_HEAD, v(-46.0, 18.0), v(-30.0, 32.0), CREST + STOREY),
        (zones::SPILLWAY_GATEHOUSE, v(30.0, 18.0), v(46.0, 32.0), CREST + STOREY),
        (zones::GATE_SHAFT, v(-44.0, 2.0), v(-38.0, 18.0), CREST + STOREY),
        (zones::INTAKE_GALLERY, v(-44.0, -56.0), v(-10.0, 2.0), CREST),
        (zones::SPILLWAY_GALLERY, v(38.0, 2.0), v(44.0, 18.0), CREST + STOREY),
        (zones::CONTROL_ROOM, v(-10.0, -6.0), v(10.0, 8.0), CREST),
        (zones::PENSTOCK_TUNNEL, v(-3.0, -28.0), v(3.0, -6.0), CREST),
        (zones::TURBINE_HALL, v(-10.0, -56.0), v(10.0, -28.0), CREST),
        (zones::SWITCHGEAR_ROOM, v(10.0, -52.0), v(26.0, -40.0), GALLERY),
        (zones::SPILLWAY_STAIR, v(38.0, -56.0), v(44.0, -32.0), CREST),
        (zones::DRAINAGE_GALLERY, v(-44.0, -62.0), v(44.0, -56.0), CREST),
    ] {
        let (size, mid) = (max - min, (min + max) / 2.0);
        let material = materials(MapId::Dam, Some(zone)).map(|set| set.wall);
        b.block_in(Vec3::new(size.x, 0.3, size.y), Vec3::new(mid.x, y + 0.15, mid.y), palette(MapId::Dam, Some(zone)).trim, material);
    }

    // A pocket of floor outside every window, walled in, where Zombies gather.
    for &(_, centre, out) in &WINDOWS {
        pocket(b, centre, out);
    }
}

/// The dam's body: solid from `y0` to `y1` over `min`..`max`, so nothing is ever lost in it.
fn solid(b: &mut Builder, min: Vec2, max: Vec2, y0: f32, y1: f32, colour: Color) {
    let (size, mid) = (max - min, (min + max) / 2.0);
    // The dam's concrete body.
    b.block_in(Vec3::new(size.x, y1 - y0, size.y), Vec3::new(mid.x, (y0 + y1) / 2.0, mid.y), colour, Some(Material::ConcreteSlabWall02));
}

/// How far a window's pocket reaches out from its wall, and how wide it is along it.
const POCKET: f32 = 4.0;
/// How tall the walls round a pocket are: too tall to jump, so nothing is knocked out of it.
const POCKET_WALL: f32 = 2.6;

/// The pocket of floor outside the window at `centre` looking `out`: solid down to the ground, with
/// a wall round its three open sides.
pub(super) fn pocket(b: &mut Builder, centre: Vec3, out: Vec2) {
    let out3 = Vec3::new(out.x, 0.0, out.y);
    let across = Vec3::new(out.y.abs(), 0.0, out.x.abs());
    let depth = out3.abs();
    let floor = centre.y;
    let middle = centre + out3 * POCKET / 2.0;
    let thick = 0.2_f32.max(floor);
    let size = across * POCKET + depth * POCKET + Vec3::Y * thick;
    b.ground(size, Vec3::new(middle.x, floor - thick / 2.0, middle.z));
    let wall = 0.3;
    let rise = Vec3::Y * (floor + POCKET_WALL / 2.0);
    let far = centre + out3 * (POCKET - wall / 2.0);
    b.outer(across * POCKET + depth * wall + Vec3::Y * POCKET_WALL, Vec3::new(far.x, 0.0, far.z) + rise);
    for side in [-1.0, 1.0] {
        let end = middle + across * side * (POCKET / 2.0 - wall / 2.0);
        b.outer(across * wall + depth * POCKET + Vec3::Y * POCKET_WALL, Vec3::new(end.x, 0.0, end.z) + rise);
    }
}

/// The path nodes: a name, then where a Zombie's feet stand there (x, y, z).
const NODES: &[(&str, f32, f32, f32)] = &[
    // The Crest Road
    ("cr_w", -27.0, CREST, 26.0),
    ("cr_a", -18.0, CREST, 26.0),
    ("cr_b", -9.0, CREST, 26.5),
    ("cr_c", 0.0, CREST, 26.0),
    ("cr_d", 9.0, CREST, 26.0),
    ("cr_e", 18.0, CREST, 26.0),
    ("cr_east", 27.0, CREST, 26.0),
    ("w0_in", -18.0, CREST, 28.5),
    ("w0_out", -18.0, CREST, 32.0),
    ("w1_in", 18.0, CREST, 28.5),
    ("w1_out", 18.0, CREST, 32.0),
    ("w2_in", -18.0, CREST, 23.5),
    ("w2_out", -18.0, CREST, 20.0),
    ("w3_in", 18.0, CREST, 23.5),
    ("w3_out", 18.0, CREST, 20.0),
    // The Tower Head, round its winch
    ("th_e", -32.5, CREST, 26.0),
    ("th_ne", -33.0, CREST, 29.5),
    ("th_se", -33.0, CREST, 22.0),
    ("th_s", -41.0, CREST, 20.5),
    ("th_sw", -41.0, CREST, 23.0),
    ("th_nw", -41.5, CREST, 29.0),
    ("w4_in", -44.5, CREST, 26.0),
    ("w4_out", -48.0, CREST, 26.0),
    // The Spillway Gatehouse, round its winch
    ("sg_w", 32.5, CREST, 26.0),
    ("sg_nw", 33.0, CREST, 29.5),
    ("sg_sw", 33.0, CREST, 22.0),
    ("sg_s", 41.0, CREST, 20.5),
    ("sg_se", 41.0, CREST, 23.0),
    ("sg_ne", 41.5, CREST, 29.0),
    ("w5_in", 44.5, CREST, 26.0),
    ("w5_out", 48.0, CREST, 26.0),
    // Down the Gate Shaft
    ("gs_top", -41.0, CREST, 16.0),
    ("gs_mid", -41.0, GALLERY + 2.0, 11.0),
    ("gs_bot", -41.0, GALLERY, 4.5),
    ("w6_in", -42.5, GALLERY, 4.0),
    ("w6_out", -46.0, GALLERY, 4.0),
    // The Intake Gallery, along and then down the dam's west side
    ("ig_j", -41.0, GALLERY, -1.0),
    ("ig_a", -32.0, GALLERY, -1.0),
    ("ig_b", -24.0, GALLERY, -1.0),
    ("ig_c", -16.0, GALLERY, -1.0),
    ("ig_e", -12.5, GALLERY, -1.0),
    ("w7_in", -24.0, GALLERY, 0.5),
    ("w7_out", -24.0, GALLERY, 4.0),
    ("ig_s1", -41.0, GALLERY, -10.0),
    ("ig_s2", -41.0, GALLERY, -20.0),
    ("ig_s3", -41.0, GALLERY, -30.0),
    ("w8_in", -42.5, GALLERY, -30.0),
    ("w8_out", -46.0, GALLERY, -30.0),
    ("ig_s4", -41.0, GALLERY, -40.0),
    ("ig_s5", -41.0, GALLERY, -48.0),
    ("ig_bot", -41.0, GALLERY, -53.5),
    // The Spillway Gallery: along, up its steps to the Gatehouse, and down the dam's east side
    ("sp_w", 12.5, GALLERY, -1.0),
    ("sp_a", 20.0, GALLERY, -1.0),
    ("sp_b", 28.0, GALLERY, -1.0),
    ("sp_c", 35.0, GALLERY, -1.0),
    ("sp_j", 41.0, GALLERY, -1.0),
    ("sp_up", 41.0, GALLERY, 4.5),
    ("sp_mid", 41.0, GALLERY + 2.0, 11.0),
    ("sp_top", 41.0, CREST, 16.0),
    ("sp_s1", 41.0, GALLERY, -10.0),
    ("sp_s2", 41.0, GALLERY, -18.0),
    ("w9_in", 42.5, GALLERY, -18.0),
    ("w9_out", 46.0, GALLERY, -18.0),
    ("sp_s3", 41.0, GALLERY, -26.0),
    ("sp_s4", 41.0, GALLERY, -30.5),
    // The Control Room: round the walls, between the desks and the dais, and up onto it
    ("ct_w", -8.5, GALLERY, -1.0),
    ("ct_sw", -8.5, GALLERY, -4.5),
    ("ct_sw_in", -4.3, GALLERY, -4.5),
    ("ct_s", 0.0, GALLERY, -4.5),
    ("ct_se_in", 4.3, GALLERY, -4.5),
    ("ct_se", 8.5, GALLERY, -4.5),
    ("ct_e", 8.5, GALLERY, -1.0),
    ("ct_ne", 8.5, GALLERY, 6.5),
    ("ct_ne_in", 4.3, GALLERY, 6.3),
    ("ct_n", 0.0, GALLERY, 6.3),
    ("ct_nw_in", -4.3, GALLERY, 6.3),
    ("ct_nw", -8.5, GALLERY, 6.5),
    ("ct_dais", 0.0, DAIS.height, 1.5),
    ("w10_in", 7.0, GALLERY, 6.5),
    ("w10_out", 7.0, GALLERY, 10.0),
    // Down the Penstock Tunnel
    ("pt_top", 0.0, GALLERY, -8.5),
    ("pt_mid", 0.0, FOOT + 2.0, -13.0),
    ("pt_foot", -1.0, FOOT, -18.5),
    ("w11_in", -1.5, FOOT, -22.0),
    ("w11_out", -5.0, FOOT, -22.0),
    ("pt_bot", 0.0, FOOT, -26.5),
    // The Turbine Hall: round the deck, up its steps and across it
    ("tu_n", 0.0, FOOT, -30.5),
    ("tu_nw", -7.5, FOOT, -31.0),
    ("tu_ne", 7.5, FOOT, -31.0),
    ("w12_in", -7.0, FOOT, -29.5),
    ("w12_out", -7.0, FOOT, -26.0),
    ("w13_in", -8.5, FOOT, -34.0),
    ("w13_out", -12.0, FOOT, -34.0),
    ("w15_in", 8.5, FOOT, -32.0),
    ("w15_out", 12.0, FOOT, -32.0),
    ("tu_w1", -7.5, FOOT, -37.0),
    ("tu_w2", -7.5, FOOT, -44.0),
    ("tu_w3", -7.5, FOOT, -49.0),
    ("w14_in", -8.5, FOOT, -50.0),
    ("w14_out", -12.0, FOOT, -50.0),
    ("tu_sw", -7.5, FOOT, -53.5),
    ("tu_s", 0.0, FOOT, -53.5),
    ("tu_se", 8.75, FOOT, -54.0),
    ("tu_e3", 8.75, FOOT, -50.5),
    ("tu_e2", 7.5, FOOT, -46.0),
    ("tu_e1", 7.5, FOOT, -37.0),
    ("tu_deck_n", 0.0, TURBINE_DECK.height, -37.5),
    ("tu_deck_c", 0.0, TURBINE_DECK.height, -42.0),
    ("tu_deck_w", -3.5, TURBINE_DECK.height, -42.0),
    ("tu_deck_s", 0.0, TURBINE_DECK.height, -46.5),
    // The Switchgear Room, round and between the rows of cabinets
    ("sw_w", 12.0, FOOT, -46.0),
    ("sw_nw", 13.0, FOOT, -42.5),
    ("sw_sw", 13.0, FOOT, -49.5),
    ("sw_n", 18.25, FOOT, -42.5),
    ("sw_m", 18.25, FOOT, -46.0),
    ("sw_s", 18.25, FOOT, -49.5),
    ("sw_ne", 23.5, FOOT, -42.5),
    ("sw_se", 23.5, FOOT, -49.5),
    ("w16_in", 24.5, FOOT, -46.0),
    ("w16_out", 28.0, FOOT, -46.0),
    // Down the Spillway Stair
    ("ss_top", 41.0, GALLERY, -34.0),
    ("ss_mid", 41.0, FOOT + 2.0, -39.0),
    ("ss_foot", 41.0, FOOT, -45.0),
    ("ss_bot", 41.0, FOOT, -53.5),
    ("w17_in", 42.5, FOOT, -50.0),
    ("w17_out", 46.0, FOOT, -50.0),
    // The Drainage Gallery, from the top of its stairs at the west end along the toe
    ("dg_top", -41.0, GALLERY, -59.0),
    ("dg_edge", -38.7, GALLERY, -59.0),
    ("dg_mid", -34.0, FOOT + 2.0, -59.0),
    ("dg_foot", -28.0, FOOT, -59.0),
    ("dg_a", -20.0, FOOT, -59.0),
    ("w18_in", -20.0, FOOT, -60.5),
    ("w18_out", -20.0, FOOT, -64.0),
    ("dg_b", -10.0, FOOT, -59.0),
    ("dg_c", 0.0, FOOT, -58.5),
    ("dg_d", 10.0, FOOT, -58.5),
    ("dg_e", 20.0, FOOT, -59.0),
    ("w19_in", 20.0, FOOT, -60.5),
    ("w19_out", 20.0, FOOT, -64.0),
    ("dg_f", 30.0, FOOT, -59.0),
    ("dg_g", 41.0, FOOT, -58.5),
];

const OPEN: Gate = Gate::Open;

/// The edges, by node name. Barrier edges run from the first node to the second.
const EDGES: &[(&str, &str, Gate)] = {
    &[
        // The Crest Road
        ("cr_w", "cr_a", OPEN),
        ("cr_a", "cr_b", OPEN),
        ("cr_b", "cr_c", OPEN),
        ("cr_c", "cr_d", OPEN),
        ("cr_d", "cr_e", OPEN),
        ("cr_e", "cr_east", OPEN),
        ("cr_a", "w0_in", OPEN),
        ("cr_a", "w2_in", OPEN),
        ("cr_e", "w1_in", OPEN),
        ("cr_e", "w3_in", OPEN),
        ("w0_out", "w0_in", barrier(0)),
        ("w1_out", "w1_in", barrier(1)),
        ("w2_out", "w2_in", barrier(2)),
        ("w3_out", "w3_in", barrier(3)),
        ("cr_w", "th_e", Gate::Door(zones::CREST_ROAD, zones::TOWER_HEAD)),
        ("cr_east", "sg_w", Gate::Door(zones::CREST_ROAD, zones::SPILLWAY_GATEHOUSE)),
        // The Tower Head
        ("th_e", "th_ne", OPEN),
        ("th_e", "th_se", OPEN),
        ("th_se", "th_s", OPEN),
        ("th_se", "th_sw", OPEN),
        ("th_s", "th_sw", OPEN),
        ("th_sw", "th_nw", OPEN),
        ("th_sw", "w4_in", OPEN),
        ("th_nw", "w4_in", OPEN),
        ("th_nw", "th_ne", OPEN),
        ("w4_out", "w4_in", barrier(4)),
        ("th_s", "gs_top", Gate::Door(zones::TOWER_HEAD, zones::GATE_SHAFT)),
        // The Spillway Gatehouse
        ("sg_w", "sg_nw", OPEN),
        ("sg_w", "sg_sw", OPEN),
        ("sg_sw", "sg_s", OPEN),
        ("sg_sw", "sg_se", OPEN),
        ("sg_s", "sg_se", OPEN),
        ("sg_se", "sg_ne", OPEN),
        ("sg_se", "w5_in", OPEN),
        ("sg_ne", "w5_in", OPEN),
        ("sg_ne", "sg_nw", OPEN),
        ("w5_out", "w5_in", barrier(5)),
        ("sg_s", "sp_top", Gate::Door(zones::SPILLWAY_GATEHOUSE, zones::SPILLWAY_GALLERY)),
        // The Gate Shaft
        ("gs_top", "gs_mid", OPEN),
        ("gs_mid", "gs_bot", OPEN),
        ("gs_bot", "w6_in", OPEN),
        ("w6_out", "w6_in", barrier(6)),
        ("gs_bot", "ig_j", Gate::Door(zones::GATE_SHAFT, zones::INTAKE_GALLERY)),
        // The Intake Gallery
        ("ig_j", "ig_a", OPEN),
        ("ig_a", "ig_b", OPEN),
        ("ig_b", "ig_c", OPEN),
        ("ig_c", "ig_e", OPEN),
        ("ig_b", "w7_in", OPEN),
        ("w7_out", "w7_in", barrier(7)),
        ("ig_j", "ig_s1", OPEN),
        ("ig_s1", "ig_s2", OPEN),
        ("ig_s2", "ig_s3", OPEN),
        ("ig_s3", "w8_in", OPEN),
        ("w8_out", "w8_in", barrier(8)),
        ("ig_s3", "ig_s4", OPEN),
        ("ig_s4", "ig_s5", OPEN),
        ("ig_s5", "ig_bot", OPEN),
        ("ig_e", "ct_w", Gate::Door(zones::INTAKE_GALLERY, zones::CONTROL_ROOM)),
        ("ig_bot", "dg_top", Gate::Door(zones::DRAINAGE_GALLERY, zones::INTAKE_GALLERY)),
        // The Spillway Gallery
        ("sp_w", "sp_a", OPEN),
        ("sp_a", "sp_b", OPEN),
        ("sp_b", "sp_c", OPEN),
        ("sp_c", "sp_j", OPEN),
        ("sp_j", "sp_up", OPEN),
        ("sp_up", "sp_mid", OPEN),
        ("sp_mid", "sp_top", OPEN),
        ("sp_j", "sp_s1", OPEN),
        ("sp_s1", "sp_s2", OPEN),
        ("sp_s2", "w9_in", OPEN),
        ("w9_out", "w9_in", barrier(9)),
        ("sp_s2", "sp_s3", OPEN),
        ("sp_s3", "sp_s4", OPEN),
        ("sp_w", "ct_e", Gate::Door(zones::SPILLWAY_GALLERY, zones::CONTROL_ROOM)),
        ("sp_s4", "ss_top", Gate::Door(zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR)),
        // The Control Room
        ("ct_w", "ct_sw", OPEN),
        ("ct_w", "ct_nw", OPEN),
        ("ct_sw", "ct_sw_in", OPEN),
        ("ct_sw_in", "ct_s", OPEN),
        ("ct_s", "ct_se_in", OPEN),
        ("ct_se_in", "ct_se", OPEN),
        ("ct_se", "ct_e", OPEN),
        ("ct_e", "ct_ne", OPEN),
        ("ct_ne", "w10_in", OPEN),
        ("w10_in", "ct_ne_in", OPEN),
        ("ct_ne_in", "ct_n", OPEN),
        ("ct_n", "ct_nw_in", OPEN),
        ("ct_nw_in", "ct_nw", OPEN),
        ("ct_sw_in", "ct_nw_in", OPEN),
        ("ct_se_in", "ct_ne_in", OPEN),
        ("ct_n", "ct_dais", OPEN),
        ("w10_out", "w10_in", barrier(10)),
        ("ct_s", "pt_top", Gate::Door(zones::CONTROL_ROOM, zones::PENSTOCK_TUNNEL)),
        // The Penstock Tunnel
        ("pt_top", "pt_mid", OPEN),
        ("pt_mid", "pt_foot", OPEN),
        ("pt_foot", "w11_in", OPEN),
        ("pt_foot", "pt_bot", OPEN),
        ("w11_in", "pt_bot", OPEN),
        ("w11_out", "w11_in", barrier(11)),
        ("pt_bot", "tu_n", Gate::Door(zones::PENSTOCK_TUNNEL, zones::TURBINE_HALL)),
        // The Turbine Hall
        ("tu_n", "tu_nw", OPEN),
        ("tu_n", "tu_ne", OPEN),
        ("tu_nw", "w12_in", OPEN),
        ("tu_nw", "w13_in", OPEN),
        ("tu_nw", "tu_w1", OPEN),
        ("w13_in", "tu_w1", OPEN),
        ("tu_w1", "tu_w2", OPEN),
        ("tu_w2", "tu_w3", OPEN),
        ("tu_w3", "w14_in", OPEN),
        ("tu_w3", "tu_sw", OPEN),
        ("w14_in", "tu_sw", OPEN),
        ("tu_sw", "tu_s", OPEN),
        ("tu_s", "tu_se", OPEN),
        ("tu_se", "tu_e3", OPEN),
        ("tu_e3", "tu_e2", OPEN),
        ("tu_e2", "tu_e1", OPEN),
        ("tu_e1", "tu_ne", OPEN),
        ("tu_ne", "w15_in", OPEN),
        ("tu_e1", "w15_in", OPEN),
        ("tu_n", "tu_deck_n", OPEN),
        ("tu_deck_n", "tu_deck_c", OPEN),
        ("tu_deck_c", "tu_deck_w", OPEN),
        ("tu_deck_c", "tu_deck_s", OPEN),
        ("w12_out", "w12_in", barrier(12)),
        ("w13_out", "w13_in", barrier(13)),
        ("w14_out", "w14_in", barrier(14)),
        ("w15_out", "w15_in", barrier(15)),
        ("tu_e2", "sw_w", Gate::Door(zones::TURBINE_HALL, zones::SWITCHGEAR_ROOM)),
        ("tu_s", "dg_c", Gate::Door(zones::TURBINE_HALL, zones::DRAINAGE_GALLERY)),
        // The Switchgear Room
        ("sw_w", "sw_nw", OPEN),
        ("sw_w", "sw_sw", OPEN),
        ("sw_nw", "sw_n", OPEN),
        ("sw_sw", "sw_s", OPEN),
        ("sw_n", "sw_m", OPEN),
        ("sw_m", "sw_s", OPEN),
        ("sw_n", "sw_ne", OPEN),
        ("sw_s", "sw_se", OPEN),
        ("sw_ne", "w16_in", OPEN),
        ("sw_se", "w16_in", OPEN),
        ("w16_out", "w16_in", barrier(16)),
        // The Spillway Stair
        ("ss_top", "ss_mid", OPEN),
        ("ss_mid", "ss_foot", OPEN),
        ("ss_foot", "w17_in", OPEN),
        ("ss_foot", "ss_bot", OPEN),
        ("w17_in", "ss_bot", OPEN),
        ("w17_out", "w17_in", barrier(17)),
        ("ss_bot", "dg_g", Gate::Door(zones::SPILLWAY_STAIR, zones::DRAINAGE_GALLERY)),
        // The Drainage Gallery
        ("dg_top", "dg_edge", OPEN),
        ("dg_edge", "dg_mid", OPEN),
        ("dg_mid", "dg_foot", OPEN),
        ("dg_foot", "dg_a", OPEN),
        ("dg_a", "w18_in", OPEN),
        ("dg_a", "dg_b", OPEN),
        ("dg_b", "dg_c", OPEN),
        ("dg_c", "dg_d", OPEN),
        ("dg_d", "dg_e", OPEN),
        ("dg_e", "w19_in", OPEN),
        ("dg_e", "dg_f", OPEN),
        ("dg_f", "dg_g", OPEN),
        ("w18_out", "w18_in", barrier(18)),
        ("w19_out", "w19_in", barrier(19)),
    ]
};

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::maps::map::MapId;
    use crate::tuning::LAMP_REACH;

    fn dam() -> &'static Layout {
        MapId::Dam.layout()
    }

    /// The Dam's 12 Zones stand on three levels, and a Run starts on the Crest Road, up on the
    /// crest.
    #[test]
    fn the_dam_is_twelve_zones_on_three_levels_starting_on_the_crest_road() {
        let zones = dam().ids();
        assert_eq!(zones.len(), 12);
        assert_eq!(dam().start_zone(), zones::CREST_ROAD);
        let level = |zone: ZoneId| crate::maps::map::MapId::Dam.layout().floor(zone);
        assert_eq!(level(zones::CREST_ROAD), 2.0 * STOREY);
        for zone in [zones::TOWER_HEAD, zones::SPILLWAY_GATEHOUSE] {
            assert_eq!(level(zone), 2.0 * STOREY, "{} is on the crest", crate::maps::map::MapId::Dam.layout().zone_name(zone));
        }
        for zone in [zones::INTAKE_GALLERY, zones::SPILLWAY_GALLERY, zones::CONTROL_ROOM, zones::GATE_SHAFT] {
            assert_eq!(level(zone), STOREY, "{} is in the gallery", crate::maps::map::MapId::Dam.layout().zone_name(zone));
        }
        for zone in [zones::TURBINE_HALL, zones::SWITCHGEAR_ROOM, zones::DRAINAGE_GALLERY, zones::PENSTOCK_TUNNEL, zones::SPILLWAY_STAIR] {
            assert_eq!(level(zone), 0.0, "{} is at the foot", crate::maps::map::MapId::Dam.layout().zone_name(zone));
        }
    }

    #[test]
    fn the_dam_is_centred_on_the_origin() {
        let (min, max) = dam().plan;
        assert!((min.x + max.x) / 2.0 == 0.0);
    }

    /// Every Zone but the Crest Road has a ceiling: straight up from any of its path nodes there's
    /// solid within two storeys. The Crest Road is open to the sky.
    #[test]
    fn every_zone_but_the_crest_road_has_a_ceiling() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::nav::zone_at;
        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;

        let mut sim = Sim::on(MapId::Dam, 60.0, |_| {});
        let open: Vec<(String, Option<ZoneId>)> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                NODES
                    .iter()
                    .filter(|(name, ..)| !name.ends_with("_out"))
                    .map(|&(name, x, y, z)| (name, Vec3::new(x, y, z)))
                    .filter(|&(_, feet)| spatial.cast_ray(feet + Vec3::Y * 2.0, Dir3::Y, 2.0 * STOREY, true, &filter).is_none())
                    .map(|(name, feet)| (name.to_string(), zone_at(MapId::Dam, feet + Vec3::Y * 0.1)))
                    .collect::<Vec<_>>()
            })
            .unwrap();
        assert!(open.iter().all(|(_, zone)| *zone == Some(zones::CREST_ROAD)), "open to the sky: {open:?}");
        assert!(open.len() >= 7, "the Crest Road is open to the sky");
    }

    /// The floor Players can stand on in each indoor Zone, 1 m clear of the walls, as (min, max)
    /// rectangles in x and z about the origin. (The Zones' volumes are boxes round the galleries' bends,
    /// the dam's solid body included.)
    const WALKABLE: [(ZoneId, (f32, f32), (f32, f32)); 13] = [
        (zones::TOWER_HEAD, (-45.0, -31.0), (19.0, 31.0)),
        (zones::SPILLWAY_GATEHOUSE, (31.0, 45.0), (19.0, 31.0)),
        (zones::GATE_SHAFT, (-43.0, -39.0), (3.0, 17.0)),
        (zones::INTAKE_GALLERY, (-43.0, -11.0), (-3.0, 1.0)),
        (zones::INTAKE_GALLERY, (-43.0, -39.0), (-55.0, 1.0)),
        (zones::CONTROL_ROOM, (-9.0, 9.0), (-5.0, 7.0)),
        (zones::SPILLWAY_GALLERY, (11.0, 43.0), (-3.0, 1.0)),
        (zones::SPILLWAY_GALLERY, (39.0, 43.0), (-31.0, 17.0)),
        (zones::PENSTOCK_TUNNEL, (-2.0, 2.0), (-27.0, -7.0)),
        (zones::TURBINE_HALL, (-9.0, 9.0), (-55.0, -29.0)),
        (zones::SWITCHGEAR_ROOM, (11.0, 25.0), (-51.0, -41.0)),
        (zones::SPILLWAY_STAIR, (39.0, 43.0), (-55.0, -33.0)),
        (zones::DRAINAGE_GALLERY, (-43.0, 43.0), (-61.0, -57.0)),
    ];

    /// Every point of an indoor Zone's floor is within `LAMP_REACH` of a lamp in that Zone, so the
    /// Zone reads wholly lit once Powered.
    #[test]
    fn every_point_of_an_indoor_dam_floor_is_within_reach_of_a_lamp_in_its_zone() {
        let zones: std::collections::HashSet<_> = WALKABLE.iter().map(|w| w.0).collect();
        assert_eq!(zones.len(), 11, "every Zone but the Crest Road");
        for (zone, (x0, x1), (z0, z1)) in WALKABLE {
            let lamps: Vec<Vec2> = LAMPS.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let (nx, nz) = (((x1 - x0) / 0.25).ceil().max(1.0) as u32, ((z1 - z0) / 0.25).ceil().max(1.0) as u32);
            for i in 0..=nx {
                for j in 0..=nz {
                    let at = Vec2::new(x0 + (x1 - x0) * i as f32 / nx as f32, z0 + (z1 - z0) * j as f32 / nz as f32);
                    let nearest = lamps.iter().map(|lamp| lamp.distance(at)).fold(f32::MAX, f32::min);
                    assert!(nearest <= LAMP_REACH, "{at} in {zone:?} is {nearest} m from its nearest lamp");
                }
            }
        }
    }

    /// The Dam is roofed and in its own night: every Zone has a Material Set, only the Crest Road
    /// is outdoor, and the Look has a sky.
    #[test]
    fn the_dam_is_roofed_dressed_and_under_its_own_night_sky() {
        let layout = dam();
        assert!(layout.roofed && layout.dark());
        assert_eq!(layout.outdoor, &[zones::CREST_ROAD]);
        for &zone in layout.ids() {
            assert!(materials(MapId::Dam, Some(zone)).is_some(), "{zone:?} has no Material Set");
        }
        assert!(layout.look.sky_map.is_some());
        assert_eq!(layout.look.ambient(layout.dark()), 0.0);
    }

    /// The 14 Doors are all bought, at the layout's prices, and none waits for the Power.
    #[test]
    fn fourteen_bought_doors_at_their_prices_and_no_power_doors() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;

        let prices: HashMap<(ZoneId, ZoneId), u64> = HashMap::from([
            ((zones::CREST_ROAD, zones::TOWER_HEAD), 750),
            ((zones::CREST_ROAD, zones::SPILLWAY_GATEHOUSE), 750),
            ((zones::TOWER_HEAD, zones::GATE_SHAFT), 1000),
            ((zones::GATE_SHAFT, zones::INTAKE_GALLERY), 1000),
            ((zones::SPILLWAY_GATEHOUSE, zones::SPILLWAY_GALLERY), 1000),
            ((zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR), 1000),
            ((zones::INTAKE_GALLERY, zones::CONTROL_ROOM), 1250),
            ((zones::SPILLWAY_GALLERY, zones::CONTROL_ROOM), 1250),
            ((zones::CONTROL_ROOM, zones::PENSTOCK_TUNNEL), 1000),
            ((zones::PENSTOCK_TUNNEL, zones::TURBINE_HALL), 1250),
            ((zones::TURBINE_HALL, zones::SWITCHGEAR_ROOM), 1000),
            ((zones::TURBINE_HALL, zones::DRAINAGE_GALLERY), 1000),
            ((zones::DRAINAGE_GALLERY, zones::INTAKE_GALLERY), 1250),
            ((zones::SPILLWAY_STAIR, zones::DRAINAGE_GALLERY), 1000),
        ]);
        let mut sim = Sim::on(MapId::Dam, 60.0, |_| {});
        let doors: Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> = sim
            .world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.joins, door.price)).collect::<Vec<_>>())
            .unwrap();
        assert_eq!(doors.len(), 14);
        for (joins, price) in doors {
            let (a, b) = joins.expect("every Door joins two Zones");
            let want = prices.get(&(a, b)).or_else(|| prices.get(&(b, a)));
            assert_eq!(price, want.copied(), "the Door between {} and {}", crate::maps::map::MapId::Dam.layout().zone_name(a), crate::maps::map::MapId::Dam.layout().zone_name(b));
        }
    }

    /// The Doors between Zones that the path nodes cross.
    fn joins() -> Vec<(ZoneId, ZoneId)> {
        EDGES
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::Door(a, b) => Some((a, b)),
                _ => None,
            })
            .collect()
    }

    fn joined(a: ZoneId, b: ZoneId) -> bool {
        joins().iter().any(|&join| join == (a, b) || join == (b, a))
    }

    /// The crest has only two ways off it, and the foot ring along the toe closes a Train loop
    /// round the Control Room each side: down the Intake Gallery, or the Spillway Gallery and its
    /// Stair, along the Drainage Gallery, up through the Turbine Hall and the Penstock Tunnel.
    #[test]
    fn the_foot_ring_closes_both_loops_round_the_control_room() {
        let off_the_crest: Vec<_> = joins().into_iter().filter(|&(a, b)| a == zones::CREST_ROAD || b == zones::CREST_ROAD).collect();
        assert_eq!(off_the_crest.len(), 2);
        let west = [zones::CONTROL_ROOM, zones::INTAKE_GALLERY, zones::DRAINAGE_GALLERY, zones::TURBINE_HALL, zones::PENSTOCK_TUNNEL];
        let east = [zones::CONTROL_ROOM, zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR, zones::DRAINAGE_GALLERY, zones::TURBINE_HALL, zones::PENSTOCK_TUNNEL];
        for ring in [&west[..], &east[..]] {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                assert!(joined(a, b), "no Door between {} and {}", crate::maps::map::MapId::Dam.layout().zone_name(a), crate::maps::map::MapId::Dam.layout().zone_name(b));
            }
        }
    }

    /// Zombies come in only through Barriers: 4 on the Crest Road, 3 or 4 in the Turbine Hall, and
    /// 1 or 2 in every other Zone. There are no Risers and no Vents.
    #[test]
    fn barriers_only_four_on_the_crest_road() {
        assert!(dam().risers.is_empty());
        assert!(dam().vents.is_empty());
        for &zone in dam().ids() {
            let count = MapId::Dam.barriers().filter(|barrier| MapId::Dam.layout().windows[usize::from(barrier.0)].0 == zone).count();
            let want = match zone {
                zones::CREST_ROAD => 4..=4,
                zones::TURBINE_HALL => 3..=4,
                _ => 1..=2,
            };
            assert!(want.contains(&count), "{} has {count} Barriers", crate::maps::map::MapId::Dam.layout().zone_name(zone));
        }
    }

    /// Specials rise only on the Crest Road, in the Turbine Hall and in the Drainage Gallery, and
    /// Hellhounds land there most.
    #[test]
    fn specials_rise_on_the_crest_road_in_the_turbine_hall_and_in_the_drainage_gallery() {
        let mut zones: Vec<ZoneId> = dam().special_spawns.iter().map(|&(zone, _)| zone).collect();
        zones.dedup();
        assert_eq!(zones, [zones::CREST_ROAD, zones::TURBINE_HALL, zones::DRAINAGE_GALLERY]);
        for zone in [zones::CREST_ROAD, zones::TURBINE_HALL, zones::DRAINAGE_GALLERY] {
            assert_eq!(dam().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), 2);
        }
    }

    /// Six Box Locations, starting in the Gate Shaft, none on the crest or in the Control Room.
    #[test]
    fn six_box_locations_starting_in_the_gate_shaft() {
        let zones: Vec<ZoneId> = MapId::Dam.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(zones, [zones::GATE_SHAFT, zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR, zones::TURBINE_HALL, zones::DRAINAGE_GALLERY, zones::SWITCHGEAR_ROOM]);
    }

    /// The Dam's ways round: along the crest, down the Gate Shaft and along the Intake Gallery,
    /// down the Penstock Tunnel, onto the turbine deck, along the toe and up the Spillway Stair,
    /// round the Switchgear Room's cabinets, and up the Control Room's dais to Pack-a-Punch. A
    /// Zombie walks every one to the Player.
    #[test]
    fn a_zombie_follows_the_player_round_every_way_of_the_dam() {
        use crate::enemies::zombie::headless::follows;
        let ways = [
            ("along the crest into the Tower Head", at(10.0, CREST, 26.0), at(-38.0, CREST, 29.0)),
            ("down the Gate Shaft", at(-36.0, CREST, 21.0), at(-41.0, GALLERY, -1.0)),
            ("along the Intake Gallery into the Control Room", at(-41.0, GALLERY, -20.0), at(-8.0, GALLERY, 6.0)),
            ("up onto the dais", at(8.5, GALLERY, -4.5), at(0.0, DAIS.height, 1.0)),
            ("down the Penstock Tunnel", at(-8.0, GALLERY, 6.0), at(0.0, FOOT, -26.0)),
            ("onto the turbine deck", at(-7.5, FOOT, -52.0), at(2.0, TURBINE_DECK.height, -40.0)),
            ("round the breaker cabinets", at(7.5, FOOT, -46.0), at(23.5, FOOT, -46.0)),
            ("down the Drainage Gallery's stairs", at(-41.0, GALLERY, -48.0), at(-10.0, FOOT, -59.0)),
            ("along the toe and up the Spillway Stair", at(20.0, FOOT, -59.0), at(41.0, GALLERY, -26.0)),
            ("up the Spillway Gallery to the Gatehouse", at(28.0, GALLERY, -1.0), at(36.0, CREST, 29.0)),
        ];
        for (way, start, player) in ways {
            let (arrived, last) = follows(MapId::Dam, start, player);
            assert!(arrived, "{way}: last seen at {last}");
        }
    }
}

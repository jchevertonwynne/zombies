//! The Cove Map: a cliffside town on four levels, a storey apart, climbed by stairs from the beach
//! to a lighthouse on the cliff top. The sea lies to the south (-z) and the cliff climbs north.
//! Three Ziplines run from the lookouts: see `ZIPLINES`.
//!
//! - The Shore (y 0): the Sea Cave, the Shingle, the Strand and the Boathouse, side by side along
//!   the sea wall. A Run starts on the Strand.
//! - The Lower Town (y 4): the Washhouse, the Lower Lane, the Fish Market and the Taverna.
//! - The Upper Town (y 8): the Chapel, the Piazza, the Upper Lane and the Pensione.
//! - The Headland (y 12): the Lighthouse, the Lighthouse Yard, the Keeper's Cottage and the Battery.
//!
//! Seven flights of stairs climb from level to level. Each is owned by the Zone at its top: a
//! sunken well in that Zone's floor, a storey deep, with the flight rising out of it and its Door
//! at the foot, in the wall between the two levels. Five drops run beside five of those Doors, and
//! each is a one-way path-node edge gated on the Door beside it (`Gate::DoorDrop`), never a fixed
//! join, so a drop never wakes a Zone no Player has opened. Three towers (the Lighthouse, the
//! Chapel's bell tower and the Pensione) climb on from their Zone's floor to a lookout.
//!
//! The Power Switch is at the foot of the Lighthouse. Pack-a-Punch is in the Sea Cave, behind the
//! Power Door from the Shingle. Zombies come in only through Barriers: every window opens onto a
//! walled pocket of floor outside it.
//!
//! The whole Map is centred on the world's origin along x (ADR 0009).

pub mod zones;
pub(crate) mod setup;
use crate::maps::map::MapId;
use bevy::prelude::*;

use crate::enemies::nav::Gate;
use crate::enemies::sapper::SapperTiming;
use crate::maps::map::BarrierId;
use crate::maps::zipline::Zipline;
use crate::maps::zone::ZoneId;
use crate::tuning::*;
use crate::weapons::arsenal::WeaponId;

use super::build::{Builder, Gap};
use super::{Infill, Layout, Level, Pool, Prop, concat, PropKind, RaisedFloor, STOREY, Slope, Sunken, door, infill, materials, palette, prop};

/// The four levels.
const SHORE: f32 = 0.0;
const LOWER: f32 = STOREY;
const UPPER: f32 = 2.0 * STOREY;
const HEAD: f32 = 3.0 * STOREY;

/// How high a chalk outline's centre sits over its floor.
const CHALK: f32 = 1.5;

/// How wide the stairs are: the three with a Trap at their foot are as wide as the Dam's.
const FLIGHT: f32 = 4.0;
const TRAP_FLIGHT: f32 = 5.6;
/// How wide a flight inside a tower is.
const TOWER_FLIGHT: f32 = 3.6;
/// How far from its Door a trapped flight starts to climb, so the switches have a landing.
const LANDING: f32 = 3.0;
/// How long a flight of stairs is, for a storey.
const RUN: f32 = 8.0;

/// A point in the Cove, `x` along from its middle.
const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A spot on a wall or a floor's plan in the Cove, `x` along from its middle.
const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

const fn barrier(i: u8) -> Gate {
    Gate::Barrier(BarrierId(i))
}

const fn p(kind: PropKind, zone: ZoneId, x: f32, y: f32, z: f32, size: (f32, f32, f32)) -> Prop {
    prop(kind, zone, (x, y, z), size)
}

pub(super) const COVE: Layout = Layout {
    name: "Cove",
    blurb: "A cliffside town, climbed by stairs from the beach to its lighthouse.",
    tour: crate::tour::COVE,
    zones: zones::ZONES,
    machines: setup::MACHINES,
    dressing: setup::DRESSING,
    sound: crate::audio::ambience::Soundscape::SILENT,
    // Along the Strand, on the dry sand above the surf, in a row facing Quick Revive.
    seats: [at(-5.5, SHORE, -5.0), at(-2.5, SHORE, -5.0), at(0.5, SHORE, -5.0), at(3.5, SHORE, -5.0)],
    wall_weapons: &WALL_WEAPONS,
    windows: &WINDOWS,
    box_locations: &BOX_LOCATIONS,
    risers: &[],
    wading: &WADING_POINTS,
    hellhound_spawns: &HELLHOUND_SPAWNS,
    special_spawns: &SPECIAL_SPAWNS,
    vents: &[],
    raised_floors: &RAISED_FLOORS,
    infills: &INFILLS,
    slopes: &SLOPES,
    sunken: &SUNKEN,
    water: &POOLS,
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
    ziplines: &ZIPLINES,
    sapper: SapperTiming::DEFAULT,
    sections: &[],
    generators: &[],
    darkness: None,
    surge: None,
    charging: crate::maps::generator::ChargeRules::DEFAULT,
    outdoor: &[zones::STRAND, zones::SHINGLE, zones::LOWER_LANE, zones::FISH_MARKET, zones::PIAZZA, zones::UPPER_LANE, zones::LIGHTHOUSE_YARD, zones::BATTERY],
    roofed: true,
    // The sun low over the sea to the south-west (the sky's lines up with it), lighting the town's faces.
    outside: Some(super::Outside { floor: super::textures::Material::CobblestoneFloor02, wall: super::textures::Material::WhiteStucco }),
    sun: Vec3::new(0.6, -3.0, 0.8),
    look: crate::maps::look::GOLDEN_HOUR,
    lamp_style: super::LampStyle::Bulb,
    rail_style: super::RailStyle::Solid,
    bulb_zones: &[],
    plan: (Vec2::new(-70.0, -24.0), Vec2::new(70.0, 72.0)),
    build,
    file: None,
};

/// The Infills, one to three in each of the eight roofed or walled-in rooms, so no two share a
/// shape. Each keeps to the dry floor, clear of the pools and their recessed beds, the Wading
/// Points, the Doors, windows, Buyables and Spawn Points, and every path-node edge. (The Seats and
/// Quick Revive's plinth are on the open Strand, which has none.)
const INFILLS: [Infill; 16] = {
    [
        // The Sea Cave: a rock buttress in the north-east corner and a nib of rock out of the west
        // wall, over the tidal pool's back strip.
        infill(zones::SEA_CAVE, (-46.2, 3.6), (-44.0, 6.0)),
        infill(zones::SEA_CAVE, (-56.0, 0.4), (-55.0, 2.0)),
        // The Boathouse: a net locker in the north-west corner and a stove flue in the north-east.
        infill(zones::BOATHOUSE, (20.0, 3.4), (21.6, 6.0)),
        infill(zones::BOATHOUSE, (32.6, 4.0), (34.0, 6.0)),
        // The Washhouse: a copper boiler in the south-east corner and a linen press in the
        // north-west.
        infill(zones::WASHHOUSE, (-46.0, 6.0), (-44.0, 8.4)),
        infill(zones::WASHHOUSE, (-56.0, 21.6), (-54.6, 24.0)),
        // The Taverna: two nibs out of the south wall, either side of the table.
        infill(zones::TAVERNA, (21.0, 6.0), (22.4, 7.4)),
        infill(zones::TAVERNA, (13.5, 6.0), (14.8, 7.0)),
        // The Chapel: a vestry cupboard on the east wall behind the altar and a buttress on the south wall.
        infill(zones::CHAPEL, (-31.6, 41.0), (-30.0, 43.0)),
        infill(zones::CHAPEL, (-42.0, 24.0), (-40.6, 25.2)),
        // The Pensione: a chimney in the north-east corner and a linen cupboard on the west wall.
        infill(zones::PENSIONE, (33.0, 38.6), (34.0, 40.0)),
        infill(zones::PENSIONE, (18.0, 28.2), (19.4, 30.0)),
        // The Lighthouse: an oil store in the north-west corner and a buttress on the east wall.
        infill(zones::LIGHTHOUSE, (-56.0, 62.4), (-54.8, 64.0)),
        infill(zones::LIGHTHOUSE, (-41.6, 49.0), (-40.0, 50.8)),
        // The Keeper's Cottage: a chimney breast between the windows and a larder in the
        // south-west corner.
        infill(zones::KEEPERS_COTTAGE, (-3.8, 63.0), (-2.2, 64.0)),
        infill(zones::KEEPERS_COTTAGE, (-12.0, 44.0), (-10.0, 46.4)),
    ]
};

/// The Cove's three Ziplines, each from a lookout over the town's edge to a lower Zone: the
/// Lighthouse Line from the lantern gallery east over the wall to the Lighthouse Yard, the Belfry
/// Line from the belfry's south-east corner across the Chapel to the Piazza, and the Pensione Line
/// from the roof garden's south edge down to the Taverna's pergola deck. (The town's terraces stack
/// too steeply for a straight cable to clear three of them, so the first two stay on their own
/// terrace's side.)
const ZIPLINES: [Zipline; 3] = [
    Zipline { zone: zones::LIGHTHOUSE, from: at(-40.4, HEAD + 2.0 * STOREY, 60.0), to: at(-31.0, HEAD, 61.5), lands_in: zones::LIGHTHOUSE_YARD },
    Zipline { zone: zones::CHAPEL, from: at(-40.4, UPPER + 2.0 * STOREY, 40.6), to: at(-17.0, UPPER, 35.0), lands_in: zones::PIAZZA },
    Zipline { zone: zones::PENSIONE, from: at(32.5, UPPER + STOREY, 24.3), to: at(32.5, LOWER, 12.0), lands_in: zones::TAVERNA },
];

/// The chalk outlines: the cheap guns either side of Quick Revive in the Strand's sea wall, an SMG
/// in the Lower Lane, a shotgun in the Boathouse and the AK-74u in the Upper Lane.
const WALL_WEAPONS: [(WeaponId, ZoneId, Vec3, Vec2); 5] = [
    (WeaponId::M14, zones::STRAND, at(-5.0, SHORE + CHALK, -13.8), Vec2::Y),
    (WeaponId::Olympia, zones::STRAND, at(3.0, SHORE + CHALK, -13.8), Vec2::Y),
    (WeaponId::Mp40, zones::LOWER_LANE, at(-32.0, LOWER + CHALK, 19.8), Vec2::NEG_Y),
    (WeaponId::TrenchGun, zones::BOATHOUSE, at(33.8, SHORE + CHALK, -6.0), Vec2::NEG_X),
    (WeaponId::Ak74u, zones::UPPER_LANE, at(17.8, UPPER + CHALK, 40.0), Vec2::NEG_X),
];

/// The Box Locations, in order. Every Run starts the Box at the first, in the Taverna, two Doors
/// from the Strand either way round. None is on the Shore, in the Sea Cave or in the Lighthouse.
const BOX_LOCATIONS: [(ZoneId, Vec3, Vec2); 6] = [
    // Against the Taverna's west wall, south of its Door to the Fish Market.
    (zones::TAVERNA, at(6.65, LOWER, 9.0), Vec2::X),
    // Against the Washhouse's east wall.
    (zones::WASHHOUSE, at(-44.65, LOWER, 19.5), Vec2::NEG_X),
    // Against the Piazza's north wall, beside Juggernog.
    (zones::PIAZZA, at(-12.0, UPPER, 39.35), Vec2::NEG_Y),
    // Against the Pensione's west wall, south of its Door.
    (zones::PENSIONE, at(18.65, UPPER, 37.5), Vec2::X),
    // Against the Keeper's Cottage's south wall.
    (zones::KEEPERS_COTTAGE, at(-3.0, HEAD, 44.65), Vec2::Y),
    // Against the Battery's west wall, north of its Door.
    (zones::BATTERY, at(6.65, HEAD, 59.5), Vec2::X),
];

/// The 27 windows, each opening onto a pocket of floor walled in outside it: storm-drain grilles
/// and huts in the sea wall, house windows over the lanes and the Piazza, the embrasures and
/// the cottage's windows on the Headland.
pub(super) const WINDOWS: [(ZoneId, Vec3, Vec2); 27] = [
    // 0-3: the sea wall.
    (zones::SHINGLE, at(-34.0, SHORE, -14.0), Vec2::NEG_Y),
    (zones::STRAND, at(-14.0, SHORE, -14.0), Vec2::NEG_Y),
    (zones::STRAND, at(10.0, SHORE, -14.0), Vec2::NEG_Y),
    (zones::BOATHOUSE, at(27.0, SHORE, -14.0), Vec2::NEG_Y),
    // 4-10: the Lower Town.
    (zones::WASHHOUSE, at(-56.0, LOWER, 14.0), Vec2::NEG_X),
    (zones::LOWER_LANE, at(-38.0, LOWER, 20.0), Vec2::Y),
    (zones::LOWER_LANE, at(-26.0, LOWER, 20.0), Vec2::Y),
    (zones::FISH_MARKET, at(-1.0, LOWER, 24.0), Vec2::Y),
    (zones::FISH_MARKET, at(4.0, LOWER, 24.0), Vec2::Y),
    (zones::TAVERNA, at(24.0, LOWER, 20.0), Vec2::Y),
    (zones::TAVERNA, at(30.0, LOWER, 20.0), Vec2::Y),
    // 11-19: the Upper Town.
    (zones::CHAPEL, at(-56.0, UPPER, 28.0), Vec2::NEG_X),
    (zones::CHAPEL, at(-56.0, UPPER, 33.0), Vec2::NEG_X),
    (zones::PIAZZA, at(-27.0, UPPER, 40.0), Vec2::Y),
    (zones::PIAZZA, at(-22.0, UPPER, 40.0), Vec2::Y),
    (zones::PIAZZA, at(-8.0, UPPER, 40.0), Vec2::Y),
    (zones::UPPER_LANE, at(9.0, UPPER, 24.0), Vec2::NEG_Y),
    (zones::UPPER_LANE, at(15.0, UPPER, 24.0), Vec2::NEG_Y),
    (zones::PENSIONE, at(24.0, UPPER, 40.0), Vec2::Y),
    (zones::PENSIONE, at(30.0, UPPER, 40.0), Vec2::Y),
    // 20-26: the Headland.
    (zones::LIGHTHOUSE, at(-50.0, HEAD, 64.0), Vec2::Y),
    (zones::LIGHTHOUSE_YARD, at(-30.0, HEAD, 64.0), Vec2::Y),
    (zones::LIGHTHOUSE_YARD, at(-22.0, HEAD, 64.0), Vec2::Y),
    (zones::KEEPERS_COTTAGE, at(-7.0, HEAD, 64.0), Vec2::Y),
    (zones::KEEPERS_COTTAGE, at(1.0, HEAD, 64.0), Vec2::Y),
    (zones::BATTERY, at(20.0, HEAD, 64.0), Vec2::Y),
    (zones::BATTERY, at(28.0, HEAD, 64.0), Vec2::Y),
];

/// The Hellhound Spawn Points: one in every Zone, and two each on the Strand, the Piazza and the
/// Lighthouse Yard.
const HELLHOUND_SPAWNS: [(ZoneId, Vec3); 19] = [
    (zones::STRAND, at(-8.0, SHORE, 0.0)),
    (zones::STRAND, at(10.0, SHORE, 0.0)),
    (zones::SEA_CAVE, at(-47.5, SHORE, 1.0)),
    (zones::SHINGLE, at(-30.0, SHORE, 2.5)),
    (zones::BOATHOUSE, at(24.0, SHORE, 0.0)),
    (zones::WASHHOUSE, at(-50.0, LOWER, 8.0)),
    (zones::LOWER_LANE, at(-28.0, LOWER, 11.5)),
    (zones::FISH_MARKET, at(-5.0, LOWER, 10.5)),
    (zones::TAVERNA, at(13.0, LOWER, 12.5)),
    (zones::CHAPEL, at(-44.0, UPPER, 31.0)),
    (zones::PIAZZA, at(-26.5, UPPER, 35.0)),
    (zones::PIAZZA, at(-8.0, UPPER, 27.5)),
    (zones::UPPER_LANE, at(3.0, UPPER, 33.0)),
    (zones::PENSIONE, at(21.5, UPPER, 36.0)),
    (zones::LIGHTHOUSE, at(-47.0, HEAD, 53.0)),
    (zones::LIGHTHOUSE_YARD, at(-24.0, HEAD, 52.0)),
    (zones::LIGHTHOUSE_YARD, at(-17.0, HEAD, 57.0)),
    (zones::KEEPERS_COTTAGE, at(-4.0, HEAD, 58.0)),
    (zones::BATTERY, at(17.5, HEAD, 52.0)),
];

/// The Special Spawn Points, where a Napalm or a Shrieker rises: the Strand, the Piazza, the
/// Lighthouse Yard and the Battery.
const SPECIAL_SPAWNS: [(ZoneId, Vec3); 4] = [
    (zones::STRAND, at(0.0, SHORE, 0.0)),
    (zones::PIAZZA, at(-26.5, UPPER, 35.0)),
    (zones::LIGHTHOUSE_YARD, at(-24.0, HEAD, 52.0)),
    (zones::BATTERY, at(17.5, HEAD, 52.0)),
];

/// The lamps: pendant bulbs under every roof, enough that no point of an indoor floor is further
/// than `LAMP_REACH` from one in its Zone (a test checks). The outdoor Zones have the sun.
const LAMPS: [(ZoneId, Vec3); 37] = [
    (zones::SEA_CAVE, at(-50.0, 3.4, -10.0)),
    (zones::SEA_CAVE, at(-50.0, 3.4, -4.0)),
    (zones::SEA_CAVE, at(-50.0, 3.4, 2.0)),
    (zones::BOATHOUSE, at(24.0, 3.4, -8.5)),
    (zones::BOATHOUSE, at(24.0, 3.4, 0.5)),
    (zones::BOATHOUSE, at(30.0, 3.4, -8.5)),
    (zones::BOATHOUSE, at(30.0, 3.4, 0.5)),
    (zones::WASHHOUSE, at(-50.0, 7.4, 9.7)),
    (zones::WASHHOUSE, at(-50.0, 7.4, 15.0)),
    (zones::WASHHOUSE, at(-50.0, 7.4, 20.3)),
    (zones::TAVERNA, at(11.3, 7.4, 10.0)),
    (zones::TAVERNA, at(11.3, 7.4, 16.0)),
    (zones::TAVERNA, at(20.0, 7.4, 10.0)),
    (zones::TAVERNA, at(20.0, 7.4, 16.0)),
    (zones::TAVERNA, at(28.7, 7.4, 10.0)),
    (zones::TAVERNA, at(28.7, 7.4, 16.0)),
    (zones::CHAPEL, at(-51.0, 11.4, 29.5)),
    (zones::CHAPEL, at(-51.0, 11.4, 38.5)),
    (zones::CHAPEL, at(-43.0, 11.4, 29.5)),
    (zones::CHAPEL, at(-43.0, 11.4, 38.5)),
    (zones::CHAPEL, at(-35.0, 11.4, 29.5)),
    (zones::CHAPEL, at(-35.0, 11.4, 38.5)),
    (zones::PENSIONE, at(22.5, 14.5, 28.5)),
    (zones::PENSIONE, at(22.5, 14.5, 35.5)),
    (zones::PENSIONE, at(29.5, 14.5, 28.5)),
    (zones::PENSIONE, at(29.5, 14.5, 35.5)),
    (zones::LIGHTHOUSE, at(-51.5, 17.5, 49.5)),
    (zones::LIGHTHOUSE, at(-51.5, 17.5, 58.5)),
    (zones::LIGHTHOUSE, at(-44.5, 17.5, 49.5)),
    (zones::LIGHTHOUSE, at(-44.5, 17.5, 58.5)),
    (zones::KEEPERS_COTTAGE, at(-7.0, 15.4, 49.5)),
    (zones::KEEPERS_COTTAGE, at(-7.0, 15.4, 58.5)),
    (zones::KEEPERS_COTTAGE, at(1.0, 15.4, 49.5)),
    (zones::KEEPERS_COTTAGE, at(1.0, 15.4, 58.5)),
    // Over the Chapel's belfry and bell landing, and the Lighthouse's lantern gallery.
    (zones::CHAPEL, at(-42.6, UPPER + 2.0 * STOREY - 0.6, 42.0)),
    (zones::CHAPEL, at(-54.4, UPPER + STOREY + 3.4, 40.0)),
    (zones::LIGHTHOUSE, at(-42.1, HEAD + 2.0 * STOREY + 3.0, 59.7)),
];

/// Rock, for the Sea Cave's shelf and the stairs; pale stone for the platforms; and flagstone for
/// the towers' landings.
const ROCK: Color = Color::srgb(0.3, 0.32, 0.34);
const STONE: Color = Color::srgb(0.66, 0.62, 0.54);
const FLAG: Color = Color::srgb(0.5, 0.48, 0.44);
const WHITE: Color = Color::srgb(0.92, 0.92, 0.9);

/// The Sea Cave's shelf of rock, the Pack-a-Punch's: steps up at its north end.
const SHELF: RaisedFloor = RaisedFloor { zone: zones::SEA_CAVE, min: v(-53.5, -11.0), max: v(-47.0, -3.0), height: SHORE + 0.6, colour: ROCK };
/// The Fish Market's seaward platform, a step up from the loggia floor, with the drop off its front.
const SEAWARD: RaisedFloor = RaisedFloor { zone: zones::FISH_MARKET, min: v(-2.0, 6.0), max: v(5.8, 11.0), height: LOWER + 0.5, colour: STONE };
/// The Battery's gun platform, with its ramp.
const GUNS: RaisedFloor = RaisedFloor { zone: zones::BATTERY, min: v(22.0, 54.0), max: v(32.0, 61.0), height: HEAD + 1.0, colour: STONE };
/// The Lighthouse's landing at the top of its first flight, and its lantern gallery.
const LIGHT_LANDING: RaisedFloor = RaisedFloor { zone: zones::LIGHTHOUSE, min: v(-55.8, 46.0), max: v(-52.0, 59.4), height: HEAD + STOREY, colour: WHITE };
const GALLERY: RaisedFloor = RaisedFloor { zone: zones::LIGHTHOUSE, min: v(-44.0, 55.6), max: v(-40.2, 63.8), height: HEAD + 2.0 * STOREY, colour: WHITE };
/// The Chapel's bell tower: the landing at the top of its first flight, and the belfry.
const BELL_LANDING: RaisedFloor = RaisedFloor { zone: zones::CHAPEL, min: v(-55.8, 36.4), max: v(-53.0, 43.8), height: UPPER + STOREY, colour: FLAG };
const BELFRY: RaisedFloor = RaisedFloor { zone: zones::CHAPEL, min: v(-45.0, 40.2), max: v(-40.2, 43.8), height: UPPER + 2.0 * STOREY, colour: FLAG };
/// The Pensione's roof garden, up its flight along the south wall.
const GARDEN: RaisedFloor = RaisedFloor { zone: zones::PENSIONE, min: v(28.0, 24.2), max: v(33.8, 37.0), height: UPPER + STOREY, colour: STONE };

const RAISED_FLOORS: [RaisedFloor; 8] = [SHELF, SEAWARD, GUNS, LIGHT_LANDING, GALLERY, BELL_LANDING, BELFRY, GARDEN];

/// How high the sea wall's parapet is between its windows: too high to jump onto.
const PARAPET: f32 = 1.6;

/// How deep the surf and the other shallow pools are: an ankle-deep film. Each pool's bed is
/// recessed this far into the floor of its Zone, so its surface lies exactly level with the
/// floor round it and never stands up out of it.
pub(super) const FILM: f32 = 0.1;
/// The surface of the surf and the sea: level with the beach at y 0.
const SURF: f32 = SHORE;
/// The surf's bed, recessed a `FILM` under the beach.
const SURF_BED: f32 = SHORE - FILM;
/// The sea's bed, 3 m under the beach: 3 m of water.
const SEA_BED: f32 = SHORE - 3.0;

/// The sea bed, a rimless Sunken floor in each Shore Zone along the south edge, out past the sea
/// wall to the plan's edge.
const SEA_BEDS: [Sunken; 4] = [
    Sunken { zone: zones::SEA_CAVE, min: v(-56.0, -24.0), max: v(-44.0, -14.0), depth: 3.0, rim: false },
    Sunken { zone: zones::SHINGLE, min: v(-44.0, -24.0), max: v(-22.0, -14.0), depth: 3.0, rim: false },
    Sunken { zone: zones::STRAND, min: v(-22.0, -24.0), max: v(20.0, -14.0), depth: 3.0, rim: false },
    Sunken { zone: zones::BOATHOUSE, min: v(20.0, -24.0), max: v(34.0, -14.0), depth: 3.0, rim: false },
];

/// The recess under each shallow pool, a `FILM` deep: the bed that lets its surface sit level with
/// the floor. Only the floor under the water is lowered; every Seat, Prop and perk machine stands
/// on the unrecessed floor, out of the pools (a test pins that).
const SHALLOW_BEDS: [Sunken; 12] = {
    let mut out = [SEA_BEDS[0]; 12];
    let mut i = 0;
    while i < 12 {
        let pool = SHALLOW_POOLS[i];
        out[i] = Sunken { zone: pool.zone, min: pool.min, max: pool.max, depth: FILM, rim: false };
        i += 1;
    }
    out
};

/// Every sunken floor: the stairwells, the sea bed and the shallow pools' beds.
const SUNKEN: [Sunken; 23] = concat(concat::<_, 7, 4, 11>(WELLS, SEA_BEDS), SHALLOW_BEDS);

/// A pool of `zone` across `min`..`max`, its surface at `level` over a bed at `bed`.
const fn pool(zone: ZoneId, min: Vec2, max: Vec2, level: f32, bed: f32) -> Pool {
    Pool { zone, min, max, level: Level::Still(level), bed }
}

/// The sea: 3 m deep over the sea bed, beyond the sea wall. Its pools stop short of the pockets
/// outside the windows (each 4 m wide, a dry floor in the sea), so the far band runs the whole
/// way along and the gaps between the pockets are filled in.
const fn sea(zone: ZoneId, x0: f32, z0: f32, x1: f32, z1: f32) -> Pool {
    pool(zone, v(x0, z0), v(x1, z1), SURF, SEA_BED)
}

/// A pool of shallow water over the beach: a `FILM` deep, in a bed recessed under it.
const fn shallow(zone: ZoneId, x0: f32, z0: f32, x1: f32, z1: f32) -> Pool {
    pool(zone, v(x0, z0), v(x1, z1), SURF, SURF_BED)
}

/// The pools. Shallow: the Strand's surf, the Shingle's surf and two rock pools, the Sea Cave's
/// tidal pool round its shelf, the Boathouse's slipway and the Washhouse's basin. Deep: the sea,
/// at the same level as the surf it meets, so the surface never steps.
const POOLS: [Pool; 24] = concat(SHALLOW_POOLS, SEA_POOLS);

const SHALLOW_POOLS: [Pool; 12] = {
    [
        // The Strand's surf, round a dry plinth of beach at the sea wall where Quick Revive stands.
        shallow(zones::STRAND, -22.0, -14.0, -2.4, -7.0),
        shallow(zones::STRAND, 0.4, -14.0, 20.0, -7.0),
        shallow(zones::STRAND, -2.4, -12.0, 0.4, -7.0),
        shallow(zones::SHINGLE, -44.0, -14.0, -22.0, -9.0),
        shallow(zones::SHINGLE, -39.0, -6.0, -34.0, -2.0),
        shallow(zones::SHINGLE, -31.0, -3.0, -26.0, 1.0),
        // The tidal pool: a strip each side of the shelf, and one at the foot of its steps.
        shallow(zones::SEA_CAVE, -56.0, -14.0, -44.0, -11.0),
        shallow(zones::SEA_CAVE, -56.0, -11.0, -53.5, -1.0),
        shallow(zones::SEA_CAVE, -47.0, -11.0, -44.0, -1.0),
        shallow(zones::SEA_CAVE, -53.5, -1.8, -47.0, 0.0),
        pool(zones::BOATHOUSE, v(22.5, -14.0), v(33.5, -8.0), SHORE, SURF_BED),
        pool(zones::WASHHOUSE, v(-53.5, 11.0), v(-46.5, 19.0), LOWER, LOWER - FILM),
    ]
};

const SEA_POOLS: [Pool; 12] = {
    [
        // The sea: the far band, then the gaps between the window pockets.
        sea(zones::SEA_CAVE, -56.0, -24.0, -44.0, -18.0),
        sea(zones::SHINGLE, -44.0, -24.0, -22.0, -18.0),
        sea(zones::STRAND, -22.0, -24.0, 20.0, -18.0),
        sea(zones::BOATHOUSE, 20.0, -24.0, 34.0, -18.0),
        sea(zones::SEA_CAVE, -56.0, -18.0, -44.0, -14.0),
        sea(zones::SHINGLE, -44.0, -18.0, -36.0, -14.0),
        sea(zones::SHINGLE, -32.0, -18.0, -22.0, -14.0),
        sea(zones::STRAND, -22.0, -18.0, -16.0, -14.0),
        sea(zones::STRAND, -12.0, -18.0, 8.0, -14.0),
        sea(zones::STRAND, 12.0, -18.0, 20.0, -14.0),
        sea(zones::BOATHOUSE, 20.0, -18.0, 25.0, -14.0),
        sea(zones::BOATHOUSE, 29.0, -18.0, 34.0, -14.0),
    ]
};

/// The Wading Points, on the bed under the surf: Strand 4 spread along its band, Shingle 2, the
/// Boathouse's slipway well 1 and the Sea Cave's tidal pool 1 (its back strip). Each is at least
/// `WADING_DEEP_CLEARANCE` from the sea and from dry sand; on the Strand's 7 m band and the
/// Shingle's 5 m one that leaves as much surf as there is between it and the beach.
const WADING_POINTS: [(ZoneId, Vec3); 8] = [
    (zones::STRAND, at(-17.0, SURF_BED, -12.4)),
    (zones::STRAND, at(-6.0, SURF_BED, -12.4)),
    (zones::STRAND, at(3.0, SURF_BED, -12.4)),
    (zones::STRAND, at(13.0, SURF_BED, -12.4)),
    (zones::SHINGLE, at(-40.0, SURF_BED, -11.5)),
    (zones::SHINGLE, at(-27.0, SURF_BED, -11.5)),
    (zones::BOATHOUSE, at(27.0, SURF_BED, -11.5)),
    (zones::SEA_CAVE, at(-47.5, SURF_BED, -12.5)),
];

/// The stairwells: each flight's well in the floor of the Zone at its top, a storey deep.
const WELLS: [Sunken; 7] = [
    // Sea Wall Steps, Strand to Fish Market.
    Sunken { zone: zones::FISH_MARKET, min: v(-12.0, 6.0), max: v(-8.0, 6.2 + RUN), depth: STOREY, rim: false },
    // Boathouse Stair, up to the Taverna's cellar.
    Sunken { zone: zones::TAVERNA, min: v(25.0, 6.0), max: v(29.0, 6.2 + RUN), depth: STOREY, rim: false },
    // Fishermen's Steps, Shingle to Lower Lane.
    Sunken { zone: zones::LOWER_LANE, min: v(-35.0, 6.0), max: v(-31.0, 6.2 + RUN), depth: STOREY, rim: false },
    // Long Stair, Fish Market to Piazza.
    Sunken { zone: zones::PIAZZA, min: v(-14.8, 24.0), max: v(-9.2, 24.0 + LANDING + RUN), depth: STOREY, rim: false },
    // Chapel Stair, Washhouse to Chapel.
    Sunken { zone: zones::CHAPEL, min: v(-52.8, 24.0), max: v(-47.2, 24.0 + LANDING + RUN), depth: STOREY, rim: false },
    // Pilgrims' Stair, Chapel to Lighthouse Yard.
    Sunken { zone: zones::LIGHTHOUSE_YARD, min: v(-37.0, 44.0), max: v(-33.0, 44.2 + RUN), depth: STOREY, rim: false },
    // Cliff Stair, Upper Lane to Battery.
    Sunken { zone: zones::BATTERY, min: v(9.2, 44.0), max: v(14.8, 44.0 + LANDING + RUN), depth: STOREY, rim: false },
];

/// The stairs. The seven between levels climb out of their wells; the others lead up to the Pack-a-
/// Punch's shelf, the Fish Market's platform and the Battery's guns, and up the three towers.
const SLOPES: [Slope; 15] = [
    Slope { zone: zones::FISH_MARKET, foot: at(-10.0, SHORE, 6.2), up: Vec2::Y, run: RUN, rise: STOREY, width: FLIGHT, steps: true, colour: ROCK },
    Slope { zone: zones::TAVERNA, foot: at(27.0, SHORE, 6.2), up: Vec2::Y, run: RUN, rise: STOREY, width: FLIGHT, steps: true, colour: ROCK },
    Slope { zone: zones::LOWER_LANE, foot: at(-33.0, SHORE, 6.2), up: Vec2::Y, run: RUN, rise: STOREY, width: FLIGHT, steps: true, colour: ROCK },
    Slope { zone: zones::PIAZZA, foot: at(-12.0, LOWER, 24.0 + LANDING), up: Vec2::Y, run: RUN, rise: STOREY, width: TRAP_FLIGHT, steps: true, colour: ROCK },
    Slope { zone: zones::CHAPEL, foot: at(-50.0, LOWER, 24.0 + LANDING), up: Vec2::Y, run: RUN, rise: STOREY, width: TRAP_FLIGHT, steps: true, colour: ROCK },
    Slope { zone: zones::LIGHTHOUSE_YARD, foot: at(-35.0, UPPER, 44.2), up: Vec2::Y, run: RUN, rise: STOREY, width: FLIGHT, steps: true, colour: ROCK },
    Slope { zone: zones::BATTERY, foot: at(12.0, UPPER, 44.0 + LANDING), up: Vec2::Y, run: RUN, rise: STOREY, width: TRAP_FLIGHT, steps: true, colour: ROCK },
    // The Lighthouse: up its south lane, and back along its north lane to the lantern gallery.
    Slope { zone: zones::LIGHTHOUSE, foot: at(-44.0, HEAD, 47.8), up: Vec2::NEG_X, run: RUN, rise: STOREY, width: TOWER_FLIGHT, steps: true, colour: WHITE },
    Slope { zone: zones::LIGHTHOUSE, foot: at(-52.0, HEAD + STOREY, 57.8), up: Vec2::X, run: RUN, rise: STOREY, width: TOWER_FLIGHT, steps: true, colour: WHITE },
    // The bell tower, the same way.
    Slope { zone: zones::CHAPEL, foot: at(-45.0, UPPER, 38.2), up: Vec2::NEG_X, run: RUN, rise: STOREY, width: TOWER_FLIGHT, steps: true, colour: FLAG },
    Slope { zone: zones::CHAPEL, foot: at(-53.0, UPPER + STOREY, 42.0), up: Vec2::X, run: RUN, rise: STOREY, width: TOWER_FLIGHT, steps: true, colour: FLAG },
    // The Pensione's, up to its roof garden.
    Slope { zone: zones::PENSIONE, foot: at(20.0, UPPER, 26.0), up: Vec2::X, run: RUN, rise: STOREY, width: TOWER_FLIGHT, steps: true, colour: STONE },
    // Up onto the Pack-a-Punch's shelf, the Fish Market's platform and the Battery's guns.
    Slope { zone: zones::SEA_CAVE, foot: at(-50.25, SHORE, -1.8), up: Vec2::NEG_Y, run: 1.2, rise: 0.6, width: 3.0, steps: true, colour: ROCK },
    Slope { zone: zones::FISH_MARKET, foot: at(1.9, LOWER, 12.2), up: Vec2::NEG_Y, run: 1.2, rise: 0.5, width: 3.0, steps: true, colour: STONE },
    Slope { zone: zones::BATTERY, foot: at(27.0, HEAD, 50.4), up: Vec2::Y, run: 3.6, rise: 1.0, width: 3.0, steps: true, colour: STONE },
];

/// The Props. Most stand flush against a wall; the islands to run round are the Piazza's fountain
/// and the Fish Market's slabs.
const PROPS: &[Prop] = {
    use PropKind::*;
    &[
        // The Strand: upturned fishing boats and net-drying frames along the sea wall and the ends.
        p(Counter, zones::STRAND, -18.0, SHORE, -5.9, (4.0, 1.4, 1.8)),
        p(Counter, zones::STRAND, 15.5, SHORE, -5.9, (4.0, 1.4, 1.8)),
        p(Shelf, zones::STRAND, -21.5, SHORE, 1.5, (0.4, 2.2, 3.0)),
        p(Shelf, zones::STRAND, 19.6, SHORE, 0.5, (0.4, 2.2, 3.0)),
        // The Shingle: rock outcrops and a lobster pot.
        p(Rubble, zones::SHINGLE, -38.0, SHORE, -8.0, (1.6, 1.5, 1.6)),
        p(Rubble, zones::SHINGLE, -28.0, SHORE, -8.0, (1.6, 1.5, 1.6)),
        p(Crate, zones::SHINGLE, -37.0, SHORE, 1.0, (1.0, 1.0, 1.0)),
        // The Boathouse: an oar rack and a crate of buoys.
        p(Shelf, zones::BOATHOUSE, 33.4, SHORE, 2.0, (0.8, 2.2, 3.0)),
        p(Crate, zones::BOATHOUSE, 21.2, SHORE, -11.0, (1.0, 1.0, 1.0)),
        // The Sea Cave: stalagmites flanking the Pack-a-Punch, and the smugglers' crates.
        p(Pillar, zones::SEA_CAVE, -52.5, SHORE + 0.6, -8.0, (0.9, 2.5, 0.9)),
        p(Pillar, zones::SEA_CAVE, -48.0, SHORE + 0.6, -8.0, (0.9, 2.5, 0.9)),
        p(Crate, zones::SEA_CAVE, -54.9, SHORE, 5.0, (1.8, 1.6, 1.8)),
        // The Washhouse: scrubbing stones.
        p(Counter, zones::WASHHOUSE, -55.2, LOWER, 8.5, (1.0, 1.3, 3.0)),
        // The Lower Lane: a parked moped, crates and a house's flower pots.
        p(Crate, zones::LOWER_LANE, -24.5, LOWER, 7.5, (1.2, 1.2, 1.2)),
        p(Shelf, zones::LOWER_LANE, -43.5, LOWER, 17.5, (0.8, 2.2, 2.5)),
        // The Fish Market: marble slabs, and ice crates.
        p(Counter, zones::FISH_MARKET, -6.0, LOWER, 19.5, (2.4, 1.0, 1.2)),
        p(Counter, zones::FISH_MARKET, -6.0, LOWER, 12.5, (2.4, 1.0, 1.2)),
        p(Crate, zones::FISH_MARKET, -18.8, LOWER, 19.0, (1.2, 1.2, 1.2)),
        // The Taverna: a bar, a table and wine barrels.
        p(Counter, zones::TAVERNA, 9.0, LOWER, 17.5, (1.4, 1.2, 3.0)),
        p(Table, zones::TAVERNA, 18.0, LOWER, 7.0, (1.6, 0.9, 1.0)),
        p(Barrel, zones::TAVERNA, 33.2, LOWER, 7.5, (0.9, 1.0, 0.9)),
        // The Chapel: pews, and the altar.
        p(Bench, zones::CHAPEL, -36.0, UPPER, 37.5, (3.0, 0.9, 0.7)),
        p(Bench, zones::CHAPEL, -36.5, UPPER, 26.5, (3.0, 0.9, 0.7)),
        p(Altar, zones::CHAPEL, -32.0, UPPER, 38.5, (1.6, 1.0, 2.4)),
        // The Piazza: the fountain, about 5 m across, and the war memorial.
        p(Barrel, zones::PIAZZA, -21.0, UPPER, 32.0, (5.0, 1.4, 5.0)),
        p(Pillar, zones::PIAZZA, -14.0, UPPER, 37.8, (0.9, 2.6, 0.9)),
        // The Upper Lane: stacked crates and a handcart.
        p(Crate, zones::UPPER_LANE, -2.9, UPPER, 39.0, (1.6, 1.4, 1.6)),
        p(Counter, zones::UPPER_LANE, 11.0, UPPER, 36.0, (1.2, 1.0, 2.0)),
        // The Pensione: planters on the roof garden.
        p(Crate, zones::PENSIONE, 33.0, UPPER + STOREY, 28.0, (1.2, 0.9, 1.2)),
        p(Crate, zones::PENSIONE, 33.0, UPPER + STOREY, 36.0, (1.2, 0.9, 1.2)),
        // The Lighthouse Yard: oil drums, a flagpole and a fog bell on a frame.
        p(Barrel, zones::LIGHTHOUSE_YARD, -39.2, HEAD, 58.2, (0.9, 1.1, 0.9)),
        p(Barrel, zones::LIGHTHOUSE_YARD, -39.2, HEAD, 60.2, (0.9, 1.1, 0.9)),
        p(Pillar, zones::LIGHTHOUSE_YARD, -14.0, HEAD, 46.0, (0.5, 6.0, 0.5)),
        p(Shelf, zones::LIGHTHOUSE_YARD, -26.0, HEAD, 44.5, (2.4, 2.2, 0.5)),
        // The Keeper's Cottage: a kitchen table and a bunk.
        p(Table, zones::KEEPERS_COTTAGE, 2.5, HEAD, 59.0, (1.6, 0.9, 1.0)),
        p(Counter, zones::KEEPERS_COTTAGE, 4.8, HEAD, 48.5, (1.0, 1.3, 2.0)),
        // The Battery: two old cannon on the gun platform, and a stack of shot.
        p(Machine, zones::BATTERY, 24.5, HEAD + 1.0, 58.5, (1.2, 1.1, 3.0)),
        p(Machine, zones::BATTERY, 29.5, HEAD + 1.0, 58.5, (1.2, 1.1, 3.0)),
        p(Sandbags, zones::BATTERY, 13.0, HEAD, 61.0, (2.4, 1.0, 0.8)),
    ]
};

/// A stretch of wall along x at `z`, from `x0` to `x1`, with gaps at absolute `x`.
fn xwall(b: &mut Builder, (x0, x1): (f32, f32), z: f32, y0: f32, height: f32, gaps: Vec<(f32, Gap)>) {
    b.wall(v(x0, z), v(x1, z), y0, height, &gaps.into_iter().map(|(x, gap)| (x - x0, gap)).collect::<Vec<_>>());
}

/// A stretch of wall along z at `x`, from `z0` to `z1`, with gaps at absolute `z`.
fn zwall(b: &mut Builder, x: f32, (z0, z1): (f32, f32), y0: f32, height: f32, gaps: Vec<(f32, Gap)>) {
    b.wall(v(x, z0), v(x, z1), y0, height, &gaps.into_iter().map(|(z, gap)| (z - z0, gap)).collect::<Vec<_>>());
}

/// A roof over `min`..`max`, a plain slab on top of the walls at `y`.
fn roof(b: &mut Builder, zone: ZoneId, min: Vec2, max: Vec2, y: f32) {
    let (size, mid) = (max - min, (min + max) / 2.0);
    // In the Zone's wall material, as the ceiling drawn under it is, so the two never show a seam.
    let material = materials(MapId::Cove, Some(zone)).map(|set| set.wall);
    b.block_in(Vec3::new(size.x, 0.3, size.y), Vec3::new(mid.x, y + 0.15, mid.y), palette(MapId::Cove, Some(zone)).trim, material);
}

/// A rail along the edge of a lookout, `min`..`max`, standing on `y`.
fn rail(b: &mut Builder, min: Vec2, max: Vec2, y: f32, colour: Color) {
    let (size, mid) = (max - min, (min + max) / 2.0);
    b.block(Vec3::new(size.x.max(0.2), 1.6, size.y.max(0.2)), Vec3::new(mid.x, y + 0.8, mid.y), colour);
}

/// How far a window's pocket reaches out from its wall, and how wide it is along it.
const POCKET: f32 = 4.0;
/// How tall the walls round a pocket are: too tall to jump, so nothing is knocked out of it.
const POCKET_WALL: f32 = 2.6;

/// A pocket of floor outside the window at `centre` looking `out`, where Zombies gather: solid down
/// to the ground, with a wall round its three open sides.
fn pocket(b: &mut Builder, centre: Vec3, out: Vec2) {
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

/// The walls and Doors of the four levels, the roofs and the pockets outside the windows.
fn build(b: &mut Builder) {
    const H: f32 = STOREY;
    // The Shore: the sea wall with its windows, the cliffs either end, and the walls between. The
    // wall stands full height where there are windows, chalk outlines and Quick Revive, and is a
    // low parapet between, so the sea shows over it.
    xwall(b, (-56.0, -37.0), -14.0, SHORE, PARAPET, vec![]);
    xwall(b, (-37.0, -31.0), -14.0, SHORE, H, vec![(-34.0, Gap::Window)]);
    xwall(b, (-31.0, -17.0), -14.0, SHORE, PARAPET, vec![]);
    xwall(b, (-17.0, 13.0), -14.0, SHORE, H, vec![(-14.0, Gap::Window), (10.0, Gap::Window)]);
    xwall(b, (13.0, 24.0), -14.0, SHORE, PARAPET, vec![]);
    xwall(b, (24.0, 30.0), -14.0, SHORE, H, vec![(27.0, Gap::Window)]);
    xwall(b, (30.0, 34.0), -14.0, SHORE, PARAPET, vec![]);
    zwall(b, -56.0, (-14.0, 6.0), SHORE, H, vec![]);
    zwall(b, 34.0, (-14.0, 6.0), SHORE, H, vec![]);
    zwall(b, -44.0, (-14.0, 6.0), SHORE, H, vec![(-4.0, Gap::Door(Some((zones::SEA_CAVE, zones::SHINGLE)), None))]);
    zwall(b, -22.0, (-14.0, 6.0), SHORE, H, vec![(-4.0, door(zones::SHINGLE, zones::STRAND, DOOR_PRICE_STRAND_SHINGLE))]);
    zwall(b, 20.0, (-14.0, 6.0), SHORE, H, vec![(-4.0, door(zones::STRAND, zones::BOATHOUSE, DOOR_PRICE_STRAND_BOATHOUSE))]);
    // The wall up to the Lower Town, with the foot of three flights of stairs in it.
    xwall(
        b,
        (-56.0, 34.0),
        6.0,
        SHORE,
        H,
        vec![
            (-33.0, door(zones::SHINGLE, zones::LOWER_LANE, DOOR_PRICE_SHINGLE_LOWER_LANE)),
            (-10.0, door(zones::STRAND, zones::FISH_MARKET, DOOR_PRICE_STRAND_FISH_MARKET)),
            (27.0, door(zones::BOATHOUSE, zones::TAVERNA, DOOR_PRICE_BOATHOUSE_TAVERNA)),
        ],
    );
    roof(b, zones::SEA_CAVE, v(-56.0, -14.0), v(-44.0, 6.0), SHORE + H);
    roof(b, zones::BOATHOUSE, v(20.0, -14.0), v(34.0, 6.0), SHORE + H);

    // The Lower Town: the front wall over the one below, the ends, and the walls between.
    xwall(b, (-56.0, -44.0), 6.0, LOWER, H, vec![]);
    xwall(b, (-44.0, -42.0), 6.0, LOWER, H, vec![]);
    // The Lower Lane's west end is a lip over the Shingle.
    xwall(b, (-38.0, -20.0), 6.0, LOWER, H, vec![]);
    xwall(b, (-20.0, -2.0), 6.0, LOWER, H, vec![]);
    // The Fish Market's seaward platform is open along its front.
    xwall(b, (6.0, 34.0), 6.0, LOWER, H, vec![]);
    zwall(b, -56.0, (6.0, 24.0), LOWER, H, vec![(14.0, Gap::Window)]);
    zwall(b, -44.0, (6.0, 24.0), LOWER, H, vec![(13.0, door(zones::LOWER_LANE, zones::WASHHOUSE, DOOR_PRICE_LOWER_LANE_WASHHOUSE))]);
    zwall(b, -20.0, (6.0, 24.0), LOWER, H, vec![(13.0, door(zones::FISH_MARKET, zones::LOWER_LANE, DOOR_PRICE_FISH_MARKET_LOWER_LANE))]);
    zwall(b, 6.0, (6.0, 24.0), LOWER, H, vec![(13.0, door(zones::FISH_MARKET, zones::TAVERNA, DOOR_PRICE_FISH_MARKET_TAVERNA))]);
    zwall(b, 34.0, (6.0, 20.0), LOWER, H, vec![]);
    xwall(b, (-44.0, -20.0), 20.0, LOWER, H, vec![(-38.0, Gap::Window), (-26.0, Gap::Window)]);
    xwall(b, (6.0, 34.0), 20.0, LOWER, H, vec![(24.0, Gap::Window), (30.0, Gap::Window)]);
    // The wall up to the Upper Town, with the foot of two flights of stairs in it and the Fish
    // Market's windows over the Upper Lane's cellars.
    xwall(
        b,
        (-56.0, 34.0),
        24.0,
        LOWER,
        H,
        vec![
            (-50.0, door(zones::WASHHOUSE, zones::CHAPEL, DOOR_PRICE_WASHHOUSE_CHAPEL)),
            (-12.0, door(zones::FISH_MARKET, zones::PIAZZA, DOOR_PRICE_FISH_MARKET_PIAZZA)),
            (-1.0, Gap::Window),
            (4.0, Gap::Window),
        ],
    );
    roof(b, zones::WASHHOUSE, v(-56.0, 6.0), v(-44.0, 24.0), LOWER + H);
    // The pergola deck at the east end is open to the sky, where the Pensione Line comes down.
    roof(b, zones::TAVERNA, v(6.0, 6.0), v(30.0, 20.0), LOWER + H);

    // The Upper Town.
    xwall(b, (-56.0, -30.0), 24.0, UPPER, H, vec![]);
    // The Piazza's balustrade has a gap over the Fish Market.
    xwall(b, (-30.0, -20.0), 24.0, UPPER, H, vec![]);
    xwall(b, (-16.0, -4.0), 24.0, UPPER, H, vec![]);
    xwall(b, (-4.0, 18.0), 24.0, UPPER, H, vec![(9.0, Gap::Window), (15.0, Gap::Window)]);
    // The Pensione's roof garden is as high as its walls, so they stand over it.
    // Low over the south edge of the roof garden where the Pensione Line leaves it.
    xwall(b, (18.0, 31.0), 24.0, UPPER, H + 4.0, vec![]);
    xwall(b, (31.0, 34.0), 24.0, UPPER, 3.0, vec![]);
    // The bell tower's landings are as high as the walls, so the Chapel's west wall stands over them.
    zwall(b, -56.0, (24.0, 44.0), UPPER, 2.0 * STOREY + 2.0, vec![(28.0, Gap::Window), (33.0, Gap::Window)]);
    zwall(b, -30.0, (24.0, 44.0), UPPER, H, vec![(32.0, door(zones::CHAPEL, zones::PIAZZA, DOOR_PRICE_CHAPEL_PIAZZA))]);
    zwall(b, -4.0, (24.0, 44.0), UPPER, H, vec![(32.0, door(zones::PIAZZA, zones::UPPER_LANE, DOOR_PRICE_PIAZZA_UPPER_LANE))]);
    zwall(b, 18.0, (24.0, 44.0), UPPER, H, vec![(32.0, door(zones::UPPER_LANE, zones::PENSIONE, DOOR_PRICE_UPPER_LANE_PENSIONE))]);
    zwall(b, 34.0, (24.0, 40.0), UPPER, H + 4.0, vec![]);
    xwall(b, (-30.0, -4.0), 40.0, UPPER, H, vec![(-27.0, Gap::Window), (-22.0, Gap::Window), (-8.0, Gap::Window)]);
    xwall(b, (18.0, 34.0), 40.0, UPPER, H + 4.0, vec![(24.0, Gap::Window), (30.0, Gap::Window)]);
    // The wall up to the Headland, with the foot of two flights of stairs in it.
    xwall(
        b,
        (-56.0, 34.0),
        44.0,
        UPPER,
        H,
        vec![
            (-35.0, door(zones::CHAPEL, zones::LIGHTHOUSE_YARD, DOOR_PRICE_CHAPEL_LIGHTHOUSE_YARD)),
            (12.0, door(zones::UPPER_LANE, zones::BATTERY, DOOR_PRICE_UPPER_LANE_BATTERY)),
        ],
    );
    // The bell tower is solid under its second flight, so nothing is lost beneath it. The Chapel
    // is open to the sky above the nave, which keeps the tower open and the drop clear.
    for (x0, x1, top) in [(-53.0, -50.0, 12.0), (-50.0, -48.0, 13.0), (-48.0, -46.0, 14.0), (-46.0, -45.0, 14.5)] {
        b.block_in(Vec3::new(x1 - x0, top - UPPER, 3.6), Vec3::new((x0 + x1) / 2.0, (UPPER + top) / 2.0, 42.0), FLAG, materials(MapId::Cove, Some(zones::CHAPEL)).map(|set| set.floor));
    }

    // The Headland: the lighthouse is a tower, tall enough for its lantern gallery.
    let tall = 2.0 * STOREY + 2.0;
    xwall(b, (-56.0, -40.0), 44.0, HEAD, tall, vec![]);
    xwall(b, (-40.0, -39.5), 44.0, HEAD, H, vec![]);
    // The Lighthouse Yard's lip over the Chapel's back court.
    xwall(b, (-37.5, -12.0), 44.0, HEAD, H, vec![]);
    xwall(b, (-12.0, 6.0), 44.0, HEAD, H, vec![]);
    xwall(b, (6.0, 15.5), 44.0, HEAD, H, vec![]);
    // The Battery's rampart has a gap over the Upper Lane.
    xwall(b, (17.5, 34.0), 44.0, HEAD, H, vec![]);
    zwall(b, -56.0, (44.0, 64.0), HEAD, tall, vec![]);
    // The east wall is low where the Lighthouse Line leaves the lantern gallery over it.
    zwall(b, -40.0, (44.0, 57.0), HEAD, tall, vec![(54.0, door(zones::LIGHTHOUSE_YARD, zones::LIGHTHOUSE, DOOR_PRICE_YARD_LIGHTHOUSE))]);
    zwall(b, -40.0, (57.0, 63.0), HEAD, 5.0, vec![]);
    zwall(b, -40.0, (63.0, 64.0), HEAD, tall, vec![]);
    zwall(b, -12.0, (44.0, 64.0), HEAD, H, vec![(54.0, door(zones::LIGHTHOUSE_YARD, zones::KEEPERS_COTTAGE, DOOR_PRICE_YARD_KEEPERS_COTTAGE))]);
    zwall(b, 6.0, (44.0, 64.0), HEAD, H, vec![(54.0, door(zones::KEEPERS_COTTAGE, zones::BATTERY, DOOR_PRICE_KEEPERS_COTTAGE_BATTERY))]);
    zwall(b, 34.0, (44.0, 64.0), HEAD, H, vec![]);
    xwall(b, (-56.0, -40.0), 64.0, HEAD, tall, vec![(-50.0, Gap::Window)]);
    xwall(b, (-40.0, -12.0), 64.0, HEAD, H, vec![(-30.0, Gap::Window), (-22.0, Gap::Window)]);
    xwall(b, (-12.0, 6.0), 64.0, HEAD, H, vec![(-7.0, Gap::Window), (1.0, Gap::Window)]);
    xwall(b, (6.0, 34.0), 64.0, HEAD, H, vec![(20.0, Gap::Window), (28.0, Gap::Window)]);
    roof(b, zones::KEEPERS_COTTAGE, v(-12.0, 44.0), v(6.0, 64.0), HEAD + H);

    // A balustrade along each side of every stairwell, so that nothing walks over a well's rim
    // and back down onto its stairs: a Zombie at the top of a flight heading across the corner of
    // its well would otherwise keep stepping into it and out again.
    for well in &WELLS {
        let (floor, length) = (MapId::Cove.layout().floor(well.zone), well.max.y - well.min.y);
        let paint = palette(MapId::Cove, Some(well.zone)).trim;
        for x in [well.min.x + 0.1, well.max.x - 0.1] {
            b.block_in(Vec3::new(0.2, 1.1, length), Vec3::new(x, floor + 0.55, (well.min.y + well.max.y) / 2.0), paint, materials(MapId::Cove, Some(well.zone)).map(|set| set.wall));
        }
    }

    // Rails round the lookouts: the lantern gallery, the belfry and the roof garden.
    let rail_paint = palette(MapId::Cove, Some(zones::LIGHTHOUSE)).trim;
    rail(b, v(-44.0, 55.4), v(-40.2, 55.6), GALLERY.height, rail_paint);
    rail(b, v(-44.2, 59.6), v(-44.0, 63.8), GALLERY.height, rail_paint);
    // The lantern gallery's east side is open for the Lighthouse Line, between two rails.
    rail(b, v(-40.4, 55.6), v(-40.2, 58.8), GALLERY.height, rail_paint);
    rail(b, v(-40.4, 61.2), v(-40.2, 63.8), GALLERY.height, rail_paint);
    // The belfry's south-east corner is open for the Belfry Line.
    rail(b, v(-45.0, 39.8), v(-41.8, 40.0), BELFRY.height, rail_paint);
    rail(b, v(-40.4, 41.6), v(-40.2, 43.8), BELFRY.height, rail_paint);
    let garden_rail = palette(MapId::Cove, Some(zones::PENSIONE)).trim;
    rail(b, v(28.0, 36.8), v(33.8, 37.0), GARDEN.height, garden_rail);
    rail(b, v(33.6, 24.2), v(33.8, 37.0), GARDEN.height, garden_rail);
    rail(b, v(28.0, 27.8), v(28.2, 37.0), GARDEN.height, garden_rail);
    // The south edge, over the low wall, with a gap for the line.
    rail(b, v(31.0, 24.4), v(32.0, 24.6), GARDEN.height, garden_rail);
    rail(b, v(33.0, 24.4), v(33.8, 24.6), GARDEN.height, garden_rail);

    // A pocket of floor outside every window, walled in, where Zombies gather.
    for &(_, centre, out) in &WINDOWS {
        pocket(b, centre, out);
    }
}

/// The path nodes: a name, then where a Zombie's feet stand there (x, y, z).
const NODES: &[(&str, f32, f32, f32)] = &[
    // The Sea Cave, round the Pack-a-Punch's shelf
    ("sc_nw", -53.5, SHORE, 3.5),
    ("sc_ne", -47.0, SHORE, 3.5),
    ("sc_step", -50.25, SURF_BED, -0.5),
    ("sc_shelf", -50.25, SHORE + 0.6, -5.5),
    ("sc_shelf2", -50.25, SHORE + 0.6, -8.5),
    ("sc_w", -55.2, SURF_BED, -6.0),
    ("sc_sw", -55.0, SURF_BED, -12.6),
    ("sc_se", -46.0, SURF_BED, -12.6),
    ("sc_e", -45.6, SURF_BED, -4.0),
    // The Shingle
    ("sh_w", -42.5, SHORE, -4.0),
    ("sh_c", -33.0, SHORE, -4.0),
    ("sh_e", -23.5, SHORE, -4.0),
    ("sh_nw", -40.0, SHORE, 3.0),
    ("sh_n", -33.0, SHORE, 4.4),
    ("sh_ne", -27.0, SHORE, 3.0),
    ("w0_in", -34.0, SURF_BED, -12.4),
    ("w0_out", -34.0, SHORE, -16.0),
    ("sh_sw", -40.0, SURF_BED, -11.0),
    ("sh_se", -27.0, SURF_BED, -11.0),
    // The Strand
    ("st_w", -20.5, SHORE, -4.0),
    ("st_a", -12.0, SHORE, -4.0),
    ("st_b", -4.0, SHORE, -4.0),
    ("st_c", 4.0, SHORE, -4.0),
    ("st_d", 12.0, SHORE, -4.0),
    ("st_e", 18.5, SHORE, -4.0),
    ("st_nw", -17.0, SHORE, 3.0),
    ("st_n", -10.0, SHORE, 4.4),
    ("st_nm", 0.0, SHORE, 3.0),
    ("st_nc", 7.0, SHORE, 3.0),
    ("st_ne", 14.0, SHORE, 3.0),
    ("w1_in", -14.0, SURF_BED, -12.4),
    ("w1_out", -14.0, SHORE, -16.0),
    ("st_s1", -6.0, SURF_BED, -11.0),
    ("st_s2", 3.0, SURF_BED, -11.0),
    ("w2_in", 10.0, SURF_BED, -12.4),
    ("w2_out", 10.0, SHORE, -16.0),
    // The Boathouse
    ("bo_w", 21.8, SHORE, -4.0),
    ("bo_c", 27.0, SHORE, -4.0),
    ("bo_e", 32.0, SHORE, -4.0),
    ("bo_n", 27.0, SHORE, 4.4),
    ("bo_nw", 23.0, SHORE, 2.0),
    ("bo_ne", 31.0, SHORE, 2.0),
    ("w3_in", 27.0, SURF_BED, -12.4),
    ("w3_out", 27.0, SHORE, -16.0),
    ("bo_sw", 23.0, SURF_BED, -10.0),
    ("bo_se", 31.5, SURF_BED, -10.0),
    // The Washhouse
    ("wa_sw", -52.5, LOWER, 9.5),
    ("wa_se", -47.0, LOWER, 9.5),
    ("w4_in", -54.4, LOWER, 14.5),
    ("w4_out", -58.0, LOWER, 14.0),
    ("wa_e", -45.6, LOWER, 13.0),
    ("wa_nw", -53.0, LOWER, 19.5),
    ("wa_n", -50.0, LOWER, 21.8),
    ("wa_ne", -47.0, LOWER, 19.5),
    // The Lower Lane: its west lip over the Shingle, and up from the Fishermen's Steps
    ("ll_dtop", -40.0, LOWER, 7.3),
    ("ll_w", -42.2, LOWER, 13.0),
    ("w5_in", -38.0, LOWER, 18.4),
    ("w5_out", -38.0, LOWER, 22.0),
    ("ll_foot", -33.0, SHORE + 0.2, 6.6),
    ("ll_mid", -33.0, SHORE + 2.0, 10.2),
    ("ll_top", -33.0, LOWER, 15.2),
    ("w6_in", -26.0, LOWER, 18.4),
    ("w6_out", -26.0, LOWER, 22.0),
    ("ll_e", -21.8, LOWER, 13.0),
    ("ll_se", -26.0, LOWER, 9.5),
    // The Fish Market: up from the Strand, round the slabs, and the seaward platform
    ("fm_w", -18.2, LOWER, 13.0),
    ("fm_sw", -16.0, LOWER, 9.5),
    ("fm_foot", -10.0, SHORE + 0.2, 6.6),
    ("fm_mid", -10.0, SHORE + 2.0, 10.2),
    ("fm_top", -10.0, LOWER, 15.2),
    ("fm_a", -16.0, LOWER, 17.0),
    ("fm_nw", -17.0, LOWER, 21.3),
    ("fm_n", -12.0, LOWER, 21.6),
    ("fm_b", -3.0, LOWER, 17.0),
    ("fm_se", -5.5, LOWER, 8.5),
    ("w7_in", -1.0, LOWER, 22.4),
    ("w7_out", -1.0, LOWER, 26.0),
    ("w8_in", 4.0, LOWER, 22.4),
    ("w8_out", 4.0, LOWER, 26.0),
    ("fm_ps", 1.9, LOWER, 13.6),
    ("fm_plat", 0.5, LOWER + 0.5, 8.4),
    ("fm_e", 4.2, LOWER, 13.0),
    // The Taverna: up the Boathouse Stair, round the bar
    ("ta_w", 7.8, LOWER, 13.0),
    ("ta_s1", 12.0, LOWER, 9.5),
    ("ta_s2", 20.0, LOWER, 9.5),
    ("ta_s3", 31.5, LOWER, 9.5),
    ("tv_foot", 27.0, SHORE + 0.2, 6.6),
    ("tv_mid", 27.0, SHORE + 2.0, 10.2),
    ("tv_top", 27.0, LOWER, 15.2),
    ("ta_m1", 12.0, LOWER, 15.5),
    ("ta_m2", 20.0, LOWER, 15.5),
    ("ta_m3", 31.5, LOWER, 15.5),
    ("ta_n1", 16.0, LOWER, 18.4),
    ("w9_in", 24.0, LOWER, 18.4),
    ("w9_out", 24.0, LOWER, 22.0),
    ("w10_in", 30.0, LOWER, 18.4),
    ("w10_out", 30.0, LOWER, 22.0),
    // The Chapel: up the Chapel Stair, round the pews, and up the bell tower
    ("ch_lo", -50.0, LOWER, 25.6),
    ("ch_s1", -50.0, LOWER + 2.0, 31.0),
    ("ch_top", -50.0, UPPER, 35.7),
    ("w11_in", -54.4, UPPER, 28.0),
    ("w11_out", -58.0, UPPER, 28.0),
    ("w12_in", -54.4, UPPER, 33.0),
    ("w12_out", -58.0, UPPER, 33.0),
    ("ch_aw", -54.3, UPPER, 35.7),
    ("ch_sm", -44.0, UPPER, 27.0),
    ("ch_c", -38.0, UPPER, 30.0),
    ("ch_e", -31.8, UPPER, 32.0),
    ("ch_m", -42.0, UPPER, 35.0),
    ("ch_n", -35.0, UPPER, 42.2),
    ("ch_db", -38.5, UPPER, 41.4),
    ("ch_afoot", -43.8, UPPER, 38.2),
    ("ch_amid", -49.0, UPPER + 2.0, 38.2),
    ("ch_land", -54.4, UPPER + STOREY, 40.0),
    ("ch_bmid", -49.0, UPPER + 2.0 * STOREY - 2.0, 42.0),
    ("ch_bell", -43.5, UPPER + 2.0 * STOREY, 42.0),
    // The Piazza: round the fountain, up the Long Stair, and the balustrade's gap
    ("pr0", -16.8, UPPER, 32.0),
    ("pr1", -18.9, UPPER, 35.64),
    ("pr2", -23.1, UPPER, 35.64),
    ("pr3", -25.2, UPPER, 32.0),
    ("pr4", -23.1, UPPER, 28.36),
    ("pr5", -18.9, UPPER, 28.36),
    ("pi_w", -28.2, UPPER, 32.0),
    ("pi_sw", -27.0, UPPER, 26.6),
    ("w13_in", -27.0, UPPER, 38.4),
    ("w13_out", -27.0, UPPER, 42.0),
    ("w14_in", -22.0, UPPER, 38.4),
    ("w14_out", -22.0, UPPER, 42.0),
    ("w15_in", -8.0, UPPER, 38.4),
    ("w15_out", -8.0, UPPER, 42.0),
    ("pi_top", -12.0, UPPER, 35.8),
    ("pi_ne", -7.0, UPPER, 35.8),
    ("pi_e", -6.0, UPPER, 32.0),
    ("pi_se", -6.8, UPPER, 27.0),
    ("pi_dtop", -18.9, UPPER, 25.6),
    ("pi_lo", -12.0, LOWER, 25.6),
    ("pi_s1", -12.0, LOWER + 2.0, 31.0),
    // The Upper Lane
    ("ul_w", -2.2, UPPER, 32.0),
    ("ul_a", 3.0, UPPER, 28.5),
    ("ul_m", 6.5, UPPER, 34.0),
    ("w16_in", 9.0, UPPER, 25.6),
    ("w16_out", 9.0, UPPER, 22.0),
    ("w17_in", 15.0, UPPER, 25.6),
    ("w17_out", 15.0, UPPER, 22.0),
    ("ul_b", 3.0, UPPER, 39.0),
    ("ul_n", 12.0, UPPER, 41.6),
    ("ul_d", 16.5, UPPER, 40.8),
    ("ul_e", 16.2, UPPER, 32.0),
    // The Pensione: up the flight along its south wall to the roof garden
    ("pe_w", 19.8, UPPER, 32.0),
    ("pe_foot", 20.4, UPPER + 0.2, 26.0),
    ("pe_mid", 24.0, UPPER + 2.0, 26.0),
    ("pe_gate", 29.2, UPPER + STOREY, 26.0),
    ("pe_g1", 31.5, UPPER + STOREY, 29.5),
    ("pe_g2", 31.5, UPPER + STOREY, 34.0),
    ("pe_a", 23.5, UPPER, 34.0),
    ("pe_c", 26.0, UPPER, 31.0),
    ("w18_in", 24.0, UPPER, 38.4),
    ("w18_out", 24.0, UPPER, 42.0),
    ("w19_in", 30.0, UPPER, 38.4),
    ("w19_out", 30.0, UPPER, 42.0),
    // The Lighthouse: up its south lane, the landing, and back along the north lane to the gallery
    ("lh_d", -41.8, HEAD, 54.0),
    ("lh_foot", -42.8, HEAD, 47.8),
    ("lh_a1", -46.0, HEAD + 1.0, 47.8),
    ("lh_top", -52.5, HEAD + STOREY, 47.8),
    ("lh_land", -54.0, HEAD + STOREY, 52.0),
    ("lh_b0", -53.4, HEAD + STOREY, 57.8),
    ("lh_b1", -48.0, HEAD + STOREY + 2.0, 57.8),
    ("lh_gal", -42.2, HEAD + 2.0 * STOREY, 57.8),
    ("lh_gal2", -42.2, HEAD + 2.0 * STOREY, 61.8),
    ("lh_m", -48.0, HEAD, 52.5),
    ("lh_s1", -42.0, HEAD, 45.2),
    ("lh_s2", -49.0, HEAD, 45.2),
    ("lh_s3", -54.5, HEAD, 45.2),
    ("w20_in", -50.0, HEAD, 62.4),
    ("w20_out", -50.0, HEAD, 66.0),
    ("lh_nw", -54.0, HEAD, 61.8),
    // The Lighthouse Yard: up the Pilgrims' Stair, the lip over the Chapel, and the gate
    ("yd_foot", -35.0, UPPER + 0.2, 44.6),
    ("yd_mid", -35.0, UPPER + 2.0, 48.2),
    ("yd_top", -35.0, HEAD, 52.7),
    ("yd_w", -38.2, HEAD, 54.0),
    ("yd_dtop", -38.5, HEAD, 46.2),
    ("yd_a", -28.0, HEAD, 49.0),
    ("yd_b", -20.0, HEAD, 49.0),
    ("yd_e", -13.8, HEAD, 54.0),
    ("yd_m", -25.0, HEAD, 56.0),
    ("yd_nw", -35.5, HEAD, 59.5),
    ("w21_in", -30.0, HEAD, 62.4),
    ("w21_out", -30.0, HEAD, 66.0),
    ("w22_in", -22.0, HEAD, 62.4),
    ("w22_out", -22.0, HEAD, 66.0),
    ("yd_ne", -16.0, HEAD, 60.5),
    // The Keeper's Cottage
    ("co_w", -10.2, HEAD, 54.0),
    ("co_c", -3.0, HEAD, 54.0),
    ("co_e", 4.2, HEAD, 54.0),
    ("co_sw", -7.0, HEAD, 48.5),
    ("co_se", 1.0, HEAD, 48.5),
    ("w23_in", -7.0, HEAD, 62.4),
    ("w23_out", -7.0, HEAD, 66.0),
    ("w24_in", 1.0, HEAD, 62.4),
    ("w24_out", 1.0, HEAD, 66.0),
    // The Battery: up the Cliff Stair, round to the gun platform and its ramp
    ("ba_w", 7.8, HEAD, 54.0),
    ("ba_nw", 8.5, HEAD, 57.5),
    ("ba_lo", 12.0, UPPER, 45.4),
    ("ba_mid", 12.0, UPPER + 2.0, 51.0),
    ("ba_top", 12.0, HEAD, 55.8),
    ("ba_c", 18.0, HEAD, 57.0),
    ("w25_in", 20.0, HEAD, 62.4),
    ("w25_out", 20.0, HEAD, 66.0),
    ("w26_in", 28.0, HEAD, 62.4),
    ("w26_out", 28.0, HEAD, 66.0),
    ("ba_dtop", 16.5, HEAD, 46.2),
    ("ba_a", 21.0, HEAD, 49.0),
    ("ba_rf", 27.0, HEAD, 49.6),
    ("ba_b", 32.8, HEAD, 49.0),
    ("ba_e", 33.2, HEAD, 56.5),
    ("ba_r", 27.0, HEAD + 0.5, 52.2),
    ("ba_p0", 27.0, HEAD + 1.0, 55.4),
    ("ba_plat", 27.0, HEAD + 1.0, 58.0),
    ("ba_pw", 23.0, HEAD + 1.0, 55.4),
    ("ba_pw2", 23.0, HEAD + 1.0, 59.0),
    ("ba_pe", 31.0, HEAD + 1.0, 55.4),
    ("ba_pe2", 31.0, HEAD + 1.0, 59.0),
];

const OPEN: Gate = Gate::Open;

/// The edges, by node name. Barrier edges run from the first node to the second.
const EDGES: &[(&str, &str, Gate)] = {
    &[
        // The Sea Cave
        ("sc_nw", "sc_ne", OPEN),
        ("sc_nw", "sc_w", OPEN),
        ("sc_ne", "sc_e", OPEN),
        ("sc_e", "sc_se", OPEN),
        ("sc_se", "sc_sw", OPEN),
        ("sc_sw", "sc_w", OPEN),
        ("sc_nw", "sc_step", OPEN),
        ("sc_ne", "sc_step", OPEN),
        ("sc_step", "sc_shelf", OPEN),
        ("sc_shelf", "sc_shelf2", OPEN),
        ("sc_e", "sh_w", Gate::Door(zones::SEA_CAVE, zones::SHINGLE)),
        // The Shingle
        ("sh_w", "sh_c", OPEN),
        ("sh_c", "sh_e", OPEN),
        ("sh_w", "sh_nw", OPEN),
        ("sh_nw", "sh_n", OPEN),
        ("sh_n", "sh_ne", OPEN),
        ("sh_ne", "sh_e", OPEN),
        ("sh_c", "sh_n", OPEN),
        ("sh_w", "sh_sw", OPEN),
        ("sh_sw", "w0_in", OPEN),
        ("w0_in", "sh_se", OPEN),
        ("sh_se", "sh_e", OPEN),
        ("sh_c", "w0_in", OPEN),
        ("w0_out", "w0_in", barrier(0)),
        ("sh_e", "st_w", Gate::Door(zones::SHINGLE, zones::STRAND)),
        ("sh_n", "ll_foot", Gate::Door(zones::SHINGLE, zones::LOWER_LANE)),
        // The Strand
        ("st_w", "st_a", OPEN),
        ("st_a", "st_b", OPEN),
        ("st_b", "st_c", OPEN),
        ("st_c", "st_d", OPEN),
        ("st_d", "st_e", OPEN),
        ("st_w", "st_nw", OPEN),
        ("st_nw", "st_n", OPEN),
        ("st_n", "st_nm", OPEN),
        ("st_nm", "st_nc", OPEN),
        ("st_nc", "st_ne", OPEN),
        ("st_ne", "st_e", OPEN),
        ("st_a", "st_nw", OPEN),
        ("st_a", "st_n", OPEN),
        ("st_b", "st_nm", OPEN),
        ("st_c", "st_nc", OPEN),
        ("st_d", "st_ne", OPEN),
        ("st_a", "w1_in", OPEN),
        ("w1_in", "st_s1", OPEN),
        ("st_s1", "st_b", OPEN),
        ("st_s1", "st_s2", OPEN),
        ("st_s2", "st_c", OPEN),
        ("st_s2", "w2_in", OPEN),
        ("w2_in", "st_d", OPEN),
        ("w1_out", "w1_in", barrier(1)),
        ("w2_out", "w2_in", barrier(2)),
        ("st_e", "bo_w", Gate::Door(zones::STRAND, zones::BOATHOUSE)),
        ("st_n", "fm_foot", Gate::Door(zones::STRAND, zones::FISH_MARKET)),
        // The Boathouse
        ("bo_w", "bo_c", OPEN),
        ("bo_c", "bo_e", OPEN),
        ("bo_c", "bo_n", OPEN),
        ("bo_w", "bo_nw", OPEN),
        ("bo_nw", "bo_n", OPEN),
        ("bo_n", "bo_ne", OPEN),
        ("bo_ne", "bo_e", OPEN),
        ("bo_c", "w3_in", OPEN),
        ("bo_w", "bo_sw", OPEN),
        ("bo_sw", "w3_in", OPEN),
        ("w3_in", "bo_se", OPEN),
        ("bo_se", "bo_e", OPEN),
        ("w3_out", "w3_in", barrier(3)),
        ("bo_n", "tv_foot", Gate::Door(zones::BOATHOUSE, zones::TAVERNA)),
        // The Washhouse
        ("wa_sw", "wa_se", OPEN),
        ("wa_se", "wa_e", OPEN),
        ("wa_sw", "w4_in", OPEN),
        ("w4_in", "wa_nw", OPEN),
        ("wa_nw", "wa_n", OPEN),
        ("wa_n", "wa_ne", OPEN),
        ("wa_ne", "wa_e", OPEN),
        ("w4_in", "wa_e", OPEN),
        ("w4_out", "w4_in", barrier(4)),
        ("wa_e", "ll_w", Gate::Door(zones::WASHHOUSE, zones::LOWER_LANE)),
        ("wa_n", "ch_lo", Gate::Door(zones::WASHHOUSE, zones::CHAPEL)),
        // The Lower Lane
        ("ll_dtop", "ll_w", OPEN),
        ("ll_w", "w5_in", OPEN),
        ("w5_in", "ll_top", OPEN),
        ("ll_foot", "ll_mid", OPEN),
        ("ll_mid", "ll_top", OPEN),
        ("ll_top", "w6_in", OPEN),
        ("ll_top", "ll_e", OPEN),
        ("w6_in", "ll_e", OPEN),
        ("ll_e", "ll_se", OPEN),
        ("w5_out", "w5_in", barrier(5)),
        ("w6_out", "w6_in", barrier(6)),
        ("ll_dtop", "sh_nw", Gate::DoorDrop(zones::SHINGLE, zones::LOWER_LANE)),
        ("ll_e", "fm_w", Gate::Door(zones::LOWER_LANE, zones::FISH_MARKET)),
        // The Fish Market
        ("fm_w", "fm_sw", OPEN),
        ("fm_w", "fm_a", OPEN),
        ("fm_foot", "fm_mid", OPEN),
        ("fm_mid", "fm_top", OPEN),
        ("fm_a", "fm_top", OPEN),
        ("fm_top", "fm_b", OPEN),
        ("fm_se", "fm_b", OPEN),
        ("fm_a", "fm_nw", OPEN),
        ("fm_nw", "fm_n", OPEN),
        ("fm_top", "fm_n", OPEN),
        ("fm_n", "w7_in", OPEN),
        ("w7_in", "w8_in", OPEN),
        ("fm_b", "w7_in", OPEN),
        ("fm_b", "fm_ps", OPEN),
        ("fm_ps", "fm_e", OPEN),
        ("fm_ps", "fm_plat", OPEN),
        ("w8_in", "fm_e", OPEN),
        ("w7_out", "w7_in", barrier(7)),
        ("w8_out", "w8_in", barrier(8)),
        ("fm_plat", "st_nm", Gate::DoorDrop(zones::STRAND, zones::FISH_MARKET)),
        ("fm_e", "ta_w", Gate::Door(zones::FISH_MARKET, zones::TAVERNA)),
        ("fm_n", "pi_lo", Gate::Door(zones::FISH_MARKET, zones::PIAZZA)),
        // The Taverna
        ("ta_w", "ta_s1", OPEN),
        ("ta_w", "ta_m1", OPEN),
        ("ta_s1", "ta_s2", OPEN),
        ("ta_s1", "ta_m1", OPEN),
        ("ta_s2", "ta_m2", OPEN),
        ("ta_m1", "ta_m2", OPEN),
        ("ta_m2", "tv_top", OPEN),
        ("tv_foot", "tv_mid", OPEN),
        ("tv_mid", "tv_top", OPEN),
        ("tv_top", "ta_m3", OPEN),
        ("ta_m3", "ta_s3", OPEN),
        ("ta_m2", "w9_in", OPEN),
        ("w9_in", "w10_in", OPEN),
        ("ta_m3", "w10_in", OPEN),
        ("ta_m1", "ta_n1", OPEN),
        ("ta_n1", "w9_in", OPEN),
        ("w9_out", "w9_in", barrier(9)),
        ("w10_out", "w10_in", barrier(10)),
        // The Chapel
        ("ch_lo", "ch_s1", OPEN),
        ("ch_s1", "ch_top", OPEN),
        ("ch_top", "ch_aw", OPEN),
        ("ch_aw", "w12_in", OPEN),
        ("w12_in", "w11_in", OPEN),
        ("ch_top", "ch_m", OPEN),
        ("ch_m", "ch_sm", OPEN),
        ("ch_m", "ch_c", OPEN),
        ("ch_sm", "ch_c", OPEN),
        ("ch_c", "ch_e", OPEN),
        ("ch_e", "ch_n", OPEN),
        ("ch_m", "ch_n", OPEN),
        ("ch_n", "ch_db", OPEN),
        ("ch_m", "ch_afoot", OPEN),
        ("ch_afoot", "ch_amid", OPEN),
        ("ch_amid", "ch_land", OPEN),
        ("ch_land", "ch_bmid", OPEN),
        ("ch_bmid", "ch_bell", OPEN),
        ("w11_out", "w11_in", barrier(11)),
        ("w12_out", "w12_in", barrier(12)),
        ("ch_e", "pi_w", Gate::Door(zones::CHAPEL, zones::PIAZZA)),
        ("ch_n", "yd_foot", Gate::Door(zones::CHAPEL, zones::LIGHTHOUSE_YARD)),
        // The Piazza
        ("pr0", "pr1", OPEN),
        ("pr1", "pr2", OPEN),
        ("pr2", "pr3", OPEN),
        ("pr3", "pr4", OPEN),
        ("pr4", "pr5", OPEN),
        ("pr5", "pr0", OPEN),
        ("pi_w", "pr3", OPEN),
        ("pi_w", "pi_sw", OPEN),
        ("pi_sw", "pr4", OPEN),
        ("w13_in", "w14_in", OPEN),
        ("w14_in", "pr2", OPEN),
        ("w13_in", "pi_w", OPEN),
        ("pi_top", "pr1", OPEN),
        ("pi_top", "w15_in", OPEN),
        ("pi_top", "pi_ne", OPEN),
        ("pi_ne", "w15_in", OPEN),
        ("pi_ne", "pi_e", OPEN),
        ("pi_e", "pi_se", OPEN),
        ("pr5", "pi_dtop", OPEN),
        ("pi_lo", "pi_s1", OPEN),
        ("pi_s1", "pi_top", OPEN),
        ("w13_out", "w13_in", barrier(13)),
        ("w14_out", "w14_in", barrier(14)),
        ("w15_out", "w15_in", barrier(15)),
        ("pi_dtop", "fm_nw", Gate::DoorDrop(zones::FISH_MARKET, zones::PIAZZA)),
        ("pi_e", "ul_w", Gate::Door(zones::PIAZZA, zones::UPPER_LANE)),
        // The Upper Lane
        ("ul_w", "ul_a", OPEN),
        ("ul_w", "ul_m", OPEN),
        ("ul_a", "ul_m", OPEN),
        ("ul_a", "w16_in", OPEN),
        ("ul_m", "w16_in", OPEN),
        ("w16_in", "w17_in", OPEN),
        ("w17_in", "ul_e", OPEN),
        ("ul_m", "ul_e", OPEN),
        ("ul_m", "ul_b", OPEN),
        ("ul_b", "ul_n", OPEN),
        ("ul_m", "ul_n", OPEN),
        ("ul_n", "ul_d", OPEN),
        ("ul_e", "ul_d", OPEN),
        ("w16_out", "w16_in", barrier(16)),
        ("w17_out", "w17_in", barrier(17)),
        ("ul_e", "pe_w", Gate::Door(zones::UPPER_LANE, zones::PENSIONE)),
        ("ul_n", "ba_lo", Gate::Door(zones::UPPER_LANE, zones::BATTERY)),
        // The Pensione
        ("pe_w", "pe_a", OPEN),
        ("pe_w", "pe_foot", OPEN),
        ("pe_foot", "pe_mid", OPEN),
        ("pe_mid", "pe_gate", OPEN),
        ("pe_gate", "pe_g1", OPEN),
        ("pe_g1", "pe_g2", OPEN),
        ("pe_a", "pe_c", OPEN),
        ("pe_w", "pe_c", OPEN),
        ("pe_a", "w18_in", OPEN),
        ("w18_in", "w19_in", OPEN),
        ("w18_out", "w18_in", barrier(18)),
        ("w19_out", "w19_in", barrier(19)),
        // The Lighthouse
        ("lh_d", "lh_foot", OPEN),
        ("lh_foot", "lh_a1", OPEN),
        ("lh_a1", "lh_top", OPEN),
        ("lh_top", "lh_land", OPEN),
        ("lh_land", "lh_b0", OPEN),
        ("lh_b0", "lh_b1", OPEN),
        ("lh_b1", "lh_gal", OPEN),
        ("lh_gal", "lh_gal2", OPEN),
        ("lh_d", "lh_m", OPEN),
        ("lh_foot", "lh_s1", OPEN),
        ("lh_s1", "lh_s2", OPEN),
        ("lh_s2", "lh_s3", OPEN),
        ("lh_m", "w20_in", OPEN),
        ("w20_in", "lh_nw", OPEN),
        ("w20_out", "w20_in", barrier(20)),
        ("lh_d", "yd_w", Gate::Door(zones::LIGHTHOUSE, zones::LIGHTHOUSE_YARD)),
        // The Lighthouse Yard
        ("yd_foot", "yd_mid", OPEN),
        ("yd_mid", "yd_top", OPEN),
        ("yd_top", "yd_w", OPEN),
        ("yd_top", "yd_m", OPEN),
        ("yd_top", "yd_nw", OPEN),
        ("yd_m", "yd_a", OPEN),
        ("yd_a", "yd_b", OPEN),
        ("yd_b", "yd_e", OPEN),
        ("yd_m", "yd_e", OPEN),
        ("yd_m", "w21_in", OPEN),
        ("yd_m", "w22_in", OPEN),
        ("w21_in", "yd_nw", OPEN),
        ("yd_nw", "yd_w", OPEN),
        ("yd_e", "yd_ne", OPEN),
        ("yd_ne", "w22_in", OPEN),
        ("yd_w", "yd_dtop", OPEN),
        ("w21_out", "w21_in", barrier(21)),
        ("w22_out", "w22_in", barrier(22)),
        ("yd_dtop", "ch_db", Gate::DoorDrop(zones::CHAPEL, zones::LIGHTHOUSE_YARD)),
        ("yd_e", "co_w", Gate::Door(zones::LIGHTHOUSE_YARD, zones::KEEPERS_COTTAGE)),
        // The Keeper's Cottage
        ("co_w", "co_c", OPEN),
        ("co_c", "co_e", OPEN),
        ("co_w", "co_sw", OPEN),
        ("co_sw", "co_se", OPEN),
        ("co_se", "co_e", OPEN),
        ("co_sw", "co_c", OPEN),
        ("co_c", "w23_in", OPEN),
        ("co_c", "w24_in", OPEN),
        ("co_w", "w23_in", OPEN),
        ("w23_out", "w23_in", barrier(23)),
        ("w24_out", "w24_in", barrier(24)),
        ("co_e", "ba_w", Gate::Door(zones::KEEPERS_COTTAGE, zones::BATTERY)),
        // The Battery
        ("ba_lo", "ba_mid", OPEN),
        ("ba_mid", "ba_top", OPEN),
        ("ba_w", "ba_nw", OPEN),
        ("ba_nw", "ba_top", OPEN),
        ("ba_top", "ba_c", OPEN),
        ("ba_c", "w25_in", OPEN),
        ("w25_in", "w26_in", OPEN),
        ("ba_c", "ba_a", OPEN),
        ("ba_a", "ba_dtop", OPEN),
        ("ba_a", "ba_rf", OPEN),
        ("ba_rf", "ba_b", OPEN),
        ("ba_b", "ba_e", OPEN),
        ("ba_rf", "ba_r", OPEN),
        ("ba_r", "ba_p0", OPEN),
        ("ba_p0", "ba_plat", OPEN),
        ("ba_p0", "ba_pw", OPEN),
        ("ba_pw", "ba_pw2", OPEN),
        ("ba_p0", "ba_pe", OPEN),
        ("ba_pe", "ba_pe2", OPEN),
        ("w25_out", "w25_in", barrier(25)),
        ("w26_out", "w26_in", barrier(26)),
        ("ba_dtop", "ul_d", Gate::DoorDrop(zones::UPPER_LANE, zones::BATTERY)),
    ]
};

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::maps::map::MapId;

    fn cove() -> &'static Layout {
        MapId::Cove.layout()
    }

    /// Every point of an indoor Zone's floor, clear of its walls, is within `LAMP_REACH` of a lamp
    /// in that Zone, so each reads wholly lit; the outdoor Zones have no lamps.
    #[test]
    fn every_point_of_an_indoor_cove_floor_is_within_reach_of_a_lamp_in_its_zone() {
        let layout = cove();
        assert!(layout.roofed);
        for &zone in layout.ids().iter().filter(|&&zone| layout.indoor(zone)) {
            let (lo, hi) = crate::maps::map::MapId::Cove.layout().volume(zone);
            let (lo, hi) = (Vec2::new(lo.x + 1.0, lo.z + 1.0), Vec2::new(hi.x - 1.0, hi.z - 1.0));
            let lamps: Vec<Vec2> = layout.lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let (nx, nz) = (((hi.x - lo.x) / 0.25).ceil().max(1.0) as u32, ((hi.y - lo.y) / 0.25).ceil().max(1.0) as u32);
            for i in 0..=nx {
                for j in 0..=nz {
                    let at = Vec2::new(lo.x + (hi.x - lo.x) * i as f32 / nx as f32, lo.y + (hi.y - lo.y) * j as f32 / nz as f32);
                    let nearest = lamps.iter().map(|lamp| lamp.distance(at)).fold(f32::MAX, f32::min);
                    assert!(nearest <= LAMP_REACH, "{at} in {zone:?} is {nearest} m from its nearest lamp");
                }
            }
        }
        for &zone in layout.outdoor {
            assert!(layout.lamps.iter().all(|(lamp, _)| *lamp != zone), "{zone:?} is under the sun");
        }
    }

    /// Every Zone has a Material Set, neighbours differ, and the Look has its golden-hour sky.
    #[test]
    fn every_cove_zone_has_a_set_and_the_cove_a_golden_sky() {
        let layout = cove();
        for &zone in layout.ids() {
            assert!(materials(MapId::Cove, Some(zone)).is_some(), "{zone:?} has no Material Set");
        }
        assert_eq!(layout.look, crate::maps::look::GOLDEN_HOUR);
        assert!(layout.look.sky_map.is_some());
        let (a, b) = (materials(MapId::Cove, Some(zones::STRAND)).unwrap(), materials(MapId::Cove, Some(zones::SHINGLE)).unwrap());
        assert!(a.floor != b.floor && a.wall != b.wall);
    }

    /// The Cove's 16 Zones are on four levels, a storey apart, and a Run starts on the Strand.
    #[test]
    fn sixteen_zones_on_four_levels_starting_on_the_strand() {
        assert_eq!(cove().ids().len(), 16);
        assert_eq!(cove().start_zone(), zones::STRAND);
        let levels = [
            (SHORE, [zones::SEA_CAVE, zones::SHINGLE, zones::STRAND, zones::BOATHOUSE]),
            (LOWER, [zones::WASHHOUSE, zones::LOWER_LANE, zones::FISH_MARKET, zones::TAVERNA]),
            (UPPER, [zones::CHAPEL, zones::PIAZZA, zones::UPPER_LANE, zones::PENSIONE]),
            (HEAD, [zones::LIGHTHOUSE, zones::LIGHTHOUSE_YARD, zones::KEEPERS_COTTAGE, zones::BATTERY]),
        ];
        for (level, zones) in levels {
            for zone in zones {
                assert_eq!(MapId::Cove.layout().floor(zone), level, "{}", crate::maps::map::MapId::Cove.layout().zone_name(zone));
                assert!(cove().ids().contains(&zone));
            }
        }
    }

    #[test]
    fn the_cove_is_centred_on_the_origin() {
        let (min, max) = cove().plan;
        assert_eq!((min.x + max.x) / 2.0, 0.0);
    }

    /// The Doors, by the two Zones they join, and what each costs: `None` for the Power Door.
    fn prices() -> HashMap<(ZoneId, ZoneId), Option<u64>> {
        HashMap::from([
            ((zones::STRAND, zones::BOATHOUSE), Some(750)),
            ((zones::STRAND, zones::FISH_MARKET), Some(750)),
            ((zones::STRAND, zones::SHINGLE), Some(1000)),
            ((zones::SHINGLE, zones::SEA_CAVE), None),
            ((zones::BOATHOUSE, zones::TAVERNA), Some(1000)),
            ((zones::FISH_MARKET, zones::TAVERNA), Some(1000)),
            ((zones::FISH_MARKET, zones::LOWER_LANE), Some(750)),
            ((zones::SHINGLE, zones::LOWER_LANE), Some(1000)),
            ((zones::LOWER_LANE, zones::WASHHOUSE), Some(1000)),
            ((zones::WASHHOUSE, zones::CHAPEL), Some(1250)),
            ((zones::FISH_MARKET, zones::PIAZZA), Some(1250)),
            ((zones::CHAPEL, zones::PIAZZA), Some(1000)),
            ((zones::PIAZZA, zones::UPPER_LANE), Some(1000)),
            ((zones::UPPER_LANE, zones::PENSIONE), Some(1000)),
            ((zones::UPPER_LANE, zones::BATTERY), Some(1250)),
            ((zones::CHAPEL, zones::LIGHTHOUSE_YARD), Some(1250)),
            ((zones::LIGHTHOUSE_YARD, zones::KEEPERS_COTTAGE), Some(1000)),
            ((zones::KEEPERS_COTTAGE, zones::BATTERY), Some(1000)),
            ((zones::LIGHTHOUSE_YARD, zones::LIGHTHOUSE), Some(1250)),
        ])
    }

    fn same_join(a: (ZoneId, ZoneId), b: (ZoneId, ZoneId)) -> bool {
        a == b || a == (b.1, b.0)
    }

    /// The 18 bought Doors are at the layout's prices, with the Power Door into the Sea Cave, and
    /// the cheapest way from the start to the Power costs 5500.
    #[test]
    fn eighteen_bought_doors_and_a_power_door_and_five_and_a_half_thousand_to_the_power() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;

        let prices = prices();
        let mut sim = Sim::on(MapId::Cove, 60.0, |_| {});
        let doors: Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> = sim
            .world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.joins, door.price)).collect::<Vec<_>>())
            .unwrap();
        assert_eq!(doors.len(), 19);
        assert_eq!(doors.iter().filter(|(_, price)| price.is_none()).count(), 1, "one Power Door");
        for (joins, price) in doors {
            let joins = joins.expect("every Door joins two Zones");
            let want = prices.iter().find(|&(&join, _)| same_join(join, joins)).map(|(_, &price)| price);
            assert_eq!(Some(price), want, "the Door between {} and {}", crate::maps::map::MapId::Cove.layout().zone_name(joins.0), crate::maps::map::MapId::Cove.layout().zone_name(joins.1));
        }

        // The cheapest bought way from the Strand to the Lighthouse.
        let mut cost: HashMap<ZoneId, u64> = HashMap::from([(zones::STRAND, 0)]);
        for _ in 0..16 {
            for (&(a, b), price) in &prices {
                let Some(price) = price else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    let Some(&here) = cost.get(&from) else { continue };
                    let best = cost.entry(to).or_insert(u64::MAX);
                    *best = (*best).min(here + price);
                }
            }
        }
        assert_eq!(cost[&zones::LIGHTHOUSE], 5500);
        // Pack-a-Punch needs the Shingle too.
        assert_eq!(cost[&zones::SHINGLE], 1000);
    }

    /// Seven flights of stairs, each in a well in the floor of the Zone at its top, a storey deep,
    /// with its Door at the foot, in the wall between the levels.
    #[test]
    fn seven_flights_of_stairs_each_owned_by_the_zone_at_its_top() {
        assert_eq!(WELLS.len(), 7);
        let flights: Vec<&Slope> = SLOPES.iter().filter(|slope| slope.rise >= STOREY && slope.foot.y + slope.rise == MapId::Cove.layout().floor(slope.zone)).collect();
        assert_eq!(flights.len(), 7);
        for well in &WELLS {
            let flight = flights
                .iter()
                .find(|slope| slope.zone == well.zone && (slope.foot.x - (well.min.x + well.max.x) / 2.0).abs() < 0.01)
                .expect("a flight in each well");
            assert_eq!(well.depth, STOREY);
            // It climbs out of the well's bottom at the Door end, and tops out where the well ends.
            assert_eq!(flight.foot.y, MapId::Cove.layout().floor(well.zone) - well.depth);
            assert!((flight.foot.z + flight.run - well.max.y).abs() < 0.01, "{}", crate::maps::map::MapId::Cove.layout().zone_name(well.zone));
        }
    }

    /// Zombies come in only through Barriers: 27, with no Risers and no Vents, and each Zone has
    /// the ones the layout gives it.
    #[test]
    fn twenty_seven_barriers_and_no_risers_or_vents() {
        assert!(cove().risers.is_empty());
        assert!(cove().vents.is_empty());
        assert_eq!(MapId::Cove.barriers().count(), 27);
        let counts = [
            (zones::STRAND, 2),
            (zones::BOATHOUSE, 1),
            (zones::SHINGLE, 1),
            (zones::SEA_CAVE, 0),
            (zones::FISH_MARKET, 2),
            (zones::TAVERNA, 2),
            (zones::LOWER_LANE, 2),
            (zones::WASHHOUSE, 1),
            (zones::CHAPEL, 2),
            (zones::PIAZZA, 3),
            (zones::UPPER_LANE, 2),
            (zones::PENSIONE, 2),
            (zones::LIGHTHOUSE_YARD, 2),
            (zones::LIGHTHOUSE, 1),
            (zones::KEEPERS_COTTAGE, 2),
            (zones::BATTERY, 2),
        ];
        for (zone, want) in counts {
            let count = MapId::Cove.barriers().filter(|barrier| MapId::Cove.layout().windows[usize::from(barrier.0)].0 == zone).count();
            assert_eq!(count, want, "{} has {count} Barriers", crate::maps::map::MapId::Cove.layout().zone_name(zone));
        }
        assert_eq!(cove().sapper.first, SapperTiming::DEFAULT.first);
        assert!(cove().sections.is_empty() && cove().generators.is_empty() && !cove().dark());
    }

    /// A Hellhound Spawn Point in every Zone, two each on the Strand, the Piazza and the Lighthouse
    /// Yard, and specials on the Strand, the Piazza, the Lighthouse Yard and the Battery.
    #[test]
    fn hellhounds_in_every_zone_and_specials_in_four() {
        for &zone in cove().ids() {
            let want = if matches!(zone, zones::STRAND | zones::PIAZZA | zones::LIGHTHOUSE_YARD) { 2 } else { 1 };
            assert_eq!(cove().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), want, "{}", crate::maps::map::MapId::Cove.layout().zone_name(zone));
        }
        let mut specials: Vec<ZoneId> = cove().special_spawns.iter().map(|&(zone, _)| zone).collect();
        specials.sort_by_key(|zone| zone.0);
        let mut want = vec![zones::STRAND, zones::PIAZZA, zones::LIGHTHOUSE_YARD, zones::BATTERY];
        want.sort_by_key(|zone| zone.0);
        assert_eq!(specials, want);
    }

    /// Six Box Locations, starting in the Taverna, none on the Shore, in the Sea Cave or the Lighthouse.
    #[test]
    fn six_box_locations_starting_in_the_taverna() {
        let zones: Vec<ZoneId> = MapId::Cove.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(zones, [zones::TAVERNA, zones::WASHHOUSE, zones::PIAZZA, zones::PENSIONE, zones::KEEPERS_COTTAGE, zones::BATTERY]);
    }

    /// The five drops are one-way edges gated on the Door beside each: each joins two Zones
    /// that a Door in the graph also joins, and none is a fixed join.
    #[test]
    fn five_drops_each_gated_on_the_door_beside_it() {
        assert!(cove().fixed_joins.is_empty());
        let drops: Vec<(ZoneId, ZoneId)> = EDGES
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::DoorDrop(a, b) => Some((a, b)),
                _ => None,
            })
            .collect();
        assert_eq!(drops.len(), 5);
        let prices = prices();
        for drop in drops {
            assert!(prices.keys().any(|&join| same_join(join, drop)), "no Door beside the drop between {} and {}", crate::maps::map::MapId::Cove.layout().zone_name(drop.0), crate::maps::map::MapId::Cove.layout().zone_name(drop.1));
        }
    }

    /// The Cove's ways round: up the stairs from the beach, round the Piazza's fountain, and up
    /// the towers. A Zombie walks every one to the Player.
    #[test]
    fn a_zombie_follows_the_player_round_every_way_of_the_cove() {
        use crate::enemies::zombie::headless::follows;
        let ways = [
            ("up the Sea Wall Steps", at(0.0, SHORE, -4.0), at(-10.0, LOWER, 17.0)),
            ("up the Boathouse Stair", at(27.0, SHORE, -4.0), at(20.0, LOWER, 15.5)),
            ("up the Fishermen's Steps", at(-33.0, SHORE, -4.0), at(-38.0, LOWER, 18.4)),
            ("up the Long Stair into the Piazza", at(-10.0, LOWER, 17.0), at(-8.0, UPPER, 35.8)),
            ("round the fountain", at(-28.2, UPPER, 32.0), at(-16.8, UPPER, 32.0)),
            ("up the Chapel Stair", at(-50.0, LOWER, 21.8), at(-42.0, UPPER, 35.0)),
            ("up the bell tower", at(-38.0, UPPER, 30.0), at(-43.5, UPPER + 2.0 * STOREY, 42.0)),
            ("up the Pilgrims' Stair", at(-35.0, UPPER, 42.2), at(-28.0, HEAD, 49.0)),
            ("up the Lighthouse", at(-41.8, HEAD, 54.0), at(-42.2, HEAD + 2.0 * STOREY, 61.8)),
            ("up the Cliff Stair", at(12.0, UPPER, 41.6), at(21.0, HEAD, 49.0)),
            ("up onto the guns", at(21.0, HEAD, 49.0), at(27.0, HEAD + 1.0, 58.0)),
            ("up the Pensione's roof garden", at(23.5, UPPER, 34.0), at(31.5, UPPER + STOREY, 29.5)),
            ("up onto the Pack-a-Punch shelf", at(-50.25, SHORE, 3.5), at(-50.25, SHORE + 0.6, -8.5)),
            ("onto the Fish Market's platform", at(-3.0, LOWER, 17.0), at(0.5, LOWER + 0.5, 8.4)),
        ];
        for (way, start, player) in ways {
            let (arrived, last) = follows(MapId::Cove, start, player);
            assert!(arrived, "{way}: last seen at {last}");
        }
    }
}

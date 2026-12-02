//! The Polder Map: a canal town behind a sea dyke, in 16 Zones. Two Canals cross it east to west,
//! the Town Canal and the Harbour, and a twin lock in the middle joins them, with Pack-a-Punch on
//! its island. The town is at y 0 and the dyke's crest at y 4, with the sea beyond (+z).
//!
//! Its water is the Tide's: three Canals (the Town Canal, the Harbour and the Sea) at -1.7, -1.1
//! and -0.4 for Low, Mid and High. A Canal is Deep everywhere but at its four Fords, where the
//! channel (-2.2) can be waded at Low and the berms (-1.6) at Mid. The four Swing Bridges and the
//! two Lock Gates (the Inland Gate in the West Chamber, the Sea Gate in the East) are Shifting
//! Pieces: the bridges are turned by Levers and the gates by the Tide, so exactly one gate top is
//! a walkway onto the island at each phase.
//!
//! - South bank: the Town Square (start), the Weigh House, the Brewery, the Cheese Market and the
//!   Almshouse Court.
//! - Between the Canals: the Windmill, the Warehouse, the Lock Yard, the Sluice House (the island,
//!   Pack-a-Punch), the Toll Quay, the Shipyard and the Coal Yard.
//! - North bank: the Herring Quay and the Customs House.
//! - The dyke (y 4): the Dyke Road and the Pumping Station (the Power).
//!
//! Three ways climb the dyke, each owned by the Zone at its top with its Door at the foot: the
//! Windmill Ramp (D11), the Dyke Steps (D12) and the Coal Stair (PD3). Three drops run beside those
//! Doors, each a `Gate::DoorDrop`, never a fixed join. The Humpback Bridge is the one fixed way
//! over the Town Canal.
//!
//! The whole Map is centred on the world's origin along x (ADR 0009). Its path
//! nodes and pools (in `data`) are laid out from this file's walls, Props and canals.

pub mod zones;
pub(crate) mod setup;
use crate::maps::map::MapId;
use bevy::prelude::*;

use crate::enemies::sapper::SapperTiming;
use crate::maps::shifting::{Driver, Leaf, Motion, Piece, Rest};
use crate::maps::zone::ZoneId;
use crate::tuning::*;
use crate::weapons::arsenal::WeaponId;

use crate::maps::tide::{Tidal, TideTimes};

use super::build::{Builder, Gap};
use super::{Canal, Infill, Layout, Prop, PropKind, RaisedFloor, STOREY, Slope, Sunken, infill, palette, prop};

#[path = "polder/data.rs"]
mod data;

/// The levels: the town, and the dyke's crest a storey up.
const GROUND: f32 = 0.0;
const CREST: f32 = STOREY;
/// How tall a wall is, a rail along a quay, and the iron fence along a Ford's far bank.
const H: f32 = STOREY;
const RAIL: f32 = 1.1;
const FENCE: f32 = 1.8;
/// The seaward parapet's height between the windows.
const PARAPET: f32 = 1.6;
/// How high a chalk outline's centre sits over its floor.
const CHALK: f32 = 1.5;
/// The bed of every Deep reach, the Fords' berms and channel, and the Low level.
const BED: f32 = -4.5;
const BERM: f32 = -1.6;
const CHANNEL: f32 = -2.2;

/// How wide the stairs are: the two with a Trap at their foot are as wide as the Dam's.
const FLIGHT: f32 = 4.0;
const TRAP_FLIGHT: f32 = 5.6;
/// How far from its Door a trapped flight starts to climb, so the switches have a landing.
const LANDING: f32 = 3.0;
/// How long a flight up the dyke is.
const RUN: f32 = 6.0;

/// A point in the Polder, `x` along from its middle.
const fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A spot on a wall or a floor's plan in the Polder, `x` along from its middle.
const fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

const fn p(kind: PropKind, zone: ZoneId, x: f32, y: f32, z: f32, size: (f32, f32, f32)) -> Prop {
    prop(kind, zone, (x, y, z), size)
}

pub(super) const POLDER: Layout = Layout {
    name: "Polder",
    blurb: "A canal town behind a sea dyke, its bridges and its lock leading to the pumping station.",
    tour: crate::tour::POLDER,
    zones: zones::ZONES,
    machines: setup::MACHINES,
    dressing: setup::DRESSING,
    sound: crate::audio::ambience::Soundscape::SILENT,
    // In a row across the Square's south side, facing the Canal.
    seats: [at(-10.0, GROUND, -32.0), at(-6.5, GROUND, -32.0), at(-3.0, GROUND, -32.0), at(0.5, GROUND, -32.0)],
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
    sunken: &data::SUNKEN,
    water: &data::POOLS,
    tide: Some(Tidal { canals: &CANALS, bell: zones::PUMPING_STATION, times: TideTimes::DEFAULT }),
    props: PROPS,
    lamps: &data::LAMPS,
    fixed_joins: &[],
    shifting: &SHIFTING,
    quarantine: None,
    fuel_lines: &[],
    floods: &[],
    nav_nodes: data::NODES,
    nav_edges: data::EDGES,
    jump_pads: &[],
    ziplines: &[],
    sapper: SapperTiming::DEFAULT,
    sections: &[],
    generators: &[],
    darkness: None,
    surge: None,
    charging: crate::maps::generator::ChargeRules::DEFAULT,
    outdoor: &[
        zones::TOWN_SQUARE,
        zones::CHEESE_MARKET,
        zones::ALMSHOUSE_COURT,
        zones::WINDMILL,
        zones::LOCK_YARD,
        zones::TOLL_QUAY,
        zones::SHIPYARD,
        zones::COAL_YARD,
        zones::HERRING_QUAY,
        zones::DYKE_ROAD,
    ],
    roofed: true,
    sun: Vec3::new(1.0, -3.4, 4.7),
    look: crate::maps::look::NORTHERN_DUSK,
    lamp_style: super::LampStyle::Bulb,
    rail_style: super::RailStyle::Solid,
    bulb_zones: &[],
    outside: Some(super::Outside { floor: super::textures::Material::CobblestoneFloor06, wall: super::textures::Material::DarkBrickWall }),
    plan: (Vec2::new(-80.0, -56.0), Vec2::new(80.0, 66.0)),
    build,
    file: None,
};

/// A Swing Bridge's deck: 13 x 3.5 m, 0.4 thick, its top at quay level.
const DECK: Vec3 = Vec3::new(3.5, 0.4, 13.0);

/// The Leaf of a bridge whose deck's centre line is `x` and whose hinge is at the bank's edge `z`,
/// hinged on the deck's east edge (swinging east) or west edge.
const fn deck_leaf(x: f32, z: f32, east: bool) -> Leaf {
    let side = if east { 1.0 } else { -1.0 };
    Leaf { hinge: at(x + side * DECK.x / 2.0, GROUND, z), size: DECK, offset: Vec3::new(-side * DECK.x / 2.0, -DECK.y / 2.0, DECK.z / 2.0), motion: Motion::Hinge }
}

const SPAN_ALONG: f32 = std::f32::consts::FRAC_PI_2;
const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;

/// A Lock Gate's Rests, in order: Shut (the Leaves meet mid-chamber) and Open (folded back).
const SHUT: u8 = 0;
const OPEN_GATE: u8 = 1;

/// One Leaf of a Lock Gate: 1.4 m across (a 1 m walkway between 0.2 m rails) and 3.5 m long, half
/// a chamber, its top at quay level. `across` is where the box sits from the hinge across the
/// Leaf's own width, so that folded Open it lies inside the chamber.
const fn gate_leaf(x: f32, z: f32, across: f32) -> Leaf {
    Leaf { hinge: at(x, GROUND, z), size: Vec3::new(1.4, 0.4, 3.5), offset: Vec3::new(across, -0.2, 1.75), motion: Motion::Hinge }
}

/// The four Swing Bridges, in the order Market, Herring, Cheese, Customs: each a single Leaf
/// hinged at its near bank, with Span (the start) and Along (swung 90 degrees over the water along
/// its bank, joining nothing). Each has a Lever outside its pen at either landing.
const SHIFTING: [Piece; 6] = [
    Piece {
        zone: zones::TOWN_SQUARE,
        leaves: &[deck_leaf(-22.0, -12.0, true)],
        rests: &[
            Rest { at: &[0.0], joins: &[(zones::TOWN_SQUARE, zones::LOCK_YARD)] },
            Rest { at: &[SPAN_ALONG], joins: &[] },
        ],
        start: 0,
        driver: Driver::Levers(&[
            (zones::TOWN_SQUARE, at(-25.0, GROUND, -13.2), Vec2::new(0.0, -1.0)),
            (zones::LOCK_YARD, at(-25.0, GROUND, 1.6), Vec2::new(0.0, 1.0)),
        ]),
        door: Some((zones::TOWN_SQUARE, zones::LOCK_YARD)),
    },
    Piece {
        zone: zones::LOCK_YARD,
        leaves: &[deck_leaf(-24.0, 24.0, false)],
        rests: &[
            Rest { at: &[0.0], joins: &[(zones::LOCK_YARD, zones::HERRING_QUAY)] },
            Rest { at: &[-SPAN_ALONG], joins: &[] },
        ],
        start: 0,
        driver: Driver::Levers(&[
            (zones::LOCK_YARD, at(-20.5, GROUND, 22.8), Vec2::new(0.0, -1.0)),
            (zones::HERRING_QUAY, at(-20.5, GROUND, 37.4), Vec2::new(0.0, 1.0)),
        ]),
        door: Some((zones::LOCK_YARD, zones::HERRING_QUAY)),
    },
    Piece {
        zone: zones::CHEESE_MARKET,
        leaves: &[deck_leaf(44.0, -12.0, true)],
        rests: &[
            Rest { at: &[0.0], joins: &[(zones::CHEESE_MARKET, zones::SHIPYARD)] },
            Rest { at: &[SPAN_ALONG], joins: &[] },
        ],
        start: 0,
        driver: Driver::Levers(&[
            (zones::CHEESE_MARKET, at(40.0, GROUND, -13.2), Vec2::new(0.0, -1.0)),
            (zones::SHIPYARD, at(40.0, GROUND, 1.6), Vec2::new(0.0, 1.0)),
        ]),
        door: Some((zones::CHEESE_MARKET, zones::SHIPYARD)),
    },
    Piece {
        zone: zones::TOLL_QUAY,
        leaves: &[deck_leaf(24.0, 24.0, true)],
        rests: &[
            Rest { at: &[0.0], joins: &[(zones::TOLL_QUAY, zones::CUSTOMS_HOUSE)] },
            Rest { at: &[SPAN_ALONG], joins: &[] },
        ],
        start: 0,
        driver: Driver::Levers(&[
            (zones::TOLL_QUAY, at(19.5, GROUND, 22.8), Vec2::new(0.0, -1.0)),
            (zones::CUSTOMS_HOUSE, at(19.5, GROUND, 37.4), Vec2::new(0.0, 1.0)),
        ]),
        door: Some((zones::TOLL_QUAY, zones::CUSTOMS_HOUSE)),
    },
    // The Inland Gate (the West Chamber's south end): Shut at Low and Rising, Open at High and
    // Falling. The Leaves are hinged on the lock wall (x -13) and the island's (x -6) and meet
    // mid-chamber; Open, they fold north against the walls.
    Piece {
        zone: zones::SLUICE_HOUSE,
        leaves: &[gate_leaf(-13.0, 3.2, 0.7), gate_leaf(-6.0, 3.2, -0.7)],
        rests: &[
            Rest { at: &[FRAC_PI_2, -FRAC_PI_2], joins: &[(zones::LOCK_YARD, zones::SLUICE_HOUSE)] },
            Rest { at: &[0.0, 0.0], joins: &[] },
        ],
        start: 0,
        driver: Driver::Tide([SHUT, SHUT, OPEN_GATE, OPEN_GATE]),
        door: Some((zones::LOCK_YARD, zones::SLUICE_HOUSE)),
    },
    // The Sea Gate (the East Chamber's north end): Open at Low and Rising, Shut at High and
    // Falling. Open, its Leaves fold south against the walls.
    Piece {
        zone: zones::SLUICE_HOUSE,
        leaves: &[gate_leaf(6.0, 20.8, -0.7), gate_leaf(13.0, 20.8, 0.7)],
        rests: &[
            Rest { at: &[FRAC_PI_2, -FRAC_PI_2], joins: &[(zones::TOLL_QUAY, zones::SLUICE_HOUSE)] },
            Rest { at: &[std::f32::consts::PI, -std::f32::consts::PI], joins: &[] },
        ],
        start: 1,
        driver: Driver::Tide([OPEN_GATE, OPEN_GATE, SHUT, SHUT]),
        door: Some((zones::TOLL_QUAY, zones::SLUICE_HOUSE)),
    },
];

/// The chalk outlines: the cheap guns either side of Quick Revive on the Square's south wall, and
/// one gun in each of four other Zones.
const WALL_WEAPONS: [(WeaponId, ZoneId, Vec3, Vec2); 5] = [
    (WeaponId::M14, zones::TOWN_SQUARE, at(0.0, GROUND + CHALK, -39.8), Vec2::Y),
    (WeaponId::Olympia, zones::TOWN_SQUARE, at(10.0, GROUND + CHALK, -39.8), Vec2::Y),
    (WeaponId::Mp40, zones::WEIGH_HOUSE, at(-26.2, GROUND + CHALK, -18.0), Vec2::NEG_X),
    (WeaponId::TrenchGun, zones::LOCK_YARD, at(-33.8, GROUND + CHALK, 6.0), Vec2::X),
    (WeaponId::Ak74u, zones::CUSTOMS_HOUSE, at(30.0, GROUND + CHALK, 47.8), Vec2::NEG_Y),
];

/// The Box Locations, in order. Every Run starts the Box at the first, in the Brewery, two Doors
/// from the Square (D1 and D3). None is in the Square, the Sluice House, the Pumping Station or on
/// the Dyke Road.
const BOX_LOCATIONS: [(ZoneId, Vec3, Vec2); 6] = [
    // Against the Brewery's west wall.
    (zones::BREWERY, at(-79.35, GROUND, -26.0), Vec2::X),
    // Against the Almshouse Court's south wall.
    (zones::ALMSHOUSE_COURT, at(0.0, GROUND, -55.35), Vec2::Y),
    // Against the Warehouse's west wall, north of its Door.
    (zones::WAREHOUSE, at(-55.35, GROUND, 20.0), Vec2::X),
    // Against the Shipyard's east wall.
    (zones::SHIPYARD, at(57.35, GROUND, 20.0), Vec2::NEG_X),
    // Against the Customs House's north wall.
    (zones::CUSTOMS_HOUSE, at(50.0, GROUND, 47.35), Vec2::NEG_Y),
    // Against the Coal Yard's east wall.
    (zones::COAL_YARD, at(79.35, GROUND, 30.0), Vec2::NEG_X),
];

const fn window(zone: ZoneId, x: f32, y: f32, z: f32, out: Vec2) -> (ZoneId, Vec3, Vec2) {
    (zone, at(x, y, z), out)
}

/// The 30 windows, each opening onto a pocket of floor walled in outside it: some in the free
/// ground round the south of the town, some in a partition that fences a strip off a Zone's own
/// floor, and the Dyke's two over the sea.
pub(super) const WINDOWS: [(ZoneId, Vec3, Vec2); 30] = {
    [
        // 0-1: the Town Square's shopfronts, in a partition across its south-west corner.
        window(zones::TOWN_SQUARE, -22.0, GROUND, -36.0, Vec2::NEG_Y),
        window(zones::TOWN_SQUARE, -18.0, GROUND, -36.0, Vec2::NEG_Y),
        // 2-3: the Weigh House's hall windows, over the ground south of it.
        window(zones::WEIGH_HOUSE, -50.0, GROUND, -40.0, Vec2::NEG_Y),
        window(zones::WEIGH_HOUSE, -42.0, GROUND, -40.0, Vec2::NEG_Y),
        // 4-5: the Brewery's brewhouse windows.
        window(zones::BREWERY, -56.0, GROUND, -52.0, Vec2::X),
        window(zones::BREWERY, -56.0, GROUND, -46.0, Vec2::X),
        // 6-7: the Cheese Market's shutters.
        window(zones::CHEESE_MARKET, 45.0, GROUND, -40.0, Vec2::NEG_Y),
        window(zones::CHEESE_MARKET, 50.0, GROUND, -40.0, Vec2::NEG_Y),
        // 8-9: the almshouses' windows.
        window(zones::ALMSHOUSE_COURT, -26.0, GROUND, -52.0, Vec2::NEG_X),
        window(zones::ALMSHOUSE_COURT, -26.0, GROUND, -46.0, Vec2::NEG_X),
        // 10-11: the Windmill's: one at the foot, one onto the stage from the cap.
        window(zones::WINDMILL, -76.0, GROUND, 6.0, Vec2::NEG_X),
        window(zones::WINDMILL, -68.0, CREST, 36.0, Vec2::Y),
        // 12-13: the Warehouse's loading hatches.
        window(zones::WAREHOUSE, -38.0, GROUND, 4.0, Vec2::X),
        window(zones::WAREHOUSE, -38.0, GROUND, 8.0, Vec2::X),
        // 14-15: the lock keeper's hut window and a culvert grate.
        window(zones::LOCK_YARD, -32.0, GROUND, 20.0, Vec2::Y),
        window(zones::LOCK_YARD, -28.0, GROUND, 20.0, Vec2::Y),
        // 16: the sluice culvert grate at the island's north tip.
        window(zones::SLUICE_HOUSE, 0.0, GROUND, 20.0, Vec2::Y),
        // 17: the tollhouse window.
        window(zones::TOLL_QUAY, 30.0, GROUND, 19.0, Vec2::X),
        // 18-19: the shipyard's shed windows.
        window(zones::SHIPYARD, 54.0, GROUND, 4.0, Vec2::X),
        window(zones::SHIPYARD, 54.0, GROUND, 8.0, Vec2::X),
        // 20-21: the bunker hatches.
        window(zones::COAL_YARD, 76.0, GROUND, 6.0, Vec2::X),
        window(zones::COAL_YARD, 76.0, GROUND, 10.0, Vec2::X),
        // 22-23: the smokehouse windows.
        window(zones::HERRING_QUAY, -42.0, GROUND, 44.0, Vec2::Y),
        window(zones::HERRING_QUAY, -38.0, GROUND, 44.0, Vec2::Y),
        // 24-25: the bonded stores' windows.
        window(zones::CUSTOMS_HOUSE, 30.0, GROUND, 44.0, Vec2::Y),
        window(zones::CUSTOMS_HOUSE, 34.0, GROUND, 44.0, Vec2::Y),
        // 26-27: the dyke's seaward parapet, where Zombies climb the sea face.
        window(zones::DYKE_ROAD, -30.0, CREST, 60.0, Vec2::Y),
        window(zones::DYKE_ROAD, 10.0, CREST, 60.0, Vec2::Y),
        // 28-29: the boiler house's windows.
        window(zones::PUMPING_STATION, 55.0, CREST, 60.0, Vec2::Y),
        window(zones::PUMPING_STATION, 70.0, CREST, 60.0, Vec2::Y),
    ]
};

/// The Hellhound Spawn Points: one in every Zone, and two each in the Town Square, the Herring
/// Quay and the Shipyard.
const HELLHOUND_SPAWNS: [(ZoneId, Vec3); 19] = [
    (zones::TOWN_SQUARE, at(-8.0, GROUND, -20.0)),
    (zones::TOWN_SQUARE, at(8.0, GROUND, -26.0)),
    (zones::WEIGH_HOUSE, at(-34.0, GROUND, -30.0)),
    (zones::BREWERY, at(-68.0, GROUND, -38.0)),
    (zones::CHEESE_MARKET, at(36.0, GROUND, -18.0)),
    (zones::ALMSHOUSE_COURT, at(10.0, GROUND, -48.0)),
    (zones::WINDMILL, at(-68.0, GROUND, 12.0)),
    (zones::WAREHOUSE, at(-46.0, GROUND, 16.0)),
    (zones::LOCK_YARD, at(-24.0, GROUND, 9.0)),
    (zones::SLUICE_HOUSE, at(0.0, GROUND, 2.5)),
    (zones::TOLL_QUAY, at(24.0, GROUND, 9.0)),
    (zones::SHIPYARD, at(46.0, GROUND, 8.0)),
    (zones::SHIPYARD, at(46.0, GROUND, 16.0)),
    (zones::COAL_YARD, at(68.0, GROUND, 20.0)),
    (zones::HERRING_QUAY, at(-30.0, GROUND, 40.0)),
    (zones::HERRING_QUAY, at(0.0, GROUND, 40.0)),
    (zones::CUSTOMS_HOUSE, at(44.0, GROUND, 40.0)),
    (zones::DYKE_ROAD, at(-45.0, CREST, 54.0)),
    (zones::PUMPING_STATION, at(54.0, CREST, 56.0)),
];

/// The Special Spawn Points, where a Napalm or a Shrieker rises: the Town Square, the Herring
/// Quay, the Shipyard and the Dyke Road.
const SPECIAL_SPAWNS: [(ZoneId, Vec3); 4] = [
    (zones::TOWN_SQUARE, at(-14.0, GROUND, -28.0)),
    (zones::HERRING_QUAY, at(-16.0, GROUND, 41.0)),
    (zones::SHIPYARD, at(52.0, GROUND, 14.0)),
    (zones::DYKE_ROAD, at(-6.0, CREST, 54.0)),
];

/// The Canals, each at the layout's levels: the channel (-2.2) is Shallow at Low, the berms (-1.6)
/// at Mid, and everything is Deep at High. The reaches (-4.5) are Deep at every level.
const CANALS: [Canal; 3] = [
    Canal { name: "Town Canal", low: -1.7, mid: -1.1, high: -0.4 },
    Canal { name: "Harbour", low: -1.7, mid: -1.1, high: -0.4 },
    Canal { name: "Sea", low: -1.7, mid: -1.1, high: -0.4 },
];

/// The Wading Points, three to a Ford: one in its channel, 4 m along from its stairs (active at
/// Low), and two on its own berm, the pool Zone's side (active at Rising and Falling, at Mid). None
/// is on a far berm.
const WADING_POINTS: [(ZoneId, Vec3); 12] = [
    (zones::WEIGH_HOUSE, at(-47.0, -2.2, -6.0)),
    (zones::CHEESE_MARKET, at(22.0, -2.2, -6.0)),
    (zones::HERRING_QUAY, at(-52.0, -2.2, 30.0)),
    (zones::CUSTOMS_HOUSE, at(43.0, -2.2, 30.0)),
    (zones::WEIGH_HOUSE, at(-47.0, BERM, -10.25)),
    (zones::WEIGH_HOUSE, at(-39.0, BERM, -10.25)),
    (zones::CHEESE_MARKET, at(22.5, BERM, -10.25)),
    (zones::CHEESE_MARKET, at(29.5, BERM, -10.25)),
    (zones::HERRING_QUAY, at(-51.5, BERM, 34.25)),
    (zones::HERRING_QUAY, at(-44.5, BERM, 34.25)),
    (zones::CUSTOMS_HOUSE, at(43.0, BERM, 34.25)),
    (zones::CUSTOMS_HOUSE, at(51.0, BERM, 34.25)),
];

/// Quay stone, timber and iron, for the pieces that aren't a Zone's wall.
const STONE: Color = Color::srgb(0.42, 0.42, 0.42);
const SETT: Color = Color::srgb(0.36, 0.36, 0.38);
const TIMBER: Color = Color::srgb(0.16, 0.12, 0.09);
const IRON: Color = Color::srgb(0.13, 0.14, 0.15);
const WHITE: Color = Color::srgb(0.9, 0.9, 0.86);

// The Raised Floors.
/// Pack-a-Punch's winch platform, between the two sluice winches, up steps from the north.
const WINCH: RaisedFloor = RaisedFloor { zone: zones::SLUICE_HOUSE, min: v(-2.5, 7.0), max: v(2.5, 13.0), height: GROUND + 0.6, colour: IRON };
/// The Weigh House's scale dais, a step up with a ramp.
const SCALE: RaisedFloor = RaisedFloor { zone: zones::WEIGH_HOUSE, min: v(-46.0, -32.0), max: v(-38.0, -26.0), height: GROUND + 0.4, colour: TIMBER };
/// The Cheese Market's weighing dais, a low stage with steps at both ends.
const WEIGHING: RaisedFloor = RaisedFloor { zone: zones::CHEESE_MARKET, min: v(28.0, -32.0), max: v(38.0, -26.0), height: GROUND + 0.5, colour: TIMBER };
/// The Windmill's stage at the dyke's height, on the mill's stone base.
const STAGE: RaisedFloor = RaisedFloor { zone: zones::WINDMILL, min: v(-73.0, 25.0), max: v(-63.0, 41.0), height: CREST, colour: STONE };
/// The Humpback Bridge's deck, 4 m wide over the Town Canal, at the top of its two Slopes.
const HUMPBACK: RaisedFloor = RaisedFloor { zone: zones::BREWERY, min: v(-70.0, -12.0), max: v(-66.0, 0.0), height: GROUND + 1.5, colour: STONE };

const RAISED_FLOORS: [RaisedFloor; 5] = [WINCH, SCALE, WEIGHING, STAGE, HUMPBACK];

/// A water stair: a flight 2 m wide down the quay wall from the quay to a berm, with its landing
/// (above the High waterline) on the way.
const fn water_stair(zone: ZoneId, x: f32, bank_z: f32, up: Vec2) -> Slope {
    // `bank_z` is the quay edge the flight climbs to; its foot is on the berm, 3.5 m off it.
    let foot_z = bank_z - up.y * 3.5;
    Slope { zone, foot: at(x, BERM, foot_z), up, run: 3.5, rise: -BERM, width: 2.0, steps: true, colour: STONE }
}

/// A ramp from a Ford's channel (-2.2) up to a berm (-1.6), 2 m wide, in line with a water stair.
const fn ford_ramp(zone: ZoneId, x: f32, foot_z: f32, up: Vec2) -> Slope {
    Slope { zone, foot: at(x, CHANNEL, foot_z), up, run: 1.5, rise: BERM - CHANNEL, width: 2.0, steps: false, colour: STONE }
}

/// The stairs: the dyke's three, the Windmill's, the water stairs, the Humpback Bridge's two
/// approaches, and the little ones up onto the Raised Floors.
const SLOPES: [Slope; 26] = [
    // The Windmill Ramp (D11), the Dyke Steps (D12, Trap 2) and the Coal Stair (PD3, Trap 3).
    Slope { zone: zones::DYKE_ROAD, foot: at(-70.0, GROUND, 48.2), up: Vec2::Y, run: RUN, rise: STOREY, width: FLIGHT, steps: false, colour: STONE },
    Slope { zone: zones::DYKE_ROAD, foot: at(-20.0, GROUND, 48.2 + LANDING), up: Vec2::Y, run: RUN, rise: STOREY, width: TRAP_FLIGHT, steps: true, colour: STONE },
    Slope { zone: zones::PUMPING_STATION, foot: at(68.0, GROUND, 48.2 + LANDING), up: Vec2::Y, run: RUN, rise: STOREY, width: TRAP_FLIGHT, steps: true, colour: STONE },
    // The Windmill's stage.
    Slope { zone: zones::WINDMILL, foot: at(-68.0, GROUND, 19.0), up: Vec2::Y, run: RUN, rise: STOREY, width: 3.0, steps: true, colour: STONE },
    // The water stairs, an own one and a far one at each Ford.
    water_stair(zones::WEIGH_HOUSE, -43.0, -12.0, Vec2::NEG_Y),
    water_stair(zones::WEIGH_HOUSE, -43.0, 0.0, Vec2::Y),
    water_stair(zones::CHEESE_MARKET, 26.0, -12.0, Vec2::NEG_Y),
    water_stair(zones::CHEESE_MARKET, 26.0, 0.0, Vec2::Y),
    water_stair(zones::HERRING_QUAY, -48.0, 36.0, Vec2::Y),
    water_stair(zones::HERRING_QUAY, -48.0, 24.0, Vec2::NEG_Y),
    water_stair(zones::CUSTOMS_HOUSE, 47.0, 36.0, Vec2::Y),
    water_stair(zones::CUSTOMS_HOUSE, 47.0, 24.0, Vec2::NEG_Y),
    // The Humpback Bridge: up from the Brewery's yard to the deck, and down to the Windmill's.
    Slope { zone: zones::BREWERY, foot: at(-68.0, GROUND, -20.0), up: Vec2::Y, run: 8.0, rise: 1.5, width: 4.0, steps: false, colour: STONE },
    Slope { zone: zones::WINDMILL, foot: at(-68.0, GROUND, 8.0), up: Vec2::NEG_Y, run: 8.0, rise: 1.5, width: 4.0, steps: false, colour: STONE },
    // Up onto the winch platform, the scale dais and the weighing dais (from both ends).
    Slope { zone: zones::SLUICE_HOUSE, foot: at(0.0, GROUND, 14.2), up: Vec2::NEG_Y, run: 1.2, rise: 0.6, width: 3.0, steps: true, colour: IRON },
    Slope { zone: zones::WEIGH_HOUSE, foot: at(-42.0, GROUND, -24.8), up: Vec2::NEG_Y, run: 1.2, rise: 0.4, width: 3.0, steps: false, colour: TIMBER },
    Slope { zone: zones::CHEESE_MARKET, foot: at(26.8, GROUND, -29.0), up: Vec2::X, run: 1.2, rise: 0.5, width: 3.0, steps: true, colour: TIMBER },
    Slope { zone: zones::CHEESE_MARKET, foot: at(39.2, GROUND, -29.0), up: Vec2::NEG_X, run: 1.2, rise: 0.5, width: 3.0, steps: true, colour: TIMBER },
    // The Fords' ramps, from each berm down to the channel, in line with its stair.
    ford_ramp(zones::WEIGH_HOUSE, -43.0, -7.0, Vec2::NEG_Y),
    ford_ramp(zones::WEIGH_HOUSE, -43.0, -5.0, Vec2::Y),
    ford_ramp(zones::CHEESE_MARKET, 26.0, -7.0, Vec2::NEG_Y),
    ford_ramp(zones::CHEESE_MARKET, 26.0, -5.0, Vec2::Y),
    ford_ramp(zones::HERRING_QUAY, -48.0, 31.0, Vec2::Y),
    ford_ramp(zones::HERRING_QUAY, -48.0, 29.0, Vec2::NEG_Y),
    ford_ramp(zones::CUSTOMS_HOUSE, 47.0, 31.0, Vec2::Y),
    ford_ramp(zones::CUSTOMS_HOUSE, 47.0, 29.0, Vec2::NEG_Y),
];

/// The wells the three flights up the dyke climb out of, each in the floor of the Zone at its top,
/// a storey deep, with a balustrade along each side.
pub(super) const WELLS: [Sunken; 3] = [
    Sunken { zone: zones::DYKE_ROAD, min: v(-72.0, 48.0), max: v(-68.0, 48.2 + RUN), depth: STOREY, rim: false },
    Sunken { zone: zones::DYKE_ROAD, min: v(-22.8, 48.0), max: v(-17.2, 48.2 + LANDING + RUN), depth: STOREY, rim: false },
    Sunken { zone: zones::PUMPING_STATION, min: v(65.2, 48.0), max: v(70.8, 48.2 + LANDING + RUN), depth: STOREY, rim: false },
];

/// The Infills, one to three in each indoor Zone, so no two rooms share a shape. Each keeps clear
/// of the Doors, windows, Buyables, Spawn Points and every path-node edge, none comes more than
/// 1.1 m out of a wall, and none stands in or beside a Canal, a Ford, a stairwell or a Swing
/// Bridge's span or landings: the water's extent is its highest, so they clear it at every Tide.
const INFILLS: [Infill; 17] = {
    [
        // The Weigh House: a chimney breast in the west wall, a stair core in the east wall's
        // dry corner, and a pier in the south wall between the two windows.
        infill(zones::WEIGH_HOUSE, (-56.0, -20.5), (-55.0, -17.5)),
        infill(zones::WEIGH_HOUSE, (-27.0, -16.0), (-26.0, -13.6)),
        infill(zones::WEIGH_HOUSE, (-46.8, -40.0), (-45.2, -39.0)),
        // The Brewery: a cupboard in the north-west corner, a flue breast in the west wall past
        // the Box, and a pier in the north wall.
        infill(zones::BREWERY, (-80.0, -56.0), (-79.0, -55.0)),
        infill(zones::BREWERY, (-80.0, -35.5), (-79.0, -32.5)),
        infill(zones::BREWERY, (-68.5, -56.0), (-67.0, -55.0)),
        // The Warehouse: a hoist-motor cupboard in the north-west corner, a nib in the west wall
        // between its Door and the Box, and a buttress in the east wall past Speed Cola.
        infill(zones::WAREHOUSE, (-56.0, 0.0), (-54.9, 1.4)),
        infill(zones::WAREHOUSE, (-56.0, 14.6), (-55.1, 17.2)),
        infill(zones::WAREHOUSE, (-35.0, 20.0), (-34.0, 22.0)),
        // The Sluice House: a gear housing against each long wall inside, offset along it.
        infill(zones::SLUICE_HOUSE, (-5.0, 8.5), (-4.1, 11.5)),
        infill(zones::SLUICE_HOUSE, (4.1, 12.4), (5.0, 14.0)),
        // The Customs House: a pier in the north wall, a strongroom in the north-west corner and
        // a bonded-store nib in the east wall.
        infill(zones::CUSTOMS_HOUSE, (38.5, 47.0), (40.0, 48.0)),
        infill(zones::CUSTOMS_HOUSE, (14.0, 44.8), (15.0, 48.0)),
        infill(zones::CUSTOMS_HOUSE, (57.0, 44.5), (58.0, 47.0)),
        // The Pumping Station: a stair core in the corner by the dyke's edge, a pier in the
        // seaward wall between the windows, and a cupboard in the far corner.
        infill(zones::PUMPING_STATION, (44.0, 48.0), (45.0, 49.0)),
        infill(zones::PUMPING_STATION, (59.6, 58.9), (60.8, 60.0)),
        infill(zones::PUMPING_STATION, (78.9, 58.9), (80.0, 60.0)),
    ]
};

/// The Props. Most stand flush against a wall; the islands to run round are the Square's pump and
/// its stalls, the Brewery's vats, the Cheese Market's racks, the hull on the Shipyard's stocks and
/// the Coal Yard's heaps. The Levers' plinths (8) and the tide boards (6) are here too.
const PROPS: &[Prop] = {
    use PropKind::*;
    &[
        // The Town Square: the pump on its 5 m base, stalls, bollards, and a Lever for the
        // Market Bridge.
        p(Barrel, zones::TOWN_SQUARE, -4.0, GROUND, -24.0, (5.0, 1.4, 5.0)),
        p(Counter, zones::TOWN_SQUARE, 8.0, GROUND, -18.0, (3.0, 1.1, 1.2)),
        p(Counter, zones::TOWN_SQUARE, -14.0, GROUND, -16.0, (3.0, 1.1, 1.2)),
        p(Crate, zones::TOWN_SQUARE, 14.0, GROUND, -30.0, (1.2, 1.0, 1.2)),
        p(Barrel, zones::TOWN_SQUARE, 15.5, GROUND, -14.0, (0.5, 0.9, 0.5)),
        p(Barrel, zones::TOWN_SQUARE, 1.0, GROUND, -13.6, (0.5, 0.9, 0.5)),
        p(Machine, zones::TOWN_SQUARE, -16.5, GROUND, -13.0, (0.5, 1.1, 0.5)),
        p(Shelf, zones::TOWN_SQUARE, -12.0, GROUND, -11.6, (0.3, 2.0, 1.0)),
        // The Weigh House: the great beam scale on its dais, sacks and barrels.
        p(Machine, zones::WEIGH_HOUSE, -42.0, GROUND + 0.4, -29.0, (2.4, 2.4, 1.0)),
        p(Crate, zones::WEIGH_HOUSE, -53.5, GROUND, -37.0, (1.4, 1.2, 1.4)),
        p(Barrel, zones::WEIGH_HOUSE, -30.0, GROUND, -37.5, (0.9, 1.0, 0.9)),
        p(Barrel, zones::WEIGH_HOUSE, -52.5, GROUND, -20.0, (0.9, 1.0, 0.9)),
        p(Crate, zones::WEIGH_HOUSE, -32.0, GROUND, -36.0, (1.2, 1.2, 1.2)),
        // The Brewery: copper vats, barrel stacks, a dray cart in the yard.
        p(Barrel, zones::BREWERY, -72.0, GROUND, -44.0, (2.4, 3.0, 2.4)),
        p(Barrel, zones::BREWERY, -66.0, GROUND, -44.0, (2.4, 3.0, 2.4)),
        p(Barrel, zones::BREWERY, -72.0, GROUND, -34.0, (2.4, 3.0, 2.4)),
        p(Crate, zones::BREWERY, -78.5, GROUND, -50.0, (1.6, 1.4, 1.6)),
        p(Barrel, zones::BREWERY, -77.5, GROUND, -40.0, (0.9, 1.0, 0.9)),
        p(Counter, zones::BREWERY, -64.0, GROUND, -28.0, (3.0, 0.9, 1.4)),
        // The Cheese Market: waist-high cheese racks, porters' sledges.
        p(Shelf, zones::CHEESE_MARKET, 24.0, GROUND, -36.0, (0.5, 1.0, 4.0)),
        p(Shelf, zones::CHEESE_MARKET, 34.0, GROUND, -20.0, (4.0, 1.0, 0.5)),
        p(Shelf, zones::CHEESE_MARKET, 44.0, GROUND, -30.0, (0.5, 1.0, 4.0)),
        p(Crate, zones::CHEESE_MARKET, 50.0, GROUND, -20.0, (1.2, 0.9, 1.2)),
        p(Machine, zones::CHEESE_MARKET, 35.0, GROUND + 0.5, -29.0, (1.4, 1.2, 0.8)),
        p(Machine, zones::CHEESE_MARKET, 47.5, GROUND, -15.0, (0.5, 1.1, 0.5)),
        p(Shelf, zones::CHEESE_MARKET, 51.0, GROUND, -13.6, (0.3, 2.0, 1.0)),
        // The Almshouse Court: a small garden, a well, benches.
        p(Barrel, zones::ALMSHOUSE_COURT, 8.0, GROUND, -48.0, (1.6, 0.9, 1.6)),
        p(Bench, zones::ALMSHOUSE_COURT, -16.0, GROUND, -52.0, (3.0, 0.9, 0.7)),
        p(Bench, zones::ALMSHOUSE_COURT, 22.0, GROUND, -52.0, (3.0, 0.9, 0.7)),
        p(Rubble, zones::ALMSHOUSE_COURT, 30.0, GROUND, -46.0, (1.6, 0.9, 1.6)),
        p(Rubble, zones::ALMSHOUSE_COURT, -10.0, GROUND, -44.0, (1.4, 0.8, 1.4)),
        // The Windmill: millstones, sacks, still sails; the stage's cap on the stone base.
        p(Barrel, zones::WINDMILL, -64.0, GROUND, 6.0, (1.4, 0.6, 1.4)),
        p(Crate, zones::WINDMILL, -78.0, GROUND, 18.0, (1.6, 1.2, 1.6)),
        p(Crate, zones::WINDMILL, -60.0, GROUND, 22.0, (1.4, 1.1, 1.4)),
        p(Counter, zones::WINDMILL, -60.0, GROUND, 40.0, (2.0, 1.0, 1.2)),
        p(Pillar, zones::WINDMILL, -72.0, CREST, 40.0, (0.5, 3.0, 0.5)),
        p(Pillar, zones::WINDMILL, -64.0, CREST, 40.0, (0.5, 3.0, 0.5)),
        // The Warehouse: hoist beams, crates, sacks by both water doors.
        p(Crate, zones::WAREHOUSE, -52.0, GROUND, 4.0, (1.6, 1.4, 1.6)),
        p(Crate, zones::WAREHOUSE, -50.0, GROUND, 20.0, (1.6, 1.4, 1.6)),
        p(Crate, zones::WAREHOUSE, -42.0, GROUND, 12.0, (1.2, 1.2, 1.2)),
        p(Pillar, zones::WAREHOUSE, -45.0, GROUND, 8.0, (0.6, 4.0, 0.6)),
        p(Pillar, zones::WAREHOUSE, -45.0, GROUND, 17.0, (0.6, 4.0, 0.6)),
        p(Shelf, zones::WAREHOUSE, -36.5, GROUND, 17.5, (0.5, 2.2, 3.0)),
        // The Lock Yard: the lock keeper's hut, capstans, bollards, a tide board.
        p(Crate, zones::LOCK_YARD, -29.0, GROUND, 8.0, (2.4, 2.2, 2.4)),
        p(Barrel, zones::LOCK_YARD, -18.0, GROUND, 14.0, (0.7, 0.9, 0.7)),
        p(Barrel, zones::LOCK_YARD, -26.0, GROUND, 16.0, (0.7, 0.9, 0.7)),
        p(Shelf, zones::LOCK_YARD, -17.5, GROUND, 1.6, (0.3, 2.0, 1.0)),
        p(Machine, zones::LOCK_YARD, -17.5, GROUND, 4.0, (0.5, 1.1, 0.5)),
        p(Machine, zones::LOCK_YARD, -18.5, GROUND, 21.5, (0.5, 1.1, 0.5)),
        p(Shelf, zones::LOCK_YARD, -20.5, GROUND, 22.0, (1.0, 2.0, 0.3)),
        // The Sluice House: the two winches and their gear wheels.
        p(Machine, zones::SLUICE_HOUSE, -2.0, GROUND + 0.6, 11.0, (0.9, 1.6, 0.9)),
        p(Machine, zones::SLUICE_HOUSE, 2.0, GROUND + 0.6, 11.0, (0.9, 1.6, 0.9)),
        // The Toll Quay: the tollhouse booth, a barrier pole, a tide board.
        p(Crate, zones::TOLL_QUAY, 20.0, GROUND, 8.0, (1.8, 2.2, 1.8)),
        p(Counter, zones::TOLL_QUAY, 26.0, GROUND, 15.0, (1.0, 1.0, 2.2)),
        p(Shelf, zones::TOLL_QUAY, 17.0, GROUND, 18.0, (0.3, 2.0, 1.0)),
        p(Machine, zones::TOLL_QUAY, 31.5, GROUND, 23.3, (0.5, 1.1, 0.5)),
        p(Machine, zones::TOLL_QUAY, 20.5, GROUND, 22.5, (0.5, 1.1, 0.5)),
        // The Shipyard: a hull on the stocks (a wall to weave round), timber stacks.
        p(Counter, zones::SHIPYARD, 44.0, GROUND, 12.0, (10.0, 2.4, 3.0)),
        p(Crate, zones::SHIPYARD, 38.0, GROUND, 4.0, (3.0, 1.6, 1.4)),
        p(Crate, zones::SHIPYARD, 38.0, GROUND, 20.0, (3.0, 1.6, 1.4)),
        p(Machine, zones::SHIPYARD, 48.0, GROUND, 1.2, (0.5, 1.1, 0.5)),
        p(Machine, zones::SHIPYARD, 39.0, GROUND, 1.3, (0.5, 1.1, 0.5)),
        // The Coal Yard: coal heaps (tall), a hoist frame, wagons on rails.
        p(Rubble, zones::COAL_YARD, 68.0, GROUND, 8.0, (4.0, 2.4, 4.0)),
        p(Rubble, zones::COAL_YARD, 72.0, GROUND, 30.0, (4.0, 2.4, 4.0)),
        p(Rubble, zones::COAL_YARD, 64.0, GROUND, 38.0, (3.0, 2.0, 3.0)),
        p(Machine, zones::COAL_YARD, 66.0, GROUND, 24.0, (2.4, 1.4, 1.4)),
        p(Pillar, zones::COAL_YARD, 78.0, GROUND, 24.0, (0.6, 3.5, 0.6)),
        // The Herring Quay: herring barrels, net racks, the smokehouse; barges lie beyond the rail.
        p(Barrel, zones::HERRING_QUAY, -50.0, GROUND, 40.0, (0.9, 1.0, 0.9)),
        p(Barrel, zones::HERRING_QUAY, -34.0, GROUND, 39.0, (0.9, 1.0, 0.9)),
        p(Shelf, zones::HERRING_QUAY, -28.0, GROUND, 41.0, (3.0, 2.2, 0.5)),
        p(Shelf, zones::HERRING_QUAY, -6.0, GROUND, 42.0, (3.0, 2.2, 0.5)),
        p(Crate, zones::HERRING_QUAY, 6.0, GROUND, 41.0, (1.4, 1.2, 1.4)),
        p(Machine, zones::HERRING_QUAY, -26.5, GROUND, 38.0, (0.5, 1.1, 0.5)),
        p(Shelf, zones::HERRING_QUAY, -22.0, GROUND, 38.0, (1.0, 2.0, 0.3)),
        // The Customs House: counters, bonded casks, a wall clock.
        p(Counter, zones::CUSTOMS_HOUSE, 24.0, GROUND, 42.0, (4.0, 1.1, 1.0)),
        p(Barrel, zones::CUSTOMS_HOUSE, 46.0, GROUND, 41.0, (0.9, 1.0, 0.9)),
        p(Barrel, zones::CUSTOMS_HOUSE, 54.0, GROUND, 41.0, (0.9, 1.0, 0.9)),
        p(Machine, zones::CUSTOMS_HOUSE, 28.0, GROUND, 38.5, (0.5, 1.1, 0.5)),
        p(Shelf, zones::CUSTOMS_HOUSE, 20.0, GROUND, 37.5, (0.3, 2.0, 1.0)),
        // The Dyke Road: bollards, low sandbag stacks, a beacon mast.
        p(Sandbags, zones::DYKE_ROAD, -50.0, CREST, 56.0, (2.4, 1.0, 0.8)),
        p(Sandbags, zones::DYKE_ROAD, -2.0, CREST, 56.0, (2.4, 1.0, 0.8)),
        p(Barrel, zones::DYKE_ROAD, 20.0, CREST, 55.0, (0.5, 0.8, 0.5)),
        p(Pillar, zones::DYKE_ROAD, 30.0, CREST, 55.0, (0.5, 6.0, 0.5)),
        p(Crate, zones::DYKE_ROAD, -60.0, CREST, 56.0, (1.2, 1.0, 1.2)),
        // The Pumping Station: the beam engine (the centrepiece), boilers.
        p(Machine, zones::PUMPING_STATION, 62.0, CREST, 54.0, (6.0, 2.6, 2.4)),
        p(Machine, zones::PUMPING_STATION, 49.0, CREST, 52.0, (2.0, 2.2, 2.0)),
        p(Machine, zones::PUMPING_STATION, 76.0, CREST, 52.0, (2.0, 2.2, 2.0)),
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

fn door(a: ZoneId, b: ZoneId, price: u64) -> Gap {
    Gap::Door(Some((a, b)), Some(price))
}

/// The gate Door of a Swing Bridge: bought like a Door, but it joins nothing itself.
fn gate(a: ZoneId, b: ZoneId, price: u64) -> Gap {
    Gap::Gate((a, b), price)
}

/// The gate Door of a Lock Gate: a Power Door that joins nothing, so the gate's Rest joins the
/// Zones once Power is on and it stands Shut.
fn pgate(a: ZoneId, b: ZoneId) -> Gap {
    Gap::PowerGate((a, b))
}

/// A Power Door.
fn pdoor(a: ZoneId, b: ZoneId) -> Gap {
    Gap::Door(Some((a, b)), None)
}

/// A pocket of floor outside the window at `centre` looking `out`, walled in, where Zombies gather,
/// standing on `base` (the ground, or the sea bed under the dyke).
fn pocket(b: &mut Builder, centre: Vec3, out: Vec2) {
    let base = if centre.y >= CREST && centre.z >= 60.0 { BED } else { 0.0 };
    const POCKET: f32 = 4.0;
    const WALL: f32 = 0.3;
    const HEIGHT: f32 = 2.6;
    let outside = palette(MapId::Polder, None);
    let out3 = Vec3::new(out.x, 0.0, out.y);
    let across = Vec3::new(out.y.abs(), 0.0, out.x.abs());
    let depth = out3.abs();
    let floor = centre.y;
    let middle = centre + out3 * POCKET / 2.0;
    let thick = (floor - base).max(0.2);
    let size = across * POCKET + depth * POCKET + Vec3::Y * thick;
    b.block(size, Vec3::new(middle.x, floor - thick / 2.0, middle.z), outside.floor);
    let rise = Vec3::Y * (floor + HEIGHT / 2.0);
    let far = centre + out3 * (POCKET - WALL / 2.0);
    b.block(across * POCKET + depth * WALL + Vec3::Y * HEIGHT, Vec3::new(far.x, 0.0, far.z) + rise, outside.wall);
    for side in [-1.0, 1.0] {
        let end = middle + across * side * (POCKET / 2.0 - WALL / 2.0);
        b.block(across * WALL + depth * POCKET + Vec3::Y * HEIGHT, Vec3::new(end.x, 0.0, end.z) + rise, outside.wall);
    }
}

/// The walls and Doors of the town, the dyke and the bridges.
fn build(b: &mut Builder) {
    // The town wall: the Brewery's, the canal's culverts, the Windmill's, and the dyke's ends.
    zwall(b, -80.0, (-56.0, -12.0), GROUND, H, vec![]);
    zwall(b, -80.0, (-12.0, 0.0), -4.5, 8.5, vec![]);
    zwall(b, -80.0, (0.0, 48.0), GROUND, H, vec![]);
    zwall(b, -80.0, (48.0, 60.0), CREST, H, vec![]);
    zwall(b, 80.0, (-12.0, 0.0), -4.5, 8.5, vec![]);
    zwall(b, 80.0, (0.0, 48.0), GROUND, H, vec![]);
    zwall(b, 80.0, (48.0, 60.0), CREST, H, vec![]);
    xwall(b, (-80.0, -56.0), -56.0, GROUND, H, vec![]);
    xwall(b, (-26.0, 40.0), -56.0, GROUND, H, vec![]);

    // The south bank's south wall: the Weigh House's, the Square's and the Cheese Market's over
    // the Almshouse Court, with the Doors to the Court, and the shopfronts' strip.
    xwall(b, (-56.0, -26.0), -40.0, GROUND, H, vec![(-50.0, Gap::Window), (-42.0, Gap::Window)]);
    xwall(b, (-26.0, 18.0), -40.0, GROUND, H, vec![(-6.0, door(zones::TOWN_SQUARE, zones::ALMSHOUSE_COURT, DOOR_PRICE_TOWN_SQUARE_ALMSHOUSE_COURT))]);
    xwall(b, (18.0, 54.0), -40.0, GROUND, H, vec![(29.0, door(zones::CHEESE_MARKET, zones::ALMSHOUSE_COURT, DOOR_PRICE_CHEESE_MARKET_ALMSHOUSE_COURT)), (45.0, Gap::Window), (50.0, Gap::Window)]);
    xwall(b, (-24.0, -16.0), -36.0, GROUND, H, vec![(-22.0, Gap::Window), (-18.0, Gap::Window)]);
    zwall(b, -24.0, (-40.0, -36.0), GROUND, H, vec![]);
    zwall(b, -16.0, (-40.0, -36.0), GROUND, H, vec![]);
    // West and east walls of the south bank, and the Court's ends.
    zwall(b, -56.0, (-56.0, -40.0), GROUND, H, vec![(-52.0, Gap::Window), (-46.0, Gap::Window)]);
    zwall(b, -56.0, (-40.0, -12.0), GROUND, H, vec![(-26.0, door(zones::WEIGH_HOUSE, zones::BREWERY, DOOR_PRICE_WEIGH_HOUSE_BREWERY))]);
    zwall(b, -26.0, (-56.0, -40.0), GROUND, H, vec![(-52.0, Gap::Window), (-46.0, Gap::Window)]);
    zwall(b, -26.0, (-40.0, -12.0), GROUND, H, vec![(-26.0, door(zones::TOWN_SQUARE, zones::WEIGH_HOUSE, DOOR_PRICE_TOWN_SQUARE_WEIGH_HOUSE))]);
    zwall(b, 18.0, (-40.0, -12.0), GROUND, H, vec![(-26.0, door(zones::TOWN_SQUARE, zones::CHEESE_MARKET, DOOR_PRICE_TOWN_SQUARE_CHEESE_MARKET))]);
    zwall(b, 40.0, (-56.0, -40.0), GROUND, H, vec![]);
    zwall(b, 54.0, (-40.0, -12.0), GROUND, H, vec![]);

    // The quay rails along the Town Canal's south bank: the Brewery's (round the Humpback Bridge),
    // the Weigh House's (with Ford F1's stair), the Square's (round the Market Bridge's pen), the
    // Cheese Market's (with F2's stair, round the Cheese Bridge's pen).
    xwall(b, (-80.0, -70.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (-66.0, -56.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (-56.0, -44.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (-42.0, -26.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (-26.0, -24.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (-20.0, 18.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (18.0, 25.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (27.0, 42.0), -12.0, GROUND, RAIL, vec![]);
    xwall(b, (46.0, 54.0), -12.0, GROUND, RAIL, vec![]);
    // The Market Bridge's pen (D4) and the Cheese Bridge's (D6).
    xwall(b, (-24.0, -20.0), -16.0, GROUND, FENCE, vec![(-22.0, gate(zones::TOWN_SQUARE, zones::LOCK_YARD, DOOR_PRICE_TOWN_SQUARE_LOCK_YARD))]);
    zwall(b, -24.0, (-16.0, -12.0), GROUND, FENCE, vec![]);
    zwall(b, -20.0, (-16.0, -12.0), GROUND, FENCE, vec![]);
    xwall(b, (42.0, 46.0), -16.0, GROUND, FENCE, vec![(44.0, gate(zones::CHEESE_MARKET, zones::SHIPYARD, DOOR_PRICE_CHEESE_MARKET_SHIPYARD))]);
    zwall(b, 42.0, (-16.0, -12.0), GROUND, FENCE, vec![]);
    zwall(b, 46.0, (-16.0, -12.0), GROUND, FENCE, vec![]);

    // The Town Canal's north bank: the Windmill's rail (round the Humpback's landing), the
    // Warehouse's wall with its water door D18, the Lock Yard's rail (the Market Bridge lands
    // here), the island's, the Toll Quay's (with F2's iron fence and its water gate D20), the
    // Shipyard's (the Cheese Bridge lands here) and the Coal Yard's.
    xwall(b, (-80.0, -70.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (-66.0, -56.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (-56.0, -34.0), 0.0, GROUND, H, vec![(-43.0, door(zones::WEIGH_HOUSE, zones::WAREHOUSE, DOOR_PRICE_WEIGH_HOUSE_WAREHOUSE))]);
    xwall(b, (-34.0, -24.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (-20.0, -13.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (-6.0, 6.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (13.0, 20.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (20.0, 32.0), 0.0, GROUND, FENCE, vec![(26.0, door(zones::CHEESE_MARKET, zones::TOLL_QUAY, DOOR_PRICE_CHEESE_MARKET_TOLL_QUAY))]);
    xwall(b, (32.0, 34.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (34.0, 42.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (46.0, 58.0), 0.0, GROUND, RAIL, vec![]);
    xwall(b, (58.0, 80.0), 0.0, GROUND, RAIL, vec![]);
    // The Humpback Bridge's end: the Windmill's gate across the deck (D8), and the deck's rails.
    xwall(b, (-70.0, -66.0), -0.2, GROUND + 1.5, H, vec![(-68.0, door(zones::BREWERY, zones::WINDMILL, DOOR_PRICE_BREWERY_WINDMILL))]);
    zwall(b, -70.1, (-12.0, -0.2), GROUND + 1.5, RAIL, vec![]);
    zwall(b, -65.9, (-12.0, -0.2), GROUND + 1.5, RAIL, vec![]);

    // The walls between the Zones on the town's middle band.
    zwall(b, -56.0, (0.0, 24.0), GROUND, H, vec![(12.0, door(zones::WINDMILL, zones::WAREHOUSE, DOOR_PRICE_WINDMILL_WAREHOUSE))]);
    zwall(b, -56.0, (24.0, 36.0), -4.5, 8.5, vec![]);
    zwall(b, -56.0, (36.0, 48.0), GROUND, H, vec![]);
    zwall(b, -34.0, (0.0, 24.0), GROUND, H, vec![(12.0, door(zones::WAREHOUSE, zones::LOCK_YARD, DOOR_PRICE_WAREHOUSE_LOCK_YARD))]);
    zwall(b, 34.0, (0.0, 24.0), GROUND, H, vec![(12.0, door(zones::TOLL_QUAY, zones::SHIPYARD, DOOR_PRICE_TOLL_QUAY_SHIPYARD))]);
    zwall(b, 58.0, (0.0, 24.0), GROUND, H, vec![(12.0, door(zones::SHIPYARD, zones::COAL_YARD, DOOR_PRICE_SHIPYARD_COAL_YARD))]);
    zwall(b, 58.0, (24.0, 36.0), -4.5, 8.5, vec![]);
    zwall(b, 58.0, (36.0, 48.0), GROUND, H, vec![(42.0, door(zones::CUSTOMS_HOUSE, zones::COAL_YARD, DOOR_PRICE_CUSTOMS_HOUSE_COAL_YARD))]);
    zwall(b, 14.0, (36.0, 48.0), GROUND, H, vec![(42.0, door(zones::HERRING_QUAY, zones::CUSTOMS_HOUSE, DOOR_PRICE_HERRING_QUAY_CUSTOMS_HOUSE))]);

    // The Harbour's south bank: the Warehouse's wall with its water door D19 (Ford F3's far
    // bank), the Lock Yard's rail round the Herring Bridge's pen (D5), the island's rail, the Toll
    // Quay's round the Customs Bridge's pen (D7), and the Shipyard's iron fence with F4's gate (D21).
    xwall(b, (-56.0, -34.0), 24.0, GROUND, H, vec![(-48.0, door(zones::HERRING_QUAY, zones::WAREHOUSE, DOOR_PRICE_HERRING_QUAY_WAREHOUSE))]);
    xwall(b, (-34.0, -26.0), 24.0, GROUND, RAIL, vec![]);
    xwall(b, (-22.0, -13.0), 24.0, GROUND, RAIL, vec![]);
    xwall(b, (-6.0, 6.0), 24.0, GROUND, RAIL, vec![]);
    xwall(b, (13.0, 22.0), 24.0, GROUND, RAIL, vec![]);
    xwall(b, (26.0, 34.0), 24.0, GROUND, RAIL, vec![]);
    xwall(b, (34.0, 40.0), 24.0, GROUND, RAIL, vec![]);
    xwall(b, (40.0, 54.0), 24.0, GROUND, FENCE, vec![(47.0, door(zones::CUSTOMS_HOUSE, zones::SHIPYARD, DOOR_PRICE_CUSTOMS_HOUSE_SHIPYARD))]);
    xwall(b, (54.0, 58.0), 24.0, GROUND, RAIL, vec![]);
    xwall(b, (-26.0, -22.0), 20.0, GROUND, FENCE, vec![(-24.0, gate(zones::LOCK_YARD, zones::HERRING_QUAY, DOOR_PRICE_LOCK_YARD_HERRING_QUAY))]);
    zwall(b, -26.0, (20.0, 24.0), GROUND, FENCE, vec![]);
    zwall(b, -22.0, (20.0, 24.0), GROUND, FENCE, vec![]);
    xwall(b, (22.0, 26.0), 20.0, GROUND, FENCE, vec![(24.0, gate(zones::TOLL_QUAY, zones::CUSTOMS_HOUSE, DOOR_PRICE_TOLL_QUAY_CUSTOMS_HOUSE))]);
    zwall(b, 22.0, (20.0, 24.0), GROUND, FENCE, vec![]);
    zwall(b, 26.0, (20.0, 24.0), GROUND, FENCE, vec![]);
    // The north bank: the Herring Quay's rail (Ford F3's stair, the Herring Bridge lands), the
    // Customs House's (the Customs Bridge lands, F4's stair).
    xwall(b, (-56.0, -50.0), 36.0, GROUND, RAIL, vec![]);
    xwall(b, (-46.0, -26.0), 36.0, GROUND, RAIL, vec![]);
    xwall(b, (-22.0, 14.0), 36.0, GROUND, RAIL, vec![]);
    xwall(b, (14.0, 22.0), 36.0, GROUND, RAIL, vec![]);
    xwall(b, (26.0, 46.0), 36.0, GROUND, RAIL, vec![]);
    xwall(b, (48.0, 58.0), 36.0, GROUND, RAIL, vec![]);

    // The lock: the Lock Yard's rail along the West Chamber with PD1's wicket at the Inland Gate,
    // the Toll Quay's along the East Chamber with PD2's at the Sea Gate, and the island's.
    zwall(b, -13.0, (0.0, 24.0), GROUND, RAIL, vec![(2.5, pgate(zones::LOCK_YARD, zones::SLUICE_HOUSE))]);
    zwall(b, 13.0, (0.0, 24.0), GROUND, RAIL, vec![(21.5, pgate(zones::TOLL_QUAY, zones::SLUICE_HOUSE))]);
    // The island's rail, open where each gate's top lands (1.4 m: the walkway and its rails).
    zwall(b, -6.0, (0.0, 1.8), GROUND, RAIL, vec![]);
    zwall(b, -6.0, (3.2, 24.0), GROUND, RAIL, vec![]);
    zwall(b, 6.0, (0.0, 20.8), GROUND, RAIL, vec![]);
    zwall(b, 6.0, (22.2, 24.0), GROUND, RAIL, vec![]);
    // The sluice house on the island: open at both ends.
    xwall(b, (-5.0, 5.0), 5.0, GROUND, H, vec![(0.0, Gap::Open { width: 4.0, height: 3.0 })]);
    xwall(b, (-5.0, 5.0), 17.0, GROUND, H, vec![(0.0, Gap::Open { width: 4.0, height: 3.0 })]);
    zwall(b, -5.0, (5.0, 17.0), GROUND, H, vec![]);
    zwall(b, 5.0, (5.0, 17.0), GROUND, H, vec![]);
    // The culvert grate's strip at the island's north tip.
    xwall(b, (-2.0, 2.0), 20.0, GROUND, H, vec![(0.0, Gap::Window)]);
    zwall(b, -2.0, (20.0, 24.0), GROUND, H, vec![]);
    zwall(b, 2.0, (20.0, 24.0), GROUND, H, vec![]);

    // The four Swing Bridges' Leaves and the two Lock Gates' are Pieces (`SHIFTING`), spawned with
    // the Map.

    // The Dyke: the face up from the town, with the foot of the three ways up in it, and the
    // wall between the Dyke Road and the Pumping Station.
    xwall(
        b,
        (-80.0, 80.0),
        48.0,
        GROUND,
        H,
        vec![
            (-70.0, door(zones::WINDMILL, zones::DYKE_ROAD, DOOR_PRICE_WINDMILL_DYKE_ROAD)),
            (-20.0, door(zones::HERRING_QUAY, zones::DYKE_ROAD, DOOR_PRICE_HERRING_QUAY_DYKE_ROAD)),
            (68.0, pdoor(zones::COAL_YARD, zones::PUMPING_STATION)),
        ],
    );
    zwall(b, 44.0, (48.0, 60.0), CREST, H, vec![(53.0, door(zones::DYKE_ROAD, zones::PUMPING_STATION, DOOR_PRICE_DYKE_ROAD_PUMPING_STATION))]);
    // The crest's inner parapet, with a gap over each drop (beside D11, D12 and PD3).
    xwall(b, (-80.0, -72.0), 48.0, CREST, PARAPET, vec![]);
    xwall(b, (-68.0, -64.0), 48.0, CREST, PARAPET, vec![]);
    xwall(b, (-60.0, -22.8), 48.0, CREST, PARAPET, vec![]);
    xwall(b, (-17.2, -14.0), 48.0, CREST, PARAPET, vec![]);
    xwall(b, (-10.0, 44.0), 48.0, CREST, PARAPET, vec![]);
    xwall(b, (44.0, 58.0), 48.0, CREST, PARAPET, vec![]);
    xwall(b, (62.0, 65.2), 48.0, CREST, PARAPET, vec![]);
    xwall(b, (70.8, 80.0), 48.0, CREST, PARAPET, vec![]);
    // The seaward parapet is low between the windows and full height round them; the boiler
    // house's wall is full height.
    xwall(b, (-80.0, -34.0), 60.0, CREST, PARAPET, vec![]);
    xwall(b, (-34.0, -26.0), 60.0, CREST, H, vec![(-30.0, Gap::Window)]);
    xwall(b, (-26.0, 6.0), 60.0, CREST, PARAPET, vec![]);
    xwall(b, (6.0, 14.0), 60.0, CREST, H, vec![(10.0, Gap::Window)]);
    xwall(b, (14.0, 44.0), 60.0, CREST, PARAPET, vec![]);
    xwall(b, (44.0, 80.0), 60.0, CREST, H, vec![(55.0, Gap::Window), (70.0, Gap::Window)]);
    // A balustrade along each side of every stairwell, so nothing walks over a well's rim.
    for well in &WELLS {
        let (floor, length) = (MapId::Polder.layout().floor(well.zone), well.max.y - well.min.y);
        let paint = palette(MapId::Polder, Some(well.zone)).trim;
        for x in [well.min.x + 0.1, well.max.x - 0.1] {
            b.block(Vec3::new(0.2, RAIL, length), Vec3::new(x, floor + RAIL / 2.0, (well.min.y + well.max.y) / 2.0), paint);
        }
    }

    // Partitions that fence a strip off a Zone's floor for its windows' pockets: the Windmill's
    // at its foot and on its stage, the Warehouse's, the Lock Yard's, the Toll Quay's, the
    // Shipyard's, the Coal Yard's, the Herring Quay's and the Customs House's.
    zwall(b, -76.0, (4.0, 8.0), GROUND, H, vec![(6.0, Gap::Window)]);
    xwall(b, (-70.0, -66.0), 36.0, CREST, H, vec![(-68.0, Gap::Window)]);
    zwall(b, -38.0, (2.0, 10.0), GROUND, H, vec![(4.0, Gap::Window), (8.0, Gap::Window)]);
    xwall(b, (-34.0, -26.0), 20.0, GROUND, H, vec![(-32.0, Gap::Window), (-28.0, Gap::Window)]);
    zwall(b, 30.0, (17.0, 21.0), GROUND, H, vec![(19.0, Gap::Window)]);
    zwall(b, 54.0, (2.0, 10.0), GROUND, H, vec![(4.0, Gap::Window), (8.0, Gap::Window)]);
    zwall(b, 76.0, (4.0, 12.0), GROUND, H, vec![(6.0, Gap::Window), (10.0, Gap::Window)]);
    xwall(b, (-44.0, -36.0), 44.0, GROUND, H, vec![(-42.0, Gap::Window), (-38.0, Gap::Window)]);
    xwall(b, (28.0, 36.0), 44.0, GROUND, H, vec![(30.0, Gap::Window), (34.0, Gap::Window)]);
    // The Windmill's stage: its stone base is the Raised Floor; rails round its edges.
    zwall(b, -73.0, (25.0, 36.0), CREST, RAIL, vec![]);
    zwall(b, -63.0, (25.0, 36.0), CREST, RAIL, vec![]);
    xwall(b, (-73.0, -69.5), 25.0, CREST, RAIL, vec![]);
    xwall(b, (-66.5, -63.0), 25.0, CREST, RAIL, vec![]);
    // The Pumping Station's cupola, with the tide bell in it.
    b.block(Vec3::new(3.0, 2.0, 3.0), Vec3::new(62.0, 2.0 * STOREY + 1.0 + 0.3, 54.0), STONE);
    b.block(Vec3::new(1.0, 1.0, 1.0), Vec3::new(62.0, 2.0 * STOREY + 2.8, 54.0), IRON);

    // A pocket of floor outside every window, walled in, where Zombies gather.
    for &(_, centre, out) in &WINDOWS {
        pocket(b, centre, out);
    }
    let _ = (SETT, WHITE, BERM);
}

pub(super) const OPEN: crate::enemies::nav::Gate = crate::enemies::nav::Gate::Open;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::enemies::nav::Gate;
    use crate::maps::map::MapId;

    fn polder() -> &'static Layout {
        MapId::Polder.layout()
    }

    #[test]
    fn sixteen_zones_starting_in_the_town_square_centred_on_the_origin() {
        assert_eq!(polder().ids().len(), 16);
        assert_eq!(polder().start_zone(), zones::TOWN_SQUARE);
        assert_eq!(polder().plan, (Vec2::new(-80.0, -56.0), Vec2::new(80.0, 66.0)));
        assert_eq!((crate::maps::map::MapId::Polder.layout().floor(zones::DYKE_ROAD), crate::maps::map::MapId::Polder.layout().floor(zones::PUMPING_STATION), crate::maps::map::MapId::Polder.layout().floor(zones::TOWN_SQUARE)), (CREST, CREST, GROUND));
    }

    /// 23 bought Doors and 3 Power Doors, and the cheapest way to the Power costs 5500.
    #[test]
    fn twenty_three_bought_doors_three_power_doors_and_5500_to_the_power() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;

        let mut sim = Sim::on(MapId::Polder, 60.0, |_| {});
        let doors: Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> = sim
            .world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.route(), door.price)).collect::<Vec<_>>())
            .unwrap();
        assert_eq!(doors.len(), 26);
        assert_eq!(doors.iter().filter(|(_, price)| price.is_none()).count(), 3);
        let mut cost: HashMap<ZoneId, u64> = HashMap::from([(zones::TOWN_SQUARE, 0)]);
        for _ in 0..16 {
            for &(joins, price) in &doors {
                let (Some((a, b)), Some(price)) = (joins, price) else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    let Some(&here) = cost.get(&from) else { continue };
                    let best = cost.entry(to).or_insert(u64::MAX);
                    *best = (*best).min(here + price);
                }
            }
        }
        assert_eq!(cost[&zones::PUMPING_STATION], 5500);
    }

    #[test]
    fn thirty_barriers_no_risers_or_vents_and_a_hellhound_spawn_in_every_zone() {
        assert_eq!(MapId::Polder.barriers().count(), 30);
        assert!(polder().risers.is_empty() && polder().vents.is_empty());
        assert!(polder().sections.is_empty() && polder().generators.is_empty() && !polder().dark());
        assert_eq!(polder().hellhound_spawns.len(), 19);
        for &zone in polder().ids() {
            let want = if matches!(zone, zones::TOWN_SQUARE | zones::HERRING_QUAY | zones::SHIPYARD) { 2 } else { 1 };
            assert_eq!(polder().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), want, "{}", crate::maps::map::MapId::Polder.layout().zone_name(zone));
        }
        let specials: Vec<ZoneId> = polder().special_spawns.iter().map(|&(zone, _)| zone).collect();
        assert_eq!(specials, [zones::TOWN_SQUARE, zones::HERRING_QUAY, zones::SHIPYARD, zones::DYKE_ROAD]);
        let boxes: Vec<ZoneId> = MapId::Polder.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(boxes, [zones::BREWERY, zones::ALMSHOUSE_COURT, zones::WAREHOUSE, zones::SHIPYARD, zones::CUSTOMS_HOUSE, zones::COAL_YARD]);
    }

    /// The three drops are one-way edges gated on the Door beside each, and none is a fixed join.
    #[test]
    fn three_drops_each_gated_on_the_door_beside_it() {
        assert!(polder().fixed_joins.is_empty());
        let drops: Vec<(ZoneId, ZoneId)> = data::EDGES
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::DoorDrop(a, b) => Some((a, b)),
                _ => None,
            })
            .collect();
        assert_eq!(drops, [(zones::WINDMILL, zones::DYKE_ROAD), (zones::HERRING_QUAY, zones::DYKE_ROAD), (zones::COAL_YARD, zones::PUMPING_STATION)]);
    }

    /// Each Ford's channel is Shallow at Low and Deep above, its berms dry at Low, Shallow at Mid
    /// and Deep at High, and every Deep reach is Deep at every level.
    #[test]
    fn the_fords_can_be_waded_at_their_levels_and_the_reaches_never() {
        use crate::maps::map::{TideLevel, Wading, water_at};
        let at = |level, x: f32, y: f32, z: f32| water_at(polder(), level, Vec3::new(x, y, z));
        for (x, z) in [(-47.0, -6.0), (22.0, -6.0), (-52.0, 30.0), (43.0, 30.0)] {
            assert_eq!(at(TideLevel::Low, x, -2.2, z), Some(Wading::Shallow), "the channel at {x}, {z}");
            assert_eq!(at(TideLevel::Mid, x, -2.2, z), Some(Wading::Deep));
            assert_eq!(at(TideLevel::High, x, -2.2, z), Some(Wading::Deep));
        }
        for (x, z) in [(-47.0, -10.25), (22.5, -10.25), (-51.5, 34.25), (51.0, 34.25)] {
            assert_eq!(at(TideLevel::Low, x, -1.6, z), None, "the berm at {x}, {z} is dry at Low");
            assert_eq!(at(TideLevel::Mid, x, -1.6, z), Some(Wading::Shallow));
            assert_eq!(at(TideLevel::High, x, -1.6, z), Some(Wading::Deep));
        }
        for level in TideLevel::ALL {
            for (x, z) in [(-60.0, -6.0), (0.0, -6.0), (10.0, 30.0), (-9.0, 12.0), (0.0, 63.0)] {
                assert_eq!(at(level, x, -4.5, z), Some(Wading::Deep), "the reach at {x}, {z} at {level:?}");
            }
        }
        assert!(polder().water.iter().all(|pool| matches!(pool.level, crate::maps::map::Level::Canal(_))));
        assert_eq!(polder().canals().len(), 3);
    }

    /// Every dry point of an indoor Zone's floor, clear of walls, is within reach of a lamp.
    #[test]
    fn every_dry_point_of_an_indoor_zone_is_within_reach_of_a_lamp() {
        for &zone in polder().ids().iter().filter(|&&zone| polder().indoor(zone)) {
            let (lo, hi) = crate::maps::map::MapId::Polder.layout().volume(zone);
            let lamps: Vec<Vec2> = polder().lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let mut x = lo.x + 1.0;
            while x < hi.x - 1.0 {
                let mut z = lo.z + 1.0;
                while z < hi.z - 1.0 {
                    let dry = !polder().sunken.iter().any(|s| s.depth >= 1.5 && x >= s.min.x && x <= s.max.x && z >= s.min.y && z <= s.max.y);
                    if dry {
                        let nearest = lamps.iter().map(|lamp| lamp.distance(Vec2::new(x, z))).fold(f32::MAX, f32::min);
                        assert!(nearest <= LAMP_REACH, "({x}, {z}) in {zone:?} is {nearest} m from a lamp");
                    }
                    z += 0.5;
                }
                x += 0.5;
            }
        }
    }

    /// Whether two footprints overlap across the floor (touching along a wall doesn't).
    fn overlap((a_min, a_max): (Vec2, Vec2), (b_min, b_max): (Vec2, Vec2)) -> bool {
        a_min.cmplt(b_max).all() && b_min.cmplt(a_max).all()
    }

    /// An Infill stays clear of the water at every Tide level (every Pool and Sunken floor here is
    /// at its fullest extent, which the Tide only ever fills to), and clear of every Swing Bridge
    /// and Lock Gate Leaf wherever it rests and of the landings at its ends.
    #[test]
    fn every_infill_keeps_clear_of_the_water_at_every_tide_and_of_the_bridges() {
        let mut bad = Vec::new();
        for infill in polder().infills {
            let at = (infill.min, infill.max);
            let what = format!("the Infill at {}..{} in {}", infill.min, infill.max, crate::maps::map::MapId::Polder.layout().zone_name(infill.zone));
            for pool in polder().water {
                if overlap(at, (pool.min, pool.max)) {
                    bad.push(format!("{what} stands in the water at {}..{}", pool.min, pool.max));
                }
            }
            for sunken in polder().sunken {
                if overlap(at, (sunken.min, sunken.max)) {
                    bad.push(format!("{what} stands in the sunken floor at {}..{}", sunken.min, sunken.max));
                }
            }
            for piece in SHIFTING.iter() {
                for (i, leaf) in piece.leaves.iter().enumerate() {
                    for rest in piece.rests {
                        let yaw = rest.at[i];
                        let centre = leaf.centre(yaw);
                        let (c, n) = (yaw.cos().abs(), yaw.sin().abs());
                        let half = Vec2::new(c * leaf.size.x + n * leaf.size.z, n * leaf.size.x + c * leaf.size.z) / 2.0;
                        // A metre of landing all round the Leaf.
                        let reach = half + Vec2::ONE;
                        let middle = Vec2::new(centre.x, centre.z);
                        if overlap(at, (middle - reach, middle + reach)) {
                            bad.push(format!("{what} is in the way of a Leaf at {centre}"));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

//! The Refinery's Zones, numbered in the order listed: the first is where every Run starts.

use bevy::prelude::*;
use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;
/// The Refinery's catwalks' top: a storey over their floors, a shade under the Tower Deck's.
const CATWALKS: f32 = 2.0 * STOREY - 0.25;

crate::zones! {
    /// The Refinery's start: the gate, the booth and the weighbridge island, out of doors, with Quick Revive and the first Wall Weapons.
    GATEHOUSE: ZoneDef::new("Gatehouse", 0.0, (-20.0, 20.0, LOW, UPPER, 0.0, 20.0)),
    /// The Refinery's two parked tankers and a 1.2 m loading platform, out of doors, with the Dock Line's Blaze.
    TANKER_DOCK: ZoneDef::new("Tanker Dock", 0.0, (-60.0, -20.0, LOW, UPPER, 0.0, 20.0)),
    /// The Refinery's fitting shed, with Speed Cola.
    FITTING_SHOP: ZoneDef::new("Fitting Shop", 0.0, (20.0, 60.0, LOW, UPPER, 0.0, 20.0)),
    /// The Refinery's two tanks, 12 m across and 10 m tall, out of doors, with the Box at the start.
    TANK_FARM: ZoneDef::new("Tank Farm", 0.0, (-60.0, -20.0, LOW, UPPER, 20.0, 60.0)).notched(&TANK_FARM_NOTCHES),
    /// The Refinery's pipe rack road: two lanes either side of the channel under the Rack Walk, out of doors.
    RACK_ROAD: ZoneDef::new("Rack Road", 0.0, (-20.0, 20.0, LOW, UPPER, 20.0, 60.0)).notched(&RACK_ROAD_NOTCHES),
    /// The Refinery's compressor house, indoors.
    COMPRESSOR_HOUSE: ZoneDef::new("Compressor House", 0.0, (20.0, 60.0, LOW, UPPER, 20.0, 60.0)),
    /// The Refinery's flare stack and knockout drum, out of doors.
    FLARE_YARD: ZoneDef::new("Flare Yard", 0.0, (-60.0, -20.0, LOW, UPPER, 60.0, 90.0)).notched(&FLARE_YARD_NOTCHES),
    /// The Refinery's cracking column and fired heater, out of doors.
    COLUMN_YARD: ZoneDef::new("Column Yard", 0.0, (-20.0, 20.0, LOW, UPPER, 60.0, 90.0)).notched(&COLUMN_YARD_NOTCHES),
    /// The Refinery's fenced transformer pen under the Control House's stilts, out of doors, with Double Tap.
    SUBSTATION: ZoneDef::new("Substation", 0.0, (20.0, 60.0, LOW, UPPER, 60.0, 90.0)).notched(&SUBSTATION_NOTCHES),
    /// The catwalk along the top of the pipe rack, with Juggernog at its south end.
    RACK_WALK: ZoneDef::new("Rack Walk", STOREY, (-4.0, 4.0, UPPER, CATWALKS, 20.0, 64.0)),
    /// The catwalks over the Tank Farm: the Girder Ring round Tank A and the North Gantry.
    TANK_WALK: ZoneDef::new("Tank Walk", STOREY, (-58.0, -4.0, UPPER, CATWALKS, 30.0, 64.0)).notched(&TANK_WALK_NOTCHES),
    /// The catwalk over the Rack Road and the Compressor House's roof to the Control House.
    PIPE_BRIDGE: ZoneDef::new("Pipe Bridge", STOREY, (4.0, 36.0, UPPER, CATWALKS, 52.0, 62.0)),
    /// The Refinery's control house on stilts, indoors, with the Power Switch.
    CONTROL_HOUSE: ZoneDef::new("Control House", STOREY, (24.0, 56.0, UPPER, CATWALKS, 62.0, 86.0)),
    /// The catwalk ring round the cracking column.
    COLUMN_PLATFORM: ZoneDef::new("Column Platform", STOREY, (-12.0, 12.0, UPPER, CATWALKS, 64.0, 88.0)),
    /// The deck at the top of the column's stair, with Pack-a-Punch.
    TOWER_DECK: ZoneDef::new("Tower Deck", 2.0 * STOREY, (-8.0, 8.0, CATWALKS, 3.0 * STOREY, 68.0, 84.0)),
}

/// The Refinery's six stair bays, as rectangles (x, z): each climbs from a Door at its foot to a catwalk (S1 to S5) or to the Tower Deck (S6).
pub const REFINERY_S1: (Vec2, Vec2) = (Vec2::new(-8.0, 32.0), Vec2::new(-4.0, 44.0));
pub const REFINERY_S2: (Vec2, Vec2) = (Vec2::new(-50.0, 22.0), Vec2::new(-46.0, 30.0));
pub const REFINERY_S3: (Vec2, Vec2) = (Vec2::new(-58.0, 54.0), Vec2::new(-54.0, 64.0));
pub const REFINERY_S4: (Vec2, Vec2) = (Vec2::new(56.0, 66.0), Vec2::new(60.0, 76.0));
pub const REFINERY_S5: (Vec2, Vec2) = (Vec2::new(-16.0, 68.0), Vec2::new(-12.0, 78.0));
pub const REFINERY_S6: (Vec2, Vec2) = (Vec2::new(12.0, 70.0), Vec2::new(16.0, 82.0));

const TANK_FARM_NOTCHES: [(Vec2, Vec2); 2] = [REFINERY_S2, REFINERY_S3];
const FLARE_YARD_NOTCHES: [(Vec2, Vec2); 1] = [REFINERY_S3];
const RACK_ROAD_NOTCHES: [(Vec2, Vec2); 1] = [REFINERY_S1];
const COLUMN_YARD_NOTCHES: [(Vec2, Vec2); 2] = [REFINERY_S5, REFINERY_S6];
const SUBSTATION_NOTCHES: [(Vec2, Vec2); 1] = [REFINERY_S4];
/// The Tank Walk's box is the bounding box of the Girder Ring, the North Gantry and S3's landing: these are the three gaps in it (east of the
/// Ring, north of the Gantry, and S3's flight).
const TANK_WALK_NOTCHES: [(Vec2, Vec2); 3] = [
    (Vec2::new(-38.0, 30.0), Vec2::new(-4.0, 50.0)),
    (Vec2::new(-54.0, 54.0), Vec2::new(-4.0, 64.0)),
    (Vec2::new(-58.0, 56.0), Vec2::new(-54.0, 64.0)),
];

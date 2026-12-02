//! The Greybox's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;
const TOP: f32 = 8.0;

crate::zones! {
    START_ROOM: ZoneDef::new("Start Room", 0.0, (-14.0, 14.0, LOW, UPPER, 14.0, 26.0)),
    WEST_HALL: ZoneDef::new("West Hall", 0.0, (-26.0, -14.0, LOW, TOP, -14.0, 26.0)),
    BALCONY: ZoneDef::new("Balcony", STOREY, (-14.0, -10.0, UPPER, TOP, -14.0, 10.0)),
    EAST_HALL: ZoneDef::new("East Hall", 0.0, (14.0, 26.0, LOW, UPPER, -14.0, 26.0)),
    DINING_ROOM: ZoneDef::new("Dining Room", 0.0, (-26.0, 0.0, LOW, UPPER, -26.0, -14.0)),
    POWER_ROOM: ZoneDef::new("Power Room", 0.0, (0.0, 26.0, LOW, UPPER, -26.0, -14.0)),
    YARD: ZoneDef::new("Yard", 0.0, (-14.0, 14.0, LOW, UPPER, -14.0, 14.0)),
    /// The corridor south from the Dining Room to the Workshop.
    PASSAGE: ZoneDef::new("Passage", 0.0, (-13.5, -10.5, LOW, UPPER, -38.0, -26.0)),
    WORKSHOP: ZoneDef::new("Workshop", 0.0, (-34.0, -4.0, LOW, UPPER, -50.0, -38.0)),
    /// Between the Workshop and the Generator Room, at the middle of the south wing.
    STOREROOM: ZoneDef::new("Storeroom", 0.0, (-4.0, 4.0, LOW, UPPER, -50.0, -38.0)),
    GENERATOR_ROOM: ZoneDef::new("Generator Room", 0.0, (4.0, 34.0, LOW, UPPER, -50.0, -38.0)),
    /// The corridor south from the Power Room to the Generator Room.
    TUNNEL: ZoneDef::new("Tunnel", 0.0, (12.5, 15.5, LOW, UPPER, -38.0, -26.0)),
}

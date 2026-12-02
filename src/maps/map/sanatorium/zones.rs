//! The Sanatorium's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;
const TOP: f32 = 8.0;
/// The Sanatorium's Sun Roof reaches well above its parapets.
const ROOF: f32 = 2.0 * STOREY + 1.0;

crate::zones! {
    /// The Sanatorium's start: the two-storey hall behind its front doors, with Quick Revive.
    ENTRANCE_HALL: ZoneDef::new("Entrance Hall", 0.0, (-10.0, 10.0, LOW, TOP, 0.0, 14.0)),
    /// The drive and lawns in front of the Sanatorium, round the Founder's plinth, over the hill falling away into fog.
    FORECOURT: ZoneDef::new("Forecourt", 0.0, (-50.0, 50.0, LOW, TOP, -30.0, 0.0)),
    /// The long corridor west of the Entrance Hall, along the front of the Sanatorium's west half.
    WEST_CORRIDOR: ZoneDef::new("West Corridor", 0.0, (-50.0, -10.0, LOW, UPPER, 8.0, 14.0)),
    /// The long corridor east of the Entrance Hall, the West Corridor's mirror.
    EAST_CORRIDOR: ZoneDef::new("East Corridor", 0.0, (10.0, 50.0, LOW, UPPER, 8.0, 14.0)),
    /// The garden court between the corridors and the Refectory, round its bandstand.
    GARDEN_COURT: ZoneDef::new("Garden Court", 0.0, (-26.0, 26.0, LOW, TOP, 14.0, 42.0)),
    /// The dining hall at the north of the garden court, under the first floor.
    REFECTORY: ZoneDef::new("Refectory", 0.0, (-26.0, 26.0, LOW, UPPER, 42.0, 56.0)),
    /// The tall boiler house at the west end of the Sanatorium, with the Power Switch.
    BOILER_HOUSE: ZoneDef::new("Boiler House", 0.0, (-72.0, -50.0, LOW, TOP, -14.0, 14.0)),
    /// The mortuary at the east end of the Sanatorium.
    MORTUARY: ZoneDef::new("Mortuary", 0.0, (50.0, 72.0, LOW, UPPER, -14.0, 14.0)),
    /// The West Wing's long ward off the West Corridor, under the Sun Roof.
    LONG_WARD: ZoneDef::new("Long Ward", 0.0, (-50.0, -29.0, LOW, UPPER, 14.0, 42.0)),
    /// The West Wing's day room, off the Refectory and the Long Ward.
    DAY_ROOM: ZoneDef::new("Day Room", 0.0, (-50.0, -26.0, LOW, UPPER, 42.0, 56.0)),
    /// The East Wing's bath hall off the East Corridor, with Double Tap.
    BATH_HALL: ZoneDef::new("Bath Hall", 0.0, (26.0, 50.0, LOW, UPPER, 14.0, 42.0)),
    /// The East Wing's treatment room, off the Refectory and the Bath Hall.
    TREATMENT_ROOM: ZoneDef::new("Treatment Room", 0.0, (26.0, 50.0, LOW, UPPER, 42.0, 56.0)),
    /// The first-floor landing at the head of the Main Stair, over the Refectory.
    UPPER_LANDING: ZoneDef::new("Upper Landing", STOREY, (-10.0, 10.0, UPPER, TOP, 42.0, 64.0)).unsunk(),
    /// The first-floor operating theatre, with Pack-a-Punch.
    OPERATING_THEATRE: ZoneDef::new("Operating Theatre", STOREY, (10.0, 34.0, UPPER, TOP, 42.0, 56.0)),
    /// The flat roof of the Long Ward, out of doors, up the Fire Escape from the garden court.
    SUN_ROOF: ZoneDef::new("Sun Roof", STOREY, (-50.0, -26.0, UPPER, ROOF, 14.0, 42.0)).unsunk(),
    /// The Isolation Wing's ward, west of the Upper Landing.
    ISOLATION_WARD: ZoneDef::new("Isolation Ward", STOREY, (-26.0, -10.0, UPPER, TOP, 42.0, 56.0)),
    /// The Isolation Wing's children's ward, off the Sun Roof and the Isolation Ward.
    CHILDRENS_WARD: ZoneDef::new("Children's Ward", STOREY, (-50.0, -26.0, UPPER, TOP, 42.0, 56.0)),
}

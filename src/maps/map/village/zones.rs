//! The Village's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;

crate::zones! {
    /// The Village's start: the inn in the middle of the village, between the Market and the
    /// Back Lane.
    INN: ZoneDef::new("Inn", 0.0, (-8.0, 8.0, LOW, UPPER, 6.0, 22.0)),
    /// The open market place in the middle of the High Street, round its market cross.
    MARKET: ZoneDef::new("Market", 0.0, (-24.0, 24.0, LOW, UPPER, -22.0, 6.0)),
    /// The lane behind the Inn, gated off from the lanes either side until the Power comes on.
    BACK_LANE: ZoneDef::new("Back Lane", 0.0, (-24.0, 24.0, LOW, UPPER, 22.0, 30.0)),
    /// The bakery, between the Market and the Back Lane.
    BAKERY: ZoneDef::new("Bakery", 0.0, (-24.0, -8.0, LOW, UPPER, 6.0, 22.0)),
    /// The High Street west of the Market, out to the Mill.
    WEST_END: ZoneDef::new("West End", 0.0, (-72.0, -24.0, LOW, UPPER, -6.0, 6.0)),
    /// The High Street east of the Market, out to the Church.
    EAST_END: ZoneDef::new("East End", 0.0, (24.0, 72.0, LOW, UPPER, -6.0, 6.0)),
    /// The smithy, between the West End and Mill Lane.
    SMITHY: ZoneDef::new("Smithy", 0.0, (-40.0, -24.0, LOW, UPPER, 6.0, 22.0)),
    /// The watermill at the west end, with the Power Switch.
    MILL: ZoneDef::new("Mill", 0.0, (-72.0, -52.0, LOW, UPPER, 6.0, 22.0)),
    /// The schoolhouse, between the East End and Church Lane.
    SCHOOLHOUSE: ZoneDef::new("Schoolhouse", 0.0, (24.0, 40.0, LOW, UPPER, 6.0, 22.0)),
    /// The church at the east end, with Pack-a-Punch on its chancel.
    CHURCH: ZoneDef::new("Church", 0.0, (52.0, 72.0, LOW, UPPER, 6.0, 22.0)),
    /// The lane behind the west end of the village, out to the Orchard.
    MILL_LANE: ZoneDef::new("Mill Lane", 0.0, (-72.0, -24.0, LOW, UPPER, 22.0, 30.0)),
    /// The lane behind the east end of the village, out to the Graveyard.
    CHURCH_LANE: ZoneDef::new("Church Lane", 0.0, (24.0, 72.0, LOW, UPPER, 22.0, 30.0)),
    /// The orchard off Mill Lane.
    ORCHARD: ZoneDef::new("Orchard", 0.0, (-72.0, -40.0, LOW, UPPER, 30.0, 54.0)),
    /// The churchyard off Church Lane, round the mausoleum.
    GRAVEYARD: ZoneDef::new("Graveyard", 0.0, (40.0, 72.0, LOW, UPPER, 30.0, 54.0)),
}

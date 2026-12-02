//! The Quarry's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;
const TOP: f32 = 8.0;

crate::zones! {
    /// The Quarry's start: a brick pump house at the foot of the pit.
    PUMP_HOUSE: ZoneDef::new("Pump House", 0.0, (-8.0, 8.0, LOW, UPPER, -30.0, -20.0)),
    /// The open pit floor, with the sump pond and the Risers.
    QUARRY_FLOOR: ZoneDef::new("Quarry Floor", 0.0, (-20.0, 20.0, LOW, TOP - 0.25, -20.0, 2.0)),
    /// The first terrace's open sidings, up the ramp from the pit floor.
    RAIL_YARD: ZoneDef::new("Rail Yard", STOREY, (0.0, 20.0, UPPER, 3.0 * STOREY - 0.25, 2.0, 16.0)),
    /// The shed on the first terrace, round the stone crusher.
    CRUSHER_SHED: ZoneDef::new("Crusher Shed", STOREY, (-20.0, 0.0, UPPER, TOP - 0.25, 2.0, 16.0)),
    /// The engine house on the second terrace, round its winding drum.
    WINDING_HOUSE: ZoneDef::new("Winding House", 2.0 * STOREY, (0.0, 20.0, TOP - 0.25, 3.0 * STOREY - 0.25, 16.0, 28.0)),
    /// The mine offices on the second terrace.
    OFFICES: ZoneDef::new("Offices", 2.0 * STOREY, (-20.0, 0.0, TOP - 0.25, 3.0 * STOREY - 0.25, 16.0, 28.0)),
    /// The pithead tower: a yard at the second terrace's level and the deck above it.
    HEADFRAME: ZoneDef::new("Headframe", 2.0 * STOREY, (-6.0, 6.0, TOP - 0.25, 4.0 * STOREY, 28.0, 40.0)),
    /// The rock cutting up the pit's west side, climbing a landing at each terrace.
    INCLINE: ZoneDef::new("Incline", 0.0, (-30.0, -20.0, LOW, 3.0 * STOREY - 0.25, -12.0, 30.0)),
    /// The goods shed off the pit's east side, with its loading platform.
    LOADING_DOCK: ZoneDef::new("Loading Dock", 0.0, (20.0, 34.0, LOW, UPPER, -20.0, -2.0)),
}

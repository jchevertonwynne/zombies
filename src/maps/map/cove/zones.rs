//! The Cove's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;

crate::zones! {
    /// The Cove's start: the sand along the foot of the town, with Quick Revive in its sea wall.
    STRAND: ZoneDef::new("Strand", 0.0, (-22.0, 20.0, LOW, UPPER, -14.0, 6.0)),
    /// The Cove's Pack-a-Punch: a rock cave at the west end of the shore, behind the Power Door.
    SEA_CAVE: ZoneDef::new("Sea Cave", 0.0, (-56.0, -44.0, LOW, UPPER, -14.0, 6.0)),
    /// The pebble beach west of the Strand, under the Fishermen's Steps.
    SHINGLE: ZoneDef::new("Shingle", 0.0, (-44.0, -22.0, LOW, UPPER, -14.0, 6.0)),
    /// The roofed boathouse at the east end of the shore.
    BOATHOUSE: ZoneDef::new("Boathouse", 0.0, (20.0, 34.0, LOW, UPPER, -14.0, 6.0)),
    /// The roofed washhouse at the west end of the Lower Town, under the Chapel Stair.
    WASHHOUSE: ZoneDef::new("Washhouse", STOREY, (-56.0, -44.0, STOREY - 0.25, 2.0 * STOREY - 0.25, 6.0, 24.0)),
    /// The lane along the Lower Town's contour, up the Fishermen's Steps from the Shingle.
    LOWER_LANE: ZoneDef::new("Lower Lane", STOREY, (-44.0, -20.0, STOREY - 0.25, 2.0 * STOREY - 0.25, 6.0, 20.0)),
    /// The open-sided loggia of the Lower Town, up the Sea Wall Steps from the Strand.
    FISH_MARKET: ZoneDef::new("Fish Market", STOREY, (-20.0, 6.0, STOREY - 0.25, 2.0 * STOREY - 0.25, 6.0, 24.0)),
    /// The roofed taverna with its pergola deck, up the Boathouse Stair.
    TAVERNA: ZoneDef::new("Taverna", STOREY, (6.0, 34.0, STOREY - 0.25, 2.0 * STOREY - 0.25, 6.0, 20.0)),
    /// The chapel of the Upper Town, up the Chapel Stair, with its bell tower.
    CHAPEL: ZoneDef::new("Chapel", 2.0 * STOREY, (-56.0, -30.0, 2.0 * STOREY - 0.25, 5.0 * STOREY - 0.25, 24.0, 44.0)),
    /// The square of the Upper Town round its fountain, up the Long Stair.
    PIAZZA: ZoneDef::new("Piazza", 2.0 * STOREY, (-30.0, -4.0, 2.0 * STOREY - 0.25, 3.0 * STOREY - 0.25, 24.0, 40.0)),
    /// The lane along the Upper Town's contour.
    UPPER_LANE: ZoneDef::new("Upper Lane", 2.0 * STOREY, (-4.0, 18.0, 2.0 * STOREY - 0.25, 3.0 * STOREY - 0.25, 24.0, 44.0)),
    /// The guesthouse at the east end of the Upper Town, with a roof garden.
    PENSIONE: ZoneDef::new("Pensione", 2.0 * STOREY, (18.0, 34.0, 2.0 * STOREY - 0.25, 4.0 * STOREY - 0.25, 24.0, 40.0)),
    /// The lighthouse on the Headland, with the Power Switch at its foot and its lantern gallery above.
    LIGHTHOUSE: ZoneDef::new("Lighthouse", 3.0 * STOREY, (-56.0, -40.0, 3.0 * STOREY - 0.25, 6.0 * STOREY - 0.25, 44.0, 64.0)),
    /// The yard at the foot of the lighthouse, up the Pilgrims' Stair.
    LIGHTHOUSE_YARD: ZoneDef::new("Lighthouse Yard", 3.0 * STOREY, (-40.0, -12.0, 3.0 * STOREY - 0.25, 4.0 * STOREY - 0.25, 44.0, 64.0)),
    /// The lighthouse keeper's cottage.
    KEEPERS_COTTAGE: ZoneDef::new("Keeper's Cottage", 3.0 * STOREY, (-12.0, 6.0, 3.0 * STOREY - 0.25, 4.0 * STOREY - 0.25, 44.0, 64.0)),
    /// The old gun battery at the east end of the Headland, up the Cliff Stair.
    BATTERY: ZoneDef::new("Battery", 3.0 * STOREY, (6.0, 34.0, 3.0 * STOREY - 0.25, 4.0 * STOREY - 0.25, 44.0, 64.0)),
}

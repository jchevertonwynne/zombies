//! The Dam's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;
const GALLERY: f32 = STOREY - 0.25;
const CREST: f32 = 2.0 * STOREY - 0.25;

crate::zones! {
    /// The Dam's start: the road along its crest, the only Zone out of doors.
    CREST_ROAD: ZoneDef::new("Crest Road", 2.0 * STOREY, (-30.0, 30.0, CREST, CREST + STOREY, 22.0, 30.0)),
    /// The top of the intake tower, at the west end of the crest.
    TOWER_HEAD: ZoneDef::new("Tower Head", 2.0 * STOREY, (-46.0, -30.0, CREST, CREST + STOREY, 18.0, 32.0)),
    /// The gatehouse over the spillway, at the east end of the crest.
    SPILLWAY_GATEHOUSE: ZoneDef::new("Spillway Gatehouse", 2.0 * STOREY, (30.0, 46.0, CREST, CREST + STOREY, 18.0, 32.0)),
    /// The stairwell down the intake tower, from the Tower Head to the Intake Gallery.
    GATE_SHAFT: ZoneDef::new("Gate Shaft", STOREY, (-44.0, -38.0, GALLERY, CREST + STOREY, 2.0, 18.0)),
    /// The gallery inside the dam from the foot of the Gate Shaft, along to the Control Room and
    /// down the dam's west side to the Drainage Gallery.
    INTAKE_GALLERY: ZoneDef::new("Intake Gallery", STOREY, (-44.0, -10.0, GALLERY, CREST, -56.0, 2.0)),
    /// The gallery inside the dam under the Spillway Gatehouse, along to the Control Room and down
    /// the dam's east side to the Spillway Stair.
    SPILLWAY_GALLERY: ZoneDef::new("Spillway Gallery", STOREY, (10.0, 44.0, GALLERY, CREST + STOREY, -32.0, 18.0)),
    /// The control room in the middle of the dam, with Pack-a-Punch on its dais.
    CONTROL_ROOM: ZoneDef::new("Control Room", STOREY, (-10.0, 10.0, GALLERY, CREST, -6.0, 8.0)),
    /// The tunnel and stairs down beside the penstock, from the Control Room to the Turbine Hall.
    PENSTOCK_TUNNEL: ZoneDef::new("Penstock Tunnel", 0.0, (-3.0, 3.0, LOW, CREST, -28.0, -6.0)),
    /// The powerhouse at the dam's foot, round its turbine deck.
    TURBINE_HALL: ZoneDef::new("Turbine Hall", 0.0, (-10.0, 10.0, LOW, CREST, -56.0, -28.0)),
    /// The room of breaker cabinets off the Turbine Hall.
    SWITCHGEAR_ROOM: ZoneDef::new("Switchgear Room", 0.0, (10.0, 26.0, LOW, UPPER, -52.0, -40.0)),
    /// The stairs down from the Spillway Gallery to the Drainage Gallery.
    SPILLWAY_STAIR: ZoneDef::new("Spillway Stair", 0.0, (38.0, 44.0, LOW, CREST, -56.0, -32.0)),
    /// The gallery along the dam's toe, from under the Intake Gallery to the foot of the Spillway
    /// Stair.
    DRAINAGE_GALLERY: ZoneDef::new("Drainage Gallery", 0.0, (-44.0, 44.0, LOW, CREST, -62.0, -56.0)),
}

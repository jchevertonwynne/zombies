//! The Polder's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;
const TOP: f32 = 8.0;

crate::zones! {
    /// The Polder's start: the square on the south bank of the Town Canal, round its pump.
    TOWN_SQUARE: ZoneDef::new("Town Square", 0.0, (-26.0, 18.0, LOW, UPPER, -40.0, 0.0)),
    /// The roofed weigh house west of the square, with Ford F1 in front of it.
    WEIGH_HOUSE: ZoneDef::new("Weigh House", 0.0, (-56.0, -26.0, LOW, UPPER, -40.0, 0.0)),
    /// The brewhouse and its yard at the west end of the south bank, at the Humpback Bridge.
    BREWERY: ZoneDef::new("Brewery", 0.0, (-80.0, -56.0, LOW, UPPER, -56.0, 0.0)),
    /// The cheese market east of the square, with Ford F2.
    CHEESE_MARKET: ZoneDef::new("Cheese Market", 0.0, (18.0, 54.0, LOW, UPPER, -40.0, 0.0)),
    /// The court of almshouses behind the square.
    ALMSHOUSE_COURT: ZoneDef::new("Almshouse Court", 0.0, (-26.0, 40.0, LOW, UPPER, -56.0, -40.0)),
    /// The mill yard at the west end of the Harbour, with a stage at the dyke's height.
    WINDMILL: ZoneDef::new("Windmill", 0.0, (-80.0, -56.0, LOW, TOP, 0.0, 48.0)),
    /// The roofed warehouse between the two Canals, with a water door onto each.
    WAREHOUSE: ZoneDef::new("Warehouse", 0.0, (-56.0, -34.0, LOW, UPPER, 0.0, 24.0)),
    /// The yard along the lock's west chamber, with the Inland Gate.
    LOCK_YARD: ZoneDef::new("Lock Yard", 0.0, (-34.0, -13.0, LOW, UPPER, 0.0, 24.0)),
    /// The island between the lock chambers, with Pack-a-Punch.
    SLUICE_HOUSE: ZoneDef::new("Sluice House", 0.0, (-13.0, 13.0, LOW, UPPER, 0.0, 24.0)),
    /// The quay along the lock's east chamber, with the Sea Gate.
    TOLL_QUAY: ZoneDef::new("Toll Quay", 0.0, (13.0, 34.0, LOW, UPPER, 0.0, 24.0)),
    /// The shipyard east of the lock, with Ford F4's far bank.
    SHIPYARD: ZoneDef::new("Shipyard", 0.0, (34.0, 58.0, LOW, UPPER, 0.0, 24.0)),
    /// The coal yard at the Harbour's east end, under the Coal Stair.
    COAL_YARD: ZoneDef::new("Coal Yard", 0.0, (58.0, 80.0, LOW, UPPER, 0.0, 48.0)),
    /// The herring quay on the Harbour's north bank, with Ford F3.
    HERRING_QUAY: ZoneDef::new("Herring Quay", 0.0, (-56.0, 14.0, LOW, UPPER, 24.0, 48.0)),
    /// The customs house on the Harbour's north bank, with Ford F4.
    CUSTOMS_HOUSE: ZoneDef::new("Customs House", 0.0, (14.0, 58.0, LOW, UPPER, 24.0, 48.0)),
    /// The road along the sea dyke's crest.
    DYKE_ROAD: ZoneDef::new("Dyke Road", STOREY, (-80.0, 44.0, STOREY - 0.25, 2.0 * STOREY - 0.25, 48.0, 60.0)),
    /// The roofed engine house astride the dyke, with the Power Switch.
    PUMPING_STATION: ZoneDef::new("Pumping Station", STOREY, (44.0, 80.0, STOREY - 0.25, 2.0 * STOREY - 0.25, 48.0, 60.0)),
}

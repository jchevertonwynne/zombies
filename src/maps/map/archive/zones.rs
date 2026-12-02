//! The Archive's Zones, numbered in the order listed: the first is where every Run starts.

use crate::maps::map::STOREY;
use crate::maps::zone::ZoneDef;

const LOW: f32 = -0.25;
const UPPER: f32 = 3.75;
/// The Archive's Reading level, a shade under its floor so a Player standing on it is inside (and the top of the Stacks level).
const READING: f32 = 2.0 * STOREY - 0.25;

crate::zones! {
    /// The Archive's start: the long hall of card-catalogue banks on the Reading level, with Quick Revive, where the Great Range stands in its north wall.
    CATALOGUE_HALL: ZoneDef::new("Catalogue Hall", 2.0 * STOREY, (-20.0, 20.0, READING, 3.0 * STOREY, 0.0, 12.0)),
    /// The six-metre-ceilinged reading room on the Reading level, round its issue desk, with Speed Cola.
    READING_ROOM: ZoneDef::new("Reading Room", 2.0 * STOREY, (-20.0, 20.0, READING, 14.0, 12.0, 36.0)),
    /// The Reading level's plan chests and the Map Stair's corridor, with the Box at the start.
    MAP_ROOM: ZoneDef::new("Map Room", 2.0 * STOREY, (-36.0, -20.0, READING, 3.0 * STOREY, 12.0, 36.0)),
    /// The Reading level's tiered lecture theatre, raking down to its dais, with a top crossover from the Catalogue Hall.
    LECTURE_THEATRE: ZoneDef::new("Lecture Theatre", STOREY, (20.0, 36.0, UPPER, 3.0 * STOREY, 0.0, 24.0)),
    /// The south-west ring hall of the Stacks level, round the book-lift core.
    OLD_STACKS: ZoneDef::new("Old Stacks", STOREY, (-20.0, 0.0, UPPER, READING, 4.0, 20.0)),
    /// The north-west ring hall of the Stacks level.
    FOLIO_STACKS: ZoneDef::new("Folio Stacks", STOREY, (-20.0, 0.0, UPPER, READING, 20.0, 36.0)),
    /// The north-east ring hall of the Stacks level.
    PERIODICAL_STACKS: ZoneDef::new("Periodical Stacks", STOREY, (0.0, 20.0, UPPER, READING, 20.0, 36.0)),
    /// The south-east ring hall of the Stacks level.
    NEW_STACKS: ZoneDef::new("New Stacks", STOREY, (0.0, 20.0, UPPER, READING, 4.0, 20.0)),
    /// The Stacks level's bindery, with its presses and Juggernog, and the Bindery Stair down to the Pump Room.
    BINDERY: ZoneDef::new("Bindery", STOREY, (20.0, 36.0, UPPER, READING, 24.0, 36.0)),
    /// The stone stair from the Old Stacks down to the Flooded Cellar.
    WELL_STAIR: ZoneDef::new("Well Stair", STOREY, (-36.0, -20.0, UPPER, READING, 0.0, 12.0)),
    /// The flooded cellar under the stacks: Shallow Water, a Causeway and a field of brick piers.
    FLOODED_CELLAR: ZoneDef::new("Flooded Cellar", 0.5, (-20.0, 20.0, 0.5 + LOW, UPPER, 0.0, 20.0)),
    /// The rib-vaulted undercroft on its field of columns, with Double Tap.
    UNDERCROFT: ZoneDef::new("Undercroft", 0.0, (-20.0, 0.0, LOW, UPPER, 20.0, 36.0)),
    /// The rare-books vault behind its round door, with Pack-a-Punch.
    STRONG_ROOM: ZoneDef::new("Strong Room", 0.0, (0.0, 20.0, LOW, UPPER, 20.0, 36.0)),
    /// The pump room under the Lecture Theatre, with the Power Switch.
    PUMP_ROOM: ZoneDef::new("Pump Room", 0.0, (20.0, 36.0, LOW, UPPER, 0.0, 24.0)),
}

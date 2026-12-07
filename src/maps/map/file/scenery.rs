//! A Shipped Map's look in code: what it draws that a Map File can't yet say (the Sanatorium's
//! emergency bulkheads, dead lamp, hill and chimney). It is built from the Layout on every machine,
//! so a client sees the same Map. A Map of a Player's own has none.

use uuid::Uuid;

use crate::maps::map::build::Builder;

/// The scenery of the Shipped Map whose id is `map`, if it has any.
pub(super) fn of(map: Uuid) -> fn(&mut Builder) {
    if crate::storage::records::shipped_key("Sanatorium").is_some_and(|key| key.id == map) {
        crate::maps::map::sanatorium::scenery::build
    } else if super::refinery::is(map) {
        super::refinery::BUILD
    } else {
        |_| {}
    }
}

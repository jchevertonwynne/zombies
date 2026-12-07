//! What a Shipped Map's file can't say yet: the dressing, sounds and scenery that are code (ADR
//! 0011 leaves them to a later ticket). They only draw and sound; a Map File's geometry, Zones and
//! machines are all in the file. A Map of a Player's own has none of this.

use crate::maps::map::Layout;
use crate::storage::records::shipped_key;

/// Puts on `layout` the extras of the Shipped Map whose file it came from, if it is one.
pub(super) fn dress(layout: &mut Layout) {
    let Some(file) = layout.file else { return };
    let is = |name| shipped_key(name).is_some_and(|key| key.id == file.map.id);
    if is("Archive") {
        crate::maps::map::archive::dress::dress(layout);
    }
}

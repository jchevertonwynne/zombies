//! The Shipped Maps, as the game loads them: each a `Layout`, found by its `MapId`.

use std::sync::LazyLock;

use super::{Layout, MapId, custom};
use super::file;

/// The Greybox, from `assets/maps/greybox/`.
static GREYBOX: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("greybox"));

/// The Quarry, from `assets/maps/quarry/`.
static QUARRY: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("quarry"));

/// The Cove, from `assets/maps/cove/`.
static COVE: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("cove"));

/// The Village, from `assets/maps/village/`.
static VILLAGE: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("village"));

/// The Dam, from `assets/maps/dam/`.
static DAM: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("dam"));

/// The Sanatorium, from `assets/maps/sanatorium/`.
static SANATORIUM: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("sanatorium"));

/// The Archive, from `assets/maps/archive/`.
static ARCHIVE: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("archive"));

/// The Polder, from `assets/maps/polder/`.
static POLDER: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("polder"));

/// The Refinery, from `assets/maps/refinery/`.
static REFINERY: LazyLock<&'static Layout> = LazyLock::new(|| file::shipped("refinery"));

/// Each Map's `Layout`, from the second on, found when it is asked for.
const LATER: [fn() -> &'static Layout; 8] = [|| *QUARRY, || *VILLAGE, || *DAM, || *COVE, || *POLDER, || *SANATORIUM, || *ARCHIVE, || *REFINERY];

pub(super) const IDS: [MapId; 9] = [MapId::Greybox, MapId::Quarry, MapId::Village, MapId::Dam, MapId::Cove, MapId::Polder, MapId::Sanatorium, MapId::Archive, MapId::Refinery];

/// The Maps' names, in the same order.
pub(super) const NAMES: [&str; 9] = ["Greybox", "Quarry", "Village", "Dam", "Cove", "Polder", "Sanatorium", "Archive", "Refinery"];

/// The number of the first `MapId` of a version of a Map the Map Editor is trying (see
/// `editor::trial`): they count on from here, above any loaded Map.
pub(super) const FIRST_TRIAL: u8 = 128;
/// How many versions the editor can try in one launch.
pub const MOST_TRIALS: usize = 128;

/// The `Layout` of the Map numbered `number`.
pub(super) fn layout(number: u8) -> &'static Layout {
    if let Some(slot) = number.checked_sub(FIRST_TRIAL) {
        return crate::editor::trial::layout(slot);
    }
    if let Some(slot) = number.checked_sub(custom::FIRST_CUSTOM) {
        return custom::layout(slot);
    }
    match usize::from(number).checked_sub(1) {
        None => *GREYBOX,
        Some(later) => LATER[later](),
    }
}

#[allow(non_upper_case_globals)]
impl MapId {
    /// Five rooms ringing the Yard, the Balcony, and the south wing.
    pub const Greybox: MapId = MapId(0);
    /// An open-cast quarry climbed terrace by terrace, from the pit floor to the Headframe.
    pub const Quarry: MapId = MapId(1);
    /// A village strung along its High Street and the lanes behind it, the Power at one end and
    /// Pack-a-Punch at the other.
    pub const Village: MapId = MapId(2);
    /// A dam in the dark: a road along its crest, galleries inside it and a turbine hall at its
    /// foot, Pack-a-Punch in the Control Room in its middle.
    pub const Dam: MapId = MapId(3);
    /// A cliffside town on four levels, climbed by stairs from the beach to a clifftop
    /// lighthouse, the Power at the lighthouse's foot and Pack-a-Punch in a cave on the shore.
    pub const Cove: MapId = MapId(4);
    /// A canal town behind a sea dyke: two Canals crossed by Swing Bridges, a twin lock with
    /// Pack-a-Punch on its island, and the Power in the pumping station on the dyke.
    pub const Polder: MapId = MapId(5);
    /// A hospital on a fogbound hill: wards and corridors ringing a garden court, three Wings off
    /// the ring, the Power in the boiler house and Pack-a-Punch in the operating theatre.
    pub const Sanatorium: MapId = MapId(6);
    /// A flooded library under a university: three levels going down from reading halls through a ring of stack
    /// halls to a flooded cellar, the Power in its pump room and Pack-a-Punch in its strong room.
    pub const Archive: MapId = MapId(7);
    /// An oil refinery at night: a grid of yards and sheds under a web of catwalks, its lanes cut by burning Fuel Lines, the Power in its
    /// control house and Pack-a-Punch on the deck at the top of its column.
    pub const Refinery: MapId = MapId(8);
    #[cfg(test)]
    pub const ALL: [MapId; 9] = IDS;

    /// The `MapId` of the version the Map Editor tried in `slot`, which is under [`MOST_TRIALS`].
    pub fn trial(slot: u8) -> MapId {
        MapId(FIRST_TRIAL + slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_is_saved_by_its_name_and_sent_by_its_number() {
        for (number, map) in MapId::ALL.into_iter().enumerate() {
            assert_eq!(map.name(), NAMES[number]);
            let saved = ron::to_string(&map).unwrap();
            assert_eq!((saved.as_str(), ron::from_str::<MapId>(&saved).unwrap()), (map.name(), map));
            let sent = postcard::to_stdvec(&map).unwrap();
            assert_eq!((sent.as_slice(), postcard::from_bytes::<MapId>(&sent).unwrap()), ([number as u8].as_slice(), map));
        }
        assert!(ron::from_str::<MapId>("Nowhere").is_err());
        assert!(postcard::from_bytes::<MapId>(&[200]).is_err());
    }
}

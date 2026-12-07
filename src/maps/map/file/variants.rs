//! The Prop variants a Map File can name beyond the first few of `NAMED_VARIANTS`: the models and
//! kitbashes the Sanatorium's Zones dress their Props with. A name is the variant's constant in
//! lower case.

use crate::maps::map::{AMBULANCE, BATH_TUB, COT, DAY_BED, DRAWER_CABINET, DRESSING_TROLLEY, GURNEY, LOCKER_BANK, MORTUARY_SLAB, OLD_BED, PropVariant, ROCKING_HORSE, STEEL_SHELVES, TOOL_CART, WET_FLOOR_SIGN, WHEELCHAIR};

pub(crate) const VARIANTS: [(&str, PropVariant); 15] = [
    ("ambulance", AMBULANCE),
    ("bath_tub", BATH_TUB),
    ("cot", COT),
    ("day_bed", DAY_BED),
    ("drawer_cabinet", DRAWER_CABINET),
    ("dressing_trolley", DRESSING_TROLLEY),
    ("gurney", GURNEY),
    ("locker_bank", LOCKER_BANK),
    ("mortuary_slab", MORTUARY_SLAB),
    ("old_bed", OLD_BED),
    ("rocking_horse", ROCKING_HORSE),
    ("steel_shelves", STEEL_SHELVES),
    ("tool_cart", TOOL_CART),
    ("wet_floor_sign", WET_FLOOR_SIGN),
    ("wheelchair", WHEELCHAIR),
];

/// The variant called `name`, if it is one of these.
pub(super) fn named(name: &str) -> Option<PropVariant> {
    VARIANTS.iter().find(|(known, _)| *known == name).map(|&(_, variant)| variant)
}

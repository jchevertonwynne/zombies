//! The Prop variants the Refinery's Zones dress their Props with, beyond the shared ones.

use crate::maps::map::{CAGE_LADDER, COMPRESSOR, JERRYCAN, JERSEY_BARRIER, LOADING_ARM, PIPE_MANIFOLD, PIPE_RUN, PUMP_SET, PropVariant, TANKER, TRANSFORMER, UTILITY_BOX, WELDING_CART};

/// The Prop variants the Refinery's Zones dress their Props with, beyond `NAMED_VARIANTS`: a name is
/// the variant's constant in lower case.
pub(crate) const VARIANTS: [(&str, PropVariant); 12] = [
    ("cage_ladder", CAGE_LADDER),
    ("compressor", COMPRESSOR),
    ("jerrycan", JERRYCAN),
    ("jersey_barrier", JERSEY_BARRIER),
    ("loading_arm", LOADING_ARM),
    ("pipe_manifold", PIPE_MANIFOLD),
    ("pipe_run", PIPE_RUN),
    ("pump_set", PUMP_SET),
    ("tanker", TANKER),
    ("transformer", TRANSFORMER),
    ("utility_box", UTILITY_BOX),
    ("welding_cart", WELDING_CART),
];

/// The variant called `name`, if it is one of these.
pub(super) fn named(name: &str) -> Option<PropVariant> {
    VARIANTS.iter().find(|(known, _)| *known == name).map(|&(_, variant)| variant)
}

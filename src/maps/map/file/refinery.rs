//! The Refinery's look in code: what it draws that a Map File can't yet say (the sky, the plant
//! structures, the soot round its fires, its sheds' lower roofs). It is built from the Layout on
//! every machine, so a client sees the same Refinery. A Map of a Player's own has none.

use bevy::prelude::*;
use uuid::Uuid;

use crate::maps::map::refinery::{plant, sky, zones};
use crate::maps::map::{Dressing, Layout};

/// Whether `map` is the Shipped Refinery's id.
pub(super) fn is(map: Uuid) -> bool {
    crate::storage::records::shipped_key("Refinery").is_some_and(|key| key.id == map)
}

/// The Flare Line's and the Furnace Line's Blazes and the heater's body (x 8..16, z 70..82).
const SOOT: &[(Vec2, Vec2)] = &[(Vec2::new(-34.0, 85.0), Vec2::new(-30.0, 90.0)), (Vec2::new(3.0, 74.0), Vec2::new(8.0, 78.0)), (Vec2::new(8.0, 70.0), Vec2::new(16.0, 82.0))];

/// The sky: the flare stack, its flame and plume, and the plant past the wall.
fn scenery(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, _: &'static Layout, assets: Option<&AssetServer>) {
    let sprites = sky::load_sprites(assets);
    sky::spawn(commands, meshes, materials, sprites);
}

/// `base` with the Refinery's touches.
pub(super) fn dressing(base: Dressing) -> Dressing {
    Dressing {
        // The plant is dressed by hand (`plant`).
        hand_dressed: plant::dressed,
        soot: SOOT,
        // The Furnace burns under the Column Platform's grating.
        grated_fires: &[zones::COLUMN_YARD],
        scenery: Some(scenery),
        ..base
    }
}

/// What the Refinery's own `build` lays besides its Walls: the plant structures' dressing.
pub(super) const BUILD: fn(&mut crate::maps::map::build::Builder) = plant::dress;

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

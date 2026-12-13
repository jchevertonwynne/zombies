//! A Shipped Map's look in code: what it draws that a Map File can't yet say (the Sanatorium's
//! emergency bulkheads, dead lamp, hill and chimney). It is built from the Layout on every machine,
//! so a client sees the same Map. A Map of a Player's own has none.

use bevy::prelude::*;
use uuid::Uuid;

use crate::maps::map::Layout;
use crate::maps::map::refinery::sky;

use crate::maps::map::build::Builder;

/// The scenery of the Shipped Map whose id is `map`, if it has any.
pub(super) fn of(map: Uuid) -> fn(&mut Builder) {
    if crate::storage::records::shipped_key("Sanatorium").is_some_and(|key| key.id == map) {
        crate::maps::map::sanatorium::scenery::build
    } else {
        |_| {}
    }
}

/// The skyline called `name` in a Map File: what it draws past the walls, built on every machine.
pub(super) fn skyline(name: &str) -> Option<crate::maps::map::Scenery> {
    match name {
        "flare_stack" => Some(flare_stack),
        _ => None,
    }
}

/// The flare stack, its flame and plume, and the plant past the wall.
fn flare_stack(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, _: &'static Layout, assets: Option<&AssetServer>) {
    let sprites = sky::load_sprites(assets);
    sky::spawn(commands, meshes, materials, sprites);
}

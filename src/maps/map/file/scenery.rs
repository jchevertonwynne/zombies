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

/// Draws what a Map File's `look` asks to have built round it: its skyline, its daylight and its flood's pages and ripples. Every
/// machine builds it from the same file, so no one sees something another can't.
pub(super) fn draw(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, layout: &'static Layout, assets: Option<&AssetServer>) {
    let look = &layout.file.map.look;
    if let Some(skyline) = look.skyline.as_deref().and_then(skyline) {
        skyline(commands, meshes, materials, layout, assets);
    }
    if let Some(daylight) = &look.daylight {
        crate::maps::map::archive::daylight::spawn(commands, meshes, materials, daylight);
    }
    if look.floating_pages > 0 || !layout.sound.drips.is_empty() {
        crate::maps::map::archive::flood::spawn(commands, meshes, materials, layout);
    }
}

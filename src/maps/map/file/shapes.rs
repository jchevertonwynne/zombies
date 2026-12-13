//! What a Map File says of the boxes and drums it has drawn (`look.shapes`) and its emergency
//! bulkheads (`look.bulkheads`). All of it is drawn only, never solid; every machine builds it from
//! the same file, so a Co-op client sees what the Host does.

use bevy::prelude::*;

use crate::maps::map::build::Builder;
use crate::maps::map::palette;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{Look, ShapeKind, ShapePaint};

use super::Resolve;

/// An emergency bulkhead: a small box with a white-green glow and no light source. A Wing's turn
/// red while it is Sealed (`quarantine_look`).
#[derive(Component, Debug, Clone, Copy)]
pub struct Bulkhead(pub ZoneId);

/// A bulkhead's colour and glow strength: white-green normally, red while its Wing is Sealed.
pub fn bulkhead_glow(sealed: bool) -> (Color, f32) {
    (if sealed { Color::srgb(1.0, 0.08, 0.05) } else { Color::srgb(0.7, 1.0, 0.8) }, 4.0)
}

fn finite(numbers: &[f32]) -> bool {
    numbers.iter().all(|number| number.is_finite() && number.abs() <= crate::tuning::MAP_BOUND)
}

impl Resolve<'_> {
    /// Checks the shapes and bulkheads of the Map's `look`.
    pub(super) fn check_shapes(&mut self) {
        let zones = self.map.zones.len();
        let look = &self.map.look;
        let mut wrong = Vec::new();
        for shape in &look.shapes {
            let paint_zone = match shape.paint {
                ShapePaint::Rgb(rgb) => {
                    if !finite(&rgb) {
                        wrong.push("a drawn shape's colour isn't sensible".to_string());
                    }
                    None
                }
                ShapePaint::Floor(zone) | ShapePaint::Wall(zone) | ShapePaint::Trim(zone) => Some(zone),
            };
            if paint_zone.is_some_and(|zone| usize::from(zone) >= zones) {
                wrong.push("a drawn shape takes its paint from a Zone the file doesn't have".to_string());
            }
            if !finite(&shape.size) || !finite(&shape.at) || !finite(&shape.turn) || shape.size.iter().any(|size| *size <= 0.0) {
                wrong.push(format!("the drawn shape at {:?} isn't a sensible size and place", shape.at));
            }
            if shape.kind == ShapeKind::Drum && shape.material.is_some() {
                wrong.push("a drum can't wear a material".to_string());
            }
        }
        for bulkhead in &look.bulkheads {
            if usize::from(bulkhead.zone) >= zones {
                wrong.push(format!("a bulkhead is in Zone {}, which the file doesn't have", bulkhead.zone));
            }
            if !finite(&bulkhead.at) {
                wrong.push("a bulkhead isn't at a sensible place".to_string());
            }
        }
        let materials: Vec<Option<&String>> = look.shapes.iter().map(|shape| shape.material.as_ref()).collect();
        for name in materials.into_iter().flatten() {
            self.material(name);
        }
        for why in wrong {
            self.refuse(why);
        }
    }
}

/// Draws the Map's shapes and bulkheads.
pub(in crate::maps::map) fn draw(b: &mut Builder, look: &Look) {
    for bulkhead in &look.bulkheads {
        let size = if bulkhead.along_z { Vec3::new(0.08, 0.15, 0.4) } else { Vec3::new(0.4, 0.15, 0.08) };
        let (colour, strength) = bulkhead_glow(false);
        let entity = b.glow_box(size, Vec3::from(bulkhead.at), colour, strength);
        b.tag(entity, Bulkhead(ZoneId(bulkhead.zone)));
    }
    for shape in &look.shapes {
        let colour = match shape.paint {
            ShapePaint::Rgb(rgb) => Color::srgb(rgb[0], rgb[1], rgb[2]),
            ShapePaint::Floor(zone) => palette(b.map(), Some(ZoneId(zone))).floor,
            ShapePaint::Wall(zone) => palette(b.map(), Some(ZoneId(zone))).wall,
            ShapePaint::Trim(zone) => palette(b.map(), Some(ZoneId(zone))).trim,
        };
        let size = Vec3::from(shape.size);
        let at = Vec3::from(shape.at);
        let rotation = Quat::from_euler(EulerRot::YXZ, shape.turn[1], shape.turn[0], shape.turn[2]);
        match shape.kind {
            ShapeKind::Cuboid => {
                let material = shape.material.as_deref().and_then(crate::maps::map::textures::Material::named);
                b.shape_in(size, at, rotation, colour, material);
            }
            ShapeKind::Drum => {
                b.drum(size, at, colour);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::map::MapId;
    use crate::maps::map::sanatorium::zones;

    #[test]
    fn there_are_twelve_bulkheads_two_to_a_corridor_one_to_a_wing_zone() {
        let layout = MapId::Sanatorium.layout();
        let bulkheads = &layout.file.map.look.bulkheads;
        assert_eq!(bulkheads.len(), 12);
        let in_zone = |zone: ZoneId| bulkheads.iter().filter(|bulkhead| bulkhead.zone == zone.0).count();
        assert_eq!((in_zone(zones::WEST_CORRIDOR), in_zone(zones::EAST_CORRIDOR)), (2, 2));
        for zone in layout.wings().iter().flat_map(|wing| wing.zones) {
            assert_eq!(in_zone(*zone), 1, "{zone:?}");
        }
    }

    #[test]
    fn the_apron_falls_one_in_four_to_z_minus_70() {
        let look = &MapId::Sanatorium.layout().file.map.look;
        let apron = look.shapes.iter().find(|shape| shape.size[0] == 180.0).expect("the apron");
        assert!((apron.turn[0] + 0.25_f32.atan()).abs() < 1e-5);
    }

    #[test]
    fn shapes_that_cant_be_drawn_are_refused() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/sanatorium");
        let loaded = crate::storage::map_file::load::load_dir(&dir, crate::storage::map_file::load::MapSource::Shipped).unwrap().map;
        let refused = |change: fn(&mut crate::storage::map_file::model::MapFile)| {
            let mut map = loaded.clone();
            change(&mut map);
            let mut resolve = Resolve { map: &map, wrong: Vec::new() };
            resolve.check_shapes();
            resolve.wrong
        };
        assert_eq!(refused(|_| {}), Vec::<String>::new());
        assert!(refused(|map| map.look.shapes[0].paint = ShapePaint::Trim(99))[0].contains("Zone the file doesn't have"));
        assert!(refused(|map| map.look.bulkheads[0].zone = 99)[0].contains("Zone 99"));
        assert!(refused(|map| map.look.shapes[0].size = [f32::NAN, 1.0, 1.0])[0].contains("sensible"));
        assert!(refused(|map| map.look.shapes[0].material = Some("rusty_metal_02".into()))[0].contains("drum"));
    }
}

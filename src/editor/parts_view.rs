//! The placed parts of the Map's mechanics, drawn over the Map as lines: the Tide's Canals at their
//! three levels, the Quarantine's doorways with the way each looks out, and the Shifting Pieces'
//! Leaves with a mark at each Lever.

use bevy::prelude::*;

use crate::storage::map_file::model::MapFile;

use super::mechanics;
use super::tools::Handles;
use super::Editor;

/// The colours of the Wings, in turn.
const WINGS: [Color; 4] = [Color::srgb(0.9, 0.4, 0.9), Color::srgb(0.4, 0.9, 0.6), Color::srgb(0.95, 0.6, 0.3), Color::srgb(0.5, 0.7, 1.0)];
const LOW: Color = Color::srgb(0.2, 0.4, 1.0);
const MID: Color = Color::srgb(0.2, 0.9, 0.9);
const HIGH: Color = Color::srgb(1.0, 1.0, 1.0);
const PIECE: Color = Color::srgb(1.0, 0.55, 0.1);
/// A doorway's frame: as wide, as tall, and how far the arrow reaches.
const DOORWAY: Vec3 = Vec3::new(2.4, 3.0, 0.3);
const ARROW: f32 = 1.5;

pub fn draw(editor: Res<Editor>, mut gizmos: Gizmos<Handles>) {
    if editor.capture.hides_panels() {
        return;
    }
    lines(editor.doc.map(), &mut gizmos);
}

fn lines(map: &MapFile, gizmos: &mut Gizmos<Handles>) {
    let canals = mechanics::canals(map);
    for zone in &map.zones {
        for pool in &zone.pools {
            let Some(canal) = pool.canal.and_then(|n| canals.get(usize::from(n))) else { continue };
            let Some((lo, hi)) = mechanics::outline(&pool.footprint) else { continue };
            for (height, colour) in [(canal.low, LOW), (canal.mid, MID), (canal.high, HIGH)] {
                let corners = [Vec2::new(lo.x, lo.y), Vec2::new(hi.x, lo.y), Vec2::new(hi.x, hi.y), Vec2::new(lo.x, hi.y), Vec2::new(lo.x, lo.y)];
                gizmos.linestrip(corners.map(|c| Vec3::new(c.x, height, c.y)), colour);
            }
        }
    }
    for (n, wing) in mechanics::wings(map).iter().enumerate() {
        let colour = WINGS[n % WINGS.len()];
        for doorway in &wing.doorways {
            let at = Vec3::from(doorway.at);
            // The doorway looks out along +z turned by `yaw`; its frame is across that.
            let rotation = Quat::from_rotation_y(doorway.yaw);
            let out = rotation * Vec3::Z;
            gizmos.cube(Transform::from_translation(at + Vec3::Y * DOORWAY.y / 2.0).with_rotation(rotation).with_scale(DOORWAY), colour);
            gizmos.arrow(at + Vec3::Y * 0.2, at + Vec3::Y * 0.2 + out * ARROW, colour);
        }
    }
    for piece in &map.mechanics.pieces {
        for (centre, size) in mechanics::piece_boxes(piece) {
            gizmos.cube(Transform::from_translation(centre).with_scale(size), PIECE);
        }
        for lever in &piece.levers {
            gizmos.sphere(Vec3::from(lever.at) + Vec3::Y * 1.0, 0.2, PIECE);
        }
    }
}

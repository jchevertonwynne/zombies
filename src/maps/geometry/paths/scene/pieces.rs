//! What a Shifting Piece is to the path-node generator: everywhere its Leaves roll is solid. The
//! Piece's own edges (an Aisle's two ends, open at one Rest each) are hand edits in the Map File
//! (`nav.rest_edges`), because a Leaf is somewhere else at every Rest.

use bevy::prelude::*;

use crate::storage::map_file::model::MapFile;

use super::Scene;

impl Scene {
    /// Each Leaf's whole sweep, from the furthest back any Rest puts it to the furthest on.
    pub(super) fn pieces(&mut self, map: &MapFile) {
        for (centre, size) in map.mechanics.pieces.iter().flat_map(|piece| piece.sweeps()) {
            let (centre, size) = (Vec3::from(centre), Vec3::from(size));
            self.standing(centre - Vec3::Y * size.y / 2.0, size, 0.0);
        }
    }
}

//! Shifting Pieces: the Archive's Ranges, whose Bookcases slide along a floor rail between Rests
//! and are rolled by Wheels at the mouths of their Aisles. A Piece with any other driver (Levers,
//! the Tide, the Quarantine) is refused until the port that needs it brings it.

use bevy::prelude::*;

use crate::maps::shifting::{Driver, Leaf, Motion, Piece, Rest, Wheel};
use crate::maps::zone::ZoneId;

use super::{Resolve, leak};

impl Resolve<'_> {
    /// The Zone numbered `n`, refused if the file has no such Zone.
    fn zone_numbered(&mut self, n: u8, what: &str) -> ZoneId {
        if usize::from(n) >= self.map.zones.len() {
            self.refuse(format!("{what} is in Zone {n}, which the file doesn't have"));
        }
        ZoneId(n)
    }

    /// The Pieces of the file, in order.
    pub(super) fn pieces(&mut self) -> Vec<Piece> {
        let map = self.map;
        if map.mechanics.shifting.as_ref().is_some_and(|mechanic| !mechanic.numbers.is_empty() || !mechanic.parts.is_empty()) {
            self.refuse("the `shifting` mechanic has numbers or parts the game doesn't know");
        }
        if map.mechanics.shifting.is_some() != !map.mechanics.pieces.is_empty() {
            self.refuse("Pieces and the `shifting` mechanic go together");
        }
        let mut out = Vec::new();
        for (n, piece) in map.mechanics.pieces.iter().enumerate() {
            if piece.wheels.is_empty() {
                self.refuse(format!("Piece {n} has no Wheels: only Wheels can roll a Piece from a file yet"));
            }
            if piece.rests.is_empty() || usize::from(piece.start) >= piece.rests.len() {
                self.refuse(format!("Piece {n} starts at a Rest it doesn't have"));
            }
            if piece.rests.iter().any(|rest| rest.at.len() != piece.leaves.len()) {
                self.refuse(format!("a Rest of Piece {n} doesn't place every Leaf"));
            }
            let leaves: Vec<Leaf> = piece
                .leaves
                .iter()
                .map(|leaf| Leaf { hinge: Vec3::from(leaf.hinge), size: Vec3::from(leaf.size), offset: Vec3::from(leaf.offset), motion: Motion::Rail(Vec2::from(leaf.rail)) })
                .collect();
            let rests: Vec<Rest> = piece
                .rests
                .iter()
                .map(|rest| {
                    let joins: Vec<(ZoneId, ZoneId)> = rest.joins.iter().map(|&(a, b)| (self.zone_numbered(a, "a Rest's join"), self.zone_numbered(b, "a Rest's join"))).collect();
                    Rest { at: leak(rest.at.clone()), joins: leak(joins) }
                })
                .collect();
            let wheels: Vec<Wheel> = piece
                .wheels
                .iter()
                .map(|wheel| Wheel { zone: self.zone_numbered(wheel.zone, "a Wheel"), at: Vec3::from(wheel.at), facing: Vec2::from(wheel.facing), rest: wheel.rest })
                .collect();
            let door = piece.door.map(|(a, b)| (self.zone_numbered(a, "a Piece's gate"), self.zone_numbered(b, "a Piece's gate")));
            out.push(Piece { zone: self.zone_numbered(piece.zone, "a Piece"), leaves: leak(leaves), rests: leak(rests), start: piece.start, driver: Driver::Wheels(leak(wheels)), door });
        }
        out
    }
}

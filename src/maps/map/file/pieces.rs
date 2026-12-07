//! Shifting Pieces: the Archive's Ranges, whose Bookcases slide along a floor rail between Rests
//! and are rolled by Wheels at the mouths of their Aisles, and the Polder's Swing Bridges and Lock
//! Gates, whose Leaves turn about hinges and are stepped by Levers or driven by the Tide.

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
            let drivers = usize::from(!piece.wheels.is_empty()) + usize::from(!piece.levers.is_empty()) + usize::from(piece.tide.is_some());
            if drivers != 1 {
                self.refuse(format!("Piece {n} must have Wheels, Levers or the Tide to drive it, and only one of them"));
            }
            if piece.tide.is_some_and(|rests| rests.iter().any(|&rest| usize::from(rest) >= piece.rests.len())) {
                self.refuse(format!("Piece {n} stands at a Rest in some phase of the Tide that it doesn't have"));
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
                .map(|leaf| Leaf { hinge: Vec3::from(leaf.hinge), size: Vec3::from(leaf.size), offset: Vec3::from(leaf.offset), motion: if leaf.hinged { Motion::Hinge } else { Motion::Rail(Vec2::from(leaf.rail)) } })
                .collect();
            let rests: Vec<Rest> = piece
                .rests
                .iter()
                .map(|rest| {
                    let joins: Vec<(ZoneId, ZoneId)> = rest.joins.iter().map(|&(a, b)| (self.zone_numbered(a, "a Rest's join"), self.zone_numbered(b, "a Rest's join"))).collect();
                    Rest { at: leak(rest.at.clone()), joins: leak(joins) }
                })
                .collect();
            let levers: Vec<(ZoneId, Vec3, Vec2)> = piece.levers.iter().map(|lever| (self.zone_numbered(lever.zone, "a Lever"), Vec3::from(lever.at), Vec2::from(lever.facing))).collect();
            let wheels: Vec<Wheel> = piece
                .wheels
                .iter()
                .map(|wheel| Wheel { zone: self.zone_numbered(wheel.zone, "a Wheel"), at: Vec3::from(wheel.at), facing: Vec2::from(wheel.facing), rest: wheel.rest })
                .collect();
            let driver = match piece.tide {
                Some(by_phase) => Driver::Tide(by_phase),
                None if !levers.is_empty() => Driver::Levers(leak(levers)),
                None => Driver::Wheels(leak(wheels)),
            };
            let door = piece.door.map(|(a, b)| (self.zone_numbered(a, "a Piece's gate"), self.zone_numbered(b, "a Piece's gate")));
            out.push(Piece { zone: self.zone_numbered(piece.zone, "a Piece"), leaves: leak(leaves), rests: leak(rests), start: piece.start, driver, door });
        }
        out
    }
}

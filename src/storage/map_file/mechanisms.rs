//! The parts of a Map's built-in mechanics that are placed things, not numbers: the Tide's Canals,
//! a Piece's Levers, and the path edges a generator can't
//! make (ADR 0011). Zones are named by their place in the Map's list, as everywhere in the file.

use serde::{Deserialize, Serialize};

use super::model::{Xyz, Xz};

/// One Canal of the Tide: how high its surface stands at each of the three levels.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct CanalSpec {
    pub name: String,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

/// A Lever: the Zone it stands in, where on the floor, and which way it faces `[x, z]`.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct LeverSpec {
    pub zone: u8,
    pub at: Xyz,
    pub facing: Xz,
}

/// What opens a hand-drawn edge.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavGate {
    /// Always.
    Open,
    /// From its first node to its second only.
    OneWay,
    /// Through the Door between two Zones, once it is bought.
    Door(u8, u8),
    /// A drop that waits for the Door between two Zones.
    DoorDrop(u8, u8),
    /// While the Tide stands at one of these levels: bit 0 Low, 1 Mid, 2 High.
    Tide(u8),
}

/// A hand-drawn edge with its own gate.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct GatedEdge {
    pub from: Xyz,
    pub to: Xyz,
    pub gate: NavGate,
}

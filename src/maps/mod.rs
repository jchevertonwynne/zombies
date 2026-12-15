//! The Maps and what is built into them: Zones, Barriers, Doors, Traps, Power, Jump Pads and the Teleporter.

pub mod barrier;
pub mod custom_assets;
pub mod darkness;
pub mod door;
pub mod fire;
pub mod fire_look;
pub mod generator;
#[cfg_attr(not(test), allow(dead_code, unused_imports, reason = "no Run plays a Map File yet: the Shipped Map ports (#551 on) build theirs with this"))]
pub mod geometry;
pub mod jump_pad;
pub mod library;
pub mod pause;
pub mod look;
pub mod machine_look;
pub mod map;
pub mod power;
pub mod quarantine;
pub mod quarantine_look;
pub mod script;
pub mod shifting;
pub mod stacks_look;
pub mod surge;
pub mod teleporter;
pub mod tide;
pub mod trap;
#[cfg_attr(not(test), allow(dead_code, reason = "no Run plays a Map File yet: the Shipped Map ports (#551 on) and the editor ask it"))]
pub mod validate;
pub mod water;
pub mod zipline;
pub mod zone;

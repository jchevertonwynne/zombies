//! Every Shipped Map held to the same checks. None is a Map File yet, so each is converted from its
//! `Layout`: the Zones, floors, Walls, windows, Doors, Openings, hand-laid blocks, Props and Pieces
//! (standing at their start Rests) as the path-node tests convert them, and here the Seats, Spawn
//! Points, lamps and machines too.
//!
//! What a converted Map doesn't hold is proven by the ports (#551 on), not here: Vents, Pieces at
//! their other Rests, a Tide's other levels, Fuel Lines and the Maps' other mechanics, hand edits to
//! the path graph, and custom assets (no Shipped Map has any). Its Props stand in for the game's
//! by size alone, its lamps cast no shadows of their own, and its Teleporter Pads are one pair.

use std::path::Path;

use bevy::prelude::*;

use super::*;
use crate::maps::map::MapId;

/// `map` as a Map File, with everything of its `Layout` a Map File can say that is checked, and
/// the wall chalk that is on none of its Walls.
fn whole(map: MapId) -> (MapFile, Vec<String>) {
    let file = map.layout().file;
    let machines = &file.map.machines;
    let chalk = machines.wall_weapons.iter().chain(&machines.equipment_walls);
    (file.map.clone(), chalk.filter(|chalk| chalk.mount.is_none()).map(|chalk| chalk.kind.clone()).collect())
}

/// The wall chalk of `map` that hangs on something laid by hand, so that nothing proves its mount.
fn loose_chalk(map: MapId) -> &'static [&'static str] {
    match map.name() {
        "Village" => &["BowieKnife"],
        _ => &[],
    }
}

/// The warnings, other than of lamps and the Map's centring, that `map` is known to earn.
fn known_warnings(map: MapId) -> &'static [(Check, Place)] {
    match map.name() {
        // The Power Doors' gates to the Sluice House open onto the walk along a lock gate, a
        // Piece that doesn't stand there when a Run starts.
        "Polder" => &[(Check::BlockedDoor, Place::Door(20)), (Check::BlockedDoor, Place::Door(21))],
        // The Control House's east arch opens onto its stair's landing, which is in no Zone.
        "Refinery" => &[(Check::OpeningOutOfZones, Place::Opening(1))],
        _ => &[],
    }
}

#[test]
fn every_shipped_map_validates_with_no_errors() {
    let mut wrong = Vec::new();
    for map in MapId::ALL {
        let (file, loose) = whole(map);
        assert_eq!(loose, loose_chalk(map), "{}", map.name());
        assert_eq!(file.windows.len(), map.layout().windows.len(), "{}", map.name());
        let report = validate(&file, MapSource::Shipped, Path::new("/nonexistent"));
        for finding in &report.findings {
            eprintln!("{} {:?} {finding}", map.name(), finding.severity());
        }
        wrong.extend(report.errors().map(|finding| format!("{}: {finding}", map.name())));
        let warned: Vec<(Check, Place)> = report.warnings().filter(|f| !matches!(f.check, Check::ZoneWithoutLamps | Check::OffCentre(_))).map(|f| (f.check.clone(), f.place)).collect();
        assert_eq!(warned, known_warnings(map), "{}", map.name());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

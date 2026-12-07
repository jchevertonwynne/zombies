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
use crate::maps::geometry::Run;
use crate::maps::geometry::paths::shipped_tests::converted;
use crate::maps::map::MapId;
use crate::storage::map_file::model::{Lamp, Machine, Mount, OnWall, Placement, SpawnPoint};
use crate::storage::records::{SHIPPED_CREATOR, shipped_key};

fn machine(kind: impl Into<String>, at: Vec3) -> Machine {
    Machine { at: Placement { at: at.to_array(), yaw: 0.0 }, kind: kind.into(), ..default() }
}

/// The place on one of `walls`' faces that a chalk outline at `centre`, looking `facing`, hangs.
fn mount_on(walls: &[Option<Run>], centre: Vec3, facing: Vec2) -> Option<Mount> {
    walls.iter().enumerate().find_map(|(i, run)| {
        let run = (*run)?;
        let to = centre.xz() - run.from;
        let (at, off) = (to.dot(run.along), to.dot(run.normal()));
        let back = off < 0.0;
        let faces = if back { -run.normal() } else { run.normal() };
        let height = centre.y - run.base_at(at);
        let on = (0.0..=run.length).contains(&at) && (off.abs() - run.thickness / 2.0).abs() < 0.05 && faces.dot(facing) > 0.9;
        (on && height > 0.0 && height < run.height).then_some(Mount { on: OnWall { wall: i as u32, at }, back, height: Some(height) })
    })
}

/// `map` as a Map File, with everything of its `Layout` a Map File can say that is checked, and
/// the wall chalk that is on none of its Walls.
fn whole(map: MapId) -> (MapFile, Vec<String>) {
    let layout = map.layout();
    // A Map that is a file already is checked as it is.
    if let Some(file) = layout.file {
        let machines = &file.map.machines;
        let chalk = machines.wall_weapons.iter().chain(&machines.equipment_walls);
        return (file.map.clone(), chalk.filter(|chalk| chalk.mount.is_none()).map(|chalk| chalk.kind.clone()).collect());
    }
    let mut file = converted(map);
    file.creator = SHIPPED_CREATOR.into();
    file.id = shipped_key(map.name()).expect("a Shipped Map").id;
    file.seats = layout.seats.iter().map(|at| Placement { at: at.to_array(), yaw: 0.0 }).collect();
    let spawns = layout.risers.iter().chain(layout.wading).chain(layout.hellhound_spawns).chain(layout.special_spawns);
    file.spawn_points.extend(spawns.map(|&(zone, at)| SpawnPoint { at: Placement { at: at.to_array(), yaw: 0.0 }, zone: zone.0, kind: Default::default() }));
    // The range `spawn_map` gives each.
    file.lamps = layout.lamps.iter().map(|&(zone, at)| Lamp { at: at.to_array(), range: if layout.indoor(zone) { 25.0 } else { 14.0 }, ..default() }).collect();

    let machines = &layout.machines;
    let walls: Vec<Option<Run>> = file.walls.iter().map(Run::new).collect();
    let mut loose = Vec::new();
    // Chalk on something laid by hand, not a Wall, stands just off it instead.
    let mut hung = |kind: String, centre: Vec3, facing: Vec2| match mount_on(&walls, centre, facing) {
        Some(mount) => Machine { mount: Some(mount), ..machine(kind, centre) },
        None => {
            loose.push(kind.clone());
            machine(kind, centre + Vec3::new(facing.x, 0.0, facing.y) * 0.3)
        }
    };
    let out = &mut file.machines;
    out.wall_weapons = layout.wall_weapons.iter().map(|&(weapon, _, at, facing)| hung(format!("{weapon:?}"), at, facing)).collect();
    out.equipment_walls = machines.equipment_walls.iter().map(|&(wall, _, at, facing)| hung(format!("{wall:?}"), at, facing.xz())).collect();
    out.perk_machines = machines.perk_machines.iter().map(|&(perk, at, _)| machine(perk.name(), at)).collect();
    out.pack_a_punch = vec![machine("", machines.pack_a_punch)];
    out.power_switch = machines.power_switch.map(|(at, _)| machine("", at));
    out.box_locations = layout.box_locations.iter().map(|&(_, at, _)| machine("", at)).collect();
    out.traps = machines.traps.iter().map(|&(_, at, _)| machine("", at)).collect();
    out.teleporters = machines.teleporter.iter().flat_map(|teleporter| teleporter.pads).map(|at| machine("", at)).collect();
    out.ziplines = layout.ziplines.iter().map(|line| machine("", line.from)).collect();
    out.jump_pads = layout.jump_pads.iter().map(|pad| machine("", pad.at)).collect();
    out.generators = layout.generators.iter().map(|generator| machine("", generator.at)).collect();
    (file, loose)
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

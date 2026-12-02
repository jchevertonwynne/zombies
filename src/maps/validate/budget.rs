//! Lamps, and the performance budget: triangles, Props, shadowed lamps in a Zone and lamps seen
//! from one spot. All warnings.

use std::collections::{BTreeMap, HashMap};

use bevy::prelude::*;

use crate::maps::geometry::paths::{PathGraph, Scene};
use crate::maps::geometry::Geometry;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{Lamp, MapFile};
use crate::tuning::*;

use super::{Check, Place, Report};

/// The eye a spot is looked from, above a path node.
const EYE: f32 = 1.6;
/// Spots closer than this are looked from once.
const SPOTS_APART: f32 = 3.0;
/// How far short of a lamp the look at it stops, as it may hang against something.
const LAMP_SHORT: f32 = 0.3;
/// The triangles of one solid piece of a Wall.
const PIECE_TRIANGLES: u64 = 12;

/// The Zone a lamp lights: the one with the highest floor under it, near enough. Not simply the
/// Zone it is in, as one just under a ceiling is in the foot of the Zone above.
fn zone_of(map: &MapFile, geometry: &Geometry, lamp: &Lamp) -> Option<ZoneId> {
    let at = Vec3::from(lamp.at);
    // One that says whose it is.
    if let Some(zone) = lamp.zone.filter(|&zone| usize::from(zone) < map.zones.len()) {
        return Some(ZoneId(zone));
    }
    (0..map.zones.len().min(MAP_MOST_ZONES))
        .map(|i| ZoneId(i as u8))
        .filter_map(|zone| Some((geometry.zones.floor_of(zone, at.xz())?, zone)))
        .filter(|&(floor, _)| (floor..=floor + MAP_LAMP_HEIGHT).contains(&at.y))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, zone)| zone)
}

/// Each Zone with a floor has a lamp, and no more shadowed ones than cast shadows at once.
fn lamps(map: &MapFile, geometry: &Geometry, report: &mut Report) {
    let mut counts: HashMap<ZoneId, (usize, usize)> = HashMap::new();
    for lamp in &map.lamps {
        if let Some(zone) = zone_of(map, geometry, lamp) {
            let count = counts.entry(zone).or_default();
            count.0 += 1;
            count.1 += usize::from(lamp.shadows);
        }
    }
    for (i, zone) in map.zones.iter().take(MAP_MOST_ZONES).enumerate() {
        let (all, shadowed) = counts.get(&ZoneId(i as u8)).copied().unwrap_or_default();
        let at = zone.floor.centre();
        if all == 0 && at.is_some() {
            report.add(Check::ZoneWithoutLamps, Place::Zone(i), at);
        }
        if shadowed > SHADOWED_LAMPS {
            report.add(Check::TooManyShadowedLamps { lamps: shadowed, cap: SHADOWED_LAMPS }, Place::Zone(i), at);
        }
    }
}

/// The triangles of what is built from the file: its floors, its Walls and its custom models,
/// each as often as it is placed. The game's own Props are held by their number.
fn triangles(map: &MapFile, geometry: &Geometry, models: &HashMap<String, u64>) -> u64 {
    let zones = map.zones.iter().flat_map(|zone| zone.footprints());
    let floors: u64 = zones.chain(map.ground.iter().map(|ground| &ground.footprint)).map(|footprint| footprint.solid_triangles().count() as u64).sum();
    let walls: u64 = geometry.walls.iter().map(|wall| wall.pieces.len() as u64 * PIECE_TRIANGLES).sum();
    let props = map.props.iter().filter_map(|prop| models.get(&prop.model)).fold(0u64, |sum, &each| sum.saturating_add(each));
    props.saturating_add(floors + walls)
}

/// The spot a Player might look from that sees the most lamps, if it sees too many.
fn in_sight(map: &MapFile, scene: &Scene, graph: &PathGraph, report: &mut Report) {
    if map.lamps.len() > MAP_LAMP_BUDGET {
        report.add(Check::OverLampBudget { lamps: map.lamps.len(), budget: MAP_LAMP_BUDGET }, Place::Map, None);
        return;
    }
    let mut spots = BTreeMap::new();
    for node in graph.nodes.iter().filter(|node| node.zone.is_some()) {
        let key = (node.at / SPOTS_APART).floor().as_ivec3().to_array();
        spots.entry(key).or_insert(node.at + Vec3::Y * EYE);
    }
    let mut worst: Option<(usize, Vec3)> = None;
    for spot in spots.into_values() {
        let near: Vec<Vec3> = map
            .lamps
            .iter()
            .filter(|lamp| {
                let range = if lamp.range > 0.0 { lamp.range } else { MAP_LAMP_RANGE };
                Vec3::from(lamp.at).distance(spot) <= range.min(MAP_BOUND)
            })
            .map(|lamp| Vec3::from(lamp.at))
            .collect();
        // Too few in range to be the worst or over the budget.
        let beat = worst.map_or(MAP_LAMPS_IN_SIGHT_BUDGET, |(count, _)| count);
        if near.len() <= beat {
            continue;
        }
        let seen = near.into_iter().filter(|&lamp| scene.sight(spot, lamp.move_towards(spot, LAMP_SHORT))).count();
        if seen > beat {
            worst = Some((seen, spot));
        }
    }
    if let Some((lamps, spot)) = worst {
        report.add(Check::TooManyLampsInSight { lamps, budget: MAP_LAMPS_IN_SIGHT_BUDGET }, Place::Spot, Some(spot));
    }
}

pub fn check(map: &MapFile, geometry: &Geometry, scene: &Scene, graph: &PathGraph, models: &HashMap<String, u64>, report: &mut Report) {
    lamps(map, geometry, report);
    let triangles = triangles(map, geometry, models);
    if triangles > MAP_TRIANGLE_BUDGET {
        report.add(Check::OverTriangleBudget { triangles, budget: MAP_TRIANGLE_BUDGET }, Place::Map, None);
    }
    if map.props.len() > MAP_PROP_BUDGET {
        report.add(Check::OverPropBudget { props: map.props.len(), budget: MAP_PROP_BUDGET }, Place::Map, None);
    }
    in_sight(map, scene, graph, report);
}

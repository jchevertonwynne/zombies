//! Generated graphs against the Shipped Maps, which aren't Map Files yet: each is converted from
//! its `Layout`, with what its `build` lays by hand put in as well, and its generated graph held
//! to what today's hand-listed one does, and to the built world.

use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;

use super::super::convert::from_layout;
use super::*;
use crate::enemies::nav::{NavGraph, NavState};
use crate::enemies::zombie::headless::Sim;
use crate::layers::GameLayer;
use crate::maps::door::Door;
use crate::maps::map::{MapId, porting};
use crate::storage::map_file::model::{Placement, Prop, Wall};

/// A solid box laid by hand, as a Map File can say it: a Wall as thick as the box, with ground
/// on its top to walk.
fn add_block(file: &mut MapFile, size: Vec3, at: Vec3) {
    /// The thickest a Wall can be.
    const THICK: f32 = 10.0;
    let (foot, top) = (at.y - size.y / 2.0, at.y + size.y / 2.0);
    let strips = (size.z / THICK).ceil().max(1.0) as usize;
    let thickness = size.z / strips as f32;
    for k in 0..strips {
        let z = at.z - size.z / 2.0 + thickness * (k as f32 + 0.5);
        if thickness >= 0.05 {
            file.walls.push(Wall { from: [at.x - size.x / 2.0, z], to: [at.x + size.x / 2.0, z], base: [foot; 2], height: size.y, thickness, ..default() });
        }
    }
    let half = Vec2::new(size.x, size.z) / 2.0;
    file.ground.push(crate::storage::map_file::model::Ground { footprint: Footprint::rect(flat(at) - half, flat(at) + half, top), material: None });
}

/// `map` as a Map File, with what the converter leaves to the ports put in: the blocks its `build`
/// lays by hand, its Props, and its Pieces standing where a Run starts them.
pub(crate) fn converted(map: MapId) -> MapFile {
    let layout = map.layout();
    // A Map that is a file already is itself.
    if let Some(file) = layout.file {
        return file.map.clone();
    }
    let mut file = from_layout(map);
    for (size, at) in porting::hand_blocks(map) {
        add_block(&mut file, size, at);
    }
    for prop in layout.props {
        file.props.push(Prop { model: "prop".into(), at: Placement { at: prop.at.to_array(), yaw: 0.0 }, scale: 1.0, collider: Some("box".into()), size: Some(prop.size.to_array()) });
    }
    for &(zone, at) in layout.vents {
        file.spawn_points.push(crate::storage::map_file::model::SpawnPoint { at: Placement { at: at.to_array(), yaw: 0.0 }, zone: zone.0, kind: crate::storage::map_file::model::SpawnKind::Vent });
    }
    for piece in layout.shifting {
        for (leaf, &pose) in piece.leaves.iter().zip(piece.rests[usize::from(piece.start)].at) {
            let size = (leaf.rotation(pose) * leaf.size).abs();
            add_block(&mut file, size, leaf.centre(pose));
            if !leaf.is_door() {
                // The rails down each side of a deck.
                let side = Vec3::X * (leaf.size.x - LEAF_RAIL_THICKNESS) / 2.0;
                let up = Vec3::Y * (leaf.size.y + LEAF_RAIL_HEIGHT) / 2.0;
                let rail = (leaf.rotation(pose) * Vec3::new(LEAF_RAIL_THICKNESS, LEAF_RAIL_HEIGHT, leaf.size.z)).abs();
                for at in [up + side, up - side] {
                    add_block(&mut file, rail, leaf.centre(pose) + leaf.rotation(pose) * at);
                }
            }
        }
    }
    file
}

fn generated(map: MapId) -> (MapFile, PathGraph) {
    let file = converted(map);
    let geometry = Geometry::new(&file);
    let (scene, _) = Scene::new(&file, &geometry);
    let graph = generate_over(&scene, &file, &geometry, Vec::new());
    (file, graph)
}

/// Every pair of `map`'s Zones: every Door bought.
fn all_doors(map: MapId) -> Vec<(ZoneId, ZoneId)> {
    let zones = map.layout().ids();
    zones.iter().flat_map(|&a| zones.iter().map(move |&b| (a, b))).collect()
}

/// Which of `graph`'s nodes a Zombie at any of `from` can get to, with the Doors in `doors`
/// bought, every window open and the Pieces at their start Rests.
fn reach(graph: &NavGraph, map: MapId, from: &[usize], doors: &[(ZoneId, ZoneId)]) -> Vec<bool> {
    let rests: Vec<Option<u8>> = map.layout().shifting.iter().map(|piece| Some(piece.start)).collect();
    let open = |_| true;
    let state = NavState::new(doors, &open).with_rests(&rests);
    let mut seen = vec![false; graph.nodes.len()];
    let mut queue = from.to_vec();
    queue.iter().for_each(|&i| seen[i] = true);
    while let Some(i) = queue.pop() {
        for edge in &graph.edges {
            let one_way = matches!(edge.gate, Gate::OneWay | Gate::Barrier(_) | Gate::DoorDrop(..));
            let next = if edge.from == i {
                edge.to
            } else if edge.to == i && !one_way {
                edge.from
            } else {
                continue;
            };
            if crate::enemies::nav::passable(edge.gate, state) && crate::enemies::nav::tide_open(edge.gate, graph.tide) && !std::mem::replace(&mut seen[next], true) {
                queue.push(next);
            }
        }
    }
    seen
}

/// The spots a Zombie or a Player is surely found on `map`, whatever its graph: each Seat and
/// each place Zombies come up on the floor.
fn spots(map: MapId) -> Vec<(String, Vec3)> {
    let layout = map.layout();
    let seats = layout.seats.iter().map(|&at| ("a Seat".to_string(), at));
    let risers = [("a Riser", layout.risers), ("a Hellhound Spawn Point", layout.hellhound_spawns), ("a Special Spawn Point", layout.special_spawns), ("a Vent", layout.vents)];
    let risers = risers.into_iter().flat_map(|(what, list)| list.iter().map(move |&(zone, at)| (format!("{what} in {}", layout.zone_name(zone)), at)));
    seats.chain(risers).collect()
}

/// Whether the straight way from `a` to `b` goes through the opening of one of `geometry`'s Doors.
fn through_a_door(geometry: &Geometry, a: Vec3, b: Vec3) -> bool {
    geometry.doors.iter().any(|door| {
        let (normal, middle) = (door.run.normal(), door.run.point(door.cut.middle(), 0.0));
        let side = |p: Vec3| (flat(p) - middle).dot(normal);
        let (near, far) = (side(a), side(b));
        if near * far >= 0.0 {
            return false;
        }
        let at = a.lerp(b, near / (near - far));
        (flat(at) - middle).dot(door.run.along).abs() < (door.cut.end - door.cut.start) / 2.0 && at.y > door.cut.bottom - 1.0 && at.y < door.cut.head
    })
}

/// Today's graph of `map` without the edges that run through a Door's opening without waiting for
/// the Door (the Polder's hand-listed graph has some), and those edges.
fn todays(map: MapId, file: &MapFile) -> (NavGraph, Vec<String>) {
    let geometry = Geometry::new(file);
    let today = NavGraph::new(map);
    let (ungated, edges): (Vec<_>, Vec<_>) = today.edges.iter().copied().partition(|edge| edge.gate == Gate::Open && through_a_door(&geometry, today.nodes[edge.from].at, today.nodes[edge.to].at));
    let ungated = ungated.iter().map(|edge| format!("{} -> {}", today.nodes[edge.from].name, today.nodes[edge.to].name)).collect();
    (NavGraph::from_parts(map, today.nodes.clone(), edges), ungated)
}

/// Every way a Zombie reaches a Zone today that it doesn't on the generated graph: from every
/// spot and through every window, with no Door bought, each one alone and all of them.
fn lost(map: MapId, today: &NavGraph, new: &NavGraph) -> Vec<(String, Vec<&'static str>)> {
    let layout = map.layout();
    let name = |zone: ZoneId| layout.zone_name(zone);
    let doors: Vec<(ZoneId, ZoneId)> = today.edges.iter().filter_map(|edge| if let Gate::Door(a, b) = edge.gate { Some((a, b)) } else { None }).collect();
    let mut states: Vec<(String, Vec<(ZoneId, ZoneId)>)> = vec![("no Door".into(), Vec::new()), ("every Door".into(), all_doors(map))];
    for &(a, b) in &doors {
        states.push((format!("the Door {} to {}", name(a), name(b)), vec![(a, b)]));
    }
    let through = |graph: &NavGraph, barrier| graph.edges.iter().filter(|e| e.gate == Gate::Barrier(barrier)).map(|e| e.from).collect::<Vec<_>>();
    let mut ways: Vec<(String, Vec<usize>, Vec<usize>)> = spots(map).into_iter().map(|(what, at)| (format!("from {what} at {at}"), vec![today.nearest(at)], vec![new.nearest(at)])).collect();
    ways.extend(map.barriers().map(|barrier| (format!("through window {}", barrier.0), through(today, barrier), through(new, barrier))));
    // A Zone is reached when a Zombie gets to somewhere in it that is surely in the thick of it:
    // a spot, or just inside one of its windows. (A node alone can be a nook in a doorway.)
    let arrivals = |graph: &NavGraph| {
        let at = spots(map).into_iter().map(|(_, at)| graph.nearest(at));
        let inside = graph.edges.iter().filter(|e| matches!(e.gate, Gate::Barrier(_))).map(|e| e.to);
        at.chain(inside).filter_map(|i| Some((graph.nodes[i].zone?, i))).collect::<Vec<_>>()
    };
    let (old_arrivals, new_arrivals) = (arrivals(today), arrivals(new));
    let zones = |seen: Vec<bool>, arrivals: &[(ZoneId, usize)]| arrivals.iter().filter(|&&(_, i)| seen[i]).map(|&(zone, _)| zone).collect::<std::collections::BTreeSet<_>>();
    let mut lost = Vec::new();
    for (state, open) in &states {
        for (way, old, fresh) in &ways {
            let was = zones(reach(today, map, old, open), &old_arrivals);
            let is = zones(reach(new, map, fresh, open), &new_arrivals);
            let missing: Vec<_> = was.difference(&is).map(|&z| name(z)).collect();
            if !missing.is_empty() {
                lost.push((format!("with {state} bought, {way}"), missing));
            }
        }
    }
    lost
}

/// What the generator can't make of a converted Shipped Map: the Doors, as the Map File
/// numbers them, with no way through. Anything not listed here fails the test.
fn unproven_doors(map: MapId) -> &'static [usize] {
    match map.name() {
        // The Power Doors' gates to the Sluice House open onto the walk along a lock gate, a
        // Piece that doesn't stand there when a Run starts: the generator can't walk it, and
        // the Map File's hand edge (a Piece's Rest) does.
        "Polder" => &[20, 21],
        _ => &[],
    }
}

/// The Zones of `map` its generated graph gets Zombies into with no Door bought, by ways today's
/// graph hasn't but the built Map does.
fn open_on_the_built_map(map: MapId) -> &'static [&'static str] {
    match map.name() {
        // A Range's Aisle has no end wall between the Range's wall and its gate's caps, so one
        // can leave it sideways, round the gate Door: a hole in the Archive as built.
        "Archive" => &["Old Stacks", "Folio Stacks", "Periodical Stacks", "New Stacks"],
        // The Rack Walk can be stepped off onto the Rack Road.
        "Refinery" => &["Rack Road"],
        _ => &[],
    }
}

/// Reachability is held to what today's graph does with every Piece at its start Rest and the
/// Tide where a Run starts it; a Map File says nothing yet of other Rests, Tides or Fuel Lines. So
/// these go unproven: whatever the Polder's, the Sanatorium's and the Archive's Pieces open at
/// other Rests (in the Archive that includes the Aisles shut inside their Ranges), the Polder at
/// its other Tide, and the closing of the Refinery's Fuel Lines.
#[test]
fn generated_graphs_reach_every_zone_the_shipped_maps_reach_today() {
    let mut wrong = Vec::new();
    for map in MapId::ALL {
        let name = map.name();
        let layout = map.layout();
        let (file, graph) = generated(map);
        let doors: Vec<usize> = graph.problems.iter().filter_map(|p| if let PathProblem::BlockedDoor(i) = *p { Some(i) } else { None }).collect();
        if doors != unproven_doors(map) || doors.len() != graph.problems.len() {
            wrong.push(format!("{name}: problems {:?}", graph.problems));
        }
        if !graph.unreached.is_empty() {
            wrong.push(format!("{name}: unreached {:?}", graph.unreached.iter().map(|&z| layout.zone_name(z)).collect::<Vec<_>>()));
        }
        for &(a, b) in layout.fixed_joins {
            if a != b && !graph.joins.contains(&(a.min(b), a.max(b))) {
                wrong.push(format!("{name}: {} and {} aren't joined", layout.zone_name(a), layout.zone_name(b)));
            }
        }
        let (today, ungated) = todays(map, &file);
        // (Bug #639's six hand edges through shut Doors went with the Polder's hand-listed graph:
        // its generated one has none.)
        if !ungated.is_empty() {
            wrong.push(format!("{name}: today's edges through a shut Door {ungated:?}"));
        }
        // No Zone goes untested: each has somewhere a Zombie surely gets to.
        for zone in layout.zone_ids() {
            let spot = spots(map).iter().any(|&(_, at)| today.nodes[today.nearest(at)].zone == Some(zone));
            let window = today.edges.iter().any(|e| matches!(e.gate, Gate::Barrier(_)) && today.nodes[e.to].zone == Some(zone));
            if !spot && !window {
                wrong.push(format!("{name}: nothing to find {} by", layout.zone_name(zone)));
            }
        }
        let new = NavGraph::from_parts(map, graph.nodes, graph.edges);
        // Nor, with no Door bought, does the generated graph get a Zombie anywhere today's
        // doesn't, but where the built Map really is open.
        let open = open_on_the_built_map(map);
        let gained: Vec<_> = self::lost(map, &new, &today).into_iter().filter(|(way, zones)| way.starts_with("with no Door") && zones.iter().any(|zone| !open.contains(zone))).collect();
        if !gained.is_empty() {
            wrong.push(format!("{name}: {} ways gained, {:#?}", gained.len(), &gained[..gained.len().min(20)]));
        }
        let lost = self::lost(map, &today, &new);
        if !lost.is_empty() {
            wrong.push(format!("{name}: {} ways lost, {:#?}", lost.len(), &lost[..lost.len().min(20)]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The edges of `map`'s built graph (with no Door bought) that run through a Door's opening
/// without waiting for a Door: any gate but a Door's, a drop beside one, or the Rest of a Piece
/// whose own gate is a Door.
fn edges_through_a_shut_door(map: MapId) -> Vec<String> {
    let geometry = Geometry::new(&converted(map));
    let graph = NavGraph::new(map);
    graph
        .edges
        .iter()
        .filter(|edge| {
            let waits = match edge.gate {
                Gate::Door(..) | Gate::DoorDrop(..) => true,
                Gate::Rest(piece, _) => map.layout().shifting[usize::from(piece.0)].door.is_some(),
                _ => false,
            };
            !waits && through_a_door(&geometry, graph.nodes[edge.from].at, graph.nodes[edge.to].at)
        })
        .map(|edge| format!("{} -> {} {:?}", graph.nodes[edge.from].name, graph.nodes[edge.to].name, edge.gate))
        .collect()
}

/// Bug #639: no edge of any Shipped Map's graph runs through a shut Door (the Polder's old
/// hand-listed graph had six). Every peer builds the same graph, so this holds in Co-op too.
#[test]
fn no_shipped_path_edge_runs_through_a_shut_door() {
    let wrong: Vec<String> = MapId::ALL
        .into_iter()
        .filter_map(|map| {
            let edges = edges_through_a_shut_door(map);
            (!edges.is_empty()).then(|| format!("{}: {edges:?}", map.name()))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn no_polder_path_edge_runs_through_a_shut_door() {
    assert_eq!(edges_through_a_shut_door(MapId::Polder), Vec::<String>::new());
}

#[test]
fn generated_walks_bear_out_on_the_built_shipped_maps() {
    let mut wrong = Vec::new();
    for map in MapId::ALL {
        let faults = walk_faults(map);
        if !faults.is_empty() {
            wrong.push(format!("{}: {} faults, {:#?}", map.name(), faults.len(), &faults[..faults.len().min(20)]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// How far apart the built Map is looked at along an edge.
const LOOK: f32 = 0.2;

/// The walked edges of `map`'s generated graph that the built Map doesn't bear out: along the
/// floor from one end towards the other something is in the way, a step is too high, or the
/// floor gives out.
fn walk_faults(map: MapId) -> Vec<String> {
    let (_, graph) = generated(map);
    let mut sim = Sim::on(map, 60.0, |_| {});
    sim.world_mut()
        .run_system_once(move |spatial: SpatialQuery, doors: Query<Entity, With<Door>>| {
            let shut = SpatialQueryFilter::from_mask(GameLayer::World);
            let bought = SpatialQueryFilter::from_mask(GameLayer::World).with_excluded_entities(doors.iter());
            let body = Collider::sphere(ZOMBIE_RADIUS * 0.8);
            let walk = |a: Vec3, b: Vec3, filter: &SpatialQueryFilter| -> Option<String> {
                let floor = |p: Vec3, from: f32| spatial.cast_ray(Vec3::new(p.x, from, p.z), Dir3::NEG_Y, 4.0, true, filter).map(|hit| from - hit.distance);
                let samples = (flat(a).distance(flat(b)) / LOOK).ceil().max(1.0) as usize;
                let mut height = floor(a, a.y + 0.5)?;
                for i in 1..=samples {
                    let p = a.lerp(b, i as f32 / samples as f32);
                    let Some(next) = floor(p, height + 1.0) else { return Some(format!("no floor at {p}")) };
                    if next - height > ZOMBIE_STEP_UP + 0.01 {
                        return Some(format!("a step of {} at {p}", next - height));
                    }
                    height = next;
                    let at = Vec3::new(p.x, height + 1.0, p.z);
                    if !spatial.shape_intersections(&body, at, Quat::IDENTITY, filter).is_empty() {
                        return Some(format!("in the way at {at}"));
                    }
                }
                None
            };
            // A Piece's Rest edge is clear only while it stands at that Rest: the world starts at each start Rest.
            let walked = graph.edges.iter().filter(|e| !matches!(e.gate, Gate::OneWay | Gate::DoorDrop(..) | Gate::Barrier(_)) && !matches!(e.gate, Gate::Rest(piece, rest) if map.layout().shifting[usize::from(piece.0)].start != rest));
            walked
                .filter_map(|edge| {
                    let (a, b) = (graph.nodes[edge.from].at, graph.nodes[edge.to].at);
                    // Only an edge that waits for a Door may go through one: a Piece's Rest does, when
                    // the Piece's gate is a Door of its own.
                    let waits = match edge.gate {
                        Gate::Door(..) => true,
                        Gate::Rest(piece, _) => map.layout().shifting[usize::from(piece.0)].door.is_some(),
                        _ => false,
                    };
                    let filter = if waits { &bought } else { &shut };
                    let fault = walk(a, b, filter).or_else(|| walk(b, a, filter))?;
                    Some(format!("{a} - {b} {:?}: {fault}", edge.gate))
                })
                .collect::<Vec<_>>()
        })
        .unwrap()
}

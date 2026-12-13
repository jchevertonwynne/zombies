use uuid::Uuid;

use super::*;
use crate::enemies::nav::{NavGraph, NavState};
use crate::maps::map::MapId;
use crate::storage::map_file::model::{self, AssetKind, AssetRef, DoorKind, NavEdits, OnWall, Opening, Prop, Wall, Window, Zone};

const A: ZoneId = ZoneId(0);
const B: ZoneId = ZoneId(1);

fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

fn room(min: Vec2, max: Vec2, floor: f32) -> Zone {
    Zone { name: "Room".into(), floor: Footprint::rect(min, max, floor), top: floor + 3.75, ..default() }
}

fn wall(from: Vec2, to: Vec2) -> Wall {
    Wall { from: from.to_array(), to: to.to_array(), base: [0.0; 2], height: 4.0, thickness: 0.4, ..default() }
}

fn on(wall: u32, at: f32) -> OnWall {
    OnWall { wall, at }
}

fn map_of(zones: Vec<Zone>) -> MapFile {
    let mut map = MapFile::new(Uuid::nil(), "Ada", "Test");
    map.zones = zones;
    map
}

fn generated(map: &MapFile) -> PathGraph {
    generate(map, &Geometry::new(map))
}

/// The graph to plan over. The Map named is only a stand-in: planning doesn't look at it.
fn nav(graph: PathGraph) -> NavGraph {
    NavGraph::from_parts(MapId::Greybox, graph.nodes, graph.edges)
}

fn windows_shut(_: BarrierId) -> bool {
    false
}

fn windows_open(_: BarrierId) -> bool {
    true
}

/// The node nearest `at`.
fn near(graph: &NavGraph, at: Vec3) -> usize {
    (0..graph.nodes.len()).min_by(|&a, &b| graph.nodes[a].at.distance(at).total_cmp(&graph.nodes[b].at.distance(at))).expect("nodes")
}

fn route(graph: &NavGraph, from: Vec3, to: Vec3, doors: &[(ZoneId, ZoneId)]) -> Option<Vec<usize>> {
    graph.plan(near(graph, from), near(graph, to), NavState::new(doors, &windows_open))
}

/// Whether the walk from `a` to `b` on the ground plane comes within `by` of the box `min`..`max`.
fn passes(a: Vec3, b: Vec3, min: Vec2, max: Vec2, by: f32) -> bool {
    (0..=400).map(|i| a.lerp(b, i as f32 / 400.0).xz()).any(|p| p.distance(p.clamp(min, max)) <= by)
}

fn none_pass(graph: &NavGraph, min: Vec2, max: Vec2) {
    for edge in &graph.edges {
        let (a, b) = (graph.nodes[edge.from].at, graph.nodes[edge.to].at);
        assert!(!passes(a, b, min, max, ZOMBIE_RADIUS), "the edge {a} to {b} runs into {min}..{max}");
    }
}

#[test]
fn an_edge_never_crosses_a_wall() {
    // A room with a thin wall most of the way across it.
    let mut map = map_of(vec![room(v(0.0, 0.0), v(16.0, 12.0), 0.0)]);
    map.walls = vec![Wall { thickness: 0.05, ..wall(v(8.0, 0.0), v(8.0, 9.0)) }];
    let graph = nav(generated(&map));
    none_pass(&graph, v(7.975, 0.0), v(8.025, 9.0));
    let (west, east) = (Vec3::new(2.0, 0.0, 2.0), Vec3::new(14.0, 0.0, 2.0));
    let path = route(&graph, west, east, &[]).expect("round the end of the Wall");
    assert!(path.iter().any(|&i| graph.nodes[i].at.z > 9.0), "round the end");

    // Right across, the halves are apart.
    map.walls = vec![wall(v(8.0, -1.0), v(8.0, 13.0))];
    let graph = generated(&map);
    none_pass(&nav(graph.clone()), v(7.8, 0.0), v(8.2, 12.0));
    let side = |i: usize| graph.nodes[i].at.x < 8.0;
    assert!(graph.edges.iter().all(|edge| side(edge.from) == side(edge.to)));
}

#[test]
fn an_edge_never_crosses_a_prop_or_an_infill() {
    let mut zone = room(v(0.0, 0.0), v(16.0, 12.0), 0.0);
    zone.infills = vec![Footprint::rect(v(3.0, 3.0), v(6.0, 6.0), 0.0)];
    let mut map = map_of(vec![zone]);
    let prop = |collider: Option<&str>| Prop { model: "crate".into(), at: model::Placement { at: [11.0, 0.0, 7.0], yaw: 0.0 }, scale: 1.0, collider: collider.map(String::from), size: Some([2.0, 1.2, 2.0]) };
    map.props = vec![prop(Some("box"))];
    let graph = nav(generated(&map));
    none_pass(&graph, v(3.0, 3.0), v(6.0, 6.0));
    none_pass(&graph, v(10.0, 6.0), v(12.0, 8.0));
    // A Prop with no collider is walked through.
    map.props = vec![prop(None)];
    let graph = nav(generated(&map));
    assert!(graph.edges.iter().any(|edge| passes(graph.nodes[edge.from].at, graph.nodes[edge.to].at, v(10.0, 6.0), v(12.0, 8.0), 0.0)));
}

/// Two rooms with a wall between them.
fn two_rooms() -> MapFile {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 10.0), 0.0), room(v(10.0, 0.0), v(20.0, 10.0), 0.0)]);
    map.walls = vec![wall(v(10.0, 0.0), v(10.0, 10.0))];
    map
}

/// Two rooms nothing joins: the wall between them runs past both ends.
fn two_rooms_apart() -> MapFile {
    let mut map = two_rooms();
    map.walls = vec![wall(v(10.0, -1.0), v(10.0, 11.0))];
    map
}

#[test]
fn a_door_gates_its_edge() {
    let mut map = two_rooms_apart();
    map.doors = vec![model::Door { on: on(0, 4.0), cost: 750, kind: DoorKind::Bought, joins: None, gate: false }];
    let graph = generated(&map);
    assert_eq!(graph.joins, [], "a Door is no fixed join");
    let graph = nav(graph);
    let gated: Vec<_> = graph.edges.iter().filter(|edge| edge.gate != Gate::Open).collect();
    assert_eq!(gated.len(), 1, "{gated:?}");
    assert!(matches!(gated[0].gate, Gate::Door(a, b) if (a.min(b), a.max(b)) == (A, B)));
    let (west, east) = (Vec3::new(2.0, 0.0, 8.0), Vec3::new(18.0, 0.0, 8.0));
    assert_eq!(route(&graph, west, east, &[]), None, "shut");
    assert!(route(&graph, west, east, &[(A, B)]).is_some() && route(&graph, east, west, &[(B, A)]).is_some(), "bought");
}

#[test]
fn a_window_gates_its_edge_and_lets_in_only() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(10.0, 8.0), 0.0)]);
    map.walls = vec![wall(v(0.0, 0.0), v(10.0, 0.0))];
    map.windows = vec![Window { on: on(0, 5.0), riser: None, boards: 6, out_back: None }];
    let graph = nav(generated(&map));
    let edges: Vec<_> = graph.edges.iter().filter(|edge| edge.gate == Gate::Barrier(BarrierId(0))).collect();
    assert_eq!(edges.len(), 1);
    let (out, within) = (&graph.nodes[edges[0].from], &graph.nodes[edges[0].to]);
    assert!(out.at.distance(Vec3::new(5.0, 0.0, -2.0)) < 0.01 && out.zone.is_none(), "{}", out.at);
    assert_eq!(within.zone, Some(A));
    let (from, to) = (edges[0].from, near(&graph, Vec3::new(8.0, 0.0, 6.0)));
    assert!(graph.plan(from, to, NavState::new(&[], &windows_open)).is_some());
    assert_eq!(graph.plan(from, to, NavState::new(&[], &windows_shut)), None);
    assert_eq!(graph.plan(to, from, NavState::new(&[], &windows_open)), None, "never back out");
}

#[test]
fn zones_touching_or_with_an_opening_between_them_are_joined() {
    // Touching, with no Wall.
    let mut map = two_rooms();
    map.walls.clear();
    assert_eq!(generated(&map).joins, [(A, B)]);
    // A Wall between them: apart.
    let mut map = two_rooms_apart();
    assert_eq!(generated(&map).joins, []);
    // An archway, narrower than the grid.
    map.openings = vec![Opening { on: on(0, 5.9), width: 1.2, height: None }];
    let graph = generated(&map);
    assert_eq!(graph.joins, [(A, B)]);
    assert!(route(&nav(graph), Vec3::new(2.0, 0.0, 2.0), Vec3::new(18.0, 0.0, 8.0), &[]).is_some());
}

/// Steps up to the Raised Floor of `ledge_room`, near its north end.
fn steps() -> model::Ramp {
    let footprint = Footprint::quad([Vec3::new(9.0, 0.0, 1.0), Vec3::new(9.0, 0.0, 3.0), Vec3::new(6.0, 1.2, 3.0), Vec3::new(6.0, 1.2, 1.0)]);
    model::Ramp { footprint, steps: true, material: None, paint: None }
}

/// A room with a Raised Floor across its west end, its east side a Ledge.
fn ledge_room() -> MapFile {
    let mut zone = room(v(0.0, 0.0), v(16.0, 12.0), 0.0);
    zone.raised = vec![Footprint::rect(v(0.0, 0.0), v(6.0, 12.0), 1.2)];
    zone.ramps = vec![steps()];
    map_of(vec![zone])
}

#[test]
fn a_drop_is_one_way() {
    let graph = generated(&ledge_room());
    let drops: Vec<_> = graph.edges.iter().filter(|edge| edge.gate == Gate::OneWay).collect();
    assert!(!drops.is_empty());
    for edge in &graph.edges {
        let rise = graph.nodes[edge.to].at.y - graph.nodes[edge.from].at.y;
        if edge.gate == Gate::OneWay {
            assert!(rise < -ZOMBIE_STEP_UP, "{edge:?} drops {rise}");
        }
    }
    // Off the Ledge well away from the steps: straight down, and back only round by the steps.
    let down = drops.iter().find(|edge| graph.nodes[edge.from].at.z > 8.0).expect("a drop south of the steps");
    let (high, low) = (down.from, down.to);
    let graph = nav(graph);
    let none = NavState::new(&[], &windows_open);
    assert_eq!(graph.plan(high, low, none), Some(vec![high, low]));
    let back = graph.plan(low, high, none).expect("round by the steps");
    assert!(back.len() > 2 && back.iter().any(|&i| graph.nodes[i].at.z < 4.0), "{:?}", back.iter().map(|&i| graph.nodes[i].at).collect::<Vec<_>>());
}

#[test]
fn a_ledge_nothing_gets_up_to_has_no_nodes_unless_a_window_lets_in_there() {
    let mut map = ledge_room();
    map.zones[0].ramps.clear();
    assert!(generated(&map).nodes.iter().all(|node| node.at.y < 0.1));
    // Zombies come in up there, so it is walked, and dropped off.
    map.walls = vec![Wall { base: [1.2; 2], ..wall(v(0.0, 0.0), v(0.0, 12.0)) }];
    map.windows = vec![Window { on: on(0, 6.0), riser: None, boards: 6, out_back: None }];
    let graph = generated(&map);
    assert_eq!(graph.problems, []);
    let outside = graph.edges.iter().find(|edge| edge.gate == Gate::Barrier(BarrierId(0))).expect("the window").from;
    let graph = nav(graph);
    let floor = near(&graph, Vec3::new(13.0, 0.0, 6.0));
    assert!(graph.plan(outside, floor, NavState::new(&[], &windows_open)).is_some());
}

#[test]
fn a_drop_beside_a_door_waits_for_the_door() {
    // A higher room east of a lower one. By its Door, at its height, a Raised Floor with steps;
    // south of that a Ledge with nothing built on it.
    let mut west = room(v(0.0, 0.0), v(10.0, 12.0), 0.0);
    west.raised = vec![Footprint::rect(v(6.0, 0.0), v(10.0, 6.0), 1.2)];
    west.ramps = vec![model::Ramp { footprint: Footprint::quad([Vec3::new(3.0, 0.0, 1.0), Vec3::new(3.0, 0.0, 3.0), Vec3::new(6.0, 1.2, 3.0), Vec3::new(6.0, 1.2, 1.0)]), steps: true, material: None, paint: None }];
    let mut map = map_of(vec![west, room(v(10.0, 0.0), v(20.0, 12.0), 1.2)]);
    map.walls = vec![Wall { base: [1.2; 2], ..wall(v(10.0, 0.0), v(10.0, 6.0)) }];
    map.doors = vec![model::Door { on: on(0, 3.0), cost: 750, kind: DoorKind::Bought, joins: None, gate: false }];
    let graph = generated(&map);
    assert_eq!(graph.problems, []);
    assert_eq!(graph.joins, []);
    let drops: Vec<_> = graph.edges.iter().filter(|edge| graph.nodes[edge.from].zone == Some(B) && graph.nodes[edge.to].zone == Some(A) && !matches!(edge.gate, Gate::Door(..))).collect();
    assert!(!drops.is_empty() && drops.iter().all(|edge| edge.gate == Gate::DoorDrop(B, A)), "{drops:?}");
    // With no Door between them it is a plain drop, which joins them.
    map.doors.clear();
    map.walls[0] = Wall { base: [1.2; 2], ..wall(v(10.0, -1.0), v(10.0, 6.0)) };
    let graph = generated(&map);
    assert!(graph.edges.iter().all(|edge| !matches!(edge.gate, Gate::DoorDrop(..))));
}

#[test]
fn a_narrow_way_off_the_grid_is_still_found() {
    // Two halves joined by a passage 1.1 m wide in an awkward place.
    let mut map = map_of(vec![room(v(0.0, 0.0), v(16.0, 12.0), 0.0)]);
    map.walls = vec![wall(v(8.0, -1.0), v(8.0, 1.35)), wall(v(8.0, 2.45), v(8.0, 13.0))];
    let graph = nav(generated(&map));
    assert!(route(&graph, Vec3::new(2.0, 0.0, 9.0), Vec3::new(14.0, 0.0, 9.0), &[]).is_some());
    none_pass(&graph, v(7.8, 2.45), v(8.2, 12.0));
}

#[test]
fn an_area_no_zombie_can_reach_is_left_out_and_listed() {
    let graph = generated(&two_rooms_apart());
    assert_eq!(graph.unreached, [B]);
    assert!(graph.nodes.iter().all(|node| node.zone == Some(A)));
}

fn edge_between(graph: &PathGraph, a: Vec3, b: Vec3) -> Option<Gate> {
    graph
        .edges
        .iter()
        .find(|edge| {
            let (from, to) = (graph.nodes[edge.from].at, graph.nodes[edge.to].at);
            (from.distance(a) < 0.01 && to.distance(b) < 0.01) || (from.distance(b) < 0.01 && to.distance(a) < 0.01)
        })
        .map(|edge| edge.gate)
}

fn has_node(graph: &PathGraph, at: Vec3) -> bool {
    graph.nodes.iter().any(|node| node.at.distance(at) < 0.01)
}

#[test]
fn pinned_edits_survive_regeneration() {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(20.0, 14.0), 0.0)]);
    let before = generated(&map);
    // An edge and a node the generator makes, to take away.
    let cut = before.edges.iter().find(|e| e.gate == Gate::Open).map(|e| (before.nodes[e.from].at, before.nodes[e.to].at)).expect("an edge");
    let gone = before.nodes.iter().map(|node| node.at).find(|&at| at.distance(cut.0) > 3.0 && at.distance(cut.1) > 3.0).expect("a node");
    let pinned = Vec3::new(7.33, 0.0, 6.11);
    let added = Vec3::new(12.34, 0.0, 9.87);
    // Further apart than the generator ever joins.
    let long = (Vec3::new(1.5, 0.0, 12.5), Vec3::new(18.5, 0.0, 1.5));
    map.nav = NavEdits {
        pinned_nodes: vec![pinned.to_array()],
        added_nodes: vec![added.to_array()],
        removed_nodes: vec![gone.to_array()],
        added_edges: vec![(long.0.to_array(), long.1.to_array())],
        removed_edges: vec![(cut.0.to_array(), cut.1.to_array())],
        ..default()
    };
    let check = |map: &MapFile| {
        let graph = generated(map);
        assert!(has_node(&graph, pinned) && has_node(&graph, added), "the pinned and added nodes");
        assert!(!has_node(&graph, gone), "the removed node");
        assert_eq!(edge_between(&graph, long.0, long.1), Some(Gate::Open), "the added edge");
        assert_eq!(edge_between(&graph, cut.0, cut.1), None, "the removed edge");
        assert_eq!(graph.problems, []);
        // The new nodes are walked to like any other.
        assert!(route(&nav(graph), pinned, added, &[]).is_some());
    };
    check(&map);
    // Change the Map: the graph is generated afresh, and the edits are applied again.
    map.zones[0].floor = Footprint::rect(v(0.0, 0.0), v(20.0, 14.0), 0.0);
    map.zones.push(room(v(20.0, 0.0), v(26.0, 14.0), 0.0));
    map.walls = vec![wall(v(20.0, 0.0), v(20.0, 8.0))];
    check(&map);
    // And they are saved in the Map File.
    let text = ron::to_string(&map).unwrap();
    assert_eq!(ron::from_str::<MapFile>(&text).unwrap().nav, map.nav);
}

#[test]
fn a_pinned_node_outlives_what_would_prune_it() {
    let mut map = two_rooms_apart();
    let shut_in = Vec3::new(15.0, 0.0, 5.0);
    map.nav.pinned_nodes = vec![shut_in.to_array()];
    assert!(has_node(&generated(&map), shut_in));
}

#[test]
fn an_edit_through_a_door_is_gated_by_it() {
    let mut map = two_rooms_apart();
    map.doors = vec![model::Door { on: on(0, 4.0), cost: 750, kind: DoorKind::Bought, joins: None, gate: false }];
    // The Door is 4 m along a Wall that starts at z = -1.
    let (a, b) = (Vec3::new(7.0, 0.0, 3.0), Vec3::new(13.0, 0.0, 3.0));
    map.nav.added_edges = vec![(a.to_array(), b.to_array())];
    assert!(matches!(edge_between(&generated(&map), a, b), Some(Gate::Door(x, y)) if (x.min(y), x.max(y)) == (A, B)));
}

#[test]
fn an_added_edge_no_zombie_could_walk_is_kept_and_listed() {
    let mut map = two_rooms_apart();
    let (a, b) = (Vec3::new(7.0, 0.0, 6.0), Vec3::new(13.0, 0.0, 6.0));
    map.nav.added_edges = vec![(a.to_array(), b.to_array())];
    let graph = generated(&map);
    assert_eq!(edge_between(&graph, a, b), Some(Gate::Open));
    assert_eq!(graph.problems, [PathProblem::BlockedEdit(0)]);
}

#[test]
fn a_map_file_generates_the_same_graph_every_time() {
    let mut map = two_rooms();
    map.openings = vec![Opening { on: on(0, 5.0), width: 2.0, height: None }];
    map.zones[1].raised = vec![Footprint::rect(v(16.0, 2.0), v(20.0, 8.0), 1.0)];
    assert_eq!(format!("{:?}", generated(&map)), format!("{:?}", generated(&map)));
}

#[test]
fn a_map_file_with_nonsense_in_it_generates_without_panicking() {
    let mut map = two_rooms();
    map.zones[0].floor.vertices.push([f32::NAN, 0.0, 0.0]);
    map.zones[0].floor.triangles.push([4, 9, 1]);
    map.props = vec![Prop { model: "x".into(), at: model::Placement { at: [f32::INFINITY, 0.0, 0.0], yaw: f32::NAN }, scale: -3.0, collider: Some("box".into()), size: Some([f32::NAN; 3]) }];
    map.nav.added_nodes = vec![[f32::NAN; 3]];
    map.nav.added_edges = vec![([f32::NAN; 3], [1.0, 0.0, 1.0])];
    map.nav.removed_edges = vec![([f32::INFINITY; 3], [1.0, 0.0, 1.0])];
    generated(&map);
    // And a Map with nothing at all.
    assert!(generated(&map_of(Vec::new())).nodes.is_empty());
}

#[test]
fn a_huge_footprint_is_bounded() {
    let map = map_of(vec![room(v(-9000.0, -9000.0), v(9000.0, 9000.0), 0.0)]);
    let graph = generated(&map);
    assert!(graph.nodes.len() <= MOST_NODES);
    assert_eq!(graph.problems, [PathProblem::TooBig]);
}

/// A custom model of a 6 x 0.5 m plank turned 45 degrees about Y, solid as `collider`, in a room.
fn plank(collider: &str) -> MapFile {
    let mut map = map_of(vec![room(v(0.0, 0.0), v(16.0, 16.0), 0.0)]);
    let hash = "a".repeat(64);
    map.assets = vec![AssetRef { hash: hash.clone(), kind: AssetKind::Model, ext: "glb".into() }];
    map.props = vec![Prop { model: hash, at: model::Placement { at: [8.0, 0.0, 8.0], yaw: std::f32::consts::FRAC_PI_4 }, scale: 1.0, collider: Some(collider.into()), size: Some([6.0, 1.0, 0.5]) }];
    map
}

#[test]
fn a_custom_hull_at_a_slant_steers_by_the_turned_box_not_a_world_axes_one() {
    // The plank runs from (8 - 2.1, 8 + 2.1) to (8 + 2.1, 8 - 2.1); the corner of its world-axes box
    // at (9.4, 9.4) is empty ground a Zombie can walk.
    let (corner_min, corner_max) = (v(9.2, 9.2), v(9.6, 9.6));
    let graph = nav(generated(&plank("hull")));
    none_pass(&graph, v(7.8, 7.8), v(8.2, 8.2));
    assert!(graph.edges.iter().any(|edge| passes(graph.nodes[edge.from].at, graph.nodes[edge.to].at, corner_min, corner_max, 0.0)), "the corner is walked");
    // A box collider is the world-axes box round the turned model, as the physics has it.
    let graph = nav(generated(&plank("box")));
    none_pass(&graph, corner_min, corner_max);
}

#[test]
fn a_built_in_prop_off_the_quarters_steers_by_its_turned_box() {
    let plank = |yaw: f32| {
        let mut map = map_of(vec![room(v(0.0, 0.0), v(16.0, 16.0), 0.0)]);
        map.props = vec![Prop { model: "Crate".into(), at: model::Placement { at: [8.0, 0.0, 8.0], yaw }, scale: 1.0, collider: Some("box".into()), size: Some([6.0, 1.0, 0.5]) }];
        nav(generated(&map))
    };
    // A 6 x 0.5 m plank turned 0.6 radians: its far end is up the way it points, off to one side of where the
    // unturned one reaches, and the ground it would cover unturned is empty.
    let (sin, cos) = (0.6_f32.sin(), 0.6_f32.cos());
    let end = v(8.0 + 2.5 * cos, 8.0 - 2.5 * sin);
    let (end_min, end_max) = (end - v(0.05, 0.05), end + v(0.05, 0.05));
    let (flat_min, flat_max) = (v(10.4, 7.9), v(10.6, 8.1));
    let walked = |graph: &NavGraph, min: Vec2, max: Vec2| graph.edges.iter().any(|edge| passes(graph.nodes[edge.from].at, graph.nodes[edge.to].at, min, max, 0.0));
    let (slant, flat) = (plank(0.6), plank(0.0));
    none_pass(&slant, end_min, end_max);
    assert!(walked(&flat, end_min, end_max), "the unturned plank leaves its turned end empty");
    none_pass(&flat, flat_min, flat_max);
    // A quarter turn is the box as the file gives it, square to the world.
    none_pass(&plank(std::f32::consts::FRAC_PI_2), flat_min, flat_max);
}

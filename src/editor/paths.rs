//! Editing the path-node graph: the generator makes it, and the Map File keeps the hand edits to it
//! (`NavEdits`), which name nodes and edges by where they are. These add, pin and take away nodes
//! and edges, and say which node or edge a click at a ray means. No window needed.

use bevy::prelude::*;

use crate::storage::map_file::model::{MapFile, Xyz};

/// How near a spot a node has to be to be the one an edit means: as the generator reckons it.
pub const SAME: f32 = 0.5;
/// How near a ray has to pass to a node or an edge to pick it, in metres.
pub const REACH: f32 = 0.45;

/// What a click does to the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Fixes a generated node where it is, so regenerating never moves or drops it.
    Pin,
    /// A new node on the floor, joined to what it can walk to.
    AddNode,
    DeleteNode,
    /// Two clicks, on two nodes.
    AddEdge,
    DeleteEdge,
}

impl Tool {
    pub const ALL: [Tool; 5] = [Tool::Pin, Tool::AddNode, Tool::DeleteNode, Tool::AddEdge, Tool::DeleteEdge];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Pin => "Pin a node",
            Tool::AddNode => "Add a node",
            Tool::DeleteNode => "Delete a node",
            Tool::AddEdge => "Add an edge",
            Tool::DeleteEdge => "Delete an edge",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Tool::Pin => "Click a node to pin it.",
            Tool::AddNode => "Click the floor to add a node.",
            Tool::DeleteNode => "Click a node to delete it, and its edges.",
            Tool::AddEdge => "Click two nodes to join them.",
            Tool::DeleteEdge => "Click an edge to delete it.",
        }
    }
}

/// The graph as the generator last made it, for drawing and picking: where each node stands and
/// which pairs are joined.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    pub nodes: Vec<Vec3>,
    pub edges: Vec<(usize, usize)>,
}

fn rounded(at: Vec3) -> Xyz {
    at.to_array().map(super::ops::tidy)
}

fn near(a: Xyz, b: Vec3) -> bool {
    Vec3::from(a).distance(b) <= SAME
}

/// Pins the node at `at`.
pub fn pin(map: &mut MapFile, at: Vec3) -> Result<(), String> {
    if map.nav.pinned_nodes.iter().any(|&p| near(p, at)) {
        return Err("that node is already pinned".into());
    }
    map.nav.removed_nodes.retain(|&removed| !near(removed, at));
    map.nav.pinned_nodes.push(rounded(at));
    Ok(())
}

/// Adds a node at `at`.
pub fn add_node(map: &mut MapFile, at: Vec3) -> Result<(), String> {
    if map.nav.added_nodes.iter().chain(&map.nav.pinned_nodes).any(|&p| near(p, at)) {
        return Err("there is a node there already".into());
    }
    map.nav.removed_nodes.retain(|&removed| !near(removed, at));
    map.nav.added_nodes.push(rounded(at));
    Ok(())
}

fn joins(edge: &(Xyz, Xyz), a: Vec3, b: Vec3) -> bool {
    (near(edge.0, a) && near(edge.1, b)) || (near(edge.0, b) && near(edge.1, a))
}

/// Takes the node at `at` away, and its edges. One that was added by hand just goes; a generated
/// one is said to be removed, so regenerating leaves it out.
pub fn delete_node(map: &mut MapFile, at: Vec3) -> Result<(), String> {
    let nav = &mut map.nav;
    nav.added_edges.retain(|edge| !(near(edge.0, at) || near(edge.1, at)));
    let before = nav.added_nodes.len();
    nav.added_nodes.retain(|&p| !near(p, at));
    let was_added = nav.added_nodes.len() != before;
    nav.pinned_nodes.retain(|&p| !near(p, at));
    if was_added {
        return Ok(());
    }
    if nav.removed_nodes.iter().any(|&p| near(p, at)) {
        return Err("that node is already deleted".into());
    }
    nav.removed_nodes.push(rounded(at));
    Ok(())
}

/// Joins the nodes at `a` and `b`.
pub fn add_edge(map: &mut MapFile, a: Vec3, b: Vec3) -> Result<(), String> {
    if a.distance(b) <= SAME {
        return Err("an edge joins two different nodes: click another node".into());
    }
    if map.nav.added_edges.iter().any(|edge| joins(edge, a, b)) {
        return Err("those two nodes are joined by hand already".into());
    }
    map.nav.removed_edges.retain(|edge| !joins(edge, a, b));
    map.nav.added_edges.push((rounded(a), rounded(b)));
    Ok(())
}

/// Takes away the edge between `a` and `b`: a hand-made one just goes, a generated one is said to
/// be removed.
pub fn delete_edge(map: &mut MapFile, a: Vec3, b: Vec3) -> Result<(), String> {
    let before = map.nav.added_edges.len();
    map.nav.added_edges.retain(|edge| !joins(edge, a, b));
    if map.nav.added_edges.len() != before {
        return Ok(());
    }
    if map.nav.removed_edges.iter().any(|edge| joins(edge, a, b)) {
        return Err("that edge is already deleted".into());
    }
    map.nav.removed_edges.push((rounded(a), rounded(b)));
    Ok(())
}

/// How far a ray passes from a point.
pub fn ray_to_point(origin: Vec3, direction: Vec3, point: Vec3) -> f32 {
    let along = (point - origin).dot(direction).max(0.0);
    point.distance(origin + direction * along)
}

/// The node (by place in `nodes`) a ray passes nearest, if it passes within `REACH`.
pub fn pick_node(nodes: &[Vec3], origin: Vec3, direction: Vec3) -> Option<usize> {
    // A node is picked at the knee, where it is drawn.
    nodes
        .iter()
        .enumerate()
        .map(|(i, &at)| (i, ray_to_point(origin, direction, at + Vec3::Y * 0.15)))
        .filter(|&(_, off)| off <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The edge (by place in `shown.edges`) a ray passes nearest.
pub fn pick_edge(shown: &Shown, origin: Vec3, direction: Vec3) -> Option<usize> {
    const STEPS: usize = 24;
    shown
        .edges
        .iter()
        .enumerate()
        .filter_map(|(i, &(a, b))| {
            let (a, b) = (*shown.nodes.get(a)?, *shown.nodes.get(b)?);
            let off = (0..=STEPS).map(|s| ray_to_point(origin, direction, a.lerp(b, s as f32 / STEPS as f32) + Vec3::Y * 0.15)).fold(f32::INFINITY, f32::min);
            Some((i, off))
        })
        .filter(|&(_, off)| off <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::geometry::Geometry;
    use crate::maps::geometry::paths::{self, Scene};
    use uuid::Uuid;

    fn blank() -> MapFile {
        MapFile::new(Uuid::nil(), "Ada", "Paths")
    }

    #[test]
    fn nodes_and_edges_are_pinned_added_and_taken_away_by_where_they_are() {
        let mut map = blank();
        let (a, b) = (Vec3::new(1.0, 0.0, 1.0), Vec3::new(4.0, 0.0, 1.0));
        pin(&mut map, a).unwrap();
        assert!(pin(&mut map, a + Vec3::X * 0.2).unwrap_err().contains("already pinned"));
        add_node(&mut map, b).unwrap();
        assert!(add_node(&mut map, b).is_err() && add_node(&mut map, a).is_err());
        add_edge(&mut map, a, b).unwrap();
        assert!(add_edge(&mut map, b, a).unwrap_err().contains("already"));
        assert!(add_edge(&mut map, a, a + Vec3::X * 0.1).is_err());
        assert_eq!(map.nav.added_edges, vec![([1.0, 0.0, 1.0], [4.0, 0.0, 1.0])]);

        // A hand-made edge just goes; a generated one is said to be removed, once.
        delete_edge(&mut map, b, a).unwrap();
        assert!(map.nav.added_edges.is_empty() && map.nav.removed_edges.is_empty());
        delete_edge(&mut map, a, b).unwrap();
        assert_eq!(map.nav.removed_edges.len(), 1);
        assert!(delete_edge(&mut map, a, b).is_err());
        // Joining them again undoes that.
        add_edge(&mut map, a, b).unwrap();
        assert!(map.nav.removed_edges.is_empty());

        // An added node goes with its edges; a pinned (generated) one is removed.
        delete_node(&mut map, b).unwrap();
        assert!(map.nav.added_nodes.is_empty() && map.nav.added_edges.is_empty() && map.nav.removed_nodes.is_empty());
        delete_node(&mut map, a).unwrap();
        assert!(map.nav.pinned_nodes.is_empty());
        assert_eq!(map.nav.removed_nodes, vec![[1.0, 0.0, 1.0]]);
        assert!(delete_node(&mut map, a).is_err());
        // Pinning a removed node brings it back.
        pin(&mut map, a).unwrap();
        assert!(map.nav.removed_nodes.is_empty());
    }

    #[test]
    fn a_ray_picks_the_node_or_edge_it_passes_nearest() {
        let shown = Shown { nodes: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 4.0)], edges: vec![(0, 1), (1, 2)] };
        let down = |at: Vec3| (at + Vec3::Y * 5.0, Vec3::NEG_Y);
        let (o, d) = down(Vec3::new(4.1, 0.0, 0.1));
        assert_eq!(pick_node(&shown.nodes, o, d), Some(1));
        let (o, d) = down(Vec3::new(2.0, 0.0, 2.0));
        assert_eq!(pick_node(&shown.nodes, o, d), None);
        let (o, d) = down(Vec3::new(2.0, 0.0, 0.2));
        assert_eq!(pick_edge(&shown, o, d), Some(0));
        let (o, d) = down(Vec3::new(4.2, 0.0, 2.0));
        assert_eq!(pick_edge(&shown, o, d), Some(1));
        let (o, d) = down(Vec3::new(1.0, 0.0, 3.0));
        assert_eq!(pick_edge(&shown, o, d), None);
    }

    #[test]
    fn what_is_added_by_hand_is_in_the_generated_graph_and_what_is_deleted_is_not() {
        let mut map = super::super::cuts::tests::rooms();
        let graph = |map: &MapFile| {
            let geometry = Geometry::new(map);
            let (scene, unsized_props) = Scene::new(map, &geometry);
            assert!(unsized_props.is_empty());
            paths::generate_over(&scene, map, &geometry, Vec::new())
        };
        let plain = graph(&map);
        let spot = Vec3::new(-6.0, 0.0, 2.0);
        add_node(&mut map, spot).unwrap();
        let more = graph(&map);
        assert!(more.nodes.iter().any(|node| node.at.distance(spot) < 0.1));
        assert!(more.nodes.len() > plain.nodes.len());
        // Deleting a generated node takes it and its edges out of the graph.
        let gone = plain.nodes[plain.nodes.len() / 2].at;
        delete_node(&mut map, gone).unwrap();
        let fewer = graph(&map);
        assert!(fewer.nodes.iter().all(|node| node.at.distance(gone) > 0.3 || node.at.distance(spot) < 0.1));
    }
}

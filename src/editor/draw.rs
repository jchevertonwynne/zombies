//! Drawing in the editor: a Footprint is clicked out corner by corner and split into triangles,
//! and a stroke of clicks makes a chain of joined Walls. Plain arithmetic on the `MapFile`, so it is
//! tested without a window; `tools` feeds it the clicks and `panels` the buttons.

use bevy::prelude::*;

use crate::maps::geometry::Geometry;
use crate::maps::geometry::footprint::LIMIT;
use crate::storage::map_file::model::{Footprint, Ground, MapFile, Wall, Zone};
use crate::tuning::MAP_MOST_ZONES;

use super::item::{Item, Part};
use super::ops::tidy;

/// How tall a drawn Wall is, and how tall a new Zone's volume.
pub const WALL_HEIGHT: f32 = 4.0;
/// How thick a drawn Wall is.
pub const WALL_THICKNESS: f32 = 0.4;
/// The shortest a drawn Wall may be.
const LEAST_WALL: f32 = 0.05;
/// How near the first corner a click has to be to close the shape.
pub const CLOSE: f32 = 0.6;
/// The most corners one shape may have.
pub const MOST_CORNERS: usize = 256;
/// Corners closer together than this are one, and a corner this near straight is not a corner.
const FLAT: f32 = 1e-3;

/// Twice the area of the polygon, positive when it runs anticlockwise on a plan with x east and z
/// north (so clockwise as the game's plan, with z south, is drawn: only the sign's meaning moves).
fn double_area(points: &[Vec2]) -> f32 {
    (0..points.len()).map(|i| points[i].perp_dot(points[(i + 1) % points.len()])).sum()
}

/// Whether the segments `a..b` and `c..d` touch anywhere.
fn touch(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |from: Vec2, to: Vec2, p: Vec2| (to - from).perp_dot(p - from);
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    if ((d1 > FLAT && d2 < -FLAT) || (d1 < -FLAT && d2 > FLAT)) && ((d3 > FLAT && d4 < -FLAT) || (d3 < -FLAT && d4 > FLAT)) {
        return true;
    }
    // An end lying on the other segment.
    let on = |from: Vec2, to: Vec2, p: Vec2| {
        side(from, to, p).abs() <= FLAT * from.distance(to).max(1.0) && (p - from).dot(to - from) >= -FLAT && (p - to).dot(from - to) >= -FLAT
    };
    on(c, d, a) || on(c, d, b) || on(a, b, c) || on(a, b, d)
}

/// The corners with repeats and straight-through ones taken out: the ones the shape turns at.
fn corners(points: &[Vec2]) -> Vec<Vec2> {
    let mut kept: Vec<Vec2> = Vec::new();
    for &point in points {
        if kept.last().is_none_or(|last| last.distance(point) > FLAT) {
            kept.push(point);
        }
    }
    while kept.len() > 1 && kept[0].distance(kept[kept.len() - 1]) <= FLAT {
        kept.pop();
    }
    loop {
        let n = kept.len();
        if n < 3 {
            return kept;
        }
        let straight = (0..n).find(|&i| {
            let (a, b, c) = (kept[(i + n - 1) % n], kept[i], kept[(i + 1) % n]);
            (b - a).perp_dot(c - b).abs() <= FLAT * (b - a).length().max(1.0) * (c - b).length().max(1.0) && (b - a).dot(c - b) > 0.0
        });
        match straight {
            Some(i) => {
                kept.remove(i);
            }
            None => return kept,
        }
    }
}

/// Splits a polygon (its corners in order round it, either way round) into triangles: the corners it
/// really has, and three indices into them for each triangle. It says why if it can't: too few
/// corners, sides that cross, or no area.
pub fn triangulate(points: &[Vec2]) -> Result<(Vec<Vec2>, Vec<[u32; 3]>), String> {
    if points.iter().any(|p| !p.is_finite() || p.abs().max_element() > LIMIT) {
        return Err("a corner is further out than a Map can reach".into());
    }
    let corners = corners(points);
    let n = corners.len();
    if n < 3 {
        return Err("a shape needs at least three corners that aren't in a straight line".into());
    }
    if n > MOST_CORNERS {
        return Err(format!("a shape has at most {MOST_CORNERS} corners"));
    }
    for i in 0..n {
        for j in i + 1..n {
            // Sides that share a corner touch there, and only there.
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if touch(corners[i], corners[(i + 1) % n], corners[j], corners[(j + 1) % n]) {
                return Err(format!("its sides cross, between corners {} and {}: draw the outline without crossing itself", i + 1, j + 1));
            }
        }
    }
    let area = double_area(&corners);
    if area.abs() < FLAT {
        return Err("it covers no ground".into());
    }
    let turns = area.signum();
    let mut left: Vec<usize> = (0..n).collect();
    let mut triangles = Vec::new();
    while left.len() > 3 {
        let m = left.len();
        let ear = (0..m).find(|&k| {
            let (a, b, c) = (left[(k + m - 1) % m], left[k], left[(k + 1) % m]);
            let (pa, pb, pc) = (corners[a], corners[b], corners[c]);
            if (pb - pa).perp_dot(pc - pb) * turns <= FLAT {
                return false;
            }
            let inside = |p: Vec2| {
                let s = |from: Vec2, to: Vec2| (to - from).perp_dot(p - from) * turns;
                s(pa, pb) >= -FLAT && s(pb, pc) >= -FLAT && s(pc, pa) >= -FLAT
            };
            !left.iter().filter(|&&v| v != a && v != b && v != c).any(|&v| inside(corners[v]))
        });
        let Some(k) = ear else {
            return Err("couldn't split it into triangles: draw it again with its sides clear of one another".into());
        };
        triangles.push([left[(k + m - 1) % m] as u32, left[k] as u32, left[(k + 1) % m] as u32]);
        left.remove(k);
    }
    triangles.push([left[0] as u32, left[1] as u32, left[2] as u32]);
    Ok((corners, triangles))
}

/// The Footprint of a polygon at the height `y`.
pub fn footprint(points: &[Vec2], y: f32) -> Result<Footprint, String> {
    let (corners, triangles) = triangulate(points)?;
    Ok(Footprint { vertices: corners.iter().map(|c| [tidy(c.x), tidy(c.y), tidy(y)]).collect(), triangles })
}

/// What a sketch becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A new Zone, the outline its floor.
    Zone,
    /// Ground outside every Zone.
    Ground,
    /// An Infill in the Zone the first corner is in.
    Infill,
    /// A Raised Floor in the Zone the first corner is in.
    Raised,
    /// A chain of joined Walls.
    Walls,
}

impl Shape {
    pub const ALL: [Shape; 5] = [Shape::Zone, Shape::Ground, Shape::Infill, Shape::Raised, Shape::Walls];

    pub fn label(self) -> &'static str {
        match self {
            Shape::Zone => "Zone floor",
            Shape::Ground => "Ground",
            Shape::Infill => "Infill",
            Shape::Raised => "Raised Floor",
            Shape::Walls => "Walls",
        }
    }

    /// Whether the clicks outline a shape, rather than lay a stroke.
    pub fn is_area(self) -> bool {
        self != Shape::Walls
    }
}

/// Corners clicked so far, for something not yet in the Map.
#[derive(Debug, Clone, PartialEq)]
pub struct Sketch {
    pub shape: Shape,
    pub points: Vec<Vec2>,
    /// The height it is drawn at: the floor of a shape, the base of a Wall.
    pub level: f32,
    /// For Walls: whether the stroke closes back on its first corner.
    pub closed: bool,
}

impl Sketch {
    pub fn new(shape: Shape, level: f32) -> Self {
        Self { shape, points: Vec::new(), level, closed: false }
    }

    /// Adds a corner. A click on the first one of a shape of three or more closes it, which says
    /// `true` (it is ready to finish); one on the last one is no new corner.
    pub fn click(&mut self, at: Vec2) -> bool {
        if self.points.len() >= 3 && self.points[0].distance(at) <= CLOSE {
            self.closed = true;
            return true;
        }
        if self.points.last().is_some_and(|last| last.distance(at) < FLAT) || self.points.len() >= MOST_CORNERS {
            return false;
        }
        self.points.push(at);
        false
    }

    /// Takes the last corner back.
    pub fn back(&mut self) {
        self.closed = false;
        self.points.pop();
    }

    /// Puts what was drawn in the Map and says what it made (the first of the Walls of a stroke).
    pub fn finish(&self, map: &mut MapFile, geometry: &Geometry) -> Result<Item, String> {
        match self.shape {
            Shape::Walls => chain(map, &self.points, self.closed, self.level).map(Item::Wall),
            shape => area(map, geometry, shape, &self.points, self.level),
        }
    }
}

/// Lays Walls along `points`, each from where the one before ended, and one more back to the start
/// for a `closed` stroke. Says where the first is. Nothing is added unless all can be.
pub fn chain(map: &mut MapFile, points: &[Vec2], closed: bool, base: f32) -> Result<usize, String> {
    let mut points: Vec<Vec2> = points.to_vec();
    if closed && points.len() >= 3 {
        points.push(points[0]);
    }
    if points.len() < 2 {
        return Err("a Wall needs two clicks: where it starts and where it ends".into());
    }
    let mut walls = Vec::new();
    for (i, pair) in points.windows(2).enumerate() {
        let (from, to) = (pair[0], pair[1]);
        if from.abs().max_element() > LIMIT || to.abs().max_element() > LIMIT {
            return Err("a Wall can't go further out than a Map can reach".into());
        }
        if from.distance(to) < LEAST_WALL {
            return Err(format!("Wall {} would be shorter than {LEAST_WALL} m: click further from the last corner", i + 1));
        }
        walls.push(Wall {
            from: from.to_array().map(tidy),
            to: to.to_array().map(tidy),
            base: [tidy(base); 2],
            height: WALL_HEIGHT,
            thickness: WALL_THICKNESS,
            ..default()
        });
    }
    let first = map.walls.len();
    map.walls.extend(walls);
    Ok(first)
}

fn area(map: &mut MapFile, geometry: &Geometry, shape: Shape, points: &[Vec2], level: f32) -> Result<Item, String> {
    let floor = footprint(points, level)?;
    let middle = floor.centre().unwrap_or(Vec3::new(points[0].x, level, points[0].y));
    match shape {
        Shape::Ground => {
            map.ground.push(Ground { footprint: floor, material: None });
            Ok(Item::Ground(map.ground.len() - 1))
        }
        Shape::Zone => {
            if map.zones.len() >= MAP_MOST_ZONES {
                return Err(format!("a Map has at most {MAP_MOST_ZONES} Zones"));
            }
            if let Some(other) = geometry.zone_at(middle + Vec3::Y * 0.1).and_then(|zone| map.zones.get(usize::from(zone.0))) {
                return Err(format!("it overlaps {}: a Zone is its own ground", other.name));
            }
            let name = (1..).map(|n| format!("Zone {n}")).find(|name| map.zones.iter().all(|zone| zone.name != *name)).expect("some number is free");
            map.zones.push(Zone { name, floor, top: tidy(level + WALL_HEIGHT), ..default() });
            Ok(Item::Zone(map.zones.len() - 1))
        }
        Shape::Infill | Shape::Raised => {
            let inside = Vec3::new(points[0].x, level, points[0].y);
            let zone = geometry.zone_at(inside + Vec3::Y * 0.1).ok_or("start the corners inside a Zone: that is the Zone it goes in")?;
            let z = usize::from(zone.0);
            let (list, part) = if shape == Shape::Infill { (&mut map.zones[z].infills, Part::Infill) } else { (&mut map.zones[z].raised, Part::Raised) };
            list.push(floor);
            Ok(Item::Part(z, part, list.len() - 1))
        }
        Shape::Walls => unreachable!("chained, not outlined"),
    }
}

/// The ground point a click at `at` comes to, on the grid.
pub fn snapped(at: Vec3, grid: f32) -> Vec2 {
    Vec2::new(super::ops::snap(at.x, grid), super::ops::snap(at.z, grid))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, z: f32) -> Vec2 {
        Vec2::new(x, z)
    }

    /// The ground the triangles of a Footprint cover.
    fn covered(footprint: &Footprint) -> f32 {
        footprint.solid_triangles().map(|triangle| crate::maps::geometry::footprint::ground_area(&triangle.0)).sum()
    }

    #[test]
    fn a_polygon_triangulates() {
        // An L: concave, six corners, 12 + 4 = 16 square metres, in four triangles.
        let l = [v(0.0, 0.0), v(4.0, 0.0), v(4.0, 2.0), v(2.0, 2.0), v(2.0, 4.0), v(0.0, 4.0)];
        for points in [l.to_vec(), l.iter().rev().copied().collect::<Vec<_>>()] {
            let made = footprint(&points, 1.5).unwrap();
            assert_eq!(made.triangles.len(), 4);
            assert!((covered(&made) - 12.0).abs() < 1e-3, "{}", covered(&made));
            assert!(made.vertices.iter().all(|vertex| vertex[2] == 1.5));
            // The notch is not floor, and the arms are.
            assert!(made.height_at(v(3.0, 3.0)).is_none());
            assert!(made.height_at(v(3.0, 1.0)).is_some() && made.height_at(v(1.0, 3.0)).is_some());
        }
        // A corner in a straight line is no corner, and a repeated click is one.
        let (kept, triangles) = triangulate(&[v(0.0, 0.0), v(2.0, 0.0), v(2.0, 0.0), v(4.0, 0.0), v(4.0, 3.0), v(0.0, 3.0)]).unwrap();
        assert_eq!((kept.len(), triangles.len()), (4, 2));
        // And what can't be made says why.
        let bow = triangulate(&[v(0.0, 0.0), v(4.0, 4.0), v(4.0, 0.0), v(0.0, 4.0)]).unwrap_err();
        assert!(bow.contains("cross"), "{bow}");
        assert!(triangulate(&[v(0.0, 0.0), v(1.0, 1.0)]).unwrap_err().contains("three corners"));
        assert!(triangulate(&[v(0.0, 0.0), v(1.0, 1.0), v(2.0, 2.0)]).unwrap_err().contains("three corners"));
    }

    #[test]
    fn a_chained_stroke_makes_joined_walls() {
        let mut map = MapFile::new(uuid::Uuid::nil(), "Ada", "Room");
        let points = [v(0.0, 0.0), v(6.0, 0.0), v(6.0, 4.0), v(0.0, 4.0)];
        let first = chain(&mut map, &points, false, 0.0).unwrap();
        assert_eq!((first, map.walls.len()), (0, 3));
        for pair in map.walls.windows(2) {
            assert_eq!(pair[0].to, pair[1].from, "each Wall starts where the last ended");
        }
        // Closed, it comes back round to where it started.
        let closed = chain(&mut map, &points, true, 0.0).unwrap();
        assert_eq!((closed, map.walls.len()), (3, 7));
        let ring = &map.walls[3..];
        assert_eq!((ring[0].from, ring[3].to), ([0.0, 0.0], [0.0, 0.0]));
        assert!(ring.windows(2).all(|pair| pair[0].to == pair[1].from));
        assert!(ring.iter().all(|wall| wall.height == WALL_HEIGHT && wall.thickness == WALL_THICKNESS));
        // One that couldn't be laid leaves nothing behind.
        let before = map.walls.len();
        assert!(chain(&mut map, &[v(0.0, 0.0), v(5.0, 0.0), v(5.0, 0.0)], false, 0.0).unwrap_err().contains("Wall 2"));
        assert!(chain(&mut map, &[v(0.0, 0.0)], false, 0.0).is_err());
        assert_eq!(map.walls.len(), before);
        // As a sketch: the click on the first corner closes it.
        let mut sketch = Sketch::new(Shape::Walls, 0.0);
        for point in &points {
            assert!(!sketch.click(*point));
        }
        assert!(sketch.click(v(0.2, 0.1)) && sketch.closed);
        let geometry = Geometry::new(&map);
        sketch.finish(&mut map, &geometry).unwrap();
        assert_eq!(map.walls.len(), before + 4);
    }

    #[test]
    fn zones_ground_and_parts_are_drawn_where_they_belong() {
        let mut map = MapFile::new(uuid::Uuid::nil(), "Ada", "Rooms");
        let square = |x: f32, z: f32, side: f32| vec![v(x, z), v(x + side, z), v(x + side, z + side), v(x, z + side)];
        let put = |map: &mut MapFile, shape: Shape, points: Vec<Vec2>, level: f32| {
            let mut sketch = Sketch::new(shape, level);
            points.into_iter().for_each(|p| {
                sketch.click(p);
            });
            let geometry = Geometry::new(map);
            sketch.finish(map, &geometry)
        };
        assert_eq!(put(&mut map, Shape::Zone, square(0.0, 0.0, 8.0), 0.0), Ok(Item::Zone(0)));
        assert_eq!(map.zones[0].name, "Zone 1");
        assert_eq!(map.zones[0].top, WALL_HEIGHT);
        assert!(put(&mut map, Shape::Zone, square(2.0, 2.0, 2.0), 0.0).unwrap_err().contains("overlaps Zone 1"));
        assert_eq!(put(&mut map, Shape::Zone, square(8.0, 0.0, 8.0), 0.0), Ok(Item::Zone(1)));
        assert_eq!(put(&mut map, Shape::Infill, square(1.0, 1.0, 1.0), 0.0), Ok(Item::Part(0, Part::Infill, 0)));
        assert_eq!(put(&mut map, Shape::Raised, square(10.0, 1.0, 2.0), 0.4), Ok(Item::Part(1, Part::Raised, 0)));
        assert!(put(&mut map, Shape::Infill, square(30.0, 30.0, 1.0), 0.0).unwrap_err().contains("inside a Zone"));
        assert_eq!(put(&mut map, Shape::Ground, square(20.0, 0.0, 4.0), 0.0), Ok(Item::Ground(0)));
        assert!(put(&mut map, Shape::Ground, vec![v(0.0, 0.0), v(1.0, 0.0)], 0.0).is_err());
    }
}

//! Footprints: triangles on the ground plane, each corner at its own height (ADR 0011), and the
//! questions asked of them.
//!
//! A Map File is untrusted, so a triangle that names a vertex it doesn't have, has a coordinate
//! that isn't a sensible number, or covers no ground is no triangle at all: `triangles` leaves it
//! out and nothing else ever sees it.

use std::collections::BTreeMap;

use bevy::prelude::*;

use crate::storage::map_file::model::Footprint;
use crate::tuning::*;

/// No coordinate of a Map is further from the origin than this.
pub const LIMIT: f32 = 10_000.0;
/// How far outside a triangle a point on the ground plane can be and still count as on its edge.
const EDGE: f32 = 1e-4;
/// The least ground a triangle covers, twice over, in square metres.
const LEAST_AREA: f32 = 1e-6;

/// Whether a number is a coordinate a Map can have.
pub fn sensible(value: f32) -> bool {
    value.is_finite() && value.abs() <= LIMIT
}

/// One triangle of a Footprint, its corners in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle(pub [Vec3; 3]);

/// A corner's place on the ground plane.
pub fn flat(at: Vec3) -> Vec2 {
    Vec2::new(at.x, at.z)
}

impl Triangle {
    /// Twice the ground it covers, signed by which way round its corners run.
    fn double_area(&self) -> f32 {
        let [a, b, c] = self.0.map(flat);
        (b - a).perp_dot(c - a)
    }

    /// How much of each corner the ground point `at` is made of. They add to one, and all are
    /// positive inside the triangle.
    fn weights(&self, at: Vec2) -> [f32; 3] {
        let [a, b, c] = self.0.map(flat);
        let area = self.double_area();
        let u = (b - at).perp_dot(c - at) / area;
        let v = (c - at).perp_dot(a - at) / area;
        [u, v, 1.0 - u - v]
    }

    /// Whether the ground point `at` is in the triangle, edges included.
    pub fn covers(&self, at: Vec2) -> bool {
        let area = self.double_area();
        let corners = self.0.map(flat);
        (0..3).all(|i| {
            let (from, to) = (corners[(i + 1) % 3], corners[(i + 2) % 3]);
            // How far `at` is outside this edge.
            (to - from).perp_dot(at - from) * area.signum() >= -EDGE * (to - from).length()
        })
    }

    /// The height of the triangle's plane over the ground point `at`.
    pub fn height(&self, at: Vec2) -> f32 {
        let weights = self.weights(at);
        (0..3).map(|i| weights[i] * self.0[i].y).sum()
    }

    /// The upward normal of its plane.
    pub fn normal(&self) -> Vec3 {
        let [a, b, c] = self.0;
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
        if normal.y < 0.0 { -normal } else { normal }
    }

    /// Whether the movement step can stand on it: a slope it counts as ground (ADR 0004).
    pub fn walkable(&self) -> bool {
        self.normal().y > PLAYER_GROUND_NORMAL_Y
    }

    /// Its corners' box on the ground plane.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let [a, b, c] = self.0.map(flat);
        (a.min(b).min(c), a.max(b).max(c))
    }

    /// The part of it over the rectangle `min`..`max`, as a polygon's corners in the world.
    pub fn clipped(&self, min: Vec2, max: Vec2) -> Vec<Vec3> {
        let mut polygon = self.0.to_vec();
        for (axis, limit, keep_above) in [(0, min.x, true), (0, max.x, false), (1, min.y, true), (1, max.y, false)] {
            polygon = clip(&polygon, |p| {
                let value = flat(p)[axis];
                if keep_above { value - limit } else { limit - value }
            });
        }
        polygon
    }
}

/// The part of a flat polygon where `side` isn't negative. `side` is linear over the polygon.
pub fn clip(polygon: &[Vec3], side: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    for (i, &from) in polygon.iter().enumerate() {
        let to = polygon[(i + 1) % polygon.len()];
        let (a, b) = (side(from), side(to));
        if a >= 0.0 {
            out.push(from);
        }
        if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
            out.push(from.lerp(to, a / (a - b)));
        }
    }
    out
}

/// The ground a polygon covers, in square metres.
pub fn ground_area(polygon: &[Vec3]) -> f32 {
    let twice: f32 = (0..polygon.len()).map(|i| flat(polygon[i]).perp_dot(flat(polygon[(i + 1) % polygon.len()]))).sum();
    twice.abs() / 2.0
}

impl Footprint {
    /// Its triangles that are triangles.
    pub fn solid_triangles(&self) -> impl Iterator<Item = Triangle> + '_ {
        self.triangles.iter().filter_map(|indices| {
            let corner = |i: u32| {
                let &[x, z, y] = self.vertices.get(i as usize)?;
                (sensible(x) && sensible(y) && sensible(z)).then(|| Vec3::new(x, y, z))
            };
            let triangle = Triangle([corner(indices[0])?, corner(indices[1])?, corner(indices[2])?]);
            (triangle.double_area().abs() > LEAST_AREA).then_some(triangle)
        })
    }

    /// The height of the Footprint over the ground point `at`, the highest where it folds over
    /// itself, or `None` off it.
    pub fn height_at(&self, at: Vec2) -> Option<f32> {
        self.solid_triangles().filter(|triangle| triangle.covers(at)).map(|triangle| triangle.height(at)).reduce(f32::max)
    }

    /// Its lowest corner's height.
    pub fn lowest(&self) -> Option<f32> {
        self.solid_triangles().flat_map(|triangle| triangle.0).map(|corner| corner.y).reduce(f32::min)
    }

    /// The area-weighted middle of it, at its height there.
    pub fn centre(&self) -> Option<Vec3> {
        let (sum, area) = self.solid_triangles().fold((Vec3::ZERO, 0.0), |(sum, total), triangle| {
            let area = ground_area(&triangle.0);
            (sum + triangle.0.iter().sum::<Vec3>() / 3.0 * area, total + area)
        });
        (area > 0.0).then(|| sum / area)
    }

    /// The box `min`..`max` on the ground plane at height `y`: two triangles.
    pub fn rect(min: Vec2, max: Vec2, y: f32) -> Self {
        Self::quad([Vec3::new(min.x, y, min.y), Vec3::new(max.x, y, min.y), Vec3::new(max.x, y, max.y), Vec3::new(min.x, y, max.y)])
    }

    /// Four corners in order round it: two triangles.
    pub fn quad(corners: [Vec3; 4]) -> Self {
        Self { vertices: corners.map(|c| [c.x, c.z, c.y]).to_vec(), triangles: vec![[0, 1, 2], [0, 2, 3]] }
    }

    /// The edges only one triangle has: its rim. Each as the edge's two corners, then the third
    /// corner of the triangle it belongs to, which says which side of the edge is inside.
    pub fn rim(&self) -> Vec<[Vec3; 3]> {
        let mut edges: BTreeMap<(u32, u32), (u32, u32)> = BTreeMap::new();
        for triangle in &self.triangles {
            for i in 0..3 {
                let (a, b, c) = (triangle[i], triangle[(i + 1) % 3], triangle[(i + 2) % 3]);
                edges.entry((a.min(b), a.max(b))).and_modify(|(count, _)| *count += 1).or_insert((1, c));
            }
        }
        let corner = |i: u32| {
            let &[x, z, y] = self.vertices.get(i as usize)?;
            (sensible(x) && sensible(y) && sensible(z)).then(|| Vec3::new(x, y, z))
        };
        edges.into_iter().filter(|&(_, (count, _))| count == 1).filter_map(|((a, b), (_, c))| Some([corner(a)?, corner(b)?, corner(c)?])).collect()
    }
}

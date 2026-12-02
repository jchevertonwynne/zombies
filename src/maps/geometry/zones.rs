//! Which Zone a point is in, on a Map built from Footprints: a point-in-triangle test behind a
//! coarse grid.
//!
//! A Zone's volume is its floor, Sunken areas and wells pushed straight up to its top, and down by
//! `FLOOR_SLACK` so feet standing on the floor are inside. Where two Zones' volumes hold a point
//! (one stacked over another), it is in the one whose floor under it is higher.

use bevy::prelude::*;

use crate::maps::zone::{ZoneId, ZoneSet};
use crate::storage::map_file::model::Zone;

use super::footprint::{Triangle, flat, ground_area, sensible};

/// How far under its floor a Zone's volume reaches, so feet on the floor are inside it.
pub const FLOOR_SLACK: f32 = 0.25;
/// The least a grid cell is across, in metres.
const CELL: f32 = 4.0;
/// The most cells the grid has along either side.
const MOST_CELLS: f32 = 64.0;
/// A triangle over more cells than this is looked at for every point instead of being listed in
/// each, which bounds what a Map File can make the grid hold.
const MOST_CELLS_PER_TRIANGLE: usize = 256;

#[derive(Debug, Clone, Copy)]
struct Part {
    zone: ZoneId,
    triangle: Triangle,
    top: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ZoneIndex {
    parts: Vec<Part>,
    origin: Vec2,
    cell: f32,
    size: (usize, usize),
    cells: Vec<Vec<u32>>,
    everywhere: Vec<u32>,
}

impl ZoneIndex {
    /// The index of `zones`, numbered in order. Only the first 256 can be numbered.
    pub fn new(zones: &[Zone]) -> Self {
        let parts: Vec<Part> = zones
            .iter()
            .take(usize::from(u8::MAX) + 1)
            .enumerate()
            .filter(|(_, zone)| sensible(zone.top))
            .flat_map(|(i, zone)| {
                std::iter::once(&zone.floor)
                    .chain(&zone.sunken)
                    .chain(&zone.wells)
                    .flat_map(|footprint| footprint.solid_triangles())
                    .map(move |triangle| Part { zone: ZoneId(i as u8), triangle, top: zone.top })
            })
            .collect();
        if parts.is_empty() {
            return Self::default();
        }
        let (min, max) = parts.iter().map(|part| part.triangle.bounds()).fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), (a, b)| (lo.min(a), hi.max(b)));
        let cell = ((max - min).max_element() / MOST_CELLS).max(CELL);
        let across = |length: f32| ((length / cell).floor() as usize + 1).min(MOST_CELLS as usize + 1);
        let size = (across(max.x - min.x), across(max.y - min.y));
        let mut index = Self { parts: Vec::new(), origin: min, cell, size, cells: vec![Vec::new(); size.0 * size.1], everywhere: Vec::new() };
        for (n, part) in parts.iter().enumerate() {
            let (a, b) = part.triangle.bounds();
            let (from, to) = (index.cell_of(a - Vec2::splat(0.01)), index.cell_of(b + Vec2::splat(0.01)));
            if (to.0 - from.0 + 1) * (to.1 - from.1 + 1) > MOST_CELLS_PER_TRIANGLE {
                index.everywhere.push(n as u32);
                continue;
            }
            for z in from.1..=to.1 {
                for x in from.0..=to.0 {
                    index.cells[z * size.0 + x].push(n as u32);
                }
            }
        }
        index.parts = parts;
        index
    }

    /// The cell the ground point `at` is in, or the nearest one.
    fn cell_of(&self, at: Vec2) -> (usize, usize) {
        let cell = ((at - self.origin) / self.cell).floor().max(Vec2::ZERO);
        ((cell.x as usize).min(self.size.0 - 1), (cell.y as usize).min(self.size.1 - 1))
    }

    /// The parts that might be over the ground point `at`.
    fn near(&self, at: Vec2) -> impl Iterator<Item = &Part> {
        let cell: &[u32] = if self.cells.is_empty() {
            &[]
        } else {
            let (x, z) = self.cell_of(at);
            &self.cells[z * self.size.0 + x]
        };
        cell.iter().chain(&self.everywhere).map(|&n| &self.parts[n as usize])
    }

    /// The height of `zone`'s floor (or Sunken area, or well) over the ground point `at`, or `None` where
    /// it has none.
    pub fn floor_of(&self, zone: ZoneId, at: Vec2) -> Option<f32> {
        self.near(at).filter(|part| part.zone == zone && part.triangle.covers(at)).map(|part| part.triangle.height(at)).reduce(f32::max)
    }

    /// The Zone `point` is in, or `None` outside every Zone.
    pub fn zone_at(&self, point: Vec3) -> Option<ZoneId> {
        let at = flat(point);
        let mut best: Option<(f32, ZoneId)> = None;
        for part in self.near(at) {
            if !part.triangle.covers(at) {
                continue;
            }
            let floor = part.triangle.height(at);
            if point.y < floor - FLOOR_SLACK || point.y > part.top {
                continue;
            }
            if best.is_none_or(|(height, zone)| floor > height || (floor == height && part.zone < zone)) {
                best = Some((floor, part.zone));
            }
        }
        best.map(|(_, zone)| zone)
    }

    /// Whether the body `min`..`max` is wholly inside `zone`: all the ground it covers is the
    /// Zone's, and it is between the floor's lowest point under it and the top. The Zone's
    /// triangles are taken not to overlap.
    pub fn holds(&self, zone: ZoneId, min: Vec3, max: Vec3) -> bool {
        let (lo, hi) = (flat(min), flat(max));
        let wanted = (hi.x - lo.x) * (hi.y - lo.y);
        let (mut covered, mut lowest) = (0.0, f32::INFINITY);
        for part in self.parts.iter().filter(|part| part.zone == zone) {
            let polygon = part.triangle.clipped(lo, hi);
            let area = ground_area(&polygon);
            if area <= 1e-6 {
                continue;
            }
            if max.y > part.top {
                return false;
            }
            covered += area;
            lowest = polygon.iter().map(|corner| corner.y).fold(lowest, f32::min);
        }
        covered >= wanted - 1e-3 && min.y >= lowest - FLOOR_SLACK
    }

    /// The Zone a Player is in after moving: they change Zone only once their whole body
    /// (`min`..`max`) is inside the new one, as `zone::track_zone` has it.
    pub fn track(&self, current: ZoneId, min: Vec3, max: Vec3) -> ZoneId {
        if self.holds(current, min, max) {
            return current;
        }
        let near: ZoneSet = self.near(flat((min + max) / 2.0)).map(|part| part.zone).collect();
        near.iter().find(|&zone| self.holds(zone, min, max)).unwrap_or(current)
    }
}

//! Notches in a Map File: what a Zone's floors leave open in its box. The Refinery's ground Zones
//! have their stair bays (each bay's floor is `ground`, outside every Zone, at the height of the
//! Zone's floor) and its Tank Walk has the gaps between its catwalks.
//!
//! A Zone's notches are worked out from its floors: the rectangles of its box nothing of it
//! covers. The game keeps them as the Zone's `notches`, so the bay is no part of the Zone. A ground
//! Zone's own floor is laid on under its bays (as the game always laid it), so the `ground`
//! rectangle of a bay in one is not built again.

use bevy::prelude::*;

use crate::maps::map::STOREY;
use crate::storage::map_file::model::{Footprint, MapFile, Zone};

use super::{SAME, bounds, rect};

/// Whether the ground point `at` is in one of the triangles of `parts`.
fn covered(parts: &[&Footprint], at: Vec2) -> bool {
    parts.iter().flat_map(|part| part.solid_triangles()).any(|triangle| {
        let [a, b, c] = triangle.0.map(|corner| Vec2::new(corner.x, corner.z));
        let side = |p: Vec2, q: Vec2| (q - p).perp_dot(at - p);
        let (x, y, z) = (side(a, b), side(b, c), side(c, a));
        (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
    })
}

/// The rectangles of the box `min`..`max` that none of `parts` covers: each row of the grid its
/// corners make, run together, then those that stack.
pub(super) fn uncovered(parts: &[&Footprint], min: Vec2, max: Vec2) -> Vec<(Vec2, Vec2)> {
    let corners: Vec<Vec2> = parts.iter().flat_map(|part| part.solid_triangles()).flat_map(|triangle| triangle.0).map(|corner| Vec2::new(corner.x, corner.z)).chain([min, max]).collect();
    let lines = |pick: fn(Vec2) -> f32| {
        let mut lines: Vec<f32> = corners.iter().map(|&corner| pick(corner)).collect();
        lines.sort_by(f32::total_cmp);
        lines.dedup_by(|a, b| (*a - *b).abs() < SAME);
        lines
    };
    let (xs, zs) = (lines(|corner| corner.x), lines(|corner| corner.y));
    let mut rects: Vec<(Vec2, Vec2)> = Vec::new();
    for row in zs.windows(2) {
        let mut run: Option<(f32, f32)> = None;
        let mut runs = Vec::new();
        for column in xs.windows(2) {
            let middle = Vec2::new((column[0] + column[1]) / 2.0, (row[0] + row[1]) / 2.0);
            if covered(parts, middle) {
                runs.extend(run.take());
            } else {
                run = Some((run.map_or(column[0], |(start, _)| start), column[1]));
            }
        }
        runs.extend(run);
        for (start, end) in runs {
            // Stacks on the rectangle below it if it spans the same x.
            match rects.iter_mut().find(|(low, high)| (low.x - start).abs() < SAME && (high.x - end).abs() < SAME && (high.y - row[0]).abs() < SAME) {
                Some(below) => below.1.y = row[1],
                None => rects.push((Vec2::new(start, row[0]), Vec2::new(end, row[1]))),
            }
        }
    }
    rects
}

/// Whether `zone`'s box has an area that its floors leave open, as a list.
fn zone_notches(zone: &Zone) -> Vec<(Vec2, Vec2)> {
    let parts: Vec<&Footprint> = std::iter::once(&zone.floor).chain(&zone.sunken).chain(&zone.wells).collect();
    let own = zone.bounds.map(|(min, max)| (Vec2::from(min), Vec2::from(max))).or_else(|| bounds(parts.iter().copied()));
    own.map(|(min, max)| uncovered(&parts, min, max)).unwrap_or_default()
}

/// Every place in `map.ground` that is the floor of a stair bay of a ground Zone, which that
/// Zone's floor is laid over.
pub(super) fn bay_floors(map: &MapFile) -> Vec<usize> {
    let mut out = Vec::new();
    for zone in &map.zones {
        let Some(&[_, _, height]) = zone.floor.vertices.first() else { continue };
        if height >= STOREY - SAME {
            continue;
        }
        let notches = zone_notches(zone);
        for (i, ground) in map.ground.iter().enumerate() {
            let Some((low, high, y)) = rect(&ground.footprint) else { continue };
            let inside = notches.iter().any(|&(a, b)| low.x >= a.x - SAME && low.y >= a.y - SAME && high.x <= b.x + SAME && high.y <= b.y + SAME);
            if inside && (y - height).abs() < SAME {
                out.push(i);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

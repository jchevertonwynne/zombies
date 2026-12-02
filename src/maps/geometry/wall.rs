//! Walls: straight segments drawn by hand, and the cuts the windows, Doors and Openings on them
//! make. This is only the arithmetic; `spawn` builds what it works out.

use bevy::prelude::*;

use crate::storage::map_file::model::Wall;
use crate::tuning::*;
use crate::maps::map::{DOOR_HEIGHT, DOOR_WIDTH, WINDOW_WIDTH};

use super::footprint::sensible;

/// The least and most thick a Wall can be.
const THICKNESS: std::ops::RangeInclusive<f32> = 0.05..=10.0;
/// The least a piece of wall is long or tall.
const LEAST: f32 = 0.01;
/// How far a gap can run off the end of its Wall, as one in a corner does into the Wall it meets.
const OVERHANG: f32 = 0.25;

/// A Wall that can be built, with where along it things are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    pub from: Vec2,
    /// Along it, one metre long.
    pub along: Vec2,
    pub length: f32,
    pub base: [f32; 2],
    pub height: f32,
    pub thickness: f32,
}

impl Run {
    /// `None` for a Wall with no length, no height or a number no Map can have.
    pub fn new(wall: &Wall) -> Option<Self> {
        let numbers = [wall.from[0], wall.from[1], wall.to[0], wall.to[1], wall.base[0], wall.base[1], wall.height, wall.thickness];
        if !numbers.into_iter().all(sensible) || !THICKNESS.contains(&wall.thickness) || wall.height < LEAST {
            return None;
        }
        let (from, to) = (Vec2::from(wall.from), Vec2::from(wall.to));
        let length = from.distance(to);
        (length >= LEAST).then(|| Self { from, along: (to - from) / length, length, base: wall.base, height: wall.height, thickness: wall.thickness })
    }

    /// Out of its front face: left of it walking from `from` to `to`, with x east and z south on
    /// a plan seen from above.
    pub fn normal(&self) -> Vec2 {
        Vec2::new(self.along.y, -self.along.x)
    }

    /// The height of its base `at` metres along it.
    pub fn base_at(&self, at: f32) -> f32 {
        self.base[0] + (self.base[1] - self.base[0]) * at / self.length
    }

    /// The ground point `at` metres along it and `off` out of its front face.
    pub fn point(&self, at: f32, off: f32) -> Vec2 {
        self.from + self.along * at + self.normal() * off
    }

    /// The turn that lays the world's x along it.
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(f32::atan2(-self.along.y, self.along.x))
    }
}

/// What is cut into a Wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CutKind {
    /// A window: a Sill is left under the opening.
    Window,
    /// A Door's or an Opening's gap, down to the Wall's base.
    Way,
}

/// A gap in a Wall, from `start` to `end` along it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    pub start: f32,
    pub end: f32,
    pub kind: CutKind,
    /// Its level bottom: the top of a window's Sill, or the lower end of the Wall's base across a
    /// way through.
    pub bottom: f32,
    /// Its level top.
    pub head: f32,
}

impl Cut {
    /// The cut of a `width` wide gap centred `at` metres along `run`; `height` above the base is
    /// its top. `None` if it doesn't fit on the Wall, give or take `OVERHANG`.
    fn new(run: &Run, at: f32, width: f32, height: f32, kind: CutKind) -> Option<Self> {
        if ![at, width, height].into_iter().all(sensible) || width < LEAST || height < LEAST {
            return None;
        }
        let (start, end) = (at - width / 2.0, at + width / 2.0);
        if start < -OVERHANG || end > run.length + OVERHANG {
            return None;
        }
        let ends = [run.base_at(start.max(0.0)), run.base_at(end.min(run.length))];
        // Level, and clear of the base at both ends.
        let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        let bottom = if kind == CutKind::Window { high + WINDOW_SILL_HEIGHT } else { low };
        Some(Self { start, end, kind, bottom, head: high + height })
    }

    pub fn window(run: &Run, at: f32) -> Option<Self> {
        Self::new(run, at, WINDOW_WIDTH, WINDOW_HEIGHT, CutKind::Window)
    }

    pub fn door(run: &Run, at: f32) -> Option<Self> {
        Self::new(run, at, DOOR_WIDTH, DOOR_HEIGHT, CutKind::Way)
    }

    pub fn opening(run: &Run, at: f32, width: f32, height: Option<f32>) -> Option<Self> {
        Self::new(run, at, width, height.unwrap_or(DOOR_HEIGHT), CutKind::Way)
    }

    pub fn width(&self) -> f32 {
        self.end - self.start
    }

    pub fn middle(&self) -> f32 {
        (self.start + self.end) / 2.0
    }

    /// Whether the two share any of the Wall's length.
    pub fn overlaps(&self, other: &Cut) -> bool {
        self.start < other.end - LEAST && other.start < self.end - LEAST
    }
}

/// A solid piece of a Wall from `start` to `end` along it, its bottom and top given at each end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub start: f32,
    pub end: f32,
    pub bottom: [f32; 2],
    pub top: [f32; 2],
}

impl Piece {
    /// Its eight corners: round the bottom, then round the top in the same order.
    pub fn corners(&self, run: &Run) -> [Vec3; 8] {
        let half = run.thickness / 2.0;
        let round = [(self.start, 0, half), (self.end, 1, half), (self.end, 1, -half), (self.start, 0, -half)];
        std::array::from_fn(|i| {
            let (at, end, off) = round[i % 4];
            let ground = run.point(at, off);
            let y = if i < 4 { self.bottom[end] } else { self.top[end] };
            Vec3::new(ground.x, y, ground.y)
        })
    }

    /// Whether its bottom and top are level, so it is a box.
    pub fn level(&self) -> bool {
        (self.bottom[0] - self.bottom[1]).abs() < 1e-4 && (self.top[0] - self.top[1]).abs() < 1e-4
    }
}

/// The solid pieces of `run` left once `cuts`, which don't overlap, are made.
pub fn pieces(run: &Run, cuts: &[Cut]) -> Vec<Piece> {
    let mut sorted = cuts.to_vec();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out = Vec::new();
    // A piece from `start` to `end` between two heights, each a function of the distance along.
    let mut push = |start: f32, end: f32, bottom: &dyn Fn(f32) -> f32, top: &dyn Fn(f32) -> f32| {
        if end - start < LEAST {
            return;
        }
        let bottom = [bottom(start), bottom(end)];
        let top = [top(start).max(bottom[0]), top(end).max(bottom[1])];
        if (top[0] - bottom[0]).max(top[1] - bottom[1]) >= LEAST {
            out.push(Piece { start, end, bottom, top });
        }
    };
    let foot = |at: f32| run.base_at(at);
    let crown = |at: f32| run.base_at(at) + run.height;
    let mut cursor = 0.0;
    for cut in &sorted {
        // The wall over (and under) a gap that runs off an end goes with it.
        let (start, end) = (cut.start, cut.end);
        push(cursor, start, &foot, &crown);
        // The wall over the gap.
        push(start, end, &|at| cut.head.max(foot(at)).min(crown(at)), &crown);
        if cut.kind == CutKind::Window {
            // The Sill under it.
            push(start, end, &foot, &|at| cut.bottom.min(crown(at)));
        }
        cursor = end;
    }
    push(cursor, run.length, &foot, &crown);
    out
}

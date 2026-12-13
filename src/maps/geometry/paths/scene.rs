//! What the path-node generator sees of a Map: the floors a Zombie can walk, everything solid in
//! its way, and the straight walk between two spots judged against both.
//!
//! It is plain arithmetic on the Map File, not a question asked of the physics world, so every
//! machine reading the same file judges every walk alike.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::storage::map_file::model::{Block, Footprint, Machine, MapFile, Prop, Zone};
use crate::tuning::*;

use super::super::footprint::{Triangle, flat, sensible};
use super::super::{Geometry, Piece, Run};

mod pieces;

/// How far apart a line of sight is sampled, and how far round each sample anything solid blocks
/// it: more than half the stride, so nothing slips between two.
const SIGHT_STRIDE: f32 = 0.3;
const SIGHT_WIDTH: f32 = 0.16;
/// How tall a Zombie's body is.
const BODY: f32 = 2.0 * ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH;
/// How far apart a walk is sampled. Less than a body is across, so nothing slips between two.
const STRIDE: f32 = 0.15;
/// How far either side of a walk the floor has to carry on, so no walk skirts a hole.
const SHOULDER: f32 = 0.3;
/// How far past a lip a body has to be to fall off it rather than rest on it.
const CLEAR_OF_LIP: f32 = ZOMBIE_RADIUS + 0.15;
/// The furthest a Zombie is led to drop.
pub const MOST_DROP: f32 = 6.0;
/// How thick a floor's slab is, as `spawn` builds it.
const FLOOR_THICKNESS: f32 = 0.2;
/// How thick the slab under a ramp is, square to its face, as `spawn` builds it.
const RAMP_THICKNESS: f32 = 0.3;
/// How far a floor may be off the height asked for and still be the one meant.
const FLOOR_NEAR: f32 = 0.35;
/// How big a cell of the lookup grid is.
const CELL: f32 = 4.0;
/// Something over more cells than this is looked at for every spot instead of being listed in
/// each, which bounds what a Map File can make the grid hold.
const MOST_CELLS: i64 = 256;

/// A flat or sloped level over the ground plane.
#[derive(Debug, Clone, Copy)]
struct Level {
    origin: Vec2,
    y: f32,
    slope: Vec2,
}

impl Level {
    pub fn flat(y: f32) -> Self {
        Self { origin: Vec2::ZERO, y, slope: Vec2::ZERO }
    }

    /// The plane of `triangle`.
    fn of(triangle: &Triangle) -> Self {
        let normal = triangle.normal();
        let slope = if normal.y > 1e-3 { -Vec2::new(normal.x, normal.z) / normal.y } else { Vec2::ZERO };
        Self { origin: flat(triangle.0[0]), y: triangle.0[0].y, slope }
    }

    /// The level rising from `from` at `run`'s start to `to` at its end.
    fn along(run: &Run, from: f32, to: f32, start: f32, end: f32) -> Self {
        let slope = run.along * ((to - from) / (end - start).max(1e-3));
        Self { origin: run.point(start, 0.0), y: from, slope }
    }

    fn lowered(self, by: f32) -> Self {
        Self { y: self.y - by, ..self }
    }

    pub fn at(&self, p: Vec2) -> f32 {
        self.y + self.slope.dot(p - self.origin)
    }
}

/// A walkable triangle.
#[derive(Debug, Clone, Copy)]
struct Floor {
    triangle: Triangle,
    /// How steeply it climbs, rise over run.
    grade: f32,
}

/// Something solid: a convex shape on the ground plane, between two levels.
#[derive(Debug, Clone)]
struct Solid {
    corners: Vec<Vec2>,
    bottom: Level,
    top: Level,
    /// The Door whose slab this is.
    door: Option<usize>,
}

impl Solid {
    /// `corners` in order round a convex shape, from `bottom` to `top`.
    pub fn new(corners: Vec<Vec2>, bottom: Level, top: Level) -> Self {
        Self { corners, bottom, top, door: None }
    }

    fn bounds(&self) -> (Vec2, Vec2) {
        self.corners.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(lo, hi), &c| (lo.min(c), hi.max(c)))
    }

    /// The nearest point of its shape to `p`.
    fn nearest(&self, p: Vec2) -> Vec2 {
        let n = self.corners.len();
        let side = |i: usize| (self.corners[(i + 1) % n] - self.corners[i]).perp_dot(p - self.corners[i]);
        if (0..n).all(|i| side(i) >= 0.0) || (0..n).all(|i| side(i) <= 0.0) {
            return p;
        }
        (0..n)
            .map(|i| {
                let (a, b) = (self.corners[i], self.corners[(i + 1) % n]);
                let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                a + (b - a) * t
            })
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
            .unwrap_or(p)
    }
}

/// Things looked up by where they are on the ground plane.
#[derive(Debug, Default)]
struct Grid {
    cells: HashMap<(i32, i32), Vec<u32>>,
    everywhere: Vec<u32>,
}

fn cell(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

impl Grid {
    fn add(&mut self, index: usize, (lo, hi): (Vec2, Vec2)) {
        // A margin, so a body near a thing finds it.
        let (a, b) = (cell(lo - Vec2::ONE), cell(hi + Vec2::ONE));
        if i64::from(b.0 - a.0 + 1) * i64::from(b.1 - a.1 + 1) > MOST_CELLS {
            self.everywhere.push(index as u32);
            return;
        }
        for x in a.0..=b.0 {
            for z in a.1..=b.1 {
                self.cells.entry((x, z)).or_default().push(index as u32);
            }
        }
    }

    fn near(&self, p: Vec2) -> impl Iterator<Item = usize> + '_ {
        self.cells.get(&cell(p)).into_iter().flatten().chain(&self.everywhere).map(|&i| i as usize)
    }
}

/// How a walk is judged.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// How far everything solid has to stay from the walk's line.
    pub clear: f32,
    /// Whether the floor may fall by more than a step, once.
    pub drop: bool,
    /// How far past a drop's Ledge the walk has to carry on, if the Ledge is low enough to be
    /// swung down from. Off a higher one it has only to carry a body clear of the lip.
    pub landing: f32,
    /// The Door taken to be open.
    pub door: Option<usize>,
}

impl Rules {
    pub fn walk(clear: f32) -> Self {
        Self { clear, drop: false, landing: 0.0, door: None }
    }
}

#[derive(Debug, Default)]
pub struct Scene {
    floors: Vec<Floor>,
    solids: Vec<Solid>,
    floor_grid: Grid,
    solid_grid: Grid,
}

impl Scene {
    /// Adds a walkable floor.
    fn floor(&mut self, footprint: &Footprint) {
        for triangle in footprint.solid_triangles().filter(Triangle::walkable) {
            let level = Level::of(&triangle);
            self.floor_grid.add(self.floors.len(), triangle.bounds());
            self.floors.push(Floor { triangle, grade: level.slope.length() });
        }
    }

    fn solid(&mut self, solid: Solid) {
        if solid.corners.len() < 3 || !solid.corners.iter().all(|c| sensible(c.x) && sensible(c.y)) {
            return;
        }
        self.solid_grid.add(self.solids.len(), solid.bounds());
        self.solids.push(solid);
    }

    /// `footprint`, solid from `bottom` under each triangle to `top` over it.
    fn slab(&mut self, footprint: &Footprint, levels: impl Fn(Level) -> (Level, Level)) {
        for triangle in footprint.solid_triangles() {
            let level = Level::of(&triangle);
            let (bottom, top) = levels(level);
            self.solid(Solid::new(triangle.0.map(flat).to_vec(), bottom, top));
        }
    }

    fn zone(&mut self, zone: &Zone) {
        let own = zone.floor.lowest().unwrap_or(0.0);
        let deepest = zone.sunken.iter().filter_map(Footprint::lowest).map(|low| own - low).fold(0.0, f32::max);
        self.floor(&zone.floor);
        self.slab(&zone.floor, |top| (top.lowered(FLOOR_THICKNESS + deepest), top));
        for sunken in &zone.sunken {
            self.floor(sunken);
            self.slab(sunken, |top| (top.lowered(FLOOR_THICKNESS), top));
        }
        for raised in &zone.raised {
            self.floor(raised);
            // Solid down to the Zone's floor.
            self.slab(raised, |top| (Level::flat(own.min(top.y - FLOOR_THICKNESS)), top));
        }
        for ramp in &zone.ramps {
            self.floor(&ramp.footprint);
            self.slab(&ramp.footprint, |top| (top.lowered(RAMP_THICKNESS / (1.0 / (1.0 + top.slope.length_squared()).sqrt()).max(PLAYER_GROUND_NORMAL_Y)), top));
        }
        let ceiling = zone.ceiling.unwrap_or(zone.top);
        if sensible(ceiling) {
            for infill in &zone.infills {
                self.slab(infill, |foot| (foot, Level::flat(ceiling)));
            }
        }
    }

    /// A Prop's box, if it is solid. `false` if it should be but doesn't say how big it is.
    fn prop(&mut self, prop: &Prop, custom: bool) -> bool {
        if !matches!(prop.collider.as_deref(), Some("box" | "hull")) {
            return true;
        }
        let Some(size) = prop.size else { return false };
        let scale = if prop.scale > 0.0 { prop.scale } else { 1.0 };
        let (at, size) = (Vec3::from(prop.at.at), Vec3::from(size) * scale);
        if !custom {
            // Its box is square to the world at a quarter turn, whatever way the model faces (the box already says
            // which way it is long); turned off the quarters, the box is turned by what is left, as the game builds it.
            self.standing(at, size, crate::maps::map::file::prop_turn(prop.at.yaw).1);
        } else if prop.collider.as_deref() == Some("hull") {
            // A Player's own model has the box round it before it is turned, and a hull turns
            // with it: stand the box at the Prop's yaw, not square to the world.
            self.standing(at, size, prop.at.yaw);
        } else {
            // A box collider is the world-axes box round the turned model.
            self.standing(at, turned_square(size, prop.at.yaw), 0.0);
        }
        true
    }

    /// A box standing on `at`, `size` before it is turned by `yaw`.
    fn standing(&mut self, at: Vec3, size: Vec3, yaw: f32) {
        if ![at.x, at.y, at.z, size.x, size.y, size.z, yaw].into_iter().all(sensible) || size.min_element() <= 0.0 {
            return;
        }
        // `libm`, so every machine turns it alike.
        let (sin, cos) = libm::sincosf(yaw);
        let (x, z) = (Vec2::new(cos, -sin) * size.x / 2.0, Vec2::new(sin, cos) * size.z / 2.0);
        let middle = flat(at);
        self.solid(Solid::new(vec![middle - x - z, middle + x - z, middle + x + z, middle - x + z], Level::flat(at.y), Level::flat(at.y + size.y)));
    }

    /// A block laid by hand: solid, and its top walked as anything solid is.
    fn block(&mut self, block: &Block) {
        let (at, size) = (Vec3::from(block.at), Vec3::from(block.size));
        if ![at.x, at.y, at.z, size.x, size.y, size.z].into_iter().all(sensible) || size.min_element() <= 0.0 {
            return;
        }
        let (half, middle) = (Vec2::new(size.x, size.z) / 2.0, flat(at));
        self.floor(&Footprint::rect(middle - half, middle + half, at.y + size.y / 2.0));
        self.standing(at - Vec3::Y * size.y / 2.0, size, 0.0);
    }

    /// The machines that stand on the floor, which a Zombie walks round.
    fn machines(&mut self, map: &MapFile) {
        let machines = &map.machines;
        let lists: [(&[Machine], Vec3); 3] = [(&machines.perk_machines, PERK_MACHINE_SIZE), (&machines.pack_a_punch, PACK_A_PUNCH_SIZE), (&machines.box_locations, MYSTERY_BOX_SIZE)];
        for (list, size) in lists {
            for machine in list {
                self.standing(Vec3::from(machine.at.at), size, machine.at.yaw);
            }
        }
        if let Some(mainframe) = &machines.mainframe {
            self.standing(Vec3::from(mainframe.at.at), MAINFRAME_SIZE, mainframe.at.yaw);
        }
        // The posts a Zipline's cable hangs from.
        for line in crate::maps::map::file::ziplines::lines(&machines.ziplines) {
            for (foot, size) in line.posts() {
                self.standing(foot, size, 0.0);
            }
        }
        // A Generator's console, behind its plate.
        for placed in &machines.generators {
            let (foot, size) = crate::maps::map::file::contested::console(placed);
            self.standing(foot, size, 0.0);
        }
    }

    /// The scene of `map`, whose geometry is `geometry`, and the Props that couldn't be put in it.
    pub fn new(map: &MapFile, geometry: &Geometry) -> (Self, Vec<usize>) {
        let mut scene = Self::default();
        for zone in map.zones.iter().take(usize::from(u8::MAX) + 1) {
            scene.zone(zone);
        }
        for ground in &map.ground {
            scene.floor(&ground.footprint);
            scene.slab(&ground.footprint, |top| (top.lowered(FLOOR_THICKNESS), top));
        }
        for wall in &geometry.walls {
            for piece in &wall.pieces {
                scene.solid(piece_solid(&wall.run, piece));
                // A Wall's top is stood on as anything solid is: a Zone's floor can end at a Wall's
                // face, with the Wall under the way through the one above.
                let [a, b, c, d] = std::array::from_fn(|i| piece.corners(&wall.run)[4 + i]);
                scene.floor(&Footprint::quad([a, b, c, d]));
            }
        }
        for block in &map.blocks {
            scene.block(block);
        }
        scene.machines(map);
        scene.pieces(map);
        for (i, door) in geometry.doors.iter().enumerate() {
            let cut = &door.cut;
            let slab = Piece { start: cut.start, end: cut.end, bottom: [cut.bottom; 2], top: [cut.head; 2] };
            scene.solid(Solid { door: Some(i), ..piece_solid(&door.run, &slab) });
        }
        let unsized_props = map.props.iter().enumerate().filter(|(_, prop)| !scene.prop(prop, crate::maps::custom_assets::is_custom_model(&map.assets, &prop.model))).map(|(i, _)| i).collect();
        (scene, unsized_props)
    }

    /// The highest floor over `p` that is no higher than `ceiling`.
    fn floor_below(&self, p: Vec2, ceiling: f32) -> Option<(f32, &Floor)> {
        let mut best: Option<(f32, &Floor)> = None;
        for floor in self.floor_grid.near(p).map(|i| &self.floors[i]) {
            if !floor.triangle.covers(p) {
                continue;
            }
            let y = floor.triangle.height(p);
            if y <= ceiling && best.is_none_or(|(height, _)| y > height) {
                best = Some((y, floor));
            }
        }
        best
    }

    /// The height of the floor over `p` that is about at `y`.
    pub fn floor_near(&self, p: Vec2, y: f32) -> Option<f32> {
        self.floor_below(p, y + FLOOR_NEAR).map(|(height, _)| height).filter(|&height| height >= y - FLOOR_NEAR)
    }

    /// The heights of the floors over `p` no further than `reach` from `y`, nearest `y` first.
    pub fn floors_about(&self, p: Vec2, y: f32, reach: f32) -> Vec<f32> {
        let mut found: Vec<f32> = self
            .floor_grid
            .near(p)
            .map(|i| &self.floors[i])
            .filter(|floor| floor.triangle.covers(p))
            .map(|floor| floor.triangle.height(p))
            .filter(|height| (height - y).abs() <= reach)
            .collect();
        found.sort_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs()).then(a.total_cmp(b)));
        found.dedup_by(|a, b| (*a - *b).abs() < 0.02);
        found
    }

    /// The height of the first floor over `p` more than a step under `y`, within a drop.
    pub fn floor_under(&self, p: Vec2, y: f32) -> Option<f32> {
        self.floor_below(p, y - ZOMBIE_STEP_UP).map(|(height, _)| height).filter(|&height| height >= y - MOST_DROP)
    }

    /// Whether a body has room at `p` between `low` and `high`, `clear` from anything solid.
    fn room(&self, p: Vec2, low: f32, high: f32, clear: f32, grade: f32, door: Option<usize>) -> bool {
        self.solid_grid.near(p).map(|i| &self.solids[i]).all(|solid| {
            if solid.door.is_some() && solid.door == door {
                return true;
            }
            let (lo, hi) = solid.bounds();
            if p.x < lo.x - clear || p.x > hi.x + clear || p.y < lo.y - clear || p.y > hi.y + clear {
                return true;
            }
            let near = solid.nearest(p);
            if near.distance_squared(p) >= clear * clear {
                return true;
            }
            // On a slope the body's front rides up over what is level with the floor ahead.
            let low = low + clear * grade;
            solid.top.at(near) <= low || solid.bottom.at(near) >= high
        })
    }

    /// Whether nothing solid (a shut Door included) stands on the straight line from `from` to
    /// `to`: a look, not a walk.
    pub fn sight(&self, from: Vec3, to: Vec3) -> bool {
        let length = from.distance(to);
        if length.is_nan() || length > 4.0 * super::super::footprint::LIMIT {
            return false;
        }
        let steps = (length / SIGHT_STRIDE).ceil().max(1.0) as usize;
        (0..=steps).all(|i| {
            let at = from.lerp(to, i as f32 / steps as f32);
            self.room(flat(at), at.y - SIGHT_WIDTH, at.y + SIGHT_WIDTH, SIGHT_WIDTH, 0.0, None)
        })
    }

    /// Whether a body can stand at `at`, `clear` from anything solid. Not under a floor less than
    /// a step above, such as the foot of a ramp laid over the floor it climbs from: a body there
    /// is stood on the upper one.
    pub fn stands(&self, at: Vec3, clear: f32) -> bool {
        let p = flat(at);
        self.floor_below(p, at.y + ZOMBIE_STEP_UP)
            .is_some_and(|(height, floor)| (height - at.y).abs() <= 0.05 && self.room(p, at.y + ZOMBIE_STEP_UP + 0.02, at.y + BODY, clear, floor.grade, None))
    }

    /// Whether the straight walk from `from` to `to` (feet) can be made.
    pub fn walk(&self, from: Vec3, to: Vec3, rules: Rules) -> bool {
        let (a, b) = (flat(from), flat(to));
        let length = a.distance(b);
        if length.is_nan() || length > 4.0 * super::super::footprint::LIMIT {
            return false;
        }
        let steps = (length / STRIDE).ceil().max(1.0) as usize;
        let across = (b - a).normalize_or_zero().perp() * SHOULDER;
        let mut height = from.y;
        // Where along the walk it dropped, and from how high.
        let mut fall: Option<(f32, f32)> = None;
        // The floor a sample back.
        let mut behind = from.y;
        for i in 0..=steps {
            let share = i as f32 / steps as f32;
            let p = a.lerp(b, share);
            // No more than a step up in any two samples, which is about a body's stride.
            let Some((next, floor)) = self.floor_below(p, height.min(behind) + ZOMBIE_STEP_UP + 0.01) else { return false };
            if next < height.max(behind) - ZOMBIE_STEP_UP - 0.01 {
                // A second drop while the body is still coming over the first lip is the same
                // fall: a sliver of wall top under a platform's edge is not a place to land.
                let same_fall = fall.filter(|&(at, _)| share * length - at < rules.clear + STRIDE);
                let from_height = same_fall.map_or(height, |(_, from)| from);
                if !rules.drop || (fall.is_some() && same_fall.is_none()) || from_height - next > MOST_DROP {
                    return false;
                }
                fall = Some((share * length, from_height));
                behind = next;
            } else {
                behind = height;
            }
            height = next;
            // Just past a Ledge the body is still coming over its lip.
            let over = fall.filter(|&(at, _)| share * length - at < rules.clear + STRIDE).map_or(height, |(_, from)| from);
            if !self.room(p, over + ZOMBIE_STEP_UP + 0.02, over + BODY, rules.clear, floor.grade, rules.door) {
                return false;
            }
            if !rules.drop {
                let carries = |side: Vec2| self.floor_below(side, height + 2.0).is_some_and(|(y, under)| y >= height - ZOMBIE_STEP_UP - 0.05 - SHOULDER * under.grade.max(floor.grade));
                if !carries(p + across) || !carries(p - across) {
                    return false;
                }
            }
        }
        let carried = |(at, from): (f32, f32)| {
            let past = if from - height < ZOMBIE_SWING_RISE { rules.landing } else { rules.landing.min(CLEAR_OF_LIP) };
            length - at >= past
        };
        (height - to.y).abs() <= 0.2 && (!rules.drop || fall.is_some_and(carried))
    }

    /// Whether the walk between `a` and `b` can be made both ways.
    pub fn both_ways(&self, a: Vec3, b: Vec3, rules: Rules) -> bool {
        self.walk(a, b, rules) && self.walk(b, a, rules)
    }
}

/// A solid piece of a Wall.
/// The size of the world-axes box round a box of `size` turned `yaw` about Y.
fn turned_square(size: Vec3, yaw: f32) -> Vec3 {
    if !sensible(yaw) {
        return size;
    }
    // `libm`, so every machine turns it alike.
    let (sin, cos) = libm::sincosf(yaw);
    let (sin, cos) = (sin.abs(), cos.abs());
    Vec3::new(cos * size.x + sin * size.z, size.y, sin * size.x + cos * size.z)
}

fn piece_solid(run: &Run, piece: &Piece) -> Solid {
    let corners = piece.corners(run)[..4].iter().map(|&corner| flat(corner)).collect();
    let level = |y: [f32; 2]| Level::along(run, y[0], y[1], piece.start, piece.end);
    Solid::new(corners, level(piece.bottom), level(piece.top))
}

//! Running jumps off every edge of a Map that is open to Out of Bounds: a Player must never get
//! there. The probe is a little stricter than the game's rule, counting a fall 1 m below the lowest
//! floor rather than 3 m, so it sees a fall before the game catches it and puts the Player back.
//!
//! It replaced the slow sweep (#440), which jumped from every path node in eight directions and off
//! every slope in 24, and took minutes per Map in release. This one works in three steps, all in one
//! headless world per Map:
//!
//! 1. **Edges.** Every side of every Zone's box (and of its notches), sampled every `EDGE_STEP`
//!    metres and looking out three ways (straight out and 45 degrees either side); and both sides of
//!    every slope, every `SLOPE_STEP` metres up it, looking eight ways, each fanned out to the 15 and
//!    30 degrees between (`SLOPE_FAN`).
//! 2. **Open to Out of Bounds.** Ray casts against the Player's colliders drop the edges no jump can
//!    leave by: those walled higher than two jumps reach (`SEALED_WITHIN`), and those with no Out of
//!    Bounds ground (no floor at all, Deep Water, or past the plan) within a running jump's reach,
//!    falling as far as the Map lets it. The rays go straight out, then slide along whatever stops
//!    them, as a Player pushing into a wall does, looking past where it ends. Looking up a slope,
//!    they also look from its top, since a Player runs up it before the jump.
//! 3. **Jumps.** From each edge left, a Player sprints at it and holds Jump (hopping again on
//!    whatever they land on), and up a slope also jumps from a standstill. A jump that ends on a
//!    wall or rail top (Perched), or Outside every Zone, is tried again from there.
//!
//! Each exit is reported once per metre of where it went Out of Bounds, with where it started, and
//! whether the Player first left the Map's space Outside every Zone or Perched on a wall or rail top.

use std::collections::{BTreeMap, HashSet};
use std::f32::consts::{FRAC_PI_4, FRAC_PI_6};
use std::time::Instant;

use bevy::ecs::system::SystemState;

use super::*;
use crate::layers::GameLayer;
use crate::maps::map::{Layout, MapId};
use crate::maps::water::{TideLevel, Wading, water_at};
use crate::maps::zone::ZoneId;

/// The render rate the jumps run at. Physics keeps its own fixed rate, so this only sets how often
/// the probe looks at the Player.
const FPS: f64 = 30.0;
/// How far apart the takeoffs along an edge are.
const EDGE_STEP: f32 = 1.0;
/// How far apart the takeoffs up a slope are: each looks eight ways, so they are spread further.
const SLOPE_STEP: f32 = 2.0;
/// How far inside an edge a takeoff stands: clear of a wall on the edge.
const INSET: f32 = 0.45;
/// The heights above the takeoff at which a ray looks for a way out past the edge: up to what two
/// jumps reach, standing on a crate.
const LOOK_HEIGHTS: [f32; 5] = [0.3, 0.8, 1.3, 1.8, 2.3];
/// An edge whose rays all hit something this close at every height is walled shut.
const SEALED_WITHIN: f32 = 1.2;
/// The furthest back a running jump starts from its edge.
const RUN_UP: f32 = 3.0;
/// How long Jump is held from the takeoff, then Forward alone, then nothing.
const HOP_SECS: f32 = 1.5;
const CARRY_SECS: f32 = 1.0;
const SETTLE_SECS: f32 = 0.4;
/// A jump that has gone nowhere across and no higher for this long is over: the Player is held
/// against a wall or rail, hopping in place.
const STUCK_SECS: f32 = 0.5;
/// The frames a takeoff waits after the Player is put there: enough to land the 5 cm drop.
const PLACE_FRAMES: usize = 4;
/// The most places out of place (Perches, ledges Outside every Zone) a Map's probe jumps on from.
const MOST_PERCHES: usize = 100;
/// The ways a slope's look fans out to, in radians off it: straight, then 15° and 30° to either side.
const SLOPE_FAN: [f32; 5] = [0.0, FRAC_PI_6 / 2.0, -FRAC_PI_6 / 2.0, FRAC_PI_6, -FRAC_PI_6];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Out {
    /// Feet outside every Zone of the Map.
    Outside,
    /// Feet inside a Zone but well above its floor: standing on a wall or rail top.
    Perched,
}

/// Where `feet` are, if not somewhere a Player belongs: Outside every Zone, or Perched.
fn classify(layout: &Layout, feet: Vec3) -> Option<Out> {
    let inside: Vec<ZoneId> = layout
        .zone_ids()
        .filter(|&z| {
            let (lo, hi) = layout.volume(z);
            feet.cmpge(lo - Vec3::Y * 0.05).all() && feet.cmple(hi).all()
        })
        .collect();
    if inside.is_empty() {
        return Some(Out::Outside);
    }
    // Perched if above every containing Zone's floor by more than a crate (and not on a ramp:
    // ramp Zones are tall, so only flag above floor + a storey's worth for those).
    let low = inside.iter().all(|&z| feet.y > layout.floor(z) + 1.35);
    let on_slope = layout.slopes.iter().any(|s| {
        let along = Vec2::new(s.up.x, s.up.y);
        let rel = Vec2::new(feet.x - s.foot.x, feet.z - s.foot.z);
        let t = rel.dot(along);
        let side = rel.perp_dot(along).abs();
        t > -0.5 && t < s.run + 0.5 && side < s.width / 2.0 + 0.5
    });
    let raised = layout
        .raised_floors
        .iter()
        .any(|r| feet.x > r.min.x - 0.5 && feet.x < r.max.x + 0.5 && feet.z > r.min.y - 0.5 && feet.z < r.max.y + 0.5);
    (low && !on_slope && !raised).then_some(Out::Perched)
}

/// Out of the Map: Out of Bounds by the game's rule, or already 1 m below its lowest floor.
fn lost(layout: &Layout, feet: Vec3) -> bool {
    layout.out_of_bounds(TideLevel::Low, feet) || feet.y < layout.lowest_floor() - 1.0
}

/// A point on an edge, looking out: its place on the ground, which way is out, and what it is.
struct Edge {
    label: String,
    at: Vec2,
    out: Vec2,
    /// A height a little above the floor there, to look down from for it.
    above: f32,
    /// Whether it is on a slope, so looked out in a fan, and jumped off standing as well as running
    /// where it looks up the slope.
    slope: bool,
    /// Looking up a slope, its top: the Player runs up to it before jumping, so what clears from
    /// there is looked for too. `f32::MIN` elsewhere.
    climb: f32,
}

/// `v` turned `angle` radians about +Y.
fn turned(v: Vec2, angle: f32) -> Vec2 {
    Vec2::from_angle(angle).rotate(v)
}

/// Every Zone's sides and its notches' sides, sampled, each looking out of the Zone; and every
/// slope's two sides, sampled up it and looking every way.
fn edges(layout: &Layout) -> Vec<Edge> {
    let mut out = Vec::new();
    let mut side = |label: String, a: Vec2, b: Vec2, normal: Vec2, above: f32, keep: &dyn Fn(Vec2) -> bool| {
        let length = a.distance(b);
        let count = (length / EDGE_STEP).floor().max(1.0) as usize;
        for i in 0..count {
            let at = a.lerp(b, (i as f32 + 0.5) / count as f32);
            if keep(at - normal * INSET) {
                out.push(Edge { label: label.clone(), at, out: normal, above, slope: false, climb: f32::MIN });
            }
        }
    };
    for zone in layout.zone_ids() {
        let (lo, hi) = layout.volume(zone);
        let floor = layout.floor(zone);
        let name = layout.zone_name(zone);
        let inside = |at: Vec2| layout.has(zone, Vec3::new(at.x, floor + 0.1, at.y));
        let (lo2, hi2) = (Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z));
        let corners = [lo2, Vec2::new(hi2.x, lo2.y), hi2, Vec2::new(lo2.x, hi2.y)];
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let normal = turned((b - a).normalize(), -std::f32::consts::FRAC_PI_2);
            side(format!("{name} edge"), a, b, normal, floor + 1.9, &inside);
        }
        // A notch is outside the Zone, so its sides look into it.
        for &(a, b) in layout.zone(zone).notches {
            let corners = [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)];
            for i in 0..4 {
                let (p, q) = (corners[i], corners[(i + 1) % 4]);
                let normal = turned((q - p).normalize(), std::f32::consts::FRAC_PI_2);
                side(format!("{name} notch edge"), p, q, normal, floor + 1.9, &inside);
            }
        }
    }
    for (i, s) in layout.slopes.iter().enumerate() {
        let along = s.up.normalize();
        let across = turned(along, std::f32::consts::FRAC_PI_2);
        let foot = Vec2::new(s.foot.x, s.foot.z);
        let label = format!("slope {i} in {}", layout.zone_name(s.zone));
        let top = s.foot.y + s.rise.max(0.0);
        let mut t = 0.5_f32;
        while t <= s.run + 0.5 {
            let height = s.foot.y + (t / s.run).min(1.0) * s.rise;
            for off in [-s.width / 2.0 + INSET, s.width / 2.0 - INSET] {
                let at = foot + along * t + across * off;
                for k in 0..8 {
                    let look = turned(along, k as f32 * FRAC_PI_4);
                    let up = look.dot(along) * s.rise.signum() > 0.1;
                    let climb = if up { top } else { f32::MIN };
                    out.push(Edge { label: label.clone(), at: at + look * INSET, out: look, above: height + 1.0, slope: true, climb });
                }
            }
            t += SLOPE_STEP;
        }
    }
    out
}

/// One running or standing jump to try: from `at`, the feet on the floor at an edge, towards
/// `toward`. `origin` is the edge the chain of jumps that led here began at.
#[derive(Clone)]
struct Takeoff {
    label: String,
    at: Vec3,
    toward: Vec3,
    run: bool,
    origin: Vec3,
    beyond: Beyond,
}

/// What the edges came to, step by step: the looks out from an edge, those with a floor to stand
/// on, the ways looked that are not walled shut (a slope's look fans out to five ways), the looks
/// with Out of Bounds in reach; then the jumps made, those left out as a known exit already found
/// accounts for them, and the places out of place jumped on from.
#[derive(Default, Debug)]
struct Counts {
    looks: usize,
    floored: usize,
    unsealed: usize,
    open: usize,
    jumps: usize,
    known: usize,
    perches: usize,
}

/// The Player's colliders, without the Player.
fn solid() -> SpatialQueryFilter {
    SpatialQueryFilter::from_mask([GameLayer::World, GameLayer::Window, GameLayer::WaterEdge])
}

/// The floor under `at` from `above`: its feet, if there is a floor a Player can stand on.
fn floor_at(spatial: &SpatialQuery, layout: &Layout, at: Vec2, above: f32) -> Option<Vec3> {
    let depth = above - (layout.lowest_floor() - 1.0);
    let hit = spatial.cast_ray(Vec3::new(at.x, above, at.y), Dir3::NEG_Y, depth, true, &solid())?;
    (hit.distance > 0.01 && hit.normal.y > 0.7).then(|| Vec3::new(at.x, above - hit.distance, at.y))
}

/// What Out of Bounds a jump from an edge might reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beyond {
    /// No floor, or past the plan.
    Void,
    /// Deep Water, before anything else.
    DeepWater,
}

/// What Out of Bounds a running jump from `feet` towards `toward` might end in, if any: the edge
/// isn't walled shut, and there is Out of Bounds ground within reach. `climb` is the highest floor
/// the Player can walk up to from there, whose clambers are looked along too.
fn open(spatial: &SpatialQuery, layout: &Layout, feet: Vec3, climb: f32, toward: Vec3, counts: &mut Counts) -> Option<Beyond> {
    let dir = Dir3::new(toward).unwrap();
    let high = climb.max(feet.y);
    // A jump, then a fall as far as the Map goes, at a sprint, with a few metres more for hops.
    let fall = (high - (layout.lowest_floor() - 1.0)).max(0.0);
    let air = PLAYER_JUMP_SPEED / GRAVITY * 2.0 + (2.0 * fall / GRAVITY).sqrt();
    let reach = PLAYER_SPRINT_SPEED * air + 3.0;
    // The ways a body can go at each height looked along: straight on until something stops it,
    // then sliding along that (as the Player's move does) for what's left of the reach.
    let bases: &[f32] = if high > feet.y + 0.25 { &[feet.y, high] } else { &[feet.y] };
    let mut free = 0.0_f32;
    let mut ways: Vec<(Vec3, Vec3, f32)> = Vec::new();
    for from in bases.iter().flat_map(|base| LOOK_HEIGHTS.iter().map(move |h| feet.with_y(base + h))) {
        let Some(hit) = spatial.cast_ray(from, dir, reach, true, &solid()) else {
            free = reach;
            ways.push((from, toward, reach));
            continue;
        };
        free = free.max(hit.distance);
        ways.push((from, toward, hit.distance));
        let along = (toward - hit.normal * toward.dot(hit.normal)).with_y(0.0);
        if along.length() > 0.2 && hit.distance < reach {
            let along = along.normalize();
            let start = from + toward * hit.distance + hit.normal.with_y(0.0).normalize_or_zero() * INSET;
            let left = reach - hit.distance;
            let slid = spatial.cast_ray(start, Dir3::new(along).unwrap(), left, true, &solid()).map_or(left, |hit| hit.distance);
            ways.push((start, along, slid));
        }
    }
    if free < SEALED_WITHIN {
        return None;
    }
    counts.unsealed += 1;
    // The first Out of Bounds along a way says what it is: a jump comes down in the first it
    // reaches (a canal or the sea is wider than a jump). The ways stop short of whatever stops
    // them: an outer wall often stands on the plan's edge.
    let top = high + 2.4;
    let mut seen = HashSet::new();
    // What is under `q`: Out of Bounds, or ground (`None`).
    let mut under = |q: Vec3| -> Option<Beyond> {
        if !seen.insert(((q.x * 2.0).round() as i32, (q.z * 2.0).round() as i32)) {
            return None;
        }
        if lost(layout, q.with_y(feet.y)) {
            return Some(Beyond::Void);
        }
        let down = spatial.cast_ray(q.with_y(top), Dir3::NEG_Y, top - (layout.lowest_floor() - 1.0), true, &solid());
        let Some(hit) = down else { return Some(Beyond::Void) };
        let ground = q.with_y(top - hit.distance);
        if water_at(layout, TideLevel::Low, ground) == Some(Wading::Deep) {
            Some(Beyond::DeepWater)
        } else if lost(layout, ground) {
            Some(Beyond::Void)
        } else {
            None
        }
    };
    let mut beyond = None;
    for (from, along, length) in ways {
        let sliding = along != toward;
        let mut r = 0.5;
        while r < length {
            let q = from + along * r;
            r += 0.5;
            let mut found = under(q);
            // Sliding along a wall, still pushing the way they ran, a Player goes on past
            // wherever the wall ends or drops.
            if sliding && found.is_none() {
                let clear = spatial.cast_ray(q, dir, 2.5, true, &solid()).map_or(2.5, |hit| hit.distance);
                found = [1.0, 2.0].into_iter().filter(|&k| k < clear).find_map(|k| under(q + toward * k));
            }
            match found {
                Some(Beyond::Void) => return Some(Beyond::Void),
                Some(Beyond::DeepWater) => {
                    beyond = beyond.or(Some(Beyond::DeepWater));
                    break;
                }
                None => {}
            }
        }
    }
    beyond
}

/// The Player's ray-cast view of the world `sim` is running.
fn with_spatial<R>(sim: &mut Sim, f: impl FnOnce(&SpatialQuery) -> R) -> R {
    let world = sim.app.world_mut();
    let mut state = SystemState::<SpatialQuery>::new(world);
    let spatial = state.get(world).unwrap();
    f(&spatial)
}

/// The takeoffs worth jumping from at `edges`.
fn takeoffs(sim: &mut Sim, layout: &Layout, edges: &[Edge], counts: &mut Counts) -> Vec<Takeoff> {
    with_spatial(sim, |spatial| {
        let mut out = Vec::new();
        for edge in edges {
            let inset = edge.at - edge.out * INSET;
            // Not a floor a Player can stand on if it is already Out of Bounds (a Canal's bed).
            let Some(feet) = floor_at(spatial, layout, inset, edge.above).filter(|&feet| !lost(layout, feet)) else {
                counts.looks += if edge.slope { 1 } else { 3 };
                continue;
            };
            // A slope's eight looks are 45° apart, so each fans out to cover those between, and
            // is jumped (if at all) the first way that is open.
            let looks: &[&[f32]] = if edge.slope { &[&SLOPE_FAN] } else { &[&[0.0], &[FRAC_PI_4], &[-FRAC_PI_4]] };
            for &fan in looks {
                counts.looks += 1;
                counts.floored += 1;
                let found = fan.iter().find_map(|&angle| {
                    let look = turned(edge.out, angle);
                    let toward = Vec3::new(look.x, 0.0, look.y);
                    open(spatial, layout, feet, edge.climb, toward, counts).map(|beyond| (toward, beyond))
                });
                if let Some((toward, beyond)) = found {
                    counts.open += 1;
                    let runs: &[bool] = if edge.slope && edge.climb > f32::MIN { &[true, false] } else { &[true] };
                    for &run in runs {
                        out.push(Takeoff { label: edge.label.clone(), at: feet, toward, run, origin: feet, beyond });
                    }
                }
            }
        }
        out
    })
}

/// How far back from `at` a run-up towards `toward` can start.
fn run_up(sim: &mut Sim, at: Vec3, toward: Vec3) -> f32 {
    with_spatial(sim, |spatial| {
        let back = Dir3::new(-toward).unwrap();
        let clear = spatial.cast_ray(at + Vec3::Y * 0.6, back, RUN_UP + 0.5, true, &solid()).map_or(RUN_UP + 0.5, |hit| hit.distance);
        (clear - 0.5).clamp(0.0, RUN_UP)
    })
}

/// What one jump came to.
struct Trace {
    /// The first place the Player was somewhere they don't belong, and how.
    first: Option<(Vec3, Out)>,
    lost: Option<Vec3>,
    end: Vec3,
}

/// Facing `toward`: 0 faces -Z, a positive yaw turns towards -X.
fn yaw_of(toward: Vec3) -> f32 {
    (-toward.x).atan2(-toward.z)
}

/// Sprints at the edge from a run-up (or jumps from a standstill on it) and holds Jump, then
/// Forward, then nothing.
fn leap(sim: &mut Sim, layout: &Layout, fresh: &Locomotion, takeoff: &Takeoff) -> Option<Trace> {
    let back = if takeoff.run { run_up(sim, takeoff.at, takeoff.toward) } else { 0.0 };
    // Standing on the floor the takeoff was found on, not falling from where it was asked for. A
    // run-up that isn't on that floor (the takeoff is on a sill or a box) jumps from a standstill.
    // Each jump starts as the first did, whatever the last left behind (its speed, its stance).
    let stand = |sim: &mut Sim, back: f32| {
        let start = takeoff.at - takeoff.toward * back;
        let world = sim.app.world_mut();
        *world.query_filtered::<&mut Locomotion, With<Player>>().single_mut(world).unwrap() = fresh.clone();
        sim.place_for(start, yaw_of(takeoff.toward), PLACE_FRAMES);
        let settled = (0..10).map(|_| sim.frame()).find(|s| s.grounded).map(|s| feet(&s))?;
        (settled.with_y(0.0).distance(start.with_y(0.0)) < 0.4 && (settled.y - start.y).abs() < 0.3).then_some(settled)
    };
    let settled = stand(sim, back).or_else(|| if back > 0.0 { stand(sim, 0.0) } else { None })?;
    // Fresh legs for every jump: a teleport keeps the sprint the last jumps used up.
    {
        let world = sim.app.world_mut();
        let mut locomotion = world.query_filtered::<&mut Locomotion, With<Player>>().single_mut(world).unwrap();
        locomotion.stamina = SPRINT_DURATION_SECS;
        locomotion.winded = false;
        locomotion.velocity = Vec3::ZERO;
    }
    let mut trace = Trace { first: None, lost: None, end: settled };
    let (mut elapsed, mut jumped_at) = (0.0, None::<f32>);
    let mut at = settled;
    let run = [KeyCode::KeyW, KeyCode::ShiftLeft];
    let hop = [KeyCode::KeyW, KeyCode::ShiftLeft, KeyCode::Space];
    // Where the Player has been since the jump, to see them stuck against a wall or rail.
    let mut since_jump: Vec<Vec3> = Vec::new();
    let window = (STUCK_SECS / sim.frame_secs).round() as usize;
    loop {
        if jumped_at.is_some() {
            since_jump.push(at);
            if since_jump.len() > window {
                let recent = &since_jump[since_jump.len() - window..];
                let before = &since_jump[..since_jump.len() - window];
                let moved = recent.iter().map(|p| p.with_y(0.0).distance(at.with_y(0.0))).fold(0.0, f32::max);
                let highest_before = before.iter().map(|p| p.y).fold(f32::MIN, f32::max);
                let climbing = recent.iter().any(|p| p.y > highest_before + 0.05);
                if moved < 0.2 && !climbing {
                    break;
                }
            }
        }
        if jumped_at.is_none() && (!takeoff.run || (at - takeoff.at).dot(takeoff.toward) > -0.3 || elapsed > 1.0) {
            jumped_at = Some(elapsed);
        }
        let keys: &[KeyCode] = match jumped_at.map(|t| elapsed - t) {
            None => &run,
            Some(since) if since < HOP_SECS => &hop,
            Some(since) if since < HOP_SECS + CARRY_SECS => &run,
            Some(since) if since < HOP_SECS + CARRY_SECS + SETTLE_SECS => &[],
            Some(_) => break,
        };
        sim.hold(keys);
        at = feet(&sim.frame());
        elapsed += sim.frame_secs;
        if trace.first.is_none() {
            trace.first = classify(layout, at).map(|out| (at, out));
        }
        if lost(layout, at) {
            trace.lost = Some(at);
            break;
        }
    }
    sim.hold(&[]);
    trace.end = at;
    Some(trace)
}

/// One way out of the Map.
#[derive(Debug, Clone)]
struct Exit {
    label: String,
    from: Vec3,
    origin: Vec3,
    yaw_deg: f32,
    run: bool,
    first: Option<(Vec3, Out)>,
    lost: Vec3,
}

impl std::fmt::Display for Exit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let how = if self.run { "running" } else { "standing" };
        let first = match self.first {
            Some((at, out)) => format!("{out:?} at {at:.2}"),
            None => "never Outside or Perched".into(),
        };
        write!(f, "{} from {:.2} (edge {:.2}), yaw {:.0}, {how}: {first}, Out of Bounds at {:.2}", self.label, self.from, self.origin, self.yaw_deg, self.lost)
    }
}

/// What probing a Map found.
struct Probe {
    map_name: String,
    /// Each distinct exit, by the metre its edge is at and the metre it went Out of Bounds at.
    exits: BTreeMap<((i32, i32, i32), (i32, i32, i32)), Exit>,
    counts: Counts,
    secs: [f32; 3],
}

/// Probes every open edge of `map`, but those a `known` exit already found accounts for.
fn probe(map: MapId, known: &[&Known]) -> Probe {
    let started = Instant::now();
    let layout = map.layout();
    let mut sim = Sim::on(map, FPS);
    sim.power_on();
    // Out of Bounds only puts an Invincible Player back: every jump is made by a Player on their
    // feet, never one Down from the last exit.
    let world = sim.app.world_mut();
    let player = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
    world.entity_mut(player).insert(Invincible);
    let fresh = world.get::<Locomotion>(player).unwrap().clone();
    // One world runs every jump on one thread: the Maps' probes run side by side as tests, and a
    // multi-threaded schedule for one Player only waits on the task pool they share (about three
    // times slower, alone or side by side).
    for (_, schedule) in sim.app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
    }
    let built = started.elapsed().as_secs_f32();
    let mut counts = Counts::default();
    let edges = edges(layout);
    let mut queue = takeoffs(&mut sim, layout, &edges, &mut counts);
    let looked = started.elapsed().as_secs_f32() - built;
    let mut exits = BTreeMap::new();
    let mut perches: HashSet<(i32, i32, i32)> = HashSet::new();
    let mut found = vec![false; known.len()];
    let mut i = 0;
    while i < queue.len() {
        let takeoff = queue[i].clone();
        i += 1;
        if known.iter().zip(&found).any(|(k, &found)| found && k.accounts_for(&takeoff)) {
            counts.known += 1;
            continue;
        }
        counts.jumps += 1;
        let Some(trace) = leap(&mut sim, layout, &fresh, &takeoff) else { continue };
        if let Some(at) = trace.lost {
            let metre = |p: Vec3| (p.x.round() as i32, p.y.round() as i32, p.z.round() as i32);
            let key = (metre(takeoff.origin), metre(at));
            let exit = Exit {
                label: takeoff.label.clone(),
                from: takeoff.at,
                origin: takeoff.origin,
                yaw_deg: yaw_of(takeoff.toward).to_degrees(),
                run: takeoff.run,
                first: trace.first,
                lost: at,
            };
            for (k, found) in known.iter().zip(&mut found) {
                *found |= k.covers(layout, &exit);
            }
            exits.entry(key).or_insert(exit);
            continue;
        }
        // Jump on from wherever the Player came to rest out of place: a Perch, or a ledge Outside
        // every Zone (the top of a wall past a rail they clambered).
        let end = trace.end;
        let key = (end.x.round() as i32, end.y.round() as i32, end.z.round() as i32);
        if classify(layout, end).is_some() && perches.len() < MOST_PERCHES && perches.insert(key) {
            counts.perches += 1;
            let more: Vec<Takeoff> = with_spatial(&mut sim, |spatial| {
                (0..8)
                    .map(|k| turned(Vec2::NEG_Y, k as f32 * FRAC_PI_4))
                    .map(|look| Vec3::new(look.x, 0.0, look.y))
                    .filter_map(|toward| open(spatial, layout, end, end.y, toward, &mut Counts::default()).map(|beyond| (toward, beyond)))
                    .map(|(toward, beyond)| Takeoff { label: format!("{} then on", takeoff.label), at: end, toward, run: false, origin: takeoff.origin, beyond })
                    .collect()
            });
            queue.extend(more);
        }
    }
    let jumped = started.elapsed().as_secs_f32() - built - looked;
    Probe { map_name: map.name().to_string(), exits, counts, secs: [built, looked, jumped] }
}

impl Probe {
    fn summary(&self) -> String {
        let [built, looked, jumped] = self.secs;
        format!(
            "{}: {:?}; {} exits; built {built:.1}s, edges {looked:.1}s, jumps {jumped:.1}s",
            self.map_name,
            self.counts,
            self.exits.len()
        )
    }
}

/// Which exits a `Known` entry is.
#[derive(Debug, Clone, Copy)]
enum Where {
    /// Those whose jumps began at an edge in this box: the feet at the takeoff, `min` to `max`.
    From(Vec3, Vec3),
    /// Those that end in Deep Water.
    IntoDeepWater,
}

/// An exit known today: a play problem with its own issue, left for that issue to fix. A Map's probe
/// passes only if every exit it finds is a known one, and every known one is still found, so fixing
/// the problem fails the probe until its entry here is removed.
///
/// Once a known exit is found, the probe skips the takeoffs it accounts for (`Counts::known`): any
/// exit from them would be that one's anyway.
struct Known {
    map: &'static str,
    issue: u32,
    what: &'static str,
    at: Where,
}

impl Known {
    fn covers(&self, layout: &Layout, exit: &Exit) -> bool {
        match self.at {
            Where::From(min, max) => exit.origin.cmpge(min).all() && exit.origin.cmple(max).all(),
            Where::IntoDeepWater => water_at(layout, TideLevel::Low, exit.lost) == Some(Wading::Deep),
        }
    }

    /// Whether every exit `takeoff` could find would be this one.
    fn accounts_for(&self, takeoff: &Takeoff) -> bool {
        match self.at {
            Where::From(min, max) => takeoff.origin.cmpge(min).all() && takeoff.origin.cmple(max).all(),
            Where::IntoDeepWater => takeoff.beyond == Beyond::DeepWater,
        }
    }
}

/// Every exit known today, by Map. Remove an entry when its issue is fixed: the probe fails until
/// you do. A new exit is a bug: file it and add it here the same way, keyed to its issue.
const KNOWN: &[Known] = &[
    Known {
        map: "Polder",
        issue: 657,
        what: "running jumps over the canal rails, off the Humpback Bridge and the bridge approaches, land in Deep Water",
        at: Where::IntoDeepWater,
    },
    Known {
        map: "Refinery",
        issue: 659,
        what: "jumps off the S6 stair to the Tower Deck clear the Column Yard's north wall",
        at: Where::From(Vec3::new(12.0, 0.0, 70.0), Vec3::new(16.0, 9.0, 82.0)),
    },
    Known {
        map: "Refinery",
        issue: 659,
        what: "jumps off the S4 stair in the Control House pass x 60",
        at: Where::From(Vec3::new(56.0, 0.0, 64.0), Vec3::new(60.0, 5.0, 76.0)),
    },
    Known {
        map: "Refinery",
        issue: 673,
        what: "running jumps off the Tank Walk's south-west corner pass x -60",
        at: Where::From(Vec3::new(-60.0, 3.0, 29.5), Vec3::new(-50.0, 5.0, 34.0)),
    },
    Known {
        map: "Refinery",
        issue: 673,
        what: "running jumps off the Column Platform's west end pass z 90",
        at: Where::From(Vec3::new(-9.0, 3.0, 87.0), Vec3::new(-7.0, 5.0, 88.0)),
    },
    Known {
        map: "Refinery",
        issue: 673,
        what: "running jumps off the Column Platform's east end pass z 90",
        at: Where::From(Vec3::new(7.0, 3.0, 87.0), Vec3::new(9.0, 5.0, 88.0)),
    },
    Known {
        map: "Refinery",
        issue: 673,
        what: "running jumps off the Tower Deck's west end pass z 90",
        at: Where::From(Vec3::new(-8.0, 7.0, 80.0), Vec3::new(-7.0, 9.0, 84.0)),
    },
    Known {
        map: "Refinery",
        issue: 673,
        what: "running jumps off the Tower Deck's east end pass z 90",
        at: Where::From(Vec3::new(6.0, 7.0, 80.0), Vec3::new(8.0, 9.0, 84.0)),
    },
    Known {
        map: "Refinery",
        issue: 673,
        what: "running jumps off the Control House catwalk pass x 60",
        at: Where::From(Vec3::new(55.0, 3.0, 74.0), Vec3::new(56.0, 5.0, 76.0)),
    },
    Known {
        map: "Sanatorium",
        issue: 674,
        what: "running jumps from the Sun Roof's Beds clear its west parapet",
        at: Where::From(Vec3::new(-50.0, 3.5, 19.5), Vec3::new(-49.0, 5.5, 28.0)),
    },
    Known {
        map: "Cove",
        issue: 675,
        what: "a running jump through the Battery's south wall gap falls into an unfloored slot",
        at: Where::From(Vec3::new(16.0, 11.0, 44.0), Vec3::new(17.0, 13.0, 45.0)),
    },
    Known {
        map: "Cove",
        issue: 662,
        what: "a running jump from the Piazza's balustrade gap lands in the unfloored strip by the Lower Lane",
        at: Where::From(Vec3::new(-20.0, 7.0, 23.0), Vec3::new(-16.0, 9.0, 26.0)),
    },
];

/// Probes `map`, passing (with its summary) only if every exit found is a `known` one and every
/// `known` one is still found.
fn judge(map: MapId, known: &[&Known]) -> Result<String, String> {
    let probe = probe(map, known);
    eprintln!("{}", probe.summary());
    for exit in probe.exits.values() {
        eprintln!("  {}: {exit}", probe.map_name);
    }
    let layout = map.layout();
    let new: Vec<String> = probe.exits.values().filter(|e| !known.iter().any(|k| k.covers(layout, e))).map(ToString::to_string).collect();
    let fixed: Vec<String> = known
        .iter()
        .filter(|k| !probe.exits.values().any(|e| k.covers(layout, e)))
        .map(|k| format!("#{} ({}) no longer leaves the Map: remove it from KNOWN", k.issue, k.what))
        .collect();
    if new.is_empty() && fixed.is_empty() {
        return Ok(probe.summary());
    }
    let all: Vec<String> = probe.exits.values().map(ToString::to_string).collect();
    Err(format!("{}\n{} new exits:\n{}\n{}\nevery exit:\n{}", probe.summary(), new.len(), new.join("\n"), fixed.join("\n"), all.join("\n")))
}

fn check(map: MapId) {
    let known: Vec<&Known> = KNOWN.iter().filter(|k| k.map == map.name()).collect();
    if let Err(failure) = judge(map, &known) {
        panic!("{failure}");
    }
}

/// One test per Map, so a failure names its Map and the Maps run side by side.
macro_rules! per_map {
    ($($name:ident: $map:ident,)*) => {
        $(
            #[test]
            fn $name() {
                check(MapId::$map);
            }
        )*
    };
}

per_map! {
    edge_probe_greybox: Greybox,
    edge_probe_quarry: Quarry,
    edge_probe_village: Village,
    edge_probe_dam: Dam,
    edge_probe_cove: Cove,
    edge_probe_polder: Polder,
    edge_probe_sanatorium: Sanatorium,
    edge_probe_archive: Archive,
    edge_probe_refinery: Refinery,
}

/// The Greybox with the north end of the West Hall's outer wall (x = -26, z 22..26, clear of its
/// windows) taken out, and in its place a rail `rail` metres tall, or nothing. Past it is a 4 m
/// strip of ground and then no floor at all. The save it is filed in lasts as long as the `TempDir`.
fn greybox_opened(rail: Option<f32>) -> (MapId, crate::storage::save::tests::TempDir) {
    let name = rail.map_or("Gapped".to_string(), |height| format!("Railed {height}"));
    let save = crate::storage::save::tests::TempDir::new(&format!("edge-probe-{}", name.replace([' ', '.'], "-")));
    let mut map = crate::maps::library::tests::fork_of_the_greybox("Prober", &name);
    let wall = map.walls[2].clone();
    assert_eq!((wall.from, wall.to, wall.height), ([-26.0, -14.0], [-26.0, 26.0], 8.0), "the West Hall's outer wall moved");
    map.walls[2].to = [-26.0, 22.0];
    if let Some(height) = rail {
        map.walls.push(crate::storage::map_file::model::Wall { from: [-26.0, 22.0], to: [-26.0, 26.0], height, ..wall });
    }
    (crate::maps::library::tests::pick(&save.0, &map), save)
}

/// Whether an exit began at the opening in `greybox_opened`'s wall.
fn through_the_opening(exit: &Exit) -> bool {
    (-27.0..=-25.0).contains(&exit.origin.x) && (21.0..=27.0).contains(&exit.origin.z)
}

/// The probe of a Greybox opened with `rail` finds exits, every one through the opening.
fn caught(rail: Option<f32>) {
    let (map, _save) = greybox_opened(rail);
    let probe = probe(map, &[]);
    eprintln!("{}", probe.summary());
    let exits: Vec<&Exit> = probe.exits.values().collect();
    assert!(!exits.is_empty() && exits.iter().all(|e| through_the_opening(e)), "{}: {exits:#?}", probe.summary());
}

/// A gap in a Map's outer wall (or a rail taken away from one) is caught: running jumps through it
/// end Out of Bounds, and every exit found starts there.
#[test]
fn the_probe_catches_a_gap_in_an_outer_wall() {
    caught(None);
}

/// A rail a Player can clamber (1.1 m: a jump's height and the body's round foot) is no rail.
#[test]
fn the_probe_catches_a_rail_low_enough_to_clamber() {
    caught(Some(1.1));
}

/// A rail too tall to clamber across the same gap holds, and the probe, which jumps at it, says so:
/// what catches the gap above is the rail missing, not something else about the opening.
#[test]
fn the_probe_finds_no_way_past_a_rail_too_tall_to_clamber() {
    let (map, _save) = greybox_opened(Some(1.6));
    let probe = probe(map, &[]);
    eprintln!("{}", probe.summary());
    assert!(probe.counts.open > 0, "the railed gap isn't even looked at: {}", probe.summary());
    assert!(probe.exits.is_empty(), "{}: {:#?}", probe.summary(), probe.exits.values().collect::<Vec<_>>());
}

/// The allowlist holds a Map to what is known of it, both ways: a known exit passes, a new one
/// fails, and a known one fails once it is fixed, until its entry is removed.
#[test]
fn a_known_exit_passes_and_fails_once_fixed() {
    let opening = Known {
        map: "Gapped",
        issue: 0,
        what: "the gap in the West Hall's outer wall",
        at: Where::From(Vec3::new(-27.0, -1.0, 21.0), Vec3::new(-25.0, 1.0, 27.0)),
    };
    let (gapped, _save) = greybox_opened(None);
    assert!(judge(gapped, &[&opening]).is_ok(), "the known gap fails");
    let unknown = judge(gapped, &[]).expect_err("an exit nobody knows of passes");
    assert!(unknown.contains("new exits"), "{unknown}");
    let fixed = judge(MapId::Greybox, &[&opening]).expect_err("a fixed known exit passes");
    assert!(fixed.contains("no longer leaves the Map"), "{fixed}");
}

/// A Player who somehow reaches the Rail Yard's window ledge can't jump, bunny-hop or run over its
/// parapets Out of Bounds: the ledge is x 20..24, z 2..9, its top at the first terrace.
#[test]
fn a_player_on_a_window_ledge_cannot_get_over_its_parapets() {
    let top = crate::maps::map::STOREY;
    let max = Vec2::new(24.0, 9.0);
    let mut sim = Sim::on(MapId::Quarry, 60.0);
    // Yaw 0 faces -Z; a positive yaw turns towards -X.
    for (name, toward) in [
        ("south", 0.0_f32),
        ("south-east", -FRAC_PI_2 / 2.0),
        ("east", -FRAC_PI_2),
        ("north-east", -3.0 * FRAC_PI_2 / 2.0),
        ("north", std::f32::consts::PI),
    ] {
        let start = Vec3::new(22.0, top, 5.5);
        for hold_jump in [false, true] {
            for run_up in [0.0, 0.3] {
                sim.place(start, toward);
                let keys: &[KeyCode] = if hold_jump { &[KeyCode::KeyW, KeyCode::ShiftLeft, KeyCode::Space] } else { &[KeyCode::KeyW, KeyCode::ShiftLeft] };
                sim.hold(&[KeyCode::KeyW, KeyCode::ShiftLeft]);
                let mut samples = sim.run_secs(run_up);
                sim.hold(keys);
                samples.extend(sim.run_secs(2.0));
                if !hold_jump {
                    sim.hold(&[KeyCode::KeyW, KeyCode::ShiftLeft, KeyCode::Space]);
                    samples.extend(sim.run_secs(0.1));
                    sim.hold(&[KeyCode::KeyW, KeyCode::ShiftLeft]);
                    samples.extend(sim.run_secs(1.5));
                }
                sim.hold(&[]);
                samples.extend(sim.run_secs(0.5));
                for f in samples.iter().map(feet) {
                    assert!(f.x < max.x && f.z > 2.0 && f.z < max.y && f.y > top - 0.5, "{name} hold {hold_jump} run {run_up}: over the parapet at {f}");
                }
            }
        }
    }
}

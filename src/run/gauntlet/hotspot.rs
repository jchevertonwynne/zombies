//! Hotspots: a timed event somewhere the Players aren't, so a Round can't be spent running one
//! circle. Winning one betters the next Offer. A Round whose Challenge is to stay in your Zone has none.
//! There are three kinds:
//!
//! - **Hold**: get to a marked ring in time and stand in it until its meter fills, while extra Zombies
//!   come at whoever does. Missed, an Elite a Player comes as the next Round starts.
//! - **Hunt**: kill a tough marked Elite, the quarry, that runs from the Players. If it gets away, that
//!   costs the same.
//! - **Blackout**: the Box, a Perk Machine or Pack-a-Punch goes dead. Get to it in time and stand by it to
//!   bring it back, or pay what a Sapper's Sabotage costs, in time or after. Until then it stays dead.
//!
//! The Host picks and places it, runs its clocks and judges it. A client is told the state (see
//! `net::world::hotspot`) and runs the clocks on between tellings, so the ring, the HUD and the
//! cues here run the same on every machine. A quarry is a Zombie like any other there, and a Blackout's
//! machine goes out by the Sapper's own word (`WorldEvent::Sabotage`).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::arc::is_boss_round;
use super::elite::{ELITE_TAG, EliteTrait, make_elite};
use super::variety::{Boost, OwedBoost, RoundVariety};
use crate::audio::PlayCue;
use crate::audio::cues::Cue;
use crate::economy::perk::Perk;
use crate::enemies::nav::{Gate, NavGraph, NavState, Node as PathNode, zone_at};
use crate::enemies::request::{Requested, RequestedKind, SpawnAt, SpawnProfile, SpawnZombie};
use crate::enemies::target::{Players, half_height_above_feet, is_up, path_distance};
use crate::enemies::sapper::{Outage, Outages, SabotageKind};
use crate::enemies::zombie::{Dying, Seeking, Zombie, ZombieAssetsParam};
use crate::maps::door::Door;
use crate::maps::fire::{FuelLines, LitMask, blaze_at};
use crate::maps::map::{Layout, MapId, SpawnKind, SpawnPoint};
use crate::maps::shifting::{PieceState, standing_rests};
use crate::maps::surge::{Surge, surge_entries};
use crate::maps::zone::{ActiveZones, ZoneId};
use crate::modifier::{Modifiers, Stat, resolve};
use crate::players::last_stand::LastStand;
use crate::players::player::{LocalPlayer, Locomotion, Player, PlayerCamera};
use crate::players::respawn::{AwaitingRespawn, Disconnected};
use crate::run::round::{CarriesOver, Round, RoundEnded, RoundPhase, RoundStarted, spawn_normal_zombie};
use crate::state::{Choosing, InRun, Paused};
use crate::tuning::*;
use crate::ui::hud::text;
use crate::weapons::ammo_mod::TurnedAlly;

/// The machine a Blackout has put out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Machine {
    MysteryBox,
    Perk(Perk),
    PackAPunch,
}

impl Machine {
    fn of(kind: SabotageKind) -> Option<Self> {
        match kind {
            SabotageKind::MysteryBox => Some(Machine::MysteryBox),
            SabotageKind::Perk(perk) => Some(Machine::Perk(perk)),
            SabotageKind::PackAPunch => Some(Machine::PackAPunch),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Machine::MysteryBox => "Mystery Box",
            Machine::Perk(perk) => perk.name(),
            Machine::PackAPunch => "Pack-a-Punch",
        }
    }
}

/// What a Hotspot asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Hold,
    Hunt,
    Blackout(Machine),
}

impl Kind {
    /// The seconds of standing in its ring that win it. A Hunt has no ring: its meter is the share of
    /// the quarry's health gone.
    fn needed(self) -> f32 {
        match self {
            Kind::Hold => GAUNTLET_HOLD_SECS,
            Kind::Hunt => 1.0,
            Kind::Blackout(_) => GAUNTLET_BLACKOUT_SECS,
        }
    }

    fn time_limit(self) -> f32 {
        match self {
            Kind::Hold => GAUNTLET_HOLD_TIME_LIMIT_SECS,
            Kind::Hunt => GAUNTLET_HUNT_TIME_LIMIT_SECS,
            Kind::Blackout(_) => GAUNTLET_BLACKOUT_TIME_LIMIT_SECS,
        }
    }

    /// How wide its ring is, if it has one.
    fn ring(self) -> Option<f32> {
        match self {
            Kind::Hold => Some(GAUNTLET_HOLD_RADIUS_M),
            Kind::Hunt => None,
            Kind::Blackout(_) => Some(GAUNTLET_BLACKOUT_RADIUS_M),
        }
    }

    /// The word on its marker.
    fn word(self) -> &'static str {
        match self {
            Kind::Hold => "HOLD",
            Kind::Hunt => "HUNT",
            Kind::Blackout(_) => "FIX",
        }
    }

    /// Whether losing it sends Elites next Round. A Blackout's cost is the machine.
    fn owes_elites(self) -> bool {
        !matches!(self, Kind::Blackout(_))
    }
}

/// How a Hotspot stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Open,
    Won,
    /// Its time ran out.
    Lost,
}

/// A Hotspot: where it is, and how it's going. It is what goes over the wire.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub kind: Kind,
    /// The middle of its ring, on the floor, or where the quarry's feet are.
    pub at: [f32; 3],
    /// Its Zone, for its name (`ZoneId`).
    pub zone: u8,
    /// How far its meter has come, of `Kind::needed`.
    pub held: f32,
    /// Seconds left to win it.
    pub left: f32,
    /// Whether a Player is standing in it now.
    pub live: bool,
    pub outcome: Outcome,
}

impl Spot {
    pub fn new(kind: Kind, at: Vec3, zone: ZoneId) -> Self {
        Self { kind, at: at.to_array(), zone: zone.0, held: 0.0, left: kind.time_limit(), live: false, outcome: Outcome::Open }
    }

    pub fn centre(&self) -> Vec3 {
        Vec3::from(self.at)
    }

    /// Whether a Player with their `feet` here stands in the ring, on its floor.
    pub fn covers(&self, feet: Vec3) -> bool {
        let off = feet - self.centre();
        self.kind.ring().is_some_and(|radius| off.xz().length() <= radius) && off.y.abs() <= GAUNTLET_HOLD_REACH_UP_M
    }

    /// How full its meter is, 0 to 1.
    pub fn filled(&self) -> f32 {
        (self.held / self.kind.needed()).clamp(0.0, 1.0)
    }

    /// `dt` seconds pass with a Player in the ring (`live`) or not. The meter never runs back, and
    /// the clock stops while someone is holding, so one reached in time can always be finished.
    pub fn tick(&mut self, dt: f32, live: bool) {
        if self.outcome != Outcome::Open {
            return;
        }
        self.live = live;
        if live {
            self.held += dt;
            if self.held >= self.kind.needed() {
                self.outcome = Outcome::Won;
                self.live = false;
            }
        } else {
            self.left = (self.left - dt).max(0.0);
            if self.left <= 0.0 {
                self.outcome = Outcome::Lost;
            }
        }
    }

    /// `dt` seconds of a Hunt pass with its quarry at `at` in `zone` and `share` of its health left, or
    /// dead at none.
    fn track(&mut self, dt: f32, at: Vec3, zone: ZoneId, share: f32) {
        self.at = at.to_array();
        self.zone = zone.0;
        self.held = (1.0 - share).clamp(0.0, 1.0);
        self.left = (self.left - dt).max(0.0);
        if share <= 0.0 {
            self.outcome = Outcome::Won;
        } else if self.left <= 0.0 {
            self.outcome = Outcome::Lost;
        }
    }

    /// A client runs the clocks on by `dt`, never past where only the Host may take them.
    fn tick_shown(&mut self, dt: f32) {
        if self.outcome != Outcome::Open {
            return;
        }
        if self.live {
            self.held = (self.held + dt).min(self.kind.needed() * 0.999);
        } else {
            self.left = (self.left - dt).max(0.01);
        }
    }
}

/// The Round's Hotspot, if it has one. It stays, decided, until the Round ends.
#[derive(Resource, Debug, Default)]
pub struct Hotspot {
    pub spot: Option<Spot>,
    /// A client's: where it was last told the quarry is, which its marker closes on.
    pub heading: Option<Vec3>,
    /// The Host's: seconds until one starts.
    due: Option<f32>,
    /// The Host's: seconds until the next extra Zombie while it's held.
    spawn_in: f32,
    /// The Host's: the machine a Blackout has put out.
    outage: Option<Outage>,
    /// The Host's: the kinds so far this Run, the last of them last, so none comes twice running.
    last: Option<Kind>,
    /// The Host's: a Hold or a Hunt was missed, and its Elites come as the next Round starts.
    owes_elites: bool,
}

/// Whether Round `round` has a Hotspot: from `GAUNTLET_HOLD_FIRST_ROUND`, but not a Boss's or the
/// Hellhounds' Round, which are events of their own.
pub fn has_hotspot(round: u32, hellhound: bool) -> bool {
    round >= GAUNTLET_HOLD_FIRST_ROUND && !is_boss_round(round) && !hellhound
}

/// Whether a ring can lie at `node`: on open floor inside a Zone, off every Piece that moves, out
/// of every Blaze and pool, and in no Wing the Quarantine can seal.
fn fits(layout: &Layout, graph: &NavGraph, index: usize, node: &PathNode) -> bool {
    let Some(zone) = node.zone else { return false };
    let open = graph.edges.iter().any(|edge| (edge.from == index || edge.to == index) && edge.gate == Gate::Open);
    let every_line = LitMask::first(layout.fuel_lines.len());
    let wet = layout.water.iter().any(|pool| node.at.xz().cmpge(pool.min).all() && node.at.xz().cmple(pool.max).all() && node.at.y < pool.bed + 2.0);
    !node.vent
        && open
        && !wet
        && blaze_at(layout, every_line, node.at).is_none()
        && !layout.wings().iter().any(|wing| wing.zones.contains(&zone))
}

/// Where a Hold goes: a node a ring fits at, in a Zone with no Player in it, that can be walked to
/// from the first of `players` (each their Zone and feet) and is at least `GAUNTLET_HOLD_MIN_WALK_M`
/// from all of them. `shuffle` puts the candidates in the order they're tried.
pub fn pick_spot(
    graph: &NavGraph,
    players: &[(ZoneId, Vec3)],
    nav: NavState,
    shuffle: impl FnOnce(&mut [usize]),
) -> Option<(Vec3, ZoneId)> {
    let layout = graph.map.layout();
    let mut order: Vec<usize> = (0..graph.nodes.len())
        .filter(|&i| {
            let node = &graph.nodes[i];
            fits(layout, graph, i, node)
                && players.iter().all(|&(zone, feet)| node.zone != Some(zone) && feet.distance(node.at) >= GAUNTLET_HOLD_MIN_GAP_M)
        })
        .collect();
    shuffle(&mut order);
    let first = players.first()?.1;
    order
        .into_iter()
        .map(|i| &graph.nodes[i])
        .find(|node| {
            path_distance(graph, first, node.at, nav).is_some()
                && players.iter().all(|&(_, feet)| path_distance(graph, feet, node.at, nav).is_none_or(|walk| walk >= GAUNTLET_HOLD_MIN_WALK_M))
        })
        .and_then(|node| node.zone.map(|zone| (node.at, zone)))
}

/// Puts `items` in a random order.
fn shuffled(items: &mut [usize]) {
    for i in (1..items.len()).rev() {
        items.swap(i, rand::random_range(0..=i));
    }
}

/// Which kind comes next: one of the three at random, never the same as `last`, and no Blackout
/// without a `machine` to put out.
fn draw_kind(last: Option<Kind>, machine: Option<Machine>, roll: f32) -> Kind {
    let kinds: Vec<Kind> = [Some(Kind::Hold), Some(Kind::Hunt), machine.map(Kind::Blackout)]
        .into_iter()
        .flatten()
        .filter(|kind| last.is_none_or(|last| std::mem::discriminant(kind) != std::mem::discriminant(&last)))
        .collect();
    kinds[((roll * kinds.len() as f32) as usize).min(kinds.len() - 1)]
}

/// Where a quarry at `from` runs to: of the nodes a ring would fit at that it can walk to, one at
/// least `GAUNTLET_HUNT_FLEE_M` from every Player, tried in the order `shuffle` puts them, or with
/// none that far, the farthest from them.
fn flee_to(graph: &NavGraph, from: Vec3, players: &[Vec3], nav: NavState, shuffle: impl FnOnce(&mut [usize])) -> Option<Vec3> {
    let layout = graph.map.layout();
    let clear = |at: Vec3| players.iter().map(|feet| feet.distance(at)).fold(f32::MAX, f32::min);
    let mut order: Vec<usize> = (0..graph.nodes.len())
        .filter(|&i| fits(layout, graph, i, &graph.nodes[i]) && graph.nodes[i].at.distance(from) > GAUNTLET_HUNT_ARRIVED_M * 2.0)
        .collect();
    shuffle(&mut order);
    // Those far enough stay in the order they were put in, before the rest, farthest first.
    order.sort_by(|&a, &b| {
        let far = |i: usize| clear(graph.nodes[i].at).min(GAUNTLET_HUNT_FLEE_M);
        far(b).total_cmp(&far(a))
    });
    order.into_iter().map(|i| graph.nodes[i].at).find(|&at| path_distance(graph, from, at, nav).is_some())
}

/// What a won Hotspot adds to the next Offer: a Rarity, or a second pick if a Challenge or a Twist
/// has already raised it.
pub fn hold_reward(owed: &Boost) -> Boost {
    if owed.rarity_bump {
        Boost { extra_picks: 1, ..default() }
    } else {
        Boost { rarity_bump: true, ..default() }
    }
}

pub fn reset(mut commands: Commands) {
    commands.insert_resource(Hotspot::default());
}

/// A Round starts: its Hotspot is due, unless its Challenge would break on going to one, and Elites
/// come for the one missed last Round.
pub fn begin_round(
    mut started: MessageReader<RoundStarted>,
    round: Res<Round>,
    variety: Res<RoundVariety>,
    modifiers: Single<&Modifiers, With<LocalPlayer>>,
    mut hotspot: ResMut<Hotspot>,
    mut spawns: MessageWriter<SpawnZombie>,
) {
    if started.read().count() == 0 {
        return;
    }
    hotspot.spot = None;
    hotspot.outage = None;
    let here = has_hotspot(round.number, round.hellhound.is_some()) && !variety.holds_zone(round.number);
    hotspot.due = here.then_some(GAUNTLET_HOLD_DELAY_SECS);
    if std::mem::take(&mut hotspot.owes_elites) {
        for _ in 0..round.players().max(1) {
            spawns.write(SpawnZombie {
                kind: RequestedKind::Sprinter,
                health_factor: horde_toughness(&modifiers),
                scale: 1.0,
                at: SpawnAt::BarrierInActiveZone,
                holds_round: true,
                profile: SpawnProfile::default(),
                heavyweight: None,
                tag: Some(ELITE_TAG),
                outside_cap: false,
            });
        }
    }
}

/// How much tougher than usual the Horde's Zombies are now. A requested Zombie comes with its health
/// final, so a Hotspot's are asked for this much tougher.
fn horde_toughness(modifiers: &Modifiers) -> f32 {
    resolve(Stat::ZombieHealth, 1.0, &modifiers.0)
}

/// What decides which way is open now, for finding somewhere to put a Hotspot or to run to.
#[derive(SystemParam)]
pub struct Ways<'w, 's> {
    graph: Option<Res<'w, NavGraph>>,
    doors: Query<'w, 's, &'static Door>,
    pieces: Query<'w, 's, &'static PieceState>,
    lines: Option<Res<'w, FuelLines>>,
}

impl Ways<'_, '_> {
    /// Does `f` with the graph and what's passable on it now. `None` without a graph.
    fn with<T>(&self, f: impl FnOnce(&NavGraph, NavState) -> Option<T>) -> Option<T> {
        let graph = self.graph.as_deref()?;
        let open: Vec<_> = self.doors.iter().filter(|door| door.open).filter_map(Door::route).collect();
        let rests = standing_rests(self.pieces.iter().map(|state| (state.id(), state.phase())), graph.map.layout().shifting.len());
        let lit = self.lines.as_ref().map_or(LitMask::NONE, |lines| lines.closed());
        f(graph, NavState::new(&open, &|_| false).with_rests(&rests).with_lit(lit))
    }
}

/// The quarry of a Hunt.
#[derive(Component)]
pub struct Quarry;

/// What the request for a quarry is tagged with (`SpawnZombie::tag`).
const QUARRY_TAG: u32 = 0x5155_4152;

/// The request for a quarry at `at`, tougher for more `players` and by the Horde's own `toughness`.
/// The Round doesn't wait for it.
fn quarry_request(at: Vec3, players: u32, toughness: f32) -> SpawnZombie {
    SpawnZombie {
        kind: RequestedKind::Sprinter,
        health_factor: toughness * (GAUNTLET_HUNT_HEALTH_FACTOR + GAUNTLET_HUNT_HEALTH_PER_EXTRA_PLAYER * players.saturating_sub(1) as f32),
        scale: 1.0,
        at: SpawnAt::Point(at),
        holds_round: false,
        profile: SpawnProfile::default(),
        heavyweight: None,
        tag: Some(QUARRY_TAG),
        outside_cap: false,
    }
}

/// Starts the Round's Hotspot once it's due. With nowhere to put it (every Door shut), it waits.
pub fn open_spot(
    mut commands: Commands,
    mut hotspot: ResMut<Hotspot>,
    round: Res<Round>,
    players: Players,
    modifiers: Single<&Modifiers, With<LocalPlayer>>,
    ways: Ways,
    outages: Outages,
    mut spawns: MessageWriter<SpawnZombie>,
    time: Res<Time>,
) {
    let Some(due) = hotspot.due else { return };
    if round.phase != RoundPhase::Active {
        return;
    }
    let due = due - time.delta_secs();
    hotspot.due = Some(due);
    if due > 0.0 {
        return;
    }
    let up: Vec<(ZoneId, Vec3)> = players.iter().filter(|spot| spot.up).map(|spot| (spot.zone, spot.feet)).collect();
    let picked = ways.with(|graph, nav| {
        let spot = pick_spot(graph, &up, nav, shuffled)?;
        // A machine none of them is by, that they can walk to and no Quarantine can shut away.
        let layout = graph.map.layout();
        let mut machines: Vec<_> = outages
            .open(graph)
            .into_iter()
            .filter_map(|(kind, machine)| {
                let zone = zone_at(graph.map, machine.spot + Vec3::Y * 0.1)?;
                let away = up.iter().all(|&(_, feet)| feet.distance(machine.spot) >= GAUNTLET_HOLD_MIN_GAP_M);
                let shut = layout.wings().iter().any(|wing| wing.zones.contains(&zone));
                let way = up.first().is_some_and(|&(_, feet)| path_distance(graph, feet, machine.spot, nav).is_some());
                (away && !shut && way).then_some((Machine::of(kind)?, machine, zone))
            })
            .collect();
        let machine = (!machines.is_empty()).then(|| machines.swap_remove(rand::random_range(0..machines.len())));
        Some((spot, machine))
    });
    let Some(((at, zone), machine)) = picked else {
        hotspot.due = Some(GAUNTLET_HOLD_RETRY_SECS);
        return;
    };
    let kind = draw_kind(hotspot.last, machine.map(|(machine, ..)| machine), rand::random());
    let (at, zone) = match (kind, machine) {
        (Kind::Blackout(_), Some((_, machine, zone))) => {
            let Some(outage) = outages.put_out(&mut commands, &machine) else {
                hotspot.due = Some(GAUNTLET_HOLD_RETRY_SECS);
                return;
            };
            hotspot.outage = Some(outage);
            (machine.spot, zone)
        }
        (Kind::Hunt, _) => {
            spawns.write(quarry_request(at, round.players(), horde_toughness(&modifiers)));
            (at, zone)
        }
        _ => (at, zone),
    };
    hotspot.due = None;
    hotspot.spawn_in = 0.0;
    hotspot.last = Some(kind);
    hotspot.spot = Some(Spot::new(kind, at, zone));
}

/// Marks the quarry as it spawns: an Elite, so everyone sees its tint, that runs.
pub fn mark_quarry(
    mut commands: Commands,
    new: Query<(Entity, &Zombie, &Transform, &Requested), Added<Requested>>,
    mut cues: MessageWriter<PlayCue>,
) {
    for (entity, zombie, transform, requested) in &new {
        if requested.tag == Some(QUARRY_TAG) {
            make_elite(&mut commands, entity, zombie, transform.translation, EliteTrait::Armoured, &mut cues);
            commands.entity(entity).insert(Quarry);
        }
    }
}

/// Runs the Hunt: the quarry keeps running to somewhere away from the Players, its death or its being
/// Turned wins it, and its time running out lets it get away.
pub fn run_hunt(
    mut commands: Commands,
    mut hotspot: ResMut<Hotspot>,
    quarry: Query<(Entity, &Zombie, &Transform, Option<&Seeking>, Has<Dying>), With<Quarry>>,
    turned: Query<Entity, (With<Quarry>, With<TurnedAlly>)>,
    players: Players,
    ways: Ways,
    mut missing: Local<f32>,
    time: Res<Time>,
) {
    // A Turned one is an ally now, and no quarry of this Hunt or the next.
    for entity in &turned {
        commands.entity(entity).remove::<(Quarry, Seeking)>();
    }
    let Some(mut spot) = hotspot.spot.filter(|spot| spot.outcome == Outcome::Open && spot.kind == Kind::Hunt) else {
        // None outlives its Hunt.
        for (entity, .., dying) in &quarry {
            if !dying {
                commands.entity(entity).despawn();
            }
        }
        *missing = 0.0;
        return;
    };
    if !turned.is_empty() {
        spot.track(0.0, spot.centre(), ZoneId(spot.zone), 0.0);
        hotspot.spot = Some(spot);
        return;
    }
    let Ok((entity, zombie, transform, seeking, dying)) = quarry.single() else {
        // It's a frame or two behind its request. One that never comes, or is gone without a kill, is
        // no Hunt.
        *missing += time.delta_secs();
        if *missing > 1.0 {
            hotspot.spot = None;
        }
        return;
    };
    *missing = 0.0;
    let feet = transform.translation - Vec3::Y * zombie.half_height();
    let share = if dying { 0.0 } else { zombie.health() / zombie.max_health() };
    let zone = ways.graph.as_ref().and_then(|graph| zone_at(graph.map, feet + Vec3::Y * 0.1)).unwrap_or(ZoneId(spot.zone));
    spot.track(time.delta_secs(), feet, zone, share);
    hotspot.owes_elites |= spot.outcome == Outcome::Lost;
    hotspot.spot = Some(spot);
    let arrived = seeking.is_none_or(|goal| goal.0.distance(feet) < GAUNTLET_HUNT_ARRIVED_M);
    if spot.outcome == Outcome::Open && arrived {
        let up: Vec<Vec3> = players.iter().filter(|spot| spot.up).map(|spot| spot.feet).collect();
        if let Some(to) = ways.with(|graph, nav| flee_to(graph, feet, &up, nav, shuffled)) {
            commands.entity(entity).insert(Seeking(to));
        }
    }
}

/// Runs a Hold or a Blackout: a Player who is up, and can shoot, fills its meter by standing in its
/// ring. A machine paid for, or restored by a Sapper's death, is as good.
pub fn run_ring(
    mut commands: Commands,
    outages: Outages,
    mut hotspot: ResMut<Hotspot>,
    players: Query<
        (&Transform, Option<&Locomotion>, Has<LastStand>, Has<AwaitingRespawn>, Has<Disconnected>, Has<Choosing>, Has<Paused>),
        With<Player>,
    >,
    time: Res<Time>,
) {
    let Some(mut hold) = hotspot.spot.filter(|hold| hold.outcome == Outcome::Open && hold.kind != Kind::Hunt) else { return };
    let live = players
        .iter()
        .filter(|&(_, _, last_stand, awaiting, disconnected, choosing, paused)| {
            is_up(last_stand, awaiting, disconnected) && !choosing && !paused
        })
        .any(|(transform, locomotion, ..)| hold.covers(transform.translation - Vec3::Y * half_height_above_feet(locomotion)));
    hold.tick(time.delta_secs(), live);
    if let Some(outage) = hotspot.outage {
        // Put out a frame ago or more: the restore is there by now unless it's been used.
        if hold.outcome == Outcome::Open && hold.left < hold.kind.time_limit() - 0.5 && !outages.is_on(outage) {
            hold.outcome = Outcome::Won;
        }
        if hold.outcome == Outcome::Won {
            outage.end(&mut commands);
        }
        if hold.outcome != Outcome::Open {
            hotspot.outage = None;
        }
    }
    hotspot.owes_elites |= hold.outcome == Outcome::Lost && hold.kind.owes_elites();
    hotspot.spot = Some(hold);
}

/// While a ring is held, extra Zombies come through the windows round it. They're a Surge's: no
/// part of the Horde, so the Round doesn't wait for them, and they drop no Power-ups.
pub fn surge_ring(
    mut commands: Commands,
    mut hotspot: ResMut<Hotspot>,
    round: Res<Round>,
    alive: Query<Has<Surge>, (With<Zombie>, Without<Dying>)>,
    spawn_points: Query<(&Transform, &SpawnPoint)>,
    modifiers: Single<&Modifiers, With<LocalPlayer>>,
    players: Players,
    active: Res<ActiveZones>,
    map: Res<MapId>,
    assets: ZombieAssetsParam,
    time: Res<Time>,
) {
    let Some(hold) = hotspot.spot.filter(|hold| hold.live) else { return };
    hotspot.spawn_in -= time.delta_secs();
    let most = GAUNTLET_HOLD_SURGE_MAX + GAUNTLET_HOLD_SURGE_PER_EXTRA_PLAYER * players.up_count().saturating_sub(1);
    let surging = alive.iter().filter(|&surge| surge).count() as u32;
    let cap = round.alive_cap_with(&modifiers.0);
    if hotspot.spawn_in > 0.0 || surging >= most || alive.iter().count() as u32 >= cap {
        return;
    }
    let near: Vec<ZoneId> = active.0.iter().collect();
    let windows = spawn_points
        .iter()
        .filter(|(_, point)| matches!(point.kind, SpawnKind::Window(_) | SpawnKind::Riser))
        .map(|(transform, point)| (point.zone, (transform.translation, point.kind)));
    let entries = surge_entries(windows, ZoneId(hold.zone), &near, active.0);
    if entries.is_empty() {
        return;
    }
    let (at, kind) = entries[rand::random_range(0..entries.len())];
    let zombie = spawn_normal_zombie(&mut commands, &assets, *map, round.number, &modifiers.0, at, kind);
    commands.entity(zombie).insert((Surge, CarriesOver));
    hotspot.spawn_in = GAUNTLET_HOLD_SURGE_GAP_SECS;
}

/// The Round is over: a won Hotspot pays every Player's next Offer. One still open is let go, with
/// nothing won or owed, though a Blackout's machine stays dead until it's paid for.
pub fn end_round(mut ended: MessageReader<RoundEnded>, mut hotspot: ResMut<Hotspot>, mut owed: Query<&mut OwedBoost>) {
    if ended.read().count() == 0 {
        return;
    }
    hotspot.due = None;
    hotspot.outage = None;
    if hotspot.spot.take().is_some_and(|hold| hold.outcome == Outcome::Won) {
        for mut boost in &mut owed {
            let reward = hold_reward(&boost.0);
            boost.0.merge(reward);
        }
    }
}

/// A client's clocks run on between the Host's words.
pub fn run_shown(mut hotspot: ResMut<Hotspot>, time: Res<Time>) {
    let heading = hotspot.heading;
    if let Some(hold) = &mut hotspot.spot {
        if hold.kind == Kind::Hunt {
            // The marker runs on after the quarry between the Host's words.
            hold.left = (hold.left - time.delta_secs()).max(0.01);
            if let Some(to) = heading {
                hold.at = hold.centre().move_towards(to, GAUNTLET_HUNT_MARKER_SPEED * time.delta_secs()).to_array();
            }
        } else {
            hold.tick_shown(time.delta_secs());
        }
    }
}

/// Everyone hears a Hotspot go up, and how it went.
pub fn announce(hotspot: Res<Hotspot>, mut was: Local<Option<Outcome>>, mut cues: MessageWriter<PlayCue>) {
    let now = hotspot.spot.map(|hold| hold.outcome);
    if *was == now {
        return;
    }
    let cue = match now {
        Some(Outcome::Open) => Some(Cue::BossWarning),
        Some(Outcome::Won) => Some(Cue::ChallengeMet),
        Some(Outcome::Lost) => Some(Cue::ChallengeBreach),
        None => None,
    };
    if let Some(cue) = cue {
        cues.write(PlayCue::new(cue, None));
    }
    *was = now;
}

/// A ring's disc on the floor and the beam over it.
#[derive(Component)]
pub struct SpotMark(Vec3);

const WAITING: Color = Color::srgb(1.0, 0.6, 0.12);
const HOLDING: Color = Color::srgb(0.35, 0.95, 0.45);

/// The Hold's colour: amber until someone is in it, then green.
fn colour_of(hold: &Spot) -> Color {
    if hold.live { HOLDING } else { WAITING }
}

/// Puts the ring and its beam in the world while a Hold is open.
pub fn show_mark(
    mut commands: Commands,
    hotspot: Res<Hotspot>,
    marks: Query<(Entity, &SpotMark, &MeshMaterial3d<StandardMaterial>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // A quarry is its own mark.
    let open = hotspot.spot.filter(|hold| hold.outcome == Outcome::Open && hold.kind.ring().is_some());
    let mut shown = false;
    for (entity, mark, material) in &marks {
        match open {
            Some(hold) if hold.centre() == mark.0 => {
                shown = true;
                let colour = colour_of(&hold).with_alpha(GAUNTLET_HOLD_MARK_ALPHA);
                if materials.get(&material.0).is_some_and(|material| material.base_color != colour)
                    && let Some(mut material) = materials.get_mut(&material.0)
                {
                    material.base_color = colour;
                }
            }
            _ => commands.entity(entity).despawn(),
        }
    }
    let Some((hold, radius)) = open.filter(|_| !shown).and_then(|hold| Some((hold, hold.kind.ring()?))) else { return };
    let material = materials.add(StandardMaterial {
        base_color: colour_of(&hold).with_alpha(GAUNTLET_HOLD_MARK_ALPHA),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    for (mesh, up) in [
        (Mesh::from(Cylinder::new(radius, 0.03)), 0.03),
        (Mesh::from(Cylinder::new(0.12, GAUNTLET_HOLD_BEAM_M)), GAUNTLET_HOLD_BEAM_M / 2.0),
    ] {
        commands.spawn((
            InRun,
            Name::new("Hotspot ring"),
            bevy::light::NotShadowCaster,
            SpotMark(hold.centre()),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(hold.centre() + Vec3::Y * up),
        ));
    }
}

#[derive(Component)]
pub struct SpotPanel;
#[derive(Component)]
pub struct SpotLine;
#[derive(Component)]
pub struct SpotFill;
/// The marker that points at the ring from anywhere, through walls.
#[derive(Component)]
pub struct SpotPointer;

const BAR_PX: f32 = 260.0;
const POINTER_PX: f32 = 120.0;

pub fn spawn_hud(mut commands: Commands) {
    commands
        .spawn((
            InRun,
            SpotPanel,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.0),
                top: px(18.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(4.0),
                ..default()
            },
        ))
        .with_children(|panel| {
            panel.spawn((SpotLine, text("", 22.0, WAITING)));
            panel
                .spawn((
                    Node { width: px(BAR_PX), height: px(10.0), border: UiRect::all(px(2.0)), ..default() },
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.6)),
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                ))
                .with_child((SpotFill, Node { width: percent(0.0), height: percent(100.0), ..default() }, BackgroundColor(HOLDING)));
        });
    commands.spawn((
        InRun,
        SpotPointer,
        text("", 16.0, WAITING),
        TextLayout::justify(Justify::Center),
        Node { position_type: PositionType::Absolute, width: px(POINTER_PX), ..default() },
        Visibility::Hidden,
    ));
}

/// What the HUD says of a Hotspot in the Zone called `zone`.
pub fn spot_line(spot: &Spot, zone: &str) -> String {
    let zone = zone.to_uppercase();
    let left = spot.left.ceil();
    let standing = (spot.kind.needed() - spot.held).max(0.0).ceil();
    match (spot.kind, spot.outcome) {
        (Kind::Hold, Outcome::Won) => "HELD: a better Offer next".into(),
        (Kind::Hunt, Outcome::Won) => "QUARRY DOWN: a better Offer next".into(),
        (Kind::Blackout(machine), Outcome::Won) => format!("{} IS BACK: a better Offer next", machine.name().to_uppercase()),
        (Kind::Hold, Outcome::Lost) => "MISSED: Elites are coming next Round".into(),
        (Kind::Hunt, Outcome::Lost) => "IT GOT AWAY: Elites are coming next Round".into(),
        (Kind::Blackout(machine), Outcome::Lost) => format!("{} IS DEAD until someone pays to restore it", machine.name().to_uppercase()),
        (Kind::Hold, Outcome::Open) if spot.live => format!("HOLD: {standing:.0}s"),
        (Kind::Hold, Outcome::Open) => format!("HOLD THE {zone}: {left:.0}s to get there"),
        (Kind::Hunt, Outcome::Open) => format!("HUNT IT DOWN: {left:.0}s, in the {zone}"),
        (Kind::Blackout(_), Outcome::Open) if spot.live => format!("STAY BY IT: {standing:.0}s"),
        (Kind::Blackout(machine), Outcome::Open) => format!("BLACKOUT: fix {} in {left:.0}s", machine.name()),
    }
}

/// The panel and the marker follow the Hold.
pub fn update_hud(
    hotspot: Res<Hotspot>,
    map: Res<MapId>,
    mut panel: Single<&mut Visibility, (With<SpotPanel>, Without<SpotPointer>)>,
    mut line: Single<(&mut Text, &mut TextColor), (With<SpotLine>, Without<SpotPointer>)>,
    mut fill: Single<&mut Node, (With<SpotFill>, Without<SpotPointer>)>,
    mut pointer: Single<(&mut Text, &mut TextColor, &mut Node, &mut Visibility), With<SpotPointer>>,
    camera: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
) {
    let Some(hold) = hotspot.spot else {
        panel.set_if_neq(Visibility::Hidden);
        pointer.3.set_if_neq(Visibility::Hidden);
        return;
    };
    panel.set_if_neq(Visibility::Inherited);
    let colour = match hold.outcome {
        Outcome::Open => colour_of(&hold),
        Outcome::Won => HOLDING,
        Outcome::Lost => Color::srgb(0.95, 0.25, 0.2),
    };
    let zone = map.layout().zone_ids().find(|zone| zone.0 == hold.zone).map_or("ring", |zone| map.layout().zone_name(zone));
    line.0.0 = spot_line(&hold, zone);
    line.1.0 = colour;
    fill.width = percent(hold.filled() * 100.0);
    // Over the ring or the quarry, unless it's behind the camera, decided, or the Player is holding it.
    let over = hold.centre() + Vec3::Y * 1.6;
    let seen = camera.single().ok().filter(|_| hold.outcome == Outcome::Open).and_then(|(camera, eye)| {
        let ahead = (over - eye.translation()).dot(*eye.forward()) > 0.0;
        let metres = eye.translation().distance(over);
        let at = ahead.then(|| camera.world_to_viewport(eye, over).ok()).flatten()?;
        (metres > hold.kind.ring().unwrap_or(0.0)).then_some((at, metres))
    });
    match seen {
        Some((at, metres)) => {
            pointer.0.0 = format!("{}\n{metres:.0} m", hold.kind.word());
            pointer.1.0 = colour;
            pointer.2.left = px(at.x - POINTER_PX / 2.0);
            pointer.2.top = px(at.y);
            pointer.3.set_if_neq(Visibility::Inherited);
        }
        None => {
            pointer.3.set_if_neq(Visibility::Hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold() -> Spot {
        Spot::new(Kind::Hold, Vec3::new(4.0, 0.0, 2.0), ZoneId(1))
    }

    #[test]
    fn holds_come_from_round_eight_but_not_in_boss_or_hellhound_rounds() {
        assert!(!has_hotspot(GAUNTLET_HOLD_FIRST_ROUND - 1, false));
        assert!(has_hotspot(GAUNTLET_HOLD_FIRST_ROUND, false) && has_hotspot(15, false));
        assert!(!has_hotspot(10, false) && !has_hotspot(20, false), "a Boss's Round is its own event");
        assert!(!has_hotspot(15, true), "and so is the Hellhounds'");
    }

    #[test]
    fn standing_in_it_fills_the_meter_and_stops_the_clock() {
        let mut held = hold();
        held.tick(5.0, false);
        assert_eq!((held.left, held.held), (GAUNTLET_HOLD_TIME_LIMIT_SECS - 5.0, 0.0));
        let left = held.left;
        held.tick(GAUNTLET_HOLD_SECS / 2.0, true);
        assert_eq!((held.left, held.live), (left, true), "the clock waits for whoever is holding");
        held.tick(1.0, false);
        assert!(!held.live && held.held == GAUNTLET_HOLD_SECS / 2.0, "stepping out loses none of the meter");
        held.tick(GAUNTLET_HOLD_SECS / 2.0, true);
        assert_eq!(held.outcome, Outcome::Won);
    }

    #[test]
    fn a_hold_nobody_reaches_in_time_is_lost_for_good() {
        let mut missed = hold();
        missed.tick(GAUNTLET_HOLD_TIME_LIMIT_SECS, false);
        assert_eq!(missed.outcome, Outcome::Lost);
        missed.tick(GAUNTLET_HOLD_SECS, true);
        assert_eq!(missed.outcome, Outcome::Lost);
    }

    #[test]
    fn a_client_never_decides_a_hold_itself() {
        for live in [true, false] {
            let mut shown = Spot { live, ..hold() };
            shown.tick_shown(1000.0);
            assert_eq!(shown.outcome, Outcome::Open);
        }
    }

    #[test]
    fn the_ring_covers_its_own_floor_only() {
        let hold = hold();
        assert!(hold.covers(hold.centre() + Vec3::X * (GAUNTLET_HOLD_RADIUS_M - 0.1)));
        assert!(!hold.covers(hold.centre() + Vec3::X * (GAUNTLET_HOLD_RADIUS_M + 0.1)));
        assert!(!hold.covers(hold.centre() + Vec3::Y * 3.0), "a storey up");
    }

    #[test]
    fn a_won_hold_raises_the_rarity_or_adds_a_pick_if_it_is_raised_already() {
        assert_eq!(hold_reward(&Boost::default()), Boost { rarity_bump: true, ..default() });
        let raised = Boost { rarity_bump: true, ..default() };
        assert_eq!(hold_reward(&raised), Boost { extra_picks: 1, ..default() });
    }

    #[test]
    fn the_next_kind_is_never_the_last_and_a_blackout_needs_a_machine() {
        let machine = Some(Machine::PackAPunch);
        let rolls = || (0..10).map(|i| i as f32 / 10.0);
        for last in [None, Some(Kind::Hold), Some(Kind::Hunt), Some(Kind::Blackout(Machine::MysteryBox))] {
            for roll in rolls() {
                let kind = draw_kind(last, machine, roll);
                assert!(last.is_none_or(|last| std::mem::discriminant(&last) != std::mem::discriminant(&kind)), "{last:?} then {kind:?}");
                assert!(!matches!(draw_kind(last, None, roll), Kind::Blackout(_)), "nothing to put out");
            }
        }
        for kind in [Kind::Hold, Kind::Hunt, Kind::Blackout(Machine::PackAPunch)] {
            assert!(rolls().any(|roll| draw_kind(None, machine, roll) == kind), "{kind:?} never comes");
        }
    }

    #[test]
    fn a_hunt_is_won_by_the_kill_and_lost_to_the_clock() {
        let start = Spot::new(Kind::Hunt, Vec3::ZERO, ZoneId(1));
        let mut hunt = start;
        hunt.track(1.0, Vec3::X * 5.0, ZoneId(2), 0.4);
        assert_eq!((hunt.centre(), hunt.zone, hunt.outcome), (Vec3::X * 5.0, 2, Outcome::Open));
        assert!((hunt.filled() - 0.6).abs() < 1e-5, "the meter is the health gone");
        hunt.track(1.0, Vec3::X, ZoneId(2), 0.0);
        assert_eq!(hunt.outcome, Outcome::Won);
        let mut away = start;
        away.track(GAUNTLET_HUNT_TIME_LIMIT_SECS, Vec3::X, ZoneId(2), 0.01);
        assert_eq!(away.outcome, Outcome::Lost);
        assert!(!start.covers(Vec3::ZERO), "there's no ring to stand in");
    }

    #[test]
    fn a_missed_blackout_costs_the_machine_and_the_others_elites() {
        assert!(Kind::Hold.owes_elites() && Kind::Hunt.owes_elites());
        assert!(!Kind::Blackout(Machine::PackAPunch).owes_elites());
    }

    /// A quarry has somewhere to run on every shipped Map, away from the Players where it can be.
    #[test]
    fn a_quarry_runs_away_from_the_players_on_every_map() {
        for map in MapId::ALL {
            let layout = map.layout();
            let graph = NavGraph::new(map);
            let gates: Vec<_> = graph
                .edges
                .iter()
                .filter_map(|edge| match edge.gate {
                    Gate::Door(a, b) | Gate::DoorDrop(a, b) => Some((a, b)),
                    _ => None,
                })
                .collect();
            let rests = vec![Some(0); layout.shifting.len()];
            let nav = NavState::new(&gates, &|_| false).with_rests(&rests).with_lit(LitMask::first(layout.fuel_lines.len()));
            let start = layout.seat_start(0);
            let to = flee_to(&graph, start, &[start], nav, |_| {}).unwrap_or_else(|| panic!("{}: nowhere to run", layout.name));
            assert!(to.distance(start) >= GAUNTLET_HUNT_FLEE_M, "{}: {to}", layout.name);
        }
    }

    /// On every shipped Map with its Doors bought there's somewhere to put a Spot, away from the
    /// start, whichever candidate comes first; and with every Door shut none lands past one.
    #[test]
    fn every_map_has_somewhere_to_hold_that_the_players_can_walk_to() {
        for map in MapId::ALL {
            let layout = map.layout();
            let graph = NavGraph::new(map);
            let start = layout.seat_start(0);
            let players = [(layout.start_zone(), start)];
            let gates: Vec<_> = graph
                .edges
                .iter()
                .filter_map(|edge| match edge.gate {
                    Gate::Door(a, b) | Gate::DoorDrop(a, b) => Some((a, b)),
                    _ => None,
                })
                .collect();
            let rests = vec![Some(0); layout.shifting.len()];
            let lit = LitMask::first(layout.fuel_lines.len());
            for turn in 0..6 {
                let nav = NavState::new(&gates, &|_| false).with_rests(&rests).with_lit(lit);
                let (at, zone) = pick_spot(&graph, &players, nav, |order| {
                    let by = turn * order.len() / 6;
                    order.rotate_left(by);
                })
                .unwrap_or_else(|| panic!("{}: nowhere to Hold", layout.name));
                assert!(zone != layout.start_zone() && at.distance(start) >= GAUNTLET_HOLD_MIN_GAP_M, "{}: {at}", layout.name);
                assert!(path_distance(&graph, start, at, nav).is_some(), "{}: no way to {at}", layout.name);
            }
            let shut = NavState::new(&[], &|_| false).with_rests(&rests).with_lit(lit);
            if let Some((at, _)) = pick_spot(&graph, &players, shut, |_| {}) {
                assert!(path_distance(&graph, start, at, shut).is_some(), "{}: past a shut Door", layout.name);
            }
        }
    }
}

/// Hunts and Blackouts in the running simulation, on the Greybox with every Door open.
#[cfg(test)]
mod sim_tests {
    use super::*;
    use crate::economy::buy::{HoldPurchased, Purchased};
    use crate::enemies::request::RequestPlugin;
    use crate::enemies::sapper::{Sabotaged, prune_restores, restore_bought};
    use crate::enemies::zombie::headless::Sim;
    use crate::enemies::zombie::{Attack, DamageZombie, HitZone};
    use crate::maps::power::Power;
    use crate::modifier::{Effect, Modifier, Source};
    use crate::weapons::mystery_box::MysteryBox;
    use bevy::ecs::system::RunSystemOnce;

    fn sim() -> Sim {
        let mut sim = Sim::new(30.0, |app| {
            app.add_plugins(RequestPlugin)
                .insert_resource(Round::in_progress(9))
                .insert_resource(ActiveZones(crate::maps::zone::ZoneSet::everything()))
                .insert_resource(Hotspot { due: Some(0.0), ..default() })
                .init_resource::<Power>()
                .add_systems(Startup, crate::enemies::sapper::load_assets)
                .init_resource::<crate::maps::teleporter::Teleporter>()
                .add_message::<PlayCue>()
                .add_message::<HoldPurchased>()
                .add_message::<Purchased>()
                .add_systems(Update, (open_spot, mark_quarry, run_hunt, run_ring, restore_bought, prune_restores).chain());
        });
        // Every Door bought and out of the way.
        let world = sim.world_mut();
        let doors: Vec<Entity> = world.query_filtered::<Entity, With<Door>>().iter(world).collect();
        for door in doors {
            let mut entity = world.entity_mut(door);
            entity.get_mut::<Door>().unwrap().open = true;
            entity.remove::<avian3d::prelude::Collider>();
        }
        sim
    }

    fn spot(sim: &mut Sim) -> Option<Spot> {
        sim.world_mut().resource::<Hotspot>().spot
    }

    /// Starts Hotspots over until one is of a kind `wanted`.
    fn start(sim: &mut Sim, last: Kind, wanted: impl Fn(Kind) -> bool) -> Spot {
        for _ in 0..60 {
            *sim.world_mut().resource_mut::<Hotspot>() = Hotspot { due: Some(0.0), last: Some(last), ..default() };
            sim.run(3);
            if let Some(spot) = spot(sim).filter(|spot| wanted(spot.kind)) {
                return spot;
            }
            assert!(spot(sim).is_some(), "nothing started");
        }
        panic!("the kind never came");
    }

    fn quarry(sim: &mut Sim) -> Option<(Entity, Vec3)> {
        let world = sim.world_mut();
        world.query_filtered::<(Entity, &Transform), (With<Quarry>, Without<Dying>)>().iter(world).map(|(entity, at)| (entity, at.translation)).next()
    }

    #[test]
    fn a_quarry_runs_and_its_kill_wins_the_hunt() {
        let mut sim = sim();
        start(&mut sim, Kind::Hold, |kind| kind == Kind::Hunt);
        let (entity, from) = quarry(&mut sim).expect("the quarry came");
        assert!(sim.world_mut().get::<crate::run::gauntlet::Elite>(entity).is_some(), "it's an Elite, tinted on every machine");
        let mut ran: f32 = 0.0;
        for _ in 0..10 {
            sim.run(30);
            ran = ran.max(quarry(&mut sim).expect("still running").1.distance(from));
        }
        assert!(ran > 6.0, "it ran {ran} m in 10 s");
        let marked = spot(&mut sim).unwrap().centre();
        let at = quarry(&mut sim).unwrap().1;
        assert!(marked.distance(at) < 1.5, "marked at {marked}, but it's at {at}");
        sim.send(DamageZombie { player: None, zombie: entity, damage: f32::INFINITY, zone: HitZone::Torso, attack: Attack::Bullet });
        sim.run(3);
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Won);
        assert!(!sim.world_mut().resource::<Hotspot>().owes_elites);
    }

    #[test]
    fn a_quarry_that_gets_away_is_gone_and_owes_elites() {
        let mut sim = sim();
        start(&mut sim, Kind::Hold, |kind| kind == Kind::Hunt);
        sim.world_mut().resource_mut::<Hotspot>().spot.as_mut().unwrap().left = 0.05;
        sim.run(10);
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Lost);
        assert!(quarry(&mut sim).is_none(), "it has left the Map");
        assert!(sim.world_mut().resource::<Hotspot>().owes_elites);
    }

    /// The Greybox with one Mystery Box, off by a far path node, gone dark. Its machine and the Spot.
    fn blackout() -> (Sim, Entity, Spot) {
        let mut sim = sim();
        let players = MapId::Greybox.layout().seat_start(0);
        let far = NavGraph::new(MapId::Greybox)
            .nodes
            .iter()
            .filter(|node| node.zone.is_some() && !node.vent && node.at.y.abs() < 0.1)
            .map(|node| node.at)
            .max_by(|a, b| a.distance(players).total_cmp(&b.distance(players)))
            .unwrap();
        let machine = sim.world_mut().spawn((MysteryBox { location: 0, price: 950, teddy: true, state: crate::weapons::mystery_box::BoxState::Idle }, Transform::from_translation(far))).id();
        let spot = start(&mut sim, Kind::Hunt, |kind| matches!(kind, Kind::Blackout(_)));
        assert_eq!(spot.kind, Kind::Blackout(Machine::MysteryBox));
        (sim, machine, spot)
    }

    fn dead(sim: &mut Sim, machine: Entity) -> bool {
        sim.world_mut().get::<Sabotaged>(machine).is_some()
    }

    #[test]
    fn standing_by_a_dead_machine_brings_it_back() {
        let (mut sim, machine, at) = blackout();
        assert!(dead(&mut sim, machine));
        let world = sim.world_mut();
        let player = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
        world.get_mut::<Transform>(player).unwrap().translation = at.centre() + Vec3::Y * half_height_above_feet(None);
        let frames = sim.frames(GAUNTLET_BLACKOUT_SECS + 0.5);
        sim.run(frames);
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Won);
        assert!(!dead(&mut sim, machine), "and the machine works again");
    }

    #[test]
    fn a_blackout_nobody_fixes_leaves_the_machine_dead_until_it_is_paid_for() {
        let (mut sim, machine, _) = blackout();
        sim.world_mut().resource_mut::<Hotspot>().spot.as_mut().unwrap().left = 0.05;
        sim.run(10);
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Lost);
        assert!(!sim.world_mut().resource::<Hotspot>().owes_elites, "the machine is the cost");
        assert!(dead(&mut sim, machine));
        pay(&mut sim);
        assert!(!dead(&mut sim, machine));
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Lost, "too late to win it");
    }

    #[test]
    fn paying_in_time_wins_a_blackout() {
        let (mut sim, machine, _) = blackout();
        sim.run(30);
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Open, "still out, and nobody has paid");
        pay(&mut sim);
        assert!(!dead(&mut sim, machine));
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Won);
    }

    /// Holds the restore to its end, paid.
    fn pay(sim: &mut Sim) {
        let world = sim.world_mut();
        let player = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
        let buyable = world.query_filtered::<Entity, With<crate::enemies::sapper::Restore>>().iter(world).last().expect("a restore to pay for");
        world.write_message(HoldPurchased { player, buyable });
        sim.run(3);
    }

    /// A Turned quarry is off the Horde's side for good, and as good as killed.
    #[test]
    fn turning_the_quarry_wins_the_hunt_and_only_that_one() {
        let mut sim = sim();
        start(&mut sim, Kind::Hold, |kind| kind == Kind::Hunt);
        let (entity, _) = quarry(&mut sim).expect("the quarry came");
        // What the Turned Ammo Mod does to a Zombie.
        sim.world_mut().entity_mut(entity).remove::<Zombie>().insert(crate::weapons::ammo_mod::TurnedAlly::default());
        sim.run(60);
        assert_eq!(spot(&mut sim).map(|spot| spot.outcome), Some(Outcome::Won));
        assert!(!sim.world_mut().resource::<Hotspot>().owes_elites);
        assert!(sim.world_mut().get_entity(entity).is_ok(), "it fights on as an ally");
        start(&mut sim, Kind::Hold, |kind| kind == Kind::Hunt);
        sim.run(5);
        assert_eq!(spot(&mut sim).unwrap().outcome, Outcome::Open, "the old quarry doesn't win the next Hunt");
    }

    /// A Fire Sale's extra Box goes when the sale does, which would end its Blackout for nothing.
    #[test]
    fn a_blackout_never_takes_a_fire_sales_extra_box() {
        let (mut sim, machine, _) = blackout();
        let extra = |sim: &mut Sim| {
            let graph = NavGraph::new(MapId::Greybox);
            sim.world_mut().entity_mut(machine).remove::<Sabotaged>();
            sim.world_mut().run_system_once(move |outages: Outages| outages.open(&graph).len()).unwrap()
        };
        assert_eq!(extra(&mut sim), 1, "the Box that stays can go out");
        sim.world_mut().entity_mut(machine).insert(crate::economy::power_up::FireSaleBox);
        assert_eq!(extra(&mut sim), 0);
    }

    fn tougher(sim: &mut Sim) {
        let world = sim.world_mut();
        let mut modifiers = world.query_filtered::<&mut Modifiers, With<LocalPlayer>>().single_mut(world).unwrap();
        modifiers.0.push(Modifier { stat: Stat::ZombieHealth, source: Source("Thick Hide"), effect: Effect::Mult(1.35) });
    }

    /// The health a quarry comes with, once `change` has been made to the world.
    fn quarry_health(change: impl FnOnce(&mut Sim)) -> f32 {
        let mut sim = sim();
        sim.world_mut().insert_resource(Round::for_bench(9, 1));
        change(&mut sim);
        start(&mut sim, Kind::Hold, |kind| kind == Kind::Hunt);
        let entity = quarry(&mut sim).expect("the quarry came").0;
        sim.world_mut().get::<Zombie>(entity).unwrap().max_health()
    }

    #[test]
    fn a_quarry_is_as_tough_as_the_horde_is_made_and_sized_for_the_rounds_players() {
        let usual = quarry_health(|_| {});
        assert!((quarry_health(tougher) / usual - 1.35).abs() < 1e-3);
        let dropped = quarry_health(|sim| {
            sim.world_mut().spawn((Player, Modifiers::default(), Disconnected::default()));
        });
        assert_eq!(dropped, usual, "a Player who has dropped makes it no tougher");
        let two = quarry_health(|sim| sim.world_mut().insert_resource(Round::for_bench(9, 2)));
        assert!(two > usual);
    }

    #[test]
    fn owed_elites_are_one_a_player_in_the_round_and_as_tough_as_the_horde() {
        let mut sim = sim();
        tougher(&mut sim);
        sim.world_mut().insert_resource(Round::for_bench(9, 1));
        sim.world_mut().spawn((Player, Modifiers::default(), Disconnected::default()));
        *sim.world_mut().resource_mut::<Hotspot>() = Hotspot { owes_elites: true, ..default() };
        sim.world_mut().init_resource::<RoundVariety>();
        sim.world_mut().init_resource::<Messages<RoundStarted>>();
        sim.world_mut().write_message(RoundStarted);
        sim.world_mut().run_system_once(begin_round).unwrap();
        let sent: Vec<_> = sim.world_mut().resource_mut::<Messages<SpawnZombie>>().drain().collect();
        assert_eq!(sent.len(), 1);
        assert_eq!((sent[0].tag, sent[0].health_factor), (Some(ELITE_TAG), 1.35));
    }

    #[test]
    fn a_round_to_hold_your_zone_through_has_no_hotspot() {
        use crate::run::gauntlet::variety::ChallengeKind;
        let mut sim = sim();
        sim.world_mut().init_resource::<Messages<RoundStarted>>();
        for (round, kind, due) in [
            (9, ChallengeKind::HoldTheLine, false),
            (9, ChallengeKind::Standstill, false),
            (9, ChallengeKind::CleanShots, true),
            // One chosen for another Round says nothing of this one.
            (8, ChallengeKind::HoldTheLine, true),
        ] {
            sim.world_mut().insert_resource(RoundVariety::with_challenge(round, kind));
            *sim.world_mut().resource_mut::<Hotspot>() = Hotspot::default();
            sim.world_mut().write_message(RoundStarted);
            sim.world_mut().run_system_once(begin_round).unwrap();
            assert_eq!(sim.world_mut().resource::<Hotspot>().due.is_some(), due, "{kind:?} chosen for Round {round}");
        }
    }
}

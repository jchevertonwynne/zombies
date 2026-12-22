//! Hotspots: a timed event somewhere the Players aren't, so a Round can't be spent running one
//! circle. The first kind is the Hold: get to a marked ring in time and stand in it until its meter
//! fills, while extra Zombies come at whoever does. Winning one betters the next Offer. Missing one
//! sends an Elite after the team as the next Round starts.
//!
//! The Host picks the ring, runs its clocks and judges it. A client is told the state (see
//! `net::world::hotspot`) and runs the clocks on between tellings, so the ring, the HUD and the
//! cues here run the same on every machine.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::arc::is_boss_round;
use super::elite::ELITE_TAG;
use super::variety::{Boost, OwedBoost};
use crate::audio::PlayCue;
use crate::audio::cues::Cue;
use crate::enemies::nav::{Gate, NavGraph, NavState, Node as PathNode};
use crate::enemies::request::{RequestedKind, SpawnAt, SpawnProfile, SpawnZombie};
use crate::enemies::target::{Players, half_height_above_feet, is_up, path_distance};
use crate::enemies::zombie::{Dying, Zombie, ZombieAssetsParam};
use crate::maps::door::Door;
use crate::maps::fire::{FuelLines, LitMask, blaze_at};
use crate::maps::map::{Layout, MapId, SpawnKind, SpawnPoint};
use crate::maps::shifting::{PieceState, standing_rests};
use crate::maps::surge::{Surge, surge_entries};
use crate::maps::zone::{ActiveZones, ZoneId};
use crate::modifier::{Modifiers, Stat, resolve_count};
use crate::players::last_stand::LastStand;
use crate::players::player::{LocalPlayer, Locomotion, Player, PlayerCamera};
use crate::players::respawn::{AwaitingRespawn, Disconnected};
use crate::run::round::{CarriesOver, Round, RoundEnded, RoundPhase, RoundStarted, spawn_normal_zombie};
use crate::state::{Choosing, InRun, Paused};
use crate::tuning::*;
use crate::ui::hud::text;

/// How a Hold stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Open,
    Won,
    /// Its time ran out.
    Lost,
}

/// A Hold: its ring, and how it's going. It is what goes over the wire.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hold {
    /// The middle of the ring, on the floor.
    pub at: [f32; 3],
    /// Its Zone, for its name (`ZoneId`).
    pub zone: u8,
    /// Seconds stood in it, of `GAUNTLET_HOLD_SECS`.
    pub held: f32,
    /// Seconds left to win it.
    pub left: f32,
    /// Whether a Player is standing in it now.
    pub live: bool,
    pub outcome: Outcome,
}

impl Hold {
    pub fn new(at: Vec3, zone: ZoneId) -> Self {
        Self { at: at.to_array(), zone: zone.0, held: 0.0, left: GAUNTLET_HOLD_TIME_LIMIT_SECS, live: false, outcome: Outcome::Open }
    }

    pub fn centre(&self) -> Vec3 {
        Vec3::from(self.at)
    }

    /// Whether a Player with their `feet` here stands in the ring, on its floor.
    pub fn covers(&self, feet: Vec3) -> bool {
        let off = feet - self.centre();
        off.xz().length() <= GAUNTLET_HOLD_RADIUS_M && off.y.abs() <= GAUNTLET_HOLD_REACH_UP_M
    }

    /// How full its meter is, 0 to 1.
    pub fn filled(&self) -> f32 {
        (self.held / GAUNTLET_HOLD_SECS).clamp(0.0, 1.0)
    }

    /// `dt` seconds pass with a Player in the ring (`live`) or not. The meter never runs back, and
    /// the clock stops while someone is holding, so a Hold reached in time can always be finished.
    pub fn tick(&mut self, dt: f32, live: bool) {
        if self.outcome != Outcome::Open {
            return;
        }
        self.live = live;
        if live {
            self.held += dt;
            if self.held >= GAUNTLET_HOLD_SECS {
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

    /// A client runs the clocks on by `dt`, never past where only the Host may take them.
    fn tick_shown(&mut self, dt: f32) {
        if self.outcome != Outcome::Open {
            return;
        }
        if self.live {
            self.held = (self.held + dt).min(GAUNTLET_HOLD_SECS * 0.999);
        } else {
            self.left = (self.left - dt).max(0.01);
        }
    }
}

/// The Round's Hotspot, if it has one. It stays, decided, until the Round ends.
#[derive(Resource, Debug, Default)]
pub struct Hotspot {
    pub hold: Option<Hold>,
    /// The Host's: seconds until one starts.
    due: Option<f32>,
    /// The Host's: seconds until the next extra Zombie while it's held.
    spawn_in: f32,
    /// The Host's: a Hold was missed, and its Elites come as the next Round starts.
    owes_elites: bool,
}

/// Whether Round `round` has a Hold: from `GAUNTLET_HOLD_FIRST_ROUND`, but not a Boss's or the
/// Hellhounds' Round, which are events of their own.
pub fn has_hold(round: u32, hellhound: bool) -> bool {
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

/// What a won Hold adds to the next Offer: a Rarity, or a second pick if a Challenge or a Twist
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

/// A Round starts: its Hold is due, and Elites come for the one missed last Round.
pub fn begin_round(
    mut started: MessageReader<RoundStarted>,
    round: Res<Round>,
    players: Query<(), With<Player>>,
    mut hotspot: ResMut<Hotspot>,
    mut spawns: MessageWriter<SpawnZombie>,
) {
    if started.read().count() == 0 {
        return;
    }
    hotspot.hold = None;
    hotspot.due = has_hold(round.number, round.hellhound.is_some()).then_some(GAUNTLET_HOLD_DELAY_SECS);
    if std::mem::take(&mut hotspot.owes_elites) {
        for _ in 0..players.iter().count().max(1) {
            spawns.write(SpawnZombie {
                kind: RequestedKind::Sprinter,
                health_factor: 1.0,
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

/// Puts the Round's Hold down once it's due. With nowhere to put it (every Door shut), it waits.
pub fn open_hold(
    mut hotspot: ResMut<Hotspot>,
    round: Res<Round>,
    graph: Option<Res<NavGraph>>,
    players: Players,
    doors: Query<&Door>,
    pieces: Query<&PieceState>,
    lines: Option<Res<FuelLines>>,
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
    let Some(graph) = graph else { return };
    let up: Vec<(ZoneId, Vec3)> = players.iter().filter(|spot| spot.up).map(|spot| (spot.zone, spot.feet)).collect();
    let open: Vec<_> = doors.iter().filter(|door| door.open).filter_map(Door::route).collect();
    let rests = standing_rests(pieces.iter().map(|state| (state.id(), state.phase())), graph.map.layout().shifting.len());
    let nav = NavState::new(&open, &|_| false).with_rests(&rests).with_lit(lines.map_or(LitMask::NONE, |lines| lines.closed()));
    match pick_spot(&graph, &up, nav, shuffled) {
        Some((at, zone)) => {
            hotspot.due = None;
            hotspot.spawn_in = 0.0;
            hotspot.hold = Some(Hold::new(at, zone));
        }
        None => hotspot.due = Some(GAUNTLET_HOLD_RETRY_SECS),
    }
}

/// Runs the Hold: a Player who is up, and can shoot, fills its meter by standing in it.
pub fn run_hold(
    mut hotspot: ResMut<Hotspot>,
    players: Query<
        (&Transform, Option<&Locomotion>, Has<LastStand>, Has<AwaitingRespawn>, Has<Disconnected>, Has<Choosing>, Has<Paused>),
        With<Player>,
    >,
    time: Res<Time>,
) {
    let Some(mut hold) = hotspot.hold.filter(|hold| hold.outcome == Outcome::Open) else { return };
    let live = players
        .iter()
        .filter(|&(_, _, last_stand, awaiting, disconnected, choosing, paused)| {
            is_up(last_stand, awaiting, disconnected) && !choosing && !paused
        })
        .any(|(transform, locomotion, ..)| hold.covers(transform.translation - Vec3::Y * half_height_above_feet(locomotion)));
    hold.tick(time.delta_secs(), live);
    hotspot.owes_elites |= hold.outcome == Outcome::Lost;
    hotspot.hold = Some(hold);
}

/// While a Hold is held, extra Zombies come through the windows round it. They're a Surge's: no
/// part of the Horde, so the Round doesn't wait for them, and they drop no Power-ups.
pub fn surge_hold(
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
    let Some(hold) = hotspot.hold.filter(|hold| hold.live) else { return };
    hotspot.spawn_in -= time.delta_secs();
    let most = GAUNTLET_HOLD_SURGE_MAX + GAUNTLET_HOLD_SURGE_PER_EXTRA_PLAYER * players.up_count().saturating_sub(1);
    let surging = alive.iter().filter(|&surge| surge).count() as u32;
    let cap = resolve_count(Stat::AliveCap, round.alive_cap(), &modifiers.0);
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

/// The Round is over: a won Hold pays every Player's next Offer. One still open is let go, with
/// nothing won or owed.
pub fn end_round(mut ended: MessageReader<RoundEnded>, mut hotspot: ResMut<Hotspot>, mut owed: Query<&mut OwedBoost>) {
    if ended.read().count() == 0 {
        return;
    }
    hotspot.due = None;
    if hotspot.hold.take().is_some_and(|hold| hold.outcome == Outcome::Won) {
        for mut boost in &mut owed {
            let reward = hold_reward(&boost.0);
            boost.0.merge(reward);
        }
    }
}

/// A client's clocks run on between the Host's words.
pub fn run_shown_hold(mut hotspot: ResMut<Hotspot>, time: Res<Time>) {
    if let Some(hold) = &mut hotspot.hold {
        hold.tick_shown(time.delta_secs());
    }
}

/// Everyone hears a Hold go up, and how it went.
pub fn announce(hotspot: Res<Hotspot>, mut was: Local<Option<Outcome>>, mut cues: MessageWriter<PlayCue>) {
    let now = hotspot.hold.map(|hold| hold.outcome);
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

/// The ring's disc on the floor and the beam over it.
#[derive(Component)]
pub struct HoldMark(Vec3);

const WAITING: Color = Color::srgb(1.0, 0.6, 0.12);
const HOLDING: Color = Color::srgb(0.35, 0.95, 0.45);

/// The Hold's colour: amber until someone is in it, then green.
fn colour_of(hold: &Hold) -> Color {
    if hold.live { HOLDING } else { WAITING }
}

/// Puts the ring and its beam in the world while a Hold is open.
pub fn show_mark(
    mut commands: Commands,
    hotspot: Res<Hotspot>,
    marks: Query<(Entity, &HoldMark, &MeshMaterial3d<StandardMaterial>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let open = hotspot.hold.filter(|hold| hold.outcome == Outcome::Open);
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
    let Some(hold) = open.filter(|_| !shown) else { return };
    let material = materials.add(StandardMaterial {
        base_color: colour_of(&hold).with_alpha(GAUNTLET_HOLD_MARK_ALPHA),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    for (mesh, up) in [
        (Mesh::from(Cylinder::new(GAUNTLET_HOLD_RADIUS_M, 0.03)), 0.03),
        (Mesh::from(Cylinder::new(0.12, GAUNTLET_HOLD_BEAM_M)), GAUNTLET_HOLD_BEAM_M / 2.0),
    ] {
        commands.spawn((
            InRun,
            Name::new("Hold ring"),
            bevy::light::NotShadowCaster,
            HoldMark(hold.centre()),
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(hold.centre() + Vec3::Y * up),
        ));
    }
}

#[derive(Component)]
pub struct HoldPanel;
#[derive(Component)]
pub struct HoldLine;
#[derive(Component)]
pub struct HoldFill;
/// The marker that points at the ring from anywhere, through walls.
#[derive(Component)]
pub struct HoldPointer;

const BAR_PX: f32 = 260.0;
const POINTER_PX: f32 = 120.0;

pub fn spawn_hud(mut commands: Commands) {
    commands
        .spawn((
            InRun,
            HoldPanel,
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
            panel.spawn((HoldLine, text("", 22.0, WAITING)));
            panel
                .spawn((
                    Node { width: px(BAR_PX), height: px(10.0), border: UiRect::all(px(2.0)), ..default() },
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.6)),
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                ))
                .with_child((HoldFill, Node { width: percent(0.0), height: percent(100.0), ..default() }, BackgroundColor(HOLDING)));
        });
    commands.spawn((
        InRun,
        HoldPointer,
        text("", 16.0, WAITING),
        TextLayout::justify(Justify::Center),
        Node { position_type: PositionType::Absolute, width: px(POINTER_PX), ..default() },
        Visibility::Hidden,
    ));
}

/// What the HUD says of a Hold in the Zone called `zone`.
pub fn hold_line(hold: &Hold, zone: &str) -> String {
    match hold.outcome {
        Outcome::Won => "HELD: a better Offer next".into(),
        Outcome::Lost => "MISSED: Elites are coming next Round".into(),
        Outcome::Open if hold.live => format!("HOLD: {:.0}s", (GAUNTLET_HOLD_SECS - hold.held).max(0.0).ceil()),
        Outcome::Open => format!("HOLD THE {}: {:.0}s to get there", zone.to_uppercase(), hold.left.ceil()),
    }
}

/// The panel and the marker follow the Hold.
pub fn update_hud(
    hotspot: Res<Hotspot>,
    map: Res<MapId>,
    mut panel: Single<&mut Visibility, (With<HoldPanel>, Without<HoldPointer>)>,
    mut line: Single<(&mut Text, &mut TextColor), (With<HoldLine>, Without<HoldPointer>)>,
    mut fill: Single<&mut Node, (With<HoldFill>, Without<HoldPointer>)>,
    mut pointer: Single<(&mut Text, &mut TextColor, &mut Node, &mut Visibility), With<HoldPointer>>,
    camera: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
) {
    let Some(hold) = hotspot.hold else {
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
    line.0.0 = hold_line(&hold, zone);
    line.1.0 = colour;
    fill.width = percent(hold.filled() * 100.0);
    // Over the ring, unless it's behind the camera, decided, or the Player is holding it.
    let over = hold.centre() + Vec3::Y * 1.6;
    let seen = camera.single().ok().filter(|_| hold.outcome == Outcome::Open).and_then(|(camera, eye)| {
        let ahead = (over - eye.translation()).dot(*eye.forward()) > 0.0;
        let metres = eye.translation().distance(over);
        let at = ahead.then(|| camera.world_to_viewport(eye, over).ok()).flatten()?;
        (metres > GAUNTLET_HOLD_RADIUS_M).then_some((at, metres))
    });
    match seen {
        Some((at, metres)) => {
            pointer.0.0 = format!("HOLD\n{metres:.0} m");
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

    fn hold() -> Hold {
        Hold::new(Vec3::new(4.0, 0.0, 2.0), ZoneId(1))
    }

    #[test]
    fn holds_come_from_round_eight_but_not_in_boss_or_hellhound_rounds() {
        assert!(!has_hold(GAUNTLET_HOLD_FIRST_ROUND - 1, false));
        assert!(has_hold(GAUNTLET_HOLD_FIRST_ROUND, false) && has_hold(15, false));
        assert!(!has_hold(10, false) && !has_hold(20, false), "a Boss's Round is its own event");
        assert!(!has_hold(15, true), "and so is the Hellhounds'");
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
            let mut shown = Hold { live, ..hold() };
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

    /// On every shipped Map with its Doors bought there's somewhere to put a Hold, away from the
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

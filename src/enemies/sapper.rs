//! The Sapper: an original mini-boss on a counter of its own. After a warning it comes through a
//! window, tearing every Plank off in one blow, and walks to the system nearest the Player to
//! Sabotage it: the Box, a powered Perk machine (never Quick Revive), a Trap, the Teleporter or
//! Pack-a-Punch. A Sabotaged system goes dead, and its Prompt becomes a hold to restore it for
//! `SAPPER_RESTORE_PRICE`, until the Sapper dies and everything comes back. On a Map with
//! Generators it goes first for the Held Generator nearest the Player and takes it: the Generator
//! is Lost, and stays Lost after the Sapper dies, until a Player Reclaims it.
//!
//! It wears a helmet that turns Headshots into body hits until it has lost a share of its health,
//! slams the Player in front of it, shrugs off the Nuke, Insta-Kill, Monkey Bombs and the
//! Teleporter's kills, takes only a share of its health from a Trap or an Ammo Mod, and is
//! stunned by the Thundergun. It's never cleaned up: stuck, it's moved on toward its target. It
//! carries over between Rounds with its health and helmet, and every death drops a Power-up.

#[cfg(test)]
use crate::maps::map::zones;
use bevy::prelude::*;
use bevy_transform_interpolation::TranslationEasingState;

use crate::audio::cues::Cue;
use crate::authority::HostSimulation;
use crate::maps::barrier::{Barriers, Entering};
use crate::economy::buy::{Buyable, HoldBuy, HoldPurchased};
use crate::maps::door::Door;
use crate::maps::map::{MapId, SpawnKind, SpawnPoint};
use crate::weapons::mystery_box::{BoxState, MysteryBox, box_use_point};
use crate::enemies::nav::{NavGraph, Route, zone_at};
use crate::enemies::target::Players;
use crate::weapons::pack_a_punch::{self, PackAPunch};
use crate::economy::perk::{Drinking, Perk, PerkMachine};
use crate::modifier::Modifiers;
use crate::players::player::{LocalPlayer, Player};
use crate::economy::points::BonusPoints;
use crate::maps::generator::{GeneratorState, Generators};
use crate::maps::power::{Power, Powering};
use crate::maps::fire::{LineNode, Valve};
use crate::maps::shifting::{Lever, PiecePhase, PieceState, WheelPost};
use crate::maps::trap::trap_zone;
use crate::economy::power_up::{DropPowerUp, FireSaleBox};
use crate::run::round::{CarriesOver, ReservedRounds, Round, RoundPhase, zombie_health};
use crate::enemies::request::{Entry, Requested, RequestedKind, SpawnProfile, SpawnZombie, requested_health};
use crate::storage::settings::Settings;
use crate::enemies::special::{SpecialCue, SpecialKind, special_spawn_at};
use crate::state::{GameState, InRun, world_runs};
use crate::maps::teleporter::{PadId, Teleporter, TeleporterPlacement, placement};
use crate::maps::trap::{Trap, TrapStruck, heavyweight_trap_hit};
use crate::tuning::*;
use crate::enemies::zombie::{
    Attack, DamageZombie, Dying, Heavyweight, HitArea, HitZone, Pay, Rising, Seeking, SpeedTier, StunZombie,
    Stunned, Zombie, ZombieAssetsParam, apply_damage, scale_body, spawn_zombie,
};
use crate::maps::zone::{ActiveZones, ZoneId, ZoneSet};

/// When a Map's Sappers come, as `Layout` data: the Rounds the first can come in, and the gaps
/// between the Rounds the rest come in, each drawn at random.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapperTiming {
    pub first: std::ops::RangeInclusive<u32>,
    pub gaps: std::ops::RangeInclusive<u32>,
}

impl SapperTiming {
    /// The usual timing, on every Map that doesn't say otherwise.
    pub const DEFAULT: Self = Self { first: SAPPER_FIRST_ROUNDS, gaps: SAPPER_ROUND_GAPS };

    /// A drawn gap to the next Sapper's Round.
    pub fn gap(&self) -> u32 {
        rand::random_range(self.gaps.clone())
    }
}

/// The Sapper's cadence: the Round it's next due in. Each time one appears, the next is a drawn
/// gap after that Round.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SapperCadence {
    next: u32,
}

impl SapperCadence {
    /// A Run's cadence, with the first Sapper Round.
    pub fn new(first: u32) -> Self {
        Self { next: first }
    }

    /// A Run's cadence with a Map's `timing`, its first Sapper Round drawn.
    pub fn for_map(timing: &SapperTiming) -> Self {
        Self::new(rand::random_range(timing.first.clone()))
    }

    /// Whether a Sapper comes in Round `round`: once it's due, never on a Hellhound Round (it
    /// waits for the next Round that isn't one), never while one is alive, and never while it's
    /// switched off in Settings (`on`). The counter only advances on appearance, so switched off
    /// it stays where it is.
    pub fn due(&self, round: u32, hellhound_round: bool, one_alive: bool, on: bool) -> bool {
        on && !hellhound_round && !one_alive && round >= self.next
    }

    /// `due`, but never on a `reserved` Round: the cadence only advances on appearance, so a due
    /// Sapper slides to the next Round that isn't reserved.
    pub fn due_unreserved(
        &self,
        round: u32,
        hellhound_round: bool,
        one_alive: bool,
        on: bool,
        reserved: &ReservedRounds,
    ) -> bool {
        !reserved.contains(round) && self.due(round, hellhound_round, one_alive, on)
    }

    /// A Sapper appeared in Round `round`: the next is due `gap` Rounds later.
    pub fn appeared(&mut self, round: u32, gap: u32) {
        self.next = round.saturating_add(gap);
    }
}

/// The window Spawn Points the Sapper picks from, uniformly: those in Active Zones, the ones in the
/// Players' own Zones first.
pub fn window_candidates<T>(
    points: impl IntoIterator<Item = (ZoneId, T)>,
    player_zones: ZoneSet,
    active: ZoneSet,
) -> Vec<T> {
    let open: Vec<(ZoneId, T)> = points
        .into_iter()
        .filter(|(zone, _)| active.contains(*zone))
        .collect();
    if open.iter().any(|(zone, _)| player_zones.contains(*zone)) {
        open.into_iter()
            .filter(|(zone, _)| player_zones.contains(*zone))
            .map(|(_, at)| at)
            .collect()
    } else {
        open.into_iter().map(|(_, at)| at).collect()
    }
}

/// The kinds of system the Sapper Sabotages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SabotageKind {
    MysteryBox,
    Perk(Perk),
    Trap,
    Teleporter,
    PackAPunch,
    /// A Swing Bridge's Levers, one system to it.
    Lever,
    /// A Range's Wheels, one system to it.
    Wheels,
    /// A Fuel Line's Valves, one system to it.
    FuelLine,
}

/// What the Sapper means to do at its target: take a Generator, which is then Lost, or Sabotage a
/// system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Take,
    Sabotage(SabotageKind),
}

impl From<SabotageKind> for Job {
    fn from(kind: SabotageKind) -> Self {
        Self::Sabotage(kind)
    }
}

impl Job {
    /// Whether the Sapper will do it: a Generator only while it's Held (`powered`), Players on its
    /// plate or not; a system as `can_sabotage` says.
    pub fn wanted(self, powered: bool, in_use: bool) -> bool {
        match self {
            Job::Take => powered,
            Job::Sabotage(kind) => can_sabotage(kind, powered, in_use),
        }
    }

    /// How long it works at it.
    pub fn secs(self) -> f32 {
        match self {
            Job::Take => SAPPER_TAKE_GENERATOR_SECS,
            Job::Sabotage(_) => SAPPER_SABOTAGE_SECS,
        }
    }
}

/// Whether the Sapper will go for a system: never Quick Revive, only a powered one (the Box needs
/// no Power), and never one that's mid-use, though a running Trap is fair game.
pub fn can_sabotage(kind: SabotageKind, powered: bool, in_use: bool) -> bool {
    match kind {
        SabotageKind::Perk(Perk::QuickRevive) => false,
        SabotageKind::Trap => powered,
        SabotageKind::Lever | SabotageKind::Wheels | SabotageKind::FuelLine => !in_use,
        SabotageKind::MysteryBox => !in_use,
        SabotageKind::Perk(_) | SabotageKind::Teleporter | SabotageKind::PackAPunch => {
            powered && !in_use
        }
    }
}

/// One system the Sapper could go for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate<T> {
    pub target: T,
    pub job: Job,
    /// Where it stands to work, on the floor.
    pub spot: Vec3,
    /// Where the restore is used from once it's Sabotaged.
    pub use_point: Vec3,
    pub powered: bool,
    pub in_use: bool,
}

/// The system the Sapper goes for: the Held Generator nearest the Player, or with none Held, of
/// those it can Sabotage, the one nearest the Player.
pub fn pick_target<T>(
    candidates: impl IntoIterator<Item = Candidate<T>>,
    player: Vec3,
) -> Option<Candidate<T>> {
    candidates
        .into_iter()
        .filter(|c| c.job.wanted(c.powered, c.in_use))
        .min_by(|a, b| {
            let sabotage = |c: &Candidate<T>| c.job != Job::Take;
            sabotage(a).cmp(&sabotage(b)).then(a.spot.distance(player).total_cmp(&b.spot.distance(player)))
        })
}

/// Whether the helmet still holds on a Sapper with `health` of `max_health`: until it has lost
/// `SAPPER_HELMET_FRACTION` of it.
#[cfg(test)]
pub fn helmet_holds(max_health: f32, health: f32) -> bool {
    health > max_health * (1.0 - SAPPER_HELMET_FRACTION)
}

/// Whether the helmet still holds on a Sapper that put it on with `since` (a share of its max
/// health, 1.0 for the first helmet) left: until it has lost `SAPPER_HELMET_FRACTION` of max
/// health from there.
pub fn helmet_holds_since(max_health: f32, health: f32, since: f32) -> bool {
    health > max_health * (since - SAPPER_HELMET_FRACTION)
}

/// The helmet re-forms as health (a `share` of max) reaches a mark in `marks_left`: those reached
/// are dropped from `marks_left`, and the lowest of them, the phase it is now in, comes back.
pub fn reform_mark(marks_left: &mut Vec<f32>, share: f32) -> Option<f32> {
    let reached = marks_left.iter().copied().filter(|&mark| share <= mark).fold(None, |lowest: Option<f32>, mark| {
        Some(lowest.map_or(mark, |lowest| lowest.min(mark)))
    });
    marks_left.retain(|&mark| share > mark);
    reached
}

/// The other systems a Sabotage takes along when it takes `at_once` in all: up to `at_once - 1`
/// of the `open` systems it can Sabotage (never the Generator it might Take, nor `done` itself),
/// the nearest to where it worked first.
pub fn extra_sabotages<T: PartialEq + Copy>(open: &[Candidate<T>], done: &Candidate<T>, at_once: u32) -> Vec<Candidate<T>> {
    let mut rest: Vec<Candidate<T>> = open
        .iter()
        .copied()
        .filter(|c| c.target != done.target && matches!(c.job, Job::Sabotage(_)) && c.job.wanted(c.powered, c.in_use))
        .collect();
    rest.sort_by(|a, b| a.spot.distance(done.spot).total_cmp(&b.spot.distance(done.spot)));
    rest.truncate(at_once.saturating_sub(1) as usize);
    rest
}

/// What a hit on the Sapper's head counts as: a body hit while the helmet holds, a Headshot after.
pub fn head_zone(helmet: bool) -> HitZone {
    if helmet {
        HitZone::Torso
    } else {
        HitZone::Head
    }
}

/// The stuck rule for the Sapper: no progress toward its goal for `SAPPER_STUCK_SECS`. Being at
/// its goal (or busy there) is never stuck.
#[derive(Debug, Clone, Copy)]
pub struct SapperWatch {
    anchor: Vec3,
    secs: f32,
}

impl SapperWatch {
    pub fn new(at: Vec3) -> Self {
        Self {
            anchor: at,
            secs: 0.0,
        }
    }

    /// Advances by `dt` with the Sapper at `at`. True once it's stuck and should be moved.
    pub fn update(&mut self, at: Vec3, at_goal: bool, dt: f32) -> bool {
        if at_goal || at.distance(self.anchor) >= ZOMBIE_PROGRESS_DIST {
            *self = Self::new(at);
            false
        } else {
            self.secs += dt;
            self.secs >= SAPPER_STUCK_SECS
        }
    }
}

/// What the Sapper Sabotages: a system's entity, or the Teleporter (a resource). Or the
/// Generator at this place in `Layout.generators`, which it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Entity(Entity),
    Teleporter,
    Generator(usize),
}

/// A system the Sapper has Sabotaged: it's dead, and shows no Prompt of its own until it's
/// restored. The Teleporter keeps its own flag.
#[derive(Component)]
pub struct Sabotaged;

/// The Sapper, while it's working on a Sabotage, for its sound.
#[derive(Component)]
pub struct Sabotaging;

/// The hold Buyable that restores a Sabotaged system.
#[derive(Component)]
pub(crate) struct Restore {
    pub(crate) target: Target,
}

/// Ask for a Sapper now, as the debug keys do: it comes after its warning, whatever the cadence.
#[derive(Message)]
pub struct SummonSapper;

/// The Sapper.
#[derive(Component)]
pub struct Sapper {
    helmet: bool,
    /// The share of its max health it put its helmet on at: 1.0 at first, a phase mark after.
    helmet_since: f32,
    /// The shares of max health at which its helmet re-forms, those not yet reached.
    reforms: Vec<f32>,
    /// How many systems each Sabotage takes at once.
    sabotages_at_once: u32,
    /// Its head (whose hit area the helmet turns into a body hit) and the helmet on it, once dressed.
    head: Option<Entity>,
    helmet_mesh: Option<Entity>,
    /// The system it's heading for.
    goal: Option<Candidate<Target>>,
    /// Seconds left of the Sabotage under way.
    working: Option<f32>,
    watch: SapperWatch,
    step_in: f32,
    last_at: Vec3,
}

impl Sapper {
    fn new(at: Vec3) -> Self {
        Self::with_helmet(at, true)
    }

    fn with_helmet(at: Vec3, helmet: bool) -> Self {
        Self {
            helmet,
            helmet_since: 1.0,
            reforms: Vec::new(),
            sabotages_at_once: 1,
            head: None,
            helmet_mesh: None,
            goal: None,
            working: None,
            watch: SapperWatch::new(at),
            step_in: SAPPER_STEP_SECS,
            last_at: at,
        }
    }
}

impl Sapper {
    /// A Sapper as `profile` asks: its helmet re-forming at the marks, its Sabotages taking more
    /// systems at once.
    fn with_profile(mut self, profile: &SpawnProfile) -> Self {
        self.reforms = profile.helmet_reforms_at.to_vec();
        self.sabotages_at_once = profile.sabotages_at_once.max(1);
        self
    }

    /// Whether it has lost its helmet.
    pub fn helmet_lost(&self) -> bool {
        !self.helmet
    }

    /// Takes the helmet off a puppet Sapper whose helmet the Host has lost.
    pub fn lose_helmet(&mut self, commands: &mut Commands) {
        self.helmet = false;
        if let Some(helmet) = self.helmet_mesh.take() {
            commands.entity(helmet).despawn();
        }
    }

    /// Puts the helmet back on a puppet Sapper whose helmet the Host has re-formed (the Warden at
    /// its phase marks).
    pub fn regain_helmet(&mut self, commands: &mut Commands, assets: &SapperAssetsParam) {
        self.helmet = true;
        // A puppet not yet dressed has no head: `dress_sappers` gives it the helmet then.
        if self.helmet_mesh.is_none()
            && let Some(head) = self.head
        {
            self.helmet_mesh = Some(
                commands
                    .spawn((
                        Mesh3d(assets.0.helmet.clone()),
                        MeshMaterial3d(assets.0.steel.clone()),
                        Transform::from_xyz(0.0, ZOMBIE_HEAD_RADIUS * 0.6, 0.0),
                        ChildOf(head),
                    ))
                    .id(),
            );
        }
    }
}

/// Lets a client dress its puppets as the Sapper without knowing about the asset handles.
#[derive(bevy::ecs::system::SystemParam)]
pub struct SapperAssetsParam<'w>(Res<'w, SapperAssets>);

/// Dresses a puppet Zombie as the Sapper, `helmet` on or not: its armour, and (by `dress_sappers`)
/// its helmet and plate. It has no AI here, and nothing to Sabotage.
pub fn dress_puppet(commands: &mut Commands, assets: &SapperAssetsParam, entity: Entity, at: Vec3, helmet: bool) {
    commands
        .entity(entity)
        .entry::<Zombie>()
        .and_modify(|mut zombie| zombie.become_special(SpecialKind::Sapper));
    commands.entity(entity).insert((
        Name::new("Sapper"),
        Sapper::with_helmet(at, helmet),
        MeshMaterial3d(assets.0.armour.clone()),
    ));
}

/// The Round's Sapper, if it brings one: how much of the Horde spawns first, and the warning.
#[derive(Resource, Default)]
struct SapperPlan {
    round: u32,
    at: Option<u32>,
    warning: Option<f32>,
    summoned: bool,
}

#[derive(Resource)]
pub(crate) struct SapperAssets {
    armour: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    helmet: Handle<Mesh>,
    plate: Handle<Mesh>,
    sparks: Handle<Mesh>,
    spark: Handle<StandardMaterial>,
}

pub struct SapperPlugin;

impl Plugin for SapperPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SummonSapper>()
            .init_resource::<SapperPlan>()
            .insert_resource(SapperCadence::new(*SAPPER_FIRST_ROUNDS.start()))
            .add_systems(Startup, load_assets)
            .add_systems(OnEnter(GameState::Playing), reset)
            .add_systems(FixedUpdate, unstick.in_set(HostSimulation).run_if(world_runs))
            .add_systems(
                Update,
                (
                    (plan_sapper, spawn_sapper, spawn_requested_sappers).chain().in_set(HostSimulation),
                    dress_sappers,
                    (trap_hits, helmets.after(apply_damage)).in_set(HostSimulation),
                    (
                        stun_restarts,
                        sabotage,
                        restore_bought,
                        sapper_deaths,
                        prune_restores,
                    )
                        .chain()
                        .in_set(HostSimulation),
                    footsteps,
                )
                    .run_if(world_runs),
            );
    }
}

pub(crate) fn load_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(SapperAssets {
        armour: materials.add(StandardMaterial {
            base_color: Color::srgb(0.18, 0.17, 0.15),
            metallic: 0.6,
            perceptual_roughness: 0.5,
            ..default()
        }),
        steel: materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 0.46, 0.48),
            metallic: 0.9,
            perceptual_roughness: 0.35,
            ..default()
        }),
        helmet: meshes.add(Cylinder::new(
            ZOMBIE_HEAD_RADIUS * 1.2,
            ZOMBIE_HEAD_RADIUS * 0.8,
        )),
        plate: meshes.add(Cuboid::new(0.8, 0.6, 0.5)),
        sparks: meshes.add(Sphere::new(0.12)),
        spark: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.2, 0.1),
            emissive: LinearRgba::rgb(10.0, 1.5, 0.5),
            unlit: true,
            ..default()
        }),
    });
}

fn reset(mut commands: Commands, map: Option<Res<MapId>>) {
    let map = map.map(|map| *map).unwrap_or_default();
    commands.insert_resource(SapperCadence::for_map(&map.layout().sapper));
    commands.insert_resource(SapperPlan::default());
}

/// Each new Round decides whether the Sapper comes, and how far into the Horde.
fn plan_sapper(
    round: Option<Res<Round>>,
    cadence: Res<SapperCadence>,
    mut plan: ResMut<SapperPlan>,
    mut summons: MessageReader<SummonSapper>,
    sappers: Query<(), (With<Sapper>, Without<Dying>)>,
    settings: Res<Settings>,
    reserved: Res<ReservedRounds>,
) {
    let Some(round) = round else {
        return;
    };
    if summons.read().count() > 0 && sappers.is_empty() && plan.at.is_none() {
        plan.at = Some(0);
        plan.warning = None;
        plan.summoned = true;
    }
    if plan.round == round.number {
        return;
    }
    let due = cadence.due_unreserved(
        round.number,
        round.hellhound.is_some(),
        !sappers.is_empty(),
        settings.special_zombies.sapper,
        &reserved,
    );
    *plan = SapperPlan {
        round: round.number,
        at: due.then(|| {
            special_spawn_at(
                round.horde(),
                rand::random_range(SPECIAL_SPAWN_HORDE_FRACTION),
            )
        }),
        warning: None,
        summoned: false,
    };
}

/// Once enough of the Horde has spawned the warning plays, and then the Sapper smashes in through
/// a window in a Zombie's place. One switched off since the Round was planned doesn't come, and
/// its cadence doesn't advance.
fn spawn_sapper(
    mut commands: Commands,
    mut plan: ResMut<SapperPlan>,
    mut round: ResMut<Round>,
    mut cadence: ResMut<SapperCadence>,
    mut barriers: ResMut<Barriers>,
    alive: Query<(), (With<Zombie>, Without<Dying>)>,
    spawn_points: Query<(&Transform, &SpawnPoint)>,
    modifiers: Single<&Modifiers, With<LocalPlayer>>,
    players: Players,
    active: Res<ActiveZones>,
    zombie_assets: ZombieAssetsParam,
    assets: Res<SapperAssets>,
    mut cues: MessageWriter<SpecialCue>,
    (settings, time, map): (Res<Settings>, Res<Time>, Option<Res<MapId>>),
) {
    let Some(at) = plan.at else {
        return;
    };
    if !settings.special_zombies.sapper && !plan.summoned {
        plan.at = None;
        plan.warning = None;
        return;
    }
    if round.phase != RoundPhase::Active || round.horde_spawned() < at {
        return;
    }
    match plan.warning {
        None => {
            plan.warning = Some(SAPPER_WARNING_SECS);
            cues.write(SpecialCue {
                cue: Cue::SapperWarning,
                at: None,
            });
            return;
        }
        Some(left) if left > 0.0 => {
            plan.warning = Some(left - time.delta_secs());
            return;
        }
        Some(_) => {}
    }
    if alive.iter().count() as u32 >= round.alive_cap_with(&modifiers.0) {
        return;
    }
    let windows = window_candidates(
        spawn_points
            .iter()
            .filter_map(|(t, point)| match point.kind {
                SpawnKind::Window(barrier) => Some((point.zone, (t.translation, barrier))),
                _ => None,
            }),
        players.spawn_zones(map.as_deref().copied().unwrap_or_default()),
        active.0,
    );
    if windows.is_empty() || !(round.take_from_horde() || plan.summoned) {
        return;
    }
    let (point, barrier) = windows[rand::random_range(0..windows.len())];
    let health = SpecialKind::Sapper.health(zombie_health(round.number) as f32);
    let zombie = spawn_sapper_body(&mut commands, &zombie_assets, &assets, point, health, 1.0, &SpawnProfile::default());
    commands.entity(zombie).insert((Entering::new(map.as_deref().copied().unwrap_or_default(), barrier), CarriesOver, Heavyweight::SAPPER));
    // Every Plank off in one blow.
    barriers.smash(barrier);
    cues.write(SpecialCue {
        cue: Cue::SapperSmash,
        at: Some(point),
    });
    let map = map.map(|map| *map).unwrap_or_default();
    cadence.appeared(round.number, map.layout().sapper.gap());
    *plan = SapperPlan {
        round: round.number,
        ..default()
    };
}

/// The Sapper's body, standing at `at` with `health`, `scale` times the usual size.
fn spawn_sapper_body(
    commands: &mut Commands,
    zombie_assets: &ZombieAssetsParam,
    assets: &SapperAssets,
    at: Vec3,
    health: f32,
    scale: f32,
    profile: &SpawnProfile,
) -> Entity {
    let zombie = spawn_zombie(commands, zombie_assets, at, health, SpeedTier::Walker, None);
    let mut entity = commands.entity(zombie);
    entity.insert((
        Name::new("Sapper"),
        Zombie::special(SpecialKind::Sapper, health, at).scaled(scale),
        Sapper::new(at).with_profile(profile),
        MeshMaterial3d(assets.armour.clone()),
    ));
    scale_body(&mut entity, at, scale);
    zombie
}

/// Each `SpawnZombie` for a Sapper spawns one outside the Horde and its cadence, with its own
/// health: walking in from its point, or smashing in through a window. It's a `Heavyweight` with
/// the Sapper's shares unless the request gives others.
pub(crate) fn spawn_requested_sappers(
    mut commands: Commands,
    mut requests: MessageReader<SpawnZombie>,
    round: Option<Res<Round>>,
    mut entry: Entry,
    zombie_assets: ZombieAssetsParam,
    assets: Res<SapperAssets>,
) {
    let number = round.map_or(1, |round| round.number);
    for request in requests.read().filter(|request| request.kind == RequestedKind::Sapper) {
        let Some((at, barrier)) = entry.resolve(request.at) else {
            continue;
        };
        let health = requested_health(number, request.health_factor);
        let zombie = spawn_sapper_body(&mut commands, &zombie_assets, &assets, at, health, request.scale, &request.profile);
        let mut entity = commands.entity(zombie);
        entity.insert((Requested::of(request), request.heavyweight.unwrap_or(Heavyweight::SAPPER)));
        if !request.holds_round {
            entity.insert(CarriesOver);
        }
        if let Some(barrier) = barrier {
            entity.insert(Entering::new(entry.map(), barrier));
        }
    }
}

/// A new Sapper gets its helmet and chest plate, and its head's hit area counts as the body.
fn dress_sappers(
    mut commands: Commands,
    mut sappers: Query<(Entity, &mut Sapper, &Children), Added<Sapper>>,
    mut hit_areas: Query<&mut HitArea>,
    assets: Res<SapperAssets>,
) {
    for (entity, mut sapper, children) in &mut sappers {
        for child in children.iter() {
            if let Ok(mut area) = hit_areas.get_mut(child)
                && area.0 == HitZone::Head
            {
                area.0 = head_zone(sapper.helmet);
                sapper.head = Some(child);
                if sapper.helmet {
                    let helmet = commands
                        .spawn((
                            Mesh3d(assets.helmet.clone()),
                            MeshMaterial3d(assets.steel.clone()),
                            Transform::from_xyz(0.0, ZOMBIE_HEAD_RADIUS * 0.6, 0.0),
                            ChildOf(child),
                        ))
                        .id();
                    sapper.helmet_mesh = Some(helmet);
                }
            }
        }
        commands.entity(entity).with_child((
            Mesh3d(assets.plate.clone()),
            MeshMaterial3d(assets.steel.clone()),
            Transform::from_xyz(0.0, 0.25, 0.0),
        ));
    }
}

/// A running Trap takes a `Heavyweight`'s trap share of its max health once per entry, and stuns it.
fn trap_hits(
    mut struck: MessageReader<TrapStruck>,
    heavyweights: Query<(&Zombie, &Heavyweight), Without<Dying>>,
    mut damage: MessageWriter<DamageZombie>,
    mut stuns: MessageWriter<StunZombie>,
) {
    for &TrapStruck { player, zombie } in struck.read() {
        let Ok((body, shares)) = heavyweights.get(zombie) else {
            continue;
        };
        let (amount, secs) = heavyweight_trap_hit(body.max_health(), shares.trap_share);
        damage.write(DamageZombie {
            player,
            zombie,
            damage: amount,
            zone: HitZone::Torso,
            attack: Attack::Trap,
        });
        stuns.write(StunZombie { zombie, secs });
    }
}

/// The helmet comes off once the Sapper has lost enough health: from then on a hit to its head
/// is a Headshot. At each phase mark its profile gives, it re-forms.
fn helmets(
    mut commands: Commands,
    mut sappers: Query<(&mut Sapper, &Zombie, &Transform), Without<Dying>>,
    mut hit_areas: Query<&mut HitArea>,
    assets: Res<SapperAssets>,
    mut cues: MessageWriter<SpecialCue>,
) {
    for (mut sapper, body, transform) in &mut sappers {
        let share = (body.health() / body.max_health()).max(0.0);
        let sapper = &mut *sapper;
        if let Some(mark) = reform_mark(&mut sapper.reforms, share) {
            sapper.helmet = true;
            sapper.helmet_since = mark;
            if let Some(head) = sapper.head {
                if let Ok(mut area) = hit_areas.get_mut(head) {
                    area.0 = head_zone(true);
                }
                if sapper.helmet_mesh.is_none() {
                    sapper.helmet_mesh = Some(
                        commands
                            .spawn((
                                Mesh3d(assets.helmet.clone()),
                                MeshMaterial3d(assets.steel.clone()),
                                Transform::from_xyz(0.0, ZOMBIE_HEAD_RADIUS * 0.6, 0.0),
                                ChildOf(head),
                            ))
                            .id(),
                    );
                }
            }
            continue;
        }
        if !sapper.helmet || helmet_holds_since(body.max_health(), body.health(), sapper.helmet_since) {
            continue;
        }
        sapper.helmet = false;
        if let Some(head) = sapper.head
            && let Ok(mut area) = hit_areas.get_mut(head)
        {
            area.0 = head_zone(false);
        }
        if let Some(helmet) = sapper.helmet_mesh.take() {
            commands.entity(helmet).despawn();
        }
        cues.write(SpecialCue {
            cue: Cue::HelmetOff,
            at: Some(transform.translation),
        });
    }
}

/// A stun starts a Sabotage under way over. Taking a Generator it only pauses.
fn stun_restarts(
    mut sappers: Query<(&mut Sapper, &Transform), (Added<Stunned>, Without<Dying>)>,
    mut cues: MessageWriter<SpecialCue>,
) {
    for (mut sapper, transform) in &mut sappers {
        if let (Some(_), Some(Candidate { job: job @ Job::Sabotage(_), .. })) = (sapper.working, sapper.goal) {
            sapper.working = Some(job.secs());
        }
        cues.write(SpecialCue {
            cue: Cue::SapperStun,
            at: Some(transform.translation),
        });
    }
}

/// Every system the Sapper could go for right now, those already Sabotaged left out, and every
/// Held Generator. A Perk Machine is in use while anyone is `drinking` its Perk. Only those in
/// Active Zones count, so it never heads somewhere it can't reach.
#[allow(clippy::too_many_arguments)]
fn candidates(
    boxes: &Query<(Entity, &MysteryBox, &Transform), Without<Sabotaged>>,
    perks: &Query<(Entity, &PerkMachine), Without<Sabotaged>>,
    traps: &Query<(Entity, &Trap, &Transform), Without<Sabotaged>>,
    machines: &Query<(Entity, &PackAPunch, &Transform), Without<Sabotaged>>,
    bridges: (&Query<(Entity, &PieceState), Without<Sabotaged>>, &Query<&Lever>, &Query<&WheelPost>),
    fuel_lines: (&Query<(Entity, &LineNode), Without<Sabotaged>>, &Query<&Valve>),
    doors: &Query<&Door>,
    teleporter: Option<(&Teleporter, &TeleporterPlacement)>,
    supply: Powering,
    generators: Option<&Generators>,
    drinking: &[Perk],
    active: ZoneSet,
    graph: &NavGraph,
) -> Vec<Candidate<Target>> {
    // It stands on the floor under where the system is used from, on whichever storey that is.
    let candidate = |target, kind: SabotageKind, use_point: Vec3, powered, in_use| Candidate {
        target,
        job: kind.into(),
        spot: use_point.with_y(graph.nodes[graph.nearest(use_point)].at.y),
        use_point,
        powered,
        in_use,
    };
    let mut all = Vec::new();
    for (entity, mystery_box, transform) in boxes {
        let in_use = mystery_box.state != BoxState::Idle;
        all.push(candidate(
            Target::Entity(entity),
            SabotageKind::MysteryBox,
            box_use_point(transform),
            true,
            in_use,
        ));
    }
    for (entity, machine) in perks {
        let kind = SabotageKind::Perk(machine.perk);
        all.push(candidate(
            Target::Entity(entity),
            kind,
            machine.use_point(),
            supply.powers(machine.zone()),
            drinking.contains(&machine.perk),
        ));
    }
    for (entity, trap, transform) in traps {
        let door_open = doors
            .iter()
            .any(|door| door.open && door.joins == Some(trap.joins()));
        let use_point = transform.translation.with_y(1.3);
        all.push(candidate(
            Target::Entity(entity),
            SabotageKind::Trap,
            use_point,
            supply.powers(Some(trap_zone(trap.joins()))) && door_open,
            false,
        ));
    }
    // Every Lever of a bridge is a way to it, and the bridge is one system.
    for (entity, state) in bridges.0 {
        let in_use = matches!(state.phase(), PiecePhase::Warning { .. } | PiecePhase::Waiting { .. } | PiecePhase::Swinging { .. });
        for lever in bridges.1.iter().filter(|lever| lever.piece == state.id()) {
            all.push(candidate(Target::Entity(entity), SabotageKind::Lever, lever.use_point(), true, in_use));
        }
        // Every Wheel of a Range is a way to it, and the Range is one system.
        for wheel in bridges.2.iter().filter(|wheel| wheel.piece == state.id()) {
            all.push(candidate(Target::Entity(entity), SabotageKind::Wheels, wheel.use_point(), true, in_use));
        }
    }
    // Every Valve of a Fuel Line is a way to it, and the line is one system. It needs no Power and is never in use.
    for (entity, node) in fuel_lines.0 {
        for valve in fuel_lines.1.iter().filter(|valve| valve.line == node.line) {
            all.push(candidate(Target::Entity(entity), SabotageKind::FuelLine, valve.use_point(), true, false));
        }
    }
    for (entity, machine, transform) in machines {
        let use_point = pack_a_punch::use_point(transform.translation, transform.rotation);
        let in_use = machine.stage().is_some();
        all.push(candidate(
            Target::Entity(entity),
            SabotageKind::PackAPunch,
            use_point,
            supply.powers_pack_a_punch(),
            in_use,
        ));
    }
    if let Some((teleporter, placed)) = teleporter.filter(|(teleporter, _)| !teleporter.sabotaged()) {
        let spots = PadId::ALL
            .map(|pad| placed.pad(pad) + Vec3::Y * 1.0)
            .into_iter()
            .chain([placed.mainframe_use_point()]);
        for use_point in spots {
            all.push(candidate(
                Target::Teleporter,
                SabotageKind::Teleporter,
                use_point,
                supply.powers(None),
                teleporter.in_use(),
            ));
        }
    }
    for (index, (generator, &state)) in generators.iter().flat_map(|generators| generators.layout().iter().zip(generators.states())).enumerate() {
        if state == GeneratorState::Held {
            all.push(Candidate {
                target: Target::Generator(index),
                job: Job::Take,
                spot: generator.at,
                use_point: generator.at + Vec3::Y,
                powered: true,
                in_use: false,
            });
        }
    }
    all.retain(|c| zone_at(graph.map, c.spot + Vec3::Y * 0.5).is_none_or(|zone| active.contains(zone)));
    all
}

/// The Sapper heads for the Held Generator nearest the Player, or else the system nearest them, or
/// turns on the Player close by, or hunts them when there's nothing left to Sabotage. At its
/// target it works for `SAPPER_SABOTAGE_SECS` (damage doesn't stop it), and then the system goes
/// dead and a restore Buyable takes its place. A Generator takes `SAPPER_TAKE_GENERATOR_SECS`,
/// and is then Lost.
#[allow(clippy::too_many_arguments)]
fn sabotage(
    mut commands: Commands,
    mut sappers: Query<
        (
            Entity,
            &mut Sapper,
            &Transform,
            Option<&Route>,
            Option<&Seeking>,
            Has<Stunned>,
        ),
        (Without<Dying>, Without<Entering>, Without<Rising>),
    >,
    players: Players,
    drinking: Query<&Drinking, With<Player>>,
    boxes: Query<(Entity, &MysteryBox, &Transform), Without<Sabotaged>>,
    perks: Query<(Entity, &PerkMachine), Without<Sabotaged>>,
    traps: Query<(Entity, &Trap, &Transform), Without<Sabotaged>>,
    machines: Query<(Entity, &PackAPunch, &Transform), Without<Sabotaged>>,
    (bridges, levers, wheels): (Query<(Entity, &PieceState), Without<Sabotaged>>, Query<&Lever>, Query<&WheelPost>),
    (fuel_lines, valves): (Query<(Entity, &LineNode), Without<Sabotaged>>, Query<&Valve>),
    doors: Query<&Door>,
    mut teleporter: ResMut<Teleporter>,
    (power, mut generators): (Res<Power>, Option<ResMut<Generators>>),
    active: Res<ActiveZones>,
    assets: Res<SapperAssets>,
    (time, map, graph): (Res<Time>, Res<MapId>, Res<NavGraph>),
) {
    if sappers.is_empty() {
        return;
    }
    let open = candidates(
        &boxes,
        &perks,
        &traps,
        &machines,
        (&bridges, &levers, &wheels),
        (&fuel_lines, &valves),
        &doors,
        placement(*map).map(|spots| (&*teleporter, spots)),
        Powering::new(power.is_on(), generators.as_deref()),
        generators.as_deref(),
        &drinking.iter().map(|drinking| drinking.perk).collect::<Vec<_>>(),
        active.0,
        &graph,
    );
    let dt = time.delta_secs();
    for (entity, mut sapper, transform, route, seeking, stunned) in &mut sappers {
        if let Some(left) = sapper.working {
            if stunned {
                continue;
            }
            let Some(goal) = sapper.goal else {
                sapper.working = None;
                continue;
            };
            // Something it can't Sabotage any more (a machine someone started using) is let go.
            if !open.iter().any(|c| c.target == goal.target) {
                sapper.working = None;
                commands.entity(entity).try_remove::<Sabotaging>();
                continue;
            }
            if left - dt > 0.0 {
                sapper.working = Some(left - dt);
                continue;
            }
            sapper.working = None;
            sapper.goal = None;
            commands.entity(entity).try_remove::<Sabotaging>();
            let mut taken = vec![goal];
            if matches!(goal.job, Job::Sabotage(_)) {
                taken.extend(extra_sabotages(&open, &goal, sapper.sabotages_at_once));
            }
            for taken in taken {
                match taken.target {
                    Target::Entity(target) => {
                        commands.entity(target).try_insert(Sabotaged);
                    }
                    Target::Teleporter => teleporter.sabotage(),
                    // Lost for good: there's nothing to restore, only a Reclaim.
                    Target::Generator(index) => {
                        if let Some(generators) = generators.as_mut() {
                            generators.lose(index);
                        }
                        continue;
                    }
                }
                // A bridge can be restored at any of its Levers.
                if let (Job::Sabotage(SabotageKind::Lever), Target::Entity(piece)) = (taken.job, taken.target)
                    && let Ok((_, state)) = bridges.get(piece)
                {
                    for lever in levers.iter().filter(|lever| lever.piece == state.id()) {
                        spawn_restore(&mut commands, &assets, taken.target, lever.use_point());
                    }
                    continue;
                }
                // A Range can be restored at any of its Wheels.
                if let (Job::Sabotage(SabotageKind::Wheels), Target::Entity(piece)) = (taken.job, taken.target)
                    && let Ok((_, state)) = bridges.get(piece)
                {
                    for wheel in wheels.iter().filter(|wheel| wheel.piece == state.id()) {
                        spawn_restore(&mut commands, &assets, taken.target, wheel.use_point());
                    }
                    continue;
                }
                // A Fuel Line can be restored at either of its Valves.
                if let (Job::Sabotage(SabotageKind::FuelLine), Target::Entity(node)) = (taken.job, taken.target)
                    && let Ok((_, node)) = fuel_lines.get(node)
                {
                    for valve in valves.iter().filter(|valve| valve.line == node.line) {
                        spawn_restore(&mut commands, &assets, taken.target, valve.use_point());
                    }
                    continue;
                }
                spawn_restore(&mut commands, &assets, taken.target, taken.use_point);
            }
            continue;
        }

        let at = transform.translation;
        let Some(player) = players.target_of(route.and_then(|route| route.target), at) else {
            continue;
        };
        let player_close = player.up
            && (player.centre - at).with_y(0.0).length() <= SAPPER_SLAM_REACH
            && (player.centre.y - at.y).abs() < 1.5;
        sapper.goal = if player_close {
            None
        } else {
            pick_target(open.iter().copied(), player.feet)
        };
        match sapper.goal {
            Some(goal) => {
                if seeking.is_none_or(|seek| seek.0 != goal.spot) {
                    commands.entity(entity).try_insert(Seeking(goal.spot));
                }
                let feet = at - Vec3::Y * (ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0);
                if !stunned
                    && (goal.spot - feet).with_y(0.0).length() <= SAPPER_SABOTAGE_REACH
                    && (goal.spot.y - feet.y).abs() < 1.5
                {
                    sapper.working = Some(goal.job.secs());
                    commands.entity(entity).try_insert(Sabotaging);
                }
            }
            None => {
                if seeking.is_some() {
                    commands.entity(entity).remove::<Seeking>();
                }
            }
        }
    }
}

/// Spawns the hold Buyable that restores what the Sapper has Sabotaged, used from `use_point`.
pub(crate) fn spawn_restore(commands: &mut Commands, assets: &SapperAssets, target: Target, use_point: Vec3) -> Entity {
    let restore = "Hold F to restore".to_string();
    commands
        .spawn((
            InRun,
            Name::new("Sabotage"),
            Restore { target },
            Buyable {
                use_point,
                prompt: restore.clone(),
                price: Some(SAPPER_RESTORE_PRICE),
                range: USE_RANGE,
            },
            HoldBuy {
                prompt: restore,
                price: Some(SAPPER_RESTORE_PRICE),
                tap: false,
            },
            Mesh3d(assets.sparks.clone()),
            MeshMaterial3d(assets.spark.clone()),
            Transform::from_translation(use_point),
        ))
        .id()
}

/// Something other than a Sapper puts a machine out of action, as a Sapper would: the machines it could
/// take (the Mystery Box, a working Perk Machine but Quick Revive, and Pack-a-Punch), anywhere on
/// the Map, and doing and undoing it.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Outages<'w, 's> {
    boxes: Query<'w, 's, (Entity, &'static MysteryBox, &'static Transform), Without<Sabotaged>>,
    extra_boxes: Query<'w, 's, (), With<FireSaleBox>>,
    perks: Query<'w, 's, (Entity, &'static PerkMachine), Without<Sabotaged>>,
    traps: Query<'w, 's, (Entity, &'static Trap, &'static Transform), Without<Sabotaged>>,
    machines: Query<'w, 's, (Entity, &'static PackAPunch, &'static Transform), Without<Sabotaged>>,
    pieces: Query<'w, 's, (Entity, &'static PieceState), Without<Sabotaged>>,
    levers: Query<'w, 's, &'static Lever>,
    wheels: Query<'w, 's, &'static WheelPost>,
    lines: Query<'w, 's, (Entity, &'static LineNode), Without<Sabotaged>>,
    valves: Query<'w, 's, &'static Valve>,
    doors: Query<'w, 's, &'static Door>,
    drinking: Query<'w, 's, &'static Drinking, With<Player>>,
    restores: Query<'w, 's, (), With<Restore>>,
    power: Option<Res<'w, Power>>,
    generators: Option<Res<'w, Generators>>,
    assets: Option<Res<'w, SapperAssets>>,
}

impl Outages<'_, '_> {
    /// Every machine that could go out now, with which it is. A Fire Sale's extra Box can't: it goes
    /// when the sale does, and its outage with it.
    pub fn open(&self, graph: &NavGraph) -> Vec<(SabotageKind, Candidate<Target>)> {
        let Some(power) = &self.power else { return Vec::new() };
        candidates(
            &self.boxes,
            &self.perks,
            &self.traps,
            &self.machines,
            (&self.pieces, &self.levers, &self.wheels),
            (&self.lines, &self.valves),
            &self.doors,
            None,
            Powering::new(power.is_on(), self.generators.as_deref()),
            None,
            &self.drinking.iter().map(|drinking| drinking.perk).collect::<Vec<_>>(),
            graph.map.layout().zone_ids().collect(),
            graph,
        )
        .into_iter()
        .filter(|candidate| !matches!(candidate.target, Target::Entity(system) if self.extra_boxes.contains(system)))
        .filter_map(|candidate| match candidate.job {
            Job::Sabotage(kind @ (SabotageKind::MysteryBox | SabotageKind::Perk(_) | SabotageKind::PackAPunch)) => {
                candidate.job.wanted(candidate.powered, candidate.in_use).then_some((kind, candidate))
            }
            _ => None,
        })
        .collect()
    }

    /// Puts `machine` out, with the paid hold that restores it: what restores it, to undo it by.
    pub fn put_out(&self, commands: &mut Commands, machine: &Candidate<Target>) -> Option<Outage> {
        let Target::Entity(system) = machine.target else { return None };
        let restore = spawn_restore(commands, self.assets.as_deref()?, machine.target, machine.use_point);
        commands.entity(system).try_insert(Sabotaged);
        Some(Outage { system, restore })
    }

    /// Whether `outage` is still on: nobody has paid it off, and no Sapper's death has restored it.
    pub fn is_on(&self, outage: Outage) -> bool {
        self.restores.contains(outage.restore)
    }
}

/// A machine `Outages::put_out` put out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outage {
    system: Entity,
    restore: Entity,
}

impl Outage {
    /// Brings the machine back.
    pub fn end(self, commands: &mut Commands) {
        commands.entity(self.system).try_remove::<Sabotaged>();
        commands.entity(self.restore).try_despawn();
    }
}

/// Undoes a Sabotage.
fn restore(commands: &mut Commands, teleporter: &mut Teleporter, target: Target) {
    match target {
        Target::Entity(entity) => {
            if let Ok(mut system) = commands.get_entity(entity) {
                system.remove::<Sabotaged>();
            }
        }
        Target::Teleporter => teleporter.restore(),
        Target::Generator(_) => {}
    }
}

/// Holding the Use key on a Sabotaged system (and paying) restores it.
pub(crate) fn restore_bought(
    mut commands: Commands,
    mut holds: MessageReader<HoldPurchased>,
    restores: Query<&Restore>,
    mut teleporter: ResMut<Teleporter>,
) {
    for &HoldPurchased { buyable, .. } in holds.read() {
        if let Ok(bought) = restores.get(buyable) {
            restore(&mut commands, &mut teleporter, bought.target);
            commands.entity(buyable).despawn();
        }
    }
}

/// The Sapper's death restores everything it Sabotaged. The Player's kill pays its bonus, and
/// every death drops a Power-up outside the cap.
fn sapper_deaths(
    mut commands: Commands,
    deaths: Query<(Entity, &Zombie, &Transform, &Dying), Added<Dying>>,
    restores: Query<(Entity, &Restore)>,
    mut teleporter: ResMut<Teleporter>,
    mut bonus: MessageWriter<BonusPoints>,
    mut drops: MessageWriter<DropPowerUp>,
    mut cues: MessageWriter<SpecialCue>,
) {
    for (entity, zombie, transform, dying) in &deaths {
        if !zombie.is_sapper() {
            continue;
        }
        commands.entity(entity).remove::<(Sabotaging, Seeking)>();
        for (restore_entity, pending) in &restores {
            restore(&mut commands, &mut teleporter, pending.target);
            commands.entity(restore_entity).despawn();
        }
        if dying.killed_by().map_or(Pay::Unpaid, Attack::pay) == Pay::Paid
            && let Some(killer) = dying.killer()
        {
            bonus.write(BonusPoints {
                player: killer,
                amount: SAPPER_KILL_BONUS,
            });
        }
        let feet = transform.translation - Vec3::Y * (ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0);
        drops.write(DropPowerUp {
            at: feet,
            power_up: None,
        });
        cues.write(SpecialCue {
            cue: Cue::SapperDeath,
            at: Some(transform.translation),
        });
    }
}

/// A restore whose system is gone, or no longer Sabotaged, goes too.
pub(crate) fn prune_restores(
    mut commands: Commands,
    restores: Query<(Entity, &Restore)>,
    sabotaged: Query<(), With<Sabotaged>>,
    teleporter: Res<Teleporter>,
) {
    for (entity, pending) in &restores {
        let still = match pending.target {
            Target::Entity(target) => sabotaged.contains(target),
            Target::Teleporter => teleporter.sabotaged(),
            Target::Generator(_) => false,
        };
        if !still {
            commands.entity(entity).despawn();
        }
    }
}

/// A Sapper that makes no progress toward its goal for `SAPPER_STUCK_SECS` is moved to the path
/// node nearest its target instead of being cleaned up; so is one Out of Bounds, at once. Moved in
/// the fixed step, like the chase, as a clean cut: the easing starts from the new spot too.
fn unstick(
    mut sappers: Query<
        (
            &mut Sapper,
            &mut Transform,
            &mut TranslationEasingState,
            &mut Route,
            Option<&Seeking>,
            Has<Stunned>,
        ),
        (Without<Dying>, Without<Entering>, Without<Rising>, Without<Player>),
    >,
    players: Players,
    graph: Res<NavGraph>,
    map: Res<MapId>,
    tide: Option<Res<crate::maps::tide::Tide>>,
    time: Res<Time>,
) {
    let tide = tide.map_or_else(Default::default, |tide| tide.level());
    let half = ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0;
    for (mut sapper, mut transform, mut easing, mut route, seeking, stunned) in &mut sappers {
        let Some(player) = players.target_of(route.target, transform.translation) else {
            continue;
        };
        let goal = seeking.map_or(player.feet, |seek| seek.0);
        let feet = transform.translation - Vec3::Y * half;
        let at_goal = stunned
            || sapper.working.is_some()
            || (goal - feet).with_y(0.0).length() <= SAPPER_SABOTAGE_REACH + 0.5;
        let stuck = sapper.watch.update(transform.translation, at_goal, time.delta_secs());
        if !stuck && !map.layout().out_of_bounds(tide, transform.translation) {
            continue;
        }
        let node = graph.nodes[graph.nearest(goal)].at;
        transform.translation = node + Vec3::Y * (half + 0.02);
        easing.start = Some(transform.translation);
        *route = Route::default();
        sapper.watch = SapperWatch::new(transform.translation);
    }
}

/// Heavy footsteps while it walks.
fn footsteps(
    mut sappers: Query<(&mut Sapper, &Transform), (Without<Dying>, Without<Stunned>)>,
    mut cues: MessageWriter<SpecialCue>,
    time: Res<Time>,
) {
    for (mut sapper, transform) in &mut sappers {
        let at = transform.translation;
        let moved = at.distance(sapper.last_at) > 0.01;
        sapper.last_at = at;
        if !moved {
            continue;
        }
        sapper.step_in -= time.delta_secs();
        if sapper.step_in <= 0.0 {
            sapper.step_in = SAPPER_STEP_SECS;
            cues.write(SpecialCue {
                cue: Cue::SapperStep,
                at: Some(at),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sapper_comes_in_round_eight_to_ten_then_every_four_to_six() {
        assert_eq!(SAPPER_FIRST_ROUNDS, 8..=10);
        assert_eq!(SAPPER_ROUND_GAPS, 4..=6);
        let mut cadence = SapperCadence::new(9);
        assert!(!cadence.due(8, false, false, true));
        assert!(cadence.due(9, false, false, true));
        // It advances on appearance, not on death.
        cadence.appeared(9, 5);
        assert!(!cadence.due(10, false, false, true));
        assert!(!cadence.due(13, false, false, true));
        assert!(cadence.due(14, false, false, true));
    }

    /// The timing is the Map's: the Dam brings the Sapper sooner and more often, and every other
    /// Map keeps the usual first in Round 8 to 10, then every 4 to 6.
    #[test]
    fn the_dam_brings_its_first_sapper_in_round_six_to_eight_then_every_three_to_five() {
        let dam = &MapId::Dam.layout().sapper;
        assert_eq!((dam.first.clone(), dam.gaps.clone()), (6..=8, 3..=5));
        for map in [MapId::Greybox, MapId::Quarry, MapId::Village] {
            assert_eq!(map.layout().sapper, SapperTiming::DEFAULT, "the {}", map.name());
        }
        assert_eq!((SapperTiming::DEFAULT.first, SapperTiming::DEFAULT.gaps), (8..=10, 4..=6));
        let firsts: std::collections::BTreeSet<u32> = (0..200).map(|_| SapperCadence::for_map(dam).next).collect();
        assert_eq!(firsts, (6..=8).collect());
        let gaps: std::collections::BTreeSet<u32> = (0..200).map(|_| dam.gap()).collect();
        assert_eq!(gaps, (3..=5).collect());
    }

    #[test]
    fn a_sapper_due_on_a_reserved_round_slides_past_it() {
        let cadence = SapperCadence::new(10);
        let reserved = ReservedRounds([10, 11].into_iter().collect());
        assert!(!cadence.due_unreserved(10, false, false, true, &reserved));
        assert!(!cadence.due_unreserved(11, false, false, true, &reserved), "back to back");
        assert!(cadence.due_unreserved(12, false, false, true, &reserved));
        let none = ReservedRounds::default();
        assert!((1..=30).all(|r| cadence.due_unreserved(r, false, false, true, &none) == cadence.due(r, false, false, true)));
    }

    #[test]
    fn a_switched_off_sapper_never_comes_and_its_cadence_stays_put() {
        let cadence = SapperCadence::new(9);
        assert!((1..=60).all(|round| !cadence.due(round, false, false, false)));
        assert_eq!(cadence, SapperCadence::new(9), "it only advances on appearance");
        assert!(cadence.due(20, false, false, true), "switched back on, it's due at once");
    }

    #[test]
    fn a_due_sapper_waits_through_a_hellhound_round_and_while_one_is_alive() {
        let cadence = SapperCadence::new(8);
        assert!(!cadence.due(8, true, false, true));
        assert!(cadence.due(9, false, false, true), "still due the Round after");
        assert!(!cadence.due(9, false, true, true), "one alive at most");
    }

    #[test]
    fn the_sapper_comes_through_a_window_in_the_players_zone_first() {
        let active = ZoneSet::from_iter([zones::greybox::START_ROOM, zones::greybox::WEST_HALL]);
        let points = [(zones::greybox::START_ROOM, 1), (zones::greybox::WEST_HALL, 2), (zones::greybox::YARD, 3), (zones::greybox::START_ROOM, 4)];
        let from = |zones: &[ZoneId]| window_candidates(points, zones.iter().copied().collect(), active);
        assert_eq!(from(&[zones::greybox::START_ROOM]), [1, 4]);
        assert_eq!(from(&[zones::greybox::EAST_HALL]), [1, 2, 4]);
        assert_eq!(from(&[zones::greybox::EAST_HALL, zones::greybox::WEST_HALL]), [2], "one Player's Zone has a window");
        assert!(window_candidates([(zones::greybox::YARD, 3)], ZoneSet::from_iter([zones::greybox::START_ROOM]), active).is_empty());
    }

    fn at(target: u32, job: impl Into<Job>, x: f32, powered: bool, in_use: bool) -> Candidate<u32> {
        let spot = Vec3::new(x, 0.0, 0.0);
        Candidate {
            target,
            job: job.into(),
            spot,
            use_point: spot,
            powered,
            in_use,
        }
    }

    #[test]
    fn the_sapper_goes_for_the_system_nearest_the_player() {
        let player = Vec3::new(10.0, 0.0, 0.0);
        let picked = pick_target(
            [
                at(1, SabotageKind::MysteryBox, 0.0, true, false),
                at(2, SabotageKind::PackAPunch, 8.0, true, false),
                at(3, SabotageKind::Teleporter, 20.0, true, false),
            ],
            player,
        );
        assert_eq!(picked.map(|c| c.target), Some(2));
        assert_eq!(pick_target(Vec::<Candidate<u32>>::new(), player), None);
    }

    #[test]
    fn never_quick_revive_never_unpowered_and_never_mid_use_but_a_running_trap() {
        assert!(!can_sabotage(
            SabotageKind::Perk(Perk::QuickRevive),
            true,
            false
        ));
        assert!(can_sabotage(
            SabotageKind::Perk(Perk::Juggernog),
            true,
            false
        ));
        assert!(
            !can_sabotage(SabotageKind::Perk(Perk::Juggernog), false, false),
            "unpowered"
        );
        assert!(
            !can_sabotage(SabotageKind::Perk(Perk::Juggernog), true, true),
            "being drunk"
        );
        assert!(
            can_sabotage(SabotageKind::MysteryBox, false, false),
            "the Box needs no Power"
        );
        assert!(
            !can_sabotage(SabotageKind::MysteryBox, true, true),
            "mid-spin"
        );
        assert!(
            !can_sabotage(SabotageKind::Teleporter, true, true),
            "mid-trip"
        );
        assert!(
            !can_sabotage(SabotageKind::PackAPunch, true, true),
            "mid-upgrade"
        );
        assert!(
            can_sabotage(SabotageKind::Trap, true, true),
            "a running Trap is fair game"
        );
        let player = Vec3::ZERO;
        let picked = pick_target(
            [
                at(1, SabotageKind::Perk(Perk::QuickRevive), 1.0, true, false),
                at(2, SabotageKind::MysteryBox, 2.0, true, true),
                at(3, SabotageKind::Trap, 3.0, true, true),
            ],
            player,
        );
        assert_eq!(picked.map(|c| c.target), Some(3));
    }

    /// On a Map with Generators it goes for the Held one nearest the Player, however much nearer
    /// a system is, and only Sabotages when none is Held. A Player on the plate doesn't stop it.
    #[test]
    fn the_sapper_goes_for_the_held_generator_nearest_the_player_before_any_sabotage() {
        let player = Vec3::ZERO;
        let box_near = at(1, SabotageKind::MysteryBox, 1.0, true, false);
        let far_held = at(2, Job::Take, 30.0, true, true);
        let near_held = at(3, Job::Take, 20.0, true, false);
        // Unclaimed, Charging or Lost: not Held, so not a target.
        let not_held = at(4, Job::Take, 2.0, false, false);
        let picked = |candidates: &[Candidate<u32>]| pick_target(candidates.iter().copied(), player).map(|c| c.target);
        assert_eq!(picked(&[box_near, far_held, near_held, not_held]), Some(3));
        assert_eq!(picked(&[box_near, far_held, not_held]), Some(2), "a Player on its plate doesn't stop it");
        assert_eq!(picked(&[box_near, not_held]), Some(1), "none Held: it Sabotages");
        assert_eq!(picked(&[not_held]), None);
    }

    #[test]
    fn headshots_are_body_hits_until_the_helmet_comes_off_at_fifteen_percent() {
        assert!(helmet_holds(1000.0, 1000.0));
        assert!(helmet_holds(1000.0, 851.0));
        assert!(!helmet_holds(1000.0, 850.0));
        assert_eq!(head_zone(true), HitZone::Torso);
        assert_eq!(head_zone(false), HitZone::Head);
    }

    #[test]
    fn a_reformed_helmet_holds_until_it_has_lost_fifteen_percent_from_its_mark() {
        assert!(helmet_holds_since(1000.0, 1000.0, 1.0) && helmet_holds(1000.0, 851.0));
        assert!(helmet_holds_since(1000.0, 520.0, 0.66), "just reformed at the first mark");
        assert!(helmet_holds_since(1000.0, 511.0, 0.66));
        assert!(!helmet_holds_since(1000.0, 510.0, 0.66), "15% of max health lost from 66%");
        assert!(!helmet_holds_since(1000.0, 180.0, 0.33));
        assert!(helmet_holds_since(1000.0, 181.0, 0.33));
    }

    #[test]
    fn the_helmet_reforms_once_at_each_phase_mark() {
        let mut marks = vec![0.66, 0.33];
        assert_eq!(reform_mark(&mut marks, 0.9), None);
        assert_eq!(reform_mark(&mut marks, 0.66), Some(0.66));
        assert_eq!(marks, [0.33]);
        assert_eq!(reform_mark(&mut marks, 0.5), None, "not again at the same mark");
        assert_eq!(reform_mark(&mut marks, 0.2), Some(0.33));
        assert!(marks.is_empty());
        let mut both = vec![0.66, 0.33];
        assert_eq!(reform_mark(&mut both, 0.1), Some(0.33), "a big hit through both marks lands in the last phase");
        assert!(both.is_empty());
        let mut none: Vec<f32> = Vec::new();
        assert_eq!(reform_mark(&mut none, 0.0), None, "no marks, no reform: Classic's Sapper");
    }

    #[test]
    fn a_sabotage_takes_the_nearest_other_systems_up_to_the_number_at_once() {
        let done = at(1, SabotageKind::MysteryBox, 0.0, true, false);
        let open = [
            done,
            at(2, SabotageKind::PackAPunch, 9.0, true, false),
            at(3, SabotageKind::Trap, 3.0, true, false),
            at(4, SabotageKind::Teleporter, 1.0, true, true),
            at(5, Job::Take, 0.5, true, false),
        ];
        let ids = |n| extra_sabotages(&open, &done, n).into_iter().map(|c| c.target).collect::<Vec<_>>();
        assert_eq!(ids(1), Vec::<u32>::new(), "Classic: one at a time");
        assert_eq!(ids(2), [3], "the nearest one it can Sabotage: not in use, not a Generator");
        assert_eq!(ids(3), [3, 2]);
        assert_eq!(ids(9), [3, 2], "never more than there are");
    }

    #[test]
    fn a_sapper_stuck_ten_seconds_short_of_its_goal_is_moved() {
        let mut watch = SapperWatch::new(Vec3::ZERO);
        let mut t = 0.0;
        while !watch.update(Vec3::ZERO, false, 0.1) {
            t += 0.1;
            assert!(t < 20.0);
        }
        assert!((t - SAPPER_STUCK_SECS).abs() < 0.2, "moved at {t}");
        let mut busy = SapperWatch::new(Vec3::ZERO);
        assert!(
            (0..300).all(|_| !busy.update(Vec3::ZERO, true, 0.1)),
            "never stuck at its goal"
        );
    }

    /// A stuck Sapper is moved in the physics step, but the easing used to start from where it was
    /// stuck, so frames between steps showed it partway there. It cuts straight to the path node,
    /// on every frame offset and frame rate.
    #[test]
    fn a_stuck_sapper_moves_to_a_path_node_cleanly() {
        use crate::maps::map::PLAYER_START;
        use crate::enemies::zombie::headless::Sim;
        let graph = NavGraph::new(crate::maps::map::MapId::Greybox);
        let node = graph.nodes[graph.nearest(PLAYER_START)].at;
        let near = |a: Vec3, b: Vec3| a.with_y(0.0).distance(b.with_y(0.0)) < 0.5;
        for fps in [144.0, 60.0, 90.0] {
            for offset in 0..3 {
                let mut sim = Sim::new(fps, |app| {
                    app.add_systems(FixedUpdate, unstick);
                });
                let zombie = sim.spawn(Vec3::new(0.0, 0.0, 12.0), None);
                sim.run(5 + offset);
                let from = sim.frame(zombie).pos;
                let mut sapper = Sapper::new(from);
                sapper.watch.secs = SAPPER_STUCK_SECS - 0.05;
                sim.world_mut().entity_mut(zombie).insert(sapper);
                let samples = sim.track(zombie, sim.frames(0.3));
                for s in &samples {
                    assert!(near(s.pos, from) || near(s.pos, node), "{fps} fps, offset {offset}: a frame at {}", s.pos);
                }
                let last = samples.last().unwrap().pos;
                assert!(near(last, node), "{fps} fps, offset {offset}: ended at {last}");
            }
        }
    }

    /// As the special slot's: under the Alive Cap the Horde itself fills to.
    #[test]
    fn a_sapper_comes_under_the_same_alive_cap_as_the_horde() {
        use crate::enemies::zombie::headless::Sim;
        use crate::modifier::{Effect, Modifier, Modifiers, Source, Stat};
        use bevy::ecs::system::RunSystemOnce;
        for (alive, comes) in [(35, true), (40, false)] {
            let mut sim = Sim::new(60.0, |app| {
                app.insert_resource(ActiveZones(crate::maps::zone::ZoneSet::everything()))
                    .init_resource::<Settings>()
                    // Its own Alive Cap is 32.
                    .insert_resource(Round::in_progress(9));
            });
            let world = sim.world_mut();
            let mut modifiers = world.query::<&mut Modifiers>().single_mut(world).unwrap();
            modifiers.0.push(Modifier { stat: Stat::AliveCap, source: Source("A"), effect: Effect::Flat(8.0) });
            for _ in 0..alive {
                world.spawn(Zombie::new_for_test(100.0));
            }
            world.run_system_once(load_assets).unwrap();
            world.insert_resource(SapperCadence::new(9));
            world.insert_resource(SapperPlan { round: 9, at: Some(0), warning: Some(0.0), summoned: false });
            world.run_system_once(spawn_sapper).unwrap();
            assert_eq!(world.resource::<SapperPlan>().at.is_none(), comes, "with {alive} alive");
        }
    }
}

/// A Sapper taking a Generator on the built Dam.
#[cfg(test)]
mod taking_tests {
    use super::*;
    use crate::economy::points::BonusPoints;
    use crate::enemies::zombie::headless::Sim;
    use crate::maps::generator::SectionId;

    const TURBINE: usize = 2;

    /// The Dam with only the Turbine Hall's Generator Held, and a Sapper standing on its plate.
    fn sapper_on_the_turbine_plate() -> (Sim, Entity) {
        sapper_on_the_plate_of(TURBINE)
    }

    /// The Dam with only Generator `index` Held, and a Sapper standing on its plate.
    fn sapper_on_the_plate_of(index: usize) -> (Sim, Entity) {
        let mut sim = Sim::on(MapId::Dam, 30.0, |app| {
            app.init_resource::<Teleporter>()
                .init_resource::<Power>()
                .insert_resource(ActiveZones(crate::maps::zone::ZoneSet::everything()))
                .add_message::<BonusPoints>()
                .add_message::<DropPowerUp>()
                .add_systems(Startup, load_assets)
                .add_systems(Update, (stun_restarts, sabotage, sapper_deaths).chain());
        });
        let mut generators = Generators::for_map(MapId::Dam);
        generators.hold(index);
        sim.world_mut().insert_resource(generators);
        let at = MapId::Dam.layout().generators[index].at;
        let sapper = sim.spawn(at, None);
        // A Sapper's body, which is never cleaned up.
        sim.world_mut().entity_mut(sapper).insert((Zombie::special(SpecialKind::Sapper, 1000.0, at), Sapper::new(at), CarriesOver));
        (sim, sapper)
    }

    fn turbine(sim: &mut Sim) -> GeneratorState {
        assert_eq!(MapId::Dam.layout().generators[TURBINE].section, SectionId::TurbineHall);
        state(sim, TURBINE)
    }

    fn state(sim: &mut Sim, index: usize) -> GeneratorState {
        sim.world_mut().resource::<Generators>().states()[index]
    }

    #[test]
    fn a_sapper_takes_a_held_generator_in_eight_seconds_and_it_stays_lost_after_it_dies() {
        let (mut sim, sapper) = sapper_on_the_turbine_plate();
        sim.run(sim.frames(SAPPER_TAKE_GENERATOR_SECS - 0.5));
        assert_eq!(turbine(&mut sim), GeneratorState::Held, "still working on it");
        assert!(sim.world_mut().get::<Sabotaging>(sapper).is_some());
        sim.run(sim.frames(1.0));
        assert_eq!(turbine(&mut sim), GeneratorState::Lost);
        assert!(!sim.world_mut().resource::<Generators>().section_powered(SectionId::TurbineHall));
        sim.send(DamageZombie { player: None, zombie: sapper, damage: 1.0e9, zone: HitZone::Torso, attack: Attack::Trap });
        sim.run(sim.frames(1.0));
        assert!(sim.world_mut().get::<Dying>(sapper).is_some(), "it died");
        assert_eq!(turbine(&mut sim), GeneratorState::Lost, "a Lost Generator stays Lost");
    }

    #[test]
    fn a_stun_pauses_the_take_and_doesnt_start_it_over() {
        let (mut sim, sapper) = sapper_on_the_turbine_plate();
        sim.run(sim.frames(5.0));
        sim.send(StunZombie { zombie: sapper, secs: 3.0 });
        sim.run(sim.frames(3.0 + SAPPER_TAKE_GENERATOR_SECS - 5.0 - 0.5));
        assert_eq!(turbine(&mut sim), GeneratorState::Held, "paused while it was stunned");
        sim.run(sim.frames(1.0));
        assert_eq!(turbine(&mut sim), GeneratorState::Lost, "picked up where it left off");
    }

    /// Where the Sapper is headed.
    fn seeking(sim: &mut Sim, sapper: Entity) -> Option<Vec3> {
        sim.world_mut().get::<Seeking>(sapper).map(|seeking| seeking.0)
    }

    #[test]
    fn having_taken_one_generator_it_goes_for_the_next_held_one() {
        // The Intake Tower's is the nearer the Player up on the Crest Road, so it's taken first.
        const INTAKE: usize = 0;
        assert_eq!(MapId::Dam.layout().generators[INTAKE].section, SectionId::IntakeTower);
        let (mut sim, sapper) = sapper_on_the_plate_of(INTAKE);
        sim.world_mut().resource_mut::<Generators>().hold(TURBINE);
        sim.run(sim.frames(SAPPER_TAKE_GENERATOR_SECS + 0.5));
        assert_eq!(state(&mut sim, INTAKE), GeneratorState::Lost);
        assert_eq!(turbine(&mut sim), GeneratorState::Held);
        assert_eq!(seeking(&mut sim, sapper), Some(MapId::Dam.layout().generators[TURBINE].at), "off to the Turbine Hall's");
    }

    /// A system on an upper storey is worked from that storey's floor, not the ground's.
    #[test]
    fn it_heads_for_the_floor_under_a_system_on_an_upper_storey() {
        let (mut sim, sapper) = sapper_on_the_turbine_plate();
        sim.world_mut().resource_mut::<Generators>().lose(TURBINE);
        let crest = 2.0 * crate::maps::map::STOREY;
        // A Box on the Crest Road, two storeys up, with no Generator Held.
        let at = Vec3::new(-10.0, crest, 27.0);
        sim.world_mut().spawn((
            MysteryBox { location: 0, price: 950, teddy: true, state: BoxState::Idle },
            Transform::from_translation(at),
        ));
        sim.run(2);
        let spot = seeking(&mut sim, sapper).expect("it's headed for the Box");
        assert!((spot.y - crest).abs() < 0.1, "it heads for {spot}, not the Crest Road at {crest}");
    }

    #[test]
    fn damage_doesnt_interrupt_the_take() {
        let (mut sim, sapper) = sapper_on_the_turbine_plate();
        for _ in 0..8 {
            sim.send(DamageZombie { player: None, zombie: sapper, damage: 1.0, zone: HitZone::Torso, attack: Attack::Trap });
            sim.run(sim.frames(1.0));
        }
        sim.run(sim.frames(0.5));
        assert_eq!(turbine(&mut sim), GeneratorState::Lost);
    }
}

/// A Sapper Sabotaging a Range's Wheels on the built Archive.
#[cfg(test)]
mod wheel_tests {
    use super::*;
    use crate::economy::buy::{Purchased, Refused};
    use crate::enemies::zombie::headless::Sim;
    use crate::maps::shifting::{PieceId, WheelPost};

    /// The Archive with the Shifting systems and the Sapper's, a Sapper standing at the first Wheel of the Great Range's Rest 0, and the
    /// Player beside it.
    fn sapper_at_a_wheel() -> (Sim, Entity) {
        let mut sim = Sim::on(MapId::Archive, 60.0, |app| {
            app.add_plugins(crate::maps::shifting::ShiftingPlugin)
                .init_resource::<Teleporter>()
                .init_resource::<Power>()
                .insert_resource(ActiveZones(crate::maps::zone::ZoneSet::everything()))
                .add_message::<BonusPoints>()
                .add_message::<DropPowerUp>()
                .add_message::<Purchased>()
                .add_message::<HoldPurchased>()
                .add_message::<crate::audio::PlayCue>()
                .add_message::<crate::players::player::Teleport>()
                .add_systems(Startup, load_assets)
                .add_systems(Update, (stun_restarts, sabotage, restore_bought, sapper_deaths, prune_restores).chain());
        });
        let wheel = MapId::Archive.layout().shifting[0].wheels().iter().find(|wheel| wheel.rest == 0).unwrap();
        let spot = wheel.at;
        {
            let world = sim.world_mut();
            let mut players = world.query_filtered::<&mut Transform, With<Player>>();
            let away = Vec3::new(wheel.facing.x, 0.0, wheel.facing.y) * 6.0;
            players.iter_mut(world).next().unwrap().translation = spot + away + Vec3::Y * 1.0;
        }
        let sapper = sim.spawn(spot, None);
        sim.world_mut().entity_mut(sapper).insert((Zombie::special(SpecialKind::Sapper, 1000.0, spot), Sapper::new(spot), CarriesOver));
        (sim, sapper)
    }

    fn range(sim: &mut Sim, id: u8) -> (Entity, bool) {
        let world = sim.world_mut();
        let (entity, _) = world.query::<(Entity, &PieceState)>().iter(world).find(|(_, state)| state.id() == PieceId(id)).unwrap();
        (entity, world.get::<Sabotaged>(entity).is_some())
    }

    fn restores(sim: &mut Sim) -> Vec<(Entity, Vec3)> {
        let world = sim.world_mut();
        world.query::<(Entity, &Restore, &Transform)>().iter(world).map(|(entity, _, transform)| (entity, transform.translation)).collect()
    }

    fn phase(sim: &mut Sim, id: u8) -> PiecePhase {
        let world = sim.world_mut();
        world.query::<&PieceState>().iter(world).find(|state| state.id() == PieceId(id)).unwrap().phase()
    }

    /// The Range's Wheels are one system to the Sapper: it Sabotages the Range, not a Wheel; a Restore waits at every one of its Wheels
    /// (and at no other Range's); the Range stands at its Rest while Sabotaged and its Wheels are dead; and holding F at any one restores the
    /// Range, the other Restores going with it, so a Wheel rolls it again.
    #[test]
    fn sapper_targets_a_ranges_wheels_as_one_system() {
        assert!(can_sabotage(SabotageKind::Wheels, false, false), "a Range needs no Power");
        assert!(!can_sabotage(SabotageKind::Wheels, true, true), "never mid-roll");
        let (mut sim, sapper) = sapper_at_a_wheel();
        // It picks the system nearest the Player, which is a Wheel of the Great Range (the only one near); it works from where that Wheel stands.
        sim.run(3);
        let goal = sim.world_mut().get::<Sapper>(sapper).unwrap().goal.expect("it has a goal");
        assert_eq!(goal.job, Job::Sabotage(SabotageKind::Wheels), "the Great Range's Wheels, as one system");
        sim.world_mut().get_mut::<Transform>(sapper).unwrap().translation = goal.spot + Vec3::Y * (ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0 + 0.02);
        sim.run(sim.frames(SAPPER_SABOTAGE_SECS + 1.0));
        let (_, sabotaged) = range(&mut sim, 0);
        assert!(sabotaged, "the Great Range is Sabotaged");
        for other in 1..5 {
            assert!(!range(&mut sim, other).1, "Range {other} is untouched");
        }
        assert_eq!(phase(&mut sim, 0), PiecePhase::Rest(2), "it stands at its Rest");
        let wheels = MapId::Archive.layout().shifting[0].wheels();
        let mut pending = restores(&mut sim);
        assert_eq!(pending.len(), wheels.len(), "a Restore at every one of its Wheels");
        for wheel in wheels {
            let use_point = wheel.at + Vec3::Y * 1.1 + Vec3::new(wheel.facing.x, 0.0, wheel.facing.y) * 0.3;
            assert!(pending.iter().any(|(_, at)| at.distance(use_point) < 0.01), "a Restore at the Wheel for Rest {} at {}", wheel.rest, wheel.at);
        }
        // Its Wheels are dead.
        let dead = {
            let world = sim.world_mut();
            let mut posts = world.query::<(Entity, &WheelPost)>();
            let entities: Vec<Entity> = posts.iter(world).filter(|(_, post)| post.piece == PieceId(0)).map(|(entity, _)| entity).collect();
            entities
        };
        assert!(!dead.is_empty());
        for wheel in &dead {
            assert!(sim.world_mut().get::<Buyable>(*wheel).is_none_or(|buyable| buyable.prompt != "Press F to open this aisle"));
        }
        let player = {
            let world = sim.world_mut();
            world.query_filtered::<Entity, With<Player>>().iter(world).next().unwrap()
        };
        sim.send(Purchased { player, buyable: dead[0] });
        sim.run(sim.frames(0.5));
        assert_eq!(phase(&mut sim, 0), PiecePhase::Rest(2), "a Sabotaged Range can't be rolled");
        // Holding F at any one Wheel's Restore (the last, as it might be any) restores the Range, and every other Restore goes.
        let (restore, _) = pending.pop().unwrap();
        sim.send(HoldPurchased { player, buyable: restore });
        sim.run(5);
        assert!(!range(&mut sim, 0).1, "restored");
        assert!(restores(&mut sim).is_empty(), "and the Restores at its other Wheels went with it");
        let world = sim.world_mut();
        let to_zero = dead
            .iter()
            .copied()
            .find(|&wheel| world.get::<Buyable>(wheel).is_some_and(|buyable| buyable.prompt == "Press F to open this aisle") && world.get::<Refused>(wheel).is_none())
            .expect("a Wheel offers to open its Aisle again");
        sim.send(Purchased { player, buyable: to_zero });
        sim.run(sim.frames(0.5));
        assert!(matches!(phase(&mut sim, 0), PiecePhase::Warning { from: 2, .. }), "it rolls again: {:?}", phase(&mut sim, 0));
        assert!(sim.world_mut().get::<Dying>(sapper).is_none(), "the Sapper lived through it");
    }
}

/// A Sapper Sabotaging a Fuel Line's Valves on the built Refinery.
#[cfg(test)]
mod fuel_line_tests {
    use super::*;
    use crate::economy::buy::{HoldPurchased, Purchased};
    use crate::enemies::zombie::headless::Sim;
    use crate::maps::fire::{FirePlugin, FuelLineId, FuelLines, LineNode, Valve};

    /// The Refinery with the Fire and the Sapper's systems, a Sapper standing at the first Valve of the Bund Line (1), and the Player
    /// a few metres from it.
    fn sapper_at_a_valve() -> (Sim, Entity) {
        let mut sim = Sim::on(MapId::Refinery, 60.0, |app| {
            app.add_plugins(FirePlugin)
                .init_resource::<Teleporter>()
                .init_resource::<Power>()
                .insert_resource(ActiveZones(crate::maps::zone::ZoneSet::everything()))
                .add_message::<BonusPoints>()
                .add_message::<DropPowerUp>()
                .add_message::<HoldPurchased>()
                .add_message::<crate::audio::PlayCue>()
                .add_message::<crate::players::player::Teleport>()
                .add_systems(Startup, load_assets)
                .add_systems(Update, (stun_restarts, sabotage, restore_bought, sapper_deaths, prune_restores).chain());
        });
        let valve = MapId::Refinery.layout().fuel_lines[1].valves[0];
        let (spot, facing) = (valve.1, Vec3::new(valve.2.x, 0.0, valve.2.y));
        {
            let world = sim.world_mut();
            let mut players = world.query_filtered::<&mut Transform, With<Player>>();
            players.iter_mut(world).next().unwrap().translation = spot + facing * 4.0 + Vec3::Y * 1.0;
        }
        let sapper = sim.spawn(spot, None);
        sim.world_mut().entity_mut(sapper).insert((Zombie::special(SpecialKind::Sapper, 1000.0, spot), Sapper::new(spot), CarriesOver));
        (sim, sapper)
    }

    fn node_of(sim: &mut Sim, line: u8) -> (Entity, bool) {
        let world = sim.world_mut();
        let (entity, _) = world.query::<(Entity, &LineNode)>().iter(world).find(|(_, node)| node.line == FuelLineId(line)).unwrap();
        (entity, world.get::<Sabotaged>(entity).is_some())
    }

    fn restores(sim: &mut Sim) -> Vec<(Entity, Vec3)> {
        let world = sim.world_mut();
        world.query::<(Entity, &Restore, &Transform)>().iter(world).map(|(entity, _, transform)| (entity, transform.translation)).collect()
    }

    fn valves_of(sim: &mut Sim, line: u8) -> Vec<Entity> {
        let world = sim.world_mut();
        world.query::<(Entity, &Valve)>().iter(world).filter(|(_, valve)| valve.line == FuelLineId(line)).map(|(entity, _)| entity).collect()
    }

    /// The line's Valves are one system to the Sapper: it Sabotages the line, not a Valve; a Restore waits at both of its Valves (and at
    /// no other line's); the Valves are dead and the line goes Lit and stays Lit; and holding at either Valve restores the line, the
    /// other Restore going with it, so a Valve shuts it again.
    #[test]
    fn sapper_targets_a_fuel_lines_valves_as_one_system() {
        assert!(can_sabotage(SabotageKind::FuelLine, false, false), "a Fuel Line needs no Power");
        assert!(!can_sabotage(SabotageKind::FuelLine, true, true), "never in use");
        let (mut sim, sapper) = sapper_at_a_valve();
        // Shut the line first, so that the Sabotage has something to undo.
        sim.world_mut().resource_mut::<FuelLines>().use_valve(FuelLineId(1), false).unwrap();
        sim.run(3);
        let goal = sim.world_mut().get::<Sapper>(sapper).unwrap().goal.expect("it has a goal");
        assert_eq!(goal.job, Job::Sabotage(SabotageKind::FuelLine), "the Bund Line's Valves, as one system");
        sim.world_mut().get_mut::<Transform>(sapper).unwrap().translation = goal.spot + Vec3::Y * (ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0 + 0.02);
        sim.run(sim.frames(SAPPER_SABOTAGE_SECS + 1.0));
        assert!(node_of(&mut sim, 1).1, "the Bund Line is Sabotaged");
        for other in [0, 2, 3, 4, 5] {
            assert!(!node_of(&mut sim, other).1, "line {other} is untouched");
        }
        let valves = MapId::Refinery.layout().fuel_lines[1].valves;
        let mut pending = restores(&mut sim);
        assert_eq!(pending.len(), valves.len(), "a Restore at every one of its Valves");
        for &(_, at, facing) in valves {
            let use_point = at + Vec3::Y * 1.1 + Vec3::new(facing.x, 0.0, facing.y) * 0.3;
            assert!(pending.iter().any(|(_, spot)| spot.distance(use_point) < 0.01), "a Restore at the Valve at {at}");
        }
        // The line went straight into Flare-up, then Lit, and stays Lit; its Valves are dead.
        sim.run(sim.frames(FLARE_UP_SECS + 1.0));
        let lines = *sim.world_mut().resource::<FuelLines>();
        assert_eq!(lines.phase(FuelLineId(1)), crate::maps::fire::LinePhase::Lit);
        assert!(lines.sabotaged().contains(FuelLineId(1)));
        for valve in valves_of(&mut sim, 1) {
            assert!(sim.world_mut().get::<Buyable>(valve).is_none(), "a Sabotaged line's Valve offers nothing");
        }
        for valve in valves_of(&mut sim, 0) {
            assert!(sim.world_mut().get::<Buyable>(valve).is_some(), "another line's Valve is untouched");
        }
        // Holding at one Restore restores the line, and the other Restore goes.
        let player = {
            let world = sim.world_mut();
            world.query_filtered::<Entity, With<Player>>().iter(world).next().unwrap()
        };
        let (restore, _) = pending.pop().unwrap();
        sim.send(HoldPurchased { player, buyable: restore });
        sim.run(5);
        assert!(!node_of(&mut sim, 1).1, "restored");
        assert!(restores(&mut sim).is_empty(), "and the Restore at its other Valve went with it");
        assert!(!sim.world_mut().resource::<FuelLines>().sabotaged().contains(FuelLineId(1)));
        for valve in valves_of(&mut sim, 1) {
            let buyable = sim.world_mut().get::<Buyable>(valve).expect("a Valve offers again");
            assert_eq!(buyable.prompt, "Press Use to shut the Bund Line");
        }
        // A Valve shuts it again.
        let valve = valves_of(&mut sim, 1)[0];
        sim.send(Purchased { player, buyable: valve });
        sim.run(5);
        assert!(matches!(sim.world_mut().resource::<FuelLines>().phase(FuelLineId(1)), crate::maps::fire::LinePhase::Shut { .. }));
        assert!(sim.world_mut().get::<Dying>(sapper).is_none(), "the Sapper lived through it");
    }

    /// The Sapper's death restores the line it Sabotaged.
    #[test]
    fn the_sappers_death_restores_the_line() {
        let (mut sim, sapper) = sapper_at_a_valve();
        sim.run(3);
        let goal = sim.world_mut().get::<Sapper>(sapper).unwrap().goal.expect("it has a goal");
        sim.world_mut().get_mut::<Transform>(sapper).unwrap().translation = goal.spot + Vec3::Y * (ZOMBIE_RADIUS + ZOMBIE_CAPSULE_LENGTH / 2.0 + 0.02);
        sim.run(sim.frames(SAPPER_SABOTAGE_SECS + 1.0));
        let sabotaged = (0..6).filter(|&line| node_of(&mut sim, line).1).count();
        assert_eq!(sabotaged, 1);
        sim.send(DamageZombie { player: None, zombie: sapper, damage: 1.0e9, zone: HitZone::Torso, attack: Attack::Trap });
        sim.run(10);
        assert_eq!((0..6).filter(|&line| node_of(&mut sim, line).1).count(), 0, "the Sapper's death restores it");
        assert!(sim.world_mut().resource::<FuelLines>().sabotaged() == crate::maps::fire::LitMask::NONE);
    }
}

/// The Sapper with two Players: it looks at both of them, whichever comes first.
#[cfg(test)]
mod two_player_tests {
    use super::*;
    use crate::enemies::request::SpawnAt;
    use crate::enemies::zombie::headless::Sim;
    use crate::maps::map::BarrierId;
    use crate::maps::zone::PlayerZone;
    use crate::players::last_stand::LastStand;
    use crate::players::player::two_players::two_players_with;
    use crate::players::respawn::{AwaitingRespawn, Disconnected};
    use bevy::ecs::system::RunSystemOnce;

    const ZONES: [ZoneId; 2] = [zones::greybox::START_ROOM, zones::greybox::WEST_HALL];

    #[derive(Component)]
    struct Later;

    /// Two Players, one in each of `ZONES`, with every Zone Active.
    fn apart() -> (Sim, [Entity; 2]) {
        let (mut sim, local, teammate) = two_players_with(|app| {
            app.insert_resource(ActiveZones(ZoneSet::everything()))
                .init_resource::<Settings>()
                .insert_resource(Round::in_progress(9));
        });
        for (player, zone) in [local, teammate].into_iter().zip(ZONES) {
            sim.world_mut().entity_mut(player).insert(PlayerZone(zone));
        }
        (sim, [local, teammate])
    }

    fn zone_of(sim: &mut Sim, barrier: BarrierId) -> ZoneId {
        let world = sim.world_mut();
        world.query::<&SpawnPoint>().iter(world).find(|point| point.kind == SpawnKind::Window(barrier)).expect("its Spawn Point").zone
    }

    /// The Zones of the windows forty requested Zombies come in by.
    fn entries(sim: &mut Sim) -> ZoneSet {
        (0..40)
            .map(|_| {
                let entered = sim.world_mut().run_system_once(|mut entry: Entry| entry.resolve(SpawnAt::BarrierInActiveZone)).unwrap();
                zone_of(sim, entered.expect("a window").1.expect("a Barrier"))
            })
            .collect()
    }

    #[test]
    fn a_requested_zombie_comes_in_by_a_player_who_is_up() {
        for out in 0..2 {
            let (mut sim, players) = apart();
            assert_eq!(entries(&mut sim), ZoneSet::from_iter(ZONES), "both are up");
            let up = ZoneSet::from_iter([ZONES[1 - out]]);
            sim.world_mut().entity_mut(players[out]).insert(AwaitingRespawn);
            assert_eq!(entries(&mut sim), up, "one waits to Respawn");
            sim.world_mut().entity_mut(players[out]).remove::<AwaitingRespawn>().insert(Disconnected::default());
            assert_eq!(entries(&mut sim), up, "one has dropped");
            let last_stand = LastStand::begin(&mut sim.world_mut().get_mut::<crate::weapons::weapon::Loadout>(players[out]).unwrap());
            sim.world_mut().entity_mut(players[out]).remove::<Disconnected>().insert(last_stand);
            assert_eq!(entries(&mut sim), up, "one is Down");
        }
    }

    #[test]
    fn the_sapper_comes_in_by_a_player_who_is_up() {
        for out in 0..2 {
            let (mut sim, players) = apart();
            let world = sim.world_mut();
            world.entity_mut(players[out]).insert(AwaitingRespawn);
            // A query comes to the one who is up last.
            world.entity_mut(players[1 - out]).insert(Later);
            world.run_system_once(load_assets).unwrap();
            world.insert_resource(SapperCadence::new(9));
            world.insert_resource(SapperPlan { round: 9, at: Some(0), warning: Some(0.0), summoned: true });
            world.run_system_once(spawn_sapper).unwrap();
            let barrier = world.query_filtered::<&Entering, With<Sapper>>().single(world).expect("it came").barrier;
            assert_eq!(zone_of(&mut sim, barrier), ZONES[1 - out]);
        }
    }

    /// Two Players drinking different Perks, with a machine for each beside a Sapper.
    fn both_drinking() -> (Sim, [Entity; 2], Entity) {
        let (mut sim, local, teammate) = two_players_with(|app| {
            app.init_resource::<Teleporter>()
                .init_resource::<Power>()
                .insert_resource(ActiveZones(ZoneSet::everything()))
                .add_systems(Startup, load_assets)
                .add_systems(Update, sabotage);
        });
        // Every machine works, so only the drinking keeps one from being a target, and with the
        // Teleporter out already there is nothing else to go for.
        sim.world_mut().resource_mut::<Power>().switch_on();
        sim.world_mut().resource_mut::<Teleporter>().sabotage();
        for (player, perk) in [(local, Perk::Juggernog), (teammate, Perk::SpeedCola)] {
            sim.world_mut().entity_mut(player).insert(Drinking::new(perk));
            sim.world_mut().spawn(PerkMachine::bare(perk));
        }
        // Well clear of both Players, whom it would turn on.
        let at = Vec3::new(0.0, 0.0, 0.0);
        let sapper = sim.spawn(at, None);
        sim.world_mut().entity_mut(sapper).insert((Zombie::special(SpecialKind::Sapper, 1000.0, at), Sapper::new(at)));
        (sim, [local, teammate], sapper)
    }

    #[test]
    fn a_sapper_leaves_every_drinking_players_machine_alone() {
        let (mut sim, players, sapper) = both_drinking();
        sim.run(3);
        assert_eq!(sim.world_mut().get::<Sapper>(sapper).unwrap().goal.map(|goal| goal.job), None, "both machines are in use");
        sim.world_mut().entity_mut(players[1]).remove::<Drinking>();
        sim.run(3);
        let goal = sim.world_mut().get::<Sapper>(sapper).unwrap().goal.expect("Speed Cola is free");
        assert_eq!(goal.job, Job::Sabotage(SabotageKind::Perk(Perk::SpeedCola)));
    }

    #[test]
    fn a_blackout_leaves_every_drinking_players_machine_alone() {
        let (mut sim, players, _) = both_drinking();
        let open = |sim: &mut Sim| -> Vec<SabotageKind> {
            let graph = NavGraph::new(MapId::Greybox);
            sim.world_mut().run_system_once(move |outages: Outages| outages.open(&graph).into_iter().map(|(kind, _)| kind).collect::<Vec<_>>()).unwrap()
        };
        assert_eq!(open(&mut sim), []);
        sim.world_mut().entity_mut(players[0]).remove::<Drinking>();
        assert_eq!(open(&mut sim), [SabotageKind::Perk(Perk::Juggernog)]);
    }
}

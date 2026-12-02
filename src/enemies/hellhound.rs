//! Hellhounds: the Special Zombie of Hellhound Rounds, which replace the normal Horde every few
//! Rounds. A hound arrives in a lightning strike, runs fast, bites, and never uses Barriers. The
//! fog pulls in for the Round. From Round 16 a few hounds mix into normal Rounds too.
//!
//! The Round decides when hounds spawn (see `round.rs`); this module holds their rules, their
//! bodies, the lightning, the fog, and `SpawnHellhounds` for anything that calls hounds in.

#[cfg(test)]
use crate::maps::map::zones;
use crate::maps::darkness::Darkness;
use std::f32::consts::{FRAC_PI_2, TAU};

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::authority::HostSimulation;
use crate::layers::GameLayer;
use crate::enemies::nav::Route;
use crate::players::player::{Player, PlayerCamera};
use crate::enemies::request::{Entry, Requested, RequestedKind, SpawnAt, SpawnZombie, requested_health};
use crate::run::round::{CarriesOver, Round, RoundPhase};
use crate::state::{InRun, world_runs};
use crate::tuning::*;
use crate::enemies::target::Players;
use crate::enemies::zombie::{Dying, HitArea, HitZone, Zombie};
use crate::maps::map::{MapId, SpawnKind, SpawnPoint};
use crate::maps::zone::{ActiveZones, ZoneId, ZoneSet};
use bevy_transform_interpolation::TranslationEasingState;
use super::hellhound_rig::{self as rig, BoxPiece, HoundRig, Part};

/// When the Hellhound Rounds fall: the first in `HELLHOUND_FIRST_ROUNDS`, then one every
/// `HELLHOUND_ROUND_GAPS` Rounds after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HellhoundSchedule {
    next: u32,
    played: u32,
}

impl HellhoundSchedule {
    /// A Run's schedule, its first Hellhound Round drawn from `HELLHOUND_FIRST_ROUNDS`.
    pub fn new(first: u32) -> Self {
        Self {
            next: first,
            played: 0,
        }
    }

    /// Round `round` begins. Returns which Hellhound Round it is (1 for the first), if it is one,
    /// and books the next one `gap` Rounds later. With Hellhounds switched off (`hounds_on`
    /// false) a Round that would have been one is a normal Round, and the schedule moves on as if
    /// it happened.
    pub fn begin(&mut self, round: u32, gap: u32, hounds_on: bool) -> Option<u32> {
        if round < self.next {
            return None;
        }
        self.played += 1;
        self.next = round.saturating_add(gap);
        hounds_on.then_some(self.played)
    }

    /// Skips ahead to Round `round`: every Hellhound Round due before it is booked as played, a
    /// `gap()` Rounds apart, so the Round after a jump is a Hellhound Round only if the schedule
    /// really puts one there. Going back changes nothing.
    pub fn skip_to(&mut self, round: u32, mut gap: impl FnMut() -> u32) {
        while self.next < round {
            self.played += 1;
            self.next = self.next.saturating_add(gap().max(1));
        }
    }

    /// Whether Round `round` is due to be a Hellhound Round, which `begin` will make it. Changes
    /// nothing.
    pub fn due(&self, round: u32) -> bool {
        round >= self.next
    }

    /// How many Hellhound Rounds have begun so far.
    pub fn played(&self) -> u32 {
        self.played
    }
}

/// The Horde of Hellhound Round `count` (1 for the first) with `players` Players: that many
/// hounds each.
pub fn hellhound_horde(count: u32, players: u32) -> u32 {
    let each = if count <= HELLHOUND_HORDE_EARLY_ROUNDS {
        HELLHOUND_HORDE_EARLY
    } else {
        HELLHOUND_HORDE
    };
    each.saturating_mul(players.max(1))
}

/// How many hounds may be alive at once with `up` Players up: `HELLHOUND_ALIVE_PER_PLAYER` each,
/// and at least one Player's worth.
pub fn hellhound_alive_cap(up: u32) -> u32 {
    HELLHOUND_ALIVE_PER_PLAYER * up.max(1)
}

/// Seconds between hounds in Hellhound Round `count`.
pub fn hellhound_spawn_gap(count: u32) -> f32 {
    by_count(&HELLHOUND_SPAWN_GAPS_SECS, count)
}

/// A hound's health in Hellhound Round `count`. Mixed and called-in hounds use the latest
/// Hellhound Round's.
pub fn hellhound_health(count: u32) -> f32 {
    by_count(&HELLHOUND_HEALTH, count)
}

/// The entry for Hellhound Round `count` in a table whose last entry covers every later one.
fn by_count(table: &[f32], count: u32) -> f32 {
    let i = (count.max(1) as usize - 1).min(table.len() - 1);
    table[i]
}

/// The chance a normal spawn in Round `round` is a hound instead: none before Round 16, and none
/// with Hellhounds switched off (`hounds_on` false).
pub fn mixed_hound_chance(round: u32, hounds_on: bool) -> f64 {
    if !hounds_on {
        return 0.0;
    }
    HELLHOUND_MIXED_CHANCE
        .iter()
        .rev()
        .find(|(from, _)| round >= *from)
        .map_or(0.0, |(_, chance)| *chance)
}

/// The Hellhound Spawn Points a hound picks from, uniformly: those in Active Zones between
/// `HELLHOUND_SPAWN_MIN_DIST` of every Player in `players` and within `HELLHOUND_SPAWN_MAX_DIST`
/// of one. If none is, the one nearest that band, so a Hellhound Round never stalls for want of a spot.
pub fn hellhound_spawn_candidates(
    points: impl IntoIterator<Item = (ZoneId, Vec3)>,
    active: ZoneSet,
    players: &[Vec3],
) -> Vec<Vec3> {
    let active: Vec<Vec3> = points
        .into_iter()
        .filter(|(zone, _)| active.contains(*zone))
        .map(|(_, at)| at)
        .collect();
    let off_band = |at: &Vec3| {
        let d = players.iter().map(|player| at.distance(*player)).fold(f32::INFINITY, f32::min);
        (HELLHOUND_SPAWN_MIN_DIST - d)
            .max(d - HELLHOUND_SPAWN_MAX_DIST)
            .max(0.0)
    };
    let in_band: Vec<Vec3> = active
        .iter()
        .copied()
        .filter(|at| off_band(at) == 0.0)
        .collect();
    if !in_band.is_empty() {
        return in_band;
    }
    active
        .into_iter()
        .min_by(|a, b| off_band(a).total_cmp(&off_band(b)))
        .into_iter()
        .collect()
}

/// The fog's linear falloff (start, end) to head for: pulled in while a Hellhound Round is under
/// way, and otherwise normal, or closer on a Map with Darkness.
pub fn fog_target(hellhound_round: bool, darkness: Option<Darkness>, look_range: (f32, f32)) -> (f32, f32) {
    match (hellhound_round, darkness) {
        (true, _) => (HELLHOUND_FOG_START, HELLHOUND_FOG_END),
        (false, None) => look_range,
        (false, Some(darkness)) => (darkness.fog_start, darkness.fog_end),
    }
}

/// `current` moved toward `target` by at most `step`.
fn approach(current: f32, target: f32, step: f32) -> f32 {
    current + (target - current).clamp(-step, step)
}

/// A hound in its lightning strike: it can't be hurt, move or bite until it's over.
#[derive(Component)]
pub struct Telegraph {
    left: f32,
    /// The bolt of lightning, gone when the strike ends.
    bolt: Entity,
}

/// Calls in `count` hounds around `around` (a point on the floor), joining the current Round at
/// the latest Hellhound Round's health. The Teleporter uses this.
#[derive(Message, Debug, Clone, Copy)]
pub struct SpawnHellhounds {
    pub around: Vec3,
    pub count: u32,
}

#[derive(Resource)]
pub(super) struct HellhoundAssets {
    body: Handle<Mesh>,
    head: Handle<Mesh>,
    leg: Handle<Mesh>,
    eye: Handle<Mesh>,
    bolt: Handle<Mesh>,
    hide: Handle<StandardMaterial>,
    pub(super) eyes: Handle<StandardMaterial>,
    lightning: Handle<StandardMaterial>,
}

/// Lets the Round spawn hounds without knowing about the asset handles.
#[derive(bevy::ecs::system::SystemParam)]
pub struct HellhoundAssetsParam<'w>(Res<'w, HellhoundAssets>);

const LEG_SIZE: Vec3 = Vec3::new(0.1, 0.35, 0.1);
const NECK_SIZE: Vec3 = Vec3::new(0.18, 0.18, 0.15);
const HEAD_RADIUS: f32 = 0.15;
const BODY_RADIUS: f32 = 0.2;
const BODY_LENGTH: f32 = 0.6;
const BOLT_HEIGHT: f32 = 16.0;

pub struct HellhoundPlugin;

impl Plugin for HellhoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SpawnHellhounds>()
            .add_message::<SpawnZombie>()
            .add_systems(Startup, load_assets)
            .add_systems(Update, (rig::request_model, rig::put_on_model, rig::animate).chain().run_if(world_runs))
            .add_systems(FixedUpdate, return_out_of_bounds.in_set(HostSimulation).run_if(world_runs))
            .add_systems(
                Update,
                (
                    (spawn_around, spawn_requested_hellhounds.run_if(on_message::<SpawnZombie>), strike).in_set(HostSimulation),
                    flicker.after(strike),
                    pull_in_fog,
                )
                    .run_if(world_runs),
            );
    }
}

fn load_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(HellhoundAssets {
        // Lying along its facing (-Z).
        body: meshes.add(
            Mesh::from(Capsule3d::new(BODY_RADIUS, BODY_LENGTH))
                .rotated_by(Quat::from_rotation_x(FRAC_PI_2)),
        ),
        head: meshes.add(Sphere::new(HEAD_RADIUS)),
        // Hanging from its top, which is the hip it pivots on.
        leg: meshes.add(Mesh::from(Cuboid::from_size(LEG_SIZE)).translated_by(Vec3::NEG_Y * LEG_SIZE.y / 2.0)),
        eye: meshes.add(Sphere::new(0.03)),
        bolt: meshes.add(Cylinder::new(0.08, BOLT_HEIGHT)),
        hide: materials.add(StandardMaterial {
            base_color: Color::srgb(0.12, 0.08, 0.07),
            emissive: LinearRgba::rgb(0.25, 0.04, 0.0),
            ..default()
        }),
        eyes: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.3, 0.05),
            emissive: LinearRgba::rgb(10.0, 2.0, 0.2),
            ..default()
        }),
        lightning: materials.add(StandardMaterial {
            base_color: Color::srgb(0.8, 0.85, 1.0),
            emissive: LinearRgba::rgb(20.0, 22.0, 30.0),
            unlit: true,
            ..default()
        }),
    });
}

/// Spawns a hound standing on the floor at `at`, inside its lightning strike. Hounds never get
/// `Entering`: they come in at Hellhound Spawn Points inside the Zones, so never use Barriers.
pub fn spawn_hellhound(
    commands: &mut Commands,
    assets: &HellhoundAssetsParam,
    at: Vec3,
    health: f32,
) -> Entity {
    let assets = &assets.0;
    let centre = at + Vec3::Y * (HELLHOUND_RADIUS + 0.02);
    let hound = spawn_body(commands, assets, centre, health);
    let bolt = commands
        .spawn((InRun, bolt_of(assets), Transform::from_translation(at + Vec3::Y * BOLT_HEIGHT / 2.0)))
        .with_child(bolt_light())
        .id();
    commands.entity(hound).insert(Telegraph {
        left: HELLHOUND_TELEGRAPH_SECS,
        bolt,
    });
    hound
}

/// A hound Out of Bounds is moved at once to a fresh Hellhound Spawn Point, picked as a new hound's
/// is, rather than cleaned up. Moved in the physics step, like the chase, as a clean cut: the
/// easing starts from the new spot too.
fn return_out_of_bounds(
    mut hounds: Query<
        (&Zombie, &mut Transform, &mut TranslationEasingState, &mut Route),
        (Without<Dying>, Without<Telegraph>, Without<Player>, Without<SpawnPoint>),
    >,
    spawn_points: Query<(&Transform, &SpawnPoint), (Without<Zombie>, Without<Player>)>,
    players: Players,
    active: Option<Res<ActiveZones>>,
    map: Res<MapId>,
    tide: Option<Res<crate::maps::tide::Tide>>,
) {
    let tide = tide.map_or_else(Default::default, |tide| tide.level());
    for (zombie, mut transform, mut easing, mut route) in &mut hounds {
        if !zombie.is_hellhound() || !map.layout().out_of_bounds(tide, transform.translation) {
            continue;
        }
        let points = || {
            spawn_points
                .iter()
                .filter(|(_, point)| point.kind == SpawnKind::Hellhound)
                .map(|(t, point)| (point.zone, t.translation))
        };
        let anchors: Vec<Vec3> = players.spawn_anchors().iter().map(|spot| spot.centre).collect();
        let active = active.as_ref().map_or(ZoneSet::default(), |active| active.0);
        let mut candidates = hellhound_spawn_candidates(points(), active, &anchors);
        if candidates.is_empty() {
            candidates = hellhound_spawn_candidates(points(), map.layout().zone_ids().collect(), &anchors);
        }
        let Some(&at) = candidates.get(rand::random_range(0..candidates.len().max(1))) else {
            continue;
        };
        transform.translation = at + Vec3::Y * (HELLHOUND_RADIUS + 0.02);
        easing.start = Some(transform.translation);
        *route = Route::default();
    }
}

/// A bolt of lightning's body.
fn bolt_of(assets: &HellhoundAssets) -> (Mesh3d, MeshMaterial3d<StandardMaterial>) {
    (Mesh3d(assets.bolt.clone()), MeshMaterial3d(assets.lightning.clone()))
}

/// The light a bolt gives off, partway up it.
fn bolt_light() -> (PointLight, Transform) {
    (
        PointLight {
            color: Color::srgb(0.7, 0.8, 1.0),
            intensity: 400_000.0,
            range: 12.0,
            ..default()
        },
        Transform::from_xyz(0.0, 1.5 - BOLT_HEIGHT / 2.0, 0.0),
    )
}

/// Spawns the body of a hound the Host has, on a client: at `centre`, in a strike if it is
/// `striking` (the Host ends it, see `end_strike`), and with nothing to move it.
pub fn spawn_hellhound_puppet(commands: &mut Commands, assets: &HellhoundAssetsParam, centre: Vec3, striking: bool) -> Entity {
    let hound = spawn_body(commands, &assets.0, centre, 1.0);
    if striking {
        // The strike is the Host's to end: it is over when the Host says the hound is out.
        let floor = Vec3::Y * (HELLHOUND_RADIUS + 0.02);
        let bolt = commands
            .spawn((bolt_of(&assets.0), Transform::from_translation(Vec3::Y * BOLT_HEIGHT / 2.0 - floor), ChildOf(hound)))
            .with_child(bolt_light())
            .id();
        commands.entity(hound).insert(Telegraph { left: f32::INFINITY, bolt });
    }
    hound
}

/// A puppet hound's strike is over: the bolt is gone and the hound is loose.
pub fn end_strike(commands: &mut Commands, hound: Entity, telegraph: &Telegraph) {
    commands.entity(telegraph.bolt).despawn();
    commands.entity(hound).remove::<Telegraph>();
}

/// A hound's body, centred at `centre`.
fn spawn_body(commands: &mut Commands, assets: &HellhoundAssets, centre: Vec3, health: f32) -> Entity {
    let mut rig_parts = None;
    let hound = commands
        .spawn((
            InRun,
            Name::new("Hellhound"),
            Zombie::hellhound(health, centre),
            Route::default(),
            Mesh3d(assets.body.clone()),
            MeshMaterial3d(assets.hide.clone()),
            Transform::from_translation(centre),
            RigidBody::Kinematic,
            CustomPositionIntegration,
            TranslationInterpolation,
            Collider::sphere(HELLHOUND_RADIUS),
            CollisionLayers::new(GameLayer::Zombie, LayerMask::ALL),
        ))
        .with_children(|hound| {
            let hit_layers = CollisionLayers::new(GameLayer::ZombieHitArea, LayerMask::ALL);
            let body_y = 0.1;
            let front = -(BODY_LENGTH / 2.0 + BODY_RADIUS);
            hound.spawn((
                HitArea(HitZone::Torso),
                Transform::from_xyz(0.0, body_y, 0.0),
                Collider::cuboid(
                    BODY_RADIUS * 2.0,
                    BODY_RADIUS * 2.0,
                    BODY_LENGTH + BODY_RADIUS * 2.0,
                ),
                hit_layers,
            ));
            hound.spawn((
                HitArea(HitZone::Neck),
                Transform::from_xyz(0.0, body_y + 0.15, front - NECK_SIZE.z / 2.0),
                Collider::cuboid(NECK_SIZE.x, NECK_SIZE.y, NECK_SIZE.z),
                hit_layers,
            ));
            // The head's hit area stays put; the head you see rides a pivot at the neck's base,
            // which nods and lunges.
            let head_at = Vec3::new(0.0, body_y + 0.2, front - NECK_SIZE.z - HEAD_RADIUS * 0.8);
            hound.spawn((
                HitArea(HitZone::Head),
                Transform::from_translation(head_at),
                Collider::sphere(HEAD_RADIUS),
                hit_layers,
            ));
            let neck_base = Vec3::new(0.0, body_y + 0.05, front);
            let head_pivot = Transform::from_translation(neck_base);
            let head = hound
                .spawn((head_pivot, Visibility::default()))
                .with_children(|pivot| {
                    pivot
                        .spawn((
                            BoxPiece,
                            Mesh3d(assets.head.clone()),
                            MeshMaterial3d(assets.hide.clone()),
                            Transform::from_translation(head_at - neck_base),
                        ))
                        .with_children(|head| {
                            for x in [-0.06, 0.06] {
                                head.spawn((
                                    Mesh3d(assets.eye.clone()),
                                    MeshMaterial3d(assets.eyes.clone()),
                                    Transform::from_xyz(x, 0.04, -HEAD_RADIUS * 0.9),
                                ));
                            }
                        });
                })
                .id();
            // Four legs down to the floor: hit areas where the legs were, and a visual pivoting at
            // each hip.
            let hip_y = -HELLHOUND_RADIUS + LEG_SIZE.y;
            let leg_y = -HELLHOUND_RADIUS + LEG_SIZE.y / 2.0;
            let mut legs = Vec::new();
            for (x, z) in [(-0.13, -0.3), (0.13, -0.3), (-0.13, 0.3), (0.13, 0.3)] {
                hound.spawn((
                    HitArea(HitZone::Limb),
                    Transform::from_xyz(x, leg_y, z),
                    Collider::cuboid(LEG_SIZE.x, LEG_SIZE.y, LEG_SIZE.z),
                    hit_layers,
                ));
                let rest = Transform::from_xyz(x, hip_y, z);
                let leg = hound
                    .spawn((BoxPiece, Mesh3d(assets.leg.clone()), MeshMaterial3d(assets.hide.clone()), rest))
                    .id();
                legs.push(Part { entity: leg, rest });
            }
            rig_parts = Some(HoundRig {
                legs: [legs[0], legs[1], legs[2], legs[3]],
                head: Part { entity: head, rest: head_pivot },
                jaw: None,
                tail: None,
                torso: None,
            });
        })
        .id();
    if let Some(rig_parts) = rig_parts {
        commands.entity(hound).insert(rig_parts);
    }
    hound
}

/// Hounds called in around a point land in a ring around it, each in its own strike.
fn spawn_around(
    mut commands: Commands,
    mut requests: MessageReader<SpawnHellhounds>,
    round: Option<Res<Round>>,
    assets: HellhoundAssetsParam,
) {
    let Some(round) = round else {
        requests.clear();
        return;
    };
    let health = hellhound_health(round.hellhound_tier());
    for request in requests.read() {
        for i in 0..request.count {
            // Spread evenly round the point, with a little jitter so they don't line up.
            let angle = TAU * (i as f32 + rand::random_range(0.0..0.5)) / request.count as f32;
            let dist = rand::random_range(HELLHOUND_AROUND_MIN_DIST..HELLHOUND_AROUND_MAX_DIST);
            let at = request.around + Vec3::new(angle.cos(), 0.0, angle.sin()) * dist;
            spawn_hellhound(&mut commands, &assets, at, health);
        }
    }
}

/// Each `SpawnZombie` for a Hellhound spawns one outside the Horde, in its lightning strike: at
/// the point asked for, or at a Hellhound Spawn Point in an Active Zone. A hound never uses a
/// Barrier, so a bigger one (a Boss) comes in by the same strike. Without `holds_round` it
/// carries over like the special slot's Zombies.
pub(crate) fn spawn_requested_hellhounds(
    mut commands: Commands,
    mut requests: MessageReader<SpawnZombie>,
    round: Option<Res<Round>>,
    mut entry: Entry,
    assets: HellhoundAssetsParam,
) {
    let number = round.map_or(1, |round| round.number);
    for request in requests.read().filter(|request| request.kind == RequestedKind::Hellhound) {
        let at = match request.at {
            SpawnAt::Point(at) => Some(at),
            SpawnAt::BarrierInActiveZone => entry.hellhound_point(),
        };
        let Some(at) = at else {
            continue;
        };
        let health = requested_health(number, request.health_factor);
        let hound = spawn_hellhound(&mut commands, &assets, at, health);
        let mut entity = commands.entity(hound);
        entity.insert(Requested::of(request));
        if request.scale != 1.0 {
            // Standing on the floor at the bigger size, not sunk into it.
            let centre = at + Vec3::Y * (HELLHOUND_RADIUS * request.scale + 0.02);
            entity.insert((
                Zombie::hellhound(health, centre).scaled(request.scale),
                Transform::from_translation(centre).with_scale(Vec3::splat(request.scale)),
            ));
        }
        if !request.holds_round {
            entity.insert(CarriesOver);
        }
        if let Some(heavyweight) = request.heavyweight {
            entity.insert(heavyweight);
        }
    }
}

/// A strike lasts `HELLHOUND_TELEGRAPH_SECS`, then the hound is loose.
fn strike(
    mut commands: Commands,
    mut hounds: Query<(Entity, &mut Telegraph)>,
    time: Res<Time>,
) {
    for (entity, mut telegraph) in &mut hounds {
        telegraph.left -= time.delta_secs();
        if telegraph.left <= 0.0 {
            end_strike(&mut commands, entity, &telegraph);
        }
    }
}

/// A strike's bolt flickers while it lasts, on every machine that shows one.
fn flicker(hounds: Query<&Telegraph>, mut bolts: Query<&mut Visibility>) {
    for telegraph in &hounds {
        if let Ok(mut visibility) = bolts.get_mut(telegraph.bolt) {
            let shown = rand::random_bool(0.6);
            visibility.set_if_neq(if shown {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}

/// The fog pulls in while a Hellhound Round is under way, and clears again in the Intermission.
pub(crate) fn pull_in_fog(
    round: Option<Res<Round>>,
    mut fogs: Query<&mut DistanceFog, With<PlayerCamera>>,
    time: Res<Time>,
    map: Res<crate::maps::map::MapId>,
) {
    let hellhound_round =
        round.is_some_and(|round| round.hellhound.is_some() && round.phase == RoundPhase::Active);
    let (start, end) = fog_target(hellhound_round, map.layout().darkness, map.layout().look.fog_range);
    let step = FOG_PULL_SPEED * time.delta_secs();
    for mut fog in &mut fogs {
        if let FogFalloff::Linear { start: s, end: e } = fog.falloff
            && (s != start || e != end)
        {
            fog.falloff = FogFalloff::Linear {
                start: approach(s, start, step),
                end: approach(e, end, step),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Hellhound Rounds a schedule gives through Round 60, with every draw at `first` and
    /// `gap`.
    fn rounds(first: u32, gap: u32) -> Vec<u32> {
        let mut schedule = HellhoundSchedule::new(first);
        (1..=60)
            .filter(|&r| schedule.begin(r, gap, true).is_some())
            .collect()
    }

    #[test]
    fn the_first_hellhound_round_is_round_five_to_seven() {
        for first in HELLHOUND_FIRST_ROUNDS {
            assert_eq!(rounds(first, 4)[0], first);
        }
        assert_eq!(HELLHOUND_FIRST_ROUNDS, 5..=7);
    }

    #[test]
    fn then_one_every_four_to_five_rounds() {
        assert_eq!(rounds(5, 4)[..4], [5, 9, 13, 17]);
        assert_eq!(rounds(7, 5)[..4], [7, 12, 17, 22]);
        assert_eq!(HELLHOUND_ROUND_GAPS, 4..=5);
    }

    #[test]
    fn hellhound_rounds_count_up() {
        let mut schedule = HellhoundSchedule::new(6);
        assert_eq!(schedule.begin(5, 4, true), None);
        assert_eq!(schedule.begin(6, 4, true), Some(1));
        assert_eq!(schedule.begin(7, 4, true), None);
        assert_eq!(schedule.begin(10, 5, true), Some(2));
        assert_eq!(schedule.played(), 2);
        assert_eq!(schedule.begin(14, 4, true), None);
        assert_eq!(schedule.begin(15, 4, true), Some(3));
    }

    #[test]
    fn with_hellhounds_off_their_rounds_are_normal_and_the_schedule_moves_on() {
        let mut schedule = HellhoundSchedule::new(6);
        assert_eq!(schedule.begin(6, 4, false), None, "Round 6 is a normal Round");
        assert_eq!(schedule.played(), 1, "as if it happened");
        assert_eq!(schedule.begin(9, 4, true), None);
        // Switched back on, the next one falls where it would have.
        assert_eq!(schedule.begin(10, 4, true), Some(2));
        let mut off = HellhoundSchedule::new(5);
        assert!((1..=60).all(|r| off.begin(r, 4, false).is_none()));
    }

    #[test]
    fn no_mixed_hounds_with_hellhounds_off() {
        for round in [16, 21, 31, 100] {
            assert_eq!(mixed_hound_chance(round, false), 0.0, "round {round}");
        }
    }

    #[test]
    fn hordes_are_six_then_eight() {
        assert_eq!([1, 2, 3, 4, 10].map(|count| hellhound_horde(count, 1)), [6, 6, 8, 8, 8]);
    }

    #[test]
    fn a_hellhound_horde_is_six_or_eight_hounds_for_every_player() {
        assert_eq!([2, 3, 4].map(|n| hellhound_horde(1, n)), [12, 18, 24]);
        assert_eq!([2, 3, 4].map(|n| hellhound_horde(3, n)), [16, 24, 32]);
    }

    #[test]
    fn two_hounds_are_alive_for_every_player_up_and_never_fewer_than_one_players_worth() {
        assert_eq!([0, 1, 2, 3, 4].map(hellhound_alive_cap), [2, 2, 4, 6, 8]);
    }

    #[test]
    fn hounds_spawn_clear_of_every_player_and_near_one() {
        let points = [
            (zones::greybox::START_ROOM, Vec3::new(12.0, 0.0, 0.0)),
            (zones::greybox::START_ROOM, Vec3::new(-20.0, 0.0, 0.0)),
            (zones::greybox::START_ROOM, Vec3::new(60.0, 0.0, 0.0)),
        ];
        let active = ZoneSet::from_iter([zones::greybox::START_ROOM]);
        // Only 3 m from the second Player, the first point is out; the far one is in reach of neither.
        let players = [Vec3::ZERO, Vec3::new(15.0, 0.0, 0.0), Vec3::new(-20.0, 0.0, 15.0)];
        assert_eq!(hellhound_spawn_candidates(points, active, &players), [Vec3::new(-20.0, 0.0, 0.0)]);
    }

    #[test]
    fn spawn_gaps_shrink_to_a_second_and_a_half() {
        assert_eq!(
            [1, 2, 3, 4, 9].map(hellhound_spawn_gap),
            [3.0, 2.5, 2.0, 1.5, 1.5]
        );
    }

    #[test]
    fn health_tiers_follow_the_hellhound_round_count() {
        assert_eq!(
            [1, 2, 3, 4, 5, 20].map(hellhound_health),
            [400.0, 900.0, 1300.0, 1600.0, 1600.0, 1600.0]
        );
        assert_eq!(
            hellhound_health(0),
            400.0,
            "before any Hellhound Round, the first tier"
        );
    }

    #[test]
    fn mixed_hounds_start_at_round_sixteen() {
        let table = [
            (1, 0.0),
            (15, 0.0),
            (16, 0.01),
            (20, 0.01),
            (21, 0.02),
            (30, 0.02),
            (31, 0.03),
            (100, 0.03),
        ];
        for (round, chance) in table {
            assert_eq!(mixed_hound_chance(round, true), chance, "round {round}");
        }
    }

    #[test]
    fn hounds_spawn_in_active_zones_ten_to_twenty_five_metres_out() {
        let player = Vec3::ZERO;
        let points = [
            (zones::greybox::START_ROOM, Vec3::new(5.0, 0.0, 0.0)),
            (zones::greybox::START_ROOM, Vec3::new(12.0, 0.0, 0.0)),
            (zones::greybox::START_ROOM, Vec3::new(0.0, 0.0, -24.0)),
            (zones::greybox::YARD, Vec3::new(30.0, 0.0, 0.0)),
            (zones::greybox::WEST_HALL, Vec3::new(15.0, 0.0, 0.0)),
        ];
        let active = ZoneSet::from_iter([zones::greybox::START_ROOM, zones::greybox::YARD]);
        assert_eq!(
            hellhound_spawn_candidates(points, active, &[player]),
            [Vec3::new(12.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -24.0)]
        );
    }

    #[test]
    fn with_no_point_in_range_the_nearest_to_it_is_used() {
        let points = [
            (zones::greybox::START_ROOM, Vec3::new(3.0, 0.0, 0.0)),
            (zones::greybox::START_ROOM, Vec3::new(8.0, 0.0, 0.0)),
            (zones::greybox::YARD, Vec3::new(12.0, 0.0, 0.0)),
        ];
        let active = ZoneSet::from_iter([zones::greybox::START_ROOM]);
        assert_eq!(
            hellhound_spawn_candidates(points, active, &[Vec3::ZERO]),
            [Vec3::new(8.0, 0.0, 0.0)]
        );
        assert!(hellhound_spawn_candidates(points, ZoneSet::default(), &[Vec3::ZERO]).is_empty());
    }

    #[test]
    fn the_fog_pulls_in_for_a_hellhound_round() {
        let normal = (FOG_START, FOG_END);
        let (start, end) = fog_target(true, None, normal);
        assert!(start < FOG_START && end < FOG_END);
        assert_eq!(fog_target(false, None, normal), (FOG_START, FOG_END));
        let (dark_start, dark_end) = fog_target(true, Some(Darkness::DEFAULT), normal);
        assert!(dark_start < DARK_FOG_START && dark_end < DARK_FOG_END, "and in on a dark Map too");
        assert_eq!(approach(45.0, 20.0, 5.0), 40.0);
        assert_eq!(approach(21.0, 20.0, 5.0), 20.0);
        assert_eq!(approach(10.0, 20.0, 5.0), 15.0);
    }

    /// The fog's falloff after `secs` of `pull_in_fog` outside a Hellhound Round on `map`, starting
    /// from `from`.
    fn fog_after(map: crate::maps::map::MapId, from: (f32, f32), secs: f32) -> (f32, f32) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).insert_resource(map).add_systems(Update, pull_in_fog);
        let camera = app.world_mut().spawn((PlayerCamera, DistanceFog { falloff: FogFalloff::Linear { start: from.0, end: from.1 }, ..default() })).id();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(100)));
        for _ in 0..(secs * 10.0) as u32 {
            app.update();
        }
        let FogFalloff::Linear { start, end } = app.world().get::<DistanceFog>(camera).unwrap().falloff else { panic!("linear") };
        (start, end)
    }

    #[test]
    fn hellhound_fog_restores_to_the_looks_fog_range() {
        use crate::maps::map::MapId;
        let pulled = (HELLHOUND_FOG_START, HELLHOUND_FOG_END);
        // After the Round it clears to the Map's own range, not the constants.
        assert_eq!(fog_after(MapId::Sanatorium, pulled, 10.0), (5.0, 34.0));
        assert_eq!(fog_after(MapId::Greybox, pulled, 10.0), (FOG_START, FOG_END));
        assert_eq!(fog_target(true, None, (5.0, 34.0)), pulled);
    }

    #[test]
    fn on_a_dark_map_the_fog_rests_closer() {
        assert_eq!(fog_target(false, Some(Darkness::DEFAULT), (FOG_START, FOG_END)), (DARK_FOG_START, DARK_FOG_END));
    }

    /// A hound Out of Bounds isn't cleaned up but moved at once to a Hellhound Spawn Point, on
    /// every frame rate, with no frame anywhere between.
    #[test]
    fn a_hellhound_out_of_bounds_is_moved_to_a_hellhound_spawn_point() {
        use bevy::ecs::system::RunSystemOnce;
        use crate::enemies::zombie::headless::Sim;
        let (min, _) = MapId::Greybox.layout().plan;
        let out = Vec3::new(min.x - 2.0, 0.0, 0.0);
        for fps in [144.0, 60.0, 90.0] {
            let mut sim = Sim::new(fps, |app| {
                app.add_plugins(HellhoundPlugin).insert_resource(ActiveZones(crate::maps::zone::ZoneSet::everything()));
            });
            let world = sim.world_mut();
            let points: Vec<Vec3> = world
                .query::<(&Transform, &SpawnPoint)>()
                .iter(world)
                .filter(|(_, point)| point.kind == SpawnKind::Hellhound)
                .map(|(t, _)| t.translation)
                .collect();
            let on_a_point = |at: Vec3| points.iter().any(|p| p.with_y(0.0).distance(at.with_y(0.0)) < 0.5);
            let hound = world
                .run_system_once(move |mut commands: Commands, assets: HellhoundAssetsParam| spawn_hellhound(&mut commands, &assets, out, 100.0))
                .unwrap();
            // It waits out its strike where it is, then the first frame after shows it on a point.
            let samples = sim.track(hound, sim.frames(HELLHOUND_TELEGRAPH_SECS + 0.3));
            let moved = samples.iter().position(|s| s.pos.with_y(0.0).distance(out.with_y(0.0)) >= 0.5).expect("never moved");
            let there = samples[moved].pos;
            assert!(on_a_point(there), "{fps} fps: moved to {there}");
            assert!(!MapId::Greybox.layout().out_of_bounds(crate::maps::water::TideLevel::Low, there));
        }
    }

    /// The rig only moves what you see: the hit areas stay exactly where they were spawned, while
    /// a hound crouching in its lightning strike bends its legs.
    #[test]
    fn the_rig_poses_the_legs_and_never_moves_a_hit_area() {
        use bevy::ecs::system::RunSystemOnce;
        use crate::enemies::hellhound_rig::HoundRig;
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::new(60.0, |app| {
            app.add_plugins(HellhoundPlugin).insert_resource(ActiveZones(crate::maps::zone::ZoneSet::everything()));
        });
        let world = sim.world_mut();
        let hound = world
            .run_system_once(|mut commands: Commands, assets: HellhoundAssetsParam| spawn_hellhound(&mut commands, &assets, Vec3::new(0.0, 0.0, 5.0), 100.0))
            .unwrap();
        let hit_areas = |world: &mut World| -> Vec<Transform> {
            world.query::<(&HitArea, &Transform)>().iter(world).map(|(_, t)| *t).collect()
        };
        let before = hit_areas(sim.world_mut());
        assert_eq!(before.len(), 7, "torso, neck, head and four limbs");
        sim.run(sim.frames(0.5));
        let rig = *sim.world_mut().get::<HoundRig>(hound).expect("a hound has a rig");
        let leg = sim.world_mut().get::<Transform>(rig.legs[0].entity).unwrap().rotation;
        assert!(leg.angle_between(rig.legs[0].rest.rotation) > 0.3, "crouched in its strike");
        sim.run(sim.frames(HELLHOUND_TELEGRAPH_SECS + 0.5));
        assert_eq!(hit_areas(sim.world_mut()), before, "hit areas never move");
    }
}

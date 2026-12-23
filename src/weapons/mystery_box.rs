//! The Mystery Box: spin it for a random Box Weapon, then take it before it sinks back in. A Teddy
//! Bear refunds the spin and sends the Box to another Box Location.
//!
//! Each Box is its own entity with its own price and spin, so several can stand at once. The Box
//! that started the Run is the one that rolls Teddies and moves; a Box spawned with `teddy` off
//! (as Fire Sale's are) never does, and its spins don't count toward the Teddy table.

use avian3d::prelude::*;
use bevy::prelude::*;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt};

use crate::weapons::arsenal::{Availability, WeaponId};
use crate::authority::HostSimulation;
use crate::economy::buy::{Buyable, Offer, Offers, Purchased, charged};
use crate::weapons::equipment::Equipment;
use crate::weapons::gun_model::GunModels;
use crate::layers::GameLayer;
use std::ops::Range;

use crate::maps::machine_look;
use crate::maps::map::MapId;
use crate::modifier::{Modifier, Modifiers, Stat, resolve, resolve_count, resolve_points};
use crate::weapons::ammo_mod::{AmmoMods, ammo_mod_slots, pick_ammo_mod};
use crate::weapons::pack_a_punch::PackAPunch;
use crate::players::player::{LocalPlayer, Player};
use crate::economy::points::Points;
use crate::enemies::sapper::Sabotaged;
use crate::state::{GameState, InRun, world_runs};
use crate::tuning::*;
use crate::weapons::weapon::{Loadout, WeaponCopy};

/// The Box's size: long side, height, depth.
const BEAM_HEIGHT: f32 = 60.0;
const BEAM_RADIUS: f32 = 0.3;
/// How fast the Teddy Bear flies up, in metres a second.
const TEDDY_FLY_SPEED: f32 = 3.0;
/// Where a spun Weapon floats over the Box's centre: it rises to the top while spinning, then
/// sinks back toward the lid until it's taken or lost.
const PRIZE_LOW: f32 = 0.45;
const PRIZE_HIGH: f32 = 1.0;

/// What the Box can give: a Box Weapon, or the Monkey Bomb, which fills the Tactical slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Prize {
    Weapon(WeaponId),
    MonkeyBomb,
}

impl Prize {
    pub fn name(self) -> &'static str {
        match self {
            Prize::Weapon(id) => id.stats().name,
            Prize::MonkeyBomb => "Monkey Bomb",
        }
    }

    /// Its name as the Box shows it: an Upgraded Weapon by its Pack-a-Punch name.
    pub fn shown_name(self, upgraded: bool) -> &'static str {
        match self {
            Prize::Weapon(id) if upgraded => id.upgraded().name,
            _ => self.name(),
        }
    }
}

/// Whether a spin is free, refunded as soon as it's bought: a `roll` in [0, 1) under the chance
/// the Player's stat entries give (none in Classic).
pub fn free_spin(player: &[Modifier], roll: f64) -> bool {
    roll < f64::from(resolve(Stat::BoxFreeSpinChance, 0.0, player))
}

/// A spin's price after the Player's stat entries, from the price its owner set.
pub fn box_price(price: u64, player: &[Modifier]) -> u64 {
    resolve_points(Stat::BoxPrice, price, player)
}

/// A spin's Teddy chance after the Player's stat entries, from the Teddy table's. Never above 1.
pub fn teddy_chance_for(chance: f64, player: &[Modifier]) -> f64 {
    (chance * f64::from(resolve(Stat::TeddyChance, 1.0, player))).clamp(0.0, 1.0)
}

/// Whether a Prize comes out Upgraded: only a Weapon can, on a `roll` in [0, 1) under the chance
/// the Player's stat entries give (none in Classic).
pub fn comes_out_upgraded(prize: Prize, player: &[Modifier], roll: f64) -> bool {
    matches!(prize, Prize::Weapon(_)) && roll < f64::from(resolve(Stat::BoxUpgradeChance, 0.0, player))
}

/// The Ammo Mods an Upgraded Box Weapon comes out with: one for each `Stat::BoxAmmoModRolls`
/// (none in Classic), each picked by `roll` in [0, 1) from those it lacks, up to the Ammo Mods it
/// holds.
pub fn box_ammo_mods(player: &[Modifier], mut roll: impl FnMut() -> f32) -> AmmoMods {
    let count = (resolve_count(Stat::BoxAmmoModRolls, 0, player) as usize).min(ammo_mod_slots(player));
    let mut held = AmmoMods::NONE;
    for _ in 0..count {
        if let Some(ammo_mod) = pick_ammo_mod(held, roll()) {
            held = held.with(ammo_mod);
        }
    }
    held
}

/// How a spin ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spin {
    Prize(Prize),
    Teddy,
}

/// Where a Box is in its cycle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoxState {
    /// Ready to spin.
    Idle,
    /// Cycling through the pool for the `spinner`. `paid` is refunded to them on a Teddy; `teddy`
    /// is whether this spin can give one (and counts toward the Teddy table).
    Spinning { spinner: Entity, elapsed: f32, paid: u64, teddy: bool },
    /// A Prize waits for the `spinner` alone to take. An `upgraded` Weapon Prize comes out already
    /// Pack-a-Punched.
    Offering { spinner: Entity, prize: Prize, left: f32, counts: bool, upgraded: bool },
    /// Waiting to be spun again.
    Rearming { left: f32 },
    /// The Teddy Bear rises and flies off, then the Box shakes.
    Leaving { elapsed: f32 },
    /// Gone, reappearing at Box Location `to`.
    Away { left: f32, to: usize },
}

/// A Mystery Box standing at one of the Box Locations.
#[derive(Component)]
pub struct MysteryBox {
    /// Its Box Location: a place in the Map's `Layout::box_locations`.
    pub location: usize,
    /// What a spin costs. Whoever owns the Box's price (Fire Sale, a discount) rewrites it.
    pub price: u64,
    /// Whether this Box's spins can give a Teddy Bear and count toward the Teddy table.
    pub teddy: bool,
    pub state: BoxState,
}

impl MysteryBox {
    /// Whether the Box is standing anywhere, rather than between locations.
    pub fn present(&self) -> bool {
        !matches!(self.state, BoxState::Away { .. })
    }

    /// Runs the clock of the state the Host last said, for the show, never to its end: only the
    /// Host's word moves the Box on.
    pub fn tick_shown(&mut self, dt: f32) {
        const SHORT: f32 = 0.001;
        self.state = match self.state {
            BoxState::Spinning { spinner, elapsed, paid, teddy } => {
                BoxState::Spinning { spinner, elapsed: (elapsed + dt).min(BOX_SPIN_SECS - SHORT), paid, teddy }
            }
            BoxState::Offering { spinner, prize, left, counts, upgraded } => {
                BoxState::Offering { spinner, prize, left: (left - dt).max(SHORT), counts, upgraded }
            }
            BoxState::Rearming { left } => BoxState::Rearming { left: (left - dt).max(SHORT) },
            BoxState::Leaving { elapsed } => BoxState::Leaving { elapsed: (elapsed + dt).min(LEAVING_SECS - SHORT) },
            BoxState::Away { left, to } => BoxState::Away { left: (left - dt).max(SHORT), to },
            idle => idle,
        };
    }

    /// Puts the Box in the state the Host says, standing at `location`: gone and untouchable
    /// while it is away, solid and in sight otherwise.
    pub fn show(
        &mut self,
        commands: &mut Commands,
        entity: Entity,
        transform: &mut Transform,
        visibility: &mut Visibility,
        (map, location): (MapId, usize),
        state: BoxState,
    ) {
        if matches!(state, BoxState::Away { .. }) {
            commands.entity(entity).insert(ColliderDisabled);
            *visibility = Visibility::Hidden;
        } else {
            if self.location != location || !self.present() {
                *transform = location_transform(map, location);
            }
            commands.entity(entity).remove::<ColliderDisabled>();
            *visibility = Visibility::Inherited;
        }
        self.location = location;
        self.state = state;
    }
}

/// A Box Location, showing a rubble marker while no Box stands there.
#[derive(Component)]
pub struct BoxLocation(pub usize);

/// The moving Box's history this Run.
#[derive(Resource, Default)]
pub struct BoxRun {
    /// Box Locations still to visit before the list reshuffles, next first.
    bag: Vec<usize>,
    /// Completed pulls (taken or lost) at the current location.
    pub pulls: u32,
    /// How many times the Box has moved this Run.
    pub moves: u32,
    /// While set (during a Fire Sale), a Box between locations stays away; its move finishes
    /// once it clears.
    pub hold_moves: bool,
}

/// The parts of a Box that animate.
#[derive(Component)]
struct BoxParts {
    body: Entity,
    prize: Entity,
    teddy: Entity,
}

/// Every Box's meshes and materials, made once, so any owner can spawn another Box.
#[derive(Resource)]
pub struct BoxAssets {
    body: Handle<Mesh>,
    body_mat: Handle<StandardMaterial>,
    beam: Handle<Mesh>,
    beam_mat: Handle<StandardMaterial>,
    prize: Handle<Mesh>,
    /// The spinning Weapon's looks, cycled through each step.
    prize_mats: Vec<Handle<StandardMaterial>>,
    teddy: Handle<Mesh>,
    teddy_mat: Handle<StandardMaterial>,
    rubble: Handle<Mesh>,
    rubble_mat: Handle<StandardMaterial>,
    /// The crate's planks, straps and posts, laid over the body once the wood has loaded.
    crate_parts: machine_look::Parts,
}

impl FromWorld for BoxAssets {
    fn from_world(world: &mut World) -> Self {
        let crate_parts = {
            world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
                let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
                machine_look::prepare(&mut meshes, &mut materials, &machine_look::crate_box(), Color::srgb(0.5, 0.75, 1.0), LinearRgba::rgb(0.5, 1.2, 3.0))
            })
        };
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let body = meshes.add(Cuboid::from_size(MYSTERY_BOX_SIZE));
        let beam = meshes.add(Cylinder::new(BEAM_RADIUS, BEAM_HEIGHT));
        let prize = meshes.add(Cuboid::new(0.9, 0.16, 0.08));
        let teddy = meshes.add(Cuboid::new(0.3, 0.45, 0.22));
        let rubble = meshes.add(Cuboid::new(0.5, 0.25, 0.4));
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let prize_mats = [
            Color::srgb(0.8, 0.8, 0.85),
            Color::srgb(0.25, 0.25, 0.28),
            Color::srgb(0.55, 0.4, 0.2),
            Color::srgb(0.3, 0.45, 0.25),
            Color::srgb(0.7, 0.6, 0.3),
            Color::srgb(0.4, 0.3, 0.5),
        ]
        .map(|color| materials.add(color))
        .to_vec();
        Self {
            body,
            body_mat: materials.add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.25, 0.5),
                emissive: LinearRgba::rgb(0.05, 0.1, 0.4),
                ..default()
            }),
            beam,
            beam_mat: materials.add(StandardMaterial {
                base_color: Color::srgba(0.55, 0.8, 1.0, 0.22),
                emissive: LinearRgba::rgb(0.6, 0.9, 1.5),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                ..default()
            }),
            prize,
            prize_mats,
            teddy,
            teddy_mat: materials.add(Color::srgb(0.55, 0.35, 0.18)),
            rubble,
            rubble_mat: materials.add(Color::srgb(0.3, 0.29, 0.27)),
            crate_parts,
        }
    }
}

/// The Teddy Bear's chance on a spin, from the completed pulls at this location and whether the
/// Box is still at the location it started the Run at.
pub fn teddy_chance(pulls: u32, first_location: bool) -> f64 {
    if pulls < BOX_TEDDY_FREE_PULLS {
        0.0
    } else if pulls < BOX_TEDDY_LATE_PULLS {
        BOX_TEDDY_CHANCE_EARLY
    } else if first_location {
        BOX_TEDDY_CHANCE_FIRST_LOCATION
    } else if pulls < BOX_TEDDY_LATEST_PULLS {
        BOX_TEDDY_CHANCE_LATE
    } else {
        BOX_TEDDY_CHANCE_LATEST
    }
}

/// What a spin can give, each at weight 1. It skips any Weapon the Player holds (an Upgraded copy
/// is still its base Weapon), any limited Weapon already in play elsewhere (in another Box or in
/// Pack-a-Punch), and the Monkey Bomb unless `monkey_bomb` says it may come up.
pub fn box_pool(held: &[WeaponId], in_play: &[WeaponId], monkey_bomb: bool) -> Vec<Prize> {
    crate::tuning::WEAPONS
        .iter()
        .filter(|row| match row.availability {
            Availability::Box => true,
            Availability::LimitedBox => !in_play.contains(&row.id),
            Availability::Start | Availability::Wall(_) => false,
        })
        .map(|row| row.id)
        .filter(|id| !held.contains(id))
        .map(Prize::Weapon)
        .chain(monkey_bomb.then_some(Prize::MonkeyBomb))
        .collect()
}

/// How a spin ends: a Teddy at `teddy_chance`, otherwise a Prize from the pool. An empty pool
/// gives a Teddy, so the spin is refunded.
pub fn roll_spin<R: Rng + ?Sized>(teddy_chance: f64, pool: &[Prize], rng: &mut R) -> Spin {
    if rng.random::<f64>() < teddy_chance {
        return Spin::Teddy;
    }
    match pool {
        [] => Spin::Teddy,
        pool => Spin::Prize(pool[rng.random_range(0..pool.len())]),
    }
}

/// The Box Locations in a fresh random order, never putting `current` first.
pub fn shuffled_locations<R: Rng + ?Sized>(locations: Range<usize>, current: usize, rng: &mut R) -> Vec<usize> {
    let count = locations.len();
    let mut bag: Vec<usize> = locations.collect();
    bag.shuffle(rng);
    if count > 1 && bag[0] == current {
        let other = rng.random_range(1..count);
        bag.swap(0, other);
    }
    bag
}

/// Where the Box goes after a Teddy: the next location in the Run's list, reshuffling it when
/// it's empty.
pub fn next_location<R: Rng + ?Sized>(bag: &mut Vec<usize>, locations: Range<usize>, current: usize, rng: &mut R) -> usize {
    if bag.is_empty() {
        *bag = shuffled_locations(locations, current, rng);
    }
    bag.remove(0)
}

/// Which of the spin's slowing steps is showing after `elapsed` seconds. Each step lasts longer
/// than the one before.
pub fn spin_step(elapsed: f32) -> u32 {
    let t = (elapsed / BOX_SPIN_SECS).clamp(0.0, 1.0);
    ((BOX_SPIN_STEPS as f32 * t.sqrt()) as u32).min(BOX_SPIN_STEPS)
}

/// How long the whole Teddy sequence takes, from the bear showing to the Box vanishing.
const LEAVING_SECS: f32 = BOX_TEDDY_RISE_SECS + BOX_TEDDY_FLY_SECS + BOX_SHAKE_SECS;

/// Where a Box at a Box Location sits: its centre, turned so its front faces the Player's side.
fn location_transform(map: MapId, location: usize) -> Transform {
    let (_, at, facing) = map.layout().box_locations[location];
    Transform::from_translation(at + Vec3::Y * MYSTERY_BOX_SIZE.y / 2.0).with_rotation(Quat::from_rotation_y(facing.x.atan2(facing.y)))
}

/// Spawns a Box at a Box Location. The Run's own Box is spawned here too; Fire Sale can add more.
pub fn spawn_box(commands: &mut Commands, assets: &BoxAssets, (map, location): (MapId, usize), price: u64, teddy: bool) -> Entity {
    let body = commands
        .spawn((Mesh3d(assets.body.clone()), MeshMaterial3d(assets.body_mat.clone()), Transform::default()))
        .id();
    machine_look::spawn(commands, body, &assets.crate_parts);
    let prize = commands
        .spawn((
            Mesh3d(assets.prize.clone()),
            MeshMaterial3d(assets.prize_mats[0].clone()),
            Transform::from_xyz(0.0, PRIZE_LOW, 0.0),
            Visibility::Hidden,
        ))
        .id();
    let teddy_bear = commands
        .spawn((
            Mesh3d(assets.teddy.clone()),
            MeshMaterial3d(assets.teddy_mat.clone()),
            Transform::from_xyz(0.0, PRIZE_LOW, 0.0),
            Visibility::Hidden,
        ))
        .id();
    // The always-on beam, standing on the Box, and a glow to find it up close.
    let beam = commands
        .spawn((
            Mesh3d(assets.beam.clone()),
            MeshMaterial3d(assets.beam_mat.clone()),
            Transform::from_xyz(0.0, BEAM_HEIGHT / 2.0, 0.0),
        ))
        .id();
    let glow = commands
        .spawn((
            PointLight {
                color: Color::srgb(0.5, 0.75, 1.0),
                intensity: 60_000.0,
                range: 6.0,
                ..default()
            },
            Transform::from_xyz(0.0, 1.2, 0.0),
        ))
        .id();
    let shape = Cuboid::from_size(MYSTERY_BOX_SIZE);
    commands
        .spawn((
            InRun,
            MysteryBox {
                location,
                price,
                teddy,
                state: BoxState::Idle,
            },
            Offers::default(),
            BoxParts {
                body,
                prize,
                teddy: teddy_bear,
            },
            location_transform(map, location),
            Visibility::default(),
            RigidBody::Static,
            Collider::from(shape),
            CollisionLayers::new(GameLayer::World, LayerMask::ALL),
        ))
        .add_children(&[body, prize, teddy_bear, beam, glow])
        .id()
}

pub struct MysteryBoxPlugin;

/// A spin gave a Teddy Bear, and the Box is leaving.
#[derive(Message)]
pub struct TeddyBear {
    /// The Player whose spin it was.
    pub spinner: Entity,
}

impl Plugin for MysteryBoxPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<TeddyBear>()
            .init_resource::<BoxAssets>()
            .init_resource::<GunModels>()
            .init_resource::<BoxRun>()
            .add_systems(OnEnter(GameState::Playing), spawn_boxes)
            .add_systems(
                Update,
                (
                    (buy_boxes, run_boxes).chain().in_set(HostSimulation),
                    price_boxes,
                    animate_boxes,
                    show_rubble,
                )
                    .chain()
                    .run_if(world_runs),
            );
    }
}

/// Every Run starts with the Box at the first Box Location and rubble at the rest.
fn spawn_boxes(mut commands: Commands, assets: Res<BoxAssets>, mut run: ResMut<BoxRun>, map: Res<MapId>) {
    let locations = map.box_locations();
    *run = BoxRun {
        bag: shuffled_locations(locations.clone(), locations.start, &mut rand::rng()),
        pulls: 0,
        moves: 0,
        hold_moves: false,
    };
    for location in locations {
        let rubble = [(-0.4, 0.0, 0.3), (0.35, 0.1, -0.6), (0.1, -0.2, 1.2)].map(|(x, z, yaw)| {
            commands
                .spawn((
                    Mesh3d(assets.rubble.clone()),
                    MeshMaterial3d(assets.rubble_mat.clone()),
                    Transform::from_xyz(x, -MYSTERY_BOX_SIZE.y / 2.0 + 0.125, z).with_rotation(Quat::from_rotation_y(yaw)),
                ))
                .id()
        });
        commands
            .spawn((InRun, BoxLocation(location), location_transform(*map, location), Visibility::Hidden))
            .add_children(&rubble);
    }
    spawn_box(&mut commands, &assets, (*map, map.box_locations().start), BOX_PRICE, true);
}

/// A bought Box starts spinning for the Player who bought it (refunded at once if the spin is
/// free); a bought Prize goes to that spinner and nobody else.
fn buy_boxes(
    mut purchases: MessageReader<Purchased>,
    mut boxes: Query<&mut MysteryBox>,
    mut players: Query<(&mut Loadout, &Modifiers, &mut Equipment, &mut Points), With<Player>>,
    mut run: ResMut<BoxRun>,
) {
    for &Purchased { player, buyable } in purchases.read() {
        let Ok(mut mystery_box) = boxes.get_mut(buyable) else { continue };
        let Ok((mut loadout, modifiers, mut equipment, mut points)) = players.get_mut(player) else { continue };
        match mystery_box.state {
            BoxState::Idle => {
                // What the purchase flow charged, so a refund gives it all back.
                let mut paid = charged(Some(box_price(mystery_box.price, &modifiers.0)), &modifiers.0).unwrap_or(0);
                if free_spin(&modifiers.0, rand::random()) {
                    points.refund(paid);
                    paid = 0;
                }
                mystery_box.state = BoxState::Spinning {
                    spinner: player,
                    elapsed: 0.0,
                    paid,
                    teddy: mystery_box.teddy,
                };
            }
            // Only the Player who spun can take it; anyone else is refused.
            BoxState::Offering { spinner, prize, counts, upgraded, .. } if spinner == player => {
                match prize {
                    Prize::Weapon(id) => match loadout.slot_of(id) {
                        Some(slot) => loadout.refill(slot, &modifiers.0),
                        // Into the empty slot, or in place of the Weapon in hand.
                        None if upgraded => {
                            let mut copy = WeaponCopy::new(id).upgrade();
                            copy.ammo_mods = box_ammo_mods(&modifiers.0, rand::random::<f32>);
                            loadout.give_copy(copy);
                        }
                        None => loadout.give(id),
                    },
                    Prize::MonkeyBomb => equipment.take_monkey_bombs(),
                }
                if counts {
                    run.pulls = run.pulls.saturating_add(1);
                }
                mystery_box.state = BoxState::Rearming { left: BOX_REARM_SECS };
            }
            _ => {}
        }
    }
}

/// Runs each Box's clocks: the spin's result, a Prize timing out, re-arming, and the Teddy's move.
fn run_boxes(
    mut commands: Commands,
    time: Res<Time>,
    mut boxes: Query<(Entity, &mut MysteryBox, &mut Transform, &mut Visibility)>,
    mut players: Query<(&Loadout, &Equipment, &Modifiers, &mut Points), With<Player>>,
    pack_a_punch: Query<&PackAPunch>,
    mut run: ResMut<BoxRun>,
    mut teddies: MessageWriter<TeddyBear>,
    map: Res<MapId>,
) {
    let dt = time.delta_secs();
    // A Weapon waiting in a Box or inside Pack-a-Punch is in play.
    let mut in_play: Vec<WeaponId> = boxes
        .iter()
        .filter_map(|(_, mystery_box, ..)| match mystery_box.state {
            BoxState::Offering { prize: Prize::Weapon(id), .. } => Some(id),
            _ => None,
        })
        .chain(pack_a_punch.iter().filter_map(PackAPunch::inside))
        .collect();
    // The Monkey Bomb comes up only while none are left, and from one Box at a time.
    let mut monkey_bomb_free = !boxes.iter().any(|(_, mystery_box, ..)| {
        matches!(mystery_box.state, BoxState::Offering { prize: Prize::MonkeyBomb, .. })
    });
    let rng = &mut rand::rng();
    for (entity, mut mystery_box, mut transform, mut visibility) in &mut boxes {
        mystery_box.state = match mystery_box.state {
            BoxState::Idle => continue,
            BoxState::Spinning { spinner, elapsed, paid, teddy } => {
                let elapsed = elapsed + dt;
                if elapsed < BOX_SPIN_SECS {
                    BoxState::Spinning { spinner, elapsed, paid, teddy }
                } else if let Ok((loadout, equipment, modifiers, mut points)) = players.get_mut(spinner) {
                    // The spinner's own Weapons and Perks shape the spin, and a Teddy refunds them.
                    let held: Vec<WeaponId> = loadout.weapons().map(|weapon| weapon.id).collect();
                    let monkey_bomb = monkey_bomb_free && equipment.monkey_bomb_in_pool();
                    let chance = if teddy {
                        teddy_chance_for(teddy_chance(run.pulls, run.moves == 0), &modifiers.0)
                    } else {
                        0.0
                    };
                    match roll_spin(chance, &box_pool(&held, &in_play, monkey_bomb), rng) {
                        Spin::Prize(prize) => {
                            match prize {
                                Prize::Weapon(id) => in_play.push(id),
                                Prize::MonkeyBomb => monkey_bomb_free = false,
                            }
                            BoxState::Offering {
                                spinner,
                                prize,
                                left: BOX_PICKUP_SECS,
                                counts: teddy,
                                upgraded: comes_out_upgraded(prize, &modifiers.0, rng.random()),
                            }
                        }
                        Spin::Teddy => {
                            points.refund(paid);
                            if teddy {
                                teddies.write(TeddyBear { spinner });
                                run.pulls = 0;
                                run.moves = run.moves.saturating_add(1);
                                BoxState::Leaving { elapsed: 0.0 }
                            } else {
                                // A Box that can't move only gets here with nothing left to give.
                                BoxState::Idle
                            }
                        }
                    }
                } else {
                    // The spinner is gone: nobody to pay or to offer to.
                    BoxState::Idle
                }
            }
            BoxState::Offering { spinner, prize, left, counts, upgraded } => {
                let left = left - dt;
                if left > 0.0 {
                    BoxState::Offering { spinner, prize, left, counts, upgraded }
                } else {
                    // Lost, with no refund. It still finishes the pull.
                    if counts {
                        run.pulls = run.pulls.saturating_add(1);
                    }
                    BoxState::Rearming { left: BOX_REARM_SECS }
                }
            }
            BoxState::Rearming { left } => {
                let left = left - dt;
                if left > 0.0 { BoxState::Rearming { left } } else { BoxState::Idle }
            }
            BoxState::Leaving { elapsed } => {
                let elapsed = elapsed + dt;
                if elapsed < LEAVING_SECS {
                    BoxState::Leaving { elapsed }
                } else {
                    let to = next_location(&mut run.bag, map.box_locations(), mystery_box.location, rng);
                    commands.entity(entity).insert(ColliderDisabled);
                    *visibility = Visibility::Hidden;
                    BoxState::Away { left: BOX_MOVE_SECS, to }
                }
            }
            BoxState::Away { left, to } => {
                let left = left - dt;
                if left > 0.0 || run.hold_moves {
                    BoxState::Away { left, to }
                } else {
                    mystery_box.location = to;
                    *transform = location_transform(*map, to);
                    commands.entity(entity).remove::<ColliderDisabled>();
                    *visibility = Visibility::Inherited;
                    BoxState::Idle
                }
            }
        };
    }
}

/// Where a Box standing at `transform` is used from: the middle of the lid's front edge.
pub fn box_use_point(transform: &Transform) -> Vec3 {
    transform.translation + transform.back() * (MYSTERY_BOX_SIZE.z / 2.0) + Vec3::Y * (MYSTERY_BOX_SIZE.y / 2.0)
}

/// Each Box owns its Buyable: a spin while idle, the Prize while one waits, and nothing otherwise
/// (nor while it's Sabotaged). Each Player's price is from their own stat entries: the Buyable's is
/// the `LocalPlayer`'s, and the Host judges anyone else by the Box's `Offers`.
fn price_boxes(
    mut commands: Commands,
    mut boxes: Query<(Entity, &MysteryBox, &Transform, Option<&mut Buyable>, &mut Offers, Has<Sabotaged>)>,
    local: Query<&Modifiers, With<LocalPlayer>>,
    others: Query<(Entity, &Modifiers), (With<Player>, Without<LocalPlayer>)>,
) {
    let entries = local.iter().next().map_or(&[][..], |modifiers| &modifiers.0);
    for (entity, mystery_box, transform, buyable, mut offers, sabotaged) in &mut boxes {
        let offer = match mystery_box.state {
            _ if sabotaged => None,
            BoxState::Idle => {
                Some(("Press F for Random Weapon".to_string(), Some(box_price(mystery_box.price, entries))))
            }
            BoxState::Offering { prize, upgraded, .. } => {
                Some((format!("Press F to take {}", prize.shown_name(upgraded)), None))
            }
            _ => None,
        };
        for (player, modifiers) in &others {
            let offer = offer.as_ref().map(|(_, price)| Offer {
                price: price.map(|_| box_price(mystery_box.price, &modifiers.0)),
                tap: true,
                hold: None,
                refused: false,
            });
            if offers.get(player) != Some(offer) {
                offers.set(player, offer);
            }
        }
        let use_point = box_use_point(transform);
        match (offer, buyable) {
            (None, Some(_)) => {
                commands.entity(entity).remove::<Buyable>();
            }
            (Some((prompt, price)), None) => {
                commands.entity(entity).insert(Buyable {
                    use_point,
                    prompt,
                    price,
                    range: USE_RANGE,
                });
            }
            (Some((prompt, price)), Some(mut buyable)) => {
                if buyable.prompt != prompt {
                    buyable.prompt = prompt;
                }
                if buyable.price != price {
                    buyable.price = price;
                }
                if buyable.use_point != use_point {
                    buyable.use_point = use_point;
                }
            }
            (None, None) => {}
        }
    }
}

/// The spinning and waiting Prize, the Teddy Bear's flight, and the Box's shake.
fn animate_boxes(
    time: Res<Time>,
    assets: Res<BoxAssets>,
    guns: Res<GunModels>,
    boxes: Query<(&MysteryBox, &BoxParts)>,
    mut parts: Query<(&mut Transform, &mut Visibility), Without<MysteryBox>>,
    mut looks: Query<(&mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let now = time.elapsed_secs();
    let palette = assets.prize_mats.len();
    for (mystery_box, box_parts) in &boxes {
        // The Prize: rising while it spins, then sinking back until it's taken or lost.
        let prize = match mystery_box.state {
            // Flicking through the Weapons, one per step.
            BoxState::Spinning { elapsed, .. } => Some((
                PRIZE_LOW.lerp(PRIZE_HIGH, elapsed / BOX_SPIN_SECS),
                elapsed * 6.0,
                Some(WEAPONS[(spin_step(elapsed) as usize * 7) % WEAPONS.len()].id),
            )),
            BoxState::Offering { prize, left, .. } => Some((
                PRIZE_LOW.lerp(PRIZE_HIGH, left / BOX_PICKUP_SECS),
                0.0,
                match prize {
                    Prize::Weapon(id) => Some(id),
                    Prize::MonkeyBomb => None,
                },
            )),
            _ => None,
        };
        if let Ok((mut transform, mut visibility)) = parts.get_mut(box_parts.prize) {
            match prize {
                Some((height, yaw, look)) => {
                    visibility.set_if_neq(Visibility::Inherited);
                    *transform = Transform::from_xyz(0.0, height, 0.0).with_rotation(Quat::from_rotation_y(yaw));
                    // A Weapon's own model, or the plain block of a Monkey Bomb.
                    let (mesh, material) = match look {
                        Some(id) => (guns.world(id), guns.material.clone()),
                        None => (assets.prize.clone(), assets.prize_mats[palette - 1].clone()),
                    };
                    if let Ok((mut shown_mesh, mut shown_material)) = looks.get_mut(box_parts.prize) {
                        if shown_mesh.0 != mesh {
                            shown_mesh.0 = mesh;
                        }
                        if shown_material.0 != material {
                            shown_material.0 = material;
                        }
                    }
                }
                None => {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
        }

        let leaving = match mystery_box.state {
            BoxState::Leaving { elapsed } => Some(elapsed),
            _ => None,
        };
        // The Teddy Bear sits on the Box, then flies straight up.
        if let Ok((mut transform, mut visibility)) = parts.get_mut(box_parts.teddy) {
            match leaving.filter(|&elapsed| elapsed < BOX_TEDDY_RISE_SECS + BOX_TEDDY_FLY_SECS) {
                Some(elapsed) => {
                    visibility.set_if_neq(Visibility::Inherited);
                    let flown = (elapsed - BOX_TEDDY_RISE_SECS).max(0.0);
                    *transform = Transform::from_xyz(0.0, PRIZE_HIGH + flown * TEDDY_FLY_SPEED, 0.0)
                        .with_rotation(Quat::from_rotation_y(flown * 4.0));
                }
                None => {
                    visibility.set_if_neq(Visibility::Hidden);
                }
            }
        }
        // Then the Box shakes.
        if let Ok((mut transform, _)) = parts.get_mut(box_parts.body) {
            let shaking = leaving.is_some_and(|elapsed| elapsed >= BOX_TEDDY_RISE_SECS + BOX_TEDDY_FLY_SECS);
            let shake = if shaking {
                Transform::from_xyz((now * 41.0).sin() * 0.04, 0.0, (now * 33.0).cos() * 0.03)
                    .with_rotation(Quat::from_rotation_z((now * 29.0).sin() * 0.03))
            } else {
                Transform::default()
            };
            if *transform != shake {
                *transform = shake;
            }
        }
    }
}

/// Rubble marks every Box Location with no Box standing at it.
fn show_rubble(boxes: Query<&MysteryBox>, mut locations: Query<(&BoxLocation, &mut Visibility)>) {
    for (location, mut visibility) in &mut locations {
        let occupied = boxes.iter().any(|mystery_box| mystery_box.present() && mystery_box.location == location.0);
        visibility.set_if_neq(if occupied { Visibility::Hidden } else { Visibility::Inherited });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    fn chance(stat: Stat, c: f32) -> [Modifier; 1] {
        [Modifier {
            stat,
            source: crate::modifier::Source("test"),
            effect: crate::modifier::Effect::Chance(c, 1),
        }]
    }

    #[test]
    fn classic_spins_are_never_free_and_prizes_never_upgraded() {
        assert!(!free_spin(&[], 0.0));
        assert!(!comes_out_upgraded(Prize::Weapon(WeaponId::RayGun), &[], 0.0));
    }

    #[test]
    fn a_free_spin_entry_frees_spins_by_its_chance() {
        let entries = chance(Stat::BoxFreeSpinChance, 0.15);
        assert!(free_spin(&entries, 0.14));
        assert!(!free_spin(&entries, 0.16));
    }

    #[test]
    fn an_upgrade_entry_upgrades_weapons_but_never_the_monkey_bomb() {
        let entries = chance(Stat::BoxUpgradeChance, 0.2);
        let ray_gun = Prize::Weapon(WeaponId::RayGun);
        assert!(comes_out_upgraded(ray_gun, &entries, 0.19));
        assert!(!comes_out_upgraded(ray_gun, &entries, 0.21));
        assert!(!comes_out_upgraded(Prize::MonkeyBomb, &entries, 0.0));
        assert_eq!(ray_gun.shown_name(true), "Porter's X2 Ray Gun");
        assert_eq!(ray_gun.shown_name(false), "Ray Gun");
        assert_eq!(Prize::MonkeyBomb.shown_name(true), "Monkey Bomb");
    }

    #[test]
    fn an_ammo_mod_roll_entry_gives_an_upgraded_box_weapon_that_many_distinct_ammo_mods_up_to_its_slots() {
        let rolls = |n: f32| {
            [Modifier { stat: Stat::BoxAmmoModRolls, source: crate::modifier::Source("test"), effect: crate::modifier::Effect::Flat(n) }]
        };
        assert_eq!(box_ammo_mods(&rolls(1.0), || 0.0).len(), 1);
        assert_eq!(box_ammo_mods(&rolls(2.0), || 0.0).len(), 2, "never the same one twice");
        let slots = crate::weapons::ammo_mod::ammo_mod_slots(&[]);
        assert_eq!(box_ammo_mods(&rolls(9.0), || 0.5).len(), slots, "no more than it holds");
    }

    #[test]
    fn price_and_teddy_entries_change_the_spin() {
        let double = |stat| {
            [Modifier { stat, source: crate::modifier::Source("test"), effect: crate::modifier::Effect::Mult(2.0) }]
        };
        assert_eq!(box_price(BOX_PRICE, &[]), BOX_PRICE);
        assert_eq!(box_price(BOX_PRICE, &double(Stat::BoxPrice)), 2 * BOX_PRICE);
        let teddy = double(Stat::TeddyChance);
        assert!((teddy_chance_for(BOX_TEDDY_CHANCE_EARLY, &teddy) - 2.0 * BOX_TEDDY_CHANCE_EARLY).abs() < 1e-6);
        assert_eq!(teddy_chance_for(0.0, &teddy), 0.0, "the free pulls stay free");
        assert_eq!(teddy_chance_for(1.0, &teddy), 1.0, "never above certain");
    }

    #[test]
    fn no_teddy_in_the_first_four_pulls_at_a_location() {
        for pulls in 0..=3 {
            assert_eq!(teddy_chance(pulls, true), 0.0);
            assert_eq!(teddy_chance(pulls, false), 0.0);
        }
    }

    #[test]
    fn pulls_four_to_seven_give_a_teddy_15_percent_of_the_time() {
        for pulls in 4..=7 {
            assert_eq!(teddy_chance(pulls, true), 0.15);
            assert_eq!(teddy_chance(pulls, false), 0.15);
        }
    }

    #[test]
    fn the_first_location_always_gives_a_teddy_from_the_eighth_pull() {
        for pulls in [8, 12, 13, 50] {
            assert_eq!(teddy_chance(pulls, true), 1.0);
        }
    }

    #[test]
    fn later_locations_give_a_teddy_30_then_50_percent_of_the_time() {
        for pulls in 8..=12 {
            assert_eq!(teddy_chance(pulls, false), 0.30);
        }
        for pulls in [13, 14, 100] {
            assert_eq!(teddy_chance(pulls, false), 0.50);
        }
    }

    #[test]
    fn a_spin_with_no_teddy_chance_always_gives_a_prize() {
        let pool = box_pool(&[], &[], true);
        let rng = &mut StdRng::seed_from_u64(1);
        for _ in 0..200 {
            assert!(matches!(roll_spin(0.0, &pool, rng), Spin::Prize(prize) if pool.contains(&prize)));
        }
        for _ in 0..20 {
            assert_eq!(roll_spin(1.0, &pool, rng), Spin::Teddy);
        }
    }

    #[test]
    fn an_empty_pool_gives_a_teddy_so_the_spin_is_refunded() {
        assert_eq!(roll_spin(0.0, &[], &mut StdRng::seed_from_u64(2)), Spin::Teddy);
    }

    fn weapons(pool: &[Prize]) -> Vec<WeaponId> {
        pool.iter()
            .filter_map(|prize| match prize {
                Prize::Weapon(id) => Some(*id),
                Prize::MonkeyBomb => None,
            })
            .collect()
    }

    const LIMITED: [WeaponId; 3] = [WeaponId::Thundergun, WeaponId::Crossbow, WeaponId::BallisticKnife];

    #[test]
    fn the_pool_holds_kinos_23_box_weapons() {
        let pool = box_pool(&[], &[], true);
        assert_eq!(pool.len(), 23);
        assert!(pool.contains(&Prize::MonkeyBomb));
        let pool = weapons(&pool);
        for id in [WeaponId::M1911, WeaponId::M14, WeaponId::Olympia, WeaponId::Mp40, WeaponId::TrenchGun, WeaponId::Ak74u] {
            assert!(!pool.contains(&id), "{id:?} is never in the Box");
        }
        for id in [WeaponId::Galil, WeaponId::ChinaLake, WeaponId::RayGun].into_iter().chain(LIMITED) {
            assert!(pool.contains(&id), "{id:?}");
        }
    }

    #[test]
    fn the_pool_skips_the_monkey_bomb_while_any_are_left() {
        let pool = box_pool(&[], &[], false);
        assert!(!pool.contains(&Prize::MonkeyBomb));
        assert_eq!(pool.len(), 22);
    }

    #[test]
    fn the_pool_skips_weapons_the_player_holds() {
        let pool = weapons(&box_pool(&[WeaponId::M1911, WeaponId::Hk21], &[], false));
        assert!(!pool.contains(&WeaponId::Hk21));
        assert_eq!(pool.len(), 21);
        let pool = weapons(&box_pool(&[WeaponId::Spas12, WeaponId::Thundergun], &[], false));
        assert!(!pool.contains(&WeaponId::Spas12) && !pool.contains(&WeaponId::Thundergun));
        assert_eq!(pool.len(), 20);
    }

    #[test]
    fn the_pool_skips_a_limited_weapon_already_in_play() {
        // Waiting in another Box or inside Pack-a-Punch: either way it's in play.
        for limited in LIMITED {
            assert_eq!(limited.stats().availability, Availability::LimitedBox);
            let pool = weapons(&box_pool(&[], &[limited], false));
            assert!(!pool.contains(&limited), "{limited:?}");
            assert_eq!(pool.len(), 21, "only {limited:?} is skipped");
        }
        // An ordinary Box Weapon in another Box can still come up.
        assert!(weapons(&box_pool(&[], &[WeaponId::Galil], false)).contains(&WeaponId::Galil));
        assert!(weapons(&box_pool(&[], &[WeaponId::RayGun], false)).contains(&WeaponId::RayGun));
    }

    #[test]
    fn a_fresh_list_never_puts_the_current_location_first() {
        for seed in 0..500 {
            let rng = &mut StdRng::seed_from_u64(seed);
            for current in 0..4 {
                let bag = shuffled_locations(0..4, current, rng);
                assert_ne!(bag[0], current);
                let mut sorted = bag.clone();
                sorted.sort();
                assert_eq!(sorted, [0, 1, 2, 3], "every location once");
            }
        }
    }

    #[test]
    fn the_box_never_stays_put_and_visits_every_location_before_repeating() {
        for seed in 0..200 {
            let rng = &mut StdRng::seed_from_u64(seed);
            let mut current = 0;
            let mut bag = shuffled_locations(0..4, current, rng);
            let mut visits = Vec::new();
            for _ in 0..12 {
                let next = next_location(&mut bag, 0..4, current, rng);
                assert_ne!(next, current, "seed {seed}");
                visits.push(next);
                current = next;
            }
            // Three full lists of four: each holds every location once.
            for list in visits.chunks(4) {
                let mut sorted = list.to_vec();
                sorted.sort();
                assert_eq!(sorted, [0, 1, 2, 3], "seed {seed}");
            }
        }
    }

    #[test]
    fn the_list_reshuffles_when_empty() {
        let rng = &mut StdRng::seed_from_u64(7);
        let mut bag = Vec::new();
        let next = next_location(&mut bag, 0..4, 2, rng);
        assert_ne!(next, 2);
        assert_eq!(bag.len(), 3);
    }

    #[test]
    fn the_spin_slows_over_its_steps() {
        assert_eq!(spin_step(0.0), 0);
        assert_eq!(spin_step(BOX_SPIN_SECS), BOX_SPIN_STEPS);
        // Half the steps go by in the first quarter of the spin.
        assert_eq!(spin_step(BOX_SPIN_SECS / 4.0), BOX_SPIN_STEPS / 2);
    }
}


/// The Box with two Players: whoever spins is the only one who can take the Prize, and a Teddy
/// refunds them.
#[cfg(test)]
mod two_player_tests {
    use super::*;
    use crate::economy::buy::UseRequest;
    use crate::players::player::two_players::{balance, two_players_with};
    use crate::enemies::zombie::headless::Sim;

    fn state(sim: &mut Sim, mystery_box: Entity) -> BoxState {
        sim.world_mut().get::<MysteryBox>(mystery_box).unwrap().state
    }

    fn setup() -> (Sim, Entity, Entity, Entity) {
        let (mut sim, local, teammate) = two_players_with(|app| {
            app.add_message::<TeddyBear>()
                .init_resource::<BoxRun>()
                .add_systems(Update, (buy_boxes, run_boxes).chain());
        });
        for player in [local, teammate] {
            sim.world_mut().get_mut::<crate::economy::points::Points>(player).unwrap().balance = 10_000;
        }
        let mystery_box = sim
            .world_mut()
            .spawn((
                MysteryBox { location: 0, price: BOX_PRICE, teddy: true, state: BoxState::Idle },
                Buyable { use_point: Vec3::ZERO, prompt: String::new(), price: Some(BOX_PRICE), range: USE_RANGE },
                Transform::default(),
                Visibility::default(),
            ))
            .id();
        (sim, local, teammate, mystery_box)
    }

    #[test]
    fn a_spin_belongs_to_the_player_who_bought_it() {
        let (mut sim, local, teammate, mystery_box) = setup();
        let (local_before, teammate_before) = (balance(&mut sim, local), balance(&mut sim, teammate));
        sim.send(UseRequest { player: teammate, buyable: mystery_box, hold: false });
        sim.run(2);
        assert!(matches!(state(&mut sim, mystery_box), BoxState::Spinning { spinner, .. } if spinner == teammate));
        assert_eq!(balance(&mut sim, teammate), teammate_before - BOX_PRICE);
        assert_eq!(balance(&mut sim, local), local_before);
        sim.run(sim.frames(BOX_SPIN_SECS + 0.5));
        assert!(matches!(state(&mut sim, mystery_box), BoxState::Offering { spinner, .. } if spinner == teammate));
    }

    #[test]
    fn only_the_spinner_takes_the_prize() {
        let (mut sim, local, teammate, mystery_box) = setup();
        let prize = box_pool(&[], &[], false)[0];
        let Prize::Weapon(id) = prize else { panic!("the pool starts with a Weapon") };
        sim.world_mut().get_mut::<MysteryBox>(mystery_box).unwrap().state = BoxState::Offering {
            spinner: teammate,
            prize,
            left: BOX_PICKUP_SECS,
            counts: true,
            upgraded: false,
        };
        // A waiting Prize is free to take.
        sim.world_mut().get_mut::<Buyable>(mystery_box).unwrap().price = None;
        let local_before = balance(&mut sim, local);
        sim.send(UseRequest { player: local, buyable: mystery_box, hold: false });
        sim.run(2);
        assert!(matches!(state(&mut sim, mystery_box), BoxState::Offering { .. }), "the other Player took it");
        assert!(sim.world_mut().get::<Loadout>(local).unwrap().slot_of(id).is_none());
        assert_eq!(balance(&mut sim, local), local_before);

        sim.send(UseRequest { player: teammate, buyable: mystery_box, hold: false });
        sim.run(2);
        assert!(matches!(state(&mut sim, mystery_box), BoxState::Rearming { .. }));
        assert!(sim.world_mut().get::<Loadout>(teammate).unwrap().slot_of(id).is_some());
        assert!(sim.world_mut().get::<Loadout>(local).unwrap().slot_of(id).is_none());
    }

    #[test]
    fn a_teddy_bear_refunds_the_spinner() {
        let (mut sim, local, teammate, mystery_box) = setup();
        sim.world_mut().resource_mut::<BoxRun>().pulls = 100;
        sim.world_mut().get_mut::<MysteryBox>(mystery_box).unwrap().state =
            BoxState::Spinning { spinner: teammate, elapsed: BOX_SPIN_SECS - 0.001, paid: BOX_PRICE, teddy: true };
        let (local_before, teammate_before) = (balance(&mut sim, local), balance(&mut sim, teammate));
        sim.run(3);
        assert!(matches!(state(&mut sim, mystery_box), BoxState::Leaving { .. }));
        assert_eq!(balance(&mut sim, teammate), teammate_before + BOX_PRICE);
        assert_eq!(balance(&mut sim, local), local_before, "the refund went to the wrong Player");
    }

    /// `setup`, with the Box priced as the game prices it and each Player given `entries`.
    fn priced(entries: [&[f32]; 2]) -> (Sim, Entity, Entity, Entity) {
        use crate::modifier::{Effect, Source};
        let (mut sim, local, teammate, mystery_box) = setup();
        sim.app.add_systems(Update, price_boxes.after(run_boxes));
        sim.world_mut().entity_mut(mystery_box).insert(crate::economy::buy::Offers::default());
        for (player, factors) in [local, teammate].into_iter().zip(entries) {
            let wanted = factors.iter().map(|&factor| Modifier { stat: Stat::BoxPrice, source: Source("A"), effect: Effect::Mult(factor) });
            sim.world_mut().get_mut::<Modifiers>(player).unwrap().0.extend(wanted);
        }
        sim.run(2);
        (sim, local, teammate, mystery_box)
    }

    /// The Arsenal Pact's doubled price is on every Player alike, and doubles the price once.
    #[test]
    fn a_drawback_every_player_carries_prices_the_box_once_and_is_refunded_in_full() {
        let (mut sim, local, teammate, mystery_box) = priced([&[2.0], &[2.0]]);
        assert_eq!(sim.world_mut().get::<Buyable>(mystery_box).unwrap().price, Some(2 * BOX_PRICE), "the Prompt's");
        for player in [local, teammate] {
            sim.world_mut().get_mut::<MysteryBox>(mystery_box).unwrap().state = BoxState::Idle;
            sim.run(2);
            let before = balance(&mut sim, player);
            sim.send(UseRequest { player, buyable: mystery_box, hold: false });
            sim.run(2);
            assert_eq!(before - balance(&mut sim, player), 2 * BOX_PRICE);
            let BoxState::Spinning { paid, .. } = state(&mut sim, mystery_box) else { panic!("it isn't spinning") };
            assert_eq!(paid, 2 * BOX_PRICE, "a refund gives back what was charged");
        }
    }

    #[test]
    fn a_players_own_box_discount_is_theirs_alone() {
        let (mut sim, local, teammate, mystery_box) = priced([&[], &[0.5]]);
        assert_eq!(sim.world_mut().get::<Buyable>(mystery_box).unwrap().price, Some(BOX_PRICE), "the local Player's Prompt");
        for (player, price) in [(local, BOX_PRICE), (teammate, BOX_PRICE / 2)] {
            sim.world_mut().get_mut::<MysteryBox>(mystery_box).unwrap().state = BoxState::Idle;
            sim.run(2);
            let before = balance(&mut sim, player);
            sim.send(UseRequest { player, buyable: mystery_box, hold: false });
            sim.run(2);
            assert_eq!(before - balance(&mut sim, player), price);
        }
    }
}

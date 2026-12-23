//! Bleeding Out and coming back, in Co-op. A Co-op Last Stand that runs out is a Bleed Out: the
//! Player keeps their Points, every other Player loses a slice of theirs, and the Player waits to
//! Respawn with no body, watching a teammate. At the start of the next Round they Respawn beside a
//! teammate who is up, with the starting loadout and no Perks. The Run is over the moment no
//! Player is up.
//!
//! A Player whose connection has dropped holds their Seat all Run but is `Disconnected`: not up,
//! not there for the Host's rules. One who drops in a Last Stand or while waiting to Respawn is
//! Bled Out, without the team's loss.

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::authority::HostSimulation;
use crate::ui::hud::coop::SeatHeld;
use crate::weapons::equipment::{Equipment, FragLimits};
use crate::weapons::explosive::world_filter;
use crate::players::last_stand::{LastStand, go_down, self_revive};
use crate::modifier::Modifiers;
use crate::economy::perk::Perks;
use crate::players::player::{Health, LocalPlayer, Locomotion, Player, Seat, Stance, StanceKeys};
use crate::economy::points::Points;
use crate::run::round::{Round, RoundStarted};
use crate::state::{GameState, Paused, RunType, world_runs};
use crate::enemies::target::is_up;
use crate::tuning::*;
use crate::weapons::weapon::{Knife, Loadout, StartingLoadout};

/// A Player waiting to Respawn: they have no body, no name tag, can't be targeted or hurt, and
/// don't hold any Zone open. It stays until the next Round starts.
#[derive(Component)]
pub struct AwaitingRespawn;

/// A Player whose connection to the Host has dropped, while their Seat is held: they are never up,
/// have no body to hit, and hold nothing open. `back` is once their game has reached the Host
/// again; they are in the world once more at the start of the next Round.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Disconnected {
    pub back: bool,
}

/// How many Players a Round that begins now is sized for: every one connected, and each who has
/// dropped but whose game is back, since they are in the world again as it starts.
pub fn connected<'a>(players: impl IntoIterator<Item = Option<&'a Disconnected>>) -> u32 {
    players.into_iter().filter(|dropped| dropped.is_none_or(|dropped| dropped.back)).count() as u32
}

/// The way to a Player's game has broken, as the Host hears it.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatDropped {
    pub seat: Seat,
}

/// A Player whose Seat is held has reached the Host again, as the Host hears it.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatReturned {
    pub seat: Seat,
}

/// The Player's Co-op Last Stand ran out with no Revive.
#[derive(Message, Debug, Clone, Copy)]
pub struct BledOut {
    pub player: Entity,
}

/// The Player came back at the start of a Round, beside a teammate.
#[derive(Message, Debug, Clone, Copy)]
pub struct Respawned {
    pub player: Entity,
}

/// Run condition: the `LocalPlayer` isn't waiting to Respawn, so their Weapon can fire.
pub fn not_waiting(waiting: Query<(), (With<LocalPlayer>, With<AwaitingRespawn>)>) -> bool {
    waiting.is_empty()
}

/// What a Bleed Out takes from a teammate holding `balance` Points: `BLEED_OUT_TEAM_LOSS_FRACTION`
/// of them, rounded down.
pub fn bleed_out_loss(balance: u64) -> u64 {
    (balance as f64 * f64::from(BLEED_OUT_TEAM_LOSS_FRACTION)).floor() as u64
}

/// A Respawned Player's Points, given the Round they come back in: raised to
/// `RESPAWN_POINTS_FLOOR` from Round `RESPAWN_FLOOR_FROM_ROUND`.
pub fn respawn_points(balance: u64, round: u32) -> u64 {
    if round >= RESPAWN_FLOOR_FROM_ROUND { balance.max(RESPAWN_POINTS_FLOOR) } else { balance }
}

pub struct RespawnPlugin;

impl Plugin for RespawnPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<BledOut>()
            .add_message::<Respawned>()
            .add_message::<SeatDropped>()
            .add_message::<SeatReturned>()
            .add_observer(hold_seat_row)
            .add_observer(release_seat_row)
            .add_systems(
            Update,
            (
                (
                    (hold_seat, bleed_out.after(self_revive), return_seat, respawn).chain(),
                    game_over_when_none_up.after(go_down).after(bleed_out),
                )
                    .chain()
                    .in_set(HostSimulation),
                watch_teammate,
                stand_respawned.after(respawn),
            )
                .run_if(world_runs),
        );
    }
}

/// A dropped Player's row on the HUD is held, faded, for as long as they are `Disconnected`.
fn hold_seat_row(add: On<Add<Disconnected>>, mut commands: Commands) {
    commands.entity(add.entity).insert(SeatHeld);
}

fn release_seat_row(remove: On<Remove<Disconnected>>, mut commands: Commands) {
    if let Ok(mut player) = commands.get_entity(remove.entity) {
        player.remove::<SeatHeld>();
    }
}

/// A Player whose way to the Host has broken keeps their Seat, and nothing else of the world: they
/// have no body, hold no Revive or pause, and are out of the Run's reckoning. A Last Stand they
/// were in is a Bleed Out that costs the others nothing.
fn hold_seat(
    mut commands: Commands,
    mut dropped: MessageReader<SeatDropped>,
    mut bled_out: MessageWriter<BledOut>,
    players: Query<(Entity, &Seat, Has<LastStand>, Has<Disconnected>), With<Player>>,
) {
    for &SeatDropped { seat } in dropped.read() {
        let Some((player, _, last_stand, held)) = players.iter().find(|(_, held, ..)| **held == seat) else {
            continue;
        };
        if held {
            continue;
        }
        commands
            .entity(player)
            .insert((Disconnected::default(), ColliderDisabled))
            .remove::<(Paused, crate::players::revive::Reviving)>();
        if last_stand {
            bled_out.write(BledOut { player });
        }
    }
}

/// A held Seat whose Player has reached the Host again is back in the world at the start of the
/// next Round: it is as it was, or Bled Out and about to Respawn.
fn return_seat(
    mut commands: Commands,
    mut started: MessageReader<RoundStarted>,
    mut returned: MessageReader<SeatReturned>,
    mut players: Query<(Entity, &Seat, &mut Disconnected, Has<AwaitingRespawn>), With<Player>>,
) {
    for &SeatReturned { seat } in returned.read() {
        for (_, held, mut disconnected, _) in &mut players {
            if *held == seat {
                disconnected.back = true;
            }
        }
    }
    if started.read().count() == 0 {
        return;
    }
    for (player, _, disconnected, awaiting) in &players {
        if disconnected.back {
            commands.entity(player).remove::<Disconnected>();
            if !awaiting {
                commands.entity(player).remove::<ColliderDisabled>();
            }
        }
    }
}

/// A Player whose Last Stand ran out loses their Last Stand, body and Weapons, and every other
/// Player loses `BLEED_OUT_TEAM_LOSS_FRACTION` of their Points. They keep their own. One who has
/// dropped Bleeds Out for free.
fn bleed_out(
    mut commands: Commands,
    mut bled_out: MessageReader<BledOut>,
    mut players: Query<(Entity, &mut Points, Has<Disconnected>), With<Player>>,
    mut bodies: Query<&mut Locomotion, With<Player>>,
) {
    for &BledOut { player } in bled_out.read() {
        // The body is gone, not getting up: it leaves the Down pose Standing, with no rise, so
        // the Respawn places it Standing too.
        if let Ok(mut locomotion) = bodies.get_mut(player) {
            locomotion.stand();
        }
        let dropped = players.get(player).is_ok_and(|(.., dropped)| dropped);
        for (entity, mut points, _) in &mut players {
            if entity != player && !dropped {
                let loss = bleed_out_loss(points.balance);
                points.spend(loss);
            }
        }
        // Gone from the world until the next Round: no body to hit, no Last Stand to Revive.
        commands
            .entity(player)
            .remove::<LastStand>()
            .insert((AwaitingRespawn, ColliderDisabled, Stance::Standing.collider()));
    }
}

/// At the start of a Round every Player waiting to Respawn comes back beside a teammate who is up:
/// full Health, the Knife, the starting Weapon and Equipment, no Perks, and the Points floor.
fn respawn(
    mut started: MessageReader<RoundStarted>,
    mut commands: Commands,
    spatial: SpatialQuery,
    round: Res<Round>,
    (map, graph, lines): (Option<Res<crate::maps::map::MapId>>, Option<Res<crate::enemies::nav::NavGraph>>, Option<Res<crate::maps::fire::FuelLines>>),
    mut players: Query<
        (
            Entity,
            &mut Transform,
            &mut Health,
            &mut Loadout,
            &mut Knife,
            &mut Equipment,
            &mut Perks,
            &mut Points,
            &mut Locomotion,
            &Modifiers,
            Option<&StartingLoadout>,
            Has<AwaitingRespawn>,
            Has<LastStand>,
            Has<Disconnected>,
        ),
        With<Player>,
    >,
    mut respawned: MessageWriter<Respawned>,
) {
    if started.read().count() == 0 {
        return;
    }
    let anchors: Vec<Transform> = players
        .iter()
        .filter(|(.., awaiting, last_stand, disconnected)| is_up(*last_stand, *awaiting, *disconnected))
        .map(|(_, transform, ..)| *transform)
        .collect();
    let Some(&beside) = anchors.first() else { return };
    for (entity, mut transform, mut health, mut loadout, mut knife, mut equipment, mut perks, mut points, mut locomotion, modifiers, start, awaiting, _, disconnected) in
        &mut players
    {
        // One still away comes back with the Round their game is there for.
        if !awaiting || disconnected {
            continue;
        }
        let spot = clear_of_fire(respawn_spot(&beside, &spatial), map.as_deref(), graph.as_deref(), lines.as_deref());
        transform.translation = spot;
        // The body's physics position moves with it, or the old one wins when it's enabled again.
        commands.entity(entity).insert(Position(spot));
        transform.rotation = beside.rotation;
        health.current = health.max;
        // Their own Kit's start, as at the beginning of the Run; Classic's is the usual one.
        let start = start.copied().unwrap_or_default();
        loadout.replace(start.loadout());
        *knife = start.knife();
        *equipment = Equipment { frag_limits: FragLimits::resolve(&modifiers.0), ..start.equipment() };
        perks.0.clear();
        points.balance = respawn_points(points.balance, round.number);
        *locomotion = Locomotion::default();
        // A Respawn places the Player Standing, whatever they went down as.
        commands.entity(entity)
            .insert(Stance::Standing.collider())
            .remove::<(AwaitingRespawn, ColliderDisabled)>();
        respawned.write(Respawned { player: entity });
    }
}

/// Where a Respawn at `spot` (a capsule centre) actually lands: the same, unless it is in a Lit Blaze, when it is the nearest path node
/// outside every Lit Blaze in the Dragged Clear's search. So no Respawn is ever in a Lit Blaze.
pub(crate) fn clear_of_fire(
    spot: Vec3,
    map: Option<&crate::maps::map::MapId>,
    graph: Option<&crate::enemies::nav::NavGraph>,
    lines: Option<&crate::maps::fire::FuelLines>,
) -> Vec3 {
    use crate::maps::fire::{LitMask, outside_every_blaze};
    let lit = lines.map_or(LitMask::NONE, |lines| lines.burning());
    let (Some(map), Some(graph)) = (map, graph) else { return spot };
    let half_height = PLAYER_RADIUS + PLAYER_CAPSULE_LENGTH / 2.0;
    let feet = spot - Vec3::Y * half_height;
    if lit == LitMask::NONE || outside_every_blaze(map.layout(), lit, feet) || graph.map != *map {
        return spot;
    }
    crate::players::out_of_bounds::washed_up_target(graph, map.layout(), Default::default(), feet, crate::enemies::nav::zone_at(*map, feet + Vec3::Y * 0.1), None, lit)
        .map_or(spot, |node| node + Vec3::Y * half_height)
}

/// A Respawn places the Player Standing, the Stance they want included, in every game: on a
/// client it comes with the Host's word that they're back.
fn stand_respawned(
    mut respawned: MessageReader<Respawned>,
    mut players: Query<(&mut Locomotion, &mut Collider, Option<&mut StanceKeys>), With<Player>>,
) {
    for &Respawned { player } in respawned.read() {
        if let Ok((mut locomotion, mut collider, keys)) = players.get_mut(player) {
            StanceKeys::force_stand(&mut locomotion, &mut collider, keys);
        }
    }
}

/// Where a Player comes back beside the teammate at `beside`: the first of right, left, behind and
/// in front of them, `RESPAWN_BESIDE_DISTANCE` away, where the Player's capsule fits clear of the
/// World and there's floor under it. If none does, the teammate's own spot.
fn respawn_spot(beside: &Transform, spatial: &SpatialQuery) -> Vec3 {
    let half_height = PLAYER_RADIUS + PLAYER_CAPSULE_LENGTH / 2.0;
    // A little slimmer than the Player, so standing on the floor or against a wall isn't a hit.
    let capsule = Collider::capsule(PLAYER_RADIUS - 0.05, PLAYER_CAPSULE_LENGTH);
    let filter = world_filter();
    [beside.right(), beside.left(), beside.back(), beside.forward()]
        .into_iter()
        .map(|side| beside.translation + *side * RESPAWN_BESIDE_DISTANCE)
        .find(|&spot| {
            // Nothing solid between the teammate and the spot, so it isn't through a wall.
            let between = spot - beside.translation;
            Dir3::new(between).is_ok_and(|dir| spatial.cast_ray(beside.translation, dir, between.length(), true, &filter).is_none())
                && spatial.shape_intersections(&capsule, spot, Quat::IDENTITY, &filter).is_empty()
                && spatial.cast_ray(spot, Dir3::NEG_Y, half_height + RESPAWN_FLOOR_REACH, true, &filter).is_some()
        })
        .unwrap_or(beside.translation)
}

/// Co-op Game Over comes the moment no Player is up, whatever Last Stand time is left, unless one
/// is still to Self-Revive. Solo's Game Over is the Down itself (see `go_down`).
pub(crate) fn game_over_when_none_up(
    players: Query<(Option<&LastStand>, Has<AwaitingRespawn>, Has<Disconnected>), With<Player>>,
    run: Res<RunType>,
    mut next: ResMut<NextState<GameState>>,
) {
    // A Player on their way to a Self-Revive (a spare's solo Last Stand) is still in the Run.
    let in_play = |(stand, awaiting, disconnected): (Option<&LastStand>, bool, bool)| {
        is_up(stand.is_some(), awaiting, disconnected)
            || (!awaiting && !disconnected && stand.is_some_and(|stand| !stand.is_coop()))
    };
    if run.is_coop() && !players.is_empty() && !players.iter().any(in_play) {
        next.set(GameState::GameOver);
    }
}

/// A `LocalPlayer` waiting to Respawn watches the first teammate who is up: their body follows
/// the teammate from behind and above, and the camera on it looks wherever they turn.
fn watch_teammate(
    mut watcher: Single<&mut Transform, (With<LocalPlayer>, With<AwaitingRespawn>)>,
    up: Query<(&Transform, Has<LastStand>, Has<AwaitingRespawn>, Has<Disconnected>), (With<Player>, Without<LocalPlayer>)>,
) {
    let Some(followed) = up
        .iter()
        .find(|&(_, last_stand, awaiting, disconnected)| is_up(last_stand, awaiting, disconnected))
        .map(|(at, ..)| *at)
    else {
        return;
    };
    let behind = watcher.back() * SPECTATE_BEHIND_DISTANCE;
    watcher.translation = followed.translation + behind + Vec3::Y * SPECTATE_LIFT;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bleed_out_takes_ten_percent_rounded_down() {
        assert_eq!(bleed_out_loss(0), 0);
        assert_eq!(bleed_out_loss(1_000), 100);
        assert_eq!(bleed_out_loss(2_555), 255);
        assert_eq!(bleed_out_loss(9), 0);
    }

    #[test]
    fn a_disconnected_player_is_never_up_and_keeps_no_run_alive() {
        assert!(is_up(false, false, false));
        assert!(!is_up(false, false, true));
        let mut app = App::new();
        app.init_resource::<NextState<GameState>>().insert_resource(RunType::Coop);
        app.world_mut().spawn((Player, LastStand::shown(10.0, true)));
        app.world_mut().spawn((Player, Disconnected::default()));
        bevy::ecs::system::RunSystemOnce::run_system_once(app.world_mut(), game_over_when_none_up).unwrap();
        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::GameOver)
        ));
    }

    #[test]
    fn the_points_floor_starts_at_round_seven() {
        assert_eq!(respawn_points(300, 6), 300);
        assert_eq!(respawn_points(300, 7), 1_500);
        assert_eq!(respawn_points(4_000, 12), 4_000);
    }
}

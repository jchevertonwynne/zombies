//! Map Scripts: Lua a Map File carries, which the Host runs in a sandbox to give the Map mechanics
//! of its own (ADR 0013).
//!
//! A Script is one of the Map's assets (`AssetKind::Script`, `assets/<hash>.lua`), so the Map's
//! hash covers it and Co-op sends it with the rest of the Map. The Scripts run in the order
//! `assets` lists them, in one VM ([`vm::ScriptHost`]) made when the Run starts.
//!
//! Only the Host runs them: the VM is made in `HostSimulation`, which a client never runs. A
//! Script hears what happened ([`ScriptEvent`]) and asks for effects ([`ScriptEffect`]), which the
//! Host carries out as it would the same thing done any other way, so a client sees them through
//! what the Host already sends. The one thing about Scripts on the wire is that they stopped
//! ([`ScriptStop`], `WorldEvent::ScriptsStopped`), so every Player is told.

pub mod notice;
pub mod vm;

#[cfg(test)]
pub(crate) mod tests;

use std::path::Path;

use bevy::prelude::*;

use serde::{Deserialize, Serialize};

use crate::authority::HostSimulation;
use crate::economy::buy::Purchased;
use crate::economy::points::BonusPoints;
use crate::enemies::request::{RequestedKind, SpawnAt, SpawnProfile, SpawnZombie};
use crate::enemies::zombie::ZombieKilled;
use crate::maps::custom_assets;
use crate::maps::door::{Door, OpenAllDoors};
use crate::maps::map::MapId;
use crate::maps::power::{Power, SwitchPowerOn};
use crate::players::player::Player;
use crate::run::round::{Round, RoundStarted};
use crate::state::{GameState, world_runs};
use crate::storage::map_file::model::{AssetKind, MapFile};

#[allow(unused_imports, reason = "the module's face; the editor and validation name them")]
pub use vm::{ScriptEffect, ScriptError, ScriptEvent, ScriptHost, check_source};

/// One of a Map's Scripts, as its `Layout` holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapScript {
    /// What errors call it: `script <first digits of its hash>`.
    pub name: String,
    pub source: Vec<u8>,
}

/// The Scripts `map` names, read from its folder `dir` in the order `assets` lists them, each
/// checked to compile.
pub fn read_scripts(dir: &Path, map: &MapFile) -> Result<Vec<MapScript>, String> {
    map.assets
        .iter()
        .filter(|asset| asset.kind == AssetKind::Script)
        .map(|asset| {
            let name = format!("script {}", asset.hash.get(..8).unwrap_or(&asset.hash));
            let source = custom_assets::read(dir, asset).map_err(|why| format!("{name} can't be read: {why}"))?;
            check_source(&name, &source).map_err(|why| why.to_string())?;
            Ok(MapScript { name, source })
        })
        .collect()
}

/// The Run's Scripts, running: on the Host, made when the Run starts; `None` on a Map without
/// any, on a client, and once a Script has stopped. Not `Send`, so a non-send resource.
#[derive(Default)]
pub struct MapScripts(pub Option<ScriptHost>);

/// Why a Map's Scripts stopped, as a Player is told. Sent on the wire as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StopReason {
    /// A Script raised an error.
    Error,
    /// A Script burned more than its fuel.
    TooLong,
    /// The Scripts held more than their memory cap.
    OutOfMemory,
}

impl StopReason {
    pub fn of(error: &ScriptError) -> Self {
        match error {
            ScriptError::TooLong => StopReason::TooLong,
            ScriptError::OutOfMemory => StopReason::OutOfMemory,
            _ => StopReason::Error,
        }
    }

    /// What the Players read.
    pub fn sentence(self) -> &'static str {
        match self {
            StopReason::Error => "This Map's Scripts stopped: a Script hit an error.",
            StopReason::TooLong => "This Map's Scripts stopped: a Script ran too long.",
            StopReason::OutOfMemory => "This Map's Scripts stopped: a Script used too much memory.",
        }
    }
}

/// Set on the Host when the Run's Scripts stop, and on a client when the Host says so: shown to
/// every Player (`notice`). Cleared when a Run starts.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptStop(pub Option<StopReason>);

pub struct MapScriptPlugin;

impl Plugin for MapScriptPlugin {
    fn build(&self, app: &mut App) {
        app.init_non_send::<MapScripts>()
            .init_resource::<ScriptStop>()
            .add_message::<RoundStarted>()
            .add_message::<BonusPoints>()
            .add_message::<Purchased>()
            .add_message::<ZombieKilled>()
            .add_message::<OpenAllDoors>()
            .add_message::<SwitchPowerOn>()
            .add_message::<SpawnZombie>()
            .add_systems(OnEnter(GameState::Playing), (clear_stop, start_scripts.in_set(HostSimulation)).chain())
            .add_systems(Update, run_events.in_set(HostSimulation).run_if(world_runs))
            .add_systems(Update, notice::show.run_if(world_runs));
    }
}

fn clear_stop(mut stop: ResMut<ScriptStop>) {
    *stop = ScriptStop::default();
}

/// The Run's Map's Scripts are loaded and run to the end of their top level, where they say which
/// events they listen to. A Script that fails there leaves the Run without Scripts.
fn start_scripts(world: &mut World) {
    let scripts = world.get_resource::<MapId>().map_or(&[][..], |map| map.layout().scripts);
    let host = if scripts.is_empty() {
        None
    } else {
        // `game.random` is seeded afresh each Run; only the Host runs Scripts, so no other machine
        // needs the same numbers.
        match ScriptHost::load_seeded(scripts.iter().map(|script| (script.name.as_str(), script.source.as_slice())), rand::random::<u64>()) {
            Ok(host) => Some(host),
            Err(why) => {
                warn!("the Map's Scripts are off for this Run: {why}");
                world.resource_mut::<ScriptStop>().0 = Some(StopReason::of(&why));
                None
            }
        }
    };
    world.insert_non_send(MapScripts(host));
}

/// Tells the Scripts what happened this frame (Rounds that began, Doors bought, the Power coming
/// on, Zombies killed) and carries out what they ask.
#[allow(clippy::too_many_arguments)]
fn run_events(
    mut rounds: MessageReader<RoundStarted>,
    mut purchases: MessageReader<Purchased>,
    mut kills: MessageReader<ZombieKilled>,
    round: Option<Res<Round>>,
    power: Option<Res<Power>>,
    mut was_on: Local<bool>,
    doors: Query<&Door>,
    mut scripts: NonSendMut<MapScripts>,
    mut stop: ResMut<ScriptStop>,
    players: Query<Entity, With<Player>>,
    mut bonus: MessageWriter<BonusPoints>,
    mut open: MessageWriter<OpenAllDoors>,
    mut power_on: MessageWriter<SwitchPowerOn>,
    mut spawn: MessageWriter<SpawnZombie>,
) {
    let mut events = Vec::new();
    for _ in rounds.read() {
        if let Some(round) = round.as_ref() {
            events.push(ScriptEvent::RoundStarted { round: round.number });
        }
    }
    for purchase in purchases.read() {
        if let Some(price) = doors.get(purchase.buyable).ok().and_then(|door| door.price) {
            events.push(ScriptEvent::DoorBought { price });
        }
    }
    let on = power.is_some_and(|power| power.is_on());
    if on && !*was_on {
        events.push(ScriptEvent::PowerOn);
    }
    *was_on = on;
    events.extend(kills.read().map(|kill| ScriptEvent::ZombieKilled { headshot: kill.headshot }));
    if scripts.0.is_none() {
        return;
    }
    for event in events {
        for effect in fire(&mut scripts, &mut stop, event) {
            match effect {
                ScriptEffect::AwardPoints(amount) => {
                    bonus.write_batch(players.iter().map(|player| BonusPoints { player, amount }));
                }
                ScriptEffect::OpenAllDoors => {
                    open.write(OpenAllDoors);
                }
                ScriptEffect::SwitchPowerOn => {
                    power_on.write(SwitchPowerOn);
                }
                ScriptEffect::SpawnZombies(count) => {
                    spawn.write_batch((0..count).map(|_| SpawnZombie {
                        kind: RequestedKind::Walker,
                        health_factor: 1.0,
                        scale: 1.0,
                        at: SpawnAt::BarrierInActiveZone,
                        holds_round: false,
                        profile: SpawnProfile::default(),
                        heavyweight: None,
                        tag: None,
                        outside_cap: true,
                    }));
                }
            }
        }
    }
}

/// `event`'s effects, or none if there are no Scripts. A Script that fails stops the Scripts for
/// the rest of the Run, and every Player is told (`ScriptStop`).
fn fire(scripts: &mut MapScripts, stop: &mut ScriptStop, event: ScriptEvent) -> Vec<ScriptEffect> {
    let Some(host) = scripts.0.as_mut() else { return Vec::new() };
    match host.fire(event) {
        Ok(effects) => effects,
        Err(why) => {
            warn!("the Map's Scripts are off for the rest of the Run: {why}");
            stop.0 = Some(StopReason::of(&why));
            scripts.0 = None;
            Vec::new()
        }
    }
}

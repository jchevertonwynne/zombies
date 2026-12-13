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
//! what the Host already sends. Nothing about Scripts is on the wire.

pub mod vm;

#[cfg(test)]
pub(crate) mod tests;

use std::path::Path;

use bevy::prelude::*;

use crate::authority::HostSimulation;
use crate::economy::points::BonusPoints;
use crate::maps::custom_assets;
use crate::maps::map::MapId;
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

pub struct MapScriptPlugin;

impl Plugin for MapScriptPlugin {
    fn build(&self, app: &mut App) {
        app.init_non_send::<MapScripts>()
            .add_message::<RoundStarted>()
            .add_message::<BonusPoints>()
            .add_systems(OnEnter(GameState::Playing), start_scripts.in_set(HostSimulation))
            .add_systems(Update, round_started.in_set(HostSimulation).run_if(world_runs));
    }
}

/// The Run's Map's Scripts are loaded and run to the end of their top level, where they say which
/// events they listen to. A Script that fails there leaves the Run without Scripts.
fn start_scripts(world: &mut World) {
    let scripts = world.get_resource::<MapId>().map_or(&[][..], |map| map.layout().scripts);
    let host = if scripts.is_empty() {
        None
    } else {
        ScriptHost::load(scripts.iter().map(|script| (script.name.as_str(), script.source.as_slice())))
            .inspect_err(|why| warn!("the Map's Scripts are off for this Run: {why}"))
            .ok()
    };
    world.insert_non_send(MapScripts(host));
}

/// Tells the Scripts each Round that begins, and carries out what they ask.
fn round_started(
    mut started: MessageReader<RoundStarted>,
    round: Option<Res<Round>>,
    mut scripts: NonSendMut<MapScripts>,
    players: Query<Entity, With<Player>>,
    mut bonus: MessageWriter<BonusPoints>,
) {
    for _ in started.read() {
        let Some(round) = round.as_ref() else { continue };
        let effects = fire(&mut scripts, ScriptEvent::RoundStarted { round: round.number });
        for effect in effects {
            match effect {
                ScriptEffect::AwardPoints(amount) => {
                    bonus.write_batch(players.iter().map(|player| BonusPoints { player, amount }));
                }
            }
        }
    }
}

/// `event`'s effects, or none if there are no Scripts. A Script that fails stops the Scripts for
/// the rest of the Run.
fn fire(scripts: &mut MapScripts, event: ScriptEvent) -> Vec<ScriptEffect> {
    let Some(host) = scripts.0.as_mut() else { return Vec::new() };
    match host.fire(event) {
        Ok(effects) => effects,
        Err(why) => {
            warn!("the Map's Scripts are off for the rest of the Run: {why}");
            scripts.0 = None;
            Vec::new()
        }
    }
}

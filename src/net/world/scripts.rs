//! A Map's Scripts stopping, told to every Player (#735). The Scripts run only on the Host, so a
//! client can't see them fail; the Host says so once, and to a Player who comes back, and each
//! machine shows the same line (`maps::script::notice`).

use bevy::prelude::*;

use super::{Heard, Mirror, SeatReturned, Tell, WorldEvent};
use crate::audio::PlayCue;
use crate::audio::cues::Cue;
use super::NetIds;
use crate::economy::buy::Refused;
use crate::maps::door::Door;
use crate::maps::script::{ScriptAssetSound, ScriptSound, ScriptStop, ScriptText, ScriptTuned};

/// Tells everyone, once, that the Scripts stopped and why.
pub fn tell_stop(mut tell: Tell, mut mirror: ResMut<Mirror>, stop: Option<Res<ScriptStop>>) {
    if let Some(reason) = stop.and_then(|stop| stop.0)
        && mirror.script_stop != Some(reason)
    {
        mirror.script_stop = Some(reason);
        tell.all(&WorldEvent::ScriptsStopped(reason));
    }
}

/// Tells a Player who has come back that the Scripts stopped, if they have.
pub fn catch_up_stop(mut tell: Tell, mut returned: MessageReader<SeatReturned>, mirror: Res<Mirror>) {
    for &SeatReturned { seat } in returned.read() {
        let Some(&(peer, _)) = tell.roster.0.iter().find(|&&(_, held)| held == seat.0) else { continue };
        if let Some(reason) = mirror.script_stop {
            tell.to(peer, &WorldEvent::ScriptsStopped(reason));
        }
        let mut tuned: Vec<_> = mirror.tuned.iter().collect();
        tuned.sort();
        for (&door, &(price, on)) in tuned {
            tell.to(peer, &WorldEvent::DoorTuned { door, price, on });
        }
    }
}

/// A client's own line, from the Host's word.
pub fn hear_stop(mut heard: MessageReader<Heard>, stop: Option<ResMut<ScriptStop>>) {
    let Some(mut stop) = stop else { return };
    for Heard(event) in heard.read() {
        if let WorldEvent::ScriptsStopped(reason) = *event {
            stop.0 = Some(reason);
        }
    }
}

/// Tells everyone each line and sound a Script asked for, which only the Host's Scripts can make.
pub fn tell_effects(
    mut tell: Tell,
    mut lines: MessageReader<ScriptText>,
    mut sounds: MessageReader<ScriptSound>,
    mut assets: MessageReader<ScriptAssetSound>,
) {
    for &ScriptAssetSound(place) in assets.read() {
        tell.all(&WorldEvent::ScriptAssetSound(place));
    }
    for ScriptText(line) in lines.read() {
        tell.all(&WorldEvent::ScriptText(line.clone()));
    }
    for &ScriptSound(cue) in sounds.read() {
        if let Some(code) = Cue::ALL.iter().position(|&known| known == cue) {
            tell.all(&WorldEvent::ScriptSound(code as u8));
        }
    }
}

/// A client shows and plays what the Host told of.
pub fn hear_effects(
    mut heard: MessageReader<Heard>,
    mut lines: MessageWriter<ScriptText>,
    mut cues: MessageWriter<PlayCue>,
    mut assets: MessageWriter<ScriptAssetSound>,
) {
    for Heard(event) in heard.read() {
        match event {
            WorldEvent::ScriptAssetSound(place) => {
                assets.write(ScriptAssetSound(*place));
            }
            WorldEvent::ScriptText(line) => {
                lines.write(ScriptText(line.clone()));
            }
            WorldEvent::ScriptSound(code) => {
                if let Some(&cue) = Cue::ALL.get(usize::from(*code)) {
                    cues.write(PlayCue::new(cue, None));
                }
            }
            _ => {}
        }
    }
}

/// Tells everyone each Door a Script has changed, when its price or whether it can be bought differs
/// from what was last told.
pub fn tell_doors(mut tell: Tell, mut mirror: ResMut<Mirror>, doors: Query<(&super::NetId, &Door, Has<Refused>), With<ScriptTuned>>) {
    for (id, door, refused) in &doors {
        let state = (u32::try_from(door.price.unwrap_or(0)).unwrap_or(u32::MAX), !refused);
        if mirror.tuned.insert(id.0, state) != Some(state) {
            tell.all(&WorldEvent::DoorTuned { door: id.0, price: state.0, on: state.1 });
        }
    }
}

/// A client's Doors, as the Host changed them: the price its Prompt shows (`price_doors` carries it
/// to the Buyable) and whether the Use key buzzes.
pub fn hear_doors(mut heard: MessageReader<Heard>, mut commands: Commands, ids: Res<NetIds>, mut doors: Query<&mut Door>) {
    for Heard(event) in heard.read() {
        let WorldEvent::DoorTuned { door, price, on } = *event else { continue };
        let Some(entity) = ids.entity(door) else { continue };
        let Ok(mut held) = doors.get_mut(entity) else { continue };
        if held.open {
            continue;
        }
        held.price = Some(u64::from(price));
        let mut entity = commands.entity(entity);
        entity.insert(ScriptTuned);
        if on {
            entity.remove::<Refused>();
        } else {
            entity.insert(Refused);
        }
    }
}

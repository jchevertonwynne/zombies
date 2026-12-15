//! A Map's Scripts stopping, told to every Player (#735). The Scripts run only on the Host, so a
//! client can't see them fail; the Host says so once, and to a Player who comes back, and each
//! machine shows the same line (`maps::script::notice`).

use bevy::prelude::*;

use super::{Heard, Mirror, SeatReturned, Tell, WorldEvent};
use crate::audio::PlayCue;
use crate::audio::cues::Cue;
use crate::maps::script::{ScriptSound, ScriptStop, ScriptText};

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
pub fn tell_effects(mut tell: Tell, mut lines: MessageReader<ScriptText>, mut sounds: MessageReader<ScriptSound>) {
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
pub fn hear_effects(mut heard: MessageReader<Heard>, mut lines: MessageWriter<ScriptText>, mut cues: MessageWriter<PlayCue>) {
    for Heard(event) in heard.read() {
        match event {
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

//! A Map's own ambient sounds: the `bed` that loops under the whole Map and the `stings` that
//! sound now and then, each a sound in the game's catalogue or a custom OGG the Map brought (see
//! `maps::custom_assets`). Each machine plays them from the Map it loaded, so a Player who had to
//! be sent the Map hears what the Host does, as they do the Shipped Maps' ambience.

use std::ops::RangeInclusive;

use bevy::audio::Volume;
use bevy::prelude::*;

use super::Sounds;
use crate::maps::custom_assets::Slot;
use crate::maps::map::MapId;
use crate::state::{GameState, InRun};

/// How loud a custom bed and a custom sting play, linear.
const BED_GAIN: f32 = 0.4;
const STING_GAIN: f32 = 0.6;
/// The seconds between one sting and the next.
pub const STING_EVERY: RangeInclusive<f32> = 30.0..=90.0;

/// The custom bed, while it loops.
#[derive(Component)]
pub(super) struct CustomBed;

/// The seconds from `now` to the next sting, when `roll` is in [0, 1).
pub fn next_sting(now: f32, roll: f32) -> f32 {
    now + STING_EVERY.start() + (STING_EVERY.end() - STING_EVERY.start()) * roll
}

/// Which of `count` stings sounds, when `roll` is in [0, 1).
pub fn pick_sting(count: usize, roll: f32) -> Option<usize> {
    (count > 0).then(|| ((roll * count as f32) as usize).min(count - 1))
}

pub(super) fn custom_sounds(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut sounds: ResMut<Sounds>,
    map: Option<Res<MapId>>,
    state: Res<State<GameState>>,
    time: Res<Time>,
    bed: Query<Entity, With<CustomBed>>,
    mut next: Local<Option<f32>>,
) {
    let playing = map.as_deref().filter(|_| *state.get() == GameState::Playing).map(|map| map.layout().custom);
    let Some(custom) = playing else {
        for entity in &bed {
            commands.entity(entity).despawn();
        }
        *next = None;
        return;
    };
    if let (Some(path), true) = (custom.bed, bed.is_empty()) {
        let settings = bevy::audio::PlaybackSettings::LOOP.with_volume(Volume::Linear(BED_GAIN));
        commands.spawn((InRun, CustomBed, AudioPlayer::<AudioSource>::new(asset_server.load(path)), settings));
    }
    if custom.stings.is_empty() {
        return;
    }
    let now = time.elapsed_secs();
    let due = *next.get_or_insert_with(|| next_sting(now, rand::random()));
    if now < due {
        return;
    }
    *next = Some(next_sting(now, rand::random()));
    match pick_sting(custom.stings.len(), rand::random()).map(|n| custom.stings[n]) {
        Some(Slot::Cue(cue)) => sounds.play(&mut commands, cue, None),
        Some(Slot::Asset(path)) => {
            let settings = bevy::audio::PlaybackSettings::DESPAWN.with_volume(Volume::Linear(STING_GAIN));
            commands.spawn((InRun, AudioPlayer::<AudioSource>::new(asset_server.load(path)), settings));
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sting_comes_30_to_90_seconds_after_the_last_and_is_one_of_the_slots() {
        assert_eq!(next_sting(10.0, 0.0), 40.0);
        assert_eq!(next_sting(10.0, 1.0), 100.0);
        assert_eq!(pick_sting(0, 0.5), None);
        assert_eq!([0.0, 0.49, 0.5, 0.999, 1.0].map(|roll| pick_sting(2, roll)), [Some(0), Some(0), Some(1), Some(1), Some(1)]);
    }
}

//! The soundscape lines that name places rather than Zones (see `ambience`):
//!
//! - `flares <x> <y> <z> ...`: each flare that roars, always, by its three coordinates.
//! - `clanks <zone> <z> ...`: a pipe run a phantom clank sounds off, along the middle of one Zone, at
//!   each of these z.

use bevy::prelude::*;

use crate::audio::ambience::Soundscape;

use super::{Resolve, leak};

impl Resolve<'_> {
    pub(super) fn sources(&mut self, name: &str, line: &str, rest: &[&str], scape: &mut Soundscape) {
        let numbers: Option<Vec<f32>> = rest.iter().map(|word| word.parse::<f32>().ok().filter(|number| number.is_finite())).collect();
        let Some(numbers) = numbers.filter(|numbers| !numbers.is_empty()) else {
            self.refuse(format!("the sound {line:?} takes numbers"));
            return;
        };
        if name == "flares" {
            if numbers.len() % 3 != 0 {
                self.refuse(format!("the sound {line:?} takes three numbers for each flare"));
                return;
            }
            scape.flares = leak(numbers.chunks(3).map(|at| Vec3::new(at[0], at[1], at[2])).collect());
            return;
        }
        let zone = numbers[0];
        if zone.fract() != 0.0 || zone < 0.0 || zone as usize >= self.map.zones.len() || numbers.len() < 2 {
            self.refuse(format!("the sound {line:?} takes a Zone and then where along it"));
            return;
        }
        scape.clanks = Some((crate::maps::zone::ZoneId(zone as u8), leak(numbers[1..].to_vec())));
    }
}

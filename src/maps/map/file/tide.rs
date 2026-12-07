//! The Tide as a Map File says it: the Canals its pools follow through its three levels, and the
//! Zone whose bell tolls before a Turn. A pool names its Canal by its place in the `tide`
//! mechanic's list (`canal`).

use crate::maps::tide::{Tidal, TideTimes};
use crate::maps::water::Canal;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::Mechanic;
use crate::tuning::*;

use super::{Resolve, SAME, leak, leak_str};

/// The number of a Mechanic by its name.
pub(super) fn number(mechanic: &Mechanic, name: &str) -> Option<f32> {
    mechanic.numbers.iter().find(|(key, _)| key == name).map(|&(_, value)| value)
}

impl Resolve<'_> {
    /// The Map's Tide, if it has one.
    pub(super) fn tide(&mut self) -> Option<Tidal> {
        let tide = self.map.mechanics.tide.as_ref()?;
        if tide.canals.is_empty() || tide.canals.len() > usize::from(u8::MAX) {
            self.refuse("the Tide needs between one and 255 Canals");
            return None;
        }
        let canals: Vec<Canal> = tide.canals.iter().map(|canal| Canal { name: leak_str(&canal.name), low: canal.low, mid: canal.mid, high: canal.high }).collect();
        if canals.iter().any(|canal| ![canal.low, canal.mid, canal.high].into_iter().all(|height| height.is_finite() && height.abs() <= MAP_BOUND)) {
            self.refuse("a Canal's levels aren't sensible heights");
            return None;
        }
        let bell = number(tide, "bell_zone").unwrap_or(0.0);
        if bell < 0.0 || bell.fract().abs() > SAME || bell as usize >= self.map.zones.len() {
            self.refuse("the Tide's `bell_zone` isn't one of the Zones");
            return None;
        }
        let times = TideTimes { bell_secs: number(tide, "bell_secs").unwrap_or(TideTimes::DEFAULT.bell_secs), turn_secs: number(tide, "turn_secs").unwrap_or(TideTimes::DEFAULT.turn_secs) };
        if times.bell_secs <= 0.0 || times.turn_secs <= 0.0 {
            self.refuse("the Tide's times must be above zero");
            return None;
        }
        Some(Tidal { canals: leak(canals), bell: ZoneId(bell as u8), times })
    }
}

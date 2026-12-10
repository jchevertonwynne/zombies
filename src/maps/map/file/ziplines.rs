//! Ziplines as a Map File says them: each a machine standing where a Player's feet grab it, with
//! a `to` setting of `x y z`, where their feet come down. The Zone it leaves is the one it stands
//! in and the Zone it lands in is the one `to` is in.

use bevy::prelude::*;

use crate::maps::geometry::Geometry;
use crate::maps::zipline::Zipline;

use super::Resolve;
use super::jump_pads::landing;

/// The Ziplines `machines` say, as far as their ends go: for what stands on them.
pub(crate) fn lines(machines: &[crate::storage::map_file::model::Machine]) -> impl Iterator<Item = Zipline> + '_ {
    use crate::maps::zone::ZoneId;
    machines.iter().filter_map(|machine| {
        let to = landing(machine)?;
        Some(Zipline { zone: ZoneId(0), from: Vec3::from(machine.at.at), to, lands_in: ZoneId(0) })
    })
}

impl Resolve<'_> {
    pub(super) fn ziplines(&mut self, geometry: &Geometry) -> Vec<Zipline> {
        let map = self.map;
        map.machines
            .ziplines
            .iter()
            .filter_map(|machine| {
                let Some(to) = landing(machine) else {
                    self.refuse("a Zipline needs a `to` setting of `x y z`, where it comes down");
                    return None;
                };
                let from = Vec3::from(machine.at.at);
                let zone = self.zone_of(geometry, machine.at.at, "a Zipline");
                let lands_in = self.zone_of(geometry, to.to_array(), "a Zipline's landing");
                Some(Zipline { zone, from, to, lands_in })
            })
            .collect()
    }
}

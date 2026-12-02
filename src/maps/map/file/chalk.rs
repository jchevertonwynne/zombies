//! The chalk of Wall Weapons and Equipment walls: hung on a Wall's face by its mount, or, drawn
//! on something laid by hand (the Village's Bowie Knife on the back of the mausoleum), placed as
//! the file says.

use bevy::prelude::*;

use crate::maps::geometry::{Geometry, Mounted};
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::Machine;

use super::{Resolve, facing};

/// One chalk outline: what it names, the Zone it looks into, its centre and the way it faces.
pub(super) struct Chalk<'a> {
    pub kind: &'a str,
    pub zone: ZoneId,
    pub centre: Vec3,
    pub facing: Vec2,
}

impl Resolve<'_> {
    /// The chalk of `machines`, in their order, `hung` being the ones `geometry` could put on a
    /// Wall. One with no mount stands where it says, facing its `yaw`; one whose mount fits no
    /// Wall is refused, as `what`.
    pub(super) fn chalk<'m>(&mut self, geometry: &Geometry, machines: &'m [Machine], hung: &[Mounted], what: &str) -> Vec<Chalk<'m>> {
        machines
            .iter()
            .enumerate()
            .filter_map(|(i, machine)| {
                let (zone, centre, facing) = if machine.mount.is_some() {
                    let Some(mount) = hung.iter().find(|mount| mount.index == i) else {
                        self.refuse(format!("{what} {i} hangs on no Wall"));
                        return None;
                    };
                    (mount.zone, mount.centre, mount.facing)
                } else {
                    let front = facing(machine.at.yaw);
                    (self.zone_of(geometry, machine.at.at, what), Vec3::from(machine.at.at), Vec2::new(front.x, front.z))
                };
                Some(Chalk { kind: &machine.kind, zone, centre, facing })
            })
            .collect()
    }
}

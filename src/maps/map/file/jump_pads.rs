//! Jump Pads as a Map File says them: each a machine standing at `at`, with a `to` setting of
//! `x y z`, where it throws a Player to.

use bevy::prelude::*;

use crate::maps::geometry::Geometry;
use crate::maps::jump_pad::JumpPad;
use crate::storage::map_file::model::Machine;
use crate::tuning::*;

use super::Resolve;

pub(super) fn landing(machine: &Machine) -> Option<Vec3> {
    let (_, value) = machine.settings.iter().find(|(key, _)| key == "to")?;
    let numbers: Vec<f32> = value.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?;
    let [x, y, z] = numbers[..] else { return None };
    let to = Vec3::new(x, y, z);
    (to.is_finite() && to.abs().max_element() <= MAP_BOUND).then_some(to)
}

impl Resolve<'_> {
    pub(super) fn jump_pads(&mut self, geometry: &Geometry) -> Vec<JumpPad> {
        let map = self.map;
        map.machines
            .jump_pads
            .iter()
            .filter_map(|machine| {
                let Some(to) = landing(machine) else {
                    self.refuse("a Jump Pad needs a `to` setting of `x y z`, where it throws to");
                    return None;
                };
                let zone = self.zone_of(geometry, machine.at.at, "a Jump Pad");
                Some(JumpPad { zone, at: Vec3::from(machine.at.at), to })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_pad_says_where_it_throws_to() {
        let pad = |to: &str| Machine { settings: vec![("to".into(), to.into())], ..default() };
        assert_eq!(landing(&pad("6 4 7.5")), Some(Vec3::new(6.0, 4.0, 7.5)));
        for wrong in ["", "6 4", "6 4 7 1", "6 four 7", "6 4 inf", "6 4 1e9"] {
            assert_eq!(landing(&pad(wrong)), None, "{wrong:?}");
        }
        assert_eq!(landing(&Machine::default()), None);
    }
}

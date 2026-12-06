//! Stairwells in a Map File: holes in a Zone's floor that the Zone's volume still covers from its
//! floor up, with the floor of the bay at the bottom outside every Zone. A Zone stacked over
//! another has them: the Sanatorium's Main Stair and Fire Escape.
//!
//! A well is a level rectangle in `Zone::wells`, at the height of the Zone's floor, and the floor
//! of its bay is a `ground` rectangle of the same size below it. The game builds the pair as one
//! sunken floor, as every Map's stairwell is, so the ground rectangle isn't built again as ground.

use bevy::prelude::*;

use crate::maps::map::Sunken;
use crate::maps::zone::{ZoneDef, ZoneId};
use crate::storage::map_file::model::{Footprint, MapFile, Zone};

use super::{Resolve, SAME, Zones, rect};

/// Whether two rectangles are the same, as far as the file's numbers go.
fn alike(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> bool {
    a.0.abs_diff_eq(b.0, SAME) && a.1.abs_diff_eq(b.1, SAME)
}

/// The place in `map.ground` of the floor of the bay of `well`, a rectangle at `top`, if there is
/// one below it.
pub(super) fn bay_floor(map: &MapFile, well: &Footprint) -> Option<usize> {
    let (min, max, top) = rect(well)?;
    map.ground.iter().position(|ground| rect(&ground.footprint).is_some_and(|(low, high, y)| alike((low, high), (min, max)) && y < top - SAME))
}

/// Every place in `map.ground` that is the floor of a stairwell's bay.
pub(super) fn bay_floors(map: &MapFile) -> Vec<usize> {
    map.zones.iter().flat_map(|zone| &zone.wells).filter_map(|well| bay_floor(map, well)).collect()
}

impl Resolve<'_> {
    /// The stairwells of `zone`, as the sunken floors the game builds.
    pub(super) fn wells(&mut self, id: ZoneId, zone: &Zone, def: ZoneDef, out: &mut Zones) {
        for well in &zone.wells {
            let Some((min, max, top)) = rect(well) else {
                self.refuse(format!("a stairwell of Zone {:?} isn't a level box", zone.name));
                continue;
            };
            if (top - def.floor).abs() > SAME {
                self.refuse(format!("a stairwell of Zone {:?} isn't at the height of its floor", zone.name));
                continue;
            }
            let Some(bay) = bay_floor(self.map, well) else {
                self.refuse(format!("a stairwell of Zone {:?} has no floor of ground under it", zone.name));
                continue;
            };
            let (_, _, bottom) = rect(&self.map.ground[bay].footprint).expect("found as a level box");
            out.sunken.push(Sunken { zone: id, min, max, depth: top - bottom, rim: false });
        }
    }
}

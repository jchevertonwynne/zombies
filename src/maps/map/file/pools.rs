//! Still pools: water over a level bed, its surface at the height the file gives. Wading and Deep
//! Water read them as they read any Map's.

use crate::maps::water::Level;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::Zone;

use super::{Pool, Resolve, rect};

impl Resolve<'_> {
    /// The pools of `zone`: each a level box of bed, its surface standing over it.
    pub(super) fn pools(&mut self, id: ZoneId, zone: &Zone) -> Vec<Pool> {
        let mut out = Vec::new();
        for pool in &zone.pools {
            match rect(&pool.footprint) {
                Some((min, max, bed)) if pool.surface > bed => out.push(Pool { zone: id, min, max, level: Level::Still(pool.surface), bed }),
                _ => self.refuse(format!("a pool of Zone {:?} isn't a level box with water over its bed", zone.name)),
            }
        }
        out
    }
}

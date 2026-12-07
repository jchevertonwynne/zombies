//! Pools: water over a level bed, its surface at the height the file gives, or following one of the
//! Tide's Canals. Wading and Deep Water read them as they read any Map's.

use crate::maps::water::{CanalId, Level};
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::Zone;

use super::{Pool, Resolve, rect};

impl Resolve<'_> {
    /// The pools of `zone`: each a level box of bed, its surface standing over it (a Canal's
    /// surface is judged at its highest, and may sink below the bed at Low Tide).
    pub(super) fn pools(&mut self, id: ZoneId, zone: &Zone) -> Vec<Pool> {
        let canals = self.map.mechanics.tide.as_ref().map_or(0, |tide| tide.canals.len());
        let mut out = Vec::new();
        for pool in &zone.pools {
            let Some((min, max, bed)) = rect(&pool.footprint) else {
                self.refuse(format!("a pool of Zone {:?} isn't a level box", zone.name));
                continue;
            };
            match pool.canal {
                Some(canal) if usize::from(canal) < canals => out.push(Pool { zone: id, min, max, level: Level::Canal(CanalId(canal)), bed }),
                Some(canal) => self.refuse(format!("a pool of Zone {:?} follows Canal {canal}, which the Map doesn't have", zone.name)),
                None if pool.surface > bed => out.push(Pool { zone: id, min, max, level: Level::Still(pool.surface), bed }),
                None => self.refuse(format!("a pool of Zone {:?} isn't a level box with water over its bed", zone.name)),
            }
        }
        out
    }
}

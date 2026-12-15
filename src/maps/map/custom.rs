//! Custom Maps that can be played: each version of a Map File that isn't a Shipped one, loaded and
//! checked once, and given a `MapId` of its own when it is picked.
//!
//! A custom `MapId` means nothing off this machine and in no later launch, so it is never saved or
//! sent: a Custom Map is saved by its key and hash (`maps::library::CustomPick`) and named in a
//! Co-op Room the same way (`net::protocol::RoomMap`). Serialising one is an error.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use crate::storage::map_file::MapHash;
use crate::storage::map_file::load::LoadedMap;

use crate::maps::pause::Pause;
use super::file::{self, Unplayable};
use super::{Layout, MapId};

/// The number of the first custom `MapId`: above any Shipped Map's, below the editor's trials.
pub(super) const FIRST_CUSTOM: u8 = 64;
/// How many Custom Maps (counting each version) can be picked in one launch of the game.
pub const MOST_CUSTOM: usize = 64;

/// What loading one version of a Map came to: its `Layout`, or every reason it can't be played.
pub type Checked = Result<&'static Layout, Vec<String>>;

/// Every version checked, by its hash. A `Layout` is never freed, so each version makes one.
static CHECKED: LazyLock<Mutex<HashMap<MapHash, Checked>>> = LazyLock::new(Mutex::default);
/// The versions picked, each with its place as its `MapId`.
static PICKED: Mutex<Vec<(MapHash, &'static Layout)>> = Mutex::new(Vec::new());

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What checking the version `hash` came to, if it has been checked.
pub fn checked(hash: MapHash) -> Option<Checked> {
    locked(&CHECKED).get(&hash).cloned()
}

/// Forgets that the version `hash` was checked, so a test can see a Map as another machine would
/// the first time it holds it (the checks are shared by the whole process, the Host's included).
#[cfg(test)]
pub fn forget_checked(hash: MapHash) {
    locked(&CHECKED).remove(&hash);
}

/// Validates `loaded` and resolves it into a `Layout`, once for each version. It takes a second or
/// so on a Map the size of a Shipped one, so lists ask off the main thread.
pub fn check(loaded: LoadedMap) -> Checked {
    crate::maps::pause::finish(check_paused(&Pause::never(), loaded))
}

/// `check`, giving up the rest of a frame at each `pause` point (#743).
pub async fn check_paused(pause: &Pause, loaded: LoadedMap) -> Checked {
    let hash = loaded.hash;
    if let Some(known) = checked(hash) {
        return known;
    }
    let (report, built) = crate::maps::validate::inspect_paused(pause, &loaded.map, loaded.source, &loaded.dir).await;
    pause.point().await;
    let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
    let found = match built {
        Some((geometry, graph)) if errors.is_empty() => file::layout_of(loaded, geometry, &graph).map_err(|Unplayable(reasons)| reasons),
        _ => Err(errors),
    };
    locked(&CHECKED).entry(hash).or_insert(found).clone()
}

/// The `MapId` that plays the version `hash`, which has been checked and can be played.
pub fn map_id(hash: MapHash) -> Result<MapId, String> {
    let layout = match checked(hash) {
        Some(Ok(layout)) => layout,
        Some(Err(reasons)) => return Err(reasons.join("; ")),
        None => return Err("the Map is still being checked".into()),
    };
    let mut picked = locked(&PICKED);
    let slot = match picked.iter().position(|(known, _)| *known == hash) {
        Some(slot) => slot,
        None if picked.len() < MOST_CUSTOM => {
            picked.push((hash, layout));
            picked.len() - 1
        }
        None => return Err(format!("{MOST_CUSTOM} Custom Maps have been picked since the game started: start it again")),
    };
    Ok(MapId(FIRST_CUSTOM + slot as u8))
}

/// The `Layout` of the version in `slot`. Only a `MapId` made by [`map_id`] asks.
pub(super) fn layout(slot: u8) -> &'static Layout {
    locked(&PICKED)[usize::from(slot)].1
}

impl MapId {
    /// Whether this is one of the Maps every machine on this build has by the same number.
    pub fn is_shipped(self) -> bool {
        usize::from(self.0) < super::loaded_maps().len()
    }

    /// Whether this is a version of a Map the Map Editor is trying, which is for that and nothing
    /// else.
    pub fn is_trial(self) -> bool {
        self.0 >= super::shipped::FIRST_TRIAL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_shipped_map_is_ever_saved_or_sent() {
        for map in [MapId::trial(0), MapId(FIRST_CUSTOM)] {
            assert!(!map.is_shipped());
            assert!(postcard::to_stdvec(&map).is_err());
        }
        assert!(MapId::trial(0).is_trial() && !MapId(FIRST_CUSTOM).is_trial());
        assert!(MapId::ALL.into_iter().all(|map| map.is_shipped() && !map.is_trial()));
    }
}

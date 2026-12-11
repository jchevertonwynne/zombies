//! A Map File's soundscape: `ambient.scape` has a line for each sound, a name then what it takes.
//!
//! - `bed <Cue> <Rule> [zones]`: a flat loop of the cue and where it plays, the rule `Everywhere`,
//!   `Indoors`, `Outdoors`, or `In` or `NotIn` and then the Zones, by number.
//! - `hums`, `stack_creaks`: sounds that need nothing more.
//! - `boilers`, `engines`, `monitors`, `pump_sets`, `fans`: one Zone, by number.
//! - `squeaks`, `rustles`, `groans`: any number of Zones.
//! - `flares`, `clanks`: places (see `sources`).
//!
//! A line it can't read is refused with the line, never skipped.

use crate::audio::ambience::{BedRule, Soundscape};
use crate::audio::cues::Cue;
use crate::maps::zone::ZoneId;

use crate::maps::custom_assets::{self, Slot};
use crate::storage::map_file::model::AssetKind;

use super::{Resolve, leak, leak_str};

impl Resolve<'_> {
    fn scape_zones(&mut self, line: &str, words: &[&str]) -> Option<Vec<ZoneId>> {
        let zones: Option<Vec<ZoneId>> = words.iter().map(|word| word.parse::<u8>().ok().filter(|&zone| usize::from(zone) < self.map.zones.len()).map(ZoneId)).collect();
        if zones.is_none() {
            self.refuse(format!("the sound {line:?} names a Zone that isn't one"));
        }
        zones
    }

    fn scape_zone(&mut self, line: &str, words: &[&str]) -> Option<ZoneId> {
        match self.scape_zones(line, words)?[..] {
            [zone] => Some(zone),
            _ => {
                self.refuse(format!("the sound {line:?} takes one Zone"));
                None
            }
        }
    }

    /// A sound slot of the Map's `ambient`: a name in the sound catalogue or a custom sound's hash.
    fn slot(&mut self, name: &str) -> Option<Slot> {
        if let Some(asset) = custom_assets::asset_of(self.map, AssetKind::Sound, name) {
            return Some(Slot::Asset(leak_str(&custom_assets::path_of(asset))));
        }
        let cue = Cue::ALL.iter().copied().find(|cue| cue.spec().name == name);
        if cue.is_none() {
            self.refuse(format!("there is no sound called {name:?}, in the catalogue or among the Map's assets"));
        }
        cue.map(Slot::Cue)
    }

    /// The Map's `ambient.bed` and `stings`: the bed loops under the whole Map and each sting
    /// sounds now and then. A bed from the catalogue is one of the flat beds of the soundscape,
    /// everywhere.
    pub(super) fn slots(&mut self, scape: &mut Soundscape) -> (Option<&'static str>, Vec<Slot>) {
        let map = self.map;
        let mut beds: Vec<(Cue, BedRule)> = scape.beds.to_vec();
        let mut asset = None;
        match map.ambient.bed.as_deref().and_then(|name| self.slot(name)) {
            Some(Slot::Cue(cue)) => beds.push((cue, BedRule::Everywhere)),
            Some(Slot::Asset(path)) => asset = Some(path),
            None => {}
        }
        scape.beds = leak(beds);
        let stings = map.ambient.stings.iter().filter_map(|name| self.slot(name)).collect();
        (asset, stings)
    }

    pub(super) fn soundscape(&mut self) -> Soundscape {
        let mut scape = Soundscape::SILENT;
        let mut beds: Vec<(Cue, BedRule)> = Vec::new();
        let map = self.map;
        for line in &map.ambient.scape {
            let words: Vec<&str> = line.split_whitespace().collect();
            let Some((&name, rest)) = words.split_first() else {
                self.refuse("a sound line is empty");
                continue;
            };
            match name {
                "bed" => {
                    let cue = rest.first().and_then(|word| Cue::ALL.iter().find(|cue| format!("{cue:?}") == *word));
                    let rule = match rest.get(1).copied() {
                        Some("Everywhere") if rest.len() == 2 => Some(BedRule::Everywhere),
                        Some("Indoors") if rest.len() == 2 => Some(BedRule::Indoors),
                        Some("Outdoors") if rest.len() == 2 => Some(BedRule::Outdoors),
                        Some("In") => self.scape_zones(line, &rest[2..]).map(|zones| BedRule::In(leak(zones))),
                        Some("NotIn") => self.scape_zones(line, &rest[2..]).map(|zones| BedRule::NotIn(leak(zones))),
                        _ => None,
                    };
                    match (cue, rule) {
                        (Some(&cue), Some(rule)) => beds.push((cue, rule)),
                        _ => self.refuse(format!("the sound {line:?} isn't a cue and a rule that exist")),
                    }
                }
                "hums" | "stack_creaks" if rest.is_empty() => {
                    if name == "hums" {
                        scape.hums = true;
                    } else {
                        scape.stack_creaks = true;
                    }
                }
                "boilers" => scape.boilers = self.scape_zone(line, rest),
                "engines" => scape.engines = self.scape_zone(line, rest),
                "monitors" => scape.monitors = self.scape_zone(line, rest),
                "pump_sets" => scape.pump_sets = self.scape_zone(line, rest),
                "fans" => scape.fans = self.scape_zone(line, rest),
                "squeaks" => scape.squeaks = leak(self.scape_zones(line, rest).unwrap_or_default()),
                "rustles" => scape.rustles = leak(self.scape_zones(line, rest).unwrap_or_default()),
                "groans" => scape.groans = leak(self.scape_zones(line, rest).unwrap_or_default()),
                "flares" | "clanks" => self.sources(name, line, rest, &mut scape),
                _ => self.refuse(format!("there is no sound called {line:?}, which the game can play from a file yet")),
            }
        }
        scape.beds = leak(beds);
        scape
    }
}

//! Contested Power in a Map File: the Generators and their Sections, and the mechanics that go
//! with them (Darkness, the Surge) and the Sappers' timing.
//!
//! A Generator is a placed machine: `at` is the middle of its plate and its yaw the way its
//! console faces across it, `kind` is the name of the Section it Powers, `cost` the price of a
//! Claim, and its `zones` setting the Section's Zones, by number, with spaces between. The
//! `sections` mechanic turns Sections on and says how long a Charge takes.

use bevy::prelude::*;

use crate::enemies::sapper::SapperTiming;
use crate::maps::darkness::Darkness;
use crate::maps::generator::{ChargeRules, Generator, SectionId};
use crate::maps::geometry::Geometry;
use crate::maps::surge::SurgeRules;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{Machine, Mechanic};

use super::{Resolve, facing, leak, leak_str};

/// The most Generators a Map can have.
const MOST_GENERATORS: usize = 8;
/// The setting of a Generator that lists its Section's Zones.
pub(crate) const ZONES_SETTING: &str = "zones";
/// The largest number a mechanic can be set to.
const MOST: f32 = 100_000.0;

/// What the file says of all this, as a `Layout` has it.
pub(super) struct Contested {
    pub sections: &'static [(SectionId, &'static [ZoneId])],
    pub generators: &'static [Generator],
    pub charging: ChargeRules,
    pub darkness: Option<Darkness>,
    pub surge: Option<SurgeRules>,
    pub sapper: SapperTiming,
}

/// The foot and size of the console of the Generator `placed`, which stands solid.
pub(crate) fn console(placed: &Machine) -> (Vec3, Vec3) {
    standing(SectionId(""), ZoneId(0), placed).console()
}

fn standing(section: SectionId, zone: ZoneId, placed: &Machine) -> Generator {
    Generator { section, zone, at: Vec3::from(placed.at.at), facing: facing(placed.at.yaw), price: u64::from(placed.cost) }
}

impl Resolve<'_> {
    /// The numbers of the mechanic called `name`: each of `keys` as the file sets it, or as it
    /// stands. One it doesn't have, or says twice, is refused, as are placed parts.
    fn numbers<const N: usize>(&mut self, name: &str, mechanic: &Mechanic, keys: [(&str, f32); N]) -> [f32; N] {
        if !mechanic.parts.is_empty() {
            self.refuse(format!("the {name} mechanic has no placed parts"));
        }
        for (i, (key, value)) in mechanic.numbers.iter().enumerate() {
            if !keys.iter().any(|(known, _)| known == key) || mechanic.numbers[..i].iter().any(|(other, _)| other == key) {
                self.refuse(format!("the {name} mechanic can't be set {key:?}, or not twice"));
            }
            if !(0.0..=MOST).contains(value) {
                self.refuse(format!("the {name} mechanic's {key:?} is {value}"));
            }
        }
        keys.map(|(key, usual)| mechanic.numbers.iter().find(|(set, _)| set == key).map_or(usual, |&(_, value)| value))
    }

    fn generator(&mut self, geometry: &Geometry, machine: &Machine) -> (SectionId, &'static [ZoneId], Generator) {
        let name = machine.kind.trim();
        if name.is_empty() {
            self.refuse("a Generator needs the name of its Section");
        }
        let section = SectionId(leak_str(name));
        let listed = machine.settings.iter().find(|(key, _)| key == ZONES_SETTING).map(|(_, value)| value.as_str());
        let zones: Option<Vec<ZoneId>> = listed.and_then(|listed| {
            listed.split_whitespace().map(|number| number.parse::<u8>().ok().filter(|&zone| usize::from(zone) < self.map.zones.len()).map(ZoneId)).collect()
        });
        let zones = zones.filter(|zones| !zones.is_empty()).unwrap_or_else(|| {
            self.refuse(format!("the {name:?} Generator needs its Section's Zones in a `{ZONES_SETTING}` setting"));
            Vec::new()
        });
        let zone = self.zone_of(geometry, machine.at.at, "a Generator");
        (section, leak(zones), standing(section, zone, machine))
    }

    pub(super) fn contested(&mut self, geometry: &Geometry) -> Contested {
        let map = self.map;
        let mechanics = &map.mechanics;
        let placed = &map.machines.generators;
        if placed.len() > MOST_GENERATORS {
            self.refuse(format!("it has more than {MOST_GENERATORS} Generators"));
        }
        if mechanics.sections.is_some() == placed.is_empty() {
            self.refuse("Generators and the Sections mechanic come together");
        }
        let (mut sections, mut generators) = (Vec::<(SectionId, &'static [ZoneId])>::new(), Vec::new());
        for machine in placed.iter().take(MOST_GENERATORS) {
            let (section, zones, generator) = self.generator(geometry, machine);
            if sections.iter().any(|&(other, _)| other == section) {
                self.refuse(format!("two Generators Power the Section {:?}", section.name()));
            }
            let taken = |zone: &ZoneId| sections.iter().any(|(_, others)| others.contains(zone));
            if zones.iter().enumerate().any(|(i, zone)| taken(zone) || zones[..i].contains(zone)) {
                self.refuse(format!("a Zone of the Section {:?} is listed twice, or in another", section.name()));
            }
            sections.push((section, zones));
            generators.push(generator);
        }

        let usual = ChargeRules::DEFAULT;
        let charging = mechanics.sections.as_ref().map_or(usual, |mechanic| {
            let [claim_secs, reclaim_secs] = self.numbers("sections", mechanic, [("claim_secs", usual.claim_secs), ("reclaim_secs", usual.reclaim_secs)]);
            ChargeRules { claim_secs, reclaim_secs }
        });
        let usual = Darkness::DEFAULT;
        let darkness = mechanics.darkness.as_ref().map(|mechanic| {
            let [fog_start, fog_end] = self.numbers("darkness", mechanic, [("fog_start", usual.fog_start), ("fog_end", usual.fog_end)]);
            if fog_start >= fog_end {
                self.refuse("the darkness mechanic's fog has to end past where it starts");
            }
            Darkness { fog_start, fog_end }
        });
        let usual = SurgeRules::DEFAULT;
        let surge = mechanics.surge.as_ref().map(|mechanic| {
            if placed.is_empty() {
                self.refuse("the surge mechanic comes with a Generator's Charge, and there is no Generator");
            }
            let keys = [("gap_secs", usual.gap_secs), ("alive_max", usual.alive_max as f32), ("per_extra_player", usual.per_extra_player as f32)];
            let [gap_secs, alive_max, per_extra_player] = self.numbers("surge", mechanic, keys);
            if gap_secs <= 0.0 {
                self.refuse("the surge mechanic needs a gap between its Zombies");
            }
            SurgeRules { gap_secs, alive_max: alive_max as u32, per_extra_player: per_extra_player as u32 }
        });
        let usual = SapperTiming::DEFAULT;
        let sapper = mechanics.sapper.as_ref().map_or(usual.clone(), |mechanic| {
            let keys = [
                ("first_from", *usual.first.start() as f32),
                ("first_to", *usual.first.end() as f32),
                ("gap_from", *usual.gaps.start() as f32),
                ("gap_to", *usual.gaps.end() as f32),
            ];
            let [first_from, first_to, gap_from, gap_to] = self.numbers("sapper", mechanic, keys).map(|round| round as u32);
            if first_from == 0 || gap_from == 0 || first_from > first_to || gap_from > gap_to {
                self.refuse("the sapper mechanic's Rounds have to run from one to a later one, none of them 0");
                return usual.clone();
            }
            SapperTiming { first: first_from..=first_to, gaps: gap_from..=gap_to }
        });
        Contested { sections: leak(sections), generators: leak(generators), charging, darkness, surge, sapper }
    }
}

#[cfg(test)]
mod tests {
    use crate::storage::map_file::load::{self, MapSource};
    use crate::storage::map_file::model::{MapFile, Mechanic};

    use super::*;

    /// Why the Dam's file, with `change` made to it, is refused for its contested Power.
    fn refused(change: impl FnOnce(&mut MapFile)) -> Vec<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/dam");
        let loaded = load::load_dir(&dir, MapSource::Shipped).unwrap();
        let (_, built) = crate::maps::validate::inspect(&loaded.map, loaded.source, &loaded.dir);
        let (geometry, _) = built.unwrap();
        let mut map = loaded.map;
        change(&mut map);
        let mut resolve = Resolve { map: &map, wrong: Vec::new() };
        resolve.contested(&geometry);
        resolve.wrong
    }

    fn set(mechanic: &mut Option<Mechanic>, key: &str, value: f32) {
        let numbers = &mut mechanic.as_mut().unwrap().numbers;
        numbers.iter_mut().find(|(known, _)| known == key).unwrap().1 = value;
    }

    /// The file says what a Section is and holds, and the loader gives the game the same.
    #[test]
    fn the_dams_contested_power_is_taken_as_it_stands() {
        assert_eq!(refused(|_| {}), Vec::<String>::new());
    }

    #[test]
    fn contested_power_that_cant_be_played_is_refused() {
        type Change = fn(&mut MapFile);
        let cases: [(&str, Change); 9] = [
            ("come together", |map| map.mechanics.sections = None),
            ("name of its Section", |map| map.machines.generators[0].kind.clear()),
            ("two Generators Power", |map| map.machines.generators[1].kind = map.machines.generators[0].kind.clone()),
            ("needs its Section's Zones", |map| map.machines.generators[0].settings.clear()),
            ("listed twice, or in another", |map| map.machines.generators[1].settings = map.machines.generators[0].settings.clone()),
            ("can't be set", |map| map.mechanics.sections.as_mut().unwrap().numbers.push(("speed".into(), 1.0))),
            ("end past where it starts", |map| set(&mut map.mechanics.darkness, "fog_end", 0.0)),
            ("gap between its Zombies", |map| set(&mut map.mechanics.surge, "gap_secs", 0.0)),
            ("none of them 0", |map| set(&mut map.mechanics.sapper, "gap_from", 0.0)),
        ];
        for (why, change) in cases {
            let wrong = refused(change);
            assert!(wrong.iter().any(|said| said.contains(why)), "{why}: {wrong:?}");
        }
    }
}

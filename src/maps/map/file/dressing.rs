//! What a Map File says of its dressing: the garnish on its Props, extra light probes, its
//! drips, and the checks on the daylight, lattice and tide mark it asks to have drawn. All of it
//! only draws or sounds; a Map of a Player's own can say every part of it.

use bevy::prelude::*;

use crate::maps::map::garnish::{GarnishItem, GarnishPart, GarnishRule};
use crate::maps::map::ProbeSpec;
use crate::maps::zone::ZoneId;
use crate::storage::map_file::model::{self, GarnishItem as FileItem};
use crate::tuning::INDOOR_PROBE_BRIGHTNESS;

use super::{Resolve, colour, leak, leak_str};

/// Whether `path` is a glTF the game ships with: under `models/` or `props/`, nowhere else.
fn shipped_model(path: &str) -> bool {
    (path.starts_with("models/") || path.starts_with("props/")) && (path.ends_with(".gltf") || path.ends_with(".glb")) && !path.contains("..") && !path.contains('\\')
}

fn finite(numbers: &[f32]) -> bool {
    numbers.iter().all(|number| number.is_finite() && number.abs() <= crate::tuning::MAP_BOUND)
}

impl Resolve<'_> {
    fn dressing_zone(&mut self, zone: u8, what: &str) -> ZoneId {
        if usize::from(zone) >= self.map.zones.len() {
            self.refuse(format!("{what} is in Zone {zone}, which the file doesn't have"));
        }
        ZoneId(zone)
    }

    /// The garnish rules of `look.garnish`, in order.
    pub(super) fn garnish(&mut self) -> Vec<GarnishRule> {
        let map = self.map;
        let mut out = Vec::new();
        for rule in &map.look.garnish {
            let Some(kind) = self.prop_kind(&rule.kind) else { continue };
            let zones: Vec<ZoneId> = rule.zones.iter().map(|&zone| self.dressing_zone(zone, "a garnish rule")).collect();
            if rule.narrower_than.is_some_and(|width| !finite(&[width])) {
                self.refuse("a garnish rule's width isn't sensible");
            }
            let mut parts = Vec::new();
            for part in &rule.parts {
                if !finite(&part.frac) || !finite(&part.abs) || !finite(&[part.yaw]) {
                    self.refuse("a garnish part's place isn't sensible");
                }
                let item = match &part.item {
                    FileItem::Model(path) if shipped_model(path) => GarnishItem::Model(leak_str(path)),
                    FileItem::Model(path) => {
                        self.refuse(format!("the garnish model {path:?} isn't a glTF under models/ or props/"));
                        continue;
                    }
                    FileItem::Pool => GarnishItem::Pool,
                    FileItem::Candles => GarnishItem::Candles,
                };
                parts.push(GarnishPart { item, frac: Vec3::from(part.frac), abs: Vec3::from(part.abs), on_top: part.on_top, turned: part.turned, yaw: part.yaw });
            }
            out.push(GarnishRule { zones: leak(zones), kind, narrower_than: rule.narrower_than, parts: leak(parts) });
        }
        out
    }

    /// The light probes beside the Zones' own.
    pub(super) fn probes(&mut self) -> Vec<ProbeSpec> {
        let map = self.map;
        let mut out = Vec::new();
        for probe in &map.look.probes {
            if !finite(&probe.lo) || !finite(&probe.hi) || !finite(&[probe.strength]) || probe.lo.iter().zip(&probe.hi).any(|(lo, hi)| lo >= hi) {
                self.refuse("a light probe isn't a box with a sensible brightness");
                continue;
            }
            let zone = probe.zone.map(|zone| self.dressing_zone(zone, "a light probe"));
            out.push(ProbeSpec { zone, lo: Vec3::from(probe.lo), hi: Vec3::from(probe.hi), colour: colour(probe.color), brightness: INDOOR_PROBE_BRIGHTNESS * probe.strength });
        }
        out
    }

    /// The drips: where the ceiling lets water fall.
    pub(super) fn drips(&mut self) -> Vec<crate::maps::map::archive::flood::DripPoint> {
        let map = self.map;
        let mut out = Vec::new();
        for drip in &map.ambient.drips {
            if !finite(&drip.at) {
                self.refuse("a drip isn't at a sensible place");
                continue;
            }
            out.push(crate::maps::map::archive::flood::DripPoint { zone: self.dressing_zone(drip.zone, "a drip"), at: Vec3::from(drip.at) });
        }
        out
    }

    /// Checks what the Map's `look` asks to draw by number: its daylight, lattices and tide mark.
    pub(super) fn check_scenery(&mut self) {
        let look = &self.map.look;
        if let Some(daylight) = &look.daylight {
            let mut lights = daylight.lanterns.iter().flat_map(|lantern| lantern.at.into_iter().chain([lantern.size])).chain(daylight.gratings.iter().flat_map(|grating| grating.at.into_iter().chain(grating.into)));
            if !finite(&daylight.color) || !lights.all(|number| finite(&[number])) || daylight.lanterns.iter().any(|lantern| lantern.size <= 0.5) {
                self.refuse("the daylight isn't at sensible places");
            } else if daylight.gratings.iter().any(|grating| (Vec2::from(grating.into).length() - 1.0).abs() > 1e-2) {
                self.refuse("a grating's light must fall along a unit direction");
            }
            if daylight.motes > 400 {
                self.refuse("the daylight has more than 400 dust motes a shaft");
            }
        }
        if look.lattices.iter().any(|rect| !finite(rect) || rect[0] >= rect[2] || rect[1] >= rect[3]) {
            self.refuse("a lattice's rect isn't sensible");
        }
        if look.floating_pages > 200 {
            self.refuse("the Map floats more than 200 pages");
        }
        if let Some(spill) = &look.flood_spill {
            let unit = |fall: [f32; 2]| finite(&fall) && (fall[0].abs() + fall[1].abs() - 1.0).abs() < 1e-4 && (fall[0] == 0.0 || fall[1] == 0.0);
            let patch_wrong = |patch: &model::SpillPatch| {
                !finite(&[patch.min[0], patch.min[1], patch.max[0], patch.max[1], patch.floor]) || patch.min[0] >= patch.max[0] || patch.min[1] >= patch.max[1] || patch.fall.is_some_and(|fall| !unit(fall))
            };
            if self.map.zones.get(usize::from(spill.zone)).is_none_or(|zone| zone.pools.is_empty()) {
                self.refuse("the flood spill carries on a Pool in a Zone that has none");
            } else if spill.patches.iter().any(patch_wrong) {
                self.refuse("a sheet of the flood spill isn't a rectangle sloping along an axis");
            }
        }
        if let Some(mark) = &look.tide_mark {
            let flat = |band: &model::TideBand| (band.from[0] - band.to[0]).abs() < 1e-4 || (band.from[1] - band.to[1]).abs() < 1e-4;
            if usize::from(mark.zone) >= self.map.zones.len() {
                self.refuse("the tide mark takes its paint from a Zone the file doesn't have");
            } else if !finite(&[mark.low, mark.high, mark.thickness, mark.tint]) || mark.thickness <= 0.0 || mark.high <= mark.low || mark.tint <= 0.0 || mark.tint > 1.0 {
                self.refuse("the tide mark's numbers aren't sensible");
            } else if mark.bands.iter().any(|band| !finite(&[band.from[0], band.from[1], band.to[0], band.to[1]]) || !flat(band) || Vec2::from(band.from) == Vec2::from(band.to)) {
                self.refuse("a band of the tide mark isn't a line along an axis");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::storage::map_file::load::{self, MapSource};
    use crate::storage::map_file::model::{MapFile, Daylight, GarnishItem, TideBand};

    use super::*;
    use crate::maps::map::PropKind;

    /// Why the Archive's file, with `change` made to it, is refused for its dressing.
    fn refused(change: impl FnOnce(&mut MapFile)) -> Vec<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/archive");
        let mut map = load::load_dir(&dir, MapSource::Shipped).unwrap().map;
        change(&mut map);
        let mut resolve = Resolve { map: &map, wrong: Vec::new() };
        resolve.check_scenery();
        resolve.garnish();
        resolve.probes();
        resolve.drips();
        resolve.wrong
    }

    #[test]
    fn the_archives_dressing_is_taken_as_it_stands() {
        assert_eq!(refused(|_| {}), Vec::<String>::new());
    }

    #[test]
    fn dressing_that_cant_be_drawn_is_refused() {
        type Change = fn(&mut MapFile);
        let cases: [(&str, Change); 11] = [
            ("isn't a glTF", |map| map.look.garnish[0].parts[0].item = GarnishItem::Model("../secrets.gltf".into())),
            ("there is no Prop called", |map| map.look.garnish[0].kind = "Dragon".into()),
            ("garnish rule is in Zone 99", |map| map.look.garnish[0].zones.push(99)),
            ("light probe is in Zone 99", |map| map.look.probes[0].zone = Some(99)),
            ("drip is in Zone 99", |map| map.ambient.drips[0].zone = 99),
            ("unit direction", |map| map.look.daylight.as_mut().map(|daylight: &mut Daylight| daylight.gratings[0].into = [0.0, 0.0]).unwrap()),
            ("lattice", |map| map.look.lattices.push([1.0, 1.0, 0.0, 0.0])),
            ("along an axis", |map| map.look.tide_mark.as_mut().unwrap().bands.push(TideBand { from: [0.0, 0.0], to: [1.0, 1.0], high: None })),
            ("Pool in a Zone that has none", |map| map.look.flood_spill.as_mut().unwrap().zone = 0),
            ("sloping along an axis", |map| map.look.flood_spill.as_mut().unwrap().patches[1].fall = Some([0.6, 0.8])),
            ("more than 200 pages", |map| map.look.floating_pages = 1000),
        ];
        for (why, change) in cases {
            let wrong = refused(change);
            assert!(wrong.iter().any(|said| said.contains(why)), "{why}: {wrong:?}");
        }
    }

    /// The garnish comes from the file's rules, laid by whichever Map's file says them.
    #[test]
    fn a_garnish_rule_lays_its_parts_on_any_prop_it_fits() {
        let layout = crate::maps::map::MapId::Archive.layout();
        let table = layout.props.iter().find(|prop| prop.kind == PropKind::Table && prop.zone == crate::maps::map::zones::archive::READING_ROOM && prop.size.x < 5.0).expect("a reading table");
        let things = crate::maps::map::garnish::garnish(crate::maps::map::MapId::Archive, table);
        assert_eq!(things.len(), 9);
    }
}

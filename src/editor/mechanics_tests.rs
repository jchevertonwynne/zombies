//! The mechanics the editor sets, taken through the Map File and built for play.

use std::path::Path;

use bevy::prelude::*;

use super::doc::tests::greybox_dir;
static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
use super::mechanics::*;
use super::trial;
use crate::maps::geometry::Geometry;
use crate::maps::map::MapId;
use crate::maps::surge::SurgeRules;
use crate::storage::map_file::load::{self, MapSource};
use crate::storage::map_file::model::{MapFile, Placement};
use crate::storage::save::tests::TempDir;

/// A Shipped Map's file, as a Player's own (the game's own Maps are made by its team alone).
fn shipped(folder: &str) -> (MapFile, std::path::PathBuf) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps").join(folder);
    let mut map = load::load_dir(&dir, MapSource::Shipped).unwrap().map;
    map.creator = "Bo".into();
    (map, dir)
}

pub(super) fn greybox_mine() -> MapFile {
    shipped("greybox").0
}

/// `map` saved and read back, then built for play from where it was read.
pub(super) fn through_the_file(map: &MapFile, dir: &Path) -> (MapFile, Result<MapId, Vec<String>>) {
    let temp = TempDir::new(&format!("mechanics-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let saved = temp.0.join("map");
    load::store(&saved, map).unwrap();
    let loaded = load::load_dir(&saved, MapSource::Player).unwrap().map;
    let built = trial::build(&loaded, dir);
    (loaded, built)
}

/// Each mechanic turned on in the Greybox, set off its defaults, saved, read back, validated and
/// built: it plays with the numbers it was given.
#[test]
fn every_mechanic_turns_on_and_sets_and_plays() {
    let sets: [(Kind, &[(&str, f32)]); 6] = [
        (Kind::Darkness, &[("fog_start", 5.0), ("fog_end", 30.0)]),
        (Kind::Sections, &[("claim_secs", 12.0), ("reclaim_secs", 6.0)]),
        (Kind::Surge, &[("gap_secs", 2.5), ("alive_max", 9.0), ("per_extra_player", 3.0)]),
        (Kind::Sapper, &[("first_from", 5.0), ("first_to", 7.0), ("gap_from", 2.0), ("gap_to", 3.0)]),
        (Kind::Tide, &[("bell_zone", 1.0), ("bell_secs", 4.0), ("turn_secs", 8.0)]),
        (Kind::Shifting, &[]),
    ];
    for (kind, numbers) in sets {
        let mut map = greybox_mine();
        assert!(!is_on(&map, kind), "{kind:?} starts off");
        set_on(&mut map, kind, true).unwrap_or_else(|why| panic!("{kind:?}: {why}"));
        for &(key, to) in numbers {
            set_value(&mut map, kind, key, to);
            assert_eq!(value(&map, kind, key), Some(to), "{kind:?} {key}");
        }
        let (back, built) = through_the_file(&map, &greybox_dir());
        assert_eq!(back, map, "{kind:?} round-trips through the file");
        let id = built.unwrap_or_else(|why| panic!("{kind:?} can't be played: {why:?}"));
        let layout = id.layout();
        match kind {
            Kind::Darkness => assert_eq!(layout.darkness.map(|d| (d.fog_start, d.fog_end)), Some((5.0, 30.0))),
            Kind::Sections => assert_eq!((layout.charging.claim_secs, layout.charging.reclaim_secs), (12.0, 6.0)),
            Kind::Surge => assert_eq!(layout.surge.map(|s| (s.alive_max, s.per_extra_player)), Some((9, 3))),
            Kind::Sapper => assert_eq!((*layout.sapper.first.start(), *layout.sapper.gaps.end()), (5, 3)),
            Kind::Tide => assert_eq!(layout.tide.map(|t| (t.times.bell_secs, t.times.turn_secs, t.bell.0)), Some((4.0, 8.0, 1))),
            Kind::Shifting => assert_eq!(layout.shifting.len(), 1),
            Kind::Quarantine => {}
        }
        // And off again, it plays as it did.
        let mut off = map.clone();
        set_on(&mut off, kind, false).unwrap_or_else(|why| panic!("{kind:?}: {why}"));
        assert!(!is_on(&off, kind));
        trial::build(&off, &greybox_dir()).unwrap_or_else(|why| panic!("{kind:?} off can't be played: {why:?}"));
    }
}

#[test]
fn a_number_is_held_to_what_the_game_takes() {
    let mut map = greybox_mine();
    set_on(&mut map, Kind::Surge, true).unwrap();
    set_value(&mut map, Kind::Surge, "gap_secs", -4.0);
    assert_eq!(value(&map, Kind::Surge, "gap_secs"), Some(0.1));
    set_value(&mut map, Kind::Surge, "alive_max", 6.6);
    assert_eq!(value(&map, Kind::Surge, "alive_max"), Some(7.0));
    set_value(&mut map, Kind::Surge, "nonsense", 1.0);
    assert_eq!(value(&map, Kind::Surge, "nonsense"), None);
    // Off, it is not set, and its numbers read as the game's own.
    set_on(&mut map, Kind::Surge, false).unwrap();
    set_value(&mut map, Kind::Surge, "alive_max", 20.0);
    assert!(!is_on(&map, Kind::Surge));
    assert_eq!(value(&map, Kind::Surge, "alive_max"), Some(SurgeRules::DEFAULT.alive_max as f32));
}

#[test]
fn the_surge_brings_its_sections_and_sections_off_takes_the_surge() {
    let mut map = greybox_mine();
    set_on(&mut map, Kind::Surge, true).unwrap();
    assert!(is_on(&map, Kind::Sections) && map.machines.generators.len() == 1);
    set_on(&mut map, Kind::Sections, false).unwrap();
    assert!(!is_on(&map, Kind::Surge) && map.machines.generators.is_empty());
    trial::build(&map, &greybox_dir()).unwrap();
}

fn matches_at(geometry: &Geometry, door: usize, flip: bool, placement: &Placement) -> bool {
    let Some(built) = geometry.doors.iter().find(|built| built.index == door) else { return false };
    let Some((first, second)) = built.joins else { return false };
    doorway(geometry, door, if flip { second } else { first })
        .is_some_and(|found| Vec3::from(found.at).distance(Vec3::from(placement.at)) < 0.05 && (found.yaw.sin() - placement.yaw.sin()).abs() < 1e-3 && (found.yaw.cos() - placement.yaw.cos()).abs() < 1e-3)
}

/// The Sanatorium's Wings, taken apart and made again from its Doors, come out as they were.
#[test]
fn wings_made_at_doors_are_where_the_file_puts_them() {
    let (map, dir) = shipped("sanatorium");
    let geometry = Geometry::new(&map);
    let was = wings(&map);
    assert_eq!(was.len(), 3);
    let mut bare = map.clone();
    set_on(&mut bare, Kind::Quarantine, false).unwrap();
    assert!(wings(&bare).is_empty());
    let by_door = |placement: &Placement| {
        wing_doors(&map, &geometry)
            .into_iter()
            .map(|(door, _)| door)
            .find(|&door| [false, true].into_iter().any(|flip| matches_at(&geometry, door, flip, placement)))
            .unwrap_or_else(|| panic!("no Door is at {placement:?}"))
    };
    for wing in &was {
        let [a, b] = [&wing.doorways[0], &wing.doorways[1]].map(by_door);
        let flip = [false, true].into_iter().find(|&flip| [a, b].iter().zip(&wing.doorways).all(|(&door, placement)| matches_at(&geometry, door, flip, placement))).expect("both Doors agree on a side");
        add_wing(&mut bare, &geometry, a, b, &wing.name, flip).unwrap();
    }
    for (made, was) in wings(&bare).iter().zip(&was) {
        assert_eq!(made.name, was.name);
        for (made, was) in made.doorways.iter().zip(&was.doorways) {
            assert!(Vec3::from(made.at).distance(Vec3::from(was.at)) < 0.05, "{made:?} vs {was:?}");
        }
    }
    // The stages' times set from the panel play, and come back from the file the same.
    for (key, to) in [("all_clear_secs", 20.0), ("warning_secs", 8.0), ("sealed_secs", 45.0), ("release_secs", 2.0)] {
        set_value(&mut bare, Kind::Quarantine, key, to);
    }
    let (back, built) = through_the_file(&bare, &dir);
    assert_eq!(back, bare);
    let layout = built.unwrap_or_else(|why| panic!("{why:?}")).layout();
    let quarantine = layout.quarantine.as_ref().expect("the Quarantine plays");
    assert_eq!((quarantine.times.all_clear_secs, quarantine.times.sealed_secs), (20.0, 45.0));
    assert_eq!(quarantine.wings.len(), 3);
    remove_wing(&mut bare, 0);
    assert_eq!(wings(&bare).len(), 2);
}

#[test]
fn canals_are_added_and_taken_out_with_the_pools_that_follow_them() {
    let (mut map, dir) = shipped("polder");
    assert!(canals(&map).len() >= 2);
    let followers = pools(&map).iter().filter(|(_, _, canal)| canal.is_some()).count();
    assert!(followers > 0);
    // A Tide that drives a Piece can't be turned off from under it.
    assert!(set_on(&mut map.clone(), Kind::Tide, false).is_err());
    add_canal(&mut map).unwrap();
    let last = canals(&map).len() as u8 - 1;
    let (zone, pool, _) = pools(&map).into_iter().find(|(_, _, canal)| canal.is_some()).unwrap();
    set_pool_canal(&mut map, zone, pool, Some(last));
    let (back, built) = through_the_file(&map, &dir);
    assert_eq!(back, map);
    built.unwrap_or_else(|why| panic!("{why:?}"));
    remove_canal(&mut map, usize::from(last)).unwrap();
    assert_eq!(pools(&map).iter().filter(|(_, _, canal)| canal.is_some()).count(), followers - 1);
    trial::build(&map, &dir).unwrap_or_else(|why| panic!("{why:?}"));
    // The last Canal stays: the Tide goes off instead.
    let mut one = map.clone();
    one.mechanics.tide.as_mut().unwrap().canals.truncate(1);
    assert!(remove_canal(&mut one, 0).is_err());
}

#[test]
fn a_wing_needs_two_doors_that_are_bought() {
    let (map, _) = shipped("sanatorium");
    let geometry = Geometry::new(&map);
    let mut bare = map.clone();
    set_on(&mut bare, Kind::Quarantine, false).unwrap();
    assert!(set_on(&mut bare, Kind::Quarantine, true).is_err(), "it takes a Wing");
    let doors = wing_doors(&bare, &geometry);
    assert!(add_wing(&mut bare, &geometry, doors[0].0, doors[0].0, "Twin", false).is_err());
    assert!(add_wing(&mut bare, &geometry, doors[0].0, doors[1].0, "  ", false).is_err());
    assert!(add_wing(&mut bare, &geometry, doors[0].0, 9999, "Ghost", false).is_err());
    assert!(!is_on(&bare, Kind::Quarantine));
}

/// The Greybox with a Crate at `yaw` beside its first Seat and its Pack-a-Punch turned `pap_yaw`, built for play.
fn turned(yaw: f32, pap_yaw: f32) -> &'static crate::maps::map::Layout {
    let mut map = greybox_mine();
    let seat = map.seats[0].at;
    map.props.push(crate::storage::map_file::model::Prop { model: "Crate".into(), at: Placement { at: [seat[0] + 2.0, seat[1], seat[2]], yaw }, scale: 1.0, collider: Some("box".into()), size: Some([1.0, 1.0, 2.0]) });
    map.machines.pack_a_punch[0].at.yaw = pap_yaw;
    trial::build(&map, &greybox_dir()).unwrap_or_else(|why| panic!("{why:?}")).layout()
}

#[test]
fn a_prop_at_a_quarter_turn_loads_as_it_always_did_and_one_off_the_quarters_keeps_what_is_left() {
    let quarter = turned(std::f32::consts::FRAC_PI_2 * 3.0, 0.0);
    let prop = quarter.props.last().unwrap();
    assert_eq!((prop.turn, prop.skew), (3, 0.0));
    // The Greybox's shipped Pack-a-Punch faces +Z.
    assert_eq!(quarter.machines.pack_a_punch_yaw, 0.0);

    let slant = turned(0.5, std::f32::consts::FRAC_PI_2);
    let prop = slant.props.last().unwrap();
    assert_eq!(prop.turn, 0);
    assert!((prop.skew - 0.5).abs() < 1e-6);
    // Its box is the one it was drawn with, to be turned about its foot.
    assert_eq!(prop.size, Vec3::new(1.0, 1.0, 2.0));
    assert!((slant.machines.pack_a_punch_yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
}

#[test]
fn a_prop_turned_a_free_angle_in_the_editor_keeps_its_box_and_a_quarter_still_swaps_its_sides() {
    use super::item::Item;
    let mut map = greybox_mine();
    map.props.push(crate::storage::map_file::model::Prop { model: "Crate".into(), at: Placement { at: [0.0; 3], yaw: 0.0 }, scale: 1.0, collider: Some("box".into()), size: Some([1.0, 1.0, 2.0]) });
    let last = map.props.len() - 1;
    super::ops::rotate(&mut map, Item::Prop(last), 0.3);
    assert!((map.props[last].at.yaw - 0.3).abs() < 1e-6);
    assert_eq!(map.props[last].size, Some([1.0, 1.0, 2.0]));
    // Turned on past an eighth of a turn, the nearest quarter changes and its sides swap, so the box keeps turning with the yaw.
    super::ops::rotate(&mut map, Item::Prop(last), 0.5);
    assert!((map.props[last].at.yaw - 0.8).abs() < 1e-6);
    assert_eq!(map.props[last].size, Some([2.0, 1.0, 1.0]));
    super::ops::rotate(&mut map, Item::Prop(last), -0.5);
    assert_eq!(map.props[last].size, Some([1.0, 1.0, 2.0]));
    assert_eq!(super::ops::turning(&map, Item::Prop(last)), super::ops::Turning::Free);
    let pap = Item::Machine(crate::maps::validate::MachineList::PackAPunch, 0);
    assert_eq!(super::ops::turning(&map, pap), super::ops::Turning::Free);
    super::ops::rotate(&mut map, pap, 1.0);
    assert!((map.machines.pack_a_punch[0].at.yaw - 1.0).abs() < 1e-6);
}

/// Where `zone` of `map` is, on its floor: the middle of its Footprint's box.
fn spot_in(map: &MapFile, zone: usize) -> Vec3 {
    let (lo, hi) = outline(&map.zones[zone].floor).unwrap();
    let middle = (lo + hi) / 2.0;
    Vec3::new(middle.x, map.zones[zone].floor.vertices[0][2], middle.y)
}

#[test]
fn generators_placed_in_the_editor_make_sections_that_play() {
    use super::catalogue::{Entry, place};
    use super::item::{Item, machine};
    use crate::maps::validate::MachineList;
    let mut map = greybox_mine();
    assert!(map.machines.power_switch.is_some());
    let (a, b) = (spot_in(&map, 1), spot_in(&map, 4));
    let geometry = Geometry::new(&map);
    let first = place(&mut map, &geometry, Entry::Generator, a, None, 0.25).unwrap();
    assert_eq!(first, Item::Machine(MachineList::Generator, 0));
    let second = place(&mut map, &geometry, Entry::Generator, b, None, 0.25).unwrap();
    assert_eq!(second, Item::Machine(MachineList::Generator, 1));
    // Sections come with them, and the Power Switch they replace goes.
    assert!(is_on(&map, Kind::Sections) && map.machines.power_switch.is_none());
    let names: Vec<_> = map.machines.generators.iter().map(|g| g.kind.clone()).collect();
    assert_eq!(names, ["Section", "Section 2"]);
    assert_eq!(section_zones(machine(&map, MachineList::Generator, 0).unwrap()), [1]);
    assert_eq!(section_zones(machine(&map, MachineList::Generator, 1).unwrap()), [4]);
    // A Zone another Section has can't be Powered twice.
    assert!(place(&mut map.clone(), &geometry, Entry::Generator, a + Vec3::X, None, 0.25).is_err());
    assert!(toggle_section_zone(&mut map, 1, 1, true).is_err());
    // Name them, give a Section another Zone and a price.
    rename_section(&mut map, 0, "Hall").unwrap();
    assert!(rename_section(&mut map, 1, "Hall").is_err());
    rename_section(&mut map, 1, "Dining").unwrap();
    toggle_section_zone(&mut map, 0, 2, true).unwrap();
    map.machines.generators[1].cost = 2500;
    let (back, built) = through_the_file(&map, &greybox_dir());
    assert_eq!(back, map);
    let layout = built.unwrap_or_else(|why| panic!("{why:?}")).layout();
    assert_eq!(layout.generators.len(), 2);
    assert_eq!(layout.sections.iter().map(|(section, zones)| (section.name(), zones.len())).collect::<Vec<_>>(), [("Hall", 2), ("Dining", 1)]);
    assert_eq!(layout.generators[1].price, 2500);
    // Taking a Zone out, then both Generators: the Sections go with the last.
    toggle_section_zone(&mut map, 0, 2, false).unwrap();
    assert_eq!(section_zones(&map.machines.generators[0]), [1]);
    super::ops::delete(&mut map, Item::Machine(MachineList::Generator, 0));
    assert!(is_on(&map, Kind::Sections));
    super::ops::delete(&mut map, Item::Machine(MachineList::Generator, 0));
    assert!(!is_on(&map, Kind::Sections) && !is_on(&map, Kind::Surge));
}

#[test]
fn deleting_a_zone_renumbers_the_zones_of_a_section() {
    use super::item::Item;
    let mut map = greybox_mine();
    set_on(&mut map, Kind::Sections, true).unwrap();
    set_section_zones(&mut map, 0, &[1, 3, 4]);
    super::ops::delete(&mut map, Item::Zone(3));
    assert_eq!(section_zones(&map.machines.generators[0]), [1, 3]);
}

#[test]
fn a_map_has_at_most_eight_generators() {
    let mut map = greybox_mine();
    for i in 0..MOST_GENERATORS {
        map.machines.generators.push(crate::storage::map_file::model::Machine { kind: format!("S{i}"), ..Default::default() });
    }
    assert!(add_generator(&mut map, 0, Vec3::ZERO, 0.0).is_err());
}

/// A Map with Darkness and a roof gets solid ceilings over its indoor Zones, as a lit one gets drawn
/// ones; the Dam, whose file lays its own slabs, gets none on top of them.
#[test]
fn a_roofed_dark_map_gets_solid_ceilings_unless_its_file_lays_them() {
    use crate::maps::map::ceilings_wanted;
    let dam = MapId::Dam;
    assert!(dam.layout().roofed && dam.layout().dark());
    let l = dam.layout();
    let w = ceilings_wanted(dam);
    let v: Vec<_> = w.iter().map(|&(z, _)| (z, l.volume(z), l.wall_top(l.floor(z), l.volume(z).1.y))).collect();
    assert!(w.is_empty(), "the Dam's file lays its own: {v:?}");

    let mut map = greybox_mine();
    let id = trial::build(&map, &greybox_dir()).unwrap();
    let lit = ceilings_wanted(id);
    assert!(!lit.is_empty() && lit.iter().all(|&(_, solid)| !solid));
    set_on(&mut map, Kind::Darkness, true).unwrap();
    let id = trial::build(&map, &greybox_dir()).unwrap_or_else(|why| panic!("{why:?}"));
    let dark = ceilings_wanted(id);
    assert_eq!(dark.iter().map(|&(zone, _)| zone).collect::<Vec<_>>(), lit.iter().map(|&(zone, _)| zone).collect::<Vec<_>>());
    assert!(dark.iter().all(|&(_, solid)| solid));
    // Roofless, it has none, dark or not.
    map.look.roofed = false;
    let id = trial::build(&map, &greybox_dir()).unwrap_or_else(|why| panic!("{why:?}"));
    assert!(ceilings_wanted(id).is_empty());
}

//! The Archive Map: a flooded library under a university, in 14 Zones on three levels going down
//! from the start. Its five Ranges are the Moving Stacks: each a Shifting Piece whose Bookcases slide along a
//! floor rail, joining two Zones through its one open 3 m Aisle behind a bought gate Door, and rolled by the
//! Wheels at both mouths of every Aisle.
//!
//! It is played from `assets/maps/archive/map.ron` (ADR 0011), built at the world origin (ADR 0009), plan (-36, 0)
//! to (36, 36), with no Zone out of doors:
//!
//! - The Reading level (y 8): the Catalogue Hall (start), the Reading Room and the Map Room, and the
//!   Lecture Theatre's top crossover, which rakes down to its dais at y 4. The Great Range (R0) stands
//!   in the wall between the Catalogue Hall and the Reading Room.
//! - The Stacks level (y 4): four ring halls (the Old, Folio, Periodical and New Stacks) round the
//!   book-lift core, each joined to the next by a Range (RA to RD), the Bindery, and the Well Stair's
//!   top landing. The Map Stair runs down from the Map Room along its north wall to D3, and the
//!   Bindery Stair down from the Bindery to D8.
//! - The Cellar (y 0): the Flooded Cellar (a Still Pool over the whole floor, Shallow everywhere, with the
//!   Causeway across it), the Undercroft, the Strong Room (Pack-a-Punch) and the Pump Room (the Power).
//!
//! There are no windows underground, so each window is a boarded service hatch: a window in a hatch
//! wall that stands `PEN` in from an outer wall of its Zone, with a walled pen of floor behind it where
//! the Zombies gather (the back-of-house).
//!
//! Its dressing is in the file too (`look`: the table garnish, daylight, lattice, tide mark, rail lettering, flood pages and probe;
//! `ambient`: the drips); the code that draws it is here (see `dress`, `daylight` and `flood`) and serves any Map File.

#[allow(dead_code, reason = "every Zone is named, whether or not a test wants it")]
pub mod zones;
pub(crate) mod dress;
#[cfg(test)]
use bevy::prelude::*;

#[cfg(test)]
use super::{Layout, STOREY};

#[path = "archive/daylight.rs"]
pub(crate) mod daylight;
#[path = "archive/flood.rs"]
pub(crate) mod flood;

/// The levels: the Cellar, the Stacks level a storey up and the Reading level two up.
#[cfg(test)]
const CELLAR: f32 = 0.0;
#[cfg(test)]
const STACKS: f32 = STOREY;
#[cfg(test)]
const READING: f32 = 2.0 * STOREY;
/// How far a window's hatch wall stands in from the wall it faces, and how wide a pen is each side of its window.
pub(super) const PEN: f32 = 2.8;
const PEN_HALF: f32 = 2.0;

#[cfg(test)]
mod tests {
    use super::dress::{AISLE, BOOKCASE, MOUTH, Rail};
    use super::*;
    use crate::enemies::nav::{Gate, NavGraph};
    use crate::maps::map::MapId;
    use crate::maps::map::PropKind;
    use crate::maps::map::Prop;
    use crate::maps::map::door_look;
    use crate::maps::map::textures::{Material, Textured};
    use crate::maps::stacks_look;
    use crate::maps::zone::ZoneId;
    use crate::storage::map_file::load::MapSource;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};

    const WHEEL_OFF: f32 = 0.3;
    const GATE_OFF: f32 = 1.4;
    /// The raised causeway across the Flooded Cellar.
    const CAUSEWAY: (Vec2, Vec2) = (Vec2::new(-16.0, 8.5), Vec2::new(16.0, 11.5));

    const fn v(x: f32, z: f32) -> Vec2 {
        Vec2::new(x, z)
    }
    use crate::maps::water::Level;
    use crate::maps::map::Infill;
    use super::dress::in_rect;

    /// Whether an Infill is part of the book-lift core, the rect the file's lattice dresses.
    fn is_core(infill: &Infill) -> bool {
        archive().file.map.look.lattices.iter().any(|rect| in_rect(infill, rect))
    }

    fn archive() -> &'static Layout {
        MapId::Archive.layout()
    }

    fn file() -> &'static crate::maps::map::file::FileMap {
        archive().file
    }

    fn at(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }

    /// A Range as the Archive was designed: its place from the file's Piece, the rest from what the
    /// design says of it (its name, which side its gate is on, what the gate costs).
    struct Range {
        name: &'static str,
        start: u8,
        gate_side: f32,
        zones: (ZoneId, ZoneId),
        price: u64,
        geom: Rail,
    }

    impl std::ops::Deref for Range {
        type Target = Rail;

        fn deref(&self) -> &Rail {
            &self.geom
        }
    }

    /// The five Ranges, R0 then RA to RD, with their gates' prices (G0 750, the rest 1000).
    fn ranges() -> Vec<Range> {
        let prices = [750, 1000, 1000, 1000, 1000];
        let names = ["r0", "ra", "rb", "rc", "rd"];
        Rail::of(archive())
            .into_iter()
            .enumerate()
            .map(|(k, rail)| {
                let piece = &archive().shifting[k];
                Range { name: names[k], start: piece.start, gate_side: 1.0, zones: piece.door.expect("a Range has a gate"), price: prices[k], geom: rail }
            })
            .collect()
    }

    /// The Props in the order the file lists them: the fixed stacks, the Training loops' centres, then the Reading level's and the Stacks level's.
    fn fixed_stacks() -> &'static [Prop] {
        &archive().props[..8]
    }

    fn reading_props() -> &'static [Prop] {
        &archive().props[29..58]
    }

    fn stacks_props() -> &'static [Prop] {
        &archive().props[58..]
    }

    /// The graph's node nearest `at` on `floor`.
    fn node_at(graph: &NavGraph, at: Vec2, floor: f32) -> usize {
        graph
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| (node.at.y - floor).abs() < 0.5)
            .min_by(|a, b| Vec2::new(a.1.at.x, a.1.at.z).distance(at).total_cmp(&Vec2::new(b.1.at.x, b.1.at.z).distance(at)))
            .map(|(i, _)| i)
            .unwrap()
    }

    #[test]
    fn the_archive_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("92594752-41d8-47f1-be6f-b5ccb2b82cb3"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Archive");
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Archive);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Archive").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/archive");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let report = loaded.validate();
        let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let names: Vec<(&str, f32, Vec3, Vec3)> = archive().zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
    }

    /// The five gates are Doors that join nothing themselves (they guard their Range's Zones), and cost 750 and 4 x 1000.
    #[test]
    fn each_range_has_a_gate_door_in_the_files_order() {
        let gates: Vec<_> = file().map.doors.iter().enumerate().filter(|(_, door)| door.gate).map(|(i, door)| (file().geometry.doors[i].joins.unwrap(), door.cost)).collect();
        let want: Vec<_> = ranges().iter().map(|r| (r.zones, r.price as u32)).collect();
        assert_eq!(gates, want);
    }

    /// The five Ranges' gate Doors' joins.
    fn gate_joins() -> Vec<(ZoneId, ZoneId)> {
        ranges().iter().map(|r| r.zones).collect()
    }

    #[test]
    fn fourteen_zones_starting_in_the_catalogue_hall_centred_on_the_origin_and_all_indoors() {
        assert_eq!(archive().ids().len(), 14);
        assert_eq!(archive().start_zone(), zones::CATALOGUE_HALL);
        assert_eq!(archive().plan, (Vec2::new(-36.0, 0.0), Vec2::new(36.0, 36.0)));
        assert!(archive().outdoor.is_empty() && archive().roofed && archive().outside.is_none());
        assert!(archive().sections.is_empty() && archive().generators.is_empty() && !archive().dark());
        assert_eq!(archive().shifting.len(), 5);
        assert!(archive().wings().is_empty());
        for zone in [zones::CATALOGUE_HALL, zones::READING_ROOM, zones::MAP_ROOM] {
            assert_eq!(crate::maps::map::MapId::Archive.layout().floor(zone), READING, "{}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
        for zone in [zones::LECTURE_THEATRE, zones::OLD_STACKS, zones::FOLIO_STACKS, zones::PERIODICAL_STACKS, zones::NEW_STACKS, zones::BINDERY, zones::WELL_STAIR] {
            assert_eq!(crate::maps::map::MapId::Archive.layout().floor(zone), STACKS, "{}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
        for zone in [zones::UNDERCROFT, zones::STRONG_ROOM, zones::PUMP_ROOM] {
            assert_eq!(crate::maps::map::MapId::Archive.layout().floor(zone), CELLAR, "{}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
    }

    /// No two of the Archive's boxes overlap, on one level or across levels (the Map Room, the Bindery and the Well Stair reach down
    /// into their stairwells, the Theatre up its tiers, and the levels meet at the floors).
    #[test]
    fn archive_zone_boxes_do_not_overlap_across_levels() {
        for (i, &a) in archive().ids().iter().enumerate() {
            for &b in &archive().ids()[i + 1..] {
                let ((alo, ahi), (blo, bhi)) = (crate::maps::map::MapId::Archive.layout().volume(a), crate::maps::map::MapId::Archive.layout().volume(b));
                let overlap = alo.cmplt(bhi).all() && blo.cmplt(ahi).all();
                assert!(!overlap, "{} overlaps {}", crate::maps::map::MapId::Archive.layout().zone_name(a), crate::maps::map::MapId::Archive.layout().zone_name(b));
            }
        }
        // The stairwells' Zones reach down to where their stairs end.
        assert_eq!(crate::maps::map::MapId::Archive.layout().volume(zones::MAP_ROOM).0.y, STACKS - 0.25);
        assert_eq!(crate::maps::map::MapId::Archive.layout().volume(zones::BINDERY).0.y, CELLAR - 0.25);
        assert_eq!(crate::maps::map::MapId::Archive.layout().volume(zones::WELL_STAIR).0.y, CELLAR - 0.25);
        assert_eq!(crate::maps::map::MapId::Archive.layout().volume(zones::FLOODED_CELLAR).0.y, CELLAR - 0.25);
        // The Lecture Theatre is the Reading level's height over its dais.
        assert_eq!(crate::maps::map::MapId::Archive.layout().volume(zones::LECTURE_THEATRE).1.y, 3.0 * STOREY);
    }

    /// The Doors a Run can buy, with their joins: 14 bought and the one Power Door.
    fn doors(sim: &mut crate::enemies::zombie::headless::Sim) -> Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> {
        use bevy::ecs::system::RunSystemOnce;

        use crate::maps::door::Door;
        sim.world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.route(), door.price)).collect::<Vec<_>>())
            .unwrap()
    }

    /// The cheapest price of Doors from the Catalogue Hall to each Zone, bought one by one, over the Doors that `allowed` lets through.
    fn door_costs(doors: &[(Option<(ZoneId, ZoneId)>, Option<u64>)], allowed: impl Fn((ZoneId, ZoneId)) -> bool) -> std::collections::HashMap<ZoneId, u64> {
        let mut cost = std::collections::HashMap::from([(zones::CATALOGUE_HALL, 0u64)]);
        for _ in 0..20 {
            for &(joins, price) in doors {
                let (Some((a, b)), Some(price)) = (joins, price) else { continue };
                if !allowed((a, b)) {
                    continue;
                }
                for (from, to) in [(a, b), (b, a)] {
                    let Some(&here) = cost.get(&from) else { continue };
                    let best = cost.entry(to).or_insert(u64::MAX);
                    *best = (*best).min(here + price);
                }
            }
            for &(a, b) in archive().fixed_joins {
                let (ca, cb) = (cost.get(&a).copied(), cost.get(&b).copied());
                if let (Some(ca), None) = (ca, cb) {
                    cost.insert(b, ca);
                }
                if let (None, Some(cb)) = (ca, cb) {
                    cost.insert(a, cb);
                }
            }
        }
        cost
    }

    fn is_a_gate((a, b): (ZoneId, ZoneId)) -> bool {
        gate_joins().iter().any(|&(x, y)| (x, y) == (a, b) || (x, y) == (b, a))
    }

    /// 15 Doors: 14 bought (G0, D1 to D6, D8 to D10, GA to GD) and the Power Door PD. The Power costs 3000 by the east route (D1, D4 and D8)
    /// with no Range on the way, and no Range makes it any cheaper.
    #[test]
    fn archive_power_costs_3000_by_the_east_route_with_no_range() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let doors = doors(&mut sim);
        assert_eq!(doors.len(), 15);
        assert_eq!(doors.iter().filter(|(_, price)| price.is_none()).count(), 1, "one Power Door");
        let prices = |wanted: &[(ZoneId, ZoneId)]| -> u64 {
            wanted
                .iter()
                .map(|&(a, b)| doors.iter().find(|(joins, _)| matches!(joins, Some((x, y)) if (*x, *y) == (a, b) || (*x, *y) == (b, a))).and_then(|d| d.1).unwrap())
                .sum()
        };
        assert_eq!(prices(&[(zones::CATALOGUE_HALL, zones::LECTURE_THEATRE), (zones::LECTURE_THEATRE, zones::BINDERY), (zones::BINDERY, zones::PUMP_ROOM)]), 3000);
        assert_eq!(door_costs(&doors, |joins| !is_a_gate(joins))[&zones::PUMP_ROOM], 3000, "the east route has no Range on it");
        assert_eq!(door_costs(&doors, |_| true)[&zones::PUMP_ROOM], 3000, "no Range is a cheaper way to the Power");
    }

    /// Pack-a-Punch costs 4000: the Power route and D9, with the Power Door PD opening on the Power.
    #[test]
    fn archive_pack_a_punch_costs_4000_and_pd_opens_on_the_power() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let doors = doors(&mut sim);
        let costs = door_costs(&doors, |_| true);
        assert_eq!(costs[&zones::FLOODED_CELLAR], 4000, "D1, D4, D8 and D9");
        let power_door = doors.iter().find(|(_, price)| price.is_none()).unwrap().0.unwrap();
        assert_eq!(power_door, (zones::FLOODED_CELLAR, zones::STRONG_ROOM), "the Power Door leads from the Flooded Cellar into the Strong Room");
        assert_eq!(crate::weapons::pack_a_punch::machine_at(MapId::Archive), at(4.0, CELLAR, 21.0));
        let zone = crate::enemies::nav::zone_at(MapId::Archive, crate::weapons::pack_a_punch::machine_at(MapId::Archive) + Vec3::Y * 0.1);
        assert_eq!(zone, Some(zones::STRONG_ROOM));
        let switch = crate::maps::power::switch_spot(MapId::Archive).expect("the Archive has a Power Switch").0;
        assert_eq!(crate::enemies::nav::zone_at(MapId::Archive, switch), Some(zones::PUMP_ROOM));
    }

    /// The Power Switch and Pack-a-Punch are reachable with every Range gate unbought: by the Doors that aren't Range gates (and the
    /// Power Door, once the Power is on) and the fixed joins alone.
    #[test]
    fn archive_power_and_pack_a_punch_are_reachable_with_every_range_gate_unbought() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let doors = doors(&mut sim);
        let mut seen = std::collections::HashSet::from([zones::CATALOGUE_HALL]);
        loop {
            let before = seen.len();
            for &(joins, _) in &doors {
                let Some((a, b)) = joins else { continue };
                if is_a_gate((a, b)) {
                    continue;
                }
                if seen.contains(&a) || seen.contains(&b) {
                    seen.insert(a);
                    seen.insert(b);
                }
            }
            for &(a, b) in archive().fixed_joins {
                if seen.contains(&a) || seen.contains(&b) {
                    seen.insert(a);
                    seen.insert(b);
                }
            }
            if seen.len() == before {
                break;
            }
        }
        assert!(seen.contains(&zones::PUMP_ROOM), "the Power Switch's Pump Room");
        assert!(seen.contains(&zones::STRONG_ROOM), "Pack-a-Punch's Strong Room");
        // And by nav, with every Door but the Range gates bought.
        let graph = NavGraph::new(MapId::Archive);
        let yes = |_: crate::maps::map::BarrierId| true;
        let bought: Vec<(ZoneId, ZoneId)> = doors.iter().filter_map(|&(joins, _)| joins).filter(|&joins| !is_a_gate(joins)).collect();
        let state = crate::enemies::nav::NavState::new(&bought, &yes);
        let start = graph.nearest(archive().seat_start(0));
        for (what, at) in [("the Power Switch", crate::maps::power::switch_spot(MapId::Archive).unwrap().0), ("Pack-a-Punch", crate::weapons::pack_a_punch::machine_at(MapId::Archive))] {
            let near = graph.nearest(Vec3::new(at.x, CELLAR, at.z) + Vec3::Y * 0.1);
            assert!(graph.plan(near, start, state).is_some(), "{what} is cut off with every Range gate unbought");
        }
    }

    #[test]
    fn archive_pool_is_shallow_everywhere() {
        use crate::maps::water::{TideLevel, Wading, water_at};
        let layout = archive();
        assert_eq!(layout.water.len(), 1, "one Still Pool");
        let pool = layout.water[0];
        assert_eq!((pool.zone, pool.bed, pool.level), (zones::FLOODED_CELLAR, 0.0, Level::Still(0.5)));
        assert!(pool.depth(layout.canals(), TideLevel::Low) < crate::tuning::DEEP_WATER_DEPTH);
        for i in 0..=20 {
            for j in 0..=10 {
                let at = Vec3::new(pool.min.x + (pool.max.x - pool.min.x) * i as f32 / 20.0, 0.0, pool.min.y + (pool.max.y - pool.min.y) * j as f32 / 10.0);
                let in_bounds = at.x > pool.min.x && at.x < pool.max.x && at.z > pool.min.y && at.z < pool.max.y;
                if in_bounds && !(CAUSEWAY.0.x..=CAUSEWAY.1.x).contains(&at.x) | !(CAUSEWAY.0.y..=CAUSEWAY.1.y).contains(&at.z) {
                    assert_eq!(water_at(layout, TideLevel::Low, at), Some(Wading::Shallow), "{at}");
                }
            }
        }
        for tide in [TideLevel::Low, TideLevel::Mid, TideLevel::High] {
            assert!(layout.wading.iter().all(|&(_, spot)| water_at(layout, tide, spot) == Some(Wading::Shallow)));
        }
        assert_eq!(layout.wading.len(), 4);
    }

    /// The Causeway: a 3 m wide Raised Floor 0.6 m up, with its own path nodes along it and a flight of steps to each end.
    #[test]
    fn archive_causeway_has_path_nodes_and_steps() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        let causeway = archive().raised_floors.iter().find(|raised| raised.zone == zones::FLOODED_CELLAR).expect("a Causeway");
        assert_eq!((causeway.height, causeway.max.y - causeway.min.y, causeway.max.x - causeway.min.x), (0.6, 3.0, 32.0));
        let on: Vec<&(&str, f32, f32, f32)> =
            archive().nav_nodes.iter().filter(|&&(_, x, y, z)| y == 0.6 && x >= causeway.min.x && x <= causeway.max.x && z > causeway.min.y && z < causeway.max.y).collect();
        assert!(on.len() >= 6, "{} path nodes on the Causeway", on.len());
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let heights = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<f32> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                // Along the east end's steps, from the bed to the Causeway's top.
                [17.6, 17.1, 16.65, 16.2, 15.0]
                    .into_iter()
                    .map(|x| {
                        let hit = spatial.cast_ray(Vec3::new(x, 2.0, 10.0), Dir3::NEG_Y, 3.0, true, &filter).expect("a floor");
                        ((2.0 - hit.distance) * 100.0).round() / 100.0
                    })
                    .collect()
            })
            .unwrap();
        // The bed, three treads of 0.15 and the Causeway's top.
        assert_eq!(heights, [0.0, 0.15, 0.3, 0.45, 0.6]);
    }

    /// A path node, Spawn Point, Buyable, Box Location, Barrier, lamp or chalk outline in a Range's sweep or on either mouth strip. The Range's
    /// own chain of nodes and its gate Door are the exceptions.
    fn in_a_range(at: Vec2, floor: f32) -> Option<&'static str> {
        ranges().iter().find(|r| {
            let inside = |(lo, hi): (Vec2, Vec2)| at.x > lo.x && at.x < hi.x && at.y > lo.y && at.y < hi.y;
            (floor - r.floor).abs() < 1.0 && (inside(r.sweep()) || r.mouth_strips().into_iter().any(inside))
        }).map(|r| r.name)
    }

    #[test]
    fn nothing_else_stands_in_a_range_sweep() {
        use crate::maps::map::window_spawn;
        use crate::weapons::equipment::equipment_walls;
        let layout = archive();
        let mut things: Vec<(String, Vec3)> = Vec::new();
        for barrier in MapId::Archive.barriers() {
            things.push((format!("window {}'s Spawn Point", barrier.0), window_spawn(crate::maps::map::MapId::Archive, barrier)));
            things.push((format!("window {}", barrier.0), crate::maps::map::window_centre(MapId::Archive, barrier)));
        }
        for &(zone, at) in layout.hellhound_spawns.iter().chain(layout.special_spawns).chain(layout.wading).chain(layout.vents) {
            things.push((format!("a Spawn Point in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone)), at));
        }
        for i in MapId::Archive.box_locations() {
            things.push(("a Box Location".into(), MapId::Archive.layout().box_locations[i].1));
        }
        for &(weapon, _, at, _) in layout.wall_weapons {
            things.push((format!("the {weapon:?} wall"), at));
        }
        for &(_, at, _) in crate::maps::trap::traps(MapId::Archive) {
            things.push(("a Trap".into(), at));
        }
        for at in crate::maps::trap::switch_spots(MapId::Archive) {
            things.push(("a Trap switch".into(), at));
        }
        for perk in crate::economy::perk::Perk::ALL {
            things.push((format!("{perk:?}'s machine"), perk.machine_spot(MapId::Archive).unwrap().0));
        }
        for &(wall, _, at, _) in equipment_walls(MapId::Archive) {
            things.push((format!("{wall:?}"), at));
        }
        things.push(("Pack-a-Punch".into(), crate::weapons::pack_a_punch::machine_at(MapId::Archive)));
        things.push(("the Power Switch".into(), crate::maps::power::switch_spot(MapId::Archive).unwrap().0));
        // Each gate Door, a Buyable in its grille (the Wheels' are checked against the sweeps alone: they stand in the mouth strips).
        for r in &ranges() {
            let door = r.point(r.aisle_mid(r.start), r.gate_side * (BOOKCASE.z / 2.0 + GATE_OFF));
            things.push((format!("{}'s gate Door", r.name), Vec3::new(door.x, r.floor, door.y)));
        }
        for &(zone, at) in layout.lamps {
            things.push((format!("a lamp in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone)), Vec3::new(at.x, crate::maps::map::MapId::Archive.layout().floor(zone), at.z)));
        }
        for (what, at) in &things {
            assert_eq!(in_a_range(Vec2::new(at.x, at.z), at.y), None, "{what} at {at} is in a Range's sweep or mouth strip");
        }
        // Path nodes: only a Rest edge's ends (each Range's own chain) may be there.
        let graph = NavGraph::new(MapId::Archive);
        let chain: std::collections::HashSet<usize> = graph.edges.iter().filter(|edge| matches!(edge.gate, Gate::Rest(..))).flat_map(|edge| [edge.from, edge.to]).collect();
        for (i, node) in graph.nodes.iter().enumerate() {
            if let Some(range) = in_a_range(Vec2::new(node.at.x, node.at.z), node.at.y) {
                assert!(chain.contains(&i), "path node {} at {} is in {range}'s sweep or mouth strip", node.name, node.at);
            }
        }
        // And no Prop's box is.
        for prop in layout.props {
            let (lo, hi) = (Vec2::new(prop.at.x, prop.at.z) - Vec2::new(prop.size.x, prop.size.z) / 2.0, Vec2::new(prop.at.x, prop.at.z) + Vec2::new(prop.size.x, prop.size.z) / 2.0);
            for r in &ranges() {
                let (slo, shi) = r.sweep();
                let regions = [(slo, shi), r.mouth_strips()[0], r.mouth_strips()[1]];
                if (prop.at.y - r.floor).abs() > 1.0 {
                    continue;
                }
                for (rlo, rhi) in regions {
                    let overlap = lo.x < rhi.x && rlo.x < hi.x && lo.y < rhi.y && rlo.y < hi.y;
                    assert!(!overlap, "a {:?} Prop of the {} is in {}'s sweep or mouth strip", prop.kind, crate::maps::map::MapId::Archive.layout().zone_name(prop.zone), r.name);
                }
            }
        }
        // Each Range's open Aisle at its start Rest is clear, 3 m wide, and its Bookcases fill the rest of its sweep.
        for r in &ranges() {
            assert!(r.start <= r.bookcases);
            let (alo, ahi) = r.aisle(r.start);
            let gap = if r.along_x { ahi.x - alo.x } else { ahi.y - alo.y };
            assert!((gap - AISLE).abs() < 1e-4, "{}", r.name);
            assert!((r.length() - (f32::from(r.bookcases) * BOOKCASE.x + AISLE)).abs() < 1e-4);
        }
    }

    #[test]
    fn no_archive_lamp_hangs_over_a_fixed_stack_or_in_a_sweep() {
        for &(zone, at) in archive().lamps {
            assert_eq!(in_a_range(Vec2::new(at.x, at.z), crate::maps::map::MapId::Archive.layout().floor(zone)), None, "a lamp in the {} at {at} is in a Range's sweep or mouth strip", crate::maps::map::MapId::Archive.layout().zone_name(zone));
            for stack in fixed_stacks() {
                let (lo, hi) = (Vec2::new(stack.at.x, stack.at.z) - Vec2::new(stack.size.x, stack.size.z) / 2.0, Vec2::new(stack.at.x, stack.at.z) + Vec2::new(stack.size.x, stack.size.z) / 2.0);
                let over = at.x > lo.x && at.x < hi.x && at.z > lo.y && at.z < hi.y && (stack.at.y - crate::maps::map::MapId::Archive.layout().floor(zone)).abs() < 1.0;
                assert!(!over, "a lamp in the {} at {at} hangs over a fixed stack at {}", crate::maps::map::MapId::Archive.layout().zone_name(zone), stack.at);
            }
            // Hung 0.15 m under the ceiling, or 2.5 m down in the Reading Room's 6 m.
            let (_, hi) = crate::maps::map::MapId::Archive.layout().volume(zone);
            if zone != zones::READING_ROOM && hi.y - at.y > 0.5 {
                assert!((at.y - crate::maps::map::MapId::Archive.layout().floor(zone)).rem_euclid(STOREY) > STOREY - 0.2, "a lamp in the {} at {at}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
            }
        }
        assert_eq!(archive().lamps.iter().filter(|(zone, _)| *zone == zones::READING_ROOM).map(|(_, at)| at.y).fold(0.0, f32::max), 11.5);
    }

    #[test]
    fn every_archive_range_has_a_rail_covering_its_whole_length() {
        use stacks_look::{Part, RAIL_EXTRA, RAIL_GAUGE};
        for r in &ranges() {
            let items = stacks_look::rail(r.length());
            // The strips reach from before the rail's start to after its end, and sit in the rail's gauge across the Bookcases'
            // length, well inside the sweep's width.
            let strips: Vec<_> = items.iter().filter(|item| item.part == Part::Rail).collect();
            assert_eq!(strips.len(), 2, "{}", r.name);
            for strip in strips {
                let (from, to) = (r.rail + strip.at.x - strip.size.x / 2.0, r.rail + strip.at.x + strip.size.x / 2.0);
                assert!(from <= r.rail - RAIL_EXTRA / 2.0 + 1e-4 && to >= r.rail + r.length() + RAIL_EXTRA / 2.0 - 1e-4, "{}: {from} to {to}", r.name);
                assert!(strip.at.z.abs() + strip.size.z / 2.0 < BOOKCASE.z / 2.0 && (strip.at.z.abs() - RAIL_GAUGE / 2.0).abs() < 1e-5, "{}", r.name);
            }
            // A stop block at each end, so a Bookcase never leaves it.
            let stops: Vec<f32> = items.iter().filter(|item| item.part == Part::Stop).map(|item| r.rail + item.at.x).collect();
            assert_eq!(stops, [r.rail, r.rail + r.length()], "{}", r.name);
            // The Bookcases' own rail travel is the rail's length: every Bookcase at every Rest is over the strips.
            for rest in archive().shifting[ranges().iter().position(|other| other.name == r.name).unwrap()].rests {
                for (leaf, at) in archive().shifting[ranges().iter().position(|other| other.name == r.name).unwrap()].leaves.iter().zip(rest.at) {
                    let along = if r.along_x { leaf.hinge.x + at } else { leaf.hinge.z + at };
                    assert!(along - BOOKCASE.x / 2.0 >= r.rail - 1e-4 && along + BOOKCASE.x / 2.0 <= r.rail + r.length() + 1e-4, "{} Bookcase at {along}", r.name);
                }
            }
        }
        // And each is built, at its Range's start, in the world.
        use bevy::ecs::system::RunSystemOnce;
        let mut sim = crate::enemies::zombie::headless::Sim::on(MapId::Archive, 60.0, |_| {});
        let rails: Vec<Vec3> = sim
            .world_mut()
            .run_system_once(|looks: Query<(&Name, &Transform, &Children)>, parts: Query<&Textured>| {
                looks
                    .iter()
                    .filter(|(name, _, children)| name.as_str() == "Stack look" && children.iter().any(|child| parts.get(child).is_ok_and(|p| p.material == Material::RustyMetal02)))
                    .map(|(_, transform, _)| transform.translation)
                    .collect::<Vec<_>>()
            })
            .unwrap();
        for r in &ranges() {
            let start = if r.along_x { Vec3::new(r.rail, r.floor, r.line) } else { Vec3::new(r.line, r.floor, r.rail) };
            assert!(rails.iter().any(|at| at.distance(start) < 1e-3), "{} has no rail built at {start}", r.name);
        }
        assert_eq!(rails.len(), 5);
    }

    #[test]
    fn range_gate_doors_use_the_grille() {
        use crate::maps::door::Door;
        use bevy::ecs::system::RunSystemOnce;
        // The rule: a gate of the Archive is a grille, and nothing else of it is.
        for r in &ranges() {
            assert_eq!(door_look::look(Some(MapId::Archive), true, false), door_look::DoorLook::Grille, "{}", r.name);
        }
        assert_eq!(door_look::look(Some(MapId::Archive), false, false), door_look::DoorLook::Boarded);
        // And as built: each Range's gate Door has no slab to draw but its brass bars, which are children (so they move and hide
        // with it), and it is still solid.
        let mut sim = crate::enemies::zombie::headless::Sim::on(MapId::Archive, 60.0, |_| {});
        let gates: Vec<(Option<(ZoneId, ZoneId)>, bool, usize, bool)> = sim
            .world_mut()
            .run_system_once(|doors: Query<(&Door, Has<Mesh3d>, Option<&Children>, Has<avian3d::prelude::Collider>)>, parts: Query<&Textured>| {
                doors
                    .iter()
                    .map(|(door, slab, children, solid)| {
                        let bars = children.map_or(0, |children| children.iter().filter(|&child| parts.get(child).is_ok_and(|p| p.material == Material::MetalPlate02)).count());
                        (door.gate, slab, bars, solid)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap();
        let gated: Vec<_> = gates.iter().filter(|(gate, ..)| gate.is_some()).collect();
        assert_eq!(gated.len(), 5);
        for &&(gate, slab, bars, solid) in &gated {
            assert!(ranges().iter().any(|r| Some(r.zones) == gate));
            assert!(!slab, "{gate:?} still has its boarded slab");
            assert!(bars >= 15, "{gate:?} has {bars} bars");
            assert!(solid, "{gate:?}");
        }
        // The Archive's other Doors keep their boards.
        assert!(gates.iter().filter(|(gate, ..)| gate.is_none()).all(|&(_, slab, bars, _)| slab && bars == 0));
    }

    #[test]
    fn the_fixed_stacks_are_stack_props_and_the_ranges_wear_soffit_letters() {
        use bevy::ecs::system::RunSystemOnce;
        // Every fixed stack is a Stack (none of the stack halls' Props a Shelf), a Bookcase's size, so the shared book rows fit it.
        assert!(archive().props.iter().filter(|prop| [zones::OLD_STACKS, zones::FOLIO_STACKS, zones::PERIODICAL_STACKS, zones::NEW_STACKS].contains(&prop.zone)).all(|prop| prop.kind != PropKind::Shelf));
        let stacks: Vec<_> = archive().props.iter().filter(|prop| prop.kind == PropKind::Stack).collect();
        assert_eq!(stacks.len(), fixed_stacks().len());
        assert!(stacks.iter().all(|prop| prop.size.x.min(prop.size.z) == BOOKCASE.x && prop.size.x.max(prop.size.z) == BOOKCASE.z && prop.size.y == BOOKCASE.y));
        let mut sim = crate::enemies::zombie::headless::Sim::on(MapId::Archive, 60.0, |_| {});
        let (fixed, soffits, faces) = sim
            .world_mut()
            .run_system_once(|names: Query<(&Name, &Children)>, faces: Query<&stacks_look::BookFace>| {
                let fixed = names.iter().filter(|(name, _)| name.as_str() == "Fixed stack").collect::<Vec<_>>();
                let faces = fixed.iter().map(|(_, children)| children.iter().filter(|&child| faces.get(child).is_ok()).count()).collect::<Vec<_>>();
                // A soffit's lettering is a brass mesh: both faces of the wall over every Range's opening.
                let soffits = names.iter().filter(|(name, _)| name.as_str() == "Stack look").count();
                (fixed.len(), soffits, faces)
            })
            .unwrap();
        assert_eq!(fixed, 8);
        assert!(faces.iter().all(|&n| n == 2), "each fixed stack has the two faces of the shared book rows: {faces:?}");
        // One rail and two faces of soffit lettering for each of the five Ranges.
        assert_eq!(soffits, 15);
    }

    #[test]
    fn archive_has_15_probes_covering_every_zone_volume() {
        use crate::maps::map::{ProbeSpec, probes};
        let probes = probes(MapId::Archive);
        assert_eq!(probes.len(), 15);
        let zone_probes: Vec<&ProbeSpec> = probes.iter().filter(|probe| probe.zone.is_some()).collect();
        assert_eq!(zone_probes.len(), 14);
        for &zone in archive().ids() {
            let (lo, hi) = crate::maps::map::MapId::Archive.layout().volume(zone);
            let probe = zone_probes.iter().find(|probe| probe.zone == Some(zone)).unwrap_or_else(|| panic!("no probe in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone)));
            assert!(probe.lo.cmple(lo).all() && probe.hi.cmpge(hi).all(), "the {}'s probe {:?}..{:?} doesn't cover its volume {lo}..{hi}", crate::maps::map::MapId::Archive.layout().zone_name(zone), probe.lo, probe.hi);
            // Tinted 60% of the way to its lamps' colour.
            assert_eq!(probe.colour, archive().look.probe_colour(crate::maps::map::palette(MapId::Archive, Some(zone)).light));
            assert_ne!(probe.colour, crate::maps::look::INDOOR_PROBE_COLOUR);
        }
        // The Theatre and the Well Stair are covered through their full height.
        let height = |zone: ZoneId| zone_probes.iter().find(|probe| probe.zone == Some(zone)).map(|probe| (probe.lo.y, probe.hi.y)).unwrap();
        assert!(height(zones::LECTURE_THEATRE).0 <= 4.0 && height(zones::LECTURE_THEATRE).1 >= 12.0);
        assert!(height(zones::WELL_STAIR).0 <= 0.0 && height(zones::WELL_STAIR).1 >= 8.0);
        // The extra one is the lantern's: 6 x 6 m, from the desk to the glazing, cool, at 0.6x.
        let lantern = probes.iter().find(|probe| probe.zone.is_none()).unwrap();
        assert_eq!((lantern.hi - lantern.lo).x, 6.0);
        assert_eq!((lantern.hi - lantern.lo).z, 6.0);
        assert_eq!(lantern.hi.y, 14.0);
        assert!(lantern.lo.y >= 9.0 && lantern.lo.y <= 10.0);
        assert!((lantern.brightness - crate::tuning::INDOOR_PROBE_BRIGHTNESS * 0.6).abs() < 1e-3);
        assert_eq!(lantern.colour, Color::srgb(0.72, 0.8, 0.95));
        // Nothing else has one but the indoor Zones.
        assert_eq!(crate::maps::map::probes(MapId::Greybox).len(), MapId::Greybox.layout().ids().iter().filter(|&&zone| MapId::Greybox.layout().indoor(zone)).count());
    }

    #[test]
    fn archive_box_starts_two_doors_out() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let doors = doors(&mut sim);
        let first = MapId::Archive.box_locations().next().unwrap();
        let zone = MapId::Archive.layout().box_locations[first].0;
        // Breadth first from the Catalogue Hall, one Door a step (the archway costs none).
        let mut hops = std::collections::HashMap::from([(zones::CATALOGUE_HALL, 0u32)]);
        for step in 0..8 {
            for &(joins, _) in &doors {
                let Some((a, b)) = joins else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    if hops.get(&from) == Some(&step) && !hops.contains_key(&to) {
                        hops.insert(to, step + 1);
                    }
                }
            }
        }
        assert_eq!(zone, zones::MAP_ROOM);
        assert_eq!(hops[&zone], 2, "the Box starts in the Map Room, two Doors out");
        // G0 and D2.
        assert_eq!(door_costs(&doors, |_| true)[&zone], 1750);
    }

    #[test]
    fn archive_counts_28_barriers_17_hellhound_spawns_and_four_special_zones() {
        assert_eq!(MapId::Archive.barriers().count(), 28);
        assert!(archive().risers.is_empty());
        assert_eq!(archive().wading.len(), 4);
        assert_eq!(archive().vents.len(), 4);
        assert_eq!(archive().hellhound_spawns.len(), 17);
        for &zone in archive().ids() {
            let want = if matches!(zone, zones::READING_ROOM | zones::FLOODED_CELLAR | zones::UNDERCROFT) { 2 } else { 1 };
            assert_eq!(archive().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), want, "{}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
        let specials: Vec<ZoneId> = archive().special_spawns.iter().map(|&(zone, _)| zone).collect();
        assert_eq!(specials, [zones::READING_ROOM, zones::BINDERY, zones::FLOODED_CELLAR, zones::UNDERCROFT]);
        let boxes: Vec<ZoneId> = MapId::Archive.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(boxes, [zones::MAP_ROOM, zones::READING_ROOM, zones::PERIODICAL_STACKS, zones::BINDERY, zones::UNDERCROFT, zones::FLOODED_CELLAR]);
        assert_eq!(archive().lamps.len(), 88);
        // Every window is in its own Zone's walls, 2 each but the Reading Room's 3 and the Well Stair's 1.
        for &zone in archive().ids() {
            let want = match zone {
                zones::READING_ROOM => 3,
                zones::WELL_STAIR => 1,
                _ => 2,
            };
            let got = MapId::Archive.barriers().filter(|b| crate::maps::map::MapId::Archive.layout().windows[b.0 as usize].0 == zone).count();
            assert_eq!(got, want, "{}", crate::maps::map::MapId::Archive.layout().zone_name(zone));
        }
        assert_eq!(MapId::Archive.barriers().count(), 28);
    }

    /// The Archive's five Ranges are 38 Wheels' worth of Aisles (4 + 3 + 2 + 3 + 2 Bookcases, plus one Aisle each), each Rest with its own
    /// chain of nodes (mouth, Aisle, mouth), the mouth nodes 0.6 m outside the footprint, and one gate Door each in the grille on the high side.
    #[test]
    fn archive_five_ranges_each_with_a_chain_for_every_rest_and_a_gate_door() {
        let bookcases: Vec<u8> = ranges().iter().map(|r| r.bookcases).collect();
        assert_eq!(bookcases, [4, 3, 2, 3, 2]);
        assert_eq!(ranges().iter().map(|r| usize::from(r.bookcases) + 1).sum::<usize>() * 2, 38);
        assert_eq!(archive().shifting.iter().map(|piece| piece.wheels().len()).sum::<usize>(), 38);
        assert_eq!(ranges().iter().map(|r| r.start).collect::<Vec<_>>(), [2, 0, 0, 3, 2], "the start Rests");
        let graph = NavGraph::new(MapId::Archive);
        let spot = |r: &Range, rest: u8, across: f32| {
            let want = r.point(r.aisle_mid(rest), across);
            let n = node_at(&graph, want, r.floor);
            let got = graph.nodes[n].at;
            assert!(Vec2::new(got.x, got.z).distance(want) < 0.01, "{} has no node at {want} for Rest {rest}, the nearest is {got}", r.name);
            assert_eq!(got.y, r.floor);
            n
        };
        for (k, r) in ranges().iter().enumerate() {
            let piece = &archive().shifting[k];
            assert_eq!((piece.rests.len(), piece.leaves.len(), piece.start, piece.door), (usize::from(r.bookcases) + 1, usize::from(r.bookcases), r.start, Some(r.zones)));
            for rest in 0..=r.bookcases {
                for across in [-(BOOKCASE.z / 2.0 + MOUTH), 0.0, BOOKCASE.z / 2.0 + MOUTH] {
                    spot(r, rest, across);
                }
                // Every Rest's joins are the Range's Zone pair.
                assert_eq!(piece.rests[usize::from(rest)].joins, [r.zones]);
            }
            // The gate's Door edges are the Range's, and none is the Aisle's own.
            let doors: Vec<_> = graph.edges.iter().filter(|e| e.gate == Gate::Door(r.zones.0, r.zones.1)).collect();
            assert!(!doors.is_empty(), "{}'s gate has no edge", r.name);
        }
    }

    /// Every Aisle's two chain edges (mouth to Aisle, Aisle to mouth) are gated by their own Rest of their own Range, and nothing else is.
    #[test]
    fn every_aisle_edge_is_gated_by_its_own_rest() {
        let graph = NavGraph::new(MapId::Archive);
        let mut gated = 0;
        for (k, r) in ranges().iter().enumerate() {
            for rest in 0..=r.bookcases {
                let want = r.point(r.aisle_mid(rest), 0.0);
                let ai = node_at(&graph, want, r.floor);
                let at_aisle: Vec<_> = graph.edges.iter().filter(|e| e.from == ai || e.to == ai).collect();
                assert_eq!(at_aisle.len(), 2, "{} Rest {rest}: the Aisle node has just its two mouths", r.name);
                for edge in at_aisle {
                    assert_eq!(edge.gate, Gate::Rest(crate::maps::shifting::PieceId(k as u8), rest), "{} Rest {rest}", r.name);
                    gated += 1;
                }
            }
        }
        assert_eq!(gated, 2 * 19, "an Aisle edge at each of the 19 Rests' two mouths");
        // And every Rest gate in the graph is one of them.
        assert_eq!(graph.edges.iter().filter(|e| matches!(e.gate, Gate::Rest(..))).count(), gated);
    }

    /// No path node stands in a Range's sweep on its floor unless a Rest edge ends at it (an Aisle's, there only while the Range stands at it).
    #[test]
    fn only_aisle_nodes_are_inside_a_ranges_sweep() {
        let graph = NavGraph::new(MapId::Archive);
        let aisle: std::collections::HashSet<usize> = graph.edges.iter().filter(|edge| matches!(edge.gate, Gate::Rest(..))).flat_map(|edge| [edge.from, edge.to]).collect();
        let ranges = ranges();
        let mut inside_aisles = 0;
        for (i, node) in graph.nodes.iter().enumerate() {
            for other in &ranges {
                let (lo, hi) = other.sweep();
                let inside = node.at.x > lo.x && node.at.x < hi.x && node.at.z > lo.y && node.at.z < hi.y;
                if inside && (node.at.y - other.floor).abs() < 1.0 {
                    assert!(aisle.contains(&i), "{} at {} is in {}'s sweep without a Rest edge", node.name, node.at, other.name);
                    inside_aisles += 1;
                }
            }
        }
        assert!(inside_aisles > 0, "the Aisles have no nodes");
    }

    /// All of the 720 Rest combinations of the five Ranges, with every Door bought: every Zone is reachable from the start, by the nav graph
    /// (every node bar the Aisle that is shut, and the vents and pens' outsides) and by the Zone joins alone.
    #[test]
    fn every_rest_combination_keeps_every_archive_zone_reachable() {
        let graph = NavGraph::new(MapId::Archive);
        let zones = archive().ids();
        let doors: Vec<(ZoneId, ZoneId)> = zones.iter().flat_map(|&a| zones.iter().map(move |&b| (a, b))).collect();
        let yes = |_: crate::maps::map::BarrierId| true;
        let start = graph.nearest(archive().seat_start(0));
        let mut combos = 0;
        let plain = plain_door_joins();
        for rests in rest_combinations() {
            combos += 1;
            let state = crate::enemies::nav::NavState::new(&doors, &yes).with_rests(&rests);
            for (to, node) in graph.nodes.iter().enumerate() {
                if node.zone.is_none() || node.vent {
                    continue;
                }
                // An Aisle node is only there while its Range stands at it: every edge it has is a Rest edge of another Rest.
                let touching: Vec<_> = graph.edges.iter().filter(|e| e.from == to || e.to == to).collect();
                let shut = !touching.is_empty() && touching.iter().all(|e| matches!(e.gate, Gate::Rest(piece, rest) if rests[usize::from(piece.0)] != Some(rest)));
                let reached = graph.plan(to, start, state).is_some();
                assert_eq!(reached, !shut, "{} with Rests {rests:?}", node.name);
            }
            // By joins: each Range's Rest joins its Zone pair, so the Zones are one connected whole (the Doors' joins plus the fixed ones).
            let mut seen = std::collections::HashSet::from([zones::CATALOGUE_HALL]);
            let mut joins: Vec<(ZoneId, ZoneId)> = archive().fixed_joins.to_vec();
            joins.extend(archive().shifting.iter().enumerate().flat_map(|(k, piece)| piece.open_joins(rests[k], true).iter().copied()));
            joins.extend(plain.iter().copied());
            loop {
                let before = seen.len();
                for &(a, b) in &joins {
                    if seen.contains(&a) || seen.contains(&b) {
                        seen.insert(a);
                        seen.insert(b);
                    }
                }
                if seen.len() == before {
                    break;
                }
            }
            assert_eq!(seen.len(), zones.len(), "joins with Rests {rests:?}: {:?}", zones.iter().filter(|z| !seen.contains(z)).collect::<Vec<_>>());
        }
        assert_eq!(combos, 5 * 4 * 3 * 4 * 3);
    }

    /// Every combination of the five Ranges' Rests, 5 x 4 x 3 x 4 x 3 of them.
    fn rest_combinations() -> Vec<Vec<Option<u8>>> {
        let mut all: Vec<Vec<Option<u8>>> = vec![vec![]];
        for r in &ranges() {
            all = all.into_iter().flat_map(|so_far| (0..=r.bookcases).map(move |rest| so_far.iter().copied().chain([Some(rest)]).collect::<Vec<_>>())).collect();
        }
        all
    }

    /// The plain Doors' joins (the gates guard the Ranges' own, which come from the Rests).
    fn plain_door_joins() -> Vec<(ZoneId, ZoneId)> {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        sim.world_mut().run_system_once(|doors: Query<&Door>| doors.iter().filter_map(|door| door.joins).collect::<Vec<_>>()).unwrap()
    }

    /// The Power Switch and Pack-a-Punch are reachable at every Rest combination: with every Door bought, and with only the Doors that are
    /// not Range gates, since the east route has no Range on it.
    #[test]
    fn power_and_pack_a_punch_are_reachable_at_every_rest_combination() {
        use crate::enemies::zombie::headless::Sim;
        let graph = NavGraph::new(MapId::Archive);
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let doors = doors(&mut sim);
        let all: Vec<(ZoneId, ZoneId)> = doors.iter().filter_map(|&(joins, _)| joins).collect();
        let bought: Vec<(ZoneId, ZoneId)> = all.iter().copied().filter(|&joins| !is_a_gate(joins)).collect();
        let yes = |_: crate::maps::map::BarrierId| true;
        let start = graph.nearest(archive().seat_start(0));
        let spots = [("the Power Switch", crate::maps::power::switch_spot(MapId::Archive).unwrap().0), ("Pack-a-Punch", crate::weapons::pack_a_punch::machine_at(MapId::Archive))];
        let mut checked = 0;
        for rests in rest_combinations() {
            for open in [&all, &bought] {
                let state = crate::enemies::nav::NavState::new(open, &yes).with_rests(&rests);
                for (what, at) in spots {
                    let near = graph.nearest(Vec3::new(at.x, CELLAR, at.z) + Vec3::Y * 0.1);
                    assert!(graph.plan(near, start, state).is_some(), "{what} is cut off with Rests {rests:?}");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 720 * 2 * 2);
    }

    /// Every Wheel stands on its Range's mouth strip in front of its Aisle's middle, on the floor of its own Zone, facing away from the Range
    /// and clear of every sweep; two for every Aisle, one at each mouth.
    #[test]
    fn every_wheel_stands_in_a_mouth_strip_in_front_of_its_aisle() {
        for (k, r) in ranges().iter().enumerate() {
            for wheel in archive().shifting[k].wheels() {
                let high = wheel.facing.dot(if r.along_x { Vec2::Y } else { Vec2::X }) > 0.0;
                assert_eq!(wheel.zone, if high { r.zones.1 } else { r.zones.0 });
                assert_eq!(wheel.at.y, r.floor);
                let want = r.point(r.aisle_mid(wheel.rest), (if high { 1.0 } else { -1.0 }) * (BOOKCASE.z / 2.0 + WHEEL_OFF));
                assert!(Vec2::new(wheel.at.x, wheel.at.z).distance(want) < 1e-4, "{} Rest {}", r.name, wheel.rest);
                assert!((wheel.facing.length() - 1.0).abs() < 1e-5);
                assert_eq!(crate::enemies::nav::zone_at(MapId::Archive, wheel.at + Vec3::Y * 0.1), Some(wheel.zone), "{} Rest {} stands in its Zone", r.name, wheel.rest);
                for other in &ranges() {
                    let (lo, hi) = other.sweep();
                    assert!(!(wheel.at.x > lo.x && wheel.at.x < hi.x && wheel.at.z > lo.y && wheel.at.z < hi.y && (wheel.at.y - other.floor).abs() < 1.0), "{} is in {}'s sweep", r.name, other.name);
                }
            }
        }
    }

    /// Every spawn point stands on a floor, and every Zone's two ends of a Door are on its floor.
    #[test]
    fn archive_spawn_points_stand_on_a_floor() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let bad: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                let layout = MapId::Archive.layout();
                let mut spots: Vec<(String, Vec3)> = MapId::Archive.barriers().map(|b| (format!("window {}", b.0), crate::maps::map::window_spawn(MapId::Archive, b))).collect();
                spots.extend(layout.hellhound_spawns.iter().chain(layout.special_spawns).chain(layout.wading).map(|&(zone, at)| (format!("a spawn point in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone)), at)));
                spots.extend(layout.vents.iter().map(|&(zone, at)| (format!("a vent's floor in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone)), at)));
                spots
                    .into_iter()
                    .filter_map(|(what, spawn)| {
                        let hit = spatial.cast_ray(spawn + Vec3::Y * 0.5, Dir3::NEG_Y, 1.0, true, &filter);
                        let floor = hit.map(|hit| spawn.y + 0.5 - hit.distance);
                        floor.is_none_or(|floor| (floor - spawn.y).abs() > 0.05).then(|| format!("{what} at {spawn}: floor {floor:?}"))
                    })
                    .collect()
            })
            .unwrap();
        assert!(bad.is_empty(), "{bad:#?}");
    }

    // ---------------------------------------------------------------- Infills (#536)

    /// How far the rectangle `min..max` is from `at` on the plan.
    fn gap(min: Vec2, max: Vec2, at: Vec2) -> f32 {
        (min - at).max(at - max).max(Vec2::ZERO).length()
    }

    /// How far the rectangle `min..max` is from the segment `a`..`b`.
    fn gap_to_segment(min: Vec2, max: Vec2, a: Vec2, b: Vec2) -> f32 {
        let steps = ((b - a).length() / 0.05).ceil().max(1.0) as u32;
        (0..=steps).map(|k| gap(min, max, a.lerp(b, k as f32 / steps as f32))).fold(f32::MAX, f32::min)
    }

    /// Whether two rectangles on the plan overlap, or touch within `margin`.
    fn near((alo, ahi): (Vec2, Vec2), (blo, bhi): (Vec2, Vec2), margin: f32) -> bool {
        alo.x < bhi.x + margin && blo.x < ahi.x + margin && alo.y < bhi.y + margin && blo.y < ahi.y + margin
    }

    /// A Range's gate corridor: the grille's face along the whole rail, a metre beyond it, and the mouth strip on the same side, where the
    /// Door and the Wheels' corridor stand.
    fn gate_corridor(r: &Range) -> (Vec2, Vec2) {
        let (face, plane) = (r.gate_side * BOOKCASE.z / 2.0, r.gate_side * (BOOKCASE.z / 2.0 + GATE_OFF));
        let beyond = if r.gate_side > 0.0 { plane + 1.0 } else { plane - 1.0 };
        r.rect((r.rail - MOUTH, r.rail + r.length() + MOUTH), (face.min(beyond), face.max(beyond)))
    }

    /// No Archive Infill stands in a Range's sweep, under its soffit (the wall over its opening, along the whole rail), on either mouth strip
    /// or in its gate's corridor: a Bookcase rolls over none of them and no Wheel or Door is crowded.
    #[test]
    fn no_archive_infill_in_a_sweep_soffit_or_mouth_strip() {
        let mut bad = Vec::new();
        for infill in archive().infills {
            let what = format!("the Infill at {}..{} in {}", infill.min, infill.max, crate::maps::map::MapId::Archive.layout().zone_name(infill.zone));
            for r in ranges().iter().filter(|r| (r.floor - crate::maps::map::MapId::Archive.layout().floor(infill.zone)).abs() < 1.0) {
                let (sweep, strips, gate) = (r.sweep(), r.mouth_strips(), gate_corridor(r));
                // The soffit is the wall over the sweep's whole run, the Range's line down the middle of it.
                let soffit = r.rect((r.rail, r.rail + r.length()), (-stacks_look::WALL_FACE, stacks_look::WALL_FACE));
                for (name, region) in [("sweep", sweep), ("soffit", soffit), ("mouth strip", strips[0]), ("mouth strip", strips[1]), ("gate corridor", gate)] {
                    if near((infill.min, infill.max), region, 0.0) {
                        bad.push(format!("{what} is in {}'s {name}", r.name));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// The book-lift core is a quarter Infill in each Zone it crosses, 3 m or more from every Range's sweep on its level (RA and RC 4.7 m,
    /// RB and RD 3.8 m), and it crosses the Stacks level's four halls and the cellar's Flooded Cellar, Undercroft and Strong Room.
    #[test]
    fn the_book_lift_core_is_3_m_from_every_sweep() {
        let core: Vec<&Infill> = archive().infills.iter().filter(|infill| is_core(infill)).collect();
        let mut zones: Vec<ZoneId> = core.iter().map(|infill| infill.zone).collect();
        zones.sort_by_key(|&zone| crate::maps::map::MapId::Archive.layout().zone_name(zone));
        let mut wanted = vec![zones::OLD_STACKS, zones::FOLIO_STACKS, zones::PERIODICAL_STACKS, zones::NEW_STACKS, zones::FLOODED_CELLAR, zones::UNDERCROFT, zones::STRONG_ROOM];
        wanted.sort_by_key(|&zone| crate::maps::map::MapId::Archive.layout().zone_name(zone));
        assert_eq!(zones, wanted, "the core's quarters");
        for infill in core {
            for r in ranges().iter().filter(|r| (r.floor - crate::maps::map::MapId::Archive.layout().floor(infill.zone)).abs() < 1.0) {
                let (lo, hi) = r.sweep();
                let apart = (lo - infill.max).max(infill.min - hi).max(Vec2::ZERO).length();
                assert!(apart >= 3.0, "the core in {} is {apart:.2} m from {}'s sweep", crate::maps::map::MapId::Archive.layout().zone_name(infill.zone), r.name);
            }
        }
        // The Stacks level's four quarters meet at the middle of the core: each holds one quadrant of the 6 x 6 m shaft.
        let quarter_area: f32 = archive().infills.iter().filter(|i| is_core(i) && crate::maps::map::MapId::Archive.layout().floor(i.zone) == STACKS).map(|i| (i.max - i.min).element_product()).sum();
        assert_eq!(quarter_area, 36.0, "the four quarters fill the shaft");
    }

    /// A Training loop's lane: each leg's centreline, per Zone, that must keep 3 m clear (1.5 m either side). The Catalogue banks, the Issue Desk and the
    /// Undercroft's columns are ringed 1.5 m off (a lane 3 m wide round each), the Tiers run down both aisles, across the dais and along the crossover,
    /// the Causeway out and back through the water, the Stack Ring through each hall's lanes between the Ranges' mouths, and the Grand loop's legs the
    /// others don't cover.
    const LANE: f32 = 1.5;

    fn ring(centre: Vec2, size: Vec2, off: f32) -> Vec<Vec2> {
        let h = size / 2.0 + Vec2::splat(off);
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|(sx, sz)| centre + h * Vec2::new(sx, sz)).to_vec()
    }

    fn training_loops() -> Vec<(&'static str, ZoneId, Vec<Vec2>)> {
        let pts = |list: &[(f32, f32)]| list.iter().map(|&(x, z)| Vec2::new(x, z)).collect::<Vec<_>>();
        vec![
            ("the west Catalogue bank", zones::CATALOGUE_HALL, ring(v(-12.5, 6.5), v(8.0, 1.2), LANE)),
            ("the east Catalogue bank", zones::CATALOGUE_HALL, ring(v(12.5, 6.5), v(8.0, 1.2), LANE)),
            ("the Issue Desk", zones::READING_ROOM, ring(v(0.0, 24.0), v(6.0, 6.0), LANE)),
            ("the Tiers", zones::LECTURE_THEATRE, pts(&[(21.5, 2.0), (34.5, 2.0), (34.5, 19.5), (21.5, 19.5), (21.5, 2.0)])),
            ("the Columns (west)", zones::UNDERCROFT, ring(v(-15.0, 28.5), v(0.6, 0.6), 2.5)),
            ("the Columns (middle)", zones::UNDERCROFT, ring(v(-10.0, 28.5), v(0.6, 0.6), 2.5)),
            ("the Columns (east)", zones::UNDERCROFT, ring(v(-5.0, 28.5), v(0.6, 0.6), 2.5)),
            ("the Causeway", zones::FLOODED_CELLAR, pts(&[(-16.0, 10.0), (16.0, 10.0), (16.0, 6.7), (-16.0, 6.7), (-16.0, 10.0)])),
            ("the Stack Ring (Old Stacks)", zones::OLD_STACKS, pts(&[(-3.1, 10.5), (-4.8, 10.5), (-4.8, 15.4), (-9.2, 15.4), (-9.2, 16.9)])),
            ("the Stack Ring (Folio Stacks)", zones::FOLIO_STACKS, pts(&[(-9.2, 23.1), (-9.2, 25.6), (-4.8, 25.6), (-4.8, 28.3), (-3.1, 28.3)])),
            ("the Stack Ring (Periodical Stacks)", zones::PERIODICAL_STACKS, pts(&[(3.1, 28.3), (5.75, 28.3), (5.75, 25.6), (12.8, 25.6), (12.8, 23.1)])),
            ("the Stack Ring (New Stacks)", zones::NEW_STACKS, pts(&[(12.8, 16.9), (12.8, 15.4), (5.75, 15.4), (5.75, 10.5), (3.1, 10.5)])),
            ("the Grand loop (Bindery)", zones::BINDERY, pts(&[(26.0, 25.5), (26.0, 29.5), (21.8, 30.0)])),
            ("the Grand loop (Map Room)", zones::MAP_ROOM, pts(&[(-35.0, 31.2), (-31.0, 31.2), (-31.0, 24.0), (-21.8, 24.0)])),
        ]
    }

    /// No Training loop in #513's table is narrowed below 3 m by an Infill: each stays 1.5 m from every lane's centreline in its Zone.
    #[test]
    fn no_archive_infill_narrows_a_training_loop_below_3_m() {
        let mut bad = Vec::new();
        for (name, zone, lane) in training_loops() {
            for infill in archive().infills.iter().filter(|infill| infill.zone == zone) {
                for leg in lane.windows(2) {
                    let apart = gap_to_segment(infill.min, infill.max, leg[0], leg[1]);
                    if apart < LANE - 1e-4 {
                        bad.push(format!("the Infill at {}..{} is {apart:.2} m from {name}'s lane", infill.min, infill.max));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    // ---------------------------------------------------------------- Props (#540)

    /// A Prop's footprint on the plan.
    fn footprint_of(prop: &Prop) -> (Vec2, Vec2) {
        let half = Vec2::new(prop.size.x, prop.size.z) / 2.0;
        let at = Vec2::new(prop.at.x, prop.at.z);
        (at - half, at + half)
    }

    /// No Archive Prop stands in a Range's sweep, under its soffit (the wall over the sweep's whole run), on either mouth strip or in its gate's
    /// corridor: a Bookcase rolls over none of them, and no Wheel or Door is crowded. (A Range only reaches the Props on its own floor.)
    #[test]
    fn no_archive_prop_in_a_sweep_soffit_or_mouth_strip() {
        let mut bad = Vec::new();
        for prop in archive().props {
            let what = format!("the {:?} at {} in {}", prop.kind, prop.at, crate::maps::map::MapId::Archive.layout().zone_name(prop.zone));
            for r in ranges().iter().filter(|r| (r.floor - prop.at.y).abs() < 1.0) {
                let (sweep, strips, gate) = (r.sweep(), r.mouth_strips(), gate_corridor(r));
                let soffit = r.rect((r.rail, r.rail + r.length()), (-stacks_look::WALL_FACE, stacks_look::WALL_FACE));
                for (name, region) in [("sweep", sweep), ("soffit", soffit), ("mouth strip", strips[0]), ("mouth strip", strips[1]), ("gate corridor", gate)] {
                    if near(footprint_of(prop), region, 0.0) {
                        bad.push(format!("{what} is in {}'s {name}", r.name));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// No Prop narrows a Training loop below 3 m: each stays 1.5 m from every lane's centreline in its Zone (the loop's own centre is 1.5 m inside).
    #[test]
    fn no_archive_prop_narrows_a_training_loop_below_3_m() {
        let mut bad = Vec::new();
        for (name, zone, lane) in training_loops() {
            for prop in archive().props.iter().filter(|prop| prop.zone == zone) {
                let (min, max) = footprint_of(prop);
                for leg in lane.windows(2) {
                    let apart = gap_to_segment(min, max, leg[0], leg[1]);
                    if apart < LANE - 1e-4 {
                        bad.push(format!("the {:?} at {} is {apart:.2} m from {name}'s lane", prop.kind, prop.at));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Every reading-level Prop stands on its Zone's floor, wholly inside its Zone and under its ceiling, and turns its model a half turn at most.
    #[test]
    fn every_reading_level_prop_stands_on_its_zones_floor_inside_its_zone() {
        for prop in reading_props() {
            let (lo, hi) = crate::maps::map::MapId::Archive.layout().volume(prop.zone);
            assert!(prop.at.y == crate::maps::map::MapId::Archive.layout().floor(prop.zone) || archive().raised_floors.iter().any(|r| r.zone == prop.zone && (r.height - prop.at.y).abs() < 1e-3), "the {:?} at {}", prop.kind, prop.at);
            let (min, max) = footprint_of(prop);
            assert!(min.x >= lo.x && max.x <= hi.x && min.y >= lo.z && max.y <= hi.z, "the {:?} at {} sticks out of {}", prop.kind, prop.at, crate::maps::map::MapId::Archive.layout().zone_name(prop.zone));
            assert!(prop.at.y + prop.size.y < hi.y, "the {:?} at {} reaches the ceiling", prop.kind, prop.at);
            assert!(prop.turn == 0 || prop.turn == 2, "the {:?} at {}: only half turns face a wall", prop.kind, prop.at);
            // Ladders only stand against a wall (a Zone's edge), never in the open.
            if prop.kind == PropKind::Ladder {
                let against = (min.x - lo.x).min(hi.x - max.x).min(min.y - lo.z).min(hi.z - max.y);
                assert!(against < 0.1, "the Ladder at {} is {against:.2} m from every wall", prop.at);
            }
        }
    }

    // ---------------------------------------------------------------- Props (#541)

    /// Every stacks-level and cellar Prop stands on a floor (its Zone's, the cellar's bed, or the top of the Prop under it: the bucket on its
    /// crate), wholly inside its Zone and under its ceiling, and faces the room by half turns. A Ladder leans on a wall or on a fixed stack's
    /// outer face, never on a Bookcase.
    #[test]
    fn every_stacks_and_cellar_prop_stands_on_a_floor_inside_its_zone_and_ladders_lean_on_walls_or_fixed_stacks() {
        for prop in stacks_props() {
            let (lo, hi) = crate::maps::map::MapId::Archive.layout().volume(prop.zone);
            let (min, max) = footprint_of(prop);
            let floor = if prop.zone == zones::FLOODED_CELLAR { 0.0 } else { crate::maps::map::MapId::Archive.layout().floor(prop.zone) };
            let under = stacks_props().iter().find(|other| other.zone == prop.zone && other.at.y < prop.at.y && footprint_of(other).0.x <= min.x + 1e-3 && footprint_of(other).1.x >= max.x - 1e-3 && footprint_of(other).0.y <= min.y + 1e-3 && footprint_of(other).1.y >= max.y - 1e-3);
            match under {
                Some(under) => assert!((under.at.y + under.size.y - prop.at.y).abs() < 1e-3, "the {:?} at {} floats over its support", prop.kind, prop.at),
                None => assert!((prop.at.y - floor).abs() < 1e-3, "the {:?} at {} is not on the floor {floor}", prop.kind, prop.at),
            }
            assert!(min.x >= lo.x && max.x <= hi.x && min.y >= lo.z && max.y <= hi.z, "the {:?} at {} sticks out of {}", prop.kind, prop.at, crate::maps::map::MapId::Archive.layout().zone_name(prop.zone));
            assert!(prop.at.y + prop.size.y < hi.y, "the {:?} at {} reaches the ceiling", prop.kind, prop.at);
            assert!(prop.turn == 0 || prop.turn == 2, "the {:?} at {}: only half turns face a wall", prop.kind, prop.at);
            if prop.kind == PropKind::Ladder {
                let wall = (min.x - lo.x).min(hi.x - max.x).min(min.y - lo.z).min(hi.z - max.y);
                let stack = fixed_stacks().iter().filter(|stack| stack.zone == prop.zone).map(|stack| {
                    let (smin, smax) = footprint_of(stack);
                    gap_between(min, max, smin, smax)
                }).fold(f32::MAX, f32::min);
                assert!(wall < 0.1 || stack < 0.1, "the Ladder at {} is {wall:.2} m from every wall and {stack:.2} m from every fixed stack", prop.at);
                // On a fixed stack's face it faces away from the stack: a long-along-z Ladder west of it has its model's front west (turn 2).
                if stack < 0.1 && wall >= 0.1 {
                    let nearest = fixed_stacks().iter().filter(|stack| stack.zone == prop.zone).min_by(|a, b| (a.at.x - prop.at.x).abs().total_cmp(&(b.at.x - prop.at.x).abs())).unwrap();
                    assert_eq!(prop.turn == 2, prop.at.x < nearest.at.x, "the Ladder at {} faces its stack", prop.at);
                }
            }
        }
    }

    /// The gap between two rectangles on the plan (zero if they touch or overlap).
    fn gap_between(amin: Vec2, amax: Vec2, bmin: Vec2, bmax: Vec2) -> f32 {
        (bmin - amax).max(amin - bmax).max(Vec2::ZERO).length()
    }

    /// Every Prop of the stacks level and the cellar keeps clear: of every Door (1.5 m), Wheel, Buyable (perk machines, Pack-a-Punch, the Power
    /// Switch, Box Locations, wall weapons, equipment walls, Traps and their switches), Spawn Point, Wading Point, Vent, window pen and window's
    /// landing, Infill, lamp (its top stays a metre under the pendant) and the Causeway with its steps and Training lane.
    #[test]
    fn no_stacks_or_cellar_prop_crowds_a_door_wheel_buyable_spawn_infill_window_lamp_or_the_causeway() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::maps::door::Door;
        let layout = archive();
        let mut sim = crate::enemies::zombie::headless::Sim::on(MapId::Archive, 60.0, |_| {});
        let doors: Vec<Vec3> = sim.world_mut().run_system_once(|doors: Query<&Transform, With<Door>>| doors.iter().map(|t| t.translation).collect::<Vec<_>>()).unwrap();
        assert!(doors.len() >= 15, "{} Doors", doors.len());
        // (what, where, clearance in metres)
        let mut points: Vec<(String, Vec3, f32)> = doors.iter().map(|&at| ("a Door".into(), at, 1.5)).collect();
        for (k, r) in ranges().iter().enumerate() {
            for wheel in layout.shifting[k].wheels() {
                points.push((format!("{}'s Wheel", r.name), wheel.at, 1.0));
            }
        }
        for barrier in MapId::Archive.barriers() {
            points.push(("a window's landing".into(), crate::maps::map::window_spawn(MapId::Archive, barrier), 1.0));
            points.push(("a window".into(), crate::maps::map::window_centre(MapId::Archive, barrier), 1.5));
        }
        for &(zone, at) in layout.hellhound_spawns.iter().chain(layout.special_spawns).chain(layout.wading).chain(layout.vents) {
            points.push((format!("a Spawn Point in the {}", crate::maps::map::MapId::Archive.layout().zone_name(zone)), at, 1.0));
        }
        for i in MapId::Archive.box_locations() {
            points.push(("a Box Location".into(), MapId::Archive.layout().box_locations[i].1, 1.6));
        }
        for &(weapon, _, at, _) in layout.wall_weapons {
            points.push((format!("the {weapon:?} wall"), at, 1.5));
        }
        for &(_, at, _) in crate::maps::trap::traps(MapId::Archive) {
            points.push(("a Trap".into(), at, 1.5));
        }
        for at in crate::maps::trap::switch_spots(MapId::Archive) {
            points.push(("a Trap switch".into(), at, 1.5));
        }
        for perk in crate::economy::perk::Perk::ALL {
            points.push((format!("{perk:?}'s machine"), perk.machine_spot(MapId::Archive).unwrap().0, 1.3));
        }
        for &(wall, _, at, _) in crate::weapons::equipment::equipment_walls(MapId::Archive) {
            points.push((format!("{wall:?}"), at, 1.5));
        }
        points.push(("Pack-a-Punch".into(), crate::weapons::pack_a_punch::machine_at(MapId::Archive), 1.0));
        points.push(("the Power Switch".into(), crate::maps::power::switch_spot(MapId::Archive).unwrap().0, 1.5));
        let mut bad = Vec::new();
        for prop in stacks_props() {
            let (min, max) = footprint_of(prop);
            let what = format!("the {:?} at {} in {}", prop.kind, prop.at, crate::maps::map::MapId::Archive.layout().zone_name(prop.zone));
            // Only what is in the Prop's own Zone and storey: a Buyable on the far side of a wall is no crowd.
            for (name, at, clearance) in &points {
                let beside = crate::enemies::nav::zone_at(MapId::Archive, *at + Vec3::Y * 0.1).is_none_or(|zone| zone == prop.zone);
                if beside && (at.y - prop.at.y).abs() < 2.5 && gap(min, max, Vec2::new(at.x, at.z)) < *clearance {
                    bad.push(format!("{what} is within {clearance} m of {name} at {at}"));
                }
            }
            for infill in layout.infills.iter().filter(|infill| infill.zone == prop.zone) {
                if near((min, max), (infill.min, infill.max), 0.0) {
                    bad.push(format!("{what} overlaps the Infill at {}..{}", infill.min, infill.max));
                }
            }
            // A window's pen (its hatch wall, two metres each side, and the pen of floor behind it).
            for &(zone, centre, out) in archive().windows {
                if zone != prop.zone {
                    continue;
                }
                let along = Vec2::new(out.y.abs(), out.x.abs());
                let (a, b) = (Vec2::new(centre.x, centre.z) - along * PEN_HALF, Vec2::new(centre.x, centre.z) + along * PEN_HALF + out * PEN);
                if near((min, max), (a.min(b), a.max(b)), 0.0) {
                    bad.push(format!("{what} is in the pen of the window at {centre}"));
                }
            }
            for &(zone, lamp) in layout.lamps.iter().filter(|(zone, _)| *zone == prop.zone) {
                let _ = zone;
                if gap(min, max, Vec2::new(lamp.x, lamp.z)) < 0.5 && prop.at.y + prop.size.y > lamp.y - 1.0 {
                    bad.push(format!("{what} reaches the lamp at {lamp}"));
                }
            }
            // The Causeway, its steps and its Training lane (z 6.7 to 10, x -16 to 16), with the lane's 1.5 m of room.
            if prop.zone == zones::FLOODED_CELLAR && near((min, max), (v(-17.5, 5.2), v(17.5, 11.5)), 0.0) {
                bad.push(format!("{what} crowds the Causeway"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// The Strong Room's vault-door reveal stands on the hinge side of the Power Door PD (the west, the trap switch being on the east), close
    /// by it but clear of it, and 1.5 x 1.2 m.
    #[test]
    fn the_vault_door_reveal_stands_beside_pd_on_its_hinge_side() {
        let reveal = archive().infills.iter().find(|infill| infill.zone == zones::STRONG_ROOM && (infill.max - infill.min - v(1.5, 1.2)).abs().max_element() < 1e-4).expect("a 1.5 x 1.2 m reveal");
        let pd = v(10.0, 20.0);
        assert!(reveal.max.x < pd.x && reveal.min.y == 20.0, "the reveal is on the west side, against the wall");
        let apart = gap(reveal.min, reveal.max, pd);
        assert!((1.8..3.5).contains(&apart), "the reveal is {apart:.2} m from PD");
    }

    /// The core's quarters stand in the Flooded Cellar's pool and run down to its bed, so no gap shows under the water, and every Archive
    /// Infill is a World collider in the built Map (every peer builds from the same Layout).
    #[test]
    fn the_flooded_cellars_infills_run_down_to_the_pools_bed_and_every_infill_is_solid() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let bad: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                let probe = Collider::sphere(0.1);
                let mut bad = Vec::new();
                for infill in archive().infills {
                    let middle = (infill.min + infill.max) / 2.0;
                    let (floor, top) = infill.span(crate::maps::map::MapId::Archive);
                    let mut heights = vec![floor + 0.5, (floor + top) / 2.0, top - 0.5];
                    // In the pool: just over the bed, under the water's face.
                    if infill.zone == zones::FLOODED_CELLAR {
                        heights.push(floor - 0.4);
                    }
                    for y in heights {
                        if spatial.shape_intersections(&probe, Vec3::new(middle.x, y, middle.y), Quat::IDENTITY, &filter).is_empty() {
                            bad.push(format!("the Infill at {}..{} in {} is hollow at y {y}", infill.min, infill.max, crate::maps::map::MapId::Archive.layout().zone_name(infill.zone)));
                        }
                    }
                }
                bad
            })
            .unwrap();
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// With no Door bought, a Player capsule (every collision layer) can't get from one side of a Range to the other: the way through is
    /// the Aisle and its gate Door, and the gate's caps and the Range's wall leave no strip round it (#640). The sweep floods the floor on
    /// a 0.2 m grid for a standing Player, from the middle of one mouth strip, and must never reach the middle of the other.
    #[test]
    fn no_player_walks_round_a_ranges_gate_door() {
        use std::collections::{HashMap, VecDeque};

        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::tuning::{PLAYER_CAPSULE_LENGTH, PLAYER_RADIUS};
        const CELL: f32 = 0.2;
        let mut sim = Sim::on(MapId::Archive, 60.0, |_| {});
        let leaks: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::default();
                let body = Collider::capsule(PLAYER_RADIUS, PLAYER_CAPSULE_LENGTH);
                let mut leaks = Vec::new();
                for r in &ranges() {
                    let (lo, hi) = (r.rail - 6.0, r.rail + r.length() + 6.0);
                    let (nlo, nhi) = (-9.0, 9.0);
                    let rows = ((hi - lo) / CELL) as i32;
                    let cols = ((nhi - nlo) / CELL) as i32;
                    let plan = |i: i32, j: i32| r.point(lo + i as f32 * CELL, nlo + j as f32 * CELL);
                    let free = |at: Vec2| {
                        let centre = Vec3::new(at.x, r.floor + 0.1 + PLAYER_RADIUS + PLAYER_CAPSULE_LENGTH / 2.0, at.y);
                        spatial.shape_intersections(&body, centre, Quat::IDENTITY, &filter).is_empty()
                    };
                    let cell_of = |along: f32, across: f32| (((along - lo) / CELL).round() as i32, ((across - nlo) / CELL).round() as i32);
                    let mid = r.aisle_mid(r.start);
                    // From the middle of the low mouth strip to a metre outside the gate Door's grille.
                    let (from, to) = (cell_of(mid, -(BOOKCASE.z / 2.0 + MOUTH / 2.0)), cell_of(mid, r.gate_side * (BOOKCASE.z / 2.0 + GATE_OFF + 1.0)));
                    assert!(free(plan(from.0, from.1)) && free(plan(to.0, to.1)), "{}'s mouth strips are blocked", r.name);
                    let mut came: HashMap<(i32, i32), (i32, i32)> = HashMap::from([(from, from)]);
                    let mut queue = VecDeque::from([from]);
                    while let Some(at) = queue.pop_front() {
                        if at == to {
                            break;
                        }
                        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            let next = (at.0 + di, at.1 + dj);
                            if next.0 < 0 || next.1 < 0 || next.0 > rows || next.1 > cols || came.contains_key(&next) || !free(plan(next.0, next.1)) {
                                continue;
                            }
                            came.insert(next, at);
                            queue.push_back(next);
                        }
                    }
                    if came.contains_key(&to) {
                        // The step of the way that crosses the Range's wall, where the gap is.
                        let mut path = vec![to];
                        while path.last() != Some(&from) {
                            path.push(came[path.last().unwrap()]);
                        }
                        let way: Vec<String> = path.iter().rev().step_by(4).map(|&(i, j)| format!("{:.1},{:.1}", plan(i, j).x, plan(i, j).y)).collect();
                        leaks.push(format!("{}: a Player walks round its gate Door, by way of {}", r.name, way.join(" ")));
                    }
                }
                leaks
            })
            .unwrap();
        assert!(leaks.is_empty(), "{leaks:#?}");
    }

    /// The Archive's lamps, windows, gates, raised floors, pendants and sounds are its file's own
    /// (ADR 0011), not code keyed by its id.
    #[test]
    fn its_dressing_is_what_its_file_says() {
        use crate::audio::ambience::BedRule;
        use crate::audio::cues::Cue;
        use crate::maps::map::LampStyle;
        use crate::maps::map::door_look::DoorLook;
        let layout = archive();
        let cellar = [zones::WELL_STAIR, zones::FLOODED_CELLAR, zones::UNDERCROFT, zones::STRONG_ROOM, zones::PUMP_ROOM];
        assert_eq!(layout.lamp_style, LampStyle::Pendant);
        assert_eq!(layout.bulb_zones, cellar);
        let dressing = &layout.dressing;
        assert!(dressing.iron_windows && dressing.probes_reach_stairwells);
        assert_eq!(dressing.gate_doors, DoorLook::Grille);
        assert_eq!(dressing.grated_windows, [zones::FLOODED_CELLAR]);
        assert_eq!(dressing.raised_materials, [(zones::FLOODED_CELLAR, Material::MonasteryStoneFloor)]);
        assert_eq!(dressing.pendant_drops, [(zones::READING_ROOM, 2.5)]);
        let sound = &layout.sound;
        assert!(matches!(sound.beds, [(Cue::ArchiveTone, BedRule::NotIn(out)), (Cue::CellarBed, BedRule::In(inside))] if *out == cellar && *inside == cellar));
        assert_eq!(sound.engines, Some(zones::PUMP_ROOM));
        assert_eq!(sound.rustles, [zones::OLD_STACKS, zones::FOLIO_STACKS, zones::PERIODICAL_STACKS, zones::NEW_STACKS, zones::READING_ROOM]);
        assert!(sound.stack_creaks);
    }
}

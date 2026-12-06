//! The Sanatorium is a Map File, `assets/maps/sanatorium/map.ron`: a hospital on a fogbound hill,
//! in 17 Zones. Its wards and corridors ring a garden court, with three Wings (the West, East and
//! Isolation Wings) off the ring, each of two Zones that meet at a fixed archway and are entered
//! through two doorways (Q1 to Q6). This is the Quarantine: the six doorways are bought gate Doors,
//! and behind each stands a Quarantine Door, a Shifting Piece the Quarantine turns between Open
//! (folded against the doorway's outside wall) and Sealed (shut across it).
//!
//! Three levels, built at the world origin (ADR 0009), plan (-72, -30) to (72, 66):
//!
//! - Ground (y 0): the Entrance Hall (start), the Forecourt, the West and East Corridors, the Garden
//!   Court, the Refectory, the Boiler House (the Power) and the Mortuary, and the West and East
//!   Wings' Long Ward, Day Room, Bath Hall and Treatment Room. In front of the corridors stands the
//!   front range of shut rooms: not Zones, but with floors, because the corridors' and the Hall's
//!   hatches open onto them.
//! - First floor (y 4, the north range only): the Upper Landing, the Operating Theatre
//!   (Pack-a-Punch) and the Isolation Wing's Isolation Ward and Children's Ward.
//! - The Sun Roof (y 4): the Long Ward's flat roof, out of doors.
//!
//! Two flights climb in bays that stand in no ground Zone's box: the Main Stair in a tower behind the
//! Refectory's north wall (x -4..4, z 56..64) and the Fire Escape in a bay between the Long Ward and
//! the Garden Court (x -29..-26). Each is a stairwell in the floor of the Zone at its top, which is
//! stacked over a ground Zone, so that Zone's volume stops at its floor and the bay stands outside
//! every Zone. Each Wing's two Zones meet at a fixed archway. The one drop is the Sun Roof's
//! court-side parapet gap down into the Garden Court, gated on D13, never a fixed join.
//!
//! What is in the file the game reads; what is here names its Zones and holds it to what it
//! promises. Its look in code (the bulkheads, the dead theatre lamp and the outside) is in
//! `scenery`, which a Map File can't yet say.

/// The Zone ids the code and its tests name; the Zones themselves are in the Map File.
#[allow(dead_code)]
pub mod zones;
pub(crate) mod scenery;

/// The levels: the ground, and the first floor and the Sun Roof a storey up.
#[cfg_attr(not(test), allow(dead_code))]
const GROUND: f32 = 0.0;
const FIRST: f32 = crate::maps::map::STOREY;
/// How tall a storey of wall is, and a two-storey room's (the Hall and the Boiler House).
const H: f32 = crate::maps::map::STOREY;
const TALL: f32 = 2.0 * crate::maps::map::STOREY;
/// How tall the Sun Roof's parapets are, but at its one drop.
#[cfg(test)]
const PARAPET: f32 = 1.6;

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    use super::*;
    use crate::enemies::nav::{Gate, NavGraph};
    use crate::maps::map::{Layout, MapId, STOREY};
    use crate::maps::zone::ZoneId;
    use crate::storage::map_file::load::MapSource;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};

    fn sanatorium() -> &'static Layout {
        MapId::Sanatorium.layout()
    }

    fn file() -> &'static crate::maps::map::file::FileMap {
        sanatorium().file.expect("the Sanatorium is a Map File")
    }

    /// The archways that never close: each Wing's two Zones meet at one.
    fn fixed_joins() -> &'static [(ZoneId, ZoneId)] {
        sanatorium().fixed_joins
    }

    /// The six Quarantine doorways, as the file places them: their names, where each is, the way the
    /// outside looks at it (out of the wall), and the Zone outside it and the Zone inside.
    fn doorways() -> Vec<(String, Vec3, Vec2, ZoneId, ZoneId)> {
        let mechanic = file().map.mechanics.quarantine.as_ref().expect("the Sanatorium has a Quarantine");
        mechanic
            .parts
            .iter()
            .zip(sanatorium().shifting)
            .enumerate()
            .map(|(n, (part, piece))| {
                let out = crate::maps::map::file::facing(part.yaw);
                let (outside, inside) = piece.door.expect("a gate Door");
                (format!("Q{}", n + 1), Vec3::from(part.at), Vec2::new(out.x, out.z), outside, inside)
            })
            .collect()
    }

    #[test]
    fn the_sanatorium_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("f85e4c73-6bb0-47b1-a9b8-fe84bfcdc02a"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Sanatorium");
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Sanatorium);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Sanatorium").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/sanatorium");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let report = loaded.validate();
        let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let names: Vec<(&str, f32, Vec3, Vec3)> = sanatorium().zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
    }

    /// The Doors' prices, D1 to D13 and Q1 to Q6 (D12 is the Power Door), in the order the file
    /// builds them: walls south to north.
    #[test]
    fn each_door_costs_what_it_always_did() {
        let mut prices: Vec<u32> = file().map.doors.iter().map(|door| door.cost).collect();
        prices.sort_unstable();
        let mut want = vec![750, 750, 750, 1250, 1250, 1000, 1000, 750, 750, 1000, 1250, 1250, 1000, 1000, 1000, 1000, 1250, 1250, 0];
        want.sort_unstable();
        assert_eq!(prices, want);
    }

    #[test]
    fn seventeen_zones_starting_in_the_entrance_hall_centred_on_the_origin() {
        assert_eq!(sanatorium().ids().len(), 17);
        assert_eq!(sanatorium().start_zone(), zones::ENTRANCE_HALL);
        assert_eq!(sanatorium().plan, (Vec2::new(-72.0, -30.0), Vec2::new(72.0, 66.0)));
        for zone in [zones::ENTRANCE_HALL, zones::FORECOURT, zones::WEST_CORRIDOR, zones::EAST_CORRIDOR, zones::GARDEN_COURT, zones::REFECTORY, zones::BOILER_HOUSE, zones::MORTUARY, zones::LONG_WARD, zones::DAY_ROOM, zones::BATH_HALL, zones::TREATMENT_ROOM] {
            assert_eq!(crate::maps::map::MapId::Sanatorium.layout().floor(zone), GROUND, "{}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
        }
        for zone in [zones::UPPER_LANDING, zones::OPERATING_THEATRE, zones::SUN_ROOF, zones::ISOLATION_WARD, zones::CHILDRENS_WARD] {
            assert_eq!(crate::maps::map::MapId::Sanatorium.layout().floor(zone), FIRST, "{}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
        }
        assert_eq!(sanatorium().outdoor, [zones::FORECOURT, zones::GARDEN_COURT, zones::SUN_ROOF]);
        assert!(sanatorium().roofed);
        assert_eq!(sanatorium().zones.len(), 17);
    }

    /// The Doors a Run can buy, with their joins: 18 bought and the one Power Door.
    fn doors(sim: &mut crate::enemies::zombie::headless::Sim) -> Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> {
        use bevy::ecs::system::RunSystemOnce;

        use crate::maps::door::Door;
        sim.world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.route(), door.price)).collect::<Vec<_>>())
            .unwrap()
    }

    /// The cheapest price of Doors from the Hall to each Zone, doors bought one by one.
    fn door_costs(doors: &[(Option<(ZoneId, ZoneId)>, Option<u64>)]) -> std::collections::HashMap<ZoneId, u64> {
        let mut cost = std::collections::HashMap::from([(zones::ENTRANCE_HALL, 0u64)]);
        for _ in 0..20 {
            for &(joins, price) in doors {
                let (Some((a, b)), Some(price)) = (joins, price) else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    let Some(&here) = cost.get(&from) else { continue };
                    let best = cost.entry(to).or_insert(u64::MAX);
                    *best = (*best).min(here + price);
                }
            }
        }
        for &(a, b) in fixed_joins() {
            let (ca, cb) = (cost.get(&a).copied(), cost.get(&b).copied());
            if let (Some(ca), None) = (ca, cb) {
                cost.insert(b, ca);
            }
            if let (None, Some(cb)) = (ca, cb) {
                cost.insert(a, cb);
            }
        }
        cost
    }

    /// 19 Doors: 18 bought and the Power Door D12. The Power costs 2000 either way (D2 and D4, or
    /// D1 and D5), and Pack-a-Punch 5000 in Doors from the Hall (D2, D8, D10 and D11).
    #[test]
    fn power_costs_2000_either_way_and_pack_a_punch_5000_in_doors() {
        use crate::enemies::zombie::headless::Sim;

        let mut sim = Sim::on(MapId::Sanatorium, 60.0, |_| {});
        let doors = doors(&mut sim);
        assert_eq!(doors.len(), 19);
        assert_eq!(doors.iter().filter(|(_, price)| price.is_none()).count(), 1, "one Power Door");
        let cost = door_costs(&doors);
        assert_eq!(cost[&zones::BOILER_HOUSE], 2000);
        // Both ways to the Boiler House cost the same: through the West Corridor, or the Forecourt.
        let via = |first: ZoneId, second: ZoneId, third: ZoneId| {
            let price = |a: ZoneId, b: ZoneId| {
                doors.iter().find(|(joins, _)| matches!(joins, Some((x, y)) if (*x, *y) == (a, b) || (*x, *y) == (b, a))).and_then(|d| d.1).unwrap()
            };
            price(first, second) + price(second, third)
        };
        assert_eq!(via(zones::ENTRANCE_HALL, zones::WEST_CORRIDOR, zones::BOILER_HOUSE), 2000);
        assert_eq!(via(zones::ENTRANCE_HALL, zones::FORECOURT, zones::BOILER_HOUSE), 2000);
        // D12 opens on the Power, so Pack-a-Punch is the Doors to the Landing. The Doors that turn
        // the Power on and reach it, the fewest points' worth in all, come to 5000.
        let power_door = doors.iter().find(|(_, price)| price.is_none()).unwrap().0.unwrap();
        assert_eq!(power_door, (zones::UPPER_LANDING, zones::OPERATING_THEATRE));
        let bought: Vec<((ZoneId, ZoneId), u64)> = doors.iter().filter_map(|&(joins, price)| Some((joins?, price?))).collect();
        assert_eq!(bought.len(), 18);
        let mut cheapest = u64::MAX;
        for mask in 0u32..(1 << bought.len()) {
            let cost: u64 = (0..bought.len()).filter(|i| mask >> i & 1 == 1).map(|i| bought[i].1).sum();
            if cost >= cheapest {
                continue;
            }
            let mut reached = std::collections::HashSet::from([zones::ENTRANCE_HALL]);
            loop {
                let before = reached.len();
                for (i, &((a, b), _)) in bought.iter().enumerate() {
                    if mask >> i & 1 == 1 && (reached.contains(&a) || reached.contains(&b)) {
                        reached.insert(a);
                        reached.insert(b);
                    }
                }
                for &(a, b) in fixed_joins() {
                    if reached.contains(&a) || reached.contains(&b) {
                        reached.insert(a);
                        reached.insert(b);
                    }
                }
                if reached.len() == before {
                    break;
                }
            }
            if reached.contains(&zones::BOILER_HOUSE) && reached.contains(&zones::UPPER_LANDING) {
                cheapest = cost;
            }
        }
        assert_eq!(cheapest, 5000, "D2 and D4 for the Power, then D8, D10 and D11 up to the Power Door");
    }

    #[test]
    fn sanatorium_box_starts_two_doors_out() {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Sanatorium, 60.0, |_| {});
        let doors = doors(&mut sim);
        let first = MapId::Sanatorium.box_locations().next().unwrap();
        let zone = MapId::Sanatorium.layout().box_locations[first].0;
        // Breadth first from the Hall, one Door a step (the archways cost none).
        let mut hops = std::collections::HashMap::from([(zones::ENTRANCE_HALL, 0u32)]);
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
        assert_eq!(zone, zones::GARDEN_COURT);
        assert_eq!(hops[&zone], 2, "the Box starts in the Garden Court, two Doors out");
        // The cheapest of them: D2 and D8.
        assert_eq!(door_costs(&doors)[&zone], 1500);
    }

    #[test]
    fn counts_26_barriers_20_hellhound_spawns_and_the_spine_specials() {
        assert_eq!(MapId::Sanatorium.barriers().count(), 26);
        assert_eq!(sanatorium().risers.len(), 5);
        assert_eq!(sanatorium().vents.len(), 4);
        assert_eq!(sanatorium().hellhound_spawns.len(), 20);
        assert!(sanatorium().sections.is_empty() && sanatorium().generators.is_empty() && !sanatorium().dark());
        for &zone in sanatorium().ids() {
            let want = if matches!(zone, zones::FORECOURT | zones::GARDEN_COURT | zones::REFECTORY) { 2 } else { 1 };
            assert_eq!(sanatorium().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), want, "{}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
        }
        let specials: Vec<ZoneId> = sanatorium().special_spawns.iter().map(|&(zone, _)| zone).collect();
        assert_eq!(specials, [zones::FORECOURT, zones::GARDEN_COURT, zones::REFECTORY, zones::SUN_ROOF]);
        let boxes: Vec<ZoneId> = MapId::Sanatorium.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(boxes, [zones::GARDEN_COURT, zones::REFECTORY, zones::MORTUARY, zones::FORECOURT, zones::LONG_WARD, zones::CHILDRENS_WARD]);
        assert_eq!(sanatorium().lamps.len(), 96);
    }

    /// Every point of an indoor Zone's floor, clear of its walls, is within `LAMP_REACH` of a lamp in
    /// that Zone (the Upper Landing's stairwell included: its steps are floor too).
    #[test]
    fn sanatorium_every_point_of_an_indoor_zone_is_within_reach_of_a_lamp() {
        use crate::tuning::LAMP_REACH;
        let layout = sanatorium();
        for &zone in layout.ids().iter().filter(|&&zone| layout.indoor(zone)) {
            let (lo, hi) = crate::maps::map::MapId::Sanatorium.layout().volume(zone);
            let lamps: Vec<Vec2> = layout.lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let mut x = lo.x + 1.0;
            while x <= hi.x - 1.0 + 1e-3 {
                let mut z = lo.z + 1.0;
                while z <= hi.z - 1.0 + 1e-3 {
                    let nearest = lamps.iter().map(|lamp| lamp.distance(Vec2::new(x, z))).fold(f32::MAX, f32::min);
                    assert!(nearest <= LAMP_REACH, "({x}, {z}) in {zone:?} is {nearest} m from a lamp");
                    z += 0.25;
                }
                x += 0.25;
            }
        }
    }

    /// Every Wing Zone pair has 3 Spawn Points: window Barriers plus Risers, Vents and Specials.
    #[test]
    fn sanatorium_every_wing_zone_pair_has_three_spawn_points() {
        let layout = sanatorium();
        let points = |zone: ZoneId| {
            MapId::Sanatorium.barriers().filter(|b| crate::maps::map::MapId::Sanatorium.layout().windows[b.0 as usize].0 == zone).count()
                + layout.risers.iter().filter(|(z, _)| *z == zone).count()
                + layout.vents.iter().filter(|(z, _)| *z == zone).count()
                + layout.special_spawns.iter().filter(|(z, _)| *z == zone).count()
                + layout.hellhound_spawns.iter().filter(|(z, _)| *z == zone).count()
        };
        for &(a, b) in fixed_joins() {
            assert!(points(a) + points(b) >= 3, "{} and {} have only {} Spawn Points", crate::maps::map::MapId::Sanatorium.layout().zone_name(a), crate::maps::map::MapId::Sanatorium.layout().zone_name(b), points(a) + points(b));
        }
    }

    /// The Sun Roof's parapets are at least 1.6 m, but at the one drop.
    #[test]
    fn sanatorium_sun_roof_outer_parapets_are_at_least_1_6_m() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        let mut sim = Sim::on(MapId::Sanatorium, 60.0, |_| {});
        let low: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                let mut low = Vec::new();
                // Along each outer edge, a hand's width inside it: the south, the west, and the court side.
                let mut edges: Vec<(f32, f32, &str)> = Vec::new();
                for i in 0..=46 {
                    let t = i as f32 * 0.5;
                    edges.push((-49.8 + t, 14.0, "south"));
                }
                for i in 0..=54 {
                    let t = i as f32 * 0.5;
                    edges.push((-50.0, 14.0 + t.min(27.8), "west"));
                    edges.push((-26.0, 14.0 + t.min(27.8), "court"));
                }
                for (x, z, side) in edges {
                    // The Sun Roof's own floor, at y 4; the parapet's top is the first thing under 4+3.
                    let Some(hit) = spatial.cast_ray(Vec3::new(x, FIRST + 3.0, z), Dir3::NEG_Y, 5.0, true, &filter) else { continue };
                    let top = FIRST + 3.0 - hit.distance;
                    // The drop's gap, z 31 to 34 on the court side, is the one place that's flush.
                    let in_gap = side == "court" && (31.2..=33.8).contains(&z);
                    let (floor_top, wall_top) = (FIRST + 0.05, FIRST + PARAPET - 0.05);
                    if in_gap {
                        assert!(top <= floor_top, "the gap at z {z} has something {top} high in it");
                    } else if top < wall_top {
                        low.push(format!("{side} edge at ({x}, {z}) is only {} m", top - FIRST));
                    }
                }
                low
            })
            .unwrap();
        assert!(low.is_empty(), "{low:#?}");
    }

    /// The first-floor windows' Spawn Points stand on lean-to roofs, and the front range's on its floor.
    #[test]
    fn sanatorium_front_range_spawn_points_stand_on_a_floor() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;
        let mut sim = Sim::on(MapId::Sanatorium, 60.0, |_| {});
        let bad: Vec<String> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| -> Vec<String> {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                MapId::Sanatorium
                    .barriers()
                    .filter_map(|barrier| {
                        let spawn = crate::maps::map::window_spawn(MapId::Sanatorium, barrier);
                        let hit = spatial.cast_ray(spawn + Vec3::Y * 0.5, Dir3::NEG_Y, 1.0, true, &filter);
                        let floor = hit.map(|hit| spawn.y + 0.5 - hit.distance);
                        (floor.is_none_or(|floor| (floor - spawn.y).abs() > 0.05)).then(|| format!("window {} at {spawn}: floor {floor:?}", barrier.0))
                    })
                    .collect()
            })
            .unwrap();
        assert!(bad.is_empty(), "{bad:#?}");
        // The ones in the front range are the Hall's two and the corridors' four.
        let front_range = MapId::Sanatorium
            .barriers()
            .filter(|b| {
                let at = crate::maps::map::window_spawn(MapId::Sanatorium, *b);
                (0.0..8.0).contains(&at.z) && at.x.abs() > 10.0 && at.x.abs() < 50.0
            })
            .count();
        assert_eq!(front_range, 6);
    }

    /// The Main Stair's tower and the Fire Escape's bay stand in no ground Zone's box.
    #[test]
    fn sanatorium_stair_bays_sit_in_no_ground_zone() {
        let bays = [("Main Stair", Vec2::new(-4.0, 56.0), Vec2::new(4.0, 64.0)), ("Fire Escape", Vec2::new(-29.0, 14.0), Vec2::new(-26.0, 27.0))];
        for (name, min, max) in bays {
            for zone in sanatorium().ids().iter().filter(|&&zone| crate::maps::map::MapId::Sanatorium.layout().floor(zone) == GROUND) {
                let (lo, hi) = crate::maps::map::MapId::Sanatorium.layout().volume(*zone);
                let overlap = Vec2::new(lo.x, lo.z).cmplt(max).all() && min.cmplt(Vec2::new(hi.x, hi.z)).all();
                assert!(!overlap, "the {name}'s bay is in the {}'s box", crate::maps::map::MapId::Sanatorium.layout().zone_name(*zone));
            }
        }
        // Each is cut in the floor of the Zone at its top, whose volume stops at its floor.
        for zone in [zones::UPPER_LANDING, zones::SUN_ROOF] {
            assert!(crate::maps::map::MapId::Sanatorium.layout().volume(zone).0.y > GROUND, "{}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
            assert!(sanatorium().sunken.iter().any(|sunken| sunken.zone == zone && sunken.depth == STOREY));
        }
    }

    /// Everything placed in the Map that a Quarantine Door's Leaves must keep clear of: Spawn Points,
    /// Buyables, Box Locations, chalk outlines, Traps, the machines and the Power Switch.
    fn placed_things() -> Vec<(String, Vec3)> {
        use crate::maps::map::window_spawn;
        use crate::weapons::equipment::equipment_walls;
        let layout = sanatorium();
        let mut things: Vec<(String, Vec3)> = Vec::new();
        for barrier in MapId::Sanatorium.barriers() {
            things.push((format!("window {}'s Spawn Point", barrier.0), window_spawn(crate::maps::map::MapId::Sanatorium, barrier)));
        }
        for &(zone, at) in layout.hellhound_spawns.iter().chain(layout.special_spawns).chain(layout.risers).chain(layout.vents) {
            things.push((format!("a Spawn Point in the {}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone)), at));
        }
        for i in MapId::Sanatorium.box_locations() {
            things.push(("a Box Location".into(), MapId::Sanatorium.layout().box_locations[i].1));
        }
        for &(weapon, _, at, _) in layout.wall_weapons {
            things.push((format!("the {weapon:?} wall"), at));
        }
        for &(_, at, _) in crate::maps::trap::traps(MapId::Sanatorium) {
            things.push(("a Trap".into(), at));
        }
        for at in crate::maps::trap::switch_spots(MapId::Sanatorium) {
            things.push(("a Trap switch".into(), at));
        }
        for perk in crate::economy::perk::Perk::ALL {
            things.push((format!("{perk:?}'s machine"), perk.machine_spot(MapId::Sanatorium).unwrap().0));
        }
        for &(wall, _, at, _) in equipment_walls(MapId::Sanatorium) {
            things.push((format!("{wall:?}"), at));
        }
        things.push(("Pack-a-Punch".into(), crate::weapons::pack_a_punch::machine_at(MapId::Sanatorium)));
        if let Some((at, _)) = crate::maps::power::switch_spot(MapId::Sanatorium) {
            things.push(("the Power Switch".into(), at));
        }
        things
    }

    /// Nothing is within 1.5 m of a Quarantine doorway's outside face: no Spawn Point, Buyable, chalk
    /// outline, Box Location, Trap or Prop.
    #[test]
    fn sanatorium_nothing_stands_within_1_5_m_of_a_quarantine_doorway() {
        let layout = sanatorium();
        let things = placed_things();
        for (name, doorway, out, outside_zone, _) in doorways() {
            let face = Vec2::new(doorway.x, doorway.z) + out * 0.2;
            for (what, at) in &things {
                if (at.y - doorway.y).abs() > 3.0 {
                    continue;
                }
                let d = face.distance(Vec2::new(at.x, at.z));
                assert!(d >= 1.5, "{what} is {d:.2} m from {name}'s doorway");
            }
            for prop in layout.props {
                let (centre, half) = (Vec2::new(prop.at.x, prop.at.z), Vec2::new(prop.size.x, prop.size.z) / 2.0);
                let nearest = (face - centre).abs() - half;
                let d = nearest.max(Vec2::ZERO).length();
                assert!(crate::maps::map::MapId::Sanatorium.layout().floor(prop.zone) != doorway.y || d >= 1.5, "a Prop is {d:.2} m from {name}'s doorway");
            }
            // Each doorway has 2.4 m of room between its Door's leaves, and an open floor at least 6 m across outside it.
            let (lo, hi) = crate::maps::map::MapId::Sanatorium.layout().volume(outside_zone);
            let across = if out.x != 0.0 { hi.z - lo.z } else { hi.x - lo.x };
            let deep = if out.x != 0.0 { hi.x - lo.x } else { hi.z - lo.z };
            assert!(across >= 6.0 && deep >= 6.0, "{name}'s outside is {across} by {deep} m");
        }
    }

    /// The Sun Roof's drop is a one-way edge gated on D13, and no fixed join.
    #[test]
    fn the_sun_roofs_drop_is_one_way_and_gated_on_d13() {
        let graph = NavGraph::new(MapId::Sanatorium);
        let drops: Vec<_> = graph.edges.iter().filter(|edge| matches!(edge.gate, Gate::DoorDrop(..))).collect();
        assert!(!drops.is_empty() && drops.iter().all(|edge| edge.gate == Gate::DoorDrop(zones::SUN_ROOF, zones::GARDEN_COURT)), "{drops:?}");
        assert!(!fixed_joins().iter().any(|&(a, b)| (a, b) == (zones::GARDEN_COURT, zones::SUN_ROOF) || (a, b) == (zones::SUN_ROOF, zones::GARDEN_COURT)));
        for edge in drops {
            let (top, bottom) = (graph.nodes[edge.from].at, graph.nodes[edge.to].at);
            assert!(top.y - bottom.y >= 3.9, "{top} to {bottom}");
        }
    }

    // ---- Wings and Quarantine Doors ----

    use crate::maps::quarantine::WingId;
    use crate::maps::shifting::{outside_landing, pieces};

    /// Every join the Map can make with all its Doors bought and every Quarantine Door at `rests`
    /// (a Rest for each Piece): the ordinary Doors, the fixed joins and what the Pieces' Rests join.
    fn joins_at(rests: &[u8]) -> Vec<(ZoneId, ZoneId)> {
        let layout = sanatorium();
        let mut joins: Vec<(ZoneId, ZoneId)> = layout.fixed_joins.to_vec();
        for (id, piece) in pieces(layout) {
            joins.extend(piece.open_joins(Some(rests[usize::from(id.0)]), true).iter().copied());
        }
        joins.extend(ordinary_door_joins());
        joins
    }

    /// The joins of the Map's Doors that are not Quarantine gates (the bought Doors and the Power
    /// Door), from the Doors the Map builds. The gate Doors of the Quarantine Doors join nothing
    /// themselves: their Pieces' Rests do.
    fn ordinary_door_joins() -> Vec<(ZoneId, ZoneId)> {
        use crate::enemies::zombie::headless::Sim;
        let mut sim = Sim::on(MapId::Sanatorium, 60.0, |_| {});
        let all = doors(&mut sim);
        let gates: Vec<(ZoneId, ZoneId)> = pieces(sanatorium()).filter_map(|(_, piece)| piece.door).collect();
        all.into_iter()
            .filter_map(|(route, _)| route)
            .filter(|&(a, b)| !gates.iter().any(|&gate| gate == (a, b) || gate == (b, a)))
            .collect()
    }

    /// The Zones reachable from the Entrance Hall over `joins`.
    fn reach(joins: &[(ZoneId, ZoneId)]) -> std::collections::HashSet<ZoneId> {
        let mut seen = std::collections::HashSet::from([zones::ENTRANCE_HALL]);
        loop {
            let before = seen.len();
            for &(a, b) in joins {
                if seen.contains(&a) || seen.contains(&b) {
                    seen.insert(a);
                    seen.insert(b);
                }
            }
            if seen.len() == before {
                return seen;
            }
        }
    }

    fn wing_of(zone: ZoneId) -> Option<usize> {
        sanatorium().wings().iter().position(|wing| wing.zones.contains(&zone))
    }

    #[test]
    fn only_the_sanatorium_has_wings_three_of_two_zones_in_the_order_west_east_isolation() {
        for map in MapId::ALL {
            assert_eq!(map.layout().wings().len(), if map == MapId::Sanatorium { 3 } else { 0 }, "{}", map.name());
        }
        let names: Vec<&str> = sanatorium().wings().iter().map(|wing| wing.name).collect();
        assert_eq!(names, ["West Wing", "East Wing", "Isolation Wing"]);
        for wing in sanatorium().wings() {
            assert_eq!(wing.zones.len(), 2, "{}", wing.name);
            assert!(wing.zones.iter().all(|zone| sanatorium().ids().contains(zone)));
        }
        let all: Vec<ZoneId> = sanatorium().wings().iter().flat_map(|wing| wing.zones.iter().copied()).collect();
        assert_eq!(all.len(), all.iter().collect::<std::collections::HashSet<_>>().len(), "no Zone is in two Wings");
    }

    /// Six Quarantine Doors, two to a Wing, each of two 1.2 x 2.4 x 0.06 m Leaves, Open at the start.
    #[test]
    fn six_quarantine_doors_two_leaves_each_open_joining_outside_to_inside_and_sealed_joining_nothing() {
        use crate::maps::shifting::Driver;
        let layout = sanatorium();
        assert_eq!(layout.shifting.len(), 6);
        for (id, piece) in pieces(layout) {
            assert_eq!(piece.driver, Driver::Quarantine(WingId(id.0 / 2)), "{id:?}");
            assert_eq!(piece.leaves.len(), 2);
            for leaf in piece.leaves {
                assert_eq!(leaf.size, Vec3::new(1.2, 2.4, 0.06));
            }
            assert_eq!((piece.rests.len(), piece.start), (2, 0));
            let (outside, inside) = piece.door.expect("a gate Door");
            assert_eq!(piece.rests[0].joins, [(outside, inside)], "Open joins outside and inside");
            assert!(piece.rests[1].joins.is_empty(), "Sealed joins nothing");
            assert_eq!(wing_of(outside), None, "{id:?}'s outside is in no Wing");
            assert_eq!(wing_of(inside), Some(usize::from(id.0 / 2)), "{id:?}'s inside is in its own Wing");
            assert_eq!(piece.zone, outside);
            assert!(piece.levers().is_empty());
        }
    }

    /// Each Wing's Zones join the rest of the Map only through its own Quarantine Doors, no Wing joins
    /// another, and every Wing has at least two doorways and two Spawn Points.
    #[test]
    fn each_wings_zones_join_outside_only_through_its_own_quarantine_doors() {
        let layout = sanatorium();
        let open = joins_at(&[0; 6]);
        for (index, wing) in layout.wings().iter().enumerate() {
            let own: Vec<(ZoneId, ZoneId)> =
                pieces(layout).filter(|(_, piece)| piece.wing() == Some(WingId(index as u8))).map(|(_, piece)| piece.door.unwrap()).collect();
            assert!(own.len() >= 2, "{} has only {} doorways", wing.name, own.len());
            let mut crossings = 0;
            for &(a, b) in &open {
                let (a_in, b_in) = (wing.zones.contains(&a), wing.zones.contains(&b));
                if a_in == b_in {
                    continue;
                }
                crossings += 1;
                let outside = if a_in { b } else { a };
                assert!(
                    own.iter().any(|&(o, i)| (o, i) == (a, b) || (o, i) == (b, a)),
                    "{} joins {} to {} outside its Quarantine Doors",
                    wing.name,
                    crate::maps::map::MapId::Sanatorium.layout().zone_name(a),
                    crate::maps::map::MapId::Sanatorium.layout().zone_name(b)
                );
                assert_eq!(wing_of(outside), None, "{} joins another Wing's {}", wing.name, crate::maps::map::MapId::Sanatorium.layout().zone_name(outside));
            }
            assert_eq!(crossings, own.len(), "{}", wing.name);
            // The doorways stand on two different Zones outside.
            let mut outsides: Vec<&str> = own.iter().map(|&(o, _)| crate::maps::map::MapId::Sanatorium.layout().zone_name(o)).collect();
            outsides.sort_unstable();
            outsides.dedup();
            assert_eq!(outsides.len(), own.len(), "{}'s doorways open on one Zone", wing.name);
            // Spawn Points of its own: window Barriers, Risers and Vents.
            let points: usize = wing
                .zones
                .iter()
                .map(|&zone| {
                    MapId::Sanatorium.barriers().filter(|b| crate::maps::map::MapId::Sanatorium.layout().windows[b.0 as usize].0 == zone).count()
                        + layout.risers.iter().filter(|(z, _)| *z == zone).count()
                        + layout.vents.iter().filter(|(z, _)| *z == zone).count()
                })
                .sum();
            assert!(points >= 2, "{} has {points} Spawn Points", wing.name);
        }
    }

    /// The Zones in no Wing stay connected without any Wing, with every ordinary Door bought.
    #[test]
    fn the_zones_in_no_wing_are_connected_without_any_wing() {
        let reached = reach(&joins_at(&[1; 6]));
        for &zone in sanatorium().ids() {
            if wing_of(zone).is_none() {
                assert!(reached.contains(&zone), "{} is cut off with every Wing Sealed", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
            } else {
                assert!(!reached.contains(&zone), "{} is reached through a Sealed Wing", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
            }
        }
    }

    /// With each Wing Sealed in turn and every Door bought, every other Zone is reachable by joins and
    /// by nav; the Sealed Wing's own nodes are not.
    #[test]
    fn with_each_wing_sealed_and_every_door_bought_all_other_zones_are_reachable_by_joins_and_nav() {
        use crate::enemies::nav::NavState;
        let layout = sanatorium();
        let graph = NavGraph::new(MapId::Sanatorium);
        let mut doors: Vec<(ZoneId, ZoneId)> = ordinary_door_joins();
        doors.extend(pieces(layout).filter_map(|(_, piece)| piece.door));
        let yes = |_: crate::maps::map::BarrierId| true;
        let start = graph.nearest(layout.seat_start(0));
        for (sealed, sealed_wing) in layout.wings().iter().enumerate() {
            let rests: Vec<u8> = pieces(layout).map(|(_, piece)| u8::from(piece.wing() == Some(WingId(sealed as u8)))).collect();
            let reached = reach(&joins_at(&rests));
            let standing: Vec<Option<u8>> = rests.iter().map(|&rest| Some(rest)).collect();
            let state = NavState::new(&doors, &yes).with_rests(&standing);
            for &zone in layout.ids() {
                let inside = sealed_wing.zones.contains(&zone);
                assert_eq!(reached.contains(&zone), !inside, "{} with the {} Sealed", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone), sealed_wing.name);
            }
            for (to, node) in graph.nodes.iter().enumerate() {
                let Some(zone) = node.zone else { continue };
                if node.vent || node.name.ends_with("_out") {
                    continue;
                }
                let planned = graph.plan(to, start, state).is_some();
                assert_eq!(planned, !sealed_wing.zones.contains(&zone), "{} ({}) with the {} Sealed", node.name, crate::maps::map::MapId::Sanatorium.layout().zone_name(zone), sealed_wing.name);
            }
        }
    }

    #[test]
    fn no_power_switch_or_pack_a_punch_is_in_a_wing() {
        let power = crate::maps::power::switch_spot(MapId::Sanatorium).expect("the Sanatorium has a Power Switch").0;
        let pap = crate::weapons::pack_a_punch::machine_at(MapId::Sanatorium);
        for (what, at) in [("the Power Switch", power), ("Pack-a-Punch", pap)] {
            let zone = crate::enemies::nav::zone_at(MapId::Sanatorium, at + Vec3::Y * 0.1).unwrap_or_else(|| panic!("{what} is in no Zone"));
            assert_eq!(wing_of(zone), None, "{what} is in the {}", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
        }
    }

    /// Each Piece's outside landing is clear of every sweep, outside its Wing, and 2.5 m out.
    #[test]
    fn each_quarantine_door_has_an_outside_landing_clear_of_its_sweep() {
        let layout = sanatorium();
        let graph = NavGraph::new(MapId::Sanatorium);
        for (id, piece) in pieces(layout) {
            let landing = outside_landing(&graph, id, piece).unwrap_or_else(|| panic!("{id:?} has no outside landing"));
            let (outside, _) = piece.door.unwrap();
            assert_eq!(crate::enemies::nav::zone_at(MapId::Sanatorium, landing + Vec3::Y * 0.1), Some(outside), "{id:?}'s landing is in {}", crate::maps::map::MapId::Sanatorium.layout().zone_name(outside));
            assert!(!piece.in_way(landing, 0, 1) && !piece.in_way(landing, 1, 0), "{id:?}'s landing is in its sweep");
            let (_, doorway, out, ..) = doorways()[usize::from(id.0)].clone();
            let away = (Vec2::new(landing.x, landing.z) - Vec2::new(doorway.x, doorway.z)).dot(out);
            assert!((1.0..3.0).contains(&away), "{id:?}'s landing is {away} m out");
        }
    }

    /// No Spawn Point, Buyable, Box Location, chalk outline or Trap is in a sweep, and no Prop is.
    #[test]
    fn nothing_placed_is_in_a_quarantine_doors_sweep() {
        let layout = sanatorium();
        for (what, at) in placed_things() {
            for (id, piece) in pieces(layout) {
                assert!(!piece.in_way(at, 0, 1) && !piece.in_way(at, 1, 0), "{what} is in {id:?}'s sweep");
            }
        }
        for prop in layout.props {
            let feet = Vec3::new(prop.at.x, crate::maps::map::MapId::Sanatorium.layout().floor(prop.zone), prop.at.z);
            let half = Vec2::new(prop.size.x, prop.size.z) / 2.0;
            for (id, piece) in pieces(layout) {
                for corner in [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, 1.0), Vec2::ZERO] {
                    let at = feet + Vec3::new(corner.x * half.x, 0.0, corner.y * half.y);
                    assert!(!piece.in_way(at, 0, 1), "a Prop of the {} is in {id:?}'s sweep", crate::maps::map::MapId::Sanatorium.layout().zone_name(prop.zone));
                }
            }
        }
    }

    /// Each doorway's nodes chain a Door edge to a Rest edge, and no path node sits on a Leaf.
    #[test]
    fn the_doorway_nodes_chain_a_door_edge_to_a_rest_edge_and_no_node_sits_on_a_leaf() {
        let layout = sanatorium();
        let graph = NavGraph::new(MapId::Sanatorium);
        for (id, piece) in pieces(layout) {
            let (outside, inside) = piece.door.unwrap();
            let rest: Vec<_> = graph.edges.iter().filter(|edge| edge.gate == Gate::Rest(id, 0)).collect();
            assert_eq!(rest.len(), 1, "{id:?}");
            let (doorway, far) = (&graph.nodes[rest[0].from], &graph.nodes[rest[0].to]);
            assert_eq!((doorway.zone, far.zone), (Some(outside), Some(inside)), "{id:?}");
            let door_edges = graph.edges.iter().filter(|edge| matches!(edge.gate, Gate::Door(a, b) if (a, b) == (outside, inside)) && edge.to == rest[0].from).count();
            assert_eq!(door_edges, 1, "{id:?}'s landing reaches its doorway node through the gate Door");
            for node in &graph.nodes {
                for rest in piece.rests {
                    for (leaf, &yaw) in piece.leaves.iter().zip(rest.at) {
                        assert!(!leaf.over(node.at, yaw, 0.0), "{} is on a Leaf of {id:?}", node.name);
                    }
                }
            }
        }
        assert_eq!(graph.edges.iter().filter(|edge| matches!(edge.gate, Gate::Rest(..))).count(), 6);
    }

    /// Every Zone of the Map wears a Material Set, and so does its outside (grass and white render gone green).
    #[test]
    fn every_sanatorium_zone_has_a_material_set() {
        use crate::maps::map::{materials, textures::Material};
        for &zone in sanatorium().ids() {
            assert!(materials(MapId::Sanatorium, Some(zone)).is_some(), "{} has no Material Set", crate::maps::map::MapId::Sanatorium.layout().zone_name(zone));
        }
        let outside = sanatorium().outside.expect("the Sanatorium has an outside");
        assert_eq!((outside.floor, outside.wall), (Material::GrassGround, Material::WornMossyPlasterwall));
    }

    /// Two Zones that are joined (by a Door or a fixed archway) differ in the family of their floor or their wall.
    #[test]
    fn sanatorium_joined_neighbours_differ_in_floor_or_wall_family() {
        use crate::maps::map::materials;
        let mut joins: Vec<(ZoneId, ZoneId)> = NavGraph::new(MapId::Sanatorium)
            .edges
            .iter()
            .filter_map(|edge| match edge.gate {
                Gate::Door(a, b) => Some((a, b)),
                _ => None,
            })
            .collect();
        joins.extend(fixed_joins());
        assert!(joins.len() >= 18, "only {} joins", joins.len());
        for (a, b) in joins {
            let (ma, mb) = (materials(MapId::Sanatorium, Some(a)).unwrap(), materials(MapId::Sanatorium, Some(b)).unwrap());
            assert!(
                ma.floor.family() != mb.floor.family() || ma.wall.family() != mb.wall.family(),
                "{} and {} share floor and wall families",
                crate::maps::map::MapId::Sanatorium.layout().zone_name(a),
                crate::maps::map::MapId::Sanatorium.layout().zone_name(b)
            );
        }
    }
}

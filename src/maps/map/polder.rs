//! The Polder Map: a canal town behind a sea dyke, in 16 Zones. Two Canals cross it east to west,
//! the Town Canal and the Harbour, and a twin lock in the middle joins them, with Pack-a-Punch on
//! its island. The town is at y 0 and the dyke's crest at y 4, with the sea beyond (+z).
//!
//! Its water is the Tide's: three Canals (the Town Canal, the Harbour and the Sea) at -1.7, -1.1
//! and -0.4 for Low, Mid and High. A Canal is Deep everywhere but at its four Fords, where the
//! channel (-2.2) can be waded at Low and the berms (-1.6) at Mid. The four Swing Bridges and the
//! two Lock Gates (the Inland Gate in the West Chamber, the Sea Gate in the East) are Shifting
//! Pieces: the bridges are turned by Levers and the gates by the Tide, so exactly one gate top is
//! a walkway onto the island at each phase.
//!
//! - South bank: the Town Square (start), the Weigh House, the Brewery, the Cheese Market and the
//!   Almshouse Court.
//! - Between the Canals: the Windmill, the Warehouse, the Lock Yard, the Sluice House (the island,
//!   Pack-a-Punch), the Toll Quay, the Shipyard and the Coal Yard.
//! - North bank: the Herring Quay and the Customs House.
//! - The dyke (y 4): the Dyke Road and the Pumping Station (the Power).
//!
//! Three ways climb the dyke, each owned by the Zone at its top with its Door at the foot: the
//! Windmill Ramp (D11), the Dyke Steps (D12) and the Coal Stair (PD3). Three drops run beside those
//! Doors, each a `Gate::DoorDrop`, never a fixed join. The Humpback Bridge is the one fixed way
//! over the Town Canal.
//!
//! It is a Map File, `assets/maps/polder/map.ron`. This names what is in it for the tests, which
//! `the_names_the_tests_use_are_the_files` holds to it, and holds the Map to what it promises.

#[allow(dead_code, reason = "every Zone is named, whether or not a test wants it")]
pub(crate) mod zones;

/// The places other tests name the Polder's path nodes by: its graph is generated, so they are
/// found by where they are, the node nearest this spot.
#[cfg(test)]
pub(crate) fn spot(name: &str) -> bevy::math::Vec3 {
    let (x, y, z) = match name {
        "mb_pi" => (-22.0, 0.0, -13.8),
        "mb_far" => (-22.0, 0.0, 1.5),
        "pap_foot" => (0.0, 0.0, 15.4),
        "pap_top" => (0.0, 0.6, 12.6),
        "pap_p" => (0.0, 0.6, 10.4),
        "pd1_w" => (-13.5, 0.0, 2.5),
        "pd1_b" => (-4.0, 0.0, 2.5),
        "pd2_w" => (13.5, 0.0, 21.5),
        "pd2_b" => (4.0, 0.0, 21.5),
        "f43_bow" => (-46.5, -1.6, -9.2),
        "f43_boe" => (-39.5, -1.6, -9.2),
        "f43_ot" => (-43.0, 0.0, -14.0),
        "f26_ot" => (26.0, 0.0, -14.0),
        "f48_ot" => (-48.0, 0.0, 38.0),
        "f47_ot" => (47.0, 0.0, 38.0),
        _ => panic!("the Polder has no spot called {name}"),
    };
    bevy::math::Vec3::new(x, y, z)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use bevy::prelude::*;

    use super::zones;
    use crate::enemies::nav::Gate;
    use crate::maps::map::{Layout, MapId, STOREY};
    use crate::maps::zone::ZoneId;
    use crate::storage::map_file::load::MapSource;
    use crate::storage::map_file::model::DoorKind;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};
    use crate::tuning::LAMP_REACH;

    const GROUND: f32 = 0.0;
    const CREST: f32 = STOREY;

    fn polder() -> &'static Layout {
        MapId::Polder.layout()
    }

    fn file() -> &'static crate::maps::map::file::FileMap {
        MapId::Polder.layout().file.expect("the Polder is a Map File")
    }

    #[test]
    fn the_polder_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("b49e6df2-649f-4510-a6fd-71d78343f37b"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Polder");
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Polder);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Polder").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/polder");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let report = loaded.validate();
        let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let names: Vec<(&str, f32, Vec3, Vec3)> = polder().zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
    }

    /// The Doors the Map has always had, each with its Zones in the order that picks its frame's
    /// paint, and the four Swing Bridges' and the two Lock Gates' Doors as gates that join nothing.
    #[test]
    fn each_door_costs_and_names_its_zones_as_it_always_has() {
        use zones::*;
        let doors: Vec<_> = file().geometry.doors.iter().map(|door| (door.joins.expect("a Door joins Zones"), door.cost, door.kind)).collect();
        let bought = |a, b, cost| ((a, b), cost, DoorKind::Bought);
        let power = |a, b| ((a, b), 0, DoorKind::Power);
        assert_eq!(
            doors,
            [
                bought(TOWN_SQUARE, ALMSHOUSE_COURT, 1000),
                bought(CHEESE_MARKET, ALMSHOUSE_COURT, 1000),
                bought(WEIGH_HOUSE, BREWERY, 1000),
                bought(TOWN_SQUARE, WEIGH_HOUSE, 750),
                bought(TOWN_SQUARE, CHEESE_MARKET, 750),
                // The Swing Bridges' gates, which join nothing themselves.
                bought(TOWN_SQUARE, LOCK_YARD, 1250),
                bought(CHEESE_MARKET, SHIPYARD, 1250),
                bought(WEIGH_HOUSE, WAREHOUSE, 1000),
                bought(CHEESE_MARKET, TOLL_QUAY, 1000),
                bought(BREWERY, WINDMILL, 1250),
                bought(WINDMILL, WAREHOUSE, 1000),
                bought(WAREHOUSE, LOCK_YARD, 1000),
                bought(TOLL_QUAY, SHIPYARD, 1000),
                bought(SHIPYARD, COAL_YARD, 1250),
                bought(CUSTOMS_HOUSE, COAL_YARD, 1000),
                bought(HERRING_QUAY, CUSTOMS_HOUSE, 1000),
                bought(HERRING_QUAY, WAREHOUSE, 1000),
                bought(CUSTOMS_HOUSE, SHIPYARD, 1000),
                bought(LOCK_YARD, HERRING_QUAY, 1250),
                bought(TOLL_QUAY, CUSTOMS_HOUSE, 1250),
                power(LOCK_YARD, SLUICE_HOUSE),
                power(TOLL_QUAY, SLUICE_HOUSE),
                bought(WINDMILL, DYKE_ROAD, 1250),
                bought(HERRING_QUAY, DYKE_ROAD, 1500),
                power(COAL_YARD, PUMPING_STATION),
                bought(DYKE_ROAD, PUMPING_STATION, 1500),
            ]
        );
    }

    /// The four bridges' and two lock gates' Doors guard a Piece: they are gates in the world.
    #[test]
    fn the_bridges_and_lock_gates_have_gate_doors() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;

        let mut sim = Sim::on(MapId::Polder, 60.0, |_| {});
        let doors: Vec<(Option<(ZoneId, ZoneId)>, Option<(ZoneId, ZoneId)>)> = sim.world_mut().run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.joins, door.gate)).collect::<Vec<_>>()).unwrap();
        assert_eq!(doors.iter().filter(|door| door.1.is_some()).count(), 6);
        assert!(doors.iter().filter(|door| door.1.is_some()).all(|door| door.0.is_none()));
        let guards: Vec<_> = polder().shifting.iter().filter_map(|piece| piece.door).collect();
        assert_eq!(guards.len(), 6);
        for guard in guards {
            assert!(doors.iter().any(|door| door.1 == Some(guard)), "{guard:?}");
        }
    }

    #[test]
    fn sixteen_zones_starting_in_the_town_square_centred_on_the_origin() {
        assert_eq!(polder().ids().len(), 16);
        assert_eq!(polder().start_zone(), zones::TOWN_SQUARE);
        assert_eq!(polder().plan, (Vec2::new(-80.0, -56.0), Vec2::new(80.0, 66.0)));
        assert_eq!((crate::maps::map::MapId::Polder.layout().floor(zones::DYKE_ROAD), crate::maps::map::MapId::Polder.layout().floor(zones::PUMPING_STATION), crate::maps::map::MapId::Polder.layout().floor(zones::TOWN_SQUARE)), (CREST, CREST, GROUND));
    }

    /// 23 bought Doors and 3 Power Doors, and the cheapest way to the Power costs 5500.
    #[test]
    fn twenty_three_bought_doors_three_power_doors_and_5500_to_the_power() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;

        let mut sim = Sim::on(MapId::Polder, 60.0, |_| {});
        let doors: Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> = sim
            .world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.route(), door.price)).collect::<Vec<_>>())
            .unwrap();
        assert_eq!(doors.len(), 26);
        assert_eq!(doors.iter().filter(|(_, price)| price.is_none()).count(), 3);
        let mut cost: HashMap<ZoneId, u64> = HashMap::from([(zones::TOWN_SQUARE, 0)]);
        for _ in 0..16 {
            for &(joins, price) in &doors {
                let (Some((a, b)), Some(price)) = (joins, price) else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    let Some(&here) = cost.get(&from) else { continue };
                    let best = cost.entry(to).or_insert(u64::MAX);
                    *best = (*best).min(here + price);
                }
            }
        }
        assert_eq!(cost[&zones::PUMPING_STATION], 5500);
    }

    #[test]
    fn thirty_barriers_no_risers_or_vents_and_a_hellhound_spawn_in_every_zone() {
        assert_eq!(MapId::Polder.barriers().count(), 30);
        assert!(polder().risers.is_empty() && polder().vents.is_empty());
        assert!(polder().sections.is_empty() && polder().generators.is_empty() && !polder().dark());
        assert_eq!(polder().hellhound_spawns.len(), 19);
        for &zone in polder().ids() {
            let want = if matches!(zone, zones::TOWN_SQUARE | zones::HERRING_QUAY | zones::SHIPYARD) { 2 } else { 1 };
            assert_eq!(polder().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), want, "{}", crate::maps::map::MapId::Polder.layout().zone_name(zone));
        }
        let specials: Vec<ZoneId> = polder().special_spawns.iter().map(|&(zone, _)| zone).collect();
        assert_eq!(specials, [zones::TOWN_SQUARE, zones::HERRING_QUAY, zones::SHIPYARD, zones::DYKE_ROAD]);
        let boxes: Vec<ZoneId> = MapId::Polder.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(boxes, [zones::BREWERY, zones::ALMSHOUSE_COURT, zones::WAREHOUSE, zones::SHIPYARD, zones::CUSTOMS_HOUSE, zones::COAL_YARD]);
    }

    /// The three drops are one-way edges gated on the Door beside each, and none is a fixed join.
    #[test]
    fn three_drops_each_gated_on_the_door_beside_it() {
        assert!(polder().fixed_joins.is_empty());
        let mut drops: Vec<(ZoneId, ZoneId)> = polder()
            .nav_edges
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::DoorDrop(a, b) => Some((a.min(b), a.max(b))),
                _ => None,
            })
            .collect();
        drops.sort();
        drops.dedup();
        assert_eq!(drops, [(zones::WINDMILL, zones::DYKE_ROAD), (zones::COAL_YARD, zones::PUMPING_STATION), (zones::HERRING_QUAY, zones::DYKE_ROAD)].map(|(a, b)| (a, b)).into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>());
    }

    /// Each Ford's channel is Shallow at Low and Deep above, its berms dry at Low, Shallow at Mid
    /// and Deep at High, and every Deep reach is Deep at every level.
    #[test]
    fn the_fords_can_be_waded_at_their_levels_and_the_reaches_never() {
        use crate::maps::map::{TideLevel, Wading, water_at};
        let at = |level, x: f32, y: f32, z: f32| water_at(polder(), level, Vec3::new(x, y, z));
        for (x, z) in [(-47.0, -6.0), (22.0, -6.0), (-52.0, 30.0), (43.0, 30.0)] {
            assert_eq!(at(TideLevel::Low, x, -2.2, z), Some(Wading::Shallow), "the channel at {x}, {z}");
            assert_eq!(at(TideLevel::Mid, x, -2.2, z), Some(Wading::Deep));
            assert_eq!(at(TideLevel::High, x, -2.2, z), Some(Wading::Deep));
        }
        for (x, z) in [(-47.0, -10.25), (22.5, -10.25), (-51.5, 34.25), (51.0, 34.25)] {
            assert_eq!(at(TideLevel::Low, x, -1.6, z), None, "the berm at {x}, {z} is dry at Low");
            assert_eq!(at(TideLevel::Mid, x, -1.6, z), Some(Wading::Shallow));
            assert_eq!(at(TideLevel::High, x, -1.6, z), Some(Wading::Deep));
        }
        for level in TideLevel::ALL {
            for (x, z) in [(-60.0, -6.0), (0.0, -6.0), (10.0, 30.0), (-9.0, 12.0), (0.0, 63.0)] {
                assert_eq!(at(level, x, -4.5, z), Some(Wading::Deep), "the reach at {x}, {z} at {level:?}");
            }
        }
        assert!(polder().water.iter().all(|pool| matches!(pool.level, crate::maps::map::Level::Canal(_))));
        assert_eq!(polder().canals().len(), 3);
    }

    /// Every dry point of an indoor Zone's floor, clear of walls, is within reach of a lamp.
    #[test]
    fn every_dry_point_of_an_indoor_zone_is_within_reach_of_a_lamp() {
        for &zone in polder().ids().iter().filter(|&&zone| polder().indoor(zone)) {
            let (lo, hi) = crate::maps::map::MapId::Polder.layout().volume(zone);
            let lamps: Vec<Vec2> = polder().lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let mut x = lo.x + 1.0;
            while x < hi.x - 1.0 {
                let mut z = lo.z + 1.0;
                while z < hi.z - 1.0 {
                    let dry = !polder().sunken.iter().any(|s| s.depth >= 1.5 && x >= s.min.x && x <= s.max.x && z >= s.min.y && z <= s.max.y);
                    if dry {
                        let nearest = lamps.iter().map(|lamp| lamp.distance(Vec2::new(x, z))).fold(f32::MAX, f32::min);
                        assert!(nearest <= LAMP_REACH, "({x}, {z}) in {zone:?} is {nearest} m from a lamp");
                    }
                    z += 0.5;
                }
                x += 0.5;
            }
        }
    }

    /// Whether two footprints overlap across the floor (touching along a wall doesn't).
    fn overlap((a_min, a_max): (Vec2, Vec2), (b_min, b_max): (Vec2, Vec2)) -> bool {
        a_min.cmplt(b_max).all() && b_min.cmplt(a_max).all()
    }

    /// An Infill stays clear of the water at every Tide level (every Pool and Sunken floor here is
    /// at its fullest extent, which the Tide only ever fills to), and clear of every Swing Bridge
    /// and Lock Gate Leaf wherever it rests and of the landings at its ends.
    #[test]
    fn every_infill_keeps_clear_of_the_water_at_every_tide_and_of_the_bridges() {
        let mut bad = Vec::new();
        for infill in polder().infills {
            let at = (infill.min, infill.max);
            let what = format!("the Infill at {}..{} in {}", infill.min, infill.max, crate::maps::map::MapId::Polder.layout().zone_name(infill.zone));
            for pool in polder().water {
                if overlap(at, (pool.min, pool.max)) {
                    bad.push(format!("{what} stands in the water at {}..{}", pool.min, pool.max));
                }
            }
            for sunken in polder().sunken {
                if overlap(at, (sunken.min, sunken.max)) {
                    bad.push(format!("{what} stands in the sunken floor at {}..{}", sunken.min, sunken.max));
                }
            }
            for piece in polder().shifting.iter() {
                for (i, leaf) in piece.leaves.iter().enumerate() {
                    for rest in piece.rests {
                        let yaw = rest.at[i];
                        let centre = leaf.centre(yaw);
                        let (c, n) = (yaw.cos().abs(), yaw.sin().abs());
                        let half = Vec2::new(c * leaf.size.x + n * leaf.size.z, n * leaf.size.x + c * leaf.size.z) / 2.0;
                        // A metre of landing all round the Leaf.
                        let reach = half + Vec2::ONE;
                        let middle = Vec2::new(centre.x, centre.z);
                        if overlap(at, (middle - reach, middle + reach)) {
                            bad.push(format!("{what} is in the way of a Leaf at {centre}"));
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

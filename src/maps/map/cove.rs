//! The Cove Map: a cliffside town on four levels, a storey apart, climbed by stairs from the beach
//! to a lighthouse on the cliff top. The sea lies to the south (-z) and the cliff climbs north.
//! Three Ziplines run from the lookouts.
//!
//! - The Shore (y 0): the Sea Cave, the Shingle, the Strand and the Boathouse, side by side along
//!   the sea wall. A Run starts on the Strand.
//! - The Lower Town (y 4): the Washhouse, the Lower Lane, the Fish Market and the Taverna.
//! - The Upper Town (y 8): the Chapel, the Piazza, the Upper Lane and the Pensione.
//! - The Headland (y 12): the Lighthouse, the Lighthouse Yard, the Keeper's Cottage and the Battery.
//!
//! Seven flights of stairs climb from level to level. Each is owned by the Zone at its top: a
//! sunken well in that Zone's floor, a storey deep, with the flight rising out of it and its Door
//! at the foot, in the wall between the two levels. Five drops run beside five of those Doors, and
//! each is a one-way path-node edge gated on the Door beside it (`Gate::DoorDrop`), never a fixed
//! join, so a drop never wakes a Zone no Player has opened. Three towers (the Lighthouse, the
//! Chapel's bell tower and the Pensione) climb on from their Zone's floor to a lookout.
//!
//! The Power Switch is at the foot of the Lighthouse. Pack-a-Punch is in the Sea Cave, behind the
//! Power Door from the Shingle. Zombies come in only through Barriers: every window opens onto a
//! walled pocket of floor outside it.
//!
//! The whole Map is centred on the world's origin along x (ADR 0009).
//!
//! The Cove is a Map File, `assets/maps/cove/map.ron`. This names what is in it for the tests,
//! which `the_names_the_tests_use_are_the_files` holds to the file, and holds the Map to what it
//! promises.

#[allow(dead_code, reason = "every Zone is named, whether or not a test wants it")]
pub mod zones;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use bevy::prelude::*;

    use super::zones;
    use crate::enemies::nav::Gate;
    use crate::enemies::sapper::SapperTiming;
    use crate::maps::map::{Layout, MapId, STOREY, Slope, materials};
    use crate::maps::zone::ZoneId;
    use crate::storage::map_file::load::MapSource;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};
    use crate::tuning::LAMP_REACH;

    const SHORE: f32 = 0.0;
    const LOWER: f32 = STOREY;
    const UPPER: f32 = 2.0 * STOREY;
    const HEAD: f32 = 3.0 * STOREY;

    const fn at(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }

    fn cove() -> &'static Layout {
        MapId::Cove.layout()
    }

    fn file() -> &'static crate::maps::map::file::FileMap {
        cove().file.expect("the Cove is a Map File")
    }

    #[test]
    fn the_cove_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("88d0c21b-5e12-4af8-aa7d-72f45b6ee4e7"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Cove");
        assert_eq!(crate::tour::views(file.map.id).len(), cove().tour.len());
        assert!(!cove().tour.is_empty());
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Cove);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Cove").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/cove");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let errors: Vec<String> = loaded.validate().errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let names: Vec<(&str, f32, Vec3, Vec3)> = cove().zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
    }

    /// The Cove's three Ziplines run from the lantern gallery, the belfry and the roof garden.
    #[test]
    fn its_ziplines_leave_the_lookouts_for_the_zones_below() {
        let lines: Vec<_> = cove().ziplines.iter().map(|line| (line.zone, line.from, line.to, line.lands_in)).collect();
        assert_eq!(
            lines,
            [
                (zones::LIGHTHOUSE, at(-40.4, HEAD + 2.0 * STOREY, 60.0), at(-31.0, HEAD, 61.5), zones::LIGHTHOUSE_YARD),
                (zones::CHAPEL, at(-40.4, UPPER + 2.0 * STOREY, 40.6), at(-17.0, UPPER, 35.0), zones::PIAZZA),
                (zones::PENSIONE, at(32.5, UPPER + STOREY, 24.3), at(32.5, LOWER, 12.0), zones::TAVERNA),
            ]
        );
    }

    /// The surf and the sea: 24 pools, all Still at the level of the beach, the shallow ones a film
    /// deep and the sea 3 m, and a Wading Point for each of the eight shallows a Zombie can rise in.
    #[test]
    fn its_water_is_the_surf_and_the_sea() {
        let layout = cove();
        assert_eq!(layout.water.len(), 24);
        assert_eq!(layout.wading.len(), 8);
        assert_eq!(layout.water.iter().filter(|pool| pool.depth(&[], Default::default()) > 1.0).count(), 12);
        assert!(layout.water.iter().all(|pool| pool.surface(&[], Default::default()) == SHORE + if pool.zone == zones::WASHHOUSE { STOREY } else { 0.0 }));
    }

    /// Every point of an indoor Zone's floor, clear of its walls, is within `LAMP_REACH` of a lamp
    /// in that Zone, so each reads wholly lit; the outdoor Zones have no lamps.
    #[test]
    fn every_point_of_an_indoor_cove_floor_is_within_reach_of_a_lamp_in_its_zone() {
        let layout = cove();
        assert!(layout.roofed);
        for &zone in layout.ids().iter().filter(|&&zone| layout.indoor(zone)) {
            let (lo, hi) = crate::maps::map::MapId::Cove.layout().volume(zone);
            let (lo, hi) = (Vec2::new(lo.x + 1.0, lo.z + 1.0), Vec2::new(hi.x - 1.0, hi.z - 1.0));
            let lamps: Vec<Vec2> = layout.lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let (nx, nz) = (((hi.x - lo.x) / 0.25).ceil().max(1.0) as u32, ((hi.y - lo.y) / 0.25).ceil().max(1.0) as u32);
            for i in 0..=nx {
                for j in 0..=nz {
                    let at = Vec2::new(lo.x + (hi.x - lo.x) * i as f32 / nx as f32, lo.y + (hi.y - lo.y) * j as f32 / nz as f32);
                    let nearest = lamps.iter().map(|lamp| lamp.distance(at)).fold(f32::MAX, f32::min);
                    assert!(nearest <= LAMP_REACH, "{at} in {zone:?} is {nearest} m from its nearest lamp");
                }
            }
        }
        for &zone in layout.outdoor {
            assert!(layout.lamps.iter().all(|(lamp, _)| *lamp != zone), "{zone:?} is under the sun");
        }
    }

    /// Every Zone has a Material Set, neighbours differ, and the Look has its golden-hour sky.
    #[test]
    fn every_cove_zone_has_a_set_and_the_cove_a_golden_sky() {
        let layout = cove();
        for &zone in layout.ids() {
            assert!(materials(MapId::Cove, Some(zone)).is_some(), "{zone:?} has no Material Set");
        }
        assert_eq!(layout.look, crate::maps::look::GOLDEN_HOUR);
        assert!(layout.look.sky_map.is_some());
        let (a, b) = (materials(MapId::Cove, Some(zones::STRAND)).unwrap(), materials(MapId::Cove, Some(zones::SHINGLE)).unwrap());
        assert!(a.floor != b.floor && a.wall != b.wall);
    }

    /// The Cove's 16 Zones are on four levels, a storey apart, and a Run starts on the Strand.
    #[test]
    fn sixteen_zones_on_four_levels_starting_on_the_strand() {
        assert_eq!(cove().ids().len(), 16);
        assert_eq!(cove().start_zone(), zones::STRAND);
        let levels = [
            (SHORE, [zones::SEA_CAVE, zones::SHINGLE, zones::STRAND, zones::BOATHOUSE]),
            (LOWER, [zones::WASHHOUSE, zones::LOWER_LANE, zones::FISH_MARKET, zones::TAVERNA]),
            (UPPER, [zones::CHAPEL, zones::PIAZZA, zones::UPPER_LANE, zones::PENSIONE]),
            (HEAD, [zones::LIGHTHOUSE, zones::LIGHTHOUSE_YARD, zones::KEEPERS_COTTAGE, zones::BATTERY]),
        ];
        for (level, zones) in levels {
            for zone in zones {
                assert_eq!(MapId::Cove.layout().floor(zone), level, "{}", crate::maps::map::MapId::Cove.layout().zone_name(zone));
                assert!(cove().ids().contains(&zone));
            }
        }
    }

    #[test]
    fn the_cove_is_centred_on_the_origin() {
        let (min, max) = cove().plan;
        assert_eq!((min.x + max.x) / 2.0, 0.0);
    }

    /// The Doors, by the two Zones they join, and what each costs: `None` for the Power Door.
    fn prices() -> HashMap<(ZoneId, ZoneId), Option<u64>> {
        HashMap::from([
            ((zones::STRAND, zones::BOATHOUSE), Some(750)),
            ((zones::STRAND, zones::FISH_MARKET), Some(750)),
            ((zones::STRAND, zones::SHINGLE), Some(1000)),
            ((zones::SHINGLE, zones::SEA_CAVE), None),
            ((zones::BOATHOUSE, zones::TAVERNA), Some(1000)),
            ((zones::FISH_MARKET, zones::TAVERNA), Some(1000)),
            ((zones::FISH_MARKET, zones::LOWER_LANE), Some(750)),
            ((zones::SHINGLE, zones::LOWER_LANE), Some(1000)),
            ((zones::LOWER_LANE, zones::WASHHOUSE), Some(1000)),
            ((zones::WASHHOUSE, zones::CHAPEL), Some(1250)),
            ((zones::FISH_MARKET, zones::PIAZZA), Some(1250)),
            ((zones::CHAPEL, zones::PIAZZA), Some(1000)),
            ((zones::PIAZZA, zones::UPPER_LANE), Some(1000)),
            ((zones::UPPER_LANE, zones::PENSIONE), Some(1000)),
            ((zones::UPPER_LANE, zones::BATTERY), Some(1250)),
            ((zones::CHAPEL, zones::LIGHTHOUSE_YARD), Some(1250)),
            ((zones::LIGHTHOUSE_YARD, zones::KEEPERS_COTTAGE), Some(1000)),
            ((zones::KEEPERS_COTTAGE, zones::BATTERY), Some(1000)),
            ((zones::LIGHTHOUSE_YARD, zones::LIGHTHOUSE), Some(1250)),
        ])
    }

    fn same_join(a: (ZoneId, ZoneId), b: (ZoneId, ZoneId)) -> bool {
        a == b || a == (b.1, b.0)
    }

    /// The 18 bought Doors are at the layout's prices, with the Power Door into the Sea Cave, and
    /// the cheapest way from the start to the Power costs 5500.
    #[test]
    fn eighteen_bought_doors_and_a_power_door_and_five_and_a_half_thousand_to_the_power() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;

        let prices = prices();
        let mut sim = Sim::on(MapId::Cove, 60.0, |_| {});
        let doors: Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> = sim
            .world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.joins, door.price)).collect::<Vec<_>>())
            .unwrap();
        assert_eq!(doors.len(), 19);
        assert_eq!(doors.iter().filter(|(_, price)| price.is_none()).count(), 1, "one Power Door");
        for (joins, price) in doors {
            let joins = joins.expect("every Door joins two Zones");
            let want = prices.iter().find(|&(&join, _)| same_join(join, joins)).map(|(_, &price)| price);
            assert_eq!(Some(price), want, "the Door between {} and {}", crate::maps::map::MapId::Cove.layout().zone_name(joins.0), crate::maps::map::MapId::Cove.layout().zone_name(joins.1));
        }

        // The cheapest bought way from the Strand to the Lighthouse.
        let mut cost: HashMap<ZoneId, u64> = HashMap::from([(zones::STRAND, 0)]);
        for _ in 0..16 {
            for (&(a, b), price) in &prices {
                let Some(price) = price else { continue };
                for (from, to) in [(a, b), (b, a)] {
                    let Some(&here) = cost.get(&from) else { continue };
                    let best = cost.entry(to).or_insert(u64::MAX);
                    *best = (*best).min(here + price);
                }
            }
        }
        assert_eq!(cost[&zones::LIGHTHOUSE], 5500);
        // Pack-a-Punch needs the Shingle too.
        assert_eq!(cost[&zones::SHINGLE], 1000);
    }

    /// Seven flights of stairs, each in a well in the floor of the Zone at its top, a storey deep,
    /// with its Door at the foot, in the wall between the levels.
    #[test]
    fn seven_flights_of_stairs_each_owned_by_the_zone_at_its_top() {
        let wells: Vec<_> = cove().sunken.iter().filter(|sunken| sunken.depth == STOREY).collect();
        assert_eq!(wells.len(), 7);
        let flights: Vec<&Slope> = cove().slopes.iter().filter(|slope| slope.rise >= STOREY && slope.foot.y + slope.rise == MapId::Cove.layout().floor(slope.zone)).collect();
        assert_eq!(flights.len(), 7);
        for well in wells {
            let flight = flights
                .iter()
                .find(|slope| slope.zone == well.zone && (slope.foot.x - (well.min.x + well.max.x) / 2.0).abs() < 0.01)
                .expect("a flight in each well");
            assert_eq!(well.depth, STOREY);
            // It climbs out of the well's bottom at the Door end, and tops out where the well ends.
            assert_eq!(flight.foot.y, MapId::Cove.layout().floor(well.zone) - well.depth);
            assert!((flight.foot.z + flight.run - well.max.y).abs() < 0.01, "{}", crate::maps::map::MapId::Cove.layout().zone_name(well.zone));
        }
    }

    /// Zombies come in only through Barriers: 27, with no Risers and no Vents, and each Zone has
    /// the ones the layout gives it.
    #[test]
    fn twenty_seven_barriers_and_no_risers_or_vents() {
        assert!(cove().risers.is_empty());
        assert!(cove().vents.is_empty());
        assert_eq!(MapId::Cove.barriers().count(), 27);
        let counts = [
            (zones::STRAND, 2),
            (zones::BOATHOUSE, 1),
            (zones::SHINGLE, 1),
            (zones::SEA_CAVE, 0),
            (zones::FISH_MARKET, 2),
            (zones::TAVERNA, 2),
            (zones::LOWER_LANE, 2),
            (zones::WASHHOUSE, 1),
            (zones::CHAPEL, 2),
            (zones::PIAZZA, 3),
            (zones::UPPER_LANE, 2),
            (zones::PENSIONE, 2),
            (zones::LIGHTHOUSE_YARD, 2),
            (zones::LIGHTHOUSE, 1),
            (zones::KEEPERS_COTTAGE, 2),
            (zones::BATTERY, 2),
        ];
        for (zone, want) in counts {
            let count = MapId::Cove.barriers().filter(|barrier| MapId::Cove.layout().windows[usize::from(barrier.0)].0 == zone).count();
            assert_eq!(count, want, "{} has {count} Barriers", crate::maps::map::MapId::Cove.layout().zone_name(zone));
        }
        assert_eq!(cove().sapper.first, SapperTiming::DEFAULT.first);
        assert!(cove().sections.is_empty() && cove().generators.is_empty() && !cove().dark());
    }

    /// A Hellhound Spawn Point in every Zone, two each on the Strand, the Piazza and the Lighthouse
    /// Yard, and specials on the Strand, the Piazza, the Lighthouse Yard and the Battery.
    #[test]
    fn hellhounds_in_every_zone_and_specials_in_four() {
        for &zone in cove().ids() {
            let want = if matches!(zone, zones::STRAND | zones::PIAZZA | zones::LIGHTHOUSE_YARD) { 2 } else { 1 };
            assert_eq!(cove().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), want, "{}", crate::maps::map::MapId::Cove.layout().zone_name(zone));
        }
        let mut specials: Vec<ZoneId> = cove().special_spawns.iter().map(|&(zone, _)| zone).collect();
        specials.sort_by_key(|zone| zone.0);
        let mut want = vec![zones::STRAND, zones::PIAZZA, zones::LIGHTHOUSE_YARD, zones::BATTERY];
        want.sort_by_key(|zone| zone.0);
        assert_eq!(specials, want);
    }

    /// Six Box Locations, starting in the Taverna, none on the Shore, in the Sea Cave or the Lighthouse.
    #[test]
    fn six_box_locations_starting_in_the_taverna() {
        let zones: Vec<ZoneId> = MapId::Cove.layout().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(zones, [zones::TAVERNA, zones::WASHHOUSE, zones::PIAZZA, zones::PENSIONE, zones::KEEPERS_COTTAGE, zones::BATTERY]);
    }

    /// The five drops are one-way edges gated on the Door beside each: each joins two Zones
    /// that a Door in the graph also joins, and none is a fixed join.
    #[test]
    fn five_drops_each_gated_on_the_door_beside_it() {
        assert!(cove().fixed_joins.is_empty(), "{:?}", cove().fixed_joins);
        let drops: Vec<(ZoneId, ZoneId)> = cove()
            .nav_edges
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::DoorDrop(a, b) => Some((a, b)),
                _ => None,
            })
            .collect();
        // The generated graph drops along the width of each flight's well: several edges, five pairs of Zones.
        let mut pairs: Vec<(u8, u8)> = drops.iter().map(|&(a, b)| (a.0.min(b.0), a.0.max(b.0))).collect();
        pairs.sort_unstable();
        pairs.dedup();
        assert_eq!(pairs.len(), 5, "{pairs:?}");
        let prices = prices();
        for drop in drops {
            assert!(prices.keys().any(|&join| same_join(join, drop)), "no Door beside the drop between {} and {}", crate::maps::map::MapId::Cove.layout().zone_name(drop.0), crate::maps::map::MapId::Cove.layout().zone_name(drop.1));
        }
    }

    /// The Cove's ways round: up the stairs from the beach, round the Piazza's fountain, and up
    /// the towers. A Zombie walks every one to the Player.
    #[test]
    fn a_zombie_follows_the_player_round_every_way_of_the_cove() {
        use crate::enemies::zombie::headless::follows;
        let ways = [
            ("up the Sea Wall Steps", at(0.0, SHORE, -4.0), at(-10.0, LOWER, 17.0)),
            ("up the Boathouse Stair", at(27.0, SHORE, -4.0), at(20.0, LOWER, 15.5)),
            ("up the Fishermen's Steps", at(-33.0, SHORE, -4.0), at(-38.0, LOWER, 18.4)),
            ("up the Long Stair into the Piazza", at(-10.0, LOWER, 17.0), at(-8.0, UPPER, 35.8)),
            ("round the fountain", at(-28.2, UPPER, 32.0), at(-16.8, UPPER, 32.0)),
            ("up the Chapel Stair", at(-50.0, LOWER, 21.8), at(-42.0, UPPER, 35.0)),
            ("up the bell tower", at(-38.0, UPPER, 30.0), at(-43.5, UPPER + 2.0 * STOREY, 42.0)),
            ("up the Pilgrims' Stair", at(-35.0, UPPER, 42.2), at(-28.0, HEAD, 49.0)),
            ("up the Lighthouse", at(-41.8, HEAD, 54.0), at(-42.2, HEAD + 2.0 * STOREY, 61.8)),
            ("up the Cliff Stair", at(12.0, UPPER, 41.6), at(21.0, HEAD, 49.0)),
            ("up onto the guns", at(21.0, HEAD, 49.0), at(27.0, HEAD + 1.0, 58.0)),
            ("up the Pensione's roof garden", at(23.5, UPPER, 34.0), at(31.5, UPPER + STOREY, 29.5)),
            ("up onto the Pack-a-Punch shelf", at(-50.25, SHORE, 3.5), at(-50.25, SHORE + 0.6, -8.5)),
            ("onto the Fish Market's platform", at(-3.0, LOWER, 17.0), at(0.5, LOWER + 0.5, 8.4)),
        ];
        for (way, start, player) in ways {
            let (arrived, last) = follows(MapId::Cove, start, player);
            assert!(arrived, "{way}: last seen at {last}");
        }
    }
}

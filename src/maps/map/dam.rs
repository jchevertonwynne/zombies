//! The Dam is a Map File, `assets/maps/dam/map.ron`: a concrete dam on three levels, with the
//! reservoir to the north and the valley to the south. A Run starts on the Crest Road along the
//! top, the only Zone out of doors, which has two ways off it: the Tower Head at its west end and
//! the Spillway Gatehouse at its east end.
//!
//! From the Tower Head the Gate Shaft's stairs go down a storey into the Intake Gallery, and from
//! the Gatehouse the Spillway Gallery's own steps do the same. The two galleries run inside the dam
//! to the Control Room in its middle, where Pack-a-Punch stands on a dais, and on down the dam's
//! sides. The Penstock Tunnel's stairs go down from the Control Room to the Turbine Hall at the
//! foot, round its turbine deck, with the Switchgear Room off it. The Drainage Gallery runs along
//! the dam's toe under them all: from the foot of the Intake Gallery's west side, past the Turbine
//! Hall, to the foot of the Spillway Stair, so it closes a Train loop round the Control Room each
//! side.
//!
//! Every Zone but the Crest Road has a ceiling. There are no Risers: Zombies come in through
//! Barriers in the parapets, drain grates and cable ducts, each a pocket of floor walled in outside
//! its window. The Dam has no Power Switch; its Perks (but Quick Revive), Traps and Pack-a-Punch
//! wait for the Generators.
//!
//! This names what is in the file for the tests, which `the_names_the_tests_use_are_the_files`
//! holds to it, and holds the Map to what it promises.

#[allow(dead_code, reason = "every Zone is named, whether or not a test wants it")]
pub(crate) mod zones;

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use bevy::prelude::*;

    use super::zones;
    use crate::enemies::nav::Gate;
    use crate::maps::generator::SectionId;
    use crate::maps::map::{Layout, MapId, STOREY, materials};
    use crate::maps::zone::ZoneId;
    use crate::storage::map_file::load::MapSource;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};
    use crate::tuning::LAMP_REACH;

    /// The three levels: the foot, the gallery a storey up, and the crest.
    const FOOT: f32 = 0.0;
    const GALLERY: f32 = STOREY;
    const CREST: f32 = 2.0 * STOREY;
    /// The tops of the turbine deck and of the Control Room's dais.
    const DECK: f32 = 1.0;
    const DAIS: f32 = GALLERY + 0.45;

    const fn at(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }

    fn dam() -> &'static Layout {
        MapId::Dam.layout()
    }

    fn file() -> &'static crate::maps::map::file::FileMap {
        dam().file.expect("the Dam is a Map File")
    }

    #[test]
    fn the_dam_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("f76ddb27-3328-4ed5-b015-edb67062ca43"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Dam");
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Dam);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Dam").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/dam");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let report = loaded.validate();
        let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let names: Vec<(&str, f32, Vec3, Vec3)> = dam().zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
        for height in [DECK, DAIS] {
            assert!(dam().raised_floors.iter().any(|raised| raised.height == height));
        }
        let sections: Vec<SectionId> = dam().sections.iter().map(|&(section, _)| section).collect();
        assert_eq!(sections, [SectionId::IntakeTower, SectionId::SpillwayGallery, SectionId::TurbineHall]);
    }

    /// The mechanics the file turns on, with the numbers the Dam has always had.
    #[test]
    fn it_is_dark_surges_charges_and_times_its_sappers_as_it_always_has() {
        use crate::maps::darkness::Darkness;
        use crate::maps::generator::ChargeRules;
        use crate::maps::surge::SurgeRules;

        assert_eq!(dam().darkness, Some(Darkness::DEFAULT));
        assert_eq!(dam().surge, Some(SurgeRules::DEFAULT));
        assert_eq!(dam().charging, ChargeRules::DEFAULT);
        assert_eq!((dam().sapper.first.clone(), dam().sapper.gaps.clone()), (6..=8, 3..=5));
        assert!(!dam().has_power_switch());
    }

    /// Each Door names its Zones in the order that paints its frame: the first one's trim.
    #[test]
    fn each_door_names_its_zones_as_it_always_has() {
        use zones::*;
        let doors: Vec<_> = file().geometry.doors.iter().map(|door| (door.joins.expect("a Door joins Zones"), door.cost)).collect();
        assert_eq!(
            doors,
            [
                ((CREST_ROAD, TOWER_HEAD), 750),
                ((CREST_ROAD, SPILLWAY_GATEHOUSE), 750),
                ((TOWER_HEAD, GATE_SHAFT), 1000),
                ((SPILLWAY_GATEHOUSE, SPILLWAY_GALLERY), 1000),
                ((GATE_SHAFT, INTAKE_GALLERY), 1000),
                ((DRAINAGE_GALLERY, INTAKE_GALLERY), 1250),
                ((INTAKE_GALLERY, CONTROL_ROOM), 1250),
                ((SPILLWAY_GALLERY, CONTROL_ROOM), 1250),
                ((CONTROL_ROOM, PENSTOCK_TUNNEL), 1000),
                ((SPILLWAY_GALLERY, SPILLWAY_STAIR), 1000),
                ((PENSTOCK_TUNNEL, TURBINE_HALL), 1250),
                ((TURBINE_HALL, SWITCHGEAR_ROOM), 1000),
                ((TURBINE_HALL, DRAINAGE_GALLERY), 1000),
                ((SPILLWAY_STAIR, DRAINAGE_GALLERY), 1000),
            ]
        );
    }

    /// The Dam's 12 Zones stand on three levels, and a Run starts on the Crest Road, up on the
    /// crest.
    #[test]
    fn the_dam_is_twelve_zones_on_three_levels_starting_on_the_crest_road() {
        assert_eq!(dam().ids().len(), 12);
        assert_eq!(dam().start_zone(), zones::CREST_ROAD);
        let level = |zone: ZoneId| dam().floor(zone);
        assert_eq!(level(zones::CREST_ROAD), CREST);
        for zone in [zones::TOWER_HEAD, zones::SPILLWAY_GATEHOUSE] {
            assert_eq!(level(zone), CREST, "{} is on the crest", dam().zone_name(zone));
        }
        for zone in [zones::INTAKE_GALLERY, zones::SPILLWAY_GALLERY, zones::CONTROL_ROOM, zones::GATE_SHAFT] {
            assert_eq!(level(zone), GALLERY, "{} is in the gallery", dam().zone_name(zone));
        }
        for zone in [zones::TURBINE_HALL, zones::SWITCHGEAR_ROOM, zones::DRAINAGE_GALLERY, zones::PENSTOCK_TUNNEL, zones::SPILLWAY_STAIR] {
            assert_eq!(level(zone), FOOT, "{} is at the foot", dam().zone_name(zone));
        }
    }

    #[test]
    fn the_dam_is_centred_on_the_origin() {
        let (min, max) = dam().plan;
        assert!((min.x + max.x) / 2.0 == 0.0);
    }

    /// Every Zone but the Crest Road has a ceiling: straight up from any of its path nodes there's
    /// solid within two storeys. The Crest Road is open to the sky.
    #[test]
    fn every_zone_but_the_crest_road_has_a_ceiling() {
        use avian3d::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::nav::zone_at;
        use crate::enemies::zombie::headless::Sim;
        use crate::layers::GameLayer;

        let mut sim = Sim::on(MapId::Dam, 60.0, |_| {});
        let open: Vec<(String, Option<ZoneId>)> = sim
            .world_mut()
            .run_system_once(|spatial: SpatialQuery| {
                let filter = SpatialQueryFilter::from_mask(GameLayer::World);
                dam()
                    .nav_nodes
                    .iter()
                    .filter(|(name, ..)| !name.ends_with("_out"))
                    .map(|&(name, x, y, z)| (name, Vec3::new(x, y, z)))
                    .filter(|&(_, feet)| spatial.cast_ray(feet + Vec3::Y * 2.0, Dir3::Y, 2.0 * STOREY, true, &filter).is_none())
                    .map(|(name, feet)| (name.to_string(), zone_at(MapId::Dam, feet + Vec3::Y * 0.1)))
                    .collect::<Vec<_>>()
            })
            .unwrap();
        assert!(open.iter().all(|(_, zone)| *zone == Some(zones::CREST_ROAD)), "open to the sky: {open:?}");
        assert!(open.len() >= 7, "the Crest Road is open to the sky");
    }

    /// The floor Players can stand on in each indoor Zone, 1 m clear of the walls, as (min, max)
    /// rectangles in x and z about the origin. (The Zones' volumes are boxes round the galleries' bends,
    /// the dam's solid body included.)
    const WALKABLE: [(ZoneId, (f32, f32), (f32, f32)); 13] = [
        (zones::TOWER_HEAD, (-45.0, -31.0), (19.0, 31.0)),
        (zones::SPILLWAY_GATEHOUSE, (31.0, 45.0), (19.0, 31.0)),
        (zones::GATE_SHAFT, (-43.0, -39.0), (3.0, 17.0)),
        (zones::INTAKE_GALLERY, (-43.0, -11.0), (-3.0, 1.0)),
        (zones::INTAKE_GALLERY, (-43.0, -39.0), (-55.0, 1.0)),
        (zones::CONTROL_ROOM, (-9.0, 9.0), (-5.0, 7.0)),
        (zones::SPILLWAY_GALLERY, (11.0, 43.0), (-3.0, 1.0)),
        (zones::SPILLWAY_GALLERY, (39.0, 43.0), (-31.0, 17.0)),
        (zones::PENSTOCK_TUNNEL, (-2.0, 2.0), (-27.0, -7.0)),
        (zones::TURBINE_HALL, (-9.0, 9.0), (-55.0, -29.0)),
        (zones::SWITCHGEAR_ROOM, (11.0, 25.0), (-51.0, -41.0)),
        (zones::SPILLWAY_STAIR, (39.0, 43.0), (-55.0, -33.0)),
        (zones::DRAINAGE_GALLERY, (-43.0, 43.0), (-61.0, -57.0)),
    ];

    /// Every point of an indoor Zone's floor is within `LAMP_REACH` of a lamp in that Zone, so the
    /// Zone reads wholly lit once Powered.
    #[test]
    fn every_point_of_an_indoor_dam_floor_is_within_reach_of_a_lamp_in_its_zone() {
        let indoor: std::collections::HashSet<_> = WALKABLE.iter().map(|w| w.0).collect();
        assert_eq!(indoor.len(), 11, "every Zone but the Crest Road");
        for (zone, (x0, x1), (z0, z1)) in WALKABLE {
            let lamps: Vec<Vec2> = dam().lamps.iter().filter(|(lamp, _)| *lamp == zone).map(|(_, at)| Vec2::new(at.x, at.z)).collect();
            assert!(!lamps.is_empty(), "{zone:?} has no lamps");
            let (nx, nz) = (((x1 - x0) / 0.25).ceil().max(1.0) as u32, ((z1 - z0) / 0.25).ceil().max(1.0) as u32);
            for i in 0..=nx {
                for j in 0..=nz {
                    let at = Vec2::new(x0 + (x1 - x0) * i as f32 / nx as f32, z0 + (z1 - z0) * j as f32 / nz as f32);
                    let nearest = lamps.iter().map(|lamp| lamp.distance(at)).fold(f32::MAX, f32::min);
                    assert!(nearest <= LAMP_REACH, "{at} in {zone:?} is {nearest} m from its nearest lamp");
                }
            }
        }
    }

    /// The Dam is roofed and in its own night: every Zone has a Material Set, only the Crest Road
    /// is outdoor, and the Look has a sky.
    #[test]
    fn the_dam_is_roofed_dressed_and_under_its_own_night_sky() {
        let layout = dam();
        assert!(layout.roofed && layout.dark());
        assert_eq!(layout.outdoor, &[zones::CREST_ROAD]);
        for &zone in layout.ids() {
            assert!(materials(MapId::Dam, Some(zone)).is_some(), "{zone:?} has no Material Set");
        }
        assert!(layout.look.sky_map.is_some());
        assert_eq!(layout.look.ambient(layout.dark()), 0.0);
    }

    /// The 14 Doors are all bought, at the layout's prices, and none waits for the Power.
    #[test]
    fn fourteen_bought_doors_at_their_prices_and_no_power_doors() {
        use bevy::ecs::system::RunSystemOnce;

        use crate::enemies::zombie::headless::Sim;
        use crate::maps::door::Door;

        let prices: HashMap<(ZoneId, ZoneId), u64> = HashMap::from([
            ((zones::CREST_ROAD, zones::TOWER_HEAD), 750),
            ((zones::CREST_ROAD, zones::SPILLWAY_GATEHOUSE), 750),
            ((zones::TOWER_HEAD, zones::GATE_SHAFT), 1000),
            ((zones::GATE_SHAFT, zones::INTAKE_GALLERY), 1000),
            ((zones::SPILLWAY_GATEHOUSE, zones::SPILLWAY_GALLERY), 1000),
            ((zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR), 1000),
            ((zones::INTAKE_GALLERY, zones::CONTROL_ROOM), 1250),
            ((zones::SPILLWAY_GALLERY, zones::CONTROL_ROOM), 1250),
            ((zones::CONTROL_ROOM, zones::PENSTOCK_TUNNEL), 1000),
            ((zones::PENSTOCK_TUNNEL, zones::TURBINE_HALL), 1250),
            ((zones::TURBINE_HALL, zones::SWITCHGEAR_ROOM), 1000),
            ((zones::TURBINE_HALL, zones::DRAINAGE_GALLERY), 1000),
            ((zones::DRAINAGE_GALLERY, zones::INTAKE_GALLERY), 1250),
            ((zones::SPILLWAY_STAIR, zones::DRAINAGE_GALLERY), 1000),
        ]);
        let mut sim = Sim::on(MapId::Dam, 60.0, |_| {});
        let doors: Vec<(Option<(ZoneId, ZoneId)>, Option<u64>)> = sim
            .world_mut()
            .run_system_once(|doors: Query<&Door>| doors.iter().map(|door| (door.joins, door.price)).collect::<Vec<_>>())
            .unwrap();
        assert_eq!(doors.len(), 14);
        for (joins, price) in doors {
            let (a, b) = joins.expect("every Door joins two Zones");
            let want = prices.get(&(a, b)).or_else(|| prices.get(&(b, a)));
            assert_eq!(price, want.copied(), "the Door between {} and {}", dam().zone_name(a), dam().zone_name(b));
        }
    }

    /// The Doors between Zones that the path nodes cross.
    fn joins() -> Vec<(ZoneId, ZoneId)> {
        dam()
            .nav_edges
            .iter()
            .filter_map(|&(.., gate)| match gate {
                Gate::Door(a, b) => Some((a, b)),
                _ => None,
            })
            .collect()
    }

    fn joined(a: ZoneId, b: ZoneId) -> bool {
        joins().iter().any(|&join| join == (a, b) || join == (b, a))
    }

    /// The crest has only two ways off it, and the foot ring along the toe closes a Train loop
    /// round the Control Room each side: down the Intake Gallery, or the Spillway Gallery and its
    /// Stair, along the Drainage Gallery, up through the Turbine Hall and the Penstock Tunnel.
    #[test]
    fn the_foot_ring_closes_both_loops_round_the_control_room() {
        let off_the_crest: Vec<_> = joins().into_iter().filter(|&(a, b)| a == zones::CREST_ROAD || b == zones::CREST_ROAD).collect();
        assert_eq!(off_the_crest.len(), 2);
        assert!(dam().fixed_joins.is_empty(), "nothing joins two Zones but a Door");
        let west = [zones::CONTROL_ROOM, zones::INTAKE_GALLERY, zones::DRAINAGE_GALLERY, zones::TURBINE_HALL, zones::PENSTOCK_TUNNEL];
        let east = [zones::CONTROL_ROOM, zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR, zones::DRAINAGE_GALLERY, zones::TURBINE_HALL, zones::PENSTOCK_TUNNEL];
        for ring in [&west[..], &east[..]] {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                assert!(joined(a, b), "no Door between {} and {}", dam().zone_name(a), dam().zone_name(b));
            }
        }
    }

    /// Zombies come in only through Barriers: 4 on the Crest Road, 3 or 4 in the Turbine Hall, and
    /// 1 or 2 in every other Zone. There are no Risers and no Vents.
    #[test]
    fn barriers_only_four_on_the_crest_road() {
        assert!(dam().risers.is_empty());
        assert!(dam().vents.is_empty());
        for &zone in dam().ids() {
            let count = MapId::Dam.barriers().filter(|barrier| dam().windows[usize::from(barrier.0)].0 == zone).count();
            let want = match zone {
                zones::CREST_ROAD => 4..=4,
                zones::TURBINE_HALL => 3..=4,
                _ => 1..=2,
            };
            assert!(want.contains(&count), "{} has {count} Barriers", dam().zone_name(zone));
        }
    }

    /// Specials rise only on the Crest Road, in the Turbine Hall and in the Drainage Gallery, and
    /// Hellhounds land there most.
    #[test]
    fn specials_rise_on_the_crest_road_in_the_turbine_hall_and_in_the_drainage_gallery() {
        let mut specials: Vec<ZoneId> = dam().special_spawns.iter().map(|&(zone, _)| zone).collect();
        specials.dedup();
        assert_eq!(specials, [zones::CREST_ROAD, zones::TURBINE_HALL, zones::DRAINAGE_GALLERY]);
        for zone in [zones::CREST_ROAD, zones::TURBINE_HALL, zones::DRAINAGE_GALLERY] {
            assert_eq!(dam().hellhound_spawns.iter().filter(|(z, _)| *z == zone).count(), 2);
        }
    }

    /// Six Box Locations, starting in the Gate Shaft, none on the crest or in the Control Room.
    #[test]
    fn six_box_locations_starting_in_the_gate_shaft() {
        let boxes: Vec<ZoneId> = dam().box_locations.iter().map(|location| location.0).collect();
        assert_eq!(boxes, [zones::GATE_SHAFT, zones::SPILLWAY_GALLERY, zones::SPILLWAY_STAIR, zones::TURBINE_HALL, zones::DRAINAGE_GALLERY, zones::SWITCHGEAR_ROOM]);
    }

    /// The Dam's ways round: along the crest, down the Gate Shaft and along the Intake Gallery,
    /// down the Penstock Tunnel, onto the turbine deck, along the toe and up the Spillway Stair,
    /// round the Switchgear Room's cabinets, and up the Control Room's dais to Pack-a-Punch. A
    /// Zombie walks every one to the Player.
    #[test]
    fn a_zombie_follows_the_player_round_every_way_of_the_dam() {
        use crate::enemies::zombie::headless::follows;
        let ways = [
            ("along the crest into the Tower Head", at(10.0, CREST, 26.0), at(-38.0, CREST, 29.0)),
            ("down the Gate Shaft", at(-36.0, CREST, 21.0), at(-41.0, GALLERY, -1.0)),
            ("along the Intake Gallery into the Control Room", at(-41.0, GALLERY, -20.0), at(-8.0, GALLERY, 6.0)),
            ("up onto the dais", at(8.5, GALLERY, -4.5), at(0.0, DAIS, 1.0)),
            ("down the Penstock Tunnel", at(-8.0, GALLERY, 6.0), at(0.0, FOOT, -26.0)),
            ("onto the turbine deck", at(-7.5, FOOT, -52.0), at(2.0, DECK, -40.0)),
            ("round the breaker cabinets", at(7.5, FOOT, -46.0), at(23.5, FOOT, -46.0)),
            ("down the Drainage Gallery's stairs", at(-41.0, GALLERY, -48.0), at(-10.0, FOOT, -59.0)),
            ("along the toe and up the Spillway Stair", at(20.0, FOOT, -59.0), at(41.0, GALLERY, -26.0)),
            ("up the Spillway Gallery to the Gatehouse", at(28.0, GALLERY, -1.0), at(36.0, CREST, 29.0)),
        ];
        for (way, start, player) in ways {
            let (arrived, last) = follows(MapId::Dam, start, player);
            assert!(arrived, "{way}: last seen at {last}");
        }
    }
}

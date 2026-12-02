//! The Greybox is a Map File, `assets/maps/greybox/map.ron`. This names what is in it for the
//! tests, which `the_names_the_tests_use_are_the_files` holds to the file, and holds the Map to
//! what it promises.

use bevy::prelude::*;

#[allow(dead_code, reason = "every Zone is named, whether or not a test wants it")]
pub(crate) mod zones;

/// Where the Player's feet start: the middle of the Start Room, facing the Yard.
pub const PLAYER_START: Vec3 = Vec3::new(0.0, 0.0, 20.0);
/// The control platform in the Power Room, which the Power Switch is thrown from: its height.
pub const CONTROL_PLATFORM_HEIGHT: f32 = 0.45;
/// The Power Switch, and the way it faces.
pub(crate) const SWITCH_AT: Vec3 = Vec3::new(25.6, CONTROL_PLATFORM_HEIGHT + 1.3, -20.0);
pub(crate) const SWITCH_FACING: Vec3 = Vec3::NEG_X;
/// The Mainframe's centre on the floor, where a trip lands in front of it, the middle of the ring
/// Teleporter hounds land in, and the holding space.
pub(crate) const MAINFRAME_AT: Vec3 = Vec3::new(-10.5, 0.0, 25.4);
pub(crate) const ARRIVAL_AT: Vec3 = Vec3::new(-10.5, 0.0, 23.0);
pub(crate) const HOUNDS_AROUND: Vec3 = Vec3::new(-8.0, 0.0, 20.0);
pub(crate) const HOLDING_AT: Vec3 = Vec3::new(0.0, 0.0, 300.0);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::perk::Perk;
    use crate::maps::map::{BarrierId, MapId};
    use crate::storage::map_file::load::MapSource;
    use crate::storage::map_file::model::DoorKind;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};

    /// The Balcony's window, the one onto the roof.
    const BALCONY_WINDOW: BarrierId = BarrierId(20);

    fn file() -> &'static crate::maps::map::file::FileMap {
        MapId::Greybox.layout().file.expect("the Greybox is a Map File")
    }

    #[test]
    fn the_greybox_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("c34a0e6d-d934-452a-a5b5-38cf3ab5f8e9"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Greybox");
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Greybox);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Greybox").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors_or_warnings_of_its_paths() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/greybox");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let report = loaded.validate();
        let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let layout = MapId::Greybox.layout();
        let names: Vec<(&str, f32, Vec3, Vec3)> = layout.zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
        assert_eq!(layout.seats[0], PLAYER_START);
        assert!(layout.raised_floors.iter().any(|raised| raised.zone == zones::POWER_ROOM && raised.height == CONTROL_PLATFORM_HEIGHT));
        assert_eq!(layout.machines.power_switch, Some((SWITCH_AT, SWITCH_FACING)));
        let teleporter = layout.machines.teleporter.expect("a Teleporter");
        assert_eq!((teleporter.mainframe_at, teleporter.arrival_at, teleporter.hounds_around, teleporter.holding_at), (MAINFRAME_AT, ARRIVAL_AT, HOUNDS_AROUND, HOLDING_AT));
        assert_eq!(teleporter.arrival_zone, zones::START_ROOM);
    }

    #[test]
    fn its_doors_cost_what_they_did() {
        let doors: Vec<(u32, DoorKind)> = file().map.doors.iter().map(|door| (door.cost, door.kind)).collect();
        let bought = |cost| (cost, DoorKind::Bought);
        let mut sorted = doors.clone();
        sorted.sort_by_key(|&(cost, kind)| (cost, kind == DoorKind::Linked));
        let wanted = [750, 750, 1000, 1000, 1000, 1000, 1000, 1250, 1250, 1250, 1250].map(bought);
        assert_eq!(sorted.iter().filter(|(_, kind)| *kind == DoorKind::Bought).copied().collect::<Vec<_>>(), wanted);
        assert_eq!(doors.iter().filter(|(_, kind)| *kind == DoorKind::Linked).count(), 1, "the Gazebo's");
        assert_eq!(doors.len(), 12);
        assert_eq!(MapId::Greybox.layout().machines.perk_machines.len(), Perk::ALL.len());
    }

    /// Each Door's price, and its Zones in the order the Map has always named them: the first
    /// picks the paint of its frame, so the file says the order rather than leave it to its Walls'
    /// faces.
    #[test]
    fn each_door_costs_and_names_its_zones_as_it_always_has() {
        use zones::*;
        let doors: Vec<_> = file().geometry.doors.iter().map(|door| (door.joins.expect("a Door joins Zones"), door.cost)).collect();
        assert_eq!(
            doors,
            [
                ((DINING_ROOM, PASSAGE), 1000),
                ((POWER_ROOM, TUNNEL), 1000),
                ((WORKSHOP, STOREROOM), 1250),
                ((STOREROOM, GENERATOR_ROOM), 1250),
                ((START_ROOM, WEST_HALL), 750),
                ((START_ROOM, EAST_HALL), 750),
                ((START_ROOM, YARD), 1000),
                ((WEST_HALL, DINING_ROOM), 1000),
                ((EAST_HALL, POWER_ROOM), 1000),
                ((DINING_ROOM, POWER_ROOM), 1250),
                ((YARD, DINING_ROOM), 1250),
                ((YARD, YARD), 0),
            ]
        );
    }

    /// The Yard stays trainable: loops to lead a Train round the Gazebo, round the sunken garden
    /// and round the whole Yard, each a level lane at least 1.6 m wide with nothing in it.
    #[test]
    fn the_yard_keeps_clear_loops_to_train_round() {
        const LOOPS: &[(&str, &[Vec2])] = &[
            ("the Gazebo", &[Vec2::new(0.0, -2.0), Vec2::new(10.5, -2.0), Vec2::new(10.5, -11.8), Vec2::new(0.4, -11.0)]),
            ("the garden", &[Vec2::new(-9.0, 2.8), Vec2::new(0.9, 2.8), Vec2::new(0.9, 12.6), Vec2::new(-9.0, 12.6)]),
            ("the Yard", &[Vec2::new(-9.0, 12.6), Vec2::new(11.0, 12.6), Vec2::new(11.0, -11.8), Vec2::new(1.0, -11.0), Vec2::new(-9.0, -11.0)]),
        ];
        let spoilt = crate::maps::map::tests::spoilt_loops(MapId::Greybox, 0.0, LOOPS);
        assert!(spoilt.is_empty(), "{spoilt:#?}");
    }

    /// The roof outside the Balcony's window is walled in all round, so a Zombie knocked about
    /// out there never drops into the Dining Room or the Yard: every way out from its Spawn Point,
    /// at knee height, meets a wall or the parapet before the roof's edge.
    #[test]
    fn the_roof_outside_the_balcony_window_is_walled_in() {
        assert_eq!(MapId::Greybox.layout().windows[usize::from(BALCONY_WINDOW.0)].0, zones::BALCONY);
        let open = crate::maps::map::tests::ways_off_outside(MapId::Greybox, BALCONY_WINDOW);
        assert!(open.is_empty(), "ways off the roof at these headings (degrees): {open:?}");
    }

    #[test]
    fn special_spawn_points_stand_one_or_two_in_each_busy_zone() {
        let special = MapId::Greybox.layout().special_spawns;
        for zone in [zones::START_ROOM, zones::WEST_HALL, zones::EAST_HALL, zones::DINING_ROOM, zones::POWER_ROOM, zones::YARD, zones::WORKSHOP, zones::GENERATOR_ROOM] {
            let count = special.iter().filter(|(z, _)| *z == zone).count();
            assert!((1..=2).contains(&count), "{} has {count} Special Spawn Points", MapId::Greybox.layout().zone_name(zone));
        }
        assert!(!special.iter().any(|(z, _)| *z == zones::BALCONY));
    }

    #[test]
    fn vents_open_in_four_indoor_zones() {
        let zones: Vec<_> = MapId::Greybox.layout().vents.iter().map(|(zone, _)| *zone).collect();
        assert_eq!(zones, [zones::WEST_HALL, zones::EAST_HALL, zones::DINING_ROOM, zones::POWER_ROOM]);
    }

    #[test]
    fn the_teleporter_pads_are_far_from_each_other_and_the_mainframe() {
        use crate::maps::teleporter::PadId;
        assert!(crate::maps::teleporter::stands_on(MapId::Greybox));
        let [a, b] = PadId::ALL.map(PadId::at);
        assert!(a.distance(b) > 50.0, "the Pads are {:.1} m apart", a.distance(b));
        for pad in [a, b] {
            assert!(pad.distance(MAINFRAME_AT) > 60.0);
        }
    }
}

//! The Village is a Map File, `assets/maps/village/map.ron`: a long village laid out like a
//! ladder, flat and mostly out of doors. Two long ways run east and west: the High Street to the
//! south (the West End, the Market in the middle, and the East End, each cut off from the next by
//! a barricade) and the lanes behind to the north (Mill Lane, the Back Lane and Church Lane).
//! Between them stand the village's buildings, each with a Door onto both: the Mill, the Smithy,
//! the Bakery, the Inn, the Schoolhouse and the Church. Off the lanes' far ends lie the Orchard
//! and the Graveyard, open ground full of Risers.
//!
//! A Run starts in the Inn, in the middle of the village. The Power Switch is in the Mill at the
//! far west end, and Pack-a-Punch stands on the Church's chancel at the far east end, so the
//! village is crossed end to end. The Back Lane is gated off from the lanes either side by Power
//! Doors: before the Power, the north side is a row of dead ends; once it's on, the lanes join up
//! and the whole village becomes one long ring, with a shortcut through every building.
//!
//! This names what is in it for the tests, which `the_names_the_tests_use_are_the_files` holds to
//! the file, and holds the Map to what it promises.

#[allow(dead_code, reason = "every Zone is named, whether or not a test wants it")]
pub(crate) mod zones;

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    use super::*;
    use crate::maps::map::MapId;
    use crate::storage::map_file::load::MapSource;
    use crate::storage::map_file::model::DoorKind;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};
    use crate::weapons::equipment::EquipmentWall;

    fn file() -> &'static crate::maps::map::file::FileMap {
        MapId::Village.layout().file.expect("the Village is a Map File")
    }

    #[test]
    fn the_village_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("7b05c906-d5cd-4570-a4b0-b393e82c5697"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Village");
        assert_eq!(crate::tour::views(file.map.id).len(), MapId::Village.layout().tour.len());
        assert!(!MapId::Village.layout().tour.is_empty());
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Village);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Village").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/village");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let report = loaded.validate();
        let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let layout = MapId::Village.layout();
        let names: Vec<(&str, f32, Vec3, Vec3)> = layout.zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
    }

    /// Each Door's price, and its Zones in the order the Map has always named them: the first
    /// picks the paint of its frame, so the file says the order rather than leave it to its Walls'
    /// faces. The two Power Doors in the lanes cost nothing.
    #[test]
    fn each_door_costs_and_names_its_zones_as_it_always_has() {
        use zones::*;
        let doors: Vec<_> = file().geometry.doors.iter().map(|door| (door.joins.expect("a Door joins Zones"), door.cost)).collect();
        assert_eq!(
            doors,
            [
                ((MARKET, WEST_END), 1000),
                ((MARKET, EAST_END), 1000),
                ((WEST_END, MILL), 1250),
                ((WEST_END, SMITHY), 1000),
                ((MARKET, BAKERY), 1000),
                ((INN, MARKET), 750),
                ((EAST_END, SCHOOLHOUSE), 1000),
                ((EAST_END, CHURCH), 1250),
                ((MILL, MILL_LANE), 1000),
                ((SMITHY, MILL_LANE), 1000),
                ((BAKERY, BACK_LANE), 750),
                ((INN, BACK_LANE), 750),
                ((SCHOOLHOUSE, CHURCH_LANE), 1000),
                ((CHURCH, CHURCH_LANE), 1000),
                ((BACK_LANE, MILL_LANE), 0),
                ((BACK_LANE, CHURCH_LANE), 0),
            ]
        );
        let power: Vec<bool> = file().map.doors.iter().map(|door| door.kind == DoorKind::Power).collect();
        assert_eq!(power, (0..16).map(|i| i >= 14).collect::<Vec<_>>());
    }

    /// The Bowie Knife's chalk is on the back of the mausoleum, which is laid by hand and no
    /// Wall, so the file places it itself.
    #[test]
    fn the_bowie_knife_is_chalked_on_the_back_of_the_mausoleum() {
        let walls = MapId::Village.layout().machines.equipment_walls;
        let &(_, zone, at, facing) = walls.iter().find(|(wall, ..)| *wall == EquipmentWall::BowieKnife).expect("a Bowie Knife");
        assert_eq!((zone, at, facing), (zones::GRAVEYARD, Vec3::new(56.0, 1.5, 45.7), Vec3::Z));
    }

    /// The Village keeps an island to lead a Train round at each stage of a Run: the market cross
    /// in the Market off the Inn, the millstones by the Power, and the mausoleum by Pack-a-Punch.
    /// Each loop is a level lane at least 1.6 m wide with nothing in it.
    #[test]
    fn the_village_keeps_clear_loops_to_train_round() {
        const fn c(x: f32, z: f32) -> Vec2 {
            Vec2::new(x, z)
        }
        const LOOPS: &[(&str, &[Vec2])] = &[
            ("the market cross", &[c(-4.5, -3.5), c(4.5, -3.5), c(4.5, -12.5), c(-4.5, -12.5)]),
            ("the millstones", &[c(-66.0, 10.0), c(-58.0, 10.0), c(-58.0, 18.0), c(-66.0, 18.0)]),
            ("the mausoleum", &[c(50.5, 37.5), c(61.5, 37.5), c(61.5, 48.5), c(50.5, 48.5)]),
        ];
        let spoilt = crate::maps::map::tests::spoilt_loops(MapId::Village, 0.0, LOOPS);
        assert!(spoilt.is_empty(), "{spoilt:#?}");
    }

    /// The market cross is a real island, not a post: its base is wide enough that a Train led
    /// round it stays a body's length behind, and too tall to climb onto.
    #[test]
    fn the_market_cross_stands_on_a_base_too_wide_to_cut_round_and_too_tall_to_climb() {
        let base = file()
            .map
            .blocks
            .iter()
            .find(|block| (block.at[0], block.at[2]) == (0.0, -8.0) && block.at[1] - block.size[1] / 2.0 == 0.0)
            .expect("the market cross's base");
        assert!(base.size[0] >= 4.0 && base.size[2] >= 4.0, "{:?}", base.size);
        assert!(base.size[1] > 1.3, "a Player could clamber onto the market cross's base");
    }
}

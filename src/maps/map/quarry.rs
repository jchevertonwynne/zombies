//! The Quarry is a Map File, `assets/maps/quarry/map.ron`: an open-cast pit and the works built
//! up its terraced side, climbed a storey at a time. A Run starts in the Pump House at the foot of
//! the pit and opens onto the Quarry Floor, an open bowl with the sump pond in it and Zombies
//! rising from the gravel. A ramp climbs the east side to the Rail Yard on the first terrace,
//! beside the Crusher Shed; steps climb from there to the Winding House and the Offices on the
//! second, and the Headframe stands over them, with Pack-a-Punch up on its deck.
//!
//! Off the pit floor's west side, the Incline is a rock cutting that climbs past both terraces, a
//! landing at each with a Door into the Crusher Shed and the Offices, so either terrace can be
//! run round in a loop. Off its east side, the Loading Dock is a goods shed with wagons on the
//! ground and a loading platform. A spoil heap stands in the pit's south-east corner, up a ramp
//! and down a flight of steps.
//!
//! The deck has a window of its own, onto the lip of the pit behind the tower, so Zombies come in
//! up there as well as up the stairs.
//!
//! Going up costs Points and stairs; coming down is a drop off a Ledge, from the Rail Yard into
//! the pit, from one of the Incline's landings to the one below, or off the Headframe's deck,
//! which Zombies can follow but never climb back. Once the Power is on, Jump Pads throw a Player
//! back up: from the pit floor to the Rail Yard, and from the foot of the Headframe to its deck.
//! The Quarry has no Teleporter.
//!
//! This names what is in it for the tests, which `the_names_the_tests_use_are_the_files` holds to
//! the file, and holds the Map to what it promises.

#[allow(dead_code, reason = "every Zone is named, whether or not a test wants it")]
pub(crate) mod zones;

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    use super::zones;
    use crate::maps::map::{BarrierId, MapId, STOREY};
    use crate::storage::map_file::load::MapSource;
    use crate::storage::map_file::model::DoorKind;
    use crate::storage::records::{RunMap, SHIPPED_CREATOR};

    /// The deck's window, onto the lip of the pit.
    const DECK_WINDOW: BarrierId = BarrierId(13);

    fn file() -> &'static crate::maps::map::file::FileMap {
        MapId::Quarry.layout().file.expect("the Quarry is a Map File")
    }

    #[test]
    fn the_quarry_is_a_shipped_map_file_with_its_own_id() {
        let file = file();
        assert_eq!(file.source, MapSource::Shipped);
        assert_eq!(file.map.id, uuid::uuid!("a2ac0731-4d2b-4793-b511-ec95f1b5d694"));
        assert_eq!((file.map.creator.as_str(), SHIPPED_CREATOR), ("The Zombies team", "The Zombies team"));
        assert_eq!(file.map.name, "Quarry");
    }

    #[test]
    fn its_runs_are_recorded_against_the_shipped_key_and_the_files_hash() {
        let run = RunMap::of(MapId::Quarry);
        assert!(run.shipped);
        assert_eq!(run.hash, Some(file().hash));
        assert_eq!(run.key, crate::storage::records::shipped_key("Quarry").unwrap());
    }

    #[test]
    fn the_shipped_file_validates_with_no_errors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/maps/quarry");
        let loaded = crate::storage::map_file::load::load_dir(&dir, MapSource::Shipped).unwrap();
        let report = loaded.validate();
        let errors: Vec<String> = report.errors().map(ToString::to_string).collect();
        assert!(errors.is_empty(), "{errors:#?}");
    }

    #[test]
    fn the_names_the_tests_use_are_the_files() {
        let layout = MapId::Quarry.layout();
        let names: Vec<(&str, f32, Vec3, Vec3)> = layout.zones.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect();
        assert_eq!(names, zones::ZONES.iter().map(|zone| (zone.name, zone.floor, zone.min, zone.max)).collect::<Vec<_>>());
    }

    /// Each Door's price, and its Zones in the order the Map has always named them: the first
    /// picks the paint of its frame.
    #[test]
    fn each_door_costs_and_names_its_zones_as_it_always_has() {
        use zones::*;
        let doors: Vec<_> = file().geometry.doors.iter().map(|door| (door.joins.expect("a Door joins Zones"), door.cost, door.kind)).collect();
        let bought = |a, b, cost| ((a, b), cost, DoorKind::Bought);
        assert_eq!(
            doors,
            [
                bought(PUMP_HOUSE, QUARRY_FLOOR, 750),
                bought(QUARRY_FLOOR, INCLINE, 1000),
                bought(QUARRY_FLOOR, LOADING_DOCK, 750),
                bought(QUARRY_FLOOR, RAIL_YARD, 1000),
                bought(INCLINE, CRUSHER_SHED, 1000),
                bought(RAIL_YARD, CRUSHER_SHED, 1000),
                bought(RAIL_YARD, WINDING_HOUSE, 1250),
                bought(INCLINE, OFFICES, 1250),
                bought(WINDING_HOUSE, OFFICES, 1000),
                bought(WINDING_HOUSE, HEADFRAME, 1500),
                // The Power Door at the foot of the Headframe's stairs.
                ((HEADFRAME, HEADFRAME), 0, DoorKind::Power),
            ]
        );
    }

    #[test]
    fn its_jump_pads_throw_from_the_pit_floor_and_the_foot_of_the_headframe() {
        let pads: Vec<_> = MapId::Quarry.layout().jump_pads.iter().map(|pad| (pad.zone, pad.at, pad.to)).collect();
        let at = Vec3::new;
        assert_eq!(
            pads,
            [
                (zones::QUARRY_FLOOR, at(6.0, 0.0, -3.0), at(6.0, STOREY, 7.0)),
                (zones::HEADFRAME, at(1.5, 2.0 * STOREY, 30.0), at(-1.0, 3.0 * STOREY, 37.5)),
            ]
        );
    }

    /// Pack-a-Punch's deck isn't a free camp: a window lets Zombies onto it from the lip of the
    /// pit, besides the stairs.
    #[test]
    fn the_headframe_deck_has_a_window_of_its_own() {
        let (zone, centre, _) = MapId::Quarry.layout().windows[usize::from(DECK_WINDOW.0)];
        assert_eq!(zone, zones::HEADFRAME);
        assert_eq!(centre.y, 3.0 * STOREY);
    }

    /// The lip of the pit outside the deck's window is walled in all round, so a Zombie knocked
    /// about up there never falls off the edge of the Map.
    #[test]
    fn the_lip_outside_the_deck_window_is_walled_in() {
        let open = crate::maps::map::tests::ways_off_outside(MapId::Quarry, DECK_WINDOW);
        assert!(open.is_empty(), "ways off the lip at these headings (degrees): {open:?}");
    }
}

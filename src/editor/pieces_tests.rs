//! Authoring Shifting Pieces: every edit keeps the Piece one the loader accepts, and a Piece
//! made here saves, reloads and builds for play. The game is the only thing that can show it
//! moving (Leaves swinging, Wheels turning, joins opening); that needs a look in the editor.

use super::mechanics::{self, Kind};
use super::mechanics_tests::{greybox_mine, through_the_file};
use super::pieces::*;
use crate::editor::doc::tests::greybox_dir;
use crate::storage::map_file::model::MapFile;

/// The Map saved, read back and built; panics with why if it can't be played.
fn plays(map: &MapFile) -> MapFile {
    let (back, built) = through_the_file(map, &greybox_dir());
    built.unwrap_or_else(|why| panic!("can't be played: {why:?}"));
    assert_eq!(&back, map, "round-trips through the file");
    back
}

fn with_piece() -> MapFile {
    let mut map = greybox_mine();
    mechanics::set_on(&mut map, Kind::Shifting, true).unwrap();
    map
}

#[test]
fn a_new_piece_is_lever_driven_and_plays() {
    let map = with_piece();
    assert_eq!(driver(&map.mechanics.pieces[0]), Driver::Levers);
    plays(&map);
}

#[test]
fn leaves_slide_or_hinge_and_every_rest_places_each() {
    let mut map = with_piece();
    add_leaf(&mut map, 0).unwrap();
    assert!(
        map.mechanics.pieces[0]
            .rests
            .iter()
            .all(|rest| rest.at.len() == 2)
    );
    map.mechanics.pieces[0].leaves[1].hinged = true;
    map.mechanics.pieces[0].rests[1].at[1] = 1.5;
    set_rail(&mut map, 0, 0, [0.0, 3.0]);
    assert_eq!(map.mechanics.pieces[0].leaves[0].rail, [0.0, 1.0]);
    set_rail(&mut map, 0, 0, [0.0, 0.0]);
    assert_eq!(
        map.mechanics.pieces[0].leaves[0].rail,
        [0.0, 1.0],
        "a zero rail is refused"
    );
    plays(&map);
    remove_leaf(&mut map, 0, 0).unwrap();
    assert!(
        map.mechanics.pieces[0]
            .rests
            .iter()
            .all(|rest| rest.at.len() == 1)
    );
    assert!(remove_leaf(&mut map, 0, 0).is_err(), "the last Leaf stays");
    plays(&map);
}

#[test]
fn rest_joins_are_checked_and_play() {
    let mut map = with_piece();
    assert!(map.zones.len() >= 2);
    add_join(&mut map, 0, 1, 0, 1).unwrap();
    assert!(add_join(&mut map, 0, 1, 1, 0).is_err(), "no twice");
    assert!(add_join(&mut map, 0, 1, 0, 0).is_err());
    assert!(add_join(&mut map, 0, 1, 0, 200).is_err());
    assert!(add_join(&mut map, 0, 9, 0, 1).is_err());
    assert_eq!(plays(&map).mechanics.pieces[0].rests[1].joins, vec![(0, 1)]);
    map.mechanics.pieces[0].door = Some((0, 1));
    plays(&map);
    remove_join(&mut map, 0, 1, 0);
    assert!(map.mechanics.pieces[0].rests[1].joins.is_empty());
}

#[test]
fn wheels_replace_levers_and_follow_the_rests() {
    let mut map = with_piece();
    set_driver(&mut map, 0, Driver::Wheels).unwrap();
    let piece = &map.mechanics.pieces[0];
    assert!(piece.levers.is_empty() && piece.tide.is_none());
    assert_eq!(
        piece
            .wheels
            .iter()
            .map(|wheel| wheel.rest)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    plays(&map);
    add_rest(&mut map, 0).unwrap();
    assert_eq!(
        map.mechanics.pieces[0].wheels.len(),
        3,
        "a Rest brings its Wheel"
    );
    plays(&map);
    // Taking Rest 1 out takes its Wheel and moves the later one down.
    remove_rest(&mut map, 0, 1).unwrap();
    assert_eq!(
        map.mechanics.pieces[0]
            .wheels
            .iter()
            .map(|wheel| wheel.rest)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    plays(&map);
    assert!(remove_wheel(&mut map, 0, 0).is_ok());
    assert!(
        remove_wheel(&mut map, 0, 0).is_err(),
        "the last Wheel stays"
    );
    assert!(add_lever(&mut map, 0).is_err());
    set_driver(&mut map, 0, Driver::Levers).unwrap();
    assert_eq!(map.mechanics.pieces[0].levers.len(), 1);
    assert!(map.mechanics.pieces[0].wheels.is_empty());
    plays(&map);
}

#[test]
fn the_tide_drives_only_a_map_that_has_one() {
    let mut map = with_piece();
    assert!(set_driver(&mut map, 0, Driver::Tide).is_err());
    assert_eq!(driver(&map.mechanics.pieces[0]), Driver::Levers);
    mechanics::set_on(&mut map, Kind::Tide, true).unwrap();
    set_driver(&mut map, 0, Driver::Tide).unwrap();
    assert_eq!(
        map.mechanics.pieces[0].tide,
        Some([0, 1, 1, 1]),
        "the phases start on the Rests in order, the last Rest holding"
    );
    assert!(map.mechanics.pieces[0].levers.is_empty());
    plays(&map);
    // The Tide can't be turned off from under it.
    assert!(mechanics::set_on(&mut map, Kind::Tide, false).is_err());
}

#[test]
fn removing_a_rest_renumbers_what_names_one() {
    let mut map = with_piece();
    mechanics::set_on(&mut map, Kind::Tide, true).unwrap();
    add_rest(&mut map, 0).unwrap();
    set_driver(&mut map, 0, Driver::Tide).unwrap();
    map.mechanics.pieces[0].tide = Some([0, 1, 2, 1]);
    map.mechanics.pieces[0].start = 2;
    add_rest_edge(&mut map, 0, 0).unwrap();
    add_rest_edge(&mut map, 0, 1).unwrap();
    add_rest_edge(&mut map, 0, 2).unwrap();
    remove_rest(&mut map, 0, 1).unwrap();
    let piece = &map.mechanics.pieces[0];
    assert_eq!(piece.rests.len(), 2);
    assert_eq!(piece.start, 1);
    assert_eq!(piece.tide, Some([0, 0, 1, 0]));
    assert_eq!(
        map.nav
            .rest_edges
            .iter()
            .map(|edge| edge.rest)
            .collect::<Vec<_>>(),
        vec![0, 1]
    );
    plays(&map);
    remove_rest(&mut map, 0, 0).unwrap();
    assert!(remove_rest(&mut map, 0, 0).is_err(), "the last Rest stays");
    plays(&map);
}

#[test]
fn rest_edges_belong_to_a_piece_and_go_with_it() {
    let mut map = with_piece();
    mechanics::add_piece(&mut map, 0).unwrap();
    add_rest_edge(&mut map, 0, 1).unwrap();
    add_rest_edge(&mut map, 1, 0).unwrap();
    assert!(add_rest_edge(&mut map, 0, 5).is_err());
    assert_eq!(
        (map.nav.rest_edges[0].piece, map.nav.rest_edges[0].rest),
        (0, 1)
    );
    plays(&map);
    mechanics::remove_piece(&mut map, 0);
    assert_eq!(map.nav.rest_edges.len(), 1);
    assert_eq!(map.nav.rest_edges[0].piece, 0);
    remove_rest_edge(&mut map, 0);
    assert!(map.nav.rest_edges.is_empty());
}

/// The Shipped Maps' Pieces already obey what the editor keeps true, so opening one to edit
/// changes nothing until a Piece is touched (the editor never rewrites a Piece it wasn't asked to).
#[test]
fn the_shipped_pieces_obey_the_editors_rules() {
    for folder in ["archive", "polder", "sanatorium"] {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/maps")
            .join(folder);
        let map = crate::storage::map_file::load::load_dir(
            &dir,
            crate::storage::map_file::load::MapSource::Shipped,
        )
        .unwrap()
        .map;
        for (n, piece) in map.mechanics.pieces.iter().enumerate() {
            assert!(
                piece
                    .rests
                    .iter()
                    .all(|rest| rest.at.len() == piece.leaves.len()),
                "{folder} piece {n}"
            );
            let drivers = usize::from(!piece.wheels.is_empty())
                + usize::from(!piece.levers.is_empty())
                + usize::from(piece.tide.is_some());
            assert_eq!(drivers, 1, "{folder} piece {n}");
        }
    }
}

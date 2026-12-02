use std::path::Path;

use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use bevy::state::app::StatesPlugin;

use super::*;
use crate::editor::doc::tests::{greybox, greybox_dir};
use crate::enemies::zombie::headless::Sim;
use crate::layers::GameLayer;
use crate::players::player::Teleport;
use crate::storage::records::TaintRun;
use crate::storage::save::tests::TempDir;

/// The crate by the Yard's west side, and where it is moved to.
const CRATE: Item = Item::Prop(2);
const MOVE: Vec3 = Vec3::new(2.5, 0.0, 1.5);

/// The height of the highest thing solid under a spot.
fn solid_under(sim: &mut Sim, at: Vec3) -> f32 {
    let filter = SpatialQueryFilter::from_mask(GameLayer::World);
    let from = at.with_y(2.5);
    sim.app
        .world_mut()
        .run_system_once(move |spatial: SpatialQuery| spatial.cast_ray(from, Dir3::NEG_Y, 10.0, true, &filter).map(|hit| from.y - hit.distance))
        .unwrap()
        .expect("there is a floor")
}

#[test]
fn moving_a_prop_in_the_greybox_saving_and_playing_shows_it_moved() {
    let shipped = std::fs::read(greybox_dir().join(load::MAP_RON)).unwrap();
    let saves = TempDir::new("editor-move-and-play");
    let mut doc = greybox();
    let was = Vec3::from(doc.map().props[2].at.at);
    let now = was + MOVE;
    doc.edit(|map| ops::translate(map, CRATE, MOVE));
    let saved = doc.save("Bo", Some(&saves.0)).unwrap();
    assert!(saved.forked);
    assert!(saved.dir.starts_with(&saves.0));
    assert_eq!(std::fs::read(greybox_dir().join(load::MAP_RON)).unwrap(), shipped, "the Shipped file is never written");

    let reopened = Document::open(&saved.dir, MapSource::Player).unwrap();
    assert!(Vec3::from(reopened.map().props[2].at.at).abs_diff_eq(now, 1e-3));
    let playing = trial::build(reopened.map(), reopened.dir()).unwrap();
    // The same version is the same MapId; another version is another.
    assert_eq!(trial::build(reopened.map(), reopened.dir()).unwrap(), playing);
    let unmoved = trial::build(&greybox().as_mine("Bo"), &greybox_dir()).unwrap();
    assert_ne!(unmoved, playing);

    let mut before = Sim::on(unmoved, 60.0, |_| {});
    let mut after = Sim::on(playing, 60.0, |_| {});
    let height = doc.map().props[2].size.unwrap()[1];
    for (sim, there, gone) in [(&mut before, was, now), (&mut after, now, was)] {
        assert!((solid_under(sim, there) - height).abs() < 0.05, "the crate is at {there}: {}", solid_under(sim, there));
        assert!(solid_under(sim, gone).abs() < 0.05, "and not at {gone}: {}", solid_under(sim, gone));
    }
}

#[test]
fn a_trial_starts_the_player_under_the_camera_and_taints_the_run() {
    let doc = greybox();
    let playing = trial::build(&doc.as_mine("Bo"), doc.dir()).unwrap();
    let eye = Vec3::new(2.0, 6.0, 3.0);
    let stand = trial::stand(doc.map(), eye, 1.0, -0.3);
    assert_eq!((stand.feet, stand.at_seat), (Vec3::new(2.0, 0.0, 3.0), false));
    let nowhere = trial::stand(doc.map(), Vec3::new(500.0, 6.0, 500.0), 0.0, 0.0);
    assert_eq!((nowhere.feet, nowhere.at_seat), (Vec3::from(doc.map().seats[0].at), true));

    let active = trial::Active { playing, stand, previous_map: MapId::Greybox, previous_mode: Mode::Classic };
    let mut sim = Sim::on(playing, 60.0, |app| {
        app.add_message::<TaintRun>().add_message::<Teleport>().insert_resource(trial::Trial { active: Some(active), starting: false });
    });
    sim.app.world_mut().run_system_once(trial::arrive).unwrap();
    assert!(!sim.app.world().resource::<Messages<TaintRun>>().is_empty());
    let teleports = sim.app.world().resource::<Messages<Teleport>>();
    let to = *teleports.get_cursor().read(teleports).next().unwrap();
    assert_eq!((to.feet, to.facing), (stand.feet, Some(Quat::from_rotation_y(1.0))));
}

#[test]
fn the_key_plays_from_the_main_menu_and_comes_back_to_the_editor() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_state::<GameState>()
        .add_sub_state::<MainMenuScreen>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<trial::Trial>()
        .init_resource::<Mode>()
        .init_resource::<MapId>()
        .insert_resource(Settings { name: "Bo".into(), ..Settings::default() })
        .insert_resource(SaveDir(None))
        .init_resource::<EditorTrouble>()
        .insert_resource(EditorRequest(Some((greybox_dir(), MapSource::Shipped))))
        .add_systems(Update, (open_requested, come_in.run_if(resource_exists::<Editor>)).run_if(in_state(GameState::MainMenu)))
        .add_systems(OnExit(GameState::Editor), leave)
        .add_systems(Update, go_back.run_if(in_state(GameState::Playing)))
        .add_systems(Update, answer.run_if(in_state(GameState::Editor)));
    let run = |app: &mut App| (0..3).for_each(|_| app.update());
    let state = |app: &App| *app.world().resource::<State<GameState>>().get();
    run(&mut app);
    assert_eq!(state(&app), GameState::Editor);
    app.world_mut().resource_mut::<Editor>().doc.edit(|map| ops::translate(map, CRATE, MOVE));
    // Without a Name nothing is saved or played.
    for (nameless, expected) in [(true, GameState::Editor), (false, GameState::Playing)] {
        let mut editor = app.world_mut().resource_mut::<Editor>();
        editor.nameless = nameless;
        editor.asked = Some(Ask::Play);
        run(&mut app);
        assert_eq!(state(&app), expected);
    }
    assert_eq!(state(&app), GameState::Playing,"{:?}", app.world().resource::<Editor>().refusals);
    assert_ne!(*app.world().resource::<MapId>(), MapId::Greybox);

    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(trial::KEY);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    run(&mut app);
    assert_eq!(state(&app), GameState::Editor);
    assert_eq!(*app.world().resource::<MapId>(), MapId::Greybox);
    // The changes are still there, unsaved, and still to be undone.
    let editor = app.world().resource::<Editor>();
    assert!(editor.doc.dirty() && editor.doc.can_undo());

    // Closing with them unsaved takes asking twice.
    for expected in [GameState::Editor, GameState::MainMenu] {
        app.world_mut().resource_mut::<Editor>().asked = Some(Ask::Close);
        run(&mut app);
        assert_eq!(state(&app), expected);
    }
    // It goes back to the Map Editor's screen of the menu, and lets go of the Map.
    assert_eq!(*app.world().resource::<State<MainMenuScreen>>().get(), MainMenuScreen::MapEditor);
    assert!(!app.world().contains_resource::<Editor>());
}

#[test]
fn the_editor_opens_a_blank_new_map_and_checks_it() {
    let saves = TempDir::new("editor-new-map");
    let dir = crate::maps::library::create("Bo", Some(&saves.0)).unwrap();
    let mut editor = Editor::new(Document::open(&dir, MapSource::Player).unwrap());
    let geometry = editor.geometry();
    assert!(geometry.walls.is_empty());
    let found = check::check(1, editor.doc.map(), editor.doc.dir());
    assert!(!found.report.playable());
    let refused = trial::build(editor.doc.map(), editor.doc.dir()).unwrap_err();
    assert!(!refused.is_empty());
}

#[test]
fn closing_the_window_with_changes_unsaved_takes_asking_twice() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_state::<GameState>()
        .add_message::<WindowCloseRequested>()
        .insert_resource(Editor::new(greybox()))
        .add_systems(Last, (bevy::window::close_when_requested, hold_close).chain());
    app.world_mut().resource_mut::<Editor>().doc.edit(|map| ops::translate(map, CRATE, MOVE));
    let window = app.world_mut().spawn_empty().id();
    for survives in [true, false] {
        app.world_mut().write_message(WindowCloseRequested { window });
        app.update();
        app.update();
        assert_eq!(app.world().get_entity(window).is_ok(), survives);
    }
}

#[test]
fn the_dev_switch_names_a_shipped_map_a_map_of_your_own_or_a_folder() {
    let (assets, saves) = (Path::new("/game/assets"), Path::new("/home/.zombies"));
    for value in ["", "1", "greybox"] {
        assert_eq!(wanted(value, assets, Some(saves)), (assets.join("maps/greybox"), MapSource::Shipped));
    }
    let id = greybox().map().id;
    assert_eq!(wanted(&id.to_string(), assets, Some(saves)), (load::player_map_dir(saves, id), MapSource::Player));
    let folder = greybox_dir();
    assert_eq!(wanted(folder.to_str().unwrap(), assets, Some(saves)).1, MapSource::Player);
    let shipped = folder.parent().unwrap().parent().unwrap();
    assert_eq!(wanted(folder.to_str().unwrap(), shipped, Some(saves)).1, MapSource::Shipped);
}

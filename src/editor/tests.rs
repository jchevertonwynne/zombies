use std::path::Path;

use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use bevy::state::app::StatesPlugin;

use super::*;
use crate::editor::catalogue::Entry;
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

/// Clicks `points` out as `shape` and makes it, as the pointer does.
fn draw_shape(doc: &mut Document, shape: draw::Shape, points: &[(f32, f32)]) -> Item {
    let mut sketch = draw::Sketch::new(shape, 0.0);
    for &(x, z) in points {
        sketch.click(Vec2::new(x, z));
    }
    let geometry = Geometry::new(doc.map());
    doc.edit(|map| sketch.finish(map, &geometry)).unwrap_or_else(|why| panic!("{shape:?}: {why}"))
}

/// Puts `entry` at `at`, a spot on a floor or by a Wall's face.
fn put_entry(doc: &mut Document, entry: Entry, at: Vec3) -> Item {
    let geometry = Geometry::new(doc.map());
    doc.edit(|map| catalogue::place(map, &geometry, entry, at, None, 0.25)).unwrap_or_else(|why| panic!("{entry:?}: {why}"))
}

#[test]
fn a_two_zone_map_with_a_door_a_window_and_a_perk_machine_is_drawn_validated_and_played() {
    use crate::economy::perk::Perk;
    use crate::editor::cuts::Gap;
    use crate::editor::draw::Shape;
    use crate::maps::validate::MachineList;

    let saves = TempDir::new("editor-draw-and-play");
    // New Map: a fresh Map id, and the Player's Name as its creator.
    let dir = crate::maps::library::create("Bo", Some(&saves.0)).unwrap();
    let mut doc = Document::open(&dir, MapSource::Player).unwrap();
    assert_eq!(doc.map().creator, "Bo");
    assert!(doc.map().zones.is_empty() && doc.map().walls.is_empty());
    let other = crate::maps::library::create("Bo", Some(&saves.0)).unwrap();
    assert_ne!(Document::open(&other, MapSource::Player).unwrap().map().id, doc.map().id);

    // Two Zones side by side, walled round and divided.
    assert_eq!(draw_shape(&mut doc, Shape::Zone, &[(-8.0, -4.0), (0.0, -4.0), (0.0, 4.0), (-8.0, 4.0)]), Item::Zone(0));
    assert_eq!(draw_shape(&mut doc, Shape::Zone, &[(0.0, -4.0), (8.0, -4.0), (8.0, 4.0), (0.0, 4.0)]), Item::Zone(1));
    assert_eq!(draw_shape(&mut doc, Shape::Walls, &[(-8.0, -4.0), (8.0, -4.0), (8.0, 4.0), (-8.0, 4.0), (-8.0, -4.0)]), Item::Wall(0));
    assert_eq!(doc.map().walls.len(), 4, "the click back on the first corner closed the loop");
    assert_eq!(draw_shape(&mut doc, Shape::Walls, &[(0.0, -4.0), (0.0, 4.0)]), Item::Wall(4));

    // One click each: a Door in the divide, a window in the west end Wall (the ground outside comes
    // with it), and what a Run needs.
    assert_eq!(put_entry(&mut doc, Entry::Cut(Gap::Door), Vec3::new(0.2, 1.0, 0.0)), Item::Door(0));
    assert_eq!(put_entry(&mut doc, Entry::Cut(Gap::Window), Vec3::new(-8.3, 1.0, 0.0)), Item::Window(0));
    assert_eq!(doc.map().ground.len(), 1);
    for at in [(-6.0, -2.0), (-6.0, 2.0), (-4.0, -2.0), (-4.0, 2.0)] {
        put_entry(&mut doc, Entry::Seat, Vec3::new(at.0, 0.0, at.1));
    }
    let perk = put_entry(&mut doc, Entry::Perk(Perk::Juggernog), Vec3::new(6.0, 0.0, 0.0));
    assert!(matches!(perk, Item::Machine(MachineList::PerkMachine, 0)));
    put_entry(&mut doc, Entry::PackAPunch, Vec3::new(4.0, 0.0, 3.0));
    put_entry(&mut doc, Entry::BoxLocation, Vec3::new(-2.0, 0.0, 3.0));

    // It validates, and the editor's own checks have nothing against playing it.
    let mine = doc.as_mine("Bo");
    let found = check::check(1, &mine, doc.dir());
    let errors: Vec<String> = found.report.errors().map(ToString::to_string).collect();
    assert!(errors.is_empty(), "{errors:?}");
    assert!(found.unplayable.is_empty(), "{:?}", found.unplayable);
    assert!(!found.paths.nodes.is_empty() && !found.paths.edges.is_empty(), "the path graph is there to show");

    // Saved, opened again, and played headlessly.
    let saved = doc.save("Bo", Some(&saves.0)).unwrap();
    let reopened = Document::open(&saved.dir, MapSource::Player).unwrap();
    assert_eq!(reopened.map(), doc.map());
    let playing = trial::build(reopened.map(), reopened.dir()).unwrap_or_else(|why| panic!("{why:?}"));
    let layout = playing.layout();
    assert_eq!(layout.file.map(|file| (file.geometry.windows.len(), file.geometry.doors.len())), Some((1, 1)));
    use crate::maps::barrier::{Barriers, Entering, PlankTorn, enter_through_windows};
    use crate::maps::map::{BarrierId, window_spawn};
    use crate::maps::zone::ZoneId;
    let mut sim = Sim::on(playing, 60.0, |app| {
        app.add_message::<PlankTorn>()
            .add_message::<crate::audio::PlayCue>()
            .insert_resource(crate::run::round::Round::shown(1, None))
            .add_systems(FixedUpdate, enter_through_windows);
    });
    let player = Vec3::from(reopened.map().seats[0].at);
    // A Zombie outside the window, its planks torn, climbs in to the Player's Zone and goes for them.
    let barrier = BarrierId(0);
    for _ in 0..crate::tuning::BARRIER_PLANKS {
        sim.world_mut().resource_mut::<Barriers>().tear(barrier);
    }
    let zombie = sim.spawn(window_spawn(playing, barrier), None);
    sim.run(sim.frames(0.5));
    sim.world_mut().entity_mut(zombie).insert(Entering::new(playing, barrier));
    let path: Vec<Vec3> = sim.track(zombie, sim.frames(30.0)).into_iter().map(|sample| sample.pos).collect();
    let end = *path.last().unwrap();
    assert_eq!(crate::enemies::nav::zone_at(playing, end + Vec3::Y * 0.1), Some(ZoneId(0)), "it got into the West Zone: ended at {end}");
    let closest = path.iter().map(|at| at.distance(player)).fold(f32::MAX, f32::min);
    assert!(closest < 3.0, "the Zombie got no nearer than {closest} m to the Player");
}

#[test]
fn sketching_and_the_path_tools_edit_the_map_one_undoable_step_at_a_time() {
    let saves = TempDir::new("editor-sketch-and-paths");
    let dir = crate::maps::library::create("Bo", Some(&saves.0)).unwrap();
    let mut editor = Editor::new(Document::open(&dir, MapSource::Player).unwrap());
    editor.grid = 1.0;
    editor.start_sketch(draw::Shape::Zone);
    for (x, z) in [(-6.0, -4.0), (6.0, -4.0), (6.0, 4.0), (-6.0, 4.0)] {
        editor.sketch_click(Vec2::new(x, z));
    }
    assert!(editor.sketch.is_some(), "four corners are not yet a Zone");
    // A click back on the first corner closes the shape and makes it.
    editor.sketch_click(Vec2::new(-5.8, -3.9));
    assert!(editor.sketch.is_none());
    assert_eq!((editor.doc.map().zones.len(), editor.selected), (1, Some(Item::Zone(0))));
    // One that can't be made says why and keeps the corners to carry on from.
    editor.start_sketch(draw::Shape::Infill);
    for (x, z) in [(50.0, 50.0), (51.0, 50.0), (51.0, 51.0)] {
        editor.sketch_click(Vec2::new(x, z));
    }
    editor.finish_sketch();
    assert!(editor.status.contains("inside a Zone"), "{}", editor.status);
    assert_eq!(editor.sketch.as_ref().map(|sketch| sketch.points.len()), Some(3));
    editor.sketch = None;

    // The graph the generator made of it is shown, and clicks on its nodes edit the Map.
    let found = check::check(1, editor.doc.map(), editor.doc.dir());
    assert!(found.paths.nodes.len() > 4);
    let nodes = found.paths.nodes.clone();
    editor.checker.found = Some(found);
    let over = |at: Vec3| Ray3d::new(at + Vec3::Y * 6.0, Dir3::NEG_Y);
    editor.path_tool = Some(paths::Tool::AddEdge);
    editor.path_click(over(nodes[0]));
    assert_eq!(editor.edge_from, Some(nodes[0]));
    editor.path_click(over(nodes[nodes.len() - 1]));
    assert_eq!((editor.edge_from, editor.doc.map().nav.added_edges.len()), (None, 1));
    editor.path_tool = Some(paths::Tool::Pin);
    editor.path_click(over(nodes[1]));
    assert_eq!(editor.doc.map().nav.pinned_nodes.len(), 1);
    editor.path_tool = Some(paths::Tool::DeleteNode);
    editor.path_click(over(nodes[2]));
    assert_eq!(editor.doc.map().nav.removed_nodes.len(), 1);
    editor.path_tool = Some(paths::Tool::AddNode);
    editor.path_click(over(Vec3::new(1.2, 0.0, 1.2)));
    assert_eq!(editor.doc.map().nav.added_nodes, vec![[1.0, 0.0, 1.0]]);
    // Each was a step of its own, and undoes.
    for _ in 0..4 {
        editor.undo();
    }
    assert_eq!(editor.doc.map().nav, crate::storage::map_file::model::NavEdits::default());
    assert_eq!(editor.doc.map().zones.len(), 1);
    // Nothing under the click says so.
    editor.path_tool = Some(paths::Tool::Pin);
    editor.path_click(over(Vec3::new(100.0, 0.0, 100.0)));
    assert!(editor.status.contains("click on a node"), "{}", editor.status);
}

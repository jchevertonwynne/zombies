use std::time::{Duration, Instant};

use bevy::state::app::StatesPlugin;

use super::*;
use crate::maps::library::tests::fork_of_the_greybox;
use crate::net::link::Hub;
use crate::net::protocol::Unlocks;
use crate::net::room::{Hosting, Room};
use crate::storage::map_file::model::LineageEntry;
use crate::storage::save::tests::TempDir;

/// The Main Menu's Map screens alone, for a Player called `name` saving under `save`.
fn app(save: &TempDir, name: &str) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_state::<GameState>()
        .add_sub_state::<MainMenuScreen>()
        .insert_resource(Settings { name: name.into(), ..default() })
        .insert_resource(SaveDir(Some(save.0.clone())))
        .init_resource::<RecordsFile>()
        .init_resource::<CoopSession>()
        .init_resource::<BackTo>()
        .add_plugins(MapMenusPlugin);
    app.update();
    app
}

fn go(app: &mut App, screen: MainMenuScreen) {
    app.world_mut().resource_mut::<NextState<MainMenuScreen>>().set(screen);
    app.update();
    app.update();
}

fn screen_now(app: &App) -> MainMenuScreen {
    *app.world().resource::<State<MainMenuScreen>>().get()
}

/// Clicks the button that does `wanted`, which must be on screen.
fn click(app: &mut App, wanted: MapsChoice) {
    assert!(buttons(app).contains(&wanted), "there is no button for {wanted:?}");
    app.world_mut().write_message(wanted);
    app.update();
    app.update();
}

/// The choices of every button on screen.
fn buttons(app: &mut App) -> Vec<MapsChoice> {
    let world = app.world();
    let library = world.resource::<Library>();
    let settings = world.resource::<Settings>();
    let mut found = Vec::new();
    match world.resource::<State<MainMenuScreen>>().get() {
        MainMenuScreen::Maps => {
            let (list, detail) = picker_view(library, world.resource(), settings, world.resource(), world.resource::<BackTo>().maps == MainMenuScreen::Room, world.resource());
            found.extend(list.iter().filter_map(|item| if let ListItem::Row { at, .. } = item { Some(MapsChoice::Show(*at)) } else { None }));
            found.extend(detail.buttons.iter().map(|(_, choice, _)| *choice));
        }
        MainMenuScreen::MapEditor => {
            for item in editor_items(library, settings) {
                if let EditorItem::Row { buttons, .. } = item {
                    found.extend(buttons.iter().map(|(_, _, choice)| *choice));
                }
            }
            found.push(MapsChoice::New);
            if let Some(question) = &world.resource::<Asking>().0 {
                found.extend(question.answers.iter().map(|(_, choice)| *choice));
                found.push(MapsChoice::Cancel);
            }
        }
        _ => {}
    }
    found
}

/// Every line of words on screen, each line's spans joined.
fn lines(app: &mut App) -> Vec<String> {
    let world = app.world();
    let library = world.resource::<Library>();
    let settings = world.resource::<Settings>();
    let mut found = Vec::new();
    match world.resource::<State<MainMenuScreen>>().get() {
        MainMenuScreen::Maps => {
            let (list, detail) = picker_view(library, world.resource(), settings, world.resource(), world.resource::<BackTo>().maps == MainMenuScreen::Room, world.resource());
            found.extend(list.iter().flat_map(ListItem::strings));
            found.extend(detail.lines.iter().map(Words::string));
        }
        MainMenuScreen::MapEditor => {
            found.extend(editor_items(library, settings).iter().flat_map(EditorItem::strings));
            if let Some(question) = &world.resource::<Asking>().0 {
                found.extend([question.what.clone(), question.note.clone()]);
            }
        }
        _ => {}
    }
    found
}

/// Runs frames until no Map is being checked.
fn checked(app: &mut App) {
    let started = Instant::now();
    while app.world().resource::<Library>().is_checking() {
        assert!(started.elapsed() < Duration::from_secs(300), "the Maps are never checked");
        std::thread::sleep(Duration::from_millis(20));
        app.update();
    }
    app.update();
    app.update();
}

fn at(app: &App, name: &str) -> usize {
    let library = app.world().resource::<Library>();
    library.entries.iter().position(|entry| entry.name == name).unwrap_or_else(|| panic!("{name} isn't listed"))
}

fn file(save: &TempDir, map: &crate::storage::map_file::MapFile) {
    load::store(&load::player_map_dir(&save.0, map.id), map).unwrap();
}

#[test]
fn a_custom_map_is_picked_for_a_solo_run_and_shows_its_lineage_and_records() {
    let save = TempDir::new("ui-maps-pick");
    let mut fort = fork_of_the_greybox("Ana", "Fort");
    fort.lineage = (1..=5).map(|n| LineageEntry { id: fort.id, creator: format!("P{n}"), name: format!("Keep {n}") }).collect();
    file(&save, &fort);
    let mut app = app(&save, "Ana");
    go(&mut app, MainMenuScreen::Maps);
    checked(&mut app);
    let row = at(&app, "Fort");
    click(&mut app, MapsChoice::Show(row));
    let shown = lines(&mut app);
    for section in Section::ALL {
        assert!(shown.contains(&section.heading().to_string()), "{shown:?}");
    }
    let credit = "Fort by Ana, from Keep 5 by P5, from Keep 4 by P4, from Keep 3 by P3, …and 2 more";
    assert!(shown.contains(&credit.to_string()), "{shown:?}");
    assert!(shown.contains(&"Records: Classic, 1 Player".to_string()) && shown.contains(&"No Records yet.".to_string()), "{shown:?}");

    click(&mut app, MapsChoice::Use);
    assert_eq!(screen_now(&app), MainMenuScreen::Mode);
    let mut settings = app.world().resource::<Settings>().clone();
    assert_eq!(settings.last_custom.as_ref().map(|pick| pick.key.creator.as_str()), Some("Ana"));
    assert_eq!(settings.last_map, MapId::Greybox, "which only ever names a Shipped Map");
    // What is remembered saves and reads back, with no MapId in it.
    let saved = ron::to_string(&settings).unwrap();
    assert_eq!(ron::from_str::<Settings>(&saved).unwrap(), settings);
    let map = chosen(&mut settings, app.world().resource::<Library>()).unwrap();
    assert_eq!((map.name(), map.is_shipped()), ("Fort", false));

    // Gone from disk, it starts nothing.
    library::delete(&load::player_map_dir(&save.0, fort.id), Some(&save.0)).unwrap();
    assert!(chosen(&mut settings, &Library::load(Some(&save.0), &save.0.join("none"), "Ana")).is_err());
}

#[test]
fn a_map_with_errors_is_listed_with_the_reason_and_cant_be_picked() {
    let save = TempDir::new("ui-maps-errors");
    library::create("Ana", Some(&save.0)).unwrap();
    let mut app = app(&save, "Ana");
    go(&mut app, MainMenuScreen::Maps);
    checked(&mut app);
    let row = at(&app, "New Map");
    click(&mut app, MapsChoice::Show(row));
    let shown = lines(&mut app);
    assert!(shown.iter().any(|line| line.starts_with("Can't be picked: ")), "{shown:?}");
    assert!(!buttons(&mut app).contains(&MapsChoice::Use));
}

#[test]
fn the_host_picks_a_custom_map_for_the_room() {
    let save = TempDir::new("ui-maps-room");
    file(&save, &fork_of_the_greybox("Ana", "Fort"));
    let mut app = app(&save, "Ana");
    let hub = Hub::new(1, 0.0);
    let room = Room::new("Ana", Unlocks::default(), Mode::Gauntlet);
    app.insert_resource(CoopSession::Host(Box::new(Hosting::new(Box::new(hub.host()), room))));
    app.world_mut().resource_mut::<BackTo>().maps = MainMenuScreen::Room;
    go(&mut app, MainMenuScreen::Maps);
    checked(&mut app);
    let row = at(&app, "Fort");
    click(&mut app, MapsChoice::Show(row));
    assert!(lines(&mut app).contains(&"Records: Gauntlet, 1 Player".to_string()));
    click(&mut app, MapsChoice::Use);
    assert_eq!(screen_now(&app), MainMenuScreen::Room);
    let CoopSession::Host(hosting) = app.world().resource::<CoopSession>() else { panic!("not hosting") };
    assert_eq!(hosting.room.view().map.name, "Fort");
    assert_eq!(app.world().resource::<Settings>().last_custom, None, "a Room's pick isn't the solo one");
}

#[test]
fn a_received_map_is_saved_to_my_maps_from_the_picker() {
    let save = TempDir::new("ui-maps-keep");
    let theirs = fork_of_the_greybox("Bo", "Hut");
    let hash = load::store(&save.0.join("scratch"), &theirs).unwrap();
    load::store(&load::cache_map_dir(&save.0, hash), &theirs).unwrap();
    let mut app = app(&save, "Ana");
    go(&mut app, MainMenuScreen::Maps);
    checked(&mut app);
    let row = at(&app, "Hut");
    click(&mut app, MapsChoice::Show(row));
    click(&mut app, MapsChoice::Keep(row));
    checked(&mut app);
    assert_eq!(load::load_dir(&load::player_map_dir(&save.0, theirs.id), MapSource::Player).unwrap().hash, hash);
    let library = app.world().resource::<Library>();
    assert!(library.entries[at(&app, "Hut")].in_my_maps());
    assert!(!buttons(&mut app).iter().any(|button| matches!(button, MapsChoice::Keep(_))));
}

#[test]
fn the_map_editor_menu_forks_makes_opens_and_deletes_maps() {
    let save = TempDir::new("ui-maps-editor");
    let mut app = app(&save, "Bo");
    go(&mut app, MainMenuScreen::MapEditor);
    let greybox = at(&app, "Greybox");
    click(&mut app, MapsChoice::Fork(greybox));
    let (forked, source) = app.world_mut().resource_mut::<EditorRequest>().0.take().expect("the Fork is opened");
    let map = load::load_dir(&forked, source).unwrap().map;
    assert_eq!((map.name.as_str(), map.creator.as_str(), map.lineage.len()), ("Greybox", "Bo", 1));

    // Forking it again asks first, and opening the one there changes nothing.
    go(&mut app, MainMenuScreen::Root);
    go(&mut app, MainMenuScreen::MapEditor);
    assert!(lines(&mut app).iter().any(|line| line == "Greybox by Bo, from Greybox by The Zombies team"));
    let greybox = at(&app, "Greybox");
    click(&mut app, MapsChoice::Fork(greybox));
    assert!(app.world().resource::<EditorRequest>().0.is_none());
    click(&mut app, MapsChoice::OpenThere(greybox));
    assert_eq!(app.world_mut().resource_mut::<EditorRequest>().0.take(), Some((forked.clone(), MapSource::Player)));
    click(&mut app, MapsChoice::Fork(greybox));
    click(&mut app, MapsChoice::ForkOver(greybox));
    assert!(app.world_mut().resource_mut::<EditorRequest>().0.take().is_some());
    assert!(forked.join(format!("{MAP_RON}.bak1")).is_file(), "the one there is kept");

    click(&mut app, MapsChoice::New);
    let (new, source) = app.world_mut().resource_mut::<EditorRequest>().0.take().expect("the new Map is opened");
    assert_eq!(load::load_dir(&new, source).unwrap().map.creator, "Bo");

    go(&mut app, MainMenuScreen::Root);
    go(&mut app, MainMenuScreen::MapEditor);
    let row = at(&app, "New Map");
    click(&mut app, MapsChoice::Open(row));
    assert_eq!(app.world_mut().resource_mut::<EditorRequest>().0.take(), Some((new.clone(), MapSource::Player)));
    click(&mut app, MapsChoice::Delete(row));
    click(&mut app, MapsChoice::Cancel);
    assert!(new.exists());
    click(&mut app, MapsChoice::Delete(row));
    click(&mut app, MapsChoice::ConfirmDelete(row));
    assert!(!new.exists() && forked.exists());
}

#[test]
fn the_map_editor_asks_for_a_name_before_it_makes_anything() {
    let save = TempDir::new("ui-maps-nameless");
    let mut app = app(&save, "");
    go(&mut app, MainMenuScreen::MapEditor);
    click(&mut app, MapsChoice::New);
    assert_eq!(screen_now(&app), MainMenuScreen::Name);
    assert_eq!(app.world().resource::<BackTo>().name, MainMenuScreen::MapEditor);
    assert!(load::load_player_maps(&save.0).is_empty());
}

//! The menus about Maps: the picker (the Mode screen's and the Co-op Room's), the Mode screen's
//! lines on the Map picked, and the Map Editor's menu of the Player's Maps (New, Open, Fork and
//! Delete). The lists themselves are `maps::library`'s.
//!
//! A Custom Map's pick is remembered by its key and hash (`Settings::last_custom`), never by a
//! `MapId`, which for a Custom Map means nothing in another launch.

use std::path::PathBuf;

use bevy::asset::io::file::FileAssetReader;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};

use crate::editor::doc::Document;
use crate::editor::{EditorRequest, EditorTrouble};
use crate::maps::library::{self, CustomPick, Entry, Library, Playable, Section};
use crate::maps::map::MapId;
use crate::run::mode::Mode;
use crate::state::{GameState, MainMenuScreen};
use crate::storage::map_file::load::{self, MAP_RON, MapSource};
use crate::storage::map_file::model::LineageEntry;
use crate::storage::records::{
    MapKey, RecordsFile, RunRecord, ancestors, credit_line, earlier_version, format_date, format_time, map_heading, more_line,
};
use crate::storage::settings::{SaveDir, Settings};
use crate::ui::coop::CoopSession;
use crate::ui::hud::{ROUND_RED, full_screen, text, with_commas};
use crate::ui::menu::{
    BackTo, HINT_GREY, MENU_BACKGROUND, MenuButton, MenuButtonLook, NEW_BEST_GOLD, Scrollable, button, colored_button, screen,
};

const ROW_IDLE: Color = Color::srgba(0.15, 0.15, 0.15, 0.9);
/// The most reasons a Map that can't be picked lists; the rest are counted.
const MOST_REASONS: usize = 6;
/// The most Run Records the picker shows of a Map.
const BOARD_ROWS: usize = 5;
/// What the picker says in a Room of Custom Maps, which the Host can't send yet.
const ROOM_NOTE: &str = "A Custom Map can't be sent yet: a Player without your copy of it is turned away.";

/// What a button of these menus does when clicked.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapsButton {
    /// From the Mode screen: opens the picker.
    Choose,
    /// Shows this entry of the picker's list beside it.
    Show(usize),
    /// Picks the entry shown.
    Use,
    /// "Save to my Maps".
    Keep(usize),
    /// From the Main Menu: opens the Map Editor's menu, or asks for a Name first.
    MapEditor,
    New,
    Open(usize),
    Fork(usize),
    /// The answer to a Fork that would land on a Map already there: open that one instead.
    OpenThere(usize),
    /// Or Fork anyway, which keeps a copy of it.
    ForkOver(usize),
    /// Asks before deleting.
    Delete(usize),
    ConfirmDelete(usize),
    Cancel,
}

/// The entry the picker is showing, and what these menus last had to say.
#[derive(Resource, Default)]
pub struct Picker {
    shown: Option<usize>,
    pub notice: String,
}

#[derive(Component)]
struct PickerList;

#[derive(Component)]
struct PickerDetail;

#[derive(Component)]
struct EditorList;

#[derive(Component)]
struct Notice;

/// The question a Fork or a Delete asks first.
#[derive(Component)]
struct Question;

pub struct MapMenusPlugin;

impl Plugin for MapMenusPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Library>()
            .init_resource::<Picker>()
            .init_resource::<EditorRequest>()
            .init_resource::<EditorTrouble>()
            .add_observer(act)
            .add_systems(OnEnter(MainMenuScreen::Maps), spawn_picker)
            .add_systems(OnEnter(MainMenuScreen::MapEditor), spawn_editor_menu)
            .add_systems(
                Update,
                (
                    poll_checks,
                    refresh_picker.run_if(in_state(MainMenuScreen::Maps)),
                    refresh_editor_menu.run_if(in_state(MainMenuScreen::MapEditor)),
                    say,
                )
                    .chain()
                    .run_if(in_state(GameState::MainMenu)),
            );
    }
}

fn read(settings: &Settings, save_dir: &SaveDir) -> Library {
    Library::load(save_dir.0.as_deref(), &FileAssetReader::get_base_path().join("assets"), &settings.name)
}

/// Before the Mode screen is built: reads the Maps and starts checking the Custom Map picked, if
/// one is.
pub fn read_chosen(settings: Res<Settings>, save_dir: Res<SaveDir>, mut library: ResMut<Library>) {
    let Some(pick) = &settings.last_custom else { return };
    let mut read = read(&settings, &save_dir);
    let chosen = read.find(pick);
    read.start_checks(|at, _| Some(at) == chosen);
    *library = read;
}

fn poll_checks(mut library: ResMut<Library>) {
    if library.bypass_change_detection().poll() {
        library.set_changed();
    }
}

/// The `MapId` to start a solo Run on: the Shipped Map picked, or the Custom Map's, if it can be
/// played. A Custom Map edited since it was picked is picked as it is now.
pub fn chosen(settings: &mut Settings, library: &Library) -> Result<MapId, String> {
    let Some(pick) = &settings.last_custom else { return Ok(settings.last_map) };
    let entry = library.find(pick).map(|at| &library.entries[at]).ok_or("the Custom Map picked is gone")?;
    let map = entry.map_id()?;
    if entry.pick() != settings.last_custom {
        settings.last_custom = entry.pick();
    }
    Ok(map)
}

// ---- shared pieces ----

/// A Map with its creator and Lineage, the names standing out: "**Fort** by Ana, from **Keep** by
/// Bo", and past three ancestors "…and N more".
pub fn credit(parent: &mut ChildSpawnerCommands, name: &str, creator: &str, lineage: &[LineageEntry], size: f32) {
    let span = |value: String, color: Color| (TextSpan::new(value), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color));
    let by = |creator: &str| if creator.is_empty() { String::new() } else { format!(" by {creator}") };
    parent
        .spawn((text(name, size, Color::WHITE), Node { max_width: percent(100.0), ..default() }))
        .with_children(|line| {
            line.spawn(span(by(creator), HINT_GREY));
            let (named, more) = ancestors(lineage);
            for entry in named {
                line.spawn(span(", from ".into(), HINT_GREY));
                line.spawn(span(entry.name.clone(), Color::WHITE));
                line.spawn(span(by(&entry.creator), HINT_GREY));
            }
            if more > 0 {
                line.spawn(span(format!(", {}", more_line(more)), HINT_GREY));
            }
        });
}

/// A column of widgets that fills its parent's width.
fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), align_items: AlignItems::FlexStart, ..default() }
}

/// A list the wheel scrolls.
fn list(width: f32) -> impl Bundle {
    (
        Scrollable,
        ScrollPosition::default(),
        Node { width: px(width), max_height: vh(64.0), max_width: percent(100.0), overflow: Overflow::scroll_y(), ..column(6.0) },
    )
}

fn heading(parent: &mut ChildSpawnerCommands, value: &str) {
    parent.spawn((text(value, 24.0, NEW_BEST_GOLD), Node { margin: UiRect::top(px(6.0)), ..default() }));
}

fn plain(parent: &mut ChildSpawnerCommands, value: impl Into<String>, size: f32, color: Color) {
    parent.spawn((text(value, size, color), Node { max_width: percent(100.0), ..default() }));
}

/// Why a Map can't be picked.
fn reasons(parent: &mut ChildSpawnerCommands, why: &[String], size: f32) {
    plain(parent, "Can't be picked:", size, ROUND_RED);
    for reason in why.iter().take(MOST_REASONS) {
        plain(parent, format!("- {reason}"), size, ROUND_RED);
    }
    if why.len() > MOST_REASONS {
        plain(parent, more_line(why.len() - MOST_REASONS), size, ROUND_RED);
    }
}

/// A Map's best Run Records on one board.
fn board<'a>(parent: &mut ChildSpawnerCommands, runs: impl Iterator<Item = &'a RunRecord>, entry: &Entry) {
    let current = entry.hash();
    let mut runs = runs.take(BOARD_ROWS).enumerate().peekable();
    if runs.peek().is_none() {
        plain(parent, "No Records yet.", 18.0, HINT_GREY);
        return;
    }
    for (rank, run) in runs {
        let earlier = if earlier_version(run, current) { "  (earlier version)" } else { "" };
        let line = format!(
            "{}. Round {}   {}   Kills {}   {}{earlier}",
            rank + 1,
            run.round,
            format_time(run.survived_secs),
            with_commas(run.kills.into()),
            format_date(run.date)
        );
        plain(parent, line, 18.0, Color::WHITE);
    }
}

fn players_line(mode: Mode, players: u8) -> String {
    format!("Records: {mode:?}, {players} Player{}", if players == 1 { "" } else { "s" })
}

/// The Mode screen's lines on the Map picked, and the way to the picker.
pub fn summary(board: &mut ChildSpawnerCommands, settings: &Settings, library: &Library, records: &RecordsFile) {
    let key = match &settings.last_custom {
        None => {
            plain(board, format!("Map: {}", settings.last_map.name()), 28.0, Color::WHITE);
            plain(board, settings.last_map.blurb(), 22.0, HINT_GREY);
            Some(MapKey::shipped(settings.last_map))
        }
        Some(pick) => match library.find(pick).map(|at| &library.entries[at]) {
            Some(entry) => {
                credit(board, &entry.name, &entry.creator, &entry.lineage, 28.0);
                match entry.playable() {
                    Playable::Yes if !entry.description.is_empty() => plain(board, &entry.description, 20.0, HINT_GREY),
                    Playable::Yes => {}
                    Playable::Checking => plain(board, "Checking the Map...", 20.0, HINT_GREY),
                    Playable::No(why) => reasons(board, &why[..why.len().min(2)], 18.0),
                }
                entry.key()
            }
            None => {
                plain(board, "The Custom Map you picked is gone: choose another.", 22.0, ROUND_RED);
                None
            }
        },
    };
    if let Some(key) = key {
        let best = records.records.board(&key, settings.last_mode, 1).next();
        let line = best.map_or_else(|| "No Records yet".into(), |run| format!("Best: Round {} in {}", run.round, format_time(run.survived_secs)));
        plain(board, line, 18.0, HINT_GREY);
    }
    button(board, "Change Map", MapsButton::Choose, 280.0);
}

// ---- the picker ----

/// Which entry is picked now: the Room's Map when picking for a Room, otherwise the Settings'.
fn picked_now(library: &Library, settings: &Settings, session: &CoopSession, for_room: bool) -> Option<usize> {
    let shipped = |map: MapId| library.entries.iter().position(|entry| entry.shipped == Some(map));
    match session {
        CoopSession::Host(hosting) if for_room => {
            let map = hosting.room.map();
            shipped(map).or_else(|| library.find(&custom_pick(map)?))
        }
        _ => match &settings.last_custom {
            Some(pick) => library.find(pick),
            None => shipped(settings.last_map),
        },
    }
}

/// The pick that names a Custom `MapId`'s version.
fn custom_pick(map: MapId) -> Option<CustomPick> {
    let file = map.layout().file;
    Some(CustomPick { key: MapKey::of(&file.map), hash: file.hash })
}

fn spawn_picker(
    mut commands: Commands,
    settings: Res<Settings>,
    save_dir: Res<SaveDir>,
    session: Res<CoopSession>,
    back_to: Res<BackTo>,
    mut library: ResMut<Library>,
    (mut picker, mut trouble): (ResMut<Picker>, ResMut<EditorTrouble>),
) {
    trouble.0.clear();
    let mut read = read(&settings, &save_dir);
    read.start_checks(|_, _| true);
    let for_room = back_to.maps == MainMenuScreen::Room;
    *picker = Picker { shown: picked_now(&read, &settings, &session, for_room), notice: String::new() };
    *library = read;
    let root = screen(&mut commands, MENU_BACKGROUND, |screen| {
        screen.spawn(text("MAPS", 48.0, Color::WHITE));
        screen.spawn((Notice, text("", 18.0, ROUND_RED)));
        screen
            .spawn(Node { column_gap: px(32.0), align_items: AlignItems::FlexStart, height: vh(64.0), max_width: percent(100.0), ..default() })
            .with_children(|panes| {
                panes.spawn((PickerList, list(440.0)));
                panes.spawn((PickerDetail, Node { width: px(640.0), ..column(8.0) }));
            });
        if for_room {
            screen.spawn(text(ROOM_NOTE, 16.0, HINT_GREY));
        }
        button(screen, "Back", MenuButton::Back, 280.0);
    });
    commands.entity(root).insert(DespawnOnExit(MainMenuScreen::Maps));
}

fn refresh_picker(
    mut commands: Commands,
    lists: Query<(Entity, Ref<PickerList>)>,
    details: Query<Entity, With<PickerDetail>>,
    library: Res<Library>,
    picker: Res<Picker>,
    settings: Res<Settings>,
    session: Res<CoopSession>,
    back_to: Res<BackTo>,
    records: Res<RecordsFile>,
) {
    let (Ok((list, added)), Ok(detail)) = (lists.single(), details.single()) else { return };
    if !(added.is_added() || library.is_changed() || picker.is_changed()) {
        return;
    }
    let for_room = back_to.maps == MainMenuScreen::Room;
    let picked = picked_now(&library, &settings, &session, for_room);
    commands.entity(list).despawn_children().with_children(|list| {
        for section in Section::ALL {
            heading(list, section.heading());
            let mut any = false;
            for (at, entry) in library.entries.iter().enumerate().filter(|(_, entry)| entry.section == section) {
                any = true;
                picker_row(list, at, entry, picker.shown == Some(at), picked == Some(at));
            }
            if !any {
                plain(list, "None yet.", 16.0, HINT_GREY);
            }
        }
    });
    let (mode, players) = match &*session {
        CoopSession::Host(hosting) if for_room => (hosting.room.mode(), hosting.room.players().max(1) as u8),
        _ => (settings.last_mode, 1),
    };
    commands.entity(detail).despawn_children().with_children(|detail| {
        let Some((at, entry)) = picker.shown.and_then(|at| Some((at, library.entries.get(at)?))) else {
            plain(detail, "Click a Map to see it.", 20.0, HINT_GREY);
            return;
        };
        if entry.shipped.is_some() {
            plain(detail, &entry.name, 30.0, Color::WHITE);
        } else {
            credit(detail, &entry.name, &entry.creator, &entry.lineage, 26.0);
        }
        if !entry.description.is_empty() {
            plain(detail, &entry.description, 18.0, HINT_GREY);
        }
        if entry.only_received() {
            plain(detail, "Received, and not saved to your Maps.", 18.0, HINT_GREY);
        }
        match entry.playable() {
            Playable::Yes => {}
            Playable::Checking => plain(detail, "Checking the Map...", 18.0, HINT_GREY),
            Playable::No(why) => reasons(detail, &why, 16.0),
        }
        if let Some(key) = entry.key() {
            heading(detail, &players_line(mode, players));
            board(detail, records.records.board(&key, mode, players), entry);
        }
        detail.spawn(Node { column_gap: px(12.0), margin: UiRect::top(px(8.0)), ..default() }).with_children(|row| {
            if entry.playable() == Playable::Yes {
                colored_button(row, "Use this Map", MapsButton::Use, 240.0, NEW_BEST_GOLD);
            }
            if entry.only_received() && entry.file.is_some() {
                button(row, "Save to my Maps", MapsButton::Keep(at), 240.0);
            }
        });
    });
}

/// One Map in the picker's list: its name, then for a Custom Map its creator and Lineage, and why
/// it can't be picked.
fn picker_row(list: &mut ChildSpawnerCommands, at: usize, entry: &Entry, shown: bool, picked: bool) {
    let background = if shown { Color::srgba(0.3, 0.08, 0.06, 0.95) } else { ROW_IDLE };
    let mut row = list.spawn((
        Button,
        Hovered::default(),
        MapsButton::Show(at),
        Node { width: percent(100.0), flex_shrink: 0.0, padding: UiRect::axes(px(12.0), px(6.0)), ..column(2.0) },
        BackgroundColor(background),
    ));
    // The row shown keeps its colour; the others answer the pointer.
    if !shown {
        row.insert(MenuButtonLook);
    }
    row.with_children(|row| {
        let color = match entry.playable() {
            Playable::No(_) => HINT_GREY,
            _ => Color::WHITE,
        };
        // A Custom Map's name comes with its credit; one that can't be read has only its folder's.
        if entry.shipped.is_none() && !entry.creator.is_empty() {
            credit(row, &entry.name, &entry.creator, &entry.lineage, 18.0);
        } else {
            plain(row, &entry.name, 20.0, color);
        }
        if picked {
            plain(row, "(picked)", 14.0, NEW_BEST_GOLD);
        }
        if entry.shipped.is_none() {
            match entry.playable() {
                Playable::Yes => {}
                Playable::Checking => plain(row, "Checking...", 14.0, HINT_GREY),
                Playable::No(why) => {
                    let more = if why.len() > 1 { format!(" ({})", more_line(why.len() - 1)) } else { String::new() };
                    plain(row, format!("Can't be picked: {}{more}", why.first().map_or("", String::as_str)), 14.0, ROUND_RED);
                }
            }
        }
    });
}

// ---- the Map Editor's menu ----

fn spawn_editor_menu(
    mut commands: Commands,
    settings: Res<Settings>,
    save_dir: Res<SaveDir>,
    mut library: ResMut<Library>,
    (mut picker, mut trouble): (ResMut<Picker>, ResMut<EditorTrouble>),
) {
    trouble.0.clear();
    *library = read(&settings, &save_dir);
    *picker = Picker::default();
    let root = screen(&mut commands, MENU_BACKGROUND, |screen| {
        screen.spawn(text("MAP EDITOR", 48.0, Color::WHITE));
        screen.spawn((Notice, text("", 18.0, ROUND_RED)));
        screen.spawn((EditorList, list(980.0)));
        screen.spawn(Node { column_gap: px(16.0), ..default() }).with_children(|row| {
            colored_button(row, "New Map", MapsButton::New, 240.0, NEW_BEST_GOLD);
            button(row, "Back", MenuButton::Back, 240.0);
        });
    });
    commands.entity(root).insert(DespawnOnExit(MainMenuScreen::MapEditor));
}

fn refresh_editor_menu(mut commands: Commands, lists: Query<(Entity, Ref<EditorList>)>, library: Res<Library>, settings: Res<Settings>) {
    let Ok((list, added)) = lists.single() else { return };
    if !(added.is_added() || library.is_changed()) {
        return;
    }
    commands.entity(list).despawn_children().with_children(|list| {
        let entries = || library.entries.iter().enumerate();
        heading(list, "Your Maps");
        let mut any = false;
        for (at, entry) in entries().filter(|(_, entry)| entry.in_my_maps()) {
            any = true;
            editor_row(list, entry, |buttons| {
                if entry.file.is_some() {
                    button(buttons, "Open", MapsButton::Open(at), 100.0);
                    if entry.creator != settings.name {
                        button(buttons, "Fork", MapsButton::Fork(at), 100.0);
                    }
                }
                button(buttons, "Delete", MapsButton::Delete(at), 100.0);
            });
        }
        if !any {
            plain(list, "None yet: make a New Map, or Fork one of ours.", 18.0, HINT_GREY);
        }
        if entries().any(|(_, entry)| entry.only_received()) {
            heading(list, "Received Maps");
            for (at, entry) in entries().filter(|(_, entry)| entry.only_received()) {
                editor_row(list, entry, |buttons| {
                    if entry.file.is_some() {
                        button(buttons, "Fork", MapsButton::Fork(at), 100.0);
                        button(buttons, "Save to my Maps", MapsButton::Keep(at), 220.0);
                    }
                });
            }
        }
        heading(list, "Shipped Maps: Fork one to change it");
        for (at, entry) in entries().filter(|(_, entry)| entry.shipped.is_some()) {
            editor_row(list, entry, |buttons| {
                if entry.file.is_some() {
                    button(buttons, "Fork", MapsButton::Fork(at), 100.0);
                } else {
                    plain(buttons, "not a Map File yet", 16.0, HINT_GREY);
                }
            });
        }
    });
}

/// A Map's name and credit, with its buttons to the right.
fn editor_row(list: &mut ChildSpawnerCommands, entry: &Entry, buttons: impl FnOnce(&mut ChildSpawnerCommands)) {
    list.spawn((
        Node { width: percent(100.0), flex_shrink: 0.0, column_gap: px(12.0), align_items: AlignItems::Center, padding: UiRect::axes(px(12.0), px(4.0)), ..default() },
        BackgroundColor(Color::srgba(0.1, 0.1, 0.1, 0.6)),
    ))
    .with_children(|row| {
        row.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: px(0.0), ..column(2.0) }).with_children(|about| {
            if entry.shipped.is_some() {
                plain(about, &entry.name, 20.0, Color::WHITE);
            } else {
                credit(about, &entry.name, &entry.creator, &entry.lineage, 20.0);
            }
            if entry.file.is_none()
                && entry.shipped.is_none()
                && let Playable::No(why) = entry.playable()
            {
                plain(about, why.join("; "), 14.0, ROUND_RED);
            }
        });
        row.spawn(Node { column_gap: px(8.0), align_items: AlignItems::Center, ..default() }).with_children(buttons);
    });
}

/// Asks a question over the menu, with a button for each answer.
fn ask(commands: &mut Commands, what: String, note: &str, answers: &[(&str, MapsButton)]) {
    commands
        .spawn((
            Question,
            Node { flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: px(14.0), ..full_screen() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.92)),
            GlobalZIndex(20),
            DespawnOnExit(MainMenuScreen::MapEditor),
        ))
        .with_children(|question| {
            question.spawn(text(what, 28.0, Color::WHITE));
            question.spawn((text(note, 20.0, HINT_GREY), Node { margin: UiRect::bottom(px(16.0)), ..default() }));
            for &(label, answer) in answers {
                button(question, label, answer, 420.0);
            }
            button(question, "Cancel", MapsButton::Cancel, 420.0);
        });
}

/// The Map already in the Player's Maps under `entry`'s Map id, if there is one, credited.
fn already_there(entry: &Entry, save_dir: &SaveDir) -> Option<String> {
    let dir = load::player_map_dir(save_dir.0.as_deref()?, entry.key()?.id);
    if !dir.join(MAP_RON).is_file() {
        return None;
    }
    Some(match load::load_dir(&dir, MapSource::Player) {
        Ok(there) => credit_line(&there.map.name, &there.map.creator, &there.map.lineage),
        Err(_) => "a Map that can't be read".into(),
    })
}

/// Forks `entry` into the Player's Maps and says where.
fn fork(entry: &Entry, name: &str, save_dir: &SaveDir) -> Result<PathBuf, String> {
    let from = entry.dir.as_ref().ok_or("this Map isn't a Map File yet")?;
    let mut doc = Document::open(from, entry.source).map_err(|error| error.to_string())?;
    doc.fork(name, save_dir.0.as_deref()).map(|saved| saved.dir).map_err(|error| error.to_string())
}

/// A button of these menus was clicked.
fn act(
    activate: On<Activate>,
    mut commands: Commands,
    buttons: Query<&MapsButton>,
    questions: Query<Entity, With<Question>>,
    mut settings: ResMut<Settings>,
    save_dir: Res<SaveDir>,
    mut library: ResMut<Library>,
    mut picker: ResMut<Picker>,
    mut request: ResMut<EditorRequest>,
    mut session: ResMut<CoopSession>,
    mut back_to: ResMut<BackTo>,
    (screen, mut next): (Option<Res<State<MainMenuScreen>>>, ResMut<NextState<MainMenuScreen>>),
) {
    let Ok(&action) = buttons.get(activate.entity) else { return };
    // The Editor and what it saves need a Name: it is who a Map is by.
    let editing = !matches!(action, MapsButton::Choose | MapsButton::Show(_) | MapsButton::Use | MapsButton::Keep(_) | MapsButton::Cancel);
    if editing && settings.name.trim().is_empty() {
        back_to.name = MainMenuScreen::MapEditor;
        next.set(MainMenuScreen::Name);
        return;
    }
    if !matches!(action, MapsButton::Show(_) | MapsButton::Choose) {
        for question in &questions {
            commands.entity(question).despawn();
        }
    }
    let entry = |at: usize| library.entries.get(at).cloned();
    // Set when something changed on disk, so the lists are read again, with the Map then to show.
    let mut changed: Option<Option<CustomPick>> = None;
    match action {
        MapsButton::Choose => {
            back_to.maps = MainMenuScreen::Mode;
            next.set(MainMenuScreen::Maps);
        }
        MapsButton::Show(at) => {
            picker.shown = Some(at);
            picker.notice.clear();
        }
        MapsButton::Use => {
            let Some(chosen) = picker.shown.and_then(entry) else { return };
            match chosen.map_id() {
                Ok(map) => {
                    if back_to.maps == MainMenuScreen::Room {
                        if let CoopSession::Host(hosting) = &mut *session {
                            hosting.edit(|room| room.set_map(map));
                        }
                    } else if let Some(pick) = chosen.pick() {
                        settings.last_custom = Some(pick);
                    } else {
                        settings.last_map = map;
                        settings.last_custom = None;
                    }
                    next.set(back_to.maps);
                }
                Err(why) => picker.notice = why,
            }
        }
        MapsButton::Keep(at) => {
            let Some(kept) = entry(at) else { return };
            let (pick, Some(file)) = (kept.pick(), kept.file) else { return };
            match library::keep(&file, save_dir.0.as_deref()) {
                Ok(_) => {
                    picker.notice = format!("Saved {} to your Maps.", map_heading(&file.map.name, &file.map.creator));
                    changed = Some(pick);
                }
                Err(why) => picker.notice = why,
            }
        }
        MapsButton::MapEditor => next.set(MainMenuScreen::MapEditor),
        MapsButton::New => match library::create(&settings.name, save_dir.0.as_deref()) {
            Ok(dir) => request.0 = Some((dir, MapSource::Player)),
            Err(why) => picker.notice = why,
        },
        MapsButton::Open(at) => {
            if let Some(entry) = entry(at)
                && let Some(dir) = entry.dir
            {
                request.0 = Some((dir, entry.source));
            }
        }
        MapsButton::Fork(at) => {
            let Some(entry) = entry(at) else { return };
            if let Some(there) = already_there(&entry, &save_dir) {
                ask(
                    &mut commands,
                    format!("Your Maps already hold {there}"),
                    "A new Fork takes its place there. A copy of it is kept as a backup file.",
                    &[("Open the one there", MapsButton::OpenThere(at)), ("Replace it with a new Fork", MapsButton::ForkOver(at))],
                );
            } else {
                match fork(&entry, &settings.name, &save_dir) {
                    Ok(dir) => request.0 = Some((dir, MapSource::Player)),
                    Err(why) => picker.notice = why,
                }
            }
        }
        MapsButton::OpenThere(at) => {
            if let (Some(key), Some(save)) = (entry(at).and_then(|entry| entry.key()), &save_dir.0) {
                request.0 = Some((load::player_map_dir(save, key.id), MapSource::Player));
            }
        }
        MapsButton::ForkOver(at) => match entry(at).ok_or_else(|| "the Map is gone".to_string()).and_then(|entry| fork(&entry, &settings.name, &save_dir)) {
            Ok(dir) => request.0 = Some((dir, MapSource::Player)),
            Err(why) => picker.notice = why,
        },
        MapsButton::Delete(at) => {
            let Some(entry) = entry(at) else { return };
            ask(
                &mut commands,
                format!("Delete {}?", map_heading(&entry.name, &entry.creator)),
                "The Map File is removed from your Maps for good. Its Records are kept.",
                &[("Delete", MapsButton::ConfirmDelete(at))],
            );
        }
        MapsButton::ConfirmDelete(at) => {
            let Some(dir) = entry(at).and_then(|entry| entry.dir) else { return };
            match library::delete(&dir, save_dir.0.as_deref()) {
                Ok(()) => {
                    picker.notice = "Deleted.".into();
                    changed = Some(None);
                }
                Err(why) => picker.notice = why,
            }
        }
        MapsButton::Cancel => {}
    }
    if let Some(show) = changed {
        let mut read = read(&settings, &save_dir);
        if screen.is_some_and(|screen| *screen.get() == MainMenuScreen::Maps) {
            read.start_checks(|_, _| true);
        }
        picker.shown = show.and_then(|pick| read.find(&pick));
        *library = read;
    }
}

fn say(picker: Res<Picker>, trouble: Res<EditorTrouble>, mut texts: Query<&mut Text, With<Notice>>) {
    let shown = if trouble.0.is_empty() { &picker.notice } else { &trouble.0 };
    for mut text in &mut texts {
        if text.0 != *shown {
            text.0.clone_from(shown);
        }
    }
}

#[cfg(test)]
mod tests;

//! The menus about Maps: the picker (the Mode screen's and the Co-op Room's), the Mode screen's
//! lines on the Map picked, and the Map Editor's menu of the Player's Maps (New, Open, Fork and
//! Delete). The lists themselves are `maps::library`'s.
//!
//! A Custom Map's pick is remembered by its key and hash (`Settings::last_custom`), never by a
//! `MapId`, which for a Custom Map means nothing in another launch.

use std::path::PathBuf;

use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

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
use crate::ui::gui::{self, GameUiCamera, GameUiPass};
use crate::ui::hud::with_commas;
use crate::ui::menu::{BackTo, MenuChoice};

/// The most reasons a Map that can't be picked lists; the rest are counted.
const MOST_REASONS: usize = 6;
/// The most Run Records the picker shows of a Map.
const BOARD_ROWS: usize = 5;
/// What the picker says in a Room of Custom Maps, which the Host can't send yet.
const ROOM_NOTE: &str = "A Custom Map can't be sent yet: a Player without your copy of it is turned away.";
/// The Map Editor's question dims the menu under it.
const QUESTION_BACKGROUND: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0, 0, 0, 235);
const PANE_GAP: f32 = 32.0;
const LIST_WIDTH: f32 = 440.0;
const DETAIL_WIDTH: f32 = 640.0;
const EDITOR_WIDTH: f32 = 980.0;

/// What a button of these menus asks for. Drawn by the egui screens below, carried out by `act`.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapsChoice {
    /// From the Mode screen: opens the picker.
    Choose,
    /// Shows this entry of the picker's list beside it.
    Show(usize),
    /// Picks the entry shown.
    Use,
    /// "Save to my Maps".
    Keep(usize),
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

/// The question a Fork or a Delete asks first, over the Map Editor's menu.
#[derive(Resource, Default)]
struct Asking(Option<Question>);

struct Question {
    what: String,
    note: String,
    answers: Vec<(&'static str, MapsChoice)>,
}

pub struct MapMenusPlugin;

impl Plugin for MapMenusPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Library>()
            .init_resource::<Picker>()
            .init_resource::<Asking>()
            .init_resource::<EditorRequest>()
            .init_resource::<EditorTrouble>()
            .add_message::<MapsChoice>()
            .add_systems(OnEnter(MainMenuScreen::Maps), enter_picker)
            .add_systems(OnEnter(MainMenuScreen::MapEditor), enter_editor_menu)
            .add_systems(OnExit(MainMenuScreen::MapEditor), |mut asking: ResMut<Asking>| asking.0 = None)
            .add_systems(Update, (poll_checks, act).chain().run_if(in_state(GameState::MainMenu)))
            .add_systems(
                GameUiPass,
                (
                    show_picker.run_if(in_state(MainMenuScreen::Maps)),
                    (show_editor_menu, show_question).chain().run_if(in_state(MainMenuScreen::MapEditor)),
                ),
            );
    }
}

fn read(settings: &Settings, save_dir: &SaveDir) -> Library {
    Library::load(save_dir.0.as_deref(), &crate::storage::assets::root(), &settings.name)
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

/// A run of words in one size and colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Span(String, f32, egui::Color32);

/// A line of these menus: spans that may differ in colour, drawn together.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Words(Vec<Span>);

impl Words {
    fn plain(value: impl Into<String>, size: f32, colour: egui::Color32) -> Self {
        Self(vec![Span(value.into(), size, colour)])
    }

    /// What the line says.
    pub fn string(&self) -> String {
        self.0.iter().map(|span| span.0.as_str()).collect()
    }

    /// Lines drawn as one block, a new line between them.
    fn job(lines: &[Words], width: f32) -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = width;
        for (at, line) in lines.iter().enumerate() {
            if at > 0 {
                job.append("\n", 0.0, egui::TextFormat { font_id: egui::FontId::proportional(14.0), ..default() });
            }
            for Span(words, size, colour) in &line.0 {
                job.append(words, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(*size), color: *colour, ..default() });
            }
        }
        job
    }

    fn show(&self, ui: &mut egui::Ui) {
        ui.label(Self::job(std::slice::from_ref(self), ui.available_width()));
    }
}

fn heading(value: &str) -> Words {
    Words::plain(value, 24.0, gui::NEW_BEST_GOLD)
}

/// A Map with its creator and Lineage, the names standing out: "**Fort** by Ana, from **Keep** by
/// Bo", and past three ancestors "…and N more".
fn credit_words(name: &str, creator: &str, lineage: &[LineageEntry], size: f32) -> Words {
    let by = |creator: &str| if creator.is_empty() { String::new() } else { format!(" by {creator}") };
    let mut spans = vec![Span(name.into(), size, gui::TEXT_WHITE), Span(by(creator), size, gui::HINT_GREY)];
    let (named, more) = ancestors(lineage);
    for entry in named {
        spans.push(Span(", from ".into(), size, gui::HINT_GREY));
        spans.push(Span(entry.name.clone(), size, gui::TEXT_WHITE));
        spans.push(Span(by(&entry.creator), size, gui::HINT_GREY));
    }
    if more > 0 {
        spans.push(Span(format!(", {}", more_line(more)), size, gui::HINT_GREY));
    }
    Words(spans)
}

/// Why a Map can't be picked.
fn reasons(why: &[String], size: f32) -> Vec<Words> {
    let red = |value: String| Words::plain(value, size, gui::ROUND_RED);
    let mut lines = vec![red("Can't be picked:".into())];
    lines.extend(why.iter().take(MOST_REASONS).map(|reason| red(format!("- {reason}"))));
    if why.len() > MOST_REASONS {
        lines.push(red(more_line(why.len() - MOST_REASONS)));
    }
    lines
}

/// A Map's best Run Records on one board.
fn board<'a>(runs: impl Iterator<Item = &'a RunRecord>, entry: &Entry) -> Vec<Words> {
    let current = entry.hash();
    let runs: Vec<_> = runs.take(BOARD_ROWS).collect();
    if runs.is_empty() {
        return vec![Words::plain("No Records yet.", 18.0, gui::HINT_GREY)];
    }
    runs.into_iter()
        .enumerate()
        .map(|(rank, run)| {
            let earlier = if earlier_version(run, current) { "  (earlier version)" } else { "" };
            let line = format!(
                "{}. Round {}   {}   Kills {}   {}{earlier}",
                rank + 1,
                run.round,
                format_time(run.survived_secs),
                with_commas(run.kills.into()),
                format_date(run.date)
            );
            Words::plain(line, 18.0, gui::TEXT_WHITE)
        })
        .collect()
}

fn players_line(mode: Mode, players: u8) -> String {
    format!("Records: {mode:?}, {players} Player{}", if players == 1 { "" } else { "s" })
}

/// The Mode screen's lines on the Map picked.
pub fn summary_lines(settings: &Settings, library: &Library, records: &RecordsFile) -> Vec<Words> {
    let mut lines = Vec::new();
    let key = match &settings.last_custom {
        None => {
            lines.push(Words::plain(format!("Map: {}", settings.last_map.name()), 28.0, gui::TEXT_WHITE));
            lines.push(Words::plain(settings.last_map.blurb(), 22.0, gui::HINT_GREY));
            Some(MapKey::shipped(settings.last_map))
        }
        Some(pick) => match library.find(pick).map(|at| &library.entries[at]) {
            Some(entry) => {
                lines.push(credit_words(&entry.name, &entry.creator, &entry.lineage, 28.0));
                match entry.playable() {
                    Playable::Yes if !entry.description.is_empty() => lines.push(Words::plain(&entry.description, 20.0, gui::HINT_GREY)),
                    Playable::Yes => {}
                    Playable::Checking => lines.push(Words::plain("Checking the Map...", 20.0, gui::HINT_GREY)),
                    Playable::No(why) => lines.extend(reasons(&why[..why.len().min(2)], 18.0)),
                }
                entry.key()
            }
            None => {
                lines.push(Words::plain("The Custom Map you picked is gone: choose another.", 22.0, gui::ROUND_RED));
                None
            }
        },
    };
    if let Some(key) = key {
        let best = records.records.board(&key, settings.last_mode, 1).next();
        let line = best.map_or_else(|| "No Records yet".into(), |run| format!("Best: Round {} in {}", run.round, format_time(run.survived_secs)));
        lines.push(Words::plain(line, 18.0, gui::HINT_GREY));
    }
    lines
}

/// The Mode screen's lines on the Map picked, and the way to the picker. True when "Change Map"
/// was clicked.
pub fn summary(ui: &mut egui::Ui, settings: &Settings, library: &Library, records: &RecordsFile) -> bool {
    for line in summary_lines(settings, library, records) {
        line.show(ui);
    }
    gui::button(ui, "Change Map", 280.0, gui::TEXT_WHITE, true).clicked()
}

/// A Map's name and credit in the Bevy UI, for the Co-op Room, which hasn't moved to egui yet.
pub fn credit(parent: &mut ChildSpawnerCommands, name: &str, creator: &str, lineage: &[LineageEntry], size: f32) {
    use crate::ui::hud::text;
    use crate::ui::menu::HINT_GREY;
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

/// Before the picker is shown: reads the Maps and starts checking them.
fn enter_picker(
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
}

/// One thing in the picker's list.
#[derive(Debug, PartialEq)]
enum ListItem {
    Heading(Words),
    Note(Words),
    /// A Map: its lines, drawn as one button.
    Row { at: usize, lines: Vec<Words>, shown: bool },
}

impl ListItem {
    /// What the item says, line by line.
    fn strings(&self) -> Vec<String> {
        match self {
            Self::Heading(words) | Self::Note(words) => vec![words.string()],
            Self::Row { lines, .. } => lines.iter().map(Words::string).collect(),
        }
    }
}

fn picker_list(library: &Library, picker: &Picker, picked: Option<usize>) -> Vec<ListItem> {
    let mut items = Vec::new();
    for section in Section::ALL {
        items.push(ListItem::Heading(heading(section.heading())));
        let mut any = false;
        for (at, entry) in library.entries.iter().enumerate().filter(|(_, entry)| entry.section == section) {
            any = true;
            items.push(ListItem::Row { at, lines: picker_row(entry, picked == Some(at)), shown: picker.shown == Some(at) });
        }
        if !any {
            items.push(ListItem::Note(Words::plain("None yet.", 16.0, gui::HINT_GREY)));
        }
    }
    items
}

/// One Map in the picker's list: its name, then for a Custom Map its creator and Lineage, and why
/// it can't be picked.
fn picker_row(entry: &Entry, picked: bool) -> Vec<Words> {
    let colour = match entry.playable() {
        Playable::No(_) => gui::HINT_GREY,
        _ => gui::TEXT_WHITE,
    };
    let mut lines = Vec::new();
    // A Custom Map's name comes with its credit; one that can't be read has only its folder's.
    if entry.shipped.is_none() && !entry.creator.is_empty() {
        lines.push(credit_words(&entry.name, &entry.creator, &entry.lineage, 18.0));
    } else {
        lines.push(Words::plain(&entry.name, 20.0, colour));
    }
    if picked {
        lines.push(Words::plain("(picked)", 14.0, gui::NEW_BEST_GOLD));
    }
    if entry.shipped.is_none() {
        match entry.playable() {
            Playable::Yes => {}
            Playable::Checking => lines.push(Words::plain("Checking...", 14.0, gui::HINT_GREY)),
            Playable::No(why) => {
                let more = if why.len() > 1 { format!(" ({})", more_line(why.len() - 1)) } else { String::new() };
                lines.push(Words::plain(format!("Can't be picked: {}{more}", why.first().map_or("", String::as_str)), 14.0, gui::ROUND_RED));
            }
        }
    }
    lines
}

/// The picker's pane on the entry shown: its lines, and the buttons under them.
#[derive(Debug, PartialEq, Default)]
struct Detail {
    lines: Vec<Words>,
    buttons: Vec<(&'static str, MapsChoice, egui::Color32)>,
}

fn picker_detail(shown: Option<(usize, &Entry)>, mode: Mode, players: u8, records: &RecordsFile) -> Detail {
    let Some((at, entry)) = shown else {
        return Detail { lines: vec![Words::plain("Click a Map to see it.", 20.0, gui::HINT_GREY)], buttons: Vec::new() };
    };
    let mut lines = Vec::new();
    if entry.shipped.is_some() {
        lines.push(Words::plain(&entry.name, 30.0, gui::TEXT_WHITE));
    } else {
        lines.push(credit_words(&entry.name, &entry.creator, &entry.lineage, 26.0));
    }
    if !entry.description.is_empty() {
        lines.push(Words::plain(&entry.description, 18.0, gui::HINT_GREY));
    }
    if entry.only_received() {
        lines.push(Words::plain("Received, and not saved to your Maps.", 18.0, gui::HINT_GREY));
    }
    match entry.playable() {
        Playable::Yes => {}
        Playable::Checking => lines.push(Words::plain("Checking the Map...", 18.0, gui::HINT_GREY)),
        Playable::No(why) => lines.extend(reasons(&why, 16.0)),
    }
    if let Some(key) = entry.key() {
        lines.push(heading(&players_line(mode, players)));
        lines.extend(board(records.records.board(&key, mode, players), entry));
    }
    let mut buttons = Vec::new();
    if entry.playable() == Playable::Yes {
        buttons.push(("Use this Map", MapsChoice::Use, gui::NEW_BEST_GOLD));
    }
    if entry.only_received() && entry.file.is_some() {
        buttons.push(("Save to my Maps", MapsChoice::Keep(at), gui::TEXT_WHITE));
    }
    Detail { lines, buttons }
}

/// What the picker shows now: the list, and the pane on the entry shown.
fn picker_view(
    library: &Library,
    picker: &Picker,
    settings: &Settings,
    session: &CoopSession,
    for_room: bool,
    records: &RecordsFile,
) -> (Vec<ListItem>, Detail) {
    let picked = picked_now(library, settings, session, for_room);
    let (mode, players) = match session {
        CoopSession::Host(hosting) if for_room => (hosting.room.mode(), hosting.room.players().max(1) as u8),
        _ => (settings.last_mode, 1),
    };
    let shown = picker.shown.and_then(|at| Some((at, library.entries.get(at)?)));
    (picker_list(library, picker, picked), picker_detail(shown, mode, players, records))
}

/// The notice at the top of the Maps menus: what these menus last had to say.
fn notice<'a>(picker: &'a Picker, trouble: &'a EditorTrouble) -> &'a str {
    if trouble.0.is_empty() { &picker.notice } else { &trouble.0 }
}

fn show_picker(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    library: Res<Library>,
    picker: Res<Picker>,
    settings: Res<Settings>,
    session: Res<CoopSession>,
    back_to: Res<BackTo>,
    records: Res<RecordsFile>,
    trouble: Res<EditorTrouble>,
    mut choices: (MessageWriter<MapsChoice>, MessageWriter<MenuChoice>),
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let for_room = back_to.maps == MainMenuScreen::Room;
    let (list, detail) = picker_view(&library, &picker, &settings, &session, for_room, &records);
    let height = ctx.content_rect().height() * 0.64;
    let shown_notice = notice(&picker, &trouble);
    gui::screen(&ctx, "maps", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "MAPS", 48.0, gui::TEXT_WHITE);
        if !shown_notice.is_empty() {
            gui::label(ui, shown_notice, 18.0, gui::ROUND_RED);
        }
        ui.allocate_ui_with_layout(egui::vec2(LIST_WIDTH + PANE_GAP + DETAIL_WIDTH, height), egui::Layout::left_to_right(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = PANE_GAP;
            ui.allocate_ui_with_layout(egui::vec2(LIST_WIDTH, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::ScrollArea::vertical().id_salt("maps-list").max_height(height).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for item in &list {
                        match item {
                            ListItem::Heading(words) | ListItem::Note(words) => words.show(ui),
                            ListItem::Row { at, lines, shown } => {
                                let job = Words::job(lines, ui.available_width() - 24.0);
                                let mut row = egui::Button::new(job).min_size(egui::vec2(ui.available_width(), 0.0));
                                // The row shown keeps its colour; the others answer the pointer.
                                if *shown {
                                    row = row.fill(gui::BUTTON_HOVER);
                                }
                                if ui.add(row).clicked() {
                                    choices.0.write(MapsChoice::Show(*at));
                                }
                            }
                        }
                    }
                });
            });
            ui.allocate_ui_with_layout(egui::vec2(DETAIL_WIDTH, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                for line in &detail.lines {
                    line.show(ui);
                }
                ui.horizontal(|ui| {
                    for (label, choice, colour) in &detail.buttons {
                        if gui::button(ui, label, 240.0, *colour, true).clicked() {
                            choices.0.write(*choice);
                        }
                    }
                });
            });
        });
        if for_room {
            gui::label(ui, ROOM_NOTE, 16.0, gui::HINT_GREY);
        }
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            choices.1.write(MenuChoice::Back);
        }
    });
}

// ---- the Map Editor's menu ----

fn enter_editor_menu(
    settings: Res<Settings>,
    save_dir: Res<SaveDir>,
    mut library: ResMut<Library>,
    (mut picker, mut trouble, mut asking): (ResMut<Picker>, ResMut<EditorTrouble>, ResMut<Asking>),
) {
    trouble.0.clear();
    *library = read(&settings, &save_dir);
    *picker = Picker::default();
    asking.0 = None;
}

/// One thing in the Map Editor's list.
#[derive(Debug, PartialEq)]
enum EditorItem {
    Heading(Words),
    Note(Words),
    /// A Map's name and credit, with its buttons to the right (or a note in their place).
    Row { about: Vec<Words>, buttons: Vec<(&'static str, f32, MapsChoice)>, aside: Option<Words> },
}

impl EditorItem {
    fn strings(&self) -> Vec<String> {
        match self {
            Self::Heading(words) | Self::Note(words) => vec![words.string()],
            Self::Row { about, aside, .. } => about.iter().chain(aside).map(Words::string).collect(),
        }
    }
}

fn editor_items(library: &Library, settings: &Settings) -> Vec<EditorItem> {
    let entries = || library.entries.iter().enumerate();
    let mut items = vec![EditorItem::Heading(heading("Your Maps"))];
    let mut any = false;
    for (at, entry) in entries().filter(|(_, entry)| entry.in_my_maps()) {
        any = true;
        let mut buttons = Vec::new();
        if entry.file.is_some() {
            buttons.push(("Open", 100.0, MapsChoice::Open(at)));
            if entry.creator != settings.name {
                buttons.push(("Fork", 100.0, MapsChoice::Fork(at)));
            }
        }
        buttons.push(("Delete", 100.0, MapsChoice::Delete(at)));
        items.push(editor_row(entry, buttons, None));
    }
    if !any {
        items.push(EditorItem::Note(Words::plain("None yet: make a New Map, or Fork one of ours.", 18.0, gui::HINT_GREY)));
    }
    if entries().any(|(_, entry)| entry.only_received()) {
        items.push(EditorItem::Heading(heading("Received Maps")));
        for (at, entry) in entries().filter(|(_, entry)| entry.only_received()) {
            let mut buttons = Vec::new();
            if entry.file.is_some() {
                buttons.push(("Fork", 100.0, MapsChoice::Fork(at)));
                buttons.push(("Save to my Maps", 220.0, MapsChoice::Keep(at)));
            }
            items.push(editor_row(entry, buttons, None));
        }
    }
    items.push(EditorItem::Heading(heading("Shipped Maps: Fork one to change it")));
    for (at, entry) in entries().filter(|(_, entry)| entry.shipped.is_some()) {
        if entry.file.is_some() {
            items.push(editor_row(entry, vec![("Fork", 100.0, MapsChoice::Fork(at))], None));
        } else {
            items.push(editor_row(entry, Vec::new(), Some(Words::plain("not a Map File yet", 16.0, gui::HINT_GREY))));
        }
    }
    items
}

/// A Map's name and credit, with its buttons to the right.
fn editor_row(entry: &Entry, buttons: Vec<(&'static str, f32, MapsChoice)>, aside: Option<Words>) -> EditorItem {
    let mut about = Vec::new();
    if entry.shipped.is_some() {
        about.push(Words::plain(&entry.name, 20.0, gui::TEXT_WHITE));
    } else {
        about.push(credit_words(&entry.name, &entry.creator, &entry.lineage, 20.0));
    }
    if entry.file.is_none()
        && entry.shipped.is_none()
        && let Playable::No(why) = entry.playable()
    {
        about.push(Words::plain(why.join("; "), 14.0, gui::ROUND_RED));
    }
    EditorItem::Row { about, buttons, aside }
}

fn show_editor_menu(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    library: Res<Library>,
    picker: Res<Picker>,
    settings: Res<Settings>,
    trouble: Res<EditorTrouble>,
    mut choices: (MessageWriter<MapsChoice>, MessageWriter<MenuChoice>),
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let items = editor_items(&library, &settings);
    let height = ctx.content_rect().height() * 0.64;
    let shown_notice = notice(&picker, &trouble);
    gui::screen(&ctx, "map-editor-menu", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "MAP EDITOR", 48.0, gui::TEXT_WHITE);
        if !shown_notice.is_empty() {
            gui::label(ui, shown_notice, 18.0, gui::ROUND_RED);
        }
        ui.allocate_ui_with_layout(egui::vec2(EDITOR_WIDTH, height), egui::Layout::top_down(egui::Align::Min), |ui| {
            egui::ScrollArea::vertical().id_salt("map-editor-list").max_height(height).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for item in &items {
                    match item {
                        EditorItem::Heading(words) | EditorItem::Note(words) => words.show(ui),
                        EditorItem::Row { about, buttons, aside } => {
                            egui::Frame::new()
                                .fill(egui::Color32::from_rgba_unmultiplied(26, 26, 26, 153))
                                .inner_margin(egui::Margin::symmetric(12, 4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 8.0;
                                        let used: f32 = buttons.iter().map(|(_, width, _)| width + 8.0).sum::<f32>() + if aside.is_some() { 160.0 } else { 0.0 };
                                        ui.allocate_ui_with_layout(
                                            egui::vec2((ui.available_width() - used - 8.0).max(120.0), 0.0),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                for line in about {
                                                    line.show(ui);
                                                }
                                            },
                                        );
                                        for (label, width, choice) in buttons {
                                            if gui::button(ui, label, *width, gui::TEXT_WHITE, true).clicked() {
                                                choices.0.write(*choice);
                                            }
                                        }
                                        if let Some(aside) = aside {
                                            aside.show(ui);
                                        }
                                    });
                                });
                        }
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            // The two buttons side by side, centred.
            ui.add_space(((ui.available_width() - 2.0 * 240.0 - 16.0) / 2.0).max(0.0));
            if gui::button(ui, "New Map", 240.0, gui::NEW_BEST_GOLD, true).clicked() {
                choices.0.write(MapsChoice::New);
            }
            if gui::button(ui, "Back", 240.0, gui::TEXT_WHITE, true).clicked() {
                choices.1.write(MenuChoice::Back);
            }
        });
    });
}

/// Asks a question over the menu, with a button for each answer.
fn ask(asking: &mut Asking, what: String, note: &str, answers: &[(&'static str, MapsChoice)]) {
    asking.0 = Some(Question { what, note: note.into(), answers: answers.to_vec() });
}

fn show_question(mut contexts: Query<&mut EguiContext, With<GameUiCamera>>, asking: Res<Asking>, mut choices: MessageWriter<MapsChoice>) {
    let (Ok(mut context), Some(question)) = (contexts.single_mut(), &asking.0) else { return };
    let ctx = context.get_mut().clone();
    gui::screen(&ctx, "map-editor-question", egui::Order::Foreground, QUESTION_BACKGROUND, |ui| {
        gui::label(ui, &question.what, 28.0, gui::TEXT_WHITE);
        gui::label(ui, &question.note, 20.0, gui::HINT_GREY);
        ui.add_space(6.0);
        for &(label, answer) in &question.answers {
            if gui::button(ui, label, 420.0, gui::TEXT_WHITE, true).clicked() {
                choices.write(answer);
            }
        }
        if gui::button(ui, "Cancel", 420.0, gui::TEXT_WHITE, true).clicked() {
            choices.write(MapsChoice::Cancel);
        }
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

/// Carries out what a button of these menus asked for.
fn act(
    mut choices: MessageReader<MapsChoice>,
    mut asking: ResMut<Asking>,
    mut settings: ResMut<Settings>,
    save_dir: Res<SaveDir>,
    mut library: ResMut<Library>,
    mut picker: ResMut<Picker>,
    mut request: ResMut<EditorRequest>,
    mut session: ResMut<CoopSession>,
    mut back_to: ResMut<BackTo>,
    (screen, mut next): (Option<Res<State<MainMenuScreen>>>, ResMut<NextState<MainMenuScreen>>),
) {
    for &action in choices.read() {
        carry_out(
            action,
            &mut asking,
            &mut settings,
            &save_dir,
            &mut library,
            &mut picker,
            &mut request,
            &mut session,
            &mut back_to,
            screen.as_deref().map(|screen| *screen.get()),
            &mut next,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn carry_out(
    action: MapsChoice,
    asking: &mut Asking,
    settings: &mut Settings,
    save_dir: &SaveDir,
    library: &mut Library,
    picker: &mut Picker,
    request: &mut EditorRequest,
    session: &mut CoopSession,
    back_to: &mut BackTo,
    screen: Option<MainMenuScreen>,
    next: &mut NextState<MainMenuScreen>,
) {
    // The Editor and what it saves need a Name: it is who a Map is by.
    let editing = !matches!(action, MapsChoice::Choose | MapsChoice::Show(_) | MapsChoice::Use | MapsChoice::Keep(_) | MapsChoice::Cancel);
    if editing && settings.name.trim().is_empty() {
        back_to.name = MainMenuScreen::MapEditor;
        next.set(MainMenuScreen::Name);
        return;
    }
    if !matches!(action, MapsChoice::Show(_) | MapsChoice::Choose) {
        asking.0 = None;
    }
    let entry = |at: usize| library.entries.get(at).cloned();
    // Set when something changed on disk, so the lists are read again, with the Map then to show.
    let mut changed: Option<Option<CustomPick>> = None;
    match action {
        MapsChoice::Choose => {
            back_to.maps = MainMenuScreen::Mode;
            next.set(MainMenuScreen::Maps);
        }
        MapsChoice::Show(at) => {
            picker.shown = Some(at);
            picker.notice.clear();
        }
        MapsChoice::Use => {
            let Some(chosen) = picker.shown.and_then(entry) else { return };
            match chosen.map_id() {
                Ok(map) => {
                    if back_to.maps == MainMenuScreen::Room {
                        if let CoopSession::Host(hosting) = session {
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
        MapsChoice::Keep(at) => {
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
        MapsChoice::New => match library::create(&settings.name, save_dir.0.as_deref()) {
            Ok(dir) => request.0 = Some((dir, MapSource::Player)),
            Err(why) => picker.notice = why,
        },
        MapsChoice::Open(at) => {
            if let Some(entry) = entry(at)
                && let Some(dir) = entry.dir
            {
                request.0 = Some((dir, entry.source));
            }
        }
        MapsChoice::Fork(at) => {
            let Some(entry) = entry(at) else { return };
            if let Some(there) = already_there(&entry, save_dir) {
                ask(
                    asking,
                    format!("Your Maps already hold {there}"),
                    "A new Fork takes its place there. A copy of it is kept as a backup file.",
                    &[("Open the one there", MapsChoice::OpenThere(at)), ("Replace it with a new Fork", MapsChoice::ForkOver(at))],
                );
            } else {
                match fork(&entry, &settings.name, save_dir) {
                    Ok(dir) => request.0 = Some((dir, MapSource::Player)),
                    Err(why) => picker.notice = why,
                }
            }
        }
        MapsChoice::OpenThere(at) => {
            if let (Some(key), Some(save)) = (entry(at).and_then(|entry| entry.key()), &save_dir.0) {
                request.0 = Some((load::player_map_dir(save, key.id), MapSource::Player));
            }
        }
        MapsChoice::ForkOver(at) => match entry(at).ok_or_else(|| "the Map is gone".to_string()).and_then(|entry| fork(&entry, &settings.name, save_dir)) {
            Ok(dir) => request.0 = Some((dir, MapSource::Player)),
            Err(why) => picker.notice = why,
        },
        MapsChoice::Delete(at) => {
            let Some(entry) = entry(at) else { return };
            ask(
                asking,
                format!("Delete {}?", map_heading(&entry.name, &entry.creator)),
                "The Map File is removed from your Maps for good. Its Records are kept.",
                &[("Delete", MapsChoice::ConfirmDelete(at))],
            );
        }
        MapsChoice::ConfirmDelete(at) => {
            let Some(dir) = entry(at).and_then(|entry| entry.dir) else { return };
            match library::delete(&dir, save_dir.0.as_deref()) {
                Ok(()) => {
                    picker.notice = "Deleted.".into();
                    changed = Some(None);
                }
                Err(why) => picker.notice = why,
            }
        }
        MapsChoice::Cancel => {}
    }
    if let Some(show) = changed {
        let mut read = read(settings, save_dir);
        if screen == Some(MainMenuScreen::Maps) {
            read.start_checks(|_, _| true);
        }
        picker.shown = show.and_then(|pick| read.find(&pick));
        *library = read;
    }
}

#[cfg(test)]
mod tests;

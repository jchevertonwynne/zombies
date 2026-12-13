//! Co-op's menus: the Co-op screen, the Name prompt, Join and the Room.
//!
//! The Room's rules live in `net::room` and the lobby's calls in `net::lobby`; this is the
//! screens over them. A Room is open only while the Room screen is, or while the Armory
//! opened from it is: leaving either closes it. Solo never builds any of this.

use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

use crate::run::gauntlet::progress::GauntletFile;
use crate::maps::library::{self, Library};
use crate::maps::map::MapId;
use crate::ui::gui::{self, GameUiCamera, GameUiPass};
use crate::ui::maps::credit_words;
use crate::ui::menu::{BackTo, MenuChoice};
use crate::run::dev::DevMode;
use crate::run::mode::Mode;
use crate::net::lobby::{Listed, Listing, LobbyClient, Status, read_map_hash, read_status_line, status_line, with_map_hash};
use crate::net::link::Link;
use crate::net::protocol::{Refusal, RoomMap, RoomView, TrackState, Unlocks, clean_name};
use crate::net::room::{Hosting, Joined, Joining, Room};
use crate::net::transport::Transport;
use crate::players::player::Seat;
use crate::storage::settings::{SaveDir, Settings};
use crate::state::{GameState, MainMenuScreen};
use crate::tuning::*;

/// The Room this machine is in, if it is in one.
#[derive(Resource, Default)]
pub enum CoopSession {
    #[default]
    Off,
    Host(Box<Hosting<Box<dyn Link>>>),
    Join(Box<Joining<Box<dyn Link>>>),
}

impl CoopSession {
    /// Whether the Host has this Player down as Ready.
    fn is_ready(&self) -> bool {
        self.view().is_some_and(|(view, seat)| {
            view.seats[usize::from(seat)]
                .as_ref()
                .is_some_and(|seat| seat.ready)
        })
    }

    pub(crate) fn is_off(&self) -> bool {
        matches!(self, CoopSession::Off)
    }

    /// The `MapId` that plays the Room's Map on this machine, once the Room is known.
    fn map(&self) -> Option<MapId> {
        match self {
            CoopSession::Off => None,
            CoopSession::Host(hosting) => Some(hosting.room.map()),
            CoopSession::Join(joining) => joining.map(),
        }
    }

    /// The Room as this Player sees it, and the Seat they sit in.
    pub(crate) fn view(&self) -> Option<(RoomView, u8)> {
        match self {
            CoopSession::Off => None,
            CoopSession::Host(hosting) => Some((hosting.room.view(), 0)),
            CoopSession::Join(joining) => match &joining.state {
                Joined::In { seat, view: Some(view) } => Some((view.clone(), *seat)),
                _ => None,
            },
        }
    }
}

/// What the Co-op and Join screens say went wrong or happened: a refusal and its reason, "Host
/// closed the room".
#[derive(Resource, Default)]
pub(crate) struct Notice(pub String);

/// The Room the Join screen is asking a password for.
#[derive(Resource, Default)]
pub(crate) struct JoinTarget(Option<Listed>);

/// Whether the Join screen is waiting on a code it asked the lobby about.
#[derive(Resource, Default)]
struct Finding(bool);

/// How long until the Join screen asks the lobby for the list afresh.
#[derive(Resource, Default)]
struct ListTimer(f32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputKind {
    Name,
    Code,
    JoinPassword,
    RoomPassword,
}

/// What is typed into the screens' text boxes. A screen's boxes start afresh as it opens.
#[derive(Resource, Default)]
struct Inputs {
    name: String,
    code: String,
    join_password: String,
    room_password: String,
    /// The box the next frame gives the keys to, once.
    focus: Option<InputKind>,
}

impl Inputs {
    fn text(&mut self, kind: InputKind) -> &mut String {
        match kind {
            InputKind::Name => &mut self.name,
            InputKind::Code => &mut self.code,
            InputKind::JoinPassword => &mut self.join_password,
            InputKind::RoomPassword => &mut self.room_password,
        }
    }
}

/// What a Co-op button does when clicked.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CoopButton {
    Host,
    Join,
    /// Looks up the code typed on the Join screen.
    Find,
    Refresh,
    /// The Room in this row of the list.
    Pick(usize),
    /// Joins the Room asking for a password, with the one typed.
    JoinLocked,
    CancelPassword,
    /// Keeps the Name typed and moves on.
    Continue,
    ChangeName,
    ToggleMode,
    /// Opens the Map picker, for the Host.
    ChooseMap,
    ToggleListed,
    /// Steps Developer mode: Off, On, Host only.
    CycleDev,
    SetPassword,
    Ready,
    /// The Host begins the Run.
    Start,
    Kick(u8),
    Armory,
    Leave,
}

/// Something a Player did that the screens act on together.
#[derive(Message)]
struct Do(CoopButton);

pub struct CoopPlugin;

impl Plugin for CoopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CoopSession>()
            .init_resource::<LobbyClient>()
            .init_resource::<Notice>()
            .init_resource::<JoinTarget>()
            .init_resource::<Finding>()
            .init_resource::<Inputs>()
            .init_resource::<ListTimer>()
            .add_message::<Do>()
            .add_systems(OnEnter(MainMenuScreen::Name), open_name)
            .add_systems(OnEnter(MainMenuScreen::Join), open_join)
            .add_systems(OnEnter(MainMenuScreen::Room), open_room)
            .add_systems(
                GameUiPass,
                (
                    show_coop.run_if(in_state(MainMenuScreen::Coop)),
                    show_name.run_if(in_state(MainMenuScreen::Name)),
                    show_join.run_if(in_state(MainMenuScreen::Join)),
                    show_room.run_if(in_state(MainMenuScreen::Room)),
                ),
            )
            .add_systems(
                Update,
                (
                    run_actions,
                    direct_join.run_if(in_state(GameState::MainMenu)),
                    pump_session,
                    keep_lobby,
                    close_unused_session,
                    (found_room, relist).run_if(in_state(MainMenuScreen::Join)),
                    resend_armory.run_if(resource_changed::<GauntletFile>),
                )
                    .chain(),
            )
            .add_systems(Last, farewell);
    }
}

/// What a Player brings from their own Armory.
pub fn armory_of(file: &GauntletFile) -> Unlocks {
    Unlocks {
        unlocked: file.unlocked.clone(),
        tracks: file
            .tracks
            .iter()
            .map(|track| TrackState {
                id: track.id.clone(),
                ranks: track.ranks,
                on: track.on,
            })
            .collect(),
        kit: crate::run::gauntlet::kits::chosen_kit(file).id().to_string(),
    }
}

// Screens

fn open_name(mut inputs: ResMut<Inputs>, settings: Res<Settings>) {
    inputs.name = settings.name.clone();
    inputs.focus = Some(InputKind::Name);
}

fn open_join(lobby: Res<LobbyClient>, mut timer: ResMut<ListTimer>, mut inputs: ResMut<Inputs>) {
    lobby.list();
    timer.0 = LOBBY_LIST_SECS;
    inputs.code.clear();
    inputs.join_password.clear();
}

fn open_room(mut inputs: ResMut<Inputs>) {
    inputs.room_password.clear();
}

/// A box the Player types into: `max` characters, `upper` case if asked, `hint` while it is empty.
/// Enter in it does `on_enter`.
fn input(ui: &mut egui::Ui, inputs: &mut Inputs, kind: InputKind, hint: &str, max: usize, width: f32, upper: bool) -> Option<InputKind> {
    let id = egui::Id::new(("coop-input", kind as u8));
    let focus = inputs.focus == Some(kind);
    let value = inputs.text(kind);
    let response = ui.add(
        egui::TextEdit::singleline(value)
            .id(id)
            .hint_text(egui::RichText::new(hint).size(26.0).color(gui::HINT_GREY))
            .font(egui::FontId::proportional(26.0))
            .text_color(gui::TEXT_WHITE)
            .char_limit(max)
            .horizontal_align(egui::Align::Center)
            .vertical_align(egui::Align::Center)
            .min_size(egui::vec2(width, gui::BUTTON_HEIGHT))
            .desired_width(width),
    );
    if upper {
        shout(value, max);
    }
    if focus {
        response.request_focus();
        inputs.focus = None;
    }
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    entered.then_some(kind)
}

/// `value` in capitals, cut to `max` characters (a capital can be two letters).
fn shout(value: &mut String, max: usize) {
    let upper: String = value.chars().flat_map(char::to_uppercase).take(max).collect();
    if *value != upper {
        *value = upper;
    }
}

/// What Enter in a box does, as its screen's button would.
fn entered(kind: InputKind) -> CoopButton {
    match kind {
        InputKind::Name => CoopButton::Continue,
        InputKind::Code => CoopButton::Find,
        InputKind::JoinPassword => CoopButton::JoinLocked,
        InputKind::RoomPassword => CoopButton::SetPassword,
    }
}

/// A button that does `action`.
fn press(ui: &mut egui::Ui, actions: &mut MessageWriter<Do>, label: &str, width: f32, action: CoopButton) {
    press_in(ui, actions, label, width, gui::TEXT_WHITE, action);
}

fn press_in(ui: &mut egui::Ui, actions: &mut MessageWriter<Do>, label: &str, width: f32, colour: egui::Color32, action: CoopButton) {
    if gui::button(ui, label, width, colour, true).clicked() {
        actions.write(Do(action));
    }
}

fn show_coop(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    settings: Res<Settings>,
    notice: Res<Notice>,
    mut actions: MessageWriter<Do>,
    mut menu: MessageWriter<MenuChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    gui::screen(&ctx, "coop", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "CO-OP", 64.0, gui::TEXT_WHITE);
        gui::label(ui, &format!("Playing as {}", settings.name), 24.0, gui::HINT_GREY);
        gui::label(ui, &notice.0, 24.0, gui::ROUND_RED);
        press(ui, &mut actions, "Host", 280.0, CoopButton::Host);
        press(ui, &mut actions, "Join", 280.0, CoopButton::Join);
        press(ui, &mut actions, "Change Name", 280.0, CoopButton::ChangeName);
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            menu.write(MenuChoice::Back);
        }
    });
}

fn show_name(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    mut inputs: ResMut<Inputs>,
    mut actions: MessageWriter<Do>,
    mut menu: MessageWriter<MenuChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    gui::screen(&ctx, "name", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "YOUR NAME", 64.0, gui::TEXT_WHITE);
        gui::label(
            ui,
            &format!("Up to {PLAYER_NAME_MAX_CHARS} characters. Teammates see it over your head."),
            22.0,
            gui::HINT_GREY,
        );
        if let Some(kind) = input(ui, &mut inputs, InputKind::Name, "Type a name", PLAYER_NAME_MAX_CHARS, 440.0, false) {
            actions.write(Do(entered(kind)));
        }
        press_in(ui, &mut actions, "Continue", 280.0, gui::NEW_BEST_GOLD, CoopButton::Continue);
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            menu.write(MenuChoice::Back);
        }
    });
}

/// What the Join screen's list says: the lobby's trouble, the locked Room asked a password for, and
/// a button's words for each Room listed.
#[derive(Debug, PartialEq)]
struct JoinData {
    trouble: Option<String>,
    locked: Option<String>,
    /// "No Rooms listed" is shown.
    empty: bool,
    rooms: Vec<String>,
}

fn join_data(lobby: &LobbyClient, target: &JoinTarget, library: &Library, save_dir: &SaveDir) -> JoinData {
    let rooms = lobby
        .sessions
        .iter()
        .map(|room| {
            let (map, mode, heat) = read_status_line(&room.status.circuit);
            let mut line = format!("{}  {}  {}", room.host, map, mode);
            if heat > 0 {
                line.push_str(&format!("  Heat {heat}"));
            }
            line.push_str(&format!("  {}/{}", room.status.players, room.max));
            if room.locked {
                line.push_str("  [locked]");
            }
            if room.status.racing {
                line.push_str("  (in a Run)");
            }
            // A Custom Map: whether this Player holds that very version or will be sent it.
            if let Some(digits) = read_map_hash(&room.status.circuit) {
                line.push_str(if library::holds(&digits, library, save_dir.0.as_deref()) { "  [Map held]" } else { "  [Map will download]" });
            }
            line
        })
        .collect();
    JoinData {
        trouble: lobby.trouble.as_ref().map(|why| format!("The lobby couldn't be reached: {why}")),
        locked: target.0.as_ref().map(|target| format!("{}'s Room is locked.", target.host)),
        empty: lobby.sessions.is_empty(),
        rooms,
    }
}

fn show_join(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    (mut inputs, lobby, target, notice): (ResMut<Inputs>, Res<LobbyClient>, Res<JoinTarget>, Res<Notice>),
    (library, save_dir): (Res<Library>, Res<SaveDir>),
    mut actions: MessageWriter<Do>,
    mut menu: MessageWriter<MenuChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let data = join_data(&lobby, &target, &library, &save_dir);
    gui::screen(&ctx, "join", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "JOIN", 64.0, gui::TEXT_WHITE);
        gui::label(ui, &notice.0, 24.0, gui::ROUND_RED);
        gui::centred_row(ui, "join-find", |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            if let Some(kind) = input(ui, &mut inputs, InputKind::Code, "Room code", 5, 240.0, true) {
                actions.write(Do(entered(kind)));
            }
            press(ui, &mut actions, "Find", 160.0, CoopButton::Find);
            press(ui, &mut actions, "Refresh", 200.0, CoopButton::Refresh);
        });
        if target.0.is_some() {
            gui::centred_row(ui, "join-password", |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if let Some(kind) = input(ui, &mut inputs, InputKind::JoinPassword, "Password", ROOM_PASSWORD_MAX_CHARS, 320.0, false) {
                    actions.write(Do(entered(kind)));
                }
                press(ui, &mut actions, "Join", 140.0, CoopButton::JoinLocked);
                press(ui, &mut actions, "Cancel", 160.0, CoopButton::CancelPassword);
            });
        }
        ui.vertical_centered(|ui| {
            ui.set_min_height(200.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            if let Some(why) = &data.trouble {
                gui::label(ui, why, 20.0, gui::ROUND_RED);
            }
            if let Some(locked) = &data.locked {
                gui::label(ui, locked, 24.0, gui::NEW_BEST_GOLD);
            }
            if data.empty {
                gui::label(ui, "No Rooms listed. Host one, or type a code.", 22.0, gui::HINT_GREY);
            }
            for (at, line) in data.rooms.iter().enumerate() {
                press(ui, &mut actions, line, 720.0, CoopButton::Pick(at));
            }
        });
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            menu.write(MenuChoice::Back);
        }
    });
}

/// One of the Room's four Seat rows.
#[derive(Debug, PartialEq)]
struct SeatRow {
    /// The Seat's colour; None for an empty one.
    colour: Option<egui::Color32>,
    name: String,
    name_colour: egui::Color32,
    status: String,
    status_colour: egui::Color32,
    /// The Host may kick this Seat.
    kick: Option<u8>,
}

/// What the Room screen says, the same on the Host's machine and every client's.
#[derive(Debug, PartialEq)]
struct RoomData {
    host: bool,
    code: String,
    summary: String,
    lobby_note: String,
    mode: String,
    map: String,
    listed: String,
    dev: String,
    ready: &'static str,
    start: String,
    /// The Armory button is shown (a Gauntlet Room).
    armory: bool,
    /// The Custom Map's name, creator and Lineage.
    credit: Option<crate::ui::maps::Words>,
    seats: Vec<SeatRow>,
}

fn room_data(session: &CoopSession, lobby: &LobbyClient) -> RoomData {
    let host = matches!(*session, CoopSession::Host(_));
    let current = session.view();
    let mode = current.as_ref().map(|(view, _)| view.mode);
    let may_start = matches!(session, CoopSession::Host(hosting) if hosting.room.can_start());
    let (code, summary, mode_text, map_text, listed_text, dev_text) = match &current {
        Some((view, _)) => {
            let mut summary = status_line(&view.map.name, view.mode, view.heat_total());
            if view.locked {
                summary.push_str("  [locked]");
            }
            if view.dev != DevMode::Off {
                summary.push_str(&format!("  [Developer mode: {}]", view.dev.label()));
            }
            (
                view.code.clone(),
                summary,
                format!("Mode: {:?}", view.mode),
                format!("Map: {}", view.map.name),
                match session {
                    CoopSession::Host(hosting) if hosting.room.is_listed() => "Listed".to_string(),
                    _ => "Unlisted".to_string(),
                },
                format!("Developer mode: {}", view.dev.label()),
            )
        }
        None => (String::new(), "Joining...".into(), "Mode".into(), "Map".into(), "Listed".into(), "Developer mode".into()),
    };
    let lobby_note = if host && lobby.code().is_none() {
        match &lobby.trouble {
            Some(why) => format!("The lobby couldn't be reached ({why}). Retrying."),
            None => "Opening the Room on the lobby...".to_string(),
        }
    } else {
        String::new()
    };
    // A Custom Map shows who it is by and what it came from, on every machine.
    let credit = session
        .map()
        .filter(|map| !map.is_shipped())
        .map(|map| map.layout().file)
        .map(|file| credit_words(&file.map.name, &file.map.creator, &file.map.lineage, 22.0));
    let mine = current.as_ref().map(|(_, seat)| *seat);
    let seats = (0..ROOM_SEATS)
        .map(|at| {
            let seat = current.as_ref().and_then(|(view, _)| view.seats[at].clone());
            let colour = gui::colour(Seat(at as u8).colour());
            let (name, name_colour) = match &seat {
                Some(seat) if mine == Some(at as u8) => (format!("{} (you)", seat.name), colour),
                Some(seat) => (seat.name.clone(), colour),
                None => ("Empty".to_string(), gui::HINT_GREY),
            };
            let getting = seat.as_ref().and_then(|seat| seat.fetching).map(|percent| format!("map {percent}%"));
            let (status, status_colour) = match &seat {
                Some(_) if getting.is_some() => (getting.unwrap_or_default(), gui::HINT_GREY),
                Some(seat) if at == 0 || seat.ready => ("READY".to_string(), gui::GREEN),
                Some(_) => ("not ready".to_string(), gui::HINT_GREY),
                None => (String::new(), gui::HINT_GREY),
            };
            SeatRow {
                colour: seat.is_some().then_some(colour),
                name,
                name_colour,
                status,
                status_colour,
                kick: (host && at > 0 && seat.is_some()).then_some(at as u8),
            }
        })
        .collect();
    RoomData {
        host,
        code: if code.is_empty() { "Code: ...".to_string() } else { format!("Code: {code}") },
        summary,
        lobby_note,
        mode: mode_text,
        map: map_text,
        listed: listed_text,
        dev: dev_text,
        ready: if session.is_ready() { "Ready" } else { "Not Ready" },
        start: if may_start { "Start".to_string() } else { format!("Start (needs {ROOM_MIN_PLAYERS}+ Players, all Ready)") },
        armory: mode == Some(Mode::Gauntlet),
        credit,
        seats,
    }
}

fn show_room(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    (session, lobby): (Res<CoopSession>, Res<LobbyClient>),
    mut inputs: ResMut<Inputs>,
    mut actions: MessageWriter<Do>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let data = room_data(&session, &lobby);
    gui::screen(&ctx, "room", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "ROOM", 64.0, gui::TEXT_WHITE);
        gui::label(ui, &data.code, 36.0, gui::NEW_BEST_GOLD);
        gui::label(ui, &data.summary, 22.0, gui::HINT_GREY);
        if let Some(credit) = &data.credit {
            credit.show(ui);
        }
        gui::label(ui, &data.lobby_note, 20.0, gui::ROUND_RED);
        if data.host {
            gui::centred_row(ui, "room-host", |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                press(ui, &mut actions, &data.mode, 260.0, CoopButton::ToggleMode);
                press(ui, &mut actions, &data.map, 260.0, CoopButton::ChooseMap);
                press(ui, &mut actions, &data.listed, 260.0, CoopButton::ToggleListed);
                press(ui, &mut actions, &data.dev, 320.0, CoopButton::CycleDev);
            });
            gui::centred_row(ui, "room-password", |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if let Some(kind) = input(ui, &mut inputs, InputKind::RoomPassword, "Password (optional)", ROOM_PASSWORD_MAX_CHARS, 420.0, false) {
                    actions.write(Do(entered(kind)));
                }
                press(ui, &mut actions, "Set", 140.0, CoopButton::SetPassword);
            });
        }
        ui.add_space(4.0);
        for row in &data.seats {
            gui::centred_row(ui, "room-seat", |ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.allocate_ui_with_layout(egui::vec2(24.0, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let (swatch, _) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::hover());
                    ui.painter().rect_filled(swatch, 0.0, row.colour.unwrap_or(gui::BUTTON_IDLE));
                });
                seat_cell(ui, &row.name, 28.0, 300.0, row.name_colour);
                seat_cell(ui, &row.status, 24.0, 130.0, row.status_colour);
                if let Some(seat) = row.kick
                    && ui.add(egui::Button::new(egui::RichText::new("Kick").size(22.0)).min_size(egui::vec2(100.0, 36.0))).clicked()
                {
                    actions.write(Do(CoopButton::Kick(seat)));
                }
            });
        }
        ui.add_space(4.0);
        if data.host {
            press(ui, &mut actions, &data.start, 280.0, CoopButton::Start);
        } else {
            press(ui, &mut actions, data.ready, 280.0, CoopButton::Ready);
        }
        if data.armory {
            press(ui, &mut actions, "Armory", 280.0, CoopButton::Armory);
        }
        press(ui, &mut actions, if data.host { "Close Room" } else { "Leave" }, 280.0, CoopButton::Leave);
    });
}

/// A fixed-width cell of a Seat row.
fn seat_cell(ui: &mut egui::Ui, value: &str, size: f32, width: f32, colour: egui::Color32) {
    ui.allocate_ui_with_layout(egui::vec2(width, 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add(egui::Label::new(egui::RichText::new(value).size(size).color(colour)).wrap_mode(egui::TextWrapMode::Extend));
    });
}

// Actions

/// Joins the Room `listed`, saying Hello with `password`.
fn dial(
    listed: &Listed,
    password: &str,
    (settings, save_dir): (&Settings, &SaveDir),
    file: &GauntletFile,
    session: &mut CoopSession,
    next: &mut NextState<MainMenuScreen>,
) {
    let joining = Joining::new(
        Box::new(Transport::join(&listed.endpoint)) as Box<dyn Link>,
        &settings.name,
        password,
        armory_of(file),
    )
    .with_maps(save_dir.0.clone());
    *session = CoopSession::Join(Box::new(joining));
    next.set(MainMenuScreen::Room);
}

/// A Room has been picked: asks for its password if it has one, or joins it.
fn choose(
    listed: Listed,
    (settings, save_dir): (&Settings, &SaveDir),
    file: &GauntletFile,
    session: &mut CoopSession,
    target: &mut JoinTarget,
    notice: &mut Notice,
    next: &mut NextState<MainMenuScreen>,
) {
    notice.0.clear();
    if listed.locked {
        target.0 = Some(listed);
    } else {
        target.0 = None;
        dial(&listed, "", (settings, save_dir), file, session, next);
    }
}

fn run_actions(
    mut actions: MessageReader<Do>,
    inputs: Res<Inputs>,
    (mut session, mut lobby, mut notice, mut target, mut finding): (
        ResMut<CoopSession>,
        ResMut<LobbyClient>,
        ResMut<Notice>,
        ResMut<JoinTarget>,
        ResMut<Finding>,
    ),
    (mut settings, file, mut back_to, save_dir): (ResMut<Settings>, Res<GauntletFile>, ResMut<BackTo>, Res<SaveDir>),
    mut next: ResMut<NextState<MainMenuScreen>>,
    mut commands: Commands,
) {
    for Do(action) in actions.read() {
        match *action {
            CoopButton::Host => {
                notice.0.clear();
                let mut room = Room::new(&settings.name, armory_of(&file), settings.last_mode);
                room.set_heat(room_heat(&file, settings.last_mode));
                *session = CoopSession::Host(Box::new(Hosting::new(Box::new(Transport::host()) as Box<dyn Link>, room).with_maps(save_dir.0.clone())));
                next.set(MainMenuScreen::Room);
            }
            CoopButton::Join => {
                notice.0.clear();
                target.0 = None;
                next.set(MainMenuScreen::Join);
            }
            CoopButton::Find => {
                let code = inputs.code.clone();
                if !code.trim().is_empty() {
                    notice.0.clear();
                    finding.0 = true;
                    lobby.find(&code);
                }
            }
            CoopButton::Refresh => lobby.list(),
            CoopButton::Pick(at) => {
                if let Some(listed) = lobby.sessions.get(at).cloned() {
                    choose(listed, (&settings, &save_dir), &file, &mut session, &mut target, &mut notice, &mut next);
                }
            }
            CoopButton::JoinLocked => {
                if let Some(listed) = target.0.clone() {
                    let password = inputs.join_password.clone();
                    dial(&listed, &password, (&settings, &save_dir), &file, &mut session, &mut next);
                }
            }
            CoopButton::CancelPassword => target.0 = None,
            CoopButton::Continue => {
                let name = inputs.name.clone();
                if !name.trim().is_empty() {
                    settings.name = clean_name(&name);
                    next.set(back_to.name);
                }
            }
            CoopButton::ChangeName => {
                back_to.name = MainMenuScreen::Coop;
                next.set(MainMenuScreen::Name);
            }
            CoopButton::ToggleMode => {
                if let CoopSession::Host(hosting) = &mut *session {
                    let mode = match hosting.room.mode() {
                        Mode::Classic => Mode::Gauntlet,
                        Mode::Gauntlet => Mode::Classic,
                    };
                    let heat = room_heat(&file, mode);
                    hosting.edit(|room| {
                        room.set_mode(mode);
                        room.set_heat(heat);
                    });
                }
            }
            CoopButton::ChooseMap => {
                if matches!(*session, CoopSession::Host(_)) {
                    back_to.maps = MainMenuScreen::Room;
                    next.set(MainMenuScreen::Maps);
                }
            }
            CoopButton::ToggleListed => {
                if let CoopSession::Host(hosting) = &mut *session {
                    let listed = !hosting.room.is_listed();
                    hosting.edit(|room| room.set_listed(listed));
                }
            }
            CoopButton::CycleDev => {
                if let CoopSession::Host(hosting) = &mut *session {
                    let dev = hosting.room.dev().next();
                    hosting.edit(|room| room.set_dev(dev));
                }
            }
            CoopButton::SetPassword => {
                if let CoopSession::Host(hosting) = &mut *session {
                    let password = inputs.room_password.clone();
                    hosting.edit(|room| room.set_password(&password));
                }
            }
            CoopButton::Ready => {
                let now = session.is_ready();
                if let CoopSession::Join(joining) = &mut *session {
                    joining.ready(!now);
                }
            }
            CoopButton::Start => {
                let may = matches!(&*session, CoopSession::Host(hosting) if hosting.room.can_start());
                if may && let CoopSession::Host(hosting) = std::mem::take(&mut *session) {
                    // The Room comes off the lobby's list as the Run begins.
                    lobby.close();
                    commands.queue(move |world: &mut World| {
                        if let Err(hosting) = crate::run::party::start_hosted(world, *hosting) {
                            *world.resource_mut::<CoopSession>() = CoopSession::Host(hosting);
                        }
                    });
                }
            }
            CoopButton::Kick(seat) => {
                if let CoopSession::Host(hosting) = &mut *session {
                    hosting.kick(seat);
                }
            }
            CoopButton::Armory => {
                back_to.armory = MainMenuScreen::Room;
                next.set(MainMenuScreen::Armory);
            }
            CoopButton::Leave => next.set(MainMenuScreen::Coop),
        }
    }
}

// The Room, live

/// Takes in what the other end has said, and sends the Player back to the Co-op screens
/// when the Room is over for them.
pub(crate) fn pump_session(
    mut commands: Commands,
    mut session: ResMut<CoopSession>,
    mut notice: ResMut<Notice>,
    mut target: ResMut<JoinTarget>,
    screen: Option<Res<State<MainMenuScreen>>>,
    mut next: ResMut<NextState<MainMenuScreen>>,
) {
    let in_menu = screen.is_some();
    match &mut *session {
        CoopSession::Off => {}
        CoopSession::Host(hosting) => {
            if let Some(why) = hosting.poll() {
                notice.0 = format!("Couldn't open the Room: {why}");
                *session = CoopSession::Off;
                if in_menu {
                    next.set(MainMenuScreen::Coop);
                }
            }
        }
        CoopSession::Join(joining) => {
            joining.poll();
            if let Joined::Started { seat, view } = &joining.state {
                let (seat, view) = (*seat, view.clone());
                if let CoopSession::Join(joining) = std::mem::take(&mut *session) {
                    commands.queue(move |world: &mut World| {
                        crate::run::party::start_joined(world, *joining, seat, view);
                    });
                }
                return;
            }
            let (message, back, keep_target) = match &joining.state {
                Joined::Refused(why) => (
                    why.reason(),
                    MainMenuScreen::Join,
                    *why == Refusal::WrongPassword,
                ),
                Joined::Kicked => ("You were kicked from the room".into(), MainMenuScreen::Join, false),
                Joined::Closed => ("Host closed the room".into(), MainMenuScreen::Coop, false),
                Joined::Lost(why) => (why.clone(), MainMenuScreen::Coop, false),
                _ => return,
            };
            notice.0 = message;
            if !keep_target {
                target.0 = None;
            }
            *session = CoopSession::Off;
            if in_menu {
                next.set(back);
            }
        }
    }
}

/// A debug direct connect: with `ZOMBIES_JOIN=<address>` set, the game opens straight into the Room
/// at that address, with no lobby, so two copies can be tried on one machine. A Host's address is
/// logged once its Room has one.
fn direct_join(
    mut done: Local<bool>,
    (settings, save_dir): (Res<Settings>, Res<SaveDir>),
    file: Res<GauntletFile>,
    mut session: ResMut<CoopSession>,
    mut next: ResMut<NextState<MainMenuScreen>>,
) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let Ok(address) = std::env::var("ZOMBIES_JOIN") else { return };
    let name = if settings.name.is_empty() { "Guest" } else { &settings.name };
    let joining = Joining::new(
        Box::new(Transport::join(address.trim())) as Box<dyn Link>,
        name,
        "",
        armory_of(&file),
    )
    .with_maps(save_dir.0.clone());
    *session = CoopSession::Join(Box::new(joining));
    next.set(MainMenuScreen::Room);
}

/// The Heat a Room is hosted at: the Host's own, in Gauntlet once Heat is unlocked. Classic has none.
fn room_heat(file: &GauntletFile, mode: Mode) -> [u8; 8] {
    if mode == Mode::Gauntlet { file.run_heat().0.map(|degree| degree as u8) } else { [0; 8] }
}

/// Keeps a hosted Room on the lobby's list while it is open and not yet started.
fn keep_lobby(
    time: Res<Time<Real>>,
    mut session: ResMut<CoopSession>,
    mut lobby: ResMut<LobbyClient>,
    mut said: Local<Option<String>>,
) {
    if let CoopSession::Host(hosting) = &*session
        && let Some(address) = hosting.address()
        && said.as_ref() != Some(&address)
    {
        info!("Room address, for ZOMBIES_JOIN: {address}");
        *said = Some(address);
    }
    let listing = match &*session {
        CoopSession::Host(hosting) if !hosting.room.is_started() => {
            hosting.address().map(|endpoint| Listing {
                host: hosting.room.host_name().to_string(),
                endpoint,
                locked: hosting.room.has_password(),
                unlisted: !hosting.room.is_listed(),
                status: Status {
                    players: hosting.room.players() as u8,
                    circuit: with_map_hash(
                        status_line(hosting.room.map().name(), hosting.room.mode(), hosting.room.heat()),
                        Some(RoomMap::of(hosting.room.map())).filter(|map| !map.key.is_shipped()).and_then(|map| map.hash),
                    ),
                    racing: false,
                },
            })
        }
        _ => None,
    };
    lobby.tick(time.delta_secs(), listing.as_ref());
    if let CoopSession::Host(hosting) = &mut *session {
        let code = lobby.code().unwrap_or_default();
        if hosting.room.code() != code {
            let code = code.to_string();
            hosting.edit(|room| room.set_code(&code));
        }
    }
}

/// A Room is open only while its screen is, or the Armory opened from it. Once a Run begins
/// there is no Main Menu screen, and the Room stays.
pub(crate) fn close_unused_session(
    mut session: ResMut<CoopSession>,
    screen: Option<Res<State<MainMenuScreen>>>,
    next: Res<NextState<MainMenuScreen>>,
    back_to: Res<BackTo>,
) {
    let Some(screen) = screen else { return };
    // A screen already asked for is the one that counts: the Room is made as it is moved to.
    let screen = match *next {
        NextState::Pending(pending) | NextState::PendingIfDifferent(pending) => pending,
        NextState::Unchanged => *screen.get(),
    };
    let wanted = match screen {
        MainMenuScreen::Room => true,
        MainMenuScreen::Armory => back_to.armory == MainMenuScreen::Room,
        MainMenuScreen::Maps => back_to.maps == MainMenuScreen::Room,
        _ => false,
    };
    if !wanted && !session.is_off() {
        match &mut *session {
            CoopSession::Host(hosting) => hosting.close(),
            CoopSession::Join(joining) => joining.leave(),
            CoopSession::Off => {}
        }
        *session = CoopSession::Off;
    }
}

/// The game is closing: a Room it hosts comes off the lobby's list.
fn farewell(mut closing: MessageReader<AppExit>, mut lobby: ResMut<LobbyClient>) {
    if closing.read().next().is_some() {
        lobby.farewell();
    }
}

/// A changed Armory is re-sent to the Host, and clears that Player's Ready.
fn resend_armory(file: Res<GauntletFile>, mut session: ResMut<CoopSession>) {
    match &mut *session {
        CoopSession::Join(joining) => joining.armory(&armory_of(&file)),
        CoopSession::Host(hosting) => {
            let armory = armory_of(&file);
            hosting.edit(|room| room.set_host_unlocks(armory));
        }
        CoopSession::Off => {}
    }
}

// Join

/// A code the lobby has answered for: joins that Room, or says there is none.
fn found_room(
    mut lobby: ResMut<LobbyClient>,
    mut finding: ResMut<Finding>,
    (mut session, mut target, mut notice): (ResMut<CoopSession>, ResMut<JoinTarget>, ResMut<Notice>),
    (settings, file, save_dir): (Res<Settings>, Res<GauntletFile>, Res<SaveDir>),
    mut next: ResMut<NextState<MainMenuScreen>>,
) {
    if !finding.0 {
        return;
    }
    let Some(found) = lobby.found.take() else {
        if lobby.trouble.is_some() {
            finding.0 = false;
        }
        return;
    };
    finding.0 = false;
    match found {
        Some(listed) => choose(listed, (&settings, &save_dir), &file, &mut session, &mut target, &mut notice, &mut next),
        None => notice.0 = "No room has that code".into(),
    }
}

/// The Join screen asks the lobby for the list again now and then.
fn relist(time: Res<Time<Real>>, mut timer: ResMut<ListTimer>, lobby: Res<LobbyClient>) {
    timer.0 -= time.delta_secs();
    if timer.0 <= 0.0 {
        timer.0 = LOBBY_LIST_SECS;
        lobby.list();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::gauntlet::progress::TrackSave;
    use crate::net::link::{Hub, Memory};
    use crate::net::lobby::{LobbyApi, Reply, Registered, Register};
    use crate::state::GameState;
    use bevy::state::app::StatesPlugin;
    use std::sync::Arc;

    /// A lobby with nobody on it, so no test goes near the internet.
    struct Empty;

    impl LobbyApi for Empty {
        fn list(&self) -> Reply<Vec<Listed>> {
            Box::pin(async { Ok(Vec::new()) })
        }
        fn find(&self, _: &str) -> Reply<Option<Listed>> {
            Box::pin(async { Ok(None) })
        }
        fn register(&self, _: Register) -> Reply<Registered> {
            Box::pin(async { Err(crate::net::lobby::LobbyError::Unreached("test".into())) })
        }
        fn beat(&self, _: &Registered, _: Status) -> Reply<()> {
            Box::pin(async { Ok(()) })
        }
        fn close(&self, _: &Registered) -> Reply<()> {
            Box::pin(async { Ok(()) })
        }
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<GameState>()
            .add_sub_state::<MainMenuScreen>()
            .init_resource::<BackTo>()
            .init_resource::<GauntletFile>()
            .init_resource::<Library>()
            .insert_resource(SaveDir(None))
            .insert_resource(Settings {
                name: "Hostess".into(),
                ..default()
            })
            .insert_resource(LobbyClient::new(Arc::new(Empty)))
            .add_plugins(CoopPlugin);
        app.update();
        app
    }

    fn go(app: &mut App, screen: MainMenuScreen) {
        app.world_mut().resource_mut::<NextState<MainMenuScreen>>().set(screen);
        app.update();
        app.update();
    }

    fn seen(app: &App) -> RoomData {
        room_data(app.world().resource::<CoopSession>(), app.world().resource::<LobbyClient>())
    }

    fn names(app: &App) -> Vec<String> {
        seen(app).seats.into_iter().map(|seat| seat.name).collect()
    }

    fn joiner(hub: &Hub, name: &str) -> Joining<Memory> {
        Joining::new(hub.join(), name, "", Unlocks::default())
    }

    #[test]
    fn the_room_screen_shows_the_seats_and_the_host_can_kick() {
        let mut app = app();
        let hub = Hub::new(1, 0.0);
        let room = Room::new("Hostess", Unlocks::default(), Mode::Classic);
        *app.world_mut().resource_mut::<CoopSession>() =
            CoopSession::Host(Box::new(Hosting::new(Box::new(hub.host()), room)));
        go(&mut app, MainMenuScreen::Room);
        let shown = names(&app);
        assert!(shown.contains(&"Hostess (you)".to_string()), "{shown:?}");
        assert_eq!(seen(&app).code, "Code: ...");
        assert_eq!(seen(&app).mode, "Mode: Classic");
        assert!(seen(&app).seats[1].kick.is_none(), "nobody to kick yet");

        let mut bo = joiner(&hub, "Bo");
        for _ in 0..8 {
            hub.step();
            bo.poll();
            app.update();
        }
        assert!(names(&app).contains(&"Bo".to_string()));
        assert_eq!(seen(&app).seats[1].kick, Some(1));
        assert!(matches!(bo.state, Joined::In { seat: 1, .. }));

        app.world_mut().write_message(Do(CoopButton::ToggleMode));
        app.world_mut().write_message(Do(CoopButton::Kick(1)));
        for _ in 0..8 {
            hub.step();
            bo.poll();
            app.update();
        }
        assert_eq!(bo.state, Joined::Kicked);
        assert!(!names(&app).contains(&"Bo".to_string()));
        assert_eq!(seen(&app).mode, "Mode: Gauntlet");
        assert!(seen(&app).armory);

        // Leaving the Room screen closes the Room.
        go(&mut app, MainMenuScreen::Coop);
        assert!(app.world().resource::<CoopSession>().is_off());
    }

    #[test]
    fn a_joiner_sees_the_host_close_the_room_and_goes_back_to_co_op() {
        let mut app = app();
        let hub = Hub::new(1, 0.0);
        let mut host = Hosting::new(
            Box::new(hub.host()) as Box<dyn Link>,
            Room::new("Hostess", Unlocks::default(), Mode::Classic),
        );
        *app.world_mut().resource_mut::<CoopSession>() =
            CoopSession::Join(Box::new(Joining::new(Box::new(hub.join()), "Ada", "", Unlocks::default())));
        go(&mut app, MainMenuScreen::Room);
        for _ in 0..8 {
            hub.step();
            host.poll();
            app.update();
        }
        // A client sees the same Room as the Host, from their own Seat.
        assert_eq!(names(&app)[..2], ["Hostess".to_string(), "Ada (you)".to_string()]);
        assert!(seen(&app).seats.iter().all(|seat| seat.kick.is_none()), "only the Host kicks");
        host.close();
        for _ in 0..8 {
            hub.step();
            app.update();
        }
        assert!(app.world().resource::<CoopSession>().is_off());
        assert_eq!(app.world().resource::<Notice>().0, "Host closed the room");
        assert_eq!(**app.world().resource::<State<MainMenuScreen>>(), MainMenuScreen::Coop);
    }

    #[test]
    fn the_join_screen_builds_without_the_internet_and_the_name_screen_keeps_twelve() {
        let mut app = app();
        go(&mut app, MainMenuScreen::Join);
        let data = join_data(
            app.world().resource::<LobbyClient>(),
            app.world().resource::<JoinTarget>(),
            app.world().resource::<Library>(),
            app.world().resource::<SaveDir>(),
        );
        assert!(data.empty && data.rooms.is_empty());

        // The first time Co-op opens there is no Name yet.
        app.world_mut().resource_mut::<Settings>().name.clear();
        go(&mut app, MainMenuScreen::Name);
        assert_eq!(app.world().resource::<Inputs>().focus, Some(InputKind::Name));
        app.world_mut().resource_mut::<Inputs>().name = "Bartholomew The Third".into();
        app.world_mut().write_message(Do(entered(InputKind::Name)));
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Settings>().name, "Bartholomew");
        assert_eq!(**app.world().resource::<State<MainMenuScreen>>(), MainMenuScreen::Coop);
    }

    #[test]
    fn a_code_is_shouted_and_cut() {
        let mut code = "abcdefg".to_string();
        shout(&mut code, 5);
        assert_eq!(code, "ABCDE");
        let mut sharp = "ßßß".to_string();
        shout(&mut sharp, 5);
        assert_eq!(sharp, "SSSSS");
    }

    #[test]
    fn an_armory_is_sent_as_its_unlocks_and_tracks() {
        let file = GauntletFile {
            unlocked: vec!["boon:x".into()],
            tracks: vec![TrackSave {
                id: "move_speed".into(),
                ranks: 3,
                on: false,
            }],
            ..default()
        };
        let sent = armory_of(&file);
        assert_eq!(sent.unlocked, ["boon:x"]);
        assert_eq!(
            sent.tracks,
            [TrackState {
                id: "move_speed".into(),
                ranks: 3,
                on: false
            }]
        );
    }
}

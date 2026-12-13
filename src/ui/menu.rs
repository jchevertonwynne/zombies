//! The Main Menu's Mode screen and the buttons and look the Bevy UI menus still share. The root, Records and
//! Game Over are `ui::main_menu` and `ui::game_over`; their choices are carried out here.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy_egui::EguiSchedule;
use bevy::ui::Pressed;
use bevy::ui_widgets::{Activate, Button};

use crate::ui::hud::{ROUND_RED, full_screen, text};
use crate::ui::gui::{GameUiCamera, GameUiPass};
use crate::maps::library::Library;
use crate::maps::map::MapId;
use crate::ui::maps;
use crate::run::gauntlet::kits::kit_picker;
use crate::run::gauntlet::progress::GauntletFile;
use crate::run::mode::Mode;
use crate::storage::records::{KnownMaps, RecordsFile};
use crate::storage::settings::{SaveDir, Settings};
use crate::run::party::Party;
use crate::state::{GameState, MainMenuScreen};

const BUTTON_IDLE: Color = Color::srgba(0.15, 0.15, 0.15, 0.9);
const BUTTON_HOVER: Color = Color::srgba(0.3, 0.08, 0.06, 0.95);
const BUTTON_PRESSED: Color = Color::srgba(0.5, 0.1, 0.06, 1.0);
pub const HINT_GREY: Color = Color::srgb(0.7, 0.7, 0.7);
pub const NEW_BEST_GOLD: Color = Color::srgb(1.0, 0.85, 0.2);
pub const MENU_BACKGROUND: Color = Color::srgb(0.02, 0.02, 0.04);

/// What a menu button does when clicked.
#[derive(Component, Debug, Clone, Copy)]
pub enum MenuButton {
    /// Highlights a Mode on the Mode screen, remembering it as the last Mode.
    PickMode(Mode),
    /// Starts a Run in the highlighted Mode on the Map picked.
    Start,
    Armory,
    /// Back to the menu the current screen was opened from.
    Back,
}

/// What a button of the Main Menu's root, Records or Game Over asks for (`ui::main_menu`,
/// `ui::game_over`); `act_on_choice` carries it out.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuChoice {
    /// Opens the Mode screen.
    Play,
    /// Opens the Co-op screen, or asks for a Name first.
    Coop,
    /// Opens the Map Editor's menu, or asks for a Name first.
    MapEditor,
    Records,
    Settings,
    Quit,
    /// Back to the Main Menu from Records.
    Back,
    /// Show this Mode's Records.
    RecordsTab(Mode),
    /// Show the Records of Runs that started with this many Players.
    RecordsPlayers(u8),
    /// From Game Over: a new Run in the same Mode.
    PlayAgain,
    /// From Game Over.
    MainMenu,
    /// From a Co-op Game Over: the party returns to the Room it started from.
    BackToRoom,
}

/// Sent when the Player confirms "Reset Gauntlet Progress". Gauntlet owns that progress and wipes
/// it; Records stay.
#[derive(Message)]
pub struct ResetGauntletProgress;

/// Lines a Mode layered on Classic adds to the Game Over screen, under the Run Record. Classic
/// leaves it empty; it's cleared as each Run starts.
#[derive(Resource, Default)]
pub struct GameOverLines(pub Vec<String>);

/// Where Back (and Esc) goes from the screens that can be opened from more than one place.
#[derive(Resource)]
pub struct BackTo {
    /// The Map picker, from the Mode screen or from a Co-op Room.
    pub maps: MainMenuScreen,
    /// The Armory, from the Mode screen or from a Co-op Room.
    pub armory: MainMenuScreen,
    /// The Name screen, from the Co-op screen or Settings.
    pub name: MainMenuScreen,
}

impl Default for BackTo {
    fn default() -> Self {
        Self {
            maps: MainMenuScreen::Mode,
            armory: MainMenuScreen::Mode,
            name: MainMenuScreen::Coop,
        }
    }
}

/// Gives a button the menus' hover and press colours.
#[derive(Component)]
pub struct MenuButtonLook;

/// Which Mode's Records the Records screen shows.
#[derive(Resource, Default)]
pub struct RecordsTab(pub Mode);

/// Which Player count's Records the Records screen shows.
#[derive(Resource)]
pub struct RecordsPlayers(pub u8);

impl Default for RecordsPlayers {
    fn default() -> Self {
        Self(1)
    }
}

/// The part of the Mode screen rebuilt when the highlighted Mode changes.
#[derive(Component)]
struct ModeBoard;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mode>()
            .init_resource::<RecordsTab>()
            .init_resource::<RecordsPlayers>()
            .init_resource::<GameOverLines>()
            .init_resource::<BackTo>()
            .init_resource::<Library>()
            .add_message::<ResetGauntletProgress>()
            .add_systems(Update, scroll_on_wheel)
            .add_systems(
                OnEnter(GameState::Playing),
                |mut lines: ResMut<GameOverLines>| lines.0.clear(),
            )
            .add_systems(OnEnter(GameState::MainMenu), spawn_menu_camera)
            .add_systems(OnEnter(MainMenuScreen::Mode), (maps::read_chosen, spawn_mode_screen).chain())
            .add_systems(OnEnter(MainMenuScreen::Records), load_known_maps)
            .add_message::<MenuChoice>()
            .add_systems(Update, act_on_choice)
            .add_observer(activate_button)
            .add_systems(Update, highlight_buttons)
            .add_systems(
                Update,
                refresh_mode_screen
                    .run_if(in_state(MainMenuScreen::Mode))
                    .run_if(|settings: Res<Settings>, file: Res<GauntletFile>, library: Res<Library>| {
                        settings.is_changed() || file.is_changed() || library.is_changed()
                    }),
            )
            .add_systems(
                Update,
                play_again_key.run_if(in_state(GameState::GameOver)).run_if(crate::state::solo),
            )
            .add_systems(Update, main_menu_back.run_if(in_state(GameState::MainMenu)));
    }
}

/// There's no Player camera outside a Run, and UI needs a camera to draw on.
fn spawn_menu_camera(mut commands: Commands) {
    // The menu camera carries the game's egui screens until a Run's Player camera takes over.
    commands.spawn((
        Camera2d,
        GameUiCamera,
        EguiSchedule::new(GameUiPass),
        DespawnOnExit(GameState::MainMenu),
    ));
}

/// A full-screen column of centred widgets. The Main Menu is opaque; Pause dims the frozen world.
pub fn screen(
    commands: &mut Commands,
    background: Color,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) -> Entity {
    commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(14.0),
                ..full_screen()
            },
            BackgroundColor(background),
            GlobalZIndex(10),
        ))
        .with_children(build)
        .id()
}

/// A node the mouse wheel scrolls (it needs `overflow: scroll_y` and a `ScrollPosition`).
#[derive(Component)]
pub struct Scrollable;

/// The wheel scrolls every `Scrollable`.
pub fn scroll_on_wheel(
    mut wheel: MessageReader<bevy::input::mouse::MouseWheel>,
    mut scrollables: Query<&mut ScrollPosition, With<Scrollable>>,
) {
    use bevy::input::mouse::MouseScrollUnit;
    let moved: f32 = wheel
        .read()
        .map(|event| match event.unit {
            MouseScrollUnit::Line => event.y * 40.0,
            MouseScrollUnit::Pixel => event.y,
        })
        .sum();
    if moved != 0.0 {
        for mut position in &mut scrollables {
            position.y = (position.y - moved).max(0.0);
        }
    }
}

pub fn button(parent: &mut ChildSpawnerCommands, label: &str, action: impl Bundle, width: f32) {
    colored_button(parent, label, action, width, Color::WHITE);
}

/// A menu button whose `action` component says what a click does.
pub fn colored_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: impl Bundle,
    width: f32,
    color: Color,
) {
    parent
        .spawn((
            Button,
            Hovered::default(),
            MenuButtonLook,
            action,
            Node {
                // `width` is the least: a longer label widens the button instead of wrapping out of it.
                min_width: px(width),
                height: px(48.0),
                padding: UiRect::horizontal(px(14.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(BUTTON_IDLE),
        ))
        .with_child((text(label, 26.0, color), TextLayout::default().with_no_wrap()));
}

fn spawn_mode_screen(mut commands: Commands, settings: Res<Settings>, file: Res<GauntletFile>, library: Res<Library>, records: Res<RecordsFile>) {
    let screen = screen(&mut commands, MENU_BACKGROUND, |screen| {
        screen.spawn((
            text("MODE", 64.0, Color::WHITE),
            Node {
                margin: UiRect::bottom(px(24.0)),
                ..default()
            },
        ));
        screen
            .spawn((
                ModeBoard,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(14.0),
                    max_width: percent(90.0),
                    ..default()
                },
            ))
            .with_children(|board| mode_board(board, &settings, &file, &library, &records));
        button(screen, "Back", MenuButton::Back, 280.0);
    });
    commands
        .entity(screen)
        .insert(DespawnOnExit(MainMenuScreen::Mode));
}

/// The Mode buttons, with the highlighted one in red and a line on what it's like, the Map picked
/// with the way to the picker, the Armory while Gauntlet is highlighted, and Start.
fn mode_board(board: &mut ChildSpawnerCommands, settings: &Settings, file: &GauntletFile, library: &Library, records: &RecordsFile) {
    let highlighted = settings.last_mode;
    board
        .spawn(Node {
            column_gap: px(16.0),
            ..default()
        })
        .with_children(|row| {
            for (label, mode) in [("Classic", Mode::Classic), ("Gauntlet", Mode::Gauntlet)] {
                let color = if mode == highlighted {
                    ROUND_RED
                } else {
                    Color::WHITE
                };
                colored_button(row, label, MenuButton::PickMode(mode), 240.0, color);
            }
        });
    let blurb = match highlighted {
        Mode::Classic => "The original: survive as many Rounds as you can.",
        Mode::Gauntlet => "Classic, with a build that grows Round by Round.",
    };
    board.spawn(text(blurb, 22.0, HINT_GREY));
    maps::summary(board, settings, library, records);
    if highlighted == Mode::Gauntlet {
        button(board, "Armory", MenuButton::Armory, 280.0);
        kit_picker(board, file);
    }
    colored_button(board, "Start", MenuButton::Start, 280.0, NEW_BEST_GOLD);
}

fn refresh_mode_screen(
    mut commands: Commands,
    board: Query<Entity, With<ModeBoard>>,
    settings: Res<Settings>,
    file: Res<GauntletFile>,
    library: Res<Library>,
    records: Res<RecordsFile>,
) {
    for board in &board {
        commands
            .entity(board)
            .despawn_children()
            .with_children(|board| mode_board(board, &settings, &file, &library, &records));
    }
}

/// Enter plays again from Game Over, as it always has.
fn play_again_key(input: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<GameState>>) {
    if input.just_pressed(KeyCode::Enter) {
        next.set(GameState::Playing);
    }
}

/// Reads the Map Files the Records page asks about, when it has something to ask them.
fn load_known_maps(mut commands: Commands, mode: Res<Mode>, mut tab: ResMut<RecordsTab>, file: Res<RecordsFile>, dir: Res<SaveDir>) {
    tab.0 = *mode;
    commands.insert_resource(if file.records.needs_map_files() {
        KnownMaps::load(dir.0.as_deref(), &crate::storage::assets::root())
    } else {
        KnownMaps::default()
    });
}

/// Carries out what the Main Menu's root, Records and Game Over buttons asked for.
fn act_on_choice(
    mut choices: MessageReader<MenuChoice>,
    (mut tab, mut records_players): (ResMut<RecordsTab>, ResMut<RecordsPlayers>),
    settings: Res<Settings>,
    mut next_game: ResMut<NextState<GameState>>,
    mut next_main_menu: ResMut<NextState<MainMenuScreen>>,
    mut exit: MessageWriter<AppExit>,
    (mut back_to, mut party): (ResMut<BackTo>, Option<ResMut<Party>>),
) {
    for choice in choices.read() {
        match *choice {
            MenuChoice::Play => next_main_menu.set(MainMenuScreen::Mode),
            MenuChoice::Coop => {
                back_to.name = MainMenuScreen::Coop;
                next_main_menu.set(if settings.name.is_empty() { MainMenuScreen::Name } else { MainMenuScreen::Coop });
            }
            // The Editor and what it saves need a Name: it is who a Map is by.
            MenuChoice::MapEditor => {
                if settings.name.trim().is_empty() {
                    back_to.name = MainMenuScreen::MapEditor;
                    next_main_menu.set(MainMenuScreen::Name);
                } else {
                    next_main_menu.set(MainMenuScreen::MapEditor);
                }
            }
            MenuChoice::Records => next_main_menu.set(MainMenuScreen::Records),
            MenuChoice::Settings => next_main_menu.set(MainMenuScreen::Settings),
            MenuChoice::Back => next_main_menu.set(back_from(Some(MainMenuScreen::Records), &back_to)),
            MenuChoice::Quit => {
                exit.write(AppExit::Success);
            }
            MenuChoice::RecordsTab(mode) => tab.0 = mode,
            MenuChoice::RecordsPlayers(count) => records_players.0 = count,
            // The Mode stays as it was.
            MenuChoice::PlayAgain => next_game.set(GameState::Playing),
            MenuChoice::MainMenu => {
                // Leaving a Co-op party goes to the Co-op screen.
                if party.is_some() {
                    next_main_menu.set(MainMenuScreen::Coop);
                }
                next_game.set(GameState::MainMenu);
            }
            MenuChoice::BackToRoom => {
                if let Some(party) = party.as_mut() {
                    party.back_to_room();
                }
            }
        }
    }
}

/// A button was clicked (pressed and released over it).
fn activate_button(
    activate: On<Activate>,
    buttons: Query<&MenuButton>,
    (mut mode, mut map): (ResMut<Mode>, ResMut<MapId>),
    main_menu: Option<Res<State<MainMenuScreen>>>,
    mut settings: ResMut<Settings>,
    mut next_game: ResMut<NextState<GameState>>,
    mut next_main_menu: ResMut<NextState<MainMenuScreen>>,
    (mut back_to, library): (ResMut<BackTo>, Res<Library>),
) {
    let main_menu = main_menu.map(|screen| *screen.get());
    let Ok(action) = buttons.get(activate.entity) else {
        return;
    };
    match *action {
        MenuButton::PickMode(picked) => {
            if settings.last_mode != picked {
                settings.last_mode = picked;
            }
        }
        // A Custom Map that can't be played (yet) starts nothing: the screen says why.
        MenuButton::Start => match maps::chosen(&mut settings, &library) {
            Ok(chosen) => {
                *mode = settings.last_mode;
                *map = chosen;
                next_game.set(GameState::Playing);
            }
            Err(why) => info!("Can't start: {why}"),
        },
        MenuButton::Armory => {
            back_to.armory = MainMenuScreen::Mode;
            next_main_menu.set(MainMenuScreen::Armory);
        }
        MenuButton::Back => next_main_menu.set(back_from(main_menu, &back_to)),
    }
}

fn highlight_buttons(
    mut buttons: Query<(&Hovered, Has<Pressed>, &mut BackgroundColor), With<MenuButtonLook>>,
) {
    for (hovered, pressed, mut background) in &mut buttons {
        let color = match (pressed, hovered.get()) {
            (true, _) => BUTTON_PRESSED,
            (false, true) => BUTTON_HOVER,
            (false, false) => BUTTON_IDLE,
        };
        background.set_if_neq(BackgroundColor(color));
    }
}

/// The Main Menu screen Back (or Esc) leads to: the Armory and the Name screen back out to where
/// they were opened from, Join and the Room to the Co-op screen, the rest to the Main Menu itself.
fn back_from(screen: Option<MainMenuScreen>, back_to: &BackTo) -> MainMenuScreen {
    match screen {
        Some(MainMenuScreen::Armory) => back_to.armory,
        Some(MainMenuScreen::Maps) => back_to.maps,
        Some(MainMenuScreen::Name) => back_to.name,
        Some(MainMenuScreen::Join | MainMenuScreen::Room) => MainMenuScreen::Coop,
        _ => MainMenuScreen::Root,
    }
}

/// Esc backs out of the Main Menu's other screens. (Pause's Esc lives in `state`.)
fn main_menu_back(
    input: Res<ButtonInput<KeyCode>>,
    screen: Res<State<MainMenuScreen>>,
    back_to: Res<BackTo>,
    mut next: ResMut<NextState<MainMenuScreen>>,
) {
    if input.just_pressed(KeyCode::Escape) && *screen.get() != MainMenuScreen::Root {
        next.set(back_from(Some(*screen.get()), &back_to));
    }
}

#[cfg(test)]
mod menu_camera_tests {
    use bevy::ecs::schedule::ScheduleLabel;
    use bevy::ecs::system::RunSystemOnce;
    use bevy_egui::EguiContext;

    use super::*;

    #[test]
    fn the_main_menu_camera_carries_the_games_egui_screens() {
        let mut app = App::new();
        app.add_observer(|add: On<Add<GameUiCamera>>, mut commands: Commands| {
            let _ = (add.entity, &mut commands);
        });
        app.world_mut().run_system_once(spawn_menu_camera).unwrap();
        let mut cameras = app.world_mut().query_filtered::<EntityRef, With<Camera2d>>();
        let camera = cameras.single(app.world()).unwrap();
        assert!(camera.contains::<GameUiCamera>());
        assert_eq!(camera.get::<EguiSchedule>().map(|schedule| schedule.0), Some(GameUiPass.intern()));
        assert!(camera.contains::<EguiContext>());
    }
}

#[cfg(test)]
mod choice_tests {
    use bevy::state::app::StatesPlugin;

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<GameState>()
            .add_sub_state::<MainMenuScreen>()
            .init_resource::<Settings>()
            .init_resource::<BackTo>()
            .init_resource::<Mode>()
            .init_resource::<RecordsTab>()
            .init_resource::<RecordsPlayers>()
            .add_message::<MenuChoice>()
            .add_systems(Update, act_on_choice);
        app.update();
        app
    }

    fn choose(app: &mut App, choice: MenuChoice) {
        app.world_mut().write_message(choice);
        app.update();
        app.update();
    }

    fn screen(app: &App) -> MainMenuScreen {
        *app.world().resource::<State<MainMenuScreen>>().get()
    }

    #[test]
    fn the_roots_buttons_open_their_screens() {
        let mut app = app();
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::MainMenu);
        app.update();
        for (choice, opens) in [
            (MenuChoice::Play, MainMenuScreen::Mode),
            (MenuChoice::Records, MainMenuScreen::Records),
            (MenuChoice::Settings, MainMenuScreen::Settings),
        ] {
            choose(&mut app, choice);
            assert_eq!(screen(&app), opens);
            choose(&mut app, MenuChoice::Back);
            assert_eq!(screen(&app), MainMenuScreen::Root);
        }
    }

    #[test]
    fn co_op_and_the_map_editor_ask_for_a_name_first() {
        let mut app = app();
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::MainMenu);
        app.update();
        choose(&mut app, MenuChoice::Coop);
        assert_eq!(screen(&app), MainMenuScreen::Name);
        choose(&mut app, MenuChoice::Back);
        choose(&mut app, MenuChoice::MapEditor);
        assert_eq!(screen(&app), MainMenuScreen::Name);
        assert_eq!(app.world().resource::<BackTo>().name, MainMenuScreen::MapEditor);

        let mut named = self::app();
        named.world_mut().resource_mut::<NextState<GameState>>().set(GameState::MainMenu);
        named.update();
        named.world_mut().resource_mut::<Settings>().name = "Ana".into();
        choose(&mut named, MenuChoice::Coop);
        assert_eq!(screen(&named), MainMenuScreen::Coop);
        choose(&mut named, MenuChoice::Back);
        choose(&mut named, MenuChoice::MapEditor);
        assert_eq!(screen(&named), MainMenuScreen::MapEditor);
    }

    #[test]
    fn quit_exits_and_the_records_tabs_pick_what_the_page_shows() {
        let mut app = app();
        choose(&mut app, MenuChoice::RecordsTab(Mode::Gauntlet));
        choose(&mut app, MenuChoice::RecordsPlayers(3));
        assert_eq!(app.world().resource::<RecordsTab>().0, Mode::Gauntlet);
        assert_eq!(app.world().resource::<RecordsPlayers>().0, 3);
        app.world_mut().write_message(MenuChoice::Quit);
        app.update();
        assert!(app.world().resource::<Messages<AppExit>>().iter_current_update_messages().count() > 0);
    }

    #[test]
    fn game_over_plays_again_or_goes_to_the_main_menu() {
        let mut app = app();
        choose(&mut app, MenuChoice::PlayAgain);
        assert_eq!(*app.world().resource::<State<GameState>>().get(), GameState::Playing);
        choose(&mut app, MenuChoice::MainMenu);
        assert_eq!(*app.world().resource::<State<GameState>>().get(), GameState::MainMenu);
        assert_eq!(screen(&app), MainMenuScreen::Root, "solo has no party to return to");
    }
}

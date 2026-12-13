//! What the Main Menu's egui screens ask for (`MenuChoice`) and the Main Menu's own state: where Back
//! goes, the Records tab, Game Over's extra lines.

use bevy::prelude::*;
use bevy_egui::EguiSchedule;

use crate::ui::gui::{GameUiCamera, GameUiPass};
use crate::maps::library::Library;
use crate::maps::map::MapId;
use crate::ui::maps;
use crate::run::gauntlet::kits::{Kit, pick_kit};
use crate::run::gauntlet::progress::GauntletFile;
use crate::run::mode::Mode;
use crate::storage::records::{KnownMaps, RecordsFile};
use crate::storage::settings::{SaveDir, Settings};
use crate::run::party::Party;
use crate::state::{GameState, MainMenuScreen};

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
    /// From the Mode screen: highlights a Mode, remembering it as the last Mode.
    PickMode(Mode),
    /// From the Mode screen: starts a Run in the highlighted Mode on the Map picked.
    Start,
    /// From the Mode screen.
    Armory,
    /// From the Mode screen: picks a Kit for the next Run, if it's earned.
    PickKit(Kit),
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
            .add_systems(
                OnEnter(GameState::Playing),
                |mut lines: ResMut<GameOverLines>| lines.0.clear(),
            )
            .add_systems(OnEnter(GameState::MainMenu), spawn_menu_camera)
            .add_systems(OnEnter(MainMenuScreen::Mode), maps::read_chosen)
            .add_systems(OnEnter(MainMenuScreen::Records), load_known_maps)
            .add_message::<MenuChoice>()
            .add_systems(Update, act_on_choice)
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
    mut next_game: ResMut<NextState<GameState>>,
    mut next_main_menu: ResMut<NextState<MainMenuScreen>>,
    mut exit: MessageWriter<AppExit>,
    (mut back_to, mut party): (ResMut<BackTo>, Option<ResMut<Party>>),
    (mut mode, mut map, mut file, library): (ResMut<Mode>, ResMut<MapId>, ResMut<GauntletFile>, Res<Library>),
    mut settings: ResMut<Settings>,
    screen: Option<Res<State<MainMenuScreen>>>,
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
            MenuChoice::Back => next_main_menu.set(back_from(screen.as_ref().map(|screen| *screen.get()), &back_to)),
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
            MenuChoice::PickMode(picked) => {
                if settings.last_mode != picked {
                    settings.last_mode = picked;
                }
            }
            // A Custom Map that can't be played (yet) starts nothing: the screen says why.
            MenuChoice::Start => match maps::chosen(&mut settings, &library) {
                Ok(chosen) => {
                    *mode = settings.last_mode;
                    *map = chosen;
                    next_game.set(GameState::Playing);
                }
                Err(why) => info!("Can't start: {why}"),
            },
            MenuChoice::Armory => {
                back_to.armory = MainMenuScreen::Mode;
                next_main_menu.set(MainMenuScreen::Armory);
            }
            MenuChoice::PickKit(kit) => pick_kit(&mut file, kit),
        }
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
            .init_resource::<MapId>()
            .init_resource::<GauntletFile>()
            .init_resource::<Library>()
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

    #[test]
    fn the_mode_screens_buttons_pick_a_mode_and_a_kit_and_open_the_armory() {
        let mut app = app();
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::MainMenu);
        app.update();
        choose(&mut app, MenuChoice::Play);
        choose(&mut app, MenuChoice::PickMode(Mode::Gauntlet));
        assert_eq!(app.world().resource::<Settings>().last_mode, Mode::Gauntlet);
        choose(&mut app, MenuChoice::PickKit(Kit::Standard));
        assert_eq!(app.world().resource::<GauntletFile>().kit, None, "the Kit picked already changes nothing");
        choose(&mut app, MenuChoice::Armory);
        assert_eq!(screen(&app), MainMenuScreen::Armory);
        assert_eq!(app.world().resource::<BackTo>().armory, MainMenuScreen::Mode);
        choose(&mut app, MenuChoice::Back);
        assert_eq!(screen(&app), MainMenuScreen::Mode);
        choose(&mut app, MenuChoice::Start);
        assert_eq!(*app.world().resource::<State<GameState>>().get(), GameState::Playing);
        assert_eq!(*app.world().resource::<Mode>(), Mode::Gauntlet);
    }
}

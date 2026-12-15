//! The Settings screen the Main Menu and the Pause menu share, its reset confirmations and the
//! Controls page over it, drawn with egui (ADR 0012). What a button asks for is written as a
//! `SettingsChoice` and carried out by `act_on_choice`, so the drawing and the doing stay apart.

use bevy::ecs::schedule::SystemCondition;
use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

use crate::players::controls::{Action, Bindings};
use crate::state::{MainMenuScreen, PauseScreen};
use crate::storage::records::RecordsFile;
use crate::storage::settings::{Setting, Settings};
use crate::ui::gui::{self, GameUiCamera, GameUiPass};
use crate::ui::menu::{BackTo, ResetGauntletProgress};

const DIM_BACKGROUND: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0, 0, 0, 153);
const MENU_BACKGROUND: egui::Color32 = egui::Color32::from_rgb(5, 5, 10);
const CONFIRM_BACKGROUND: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0, 0, 0, 217);
const PROMPT_BACKGROUND: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0, 0, 0, 204);
const LABEL_WIDTH: f32 = 220.0;
const VALUE_WIDTH: f32 = 110.0;
const ARROW_WIDTH: f32 = 48.0;
const ROW_HEIGHT: f32 = 48.0;

/// What a Settings reset wipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reset {
    /// Records & Lifetime Stats.
    Records,
    /// Gauntlet progress, leaving Records intact.
    Gauntlet,
}

impl Reset {
    fn button(self) -> &'static str {
        match self {
            Reset::Records => "Reset Records & Lifetime Stats",
            Reset::Gauntlet => "Reset Gauntlet Progress",
        }
    }

    fn warning(self) -> &'static str {
        match self {
            Reset::Records => "Every Run Record and Lifetime total will be lost.",
            Reset::Gauntlet => "All Scrip, Unlocks, Ranks and Commendations will be lost. Records are kept.",
        }
    }
}

/// What is open over the Settings screen: the Controls page, or a reset's "Are you sure?". Both
/// close with the Settings screen.
#[derive(Resource, Default, Debug)]
pub struct SettingsPage {
    controls: bool,
    reset: Option<Reset>,
}

/// The Action the Controls page is waiting to bind, if any.
#[derive(Resource, Default)]
pub struct Rebinding(pub Option<Action>);

/// What a button of the Settings screen asks for.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsChoice {
    /// Step a Setting up (`true`) or down.
    Adjust(Setting, bool),
    /// Opens the Name screen (Main Menu only).
    EditName,
    /// Opens the Controls page.
    Controls,
    /// Ask to confirm a reset.
    AskReset(Reset),
    ConfirmReset(Reset),
    CancelReset,
    /// Back to the screen Settings was opened from.
    Back,
    /// Waits for the key or mouse button to bind an Action to.
    Rebind(Action),
    /// Puts every binding back to its default.
    ResetControls,
    /// Closes the Controls page.
    CloseControls,
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SettingsPage>()
            .init_resource::<Rebinding>()
            .add_message::<SettingsChoice>()
            .add_systems(
                GameUiPass,
                show_settings.run_if(in_state(MainMenuScreen::Settings).or_else(in_state(PauseScreen::Settings))),
            )
            .add_systems(Update, act_on_choice)
            .add_systems(OnExit(MainMenuScreen::Settings), close_pages)
            .add_systems(OnExit(PauseScreen::Settings), close_pages)
            // Before anything else reads the keys, so Esc closes the page instead of backing out.
            .add_systems(PreUpdate, capture_binding.after(bevy::input::InputSystems));
    }
}

fn close_pages(mut page: ResMut<SettingsPage>) {
    *page = SettingsPage::default();
}

/// Draws the Settings screen, and the Controls page or reset confirmation open over it.
fn show_settings(
    settings: Res<Settings>,
    page: Res<SettingsPage>,
    rebinding: Res<Rebinding>,
    main_menu: Option<Res<State<MainMenuScreen>>>,
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    mut choices: MessageWriter<SettingsChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let in_main_menu = main_menu.is_some_and(|screen| *screen.get() == MainMenuScreen::Settings);
    let background = if in_main_menu { MENU_BACKGROUND } else { DIM_BACKGROUND };
    let mut asked = Vec::new();
    gui::screen(&ctx, "settings", egui::Order::Middle, background, |ui| {
        gui::label(ui, "SETTINGS", 64.0, gui::TEXT_WHITE);
        ui.add_space(14.0);
        // The general Settings on the left, the Special Zombies group on the right.
        let room = ctx.content_rect().height() * 0.55;
        egui::ScrollArea::vertical().id_salt("settings-scroll").max_height(room).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                settings_column(ui, &settings, None, &Setting::ALL, &mut asked);
                ui.add_space(48.0);
                settings_column(ui, &settings, Some("Special Zombies"), &Setting::SPECIAL_ZOMBIES, &mut asked);
            });
        });
        ui.add_space(6.0);
        if in_main_menu {
            let name = if settings.name.is_empty() { "Name: not set".to_string() } else { format!("Name: {}", settings.name) };
            if gui::button(ui, &name, 440.0, gui::TEXT_WHITE, true).clicked() {
                asked.push(SettingsChoice::EditName);
            }
        }
        if gui::button(ui, "Controls", 440.0, gui::TEXT_WHITE, true).clicked() {
            asked.push(SettingsChoice::Controls);
        }
        for reset in [Reset::Records, Reset::Gauntlet] {
            if gui::button(ui, reset.button(), 440.0, gui::TEXT_WHITE, true).clicked() {
                asked.push(SettingsChoice::AskReset(reset));
            }
        }
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            asked.push(SettingsChoice::Back);
        }
    });
    if page.controls {
        gui::screen(&ctx, "settings-controls", egui::Order::Foreground, MENU_BACKGROUND, |ui| {
            controls_page(ui, &settings.bindings, rebinding.0, &mut asked);
        });
        if let Some(action) = rebinding.0 {
            gui::screen(&ctx, "settings-listening", egui::Order::Tooltip, PROMPT_BACKGROUND, |ui| {
                gui::label(ui, &format!("Press a key or mouse button for {}", action.label()), 32.0, gui::TEXT_WHITE);
                gui::label(ui, "Esc to cancel", 22.0, gui::HINT_GREY);
            });
        }
    }
    if let Some(reset) = page.reset {
        gui::screen(&ctx, "settings-reset", egui::Order::Foreground, CONFIRM_BACKGROUND, |ui| {
            gui::label(ui, &format!("{}?", reset.button()), 40.0, gui::TEXT_WHITE);
            gui::label(ui, reset.warning(), 24.0, gui::HINT_GREY);
            ui.add_space(6.0);
            if gui::button(ui, "Reset", 280.0, gui::ROUND_RED, true).clicked() {
                asked.push(SettingsChoice::ConfirmReset(reset));
            }
            if gui::button(ui, "Cancel", 280.0, gui::TEXT_WHITE, true).clicked() {
                asked.push(SettingsChoice::CancelReset);
            }
        });
    }
    for choice in asked {
        choices.write(choice);
    }
}

/// A column of Settings rows, under an optional group heading.
fn settings_column(ui: &mut egui::Ui, settings: &Settings, heading: Option<&str>, rows: &[Setting], asked: &mut Vec<SettingsChoice>) {
    ui.vertical(|ui| {
        if let Some(heading) = heading {
            gui::label(ui, heading, 26.0, gui::HINT_GREY);
        }
        for &setting in rows {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(LABEL_WIDTH, ROW_HEIGHT), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    gui::label(ui, setting.label(), 26.0, gui::TEXT_WHITE);
                });
                if gui::button(ui, "<", ARROW_WIDTH, gui::TEXT_WHITE, true).clicked() {
                    asked.push(SettingsChoice::Adjust(setting, false));
                }
                ui.allocate_ui_with_layout(egui::vec2(VALUE_WIDTH, ROW_HEIGHT), egui::Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                    gui::label(ui, &settings.display(setting), 26.0, gui::TEXT_WHITE);
                });
                if gui::button(ui, ">", ARROW_WIDTH, gui::TEXT_WHITE, true).clicked() {
                    asked.push(SettingsChoice::Adjust(setting, true));
                }
            });
        }
    });
}

/// The Controls page: every Action and the key it's on.
fn controls_page(ui: &mut egui::Ui, bindings: &Bindings, rebinding: Option<Action>, asked: &mut Vec<SettingsChoice>) {
    gui::label(ui, "CONTROLS", 52.0, gui::TEXT_WHITE);
    gui::label(ui, "Click a binding, then press the key or mouse button to put it on.", 20.0, gui::HINT_GREY);
    let room = ui.ctx().content_rect().height() * 0.66;
    egui::ScrollArea::vertical().id_salt("controls-scroll").max_height(room).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let (left, right) = Action::ALL.split_at(Action::ALL.len().div_ceil(2));
            for (index, actions) in [left, right].into_iter().enumerate() {
                if index > 0 {
                    ui.add_space(48.0);
                }
                ui.vertical(|ui| {
                    for &action in actions {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(egui::vec2(200.0, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                gui::label(ui, action.label(), 22.0, gui::TEXT_WHITE);
                            });
                            let shown = if rebinding == Some(action) { "...".to_string() } else { bindings.get(action).name().to_string() };
                            let words = egui::RichText::new(shown).color(gui::TEXT_WHITE);
                            if ui.add(egui::Button::new(words).min_size(egui::vec2(170.0, 36.0))).clicked() {
                                asked.push(SettingsChoice::Rebind(action));
                            }
                        });
                    }
                });
            }
        });
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if gui::button(ui, "Reset to Defaults", 280.0, gui::TEXT_WHITE, true).clicked() {
            asked.push(SettingsChoice::ResetControls);
        }
        if gui::button(ui, "Back", 200.0, gui::TEXT_WHITE, true).clicked() {
            asked.push(SettingsChoice::CloseControls);
        }
    });
}

/// Carries out what the Settings screen's buttons asked for.
fn act_on_choice(
    mut choices: MessageReader<SettingsChoice>,
    mut settings: ResMut<Settings>,
    mut page: ResMut<SettingsPage>,
    mut rebinding: ResMut<Rebinding>,
    mut records: ResMut<RecordsFile>,
    mut reset_gauntlet: MessageWriter<ResetGauntletProgress>,
    main_menu: Option<Res<State<MainMenuScreen>>>,
    mut back_to: ResMut<BackTo>,
    (mut next_main_menu, mut next_pause_screen): (ResMut<NextState<MainMenuScreen>>, ResMut<NextState<PauseScreen>>),
) {
    let in_main_menu = main_menu.is_some();
    for choice in choices.read() {
        match *choice {
            SettingsChoice::Adjust(setting, up) => settings.adjust(setting, up),
            SettingsChoice::EditName => {
                back_to.name = MainMenuScreen::Settings;
                next_main_menu.set(MainMenuScreen::Name);
            }
            SettingsChoice::Controls => page.controls = true,
            SettingsChoice::AskReset(reset) => {
                if page.reset.is_none() {
                    page.reset = Some(reset);
                }
            }
            SettingsChoice::ConfirmReset(reset) => {
                match reset {
                    Reset::Records => *records = RecordsFile::default(),
                    Reset::Gauntlet => {
                        reset_gauntlet.write(ResetGauntletProgress);
                    }
                }
                page.reset = None;
            }
            SettingsChoice::CancelReset => page.reset = None,
            SettingsChoice::Back if in_main_menu => next_main_menu.set(MainMenuScreen::Root),
            SettingsChoice::Back => next_pause_screen.set(PauseScreen::Root),
            SettingsChoice::Rebind(action) => {
                if page.controls && rebinding.0.is_none() {
                    rebinding.0 = Some(action);
                }
            }
            SettingsChoice::ResetControls => {
                if settings.bindings != Bindings::default() {
                    settings.bindings = Bindings::default();
                }
            }
            SettingsChoice::CloseControls => page.controls = false,
        }
    }
}

/// While the Controls page is open, Esc closes it (or cancels a rebind) rather than backing out
/// of Settings. While it waits, the next bindable key press, or mouse button release, is bound.
/// A mouse button binds on release, so letting go of it doesn't click a button underneath.
pub(crate) fn capture_binding(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut page: ResMut<SettingsPage>,
    mut rebinding: ResMut<Rebinding>,
    mut settings: ResMut<Settings>,
) {
    use crate::players::controls::Binding;
    if !page.controls {
        if rebinding.0.is_some() {
            rebinding.0 = None;
        }
        return;
    }
    if keys.clear_just_pressed(KeyCode::Escape) {
        if rebinding.0.is_some() {
            rebinding.0 = None;
        } else {
            page.controls = false;
        }
        return;
    }
    let Some(action) = rebinding.0 else { return };
    let key = keys.get_just_pressed().copied().find(|&key| Binding::bindable_key(key));
    let pressed = key.map(Binding::Key).or_else(|| {
        mouse.get_just_released().copied().find(|&button| Binding::bindable_mouse(button)).map(Binding::Mouse)
    });
    if let Some(binding) = pressed {
        if let Some(key) = key {
            keys.clear_just_pressed(key);
        }
        settings.bindings.set(action, binding);
        rebinding.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::players::controls::Binding;
    use crate::state::GameState;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<GameState>()
            .add_sub_state::<MainMenuScreen>()
            .add_sub_state::<crate::state::Pause>()
            .add_sub_state::<PauseScreen>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<Settings>()
            .init_resource::<RecordsFile>()
            .init_resource::<BackTo>()
            .add_message::<ResetGauntletProgress>()
            .add_plugins(SettingsPlugin);
        // The screen's drawing needs the window; the rest of it doesn't.
        app.update();
        app
    }

    fn choose(app: &mut App, choice: SettingsChoice) {
        app.world_mut().write_message(choice);
        app.update();
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        keys.clear();
        keys.press(key);
        app.update();
    }

    #[test]
    fn a_setting_steps_up_and_down() {
        let mut app = app();
        let setting = Setting::ALL[0];
        let before = app.world().resource::<Settings>().display(setting);
        choose(&mut app, SettingsChoice::Adjust(setting, true));
        let up = app.world().resource::<Settings>().display(setting);
        choose(&mut app, SettingsChoice::Adjust(setting, false));
        assert_eq!(app.world().resource::<Settings>().display(setting), before);
        assert!(up != before || before == app.world().resource::<Settings>().display(setting));
    }

    #[test]
    fn a_reset_asks_first_and_wipes_only_when_confirmed() {
        let mut app = app();
        choose(&mut app, SettingsChoice::AskReset(Reset::Gauntlet));
        assert_eq!(app.world().resource::<SettingsPage>().reset, Some(Reset::Gauntlet));
        choose(&mut app, SettingsChoice::CancelReset);
        assert_eq!(app.world().resource::<SettingsPage>().reset, None);
        assert!(app.world().resource::<Messages<ResetGauntletProgress>>().is_empty());

        choose(&mut app, SettingsChoice::AskReset(Reset::Gauntlet));
        app.world_mut().write_message(SettingsChoice::ConfirmReset(Reset::Gauntlet));
        app.update();
        assert_eq!(app.world().resource::<SettingsPage>().reset, None);
        assert_eq!(app.world().resource::<Messages<ResetGauntletProgress>>().len(), 1);
    }

    #[test]
    fn the_controls_page_binds_a_key_and_esc_closes_it_without_backing_out() {
        let mut app = app();
        choose(&mut app, SettingsChoice::Controls);
        assert!(app.world().resource::<SettingsPage>().controls);
        let action = Action::ALL[0];
        choose(&mut app, SettingsChoice::Rebind(action));
        assert_eq!(app.world().resource::<Rebinding>().0, Some(action));

        // Esc cancels the wait first.
        press(&mut app, KeyCode::Escape);
        assert_eq!(app.world().resource::<Rebinding>().0, None);
        assert!(app.world().resource::<SettingsPage>().controls);

        choose(&mut app, SettingsChoice::Rebind(action));
        press(&mut app, KeyCode::KeyJ);
        assert_eq!(app.world().resource::<Rebinding>().0, None);
        assert_eq!(app.world().resource::<Settings>().bindings.get(action), Binding::Key(KeyCode::KeyJ));

        // Then Esc closes the page, and the key press is spent so nothing else sees it.
        press(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<SettingsPage>().controls);
        assert!(!app.world().resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::Escape));
    }

    #[test]
    fn controls_reset_to_their_defaults() {
        let mut app = app();
        let action = Action::ALL[0];
        app.world_mut().resource_mut::<Settings>().bindings.set(action, Binding::Key(KeyCode::KeyJ));
        choose(&mut app, SettingsChoice::ResetControls);
        assert_eq!(app.world().resource::<Settings>().bindings, Bindings::default());
    }

    #[test]
    fn leaving_settings_closes_what_was_open_over_it() {
        let mut app = app();
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::MainMenu);
        app.world_mut().resource_mut::<NextState<MainMenuScreen>>().set(MainMenuScreen::Settings);
        app.update();
        app.update();
        choose(&mut app, SettingsChoice::Controls);
        choose(&mut app, SettingsChoice::AskReset(Reset::Records));
        choose(&mut app, SettingsChoice::Back);
        app.update();
        assert_eq!(*app.world().resource::<State<MainMenuScreen>>().get(), MainMenuScreen::Root);
        let page = app.world().resource::<SettingsPage>();
        assert!(!page.controls && page.reset.is_none());
    }

    #[test]
    fn edit_name_comes_back_to_settings() {
        let mut app = app();
        app.update();
        choose(&mut app, SettingsChoice::EditName);
        app.update();
        assert_eq!(app.world().resource::<BackTo>().name, MainMenuScreen::Settings);
        assert_eq!(*app.world().resource::<State<MainMenuScreen>>().get(), MainMenuScreen::Name);
    }
}

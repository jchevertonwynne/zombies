//! The Pause menu, drawn with egui (ADR 0012): its Root, and Co-op's "Leave Run?" confirm. What
//! its buttons do is written as `PauseChoice`s and carried out by `act_on_choice`, so the drawing
//! and the doing stay apart. Pause's Settings are `ui::settings`.

use bevy::ecs::schedule::SystemCondition;
use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

use crate::authority::Authority;
use crate::run::dev::{DevAccess, SetDevMode};
use crate::run::leave_run::{LEAVE_HOST_TEXT, LEAVE_JOINER_TEXT, LeaveRun};
use crate::state::{Freeze, GameState, Pause, PauseScreen, RunType, resume_to};
use crate::ui::gui::{self, GameUiCamera, GameUiPass};

const DIM_BACKGROUND: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0, 0, 0, 153);
const BUTTON_WIDTH: f32 = 320.0;

/// What a button of the Pause menu asks for.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseChoice {
    Resume,
    Settings,
    /// The Host's Developer mode row: on to the next setting.
    DevMode,
    /// Co-op's replacement for Quit: asks first.
    LeaveRun,
    /// Yes, leave (or end) the Run.
    ConfirmLeave,
    /// No: back to the Pause menu's Root.
    Stay,
    QuitToMainMenu,
}

pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PauseChoice>()
            .add_systems(GameUiPass, show_pause.run_if(in_state(PauseScreen::Root).or_else(in_state(PauseScreen::LeaveRun))))
            .add_systems(Update, act_on_choice);
    }
}

/// The Developer mode row's words.
fn dev_mode_label(access: crate::run::dev::DevMode) -> String {
    format!("Developer mode: {}", access.label())
}

/// Draws the Pause menu's current screen on the Player's camera.
fn show_pause(
    screen: Res<State<PauseScreen>>,
    run_type: Res<RunType>,
    authority: Res<State<Authority>>,
    access: Res<DevAccess>,
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    mut choices: MessageWriter<PauseChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let host = *authority.get() == Authority::Host;
    gui::screen(&ctx, "pause-menu", egui::Order::Middle, DIM_BACKGROUND, |ui| {
        let mut ask = |choice| {
            choices.write(choice);
        };
        let mut press = |ui: &mut egui::Ui, label: &str, choice| {
            if gui::button(ui, label, BUTTON_WIDTH, gui::TEXT_WHITE, true).clicked() {
                ask(choice);
            }
        };
        match screen.get() {
            PauseScreen::Root => {
                gui::label(ui, "PAUSED", 64.0, gui::TEXT_WHITE);
                ui.add_space(14.0);
                press(ui, "Resume", PauseChoice::Resume);
                press(ui, "Settings", PauseChoice::Settings);
                // The Host's choice of who may use Cheats, for the rest of the Co-op Run.
                if run_type.is_coop() && host {
                    press(ui, &dev_mode_label(access.0), PauseChoice::DevMode);
                }
                if run_type.is_coop() {
                    press(ui, "Leave Run", PauseChoice::LeaveRun);
                } else {
                    press(ui, "Quit to Main Menu", PauseChoice::QuitToMainMenu);
                }
            }
            PauseScreen::LeaveRun => {
                let question = if host { LEAVE_HOST_TEXT } else { LEAVE_JOINER_TEXT };
                gui::label(ui, question, 36.0, gui::TEXT_WHITE);
                ui.add_space(14.0);
                press(ui, "Leave Run", PauseChoice::ConfirmLeave);
                press(ui, "Stay", PauseChoice::Stay);
            }
            PauseScreen::Settings => {}
        }
    });
}

/// Carries out what the Pause menu's buttons asked for.
fn act_on_choice(
    mut choices: MessageReader<PauseChoice>,
    (freeze, run_type, authority, access): (Res<Freeze>, Res<RunType>, Res<State<Authority>>, Res<DevAccess>),
    (mut next_pause, mut next_screen, mut next_game): (
        ResMut<NextState<Pause>>,
        ResMut<NextState<PauseScreen>>,
        ResMut<NextState<GameState>>,
    ),
    mut leaves: MessageWriter<LeaveRun>,
    mut dev_modes: MessageWriter<SetDevMode>,
) {
    for choice in choices.read() {
        match choice {
            PauseChoice::Resume => next_pause.set(resume_to(&freeze, *run_type)),
            PauseChoice::Settings => next_screen.set(PauseScreen::Settings),
            PauseChoice::DevMode => {
                dev_modes.write(SetDevMode(access.0.next()));
            }
            PauseChoice::LeaveRun => next_screen.set(PauseScreen::LeaveRun),
            // The Record is saved on the way out, as for any quit. The network layer reads `LeaveRun`.
            PauseChoice::ConfirmLeave => {
                leaves.write(LeaveRun { ends_run: *authority.get() == Authority::Host });
                next_game.set(GameState::MainMenu);
            }
            PauseChoice::Stay => next_screen.set(PauseScreen::Root),
            PauseChoice::QuitToMainMenu => next_game.set(GameState::MainMenu),
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;
    use crate::run::dev::DevMode;

    fn app(run_type: RunType) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<GameState>()
            .add_sub_state::<Pause>()
            .add_sub_state::<PauseScreen>()
            .init_state::<Authority>()
            .insert_resource(run_type)
            .init_resource::<Freeze>()
            .init_resource::<DevAccess>()
            .add_message::<LeaveRun>()
            .add_message::<SetDevMode>()
            .add_message::<PauseChoice>()
            .add_systems(Update, act_on_choice);
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Playing);
        app.update();
        app.world_mut().resource_mut::<NextState<Pause>>().set(Pause::Paused);
        app.update();
        app
    }

    fn choose(app: &mut App, choice: PauseChoice) {
        app.world_mut().write_message(choice);
        app.update();
        app.update();
    }

    #[test]
    fn resume_runs_the_world_again_unless_something_holds_a_freeze() {
        let mut app = app(RunType::Solo);
        choose(&mut app, PauseChoice::Resume);
        assert_eq!(*app.world().resource::<State<Pause>>().get(), Pause::Running);

        let mut app = self::app(RunType::Solo);
        app.world_mut().resource_mut::<Freeze>().0 = true;
        choose(&mut app, PauseChoice::Resume);
        assert_eq!(*app.world().resource::<State<Pause>>().get(), Pause::Frozen);
    }

    #[test]
    fn settings_and_the_leave_confirm_open_and_stay_closes_back_to_the_root() {
        let mut app = app(RunType::Coop);
        choose(&mut app, PauseChoice::Settings);
        assert_eq!(*app.world().resource::<State<PauseScreen>>().get(), PauseScreen::Settings);
        choose(&mut app, PauseChoice::LeaveRun);
        assert_eq!(*app.world().resource::<State<PauseScreen>>().get(), PauseScreen::LeaveRun);
        choose(&mut app, PauseChoice::Stay);
        assert_eq!(*app.world().resource::<State<PauseScreen>>().get(), PauseScreen::Root);
    }

    #[test]
    fn leaving_a_co_op_run_tells_the_network_and_the_host_ends_it() {
        let mut app = app(RunType::Coop);
        app.world_mut().write_message(PauseChoice::ConfirmLeave);
        app.update();
        let left: Vec<_> = app.world().resource::<Messages<LeaveRun>>().iter_current_update_messages().map(|leave| leave.ends_run).collect();
        assert_eq!(left, vec![true]);
        app.update();
        assert_eq!(*app.world().resource::<State<GameState>>().get(), GameState::MainMenu);
    }

    #[test]
    fn quitting_goes_to_the_main_menu() {
        let mut app = app(RunType::Solo);
        choose(&mut app, PauseChoice::QuitToMainMenu);
        assert_eq!(*app.world().resource::<State<GameState>>().get(), GameState::MainMenu);
    }

    #[test]
    fn the_developer_mode_row_asks_for_the_next_setting() {
        let mut app = app(RunType::Coop);
        let current = app.world().resource::<DevAccess>().0;
        app.world_mut().write_message(PauseChoice::DevMode);
        app.update();
        let asked: Vec<DevMode> = app.world().resource::<Messages<SetDevMode>>().iter_current_update_messages().map(|set| set.0).collect();
        assert_eq!(asked, vec![current.next()]);
        assert_eq!(dev_mode_label(current), format!("Developer mode: {}", current.label()));
    }
}

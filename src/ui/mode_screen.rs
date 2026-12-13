//! The Main Menu's Mode screen, drawn with egui (ADR 0012): the Modes, a line on the one
//! highlighted, the Map picked with the way to the picker, the Armory and Kit picker while Gauntlet
//! is highlighted, and Start. What a button asks for is written as a `MenuChoice` or `MapsChoice`.

use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

use crate::maps::library::Library;
use crate::run::gauntlet::kits::kit_picker;
use crate::run::gauntlet::progress::GauntletFile;
use crate::run::mode::Mode;
use crate::state::MainMenuScreen;
use crate::storage::records::RecordsFile;
use crate::storage::settings::Settings;
use crate::ui::gui::{self, GameUiCamera, GameUiPass};
use crate::ui::maps::{self, MapsChoice};
use crate::ui::menu::MenuChoice;

pub struct ModeScreenPlugin;

impl Plugin for ModeScreenPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(GameUiPass, show_mode.run_if(in_state(MainMenuScreen::Mode)));
    }
}

/// The line on what a Mode is like.
fn blurb(mode: Mode) -> &'static str {
    match mode {
        Mode::Classic => "The original: survive as many Rounds as you can.",
        Mode::Gauntlet => "Classic, with a build that grows Round by Round.",
    }
}

fn show_mode(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    settings: Res<Settings>,
    file: Res<GauntletFile>,
    library: Res<Library>,
    records: Res<RecordsFile>,
    mut choices: MessageWriter<MenuChoice>,
    mut maps_choices: MessageWriter<MapsChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let highlighted = settings.last_mode;
    gui::screen(&ctx, "mode", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "MODE", 64.0, gui::TEXT_WHITE);
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            // The two buttons side by side, centred.
            ui.add_space(((ui.available_width() - 2.0 * 240.0 - 16.0) / 2.0).max(0.0));
            ui.spacing_mut().item_spacing.x = 16.0;
            for (label, mode) in [("Classic", Mode::Classic), ("Gauntlet", Mode::Gauntlet)] {
                let colour = if mode == highlighted { gui::ROUND_RED } else { gui::TEXT_WHITE };
                if gui::button(ui, label, 240.0, colour, true).clicked() {
                    choices.write(MenuChoice::PickMode(mode));
                }
            }
        });
        gui::label(ui, blurb(highlighted), 22.0, gui::HINT_GREY);
        if maps::summary(ui, &settings, &library, &records) {
            maps_choices.write(MapsChoice::Choose);
        }
        if highlighted == Mode::Gauntlet {
            if gui::button(ui, "Armory", 280.0, gui::TEXT_WHITE, true).clicked() {
                choices.write(MenuChoice::Armory);
            }
            if let Some(kit) = kit_picker(ui, &file) {
                choices.write(MenuChoice::PickKit(kit));
            }
        }
        if gui::button(ui, "Start", 280.0, gui::NEW_BEST_GOLD, true).clicked() {
            choices.write(MenuChoice::Start);
        }
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            choices.write(MenuChoice::Back);
        }
    });
}

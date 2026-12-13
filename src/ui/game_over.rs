//! The Game Over screen, drawn with egui (ADR 0012) on the Player's camera, which a Run keeps
//! until it is left: Co-op clients see the same screen on their own machine. What its buttons ask
//! for is written as a `MenuChoice` and carried out by `menu::act_on_choice`.

use bevy::ecs::schedule::SystemCondition;
use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

use crate::run::party::Party;
use crate::state::{GameState, RunType};
use crate::storage::records::{LastRun, RunRecord, RunTainted, extra_line, format_date, format_time, rank_line};
use crate::ui::gui::{self, GameUiCamera, GameUiPass};
use crate::ui::hud::with_commas;
use crate::ui::main_menu::{Line, draw_lines, teammate_line};
use crate::ui::menu::{GameOverLines, MenuChoice};

/// What a Tainted Run's Game Over says in place of its Run Record.
pub const NOT_RECORDED_LINE: &str = "Not recorded (developer mode)";

pub struct GameOverPlugin;

impl Plugin for GameOverPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(GameUiPass, show_game_over.run_if(in_state(GameState::GameOver).and_then(resource_exists::<LastRun>)));
    }
}

/// The lines under the rank: the Run Record's numbers, teammates, extras and the Mode's own lines.
/// A Tainted Run has none, since nothing was recorded.
pub fn detail_lines(record: &RunRecord, more: &[String], tainted: bool) -> Vec<Line> {
    if tainted {
        return Vec::new();
    }
    let white = |words: String, size| Line::Text(words, size, gui::TEXT_WHITE);
    let mut lines = vec![
        white(
            format!(
                "Kills {}   Headshots {}   Downs {}",
                with_commas(record.kills.into()),
                with_commas(record.headshots.into()),
                with_commas(record.downs.into()),
            ),
            24.0,
        ),
        white(format!("Points Earned {}   Time {}", with_commas(record.points_earned), format_time(record.survived_secs)), 24.0),
    ];
    if record.players > 1 {
        lines.push(white(format!("Revives {}", with_commas(record.revives.into())), 24.0));
    }
    lines.extend(record.teammates.iter().map(teammate_line));
    lines.extend(record.extras.iter().map(|extra| white(extra_line(extra), 20.0)));
    lines.extend(more.iter().map(|line| Line::Text(line.clone(), 24.0, gui::NEW_BEST_GOLD)));
    lines.push(Line::Text(
        format!("{}  ·  {:?}  ·  {}", record.map_name, record.mode, format_date(record.date)),
        20.0,
        gui::HINT_GREY,
    ));
    lines
}

fn show_game_over(
    last: Res<LastRun>,
    more: Res<GameOverLines>,
    run_type: Res<RunType>,
    tainted: Res<RunTainted>,
    party: Option<Res<Party>>,
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    mut choices: MessageWriter<MenuChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let LastRun { record, rank } = &*last;
    gui::screen(&ctx, "game-over", egui::Order::Middle, gui::DIM_BACKGROUND, |ui| {
        gui::label(ui, "GAME OVER", 80.0, gui::ROUND_RED);
        gui::label(ui, &format!("You reached Round {}", record.round), 40.0, gui::TEXT_WHITE);
        if tainted.0 {
            gui::label(ui, NOT_RECORDED_LINE, 32.0, gui::HINT_GREY);
        } else {
            let colour = if *rank == Some(0) { gui::NEW_BEST_GOLD } else { gui::HINT_GREY };
            gui::label(ui, &rank_line(*rank), 32.0, colour);
        }
        ui.add_space(6.0);
        draw_lines(ui, &detail_lines(record, &more.0, tainted.0));
        ui.add_space(6.0);
        let mut press = |ui: &mut egui::Ui, label: &str, width, choice| {
            if gui::button(ui, label, width, gui::TEXT_WHITE, true).clicked() {
                choices.write(choice);
            }
        };
        if run_type.is_coop() {
            // A joiner who ended the Run at the Win has given up their Seat in the Room.
            if party.as_ref().is_none_or(|party| party.can_go_back()) {
                press(ui, "Back to the room", 320.0, MenuChoice::BackToRoom);
            }
            press(ui, "Leave", 320.0, MenuChoice::MainMenu);
        } else {
            press(ui, "Play Again", 280.0, MenuChoice::PlayAgain);
            press(ui, "Main Menu", 280.0, MenuChoice::MainMenu);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> RunRecord {
        let text = "(map: (id: \"c34a0e6d-d934-452a-a5b5-38cf3ab5f8e9\", creator: \"\"), map_name: \"Greybox\", mode: Classic, \
                    date: 0, round: 3, kills: 1234, headshots: 2, downs: 1, points_earned: 900, survived_secs: 61.0)";
        ron::from_str(text).unwrap()
    }

    fn words(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Text(words, ..) => Some(words.clone()),
                Line::Row(..) => None,
            })
            .collect()
    }

    #[test]
    fn a_run_shows_its_numbers_the_modes_lines_and_where_it_was() {
        let lines = words(&detail_lines(&record(), &["Scrip +5".into()], false));
        assert_eq!(lines[0], "Kills 1,234   Headshots 2   Downs 1");
        assert!(lines[1].starts_with("Points Earned 900   Time "));
        assert!(lines.contains(&"Scrip +5".to_string()));
        assert!(lines.last().unwrap().starts_with("Greybox  ·  Classic  ·  "));
        assert!(!lines.iter().any(|line| line.starts_with("Revives")), "solo has no Revives line");
    }

    #[test]
    fn co_op_runs_show_revives() {
        let mut co_op = record();
        co_op.players = 2;
        assert!(words(&detail_lines(&co_op, &[], false)).iter().any(|line| line.starts_with("Revives")));
    }

    #[test]
    fn a_tainted_run_shows_no_record_lines() {
        assert!(detail_lines(&record(), &["Scrip +5".into()], true).is_empty());
    }
}

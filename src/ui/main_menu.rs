//! The Main Menu's root screen and Records, drawn with egui (ADR 0012). What a button asks for is
//! written as a `MenuChoice`; `menu::act_on_choice` carries it out. The Records page is built as
//! plain `Line`s first, so what it says can be tested without a window.

use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

use crate::players::player::Seat;
use crate::run::gauntlet::heat::condition_name;
use crate::run::mode::Mode;
use crate::maps::map::loaded_maps;
use crate::state::MainMenuScreen;
use crate::storage::map_file::MapHash;
use crate::storage::records::{
    KnownMaps, MapKey, RecordsFile, RunRecord, Teammate, earlier_version, format_date, format_time, lineage_line, map_heading,
    off_types,
};
use crate::ui::gui::{self, GameUiCamera, GameUiPass};
use crate::ui::hud::with_commas;
use crate::ui::menu::{MenuChoice, RecordsPlayers, RecordsTab};

pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(GameUiPass, (show_root.run_if(in_state(MainMenuScreen::Root)), show_records.run_if(in_state(MainMenuScreen::Records))));
    }
}

fn show_root(mut contexts: Query<&mut EguiContext, With<GameUiCamera>>, mut choices: MessageWriter<MenuChoice>) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    gui::screen(&ctx, "main-menu", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "ZOMBIES", 96.0, gui::ROUND_RED);
        ui.add_space(22.0);
        for (label, choice) in [
            ("Play", MenuChoice::Play),
            ("Co-op", MenuChoice::Coop),
            ("Map Editor", MenuChoice::MapEditor),
            ("Records", MenuChoice::Records),
            ("Settings", MenuChoice::Settings),
            ("Quit", MenuChoice::Quit),
        ] {
            if gui::button(ui, label, 280.0, gui::TEXT_WHITE, true).clicked() {
                choices.write(choice);
            }
        }
        ui.add_space(14.0);
        gui::label(ui, &format!("Build {}", crate::net::protocol::BUILD), 20.0, gui::HINT_GREY);
    });
}

/// A line of the Records page.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// Words in a size and colour.
    Text(String, f32, egui::Color32),
    /// Cells of a table row, each in a column of the width given.
    Row(Vec<(String, f32)>, egui::Color32),
}

impl Line {
    fn text(words: impl Into<String>, size: f32, colour: egui::Color32) -> Self {
        Self::Text(words.into(), size, colour)
    }
}

/// The Records table's columns: heading and width. Revives only show in Co-op.
fn record_columns(coop: bool) -> Vec<(&'static str, f32)> {
    let mut columns = vec![("#", 40.0), ("Round", 80.0), ("Time", 100.0), ("Kills", 80.0), ("Headshots", 110.0), ("Downs", 80.0)];
    if coop {
        columns.push(("Revives", 90.0));
    }
    columns.extend([("Points Earned", 150.0), ("Date", 130.0)]);
    columns
}

fn table_row(cells: Vec<String>, widths: &[(&str, f32)], colour: egui::Color32) -> Line {
    Line::Row(cells.into_iter().zip(widths.iter().map(|(_, width)| *width)).collect(), colour)
}

fn record_cells(rank: usize, run: &RunRecord) -> Vec<String> {
    let mut cells = vec![
        (rank + 1).to_string(),
        run.round.to_string(),
        format_time(run.survived_secs),
        with_commas(run.kills.into()),
        with_commas(run.headshots.into()),
        with_commas(run.downs.into()),
    ];
    if run.players > 1 {
        cells.push(with_commas(run.revives.into()));
    }
    cells.extend([with_commas(run.points_earned), format_date(run.date)]);
    cells
}

/// A teammate on a Record, in their Seat's colour. Shared with Game Over.
pub fn teammate_line(mate: &Teammate) -> Line {
    Line::text(
        format!(
            "  {}: Kills {}  Headshots {}  Downs {}  Revives {}  Points Earned {}",
            mate.name,
            with_commas(mate.kills.into()),
            with_commas(mate.headshots.into()),
            with_commas(mate.downs.into()),
            with_commas(mate.revives.into()),
            with_commas(mate.points_earned),
        ),
        16.0,
        gui::colour(Seat(mate.seat).colour()),
    )
}

/// What a Record played on another version of its Map is tagged.
pub const EARLIER_VERSION_TAG: &str = "earlier version";

/// One board's table: the headings, then each Run Record with its teammates and what set it apart.
/// `current` is the hash of the Map as it is on this machine, if it's here.
fn records_table<'a>(lines: &mut Vec<Line>, runs: impl Iterator<Item = &'a RunRecord>, current: Option<MapHash>, columns: &[(&str, f32)]) {
    lines.push(table_row(columns.iter().map(|(heading, _)| heading.to_string()).collect(), columns, gui::HINT_GREY));
    let mut runs = runs.peekable();
    if runs.peek().is_none() {
        lines.push(Line::text("No Records yet.", 20.0, gui::HINT_GREY));
    }
    for (rank, run) in runs.enumerate() {
        lines.push(table_row(record_cells(rank, run), columns, gui::TEXT_WHITE));
        lines.extend(run.teammates.iter().map(teammate_line));
        if run.won {
            let heat = run.heat.map_or(String::new(), |heat| format!(" at Heat {heat}"));
            lines.push(Line::text(format!("Won{heat}"), 16.0, gui::NEW_BEST_GOLD));
        }
        if let Some(heat) = run.heat.filter(|_| !run.won) {
            lines.push(Line::text(format!("Heat {heat}"), 16.0, gui::HINT_GREY));
        }
        if !run.conditions.is_empty() {
            let set: Vec<String> = run.conditions.iter().map(|each| format!("{} {}", condition_name(&each.id), each.count)).collect();
            lines.push(Line::text(format!("Conditions: {}", set.join(", ")), 16.0, gui::HINT_GREY));
        }
        if let Some(kit) = run.kit.as_deref().filter(|kit| *kit != "standard") {
            let mut name = kit.to_string();
            name[..1].make_ascii_uppercase();
            lines.push(Line::text(format!("{name} Kit"), 16.0, gui::HINT_GREY));
        }
        let off = off_types(run);
        if !off.is_empty() {
            let labels: Vec<_> = off.iter().map(|kind| kind.label()).collect();
            lines.push(Line::text(format!("Off: {}", labels.join(", ")), 16.0, gui::HINT_GREY));
        }
        if earlier_version(run, current) {
            lines.push(Line::text(EARLIER_VERSION_TAG, 16.0, gui::HINT_GREY));
        }
    }
}

/// The Records page under the tab buttons: every Shipped Map's board, then each Custom Map with
/// Records on this tab, then Lifetime Stats.
pub fn records_page(file: &RecordsFile, known: &KnownMaps, mode: Mode, players: u8) -> Vec<Line> {
    let columns = record_columns(players > 1);
    let mut lines = Vec::new();
    for &map in loaded_maps() {
        lines.push(Line::text(map.name(), 28.0, gui::TEXT_WHITE));
        let key = MapKey::shipped(map);
        let current = known.get(&key).map(|map| map.hash);
        records_table(&mut lines, file.records.board(&key, mode, players), current, &columns);
    }
    for key in file.records.custom_boards(mode, players) {
        let map = known.get(key);
        let name = map.map(|map| map.name.as_str()).or_else(|| file.records.name_of(key)).unwrap_or_default();
        lines.push(Line::text(map_heading(name, &key.creator), 28.0, gui::TEXT_WHITE));
        if let Some(line) = map.and_then(|map| lineage_line(&map.lineage)) {
            lines.push(Line::text(line, 18.0, gui::HINT_GREY));
        }
        records_table(&mut lines, file.records.board(key, mode, players), map.map(|map| map.hash), &columns);
    }

    let lifetime = &file.lifetime;
    let white = |words: String| Line::text(words, 20.0, gui::TEXT_WHITE);
    lines.push(Line::text("LIFETIME STATS", 28.0, gui::TEXT_WHITE));
    lines.push(white(format!(
        "Runs {}   Kills {}   Headshots {}   Downs {}",
        with_commas(lifetime.runs.into()),
        with_commas(lifetime.kills),
        with_commas(lifetime.headshots),
        with_commas(lifetime.downs),
    )));
    lines.push(white(format!(
        "Points Earned {}   Time Played {}",
        with_commas(lifetime.points_earned),
        format_time(lifetime.time_played_secs),
    )));
    if lifetime.revives > 0 {
        lines.push(white(format!("Revives {}", with_commas(lifetime.revives))));
    }
    if lifetime.elites_killed > 0 {
        lines.push(white(format!("Elites killed {}", with_commas(lifetime.elites_killed))));
    }
    if lifetime.wins > 0 {
        lines.push(white(format!("Wins {}   Highest Heat Won {}", lifetime.wins, lifetime.highest_heat_won)));
    }
    let best: Vec<_> = loaded_maps()
        .iter()
        .map(|&map| match lifetime.best_round(&MapKey::shipped(map), mode, players) {
            Some(round) => format!("{} {round}", map.name()),
            None => format!("{} -", map.name()),
        })
        .collect();
    lines.push(white(format!("Highest Round ({players}P): {}", best.join("   "))));
    lines
}

/// Draws `lines`, a table row's cells in columns.
pub fn draw_lines(ui: &mut egui::Ui, lines: &[Line]) {
    for line in lines {
        match line {
            Line::Text(words, size, colour) => {
                gui::label(ui, words, *size, *colour);
            }
            Line::Row(cells, colour) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (cell, width) in cells {
                        ui.allocate_ui_with_layout(egui::vec2(*width, 26.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            gui::label(ui, cell, 20.0, *colour);
                        });
                    }
                });
            }
        }
    }
}

fn show_records(
    tab: Res<RecordsTab>,
    players: Res<RecordsPlayers>,
    file: Res<RecordsFile>,
    known: Res<KnownMaps>,
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    mut choices: MessageWriter<MenuChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let room = ctx.content_rect().height() * 0.7;
    gui::screen(&ctx, "records", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "RECORDS", 48.0, gui::TEXT_WHITE);
        egui::ScrollArea::vertical().id_salt("records-scroll").max_height(room).show(ui, |ui| {
            ui.horizontal(|ui| {
                for (label, mode) in [("Classic", Mode::Classic), ("Gauntlet", Mode::Gauntlet)] {
                    let colour = if mode == tab.0 { gui::ROUND_RED } else { gui::TEXT_WHITE };
                    if gui::button(ui, label, 200.0, colour, true).clicked() {
                        choices.write(MenuChoice::RecordsTab(mode));
                    }
                }
            });
            ui.horizontal(|ui| {
                for count in 1..=crate::tuning::ROOM_SEATS as u8 {
                    let colour = if count == players.0 { gui::ROUND_RED } else { gui::TEXT_WHITE };
                    let label = format!("{count} Player{}", if count == 1 { "" } else { "s" });
                    if gui::button(ui, &label, 140.0, colour, true).clicked() {
                        choices.write(MenuChoice::RecordsPlayers(count));
                    }
                }
            });
            draw_lines(ui, &records_page(&file, &known, tab.0, players.0));
        });
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            choices.write(MenuChoice::Back);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::map::MapId;
    use crate::storage::map_file::MapFile;
    use crate::storage::map_file::load;
    use crate::storage::map_file::model::LineageEntry;
    use crate::storage::save::tests::TempDir;

    /// A solo Classic Record on `map`.
    fn record(map: MapKey, name: &str, date: u64, hash: Option<MapHash>) -> RunRecord {
        let text = "(map: (id: \"c34a0e6d-d934-452a-a5b5-38cf3ab5f8e9\", creator: \"\"), map_name: \"\", mode: Classic, \
                    date: 0, round: 3, kills: 9, headshots: 2, downs: 1, points_earned: 900, survived_secs: 61.0)";
        RunRecord { map, map_name: name.into(), date, hash, ..ron::from_str(text).unwrap() }
    }

    /// The Records page's words, top to bottom.
    fn page(file: RecordsFile, known: KnownMaps) -> Vec<String> {
        records_page(&file, &known, Mode::Classic, 1)
            .into_iter()
            .filter_map(|line| match line {
                Line::Text(words, ..) => Some(words),
                Line::Row(..) => None,
            })
            .collect()
    }

    #[test]
    fn custom_maps_with_records_follow_the_shipped_ones() {
        let dir = TempDir::new("records-page");
        let mut fork = MapFile::new(uuid::Uuid::from_u128(7), "Ana", "Fort");
        fork.lineage.push(LineageEntry { id: fork.id, creator: "Bo".into(), name: "Keep".into() });
        load::store(&load::player_map_dir(&dir.0, fork.id), &fork).unwrap();
        let gone = MapKey { id: uuid::Uuid::from_u128(8), creator: "Cy".into() };
        let mut file = RecordsFile::default();
        file.add(record(MapKey::of(&fork), "Fort as it was", 20, Some(MapHash::of_bytes(b"old"))));
        file.add(record(gone, "Hut", 10, Some(MapHash::of_bytes(b"hut"))));
        let known = KnownMaps::load(Some(&dir.0), &dir.0.join("no-assets"));

        let lines = page(file, known);
        let at = |wanted: &str| lines.iter().position(|line| line == wanted).unwrap_or_else(|| panic!("{wanted}: {lines:?}"));
        // Every Shipped Map shows, played or not.
        assert!(at("Greybox") < at("Refinery"));
        assert!(at("Refinery") < at("Fort by Ana"));
        assert_eq!(at("from Keep by Bo"), at("Fort by Ana") + 1);
        assert!(at("Fort by Ana") < at("Hut by Cy"), "the newest first");
        let tags: Vec<_> = lines.iter().enumerate().filter(|(_, line)| *line == EARLIER_VERSION_TAG).collect();
        assert_eq!(tags.len(), 1, "only the Map that is here can have moved on: {lines:?}");
        assert!(tags[0].0 < at("Hut by Cy"));
    }

    #[test]
    fn with_no_custom_records_the_page_lists_only_the_shipped_maps() {
        let lines = page(RecordsFile::default(), KnownMaps::default());
        assert_eq!(lines.iter().filter(|line| *line == "No Records yet.").count(), MapId::ALL.len());
        assert!(!lines.iter().any(|line| line.contains(" by ")), "{lines:?}");
    }

    #[test]
    fn revives_only_have_a_column_in_co_op() {
        assert!(!record_columns(false).iter().any(|(heading, _)| *heading == "Revives"));
        assert!(record_columns(true).iter().any(|(heading, _)| *heading == "Revives"));
    }

    #[test]
    fn a_record_row_has_a_cell_for_every_column() {
        let mut run = record(MapKey::shipped(MapId::ALL[0]), "", 0, None);
        assert_eq!(record_cells(0, &run).len(), record_columns(false).len());
        run.players = 2;
        assert_eq!(record_cells(0, &run).len(), record_columns(true).len());
    }
}

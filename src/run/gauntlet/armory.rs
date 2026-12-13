//! The Armory, reached from the Mode screen while Gauntlet is highlighted and never mid-Run: Scrip
//! is spent on Unlocks and Upgrade Track Ranks, and Tracks are switched on or off. A third tab lists
//! the Commendations, and the Unlocks tab ends in the Duo codex. Every purchase or toggle changes
//! `GauntletFile`, which is saved on change. Drawn with egui (ADR 0012); a button writes an
//! `ArmoryChoice`, which `act_on_armory` carries out.

use bevy::prelude::*;
use bevy_egui::{EguiContext, egui};

use super::boon::{BOONS, Rarity, find as find_boon};
use super::commendations::{COMMENDATIONS, Group};
use super::duos::DUOS;
use super::heat::{Condition, scrip_multiplier};
use super::pact::{CRIMSON, PACTS};
use super::progress::{Card, GauntletFile, Refusal, Track};
use crate::state::MainMenuScreen;
use crate::ui::coop::CoopSession;
use crate::ui::gui::{self, GameUiCamera};
use crate::ui::hud::with_commas;
use crate::ui::menu::MenuChoice;

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmoryTab {
    #[default]
    Unlocks,
    Upgrades,
    Commendations,
    Heat,
}

/// The Armory's last refusal, shown under the Scrip balance until the next purchase.
#[derive(Resource, Default)]
pub struct ArmoryNote(String);

/// What an Armory button asks for.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum ArmoryChoice {
    Tab(ArmoryTab),
    Unlock(&'static str),
    BuyRank(Track),
    Toggle(Track),
    Heat(Condition),
}

/// Opening the Armory starts on the Unlocks tab with no note.
pub fn enter_armory(mut tab: ResMut<ArmoryTab>, mut note: ResMut<ArmoryNote>) {
    *tab = ArmoryTab::Unlocks;
    note.0.clear();
}

/// A smaller menu button, so a whole tab fits on screen.
fn small_button(ui: &mut egui::Ui, label: &str, width: f32, colour: egui::Color32) -> bool {
    let words = egui::RichText::new(label).size(20.0).color(colour);
    ui.add(egui::Button::new(words).min_size(egui::vec2(width, 34.0))).clicked()
}

/// A fixed-width cell of text in a row.
fn cell(ui: &mut egui::Ui, value: &str, width: f32, colour: egui::Color32) {
    ui.allocate_ui_with_layout(egui::vec2(width, 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add(egui::Label::new(egui::RichText::new(value).size(20.0).color(colour)).wrap_mode(egui::TextWrapMode::Extend));
    });
}

pub fn show_armory(
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    tab: Res<ArmoryTab>,
    note: Res<ArmoryNote>,
    file: Res<GauntletFile>,
    session: Res<CoopSession>,
    mut choices: MessageWriter<ArmoryChoice>,
    mut menu: MessageWriter<MenuChoice>,
) {
    let Ok(mut context) = contexts.single_mut() else { return };
    let ctx = context.get_mut().clone();
    let tab = *tab;
    gui::screen(&ctx, "armory", egui::Order::Middle, gui::MENU_BACKGROUND, |ui| {
        gui::label(ui, "ARMORY", 56.0, gui::TEXT_WHITE);
        gui::label(
            ui,
            &format!("Scrip {}   (all-time {})", with_commas(file.scrip), with_commas(file.all_time_scrip)),
            28.0,
            gui::NEW_BEST_GOLD,
        );
        gui::label(ui, &note.0, 20.0, gui::ROUND_RED);
        gui::centred_row(ui, "armory-tabs", |ui| {
            for (label, each) in [
                ("Unlocks", ArmoryTab::Unlocks),
                ("Upgrades", ArmoryTab::Upgrades),
                ("Commendations", ArmoryTab::Commendations),
                ("Heat", ArmoryTab::Heat),
            ] {
                let colour = if each == tab { gui::ROUND_RED } else { gui::TEXT_WHITE };
                if gui::button(ui, label, 200.0, colour, true).clicked() {
                    choices.write(ArmoryChoice::Tab(each));
                }
            }
        });
        match tab {
            ArmoryTab::Unlocks => unlocks_tab(ui, &file, &mut choices),
            ArmoryTab::Upgrades => upgrades_tab(ui, &file, &mut choices),
            ArmoryTab::Commendations => commendations_tab(ui, &file),
            ArmoryTab::Heat => heat_tab(ui, &file, heat_lock(&session), &mut choices),
        }
        if gui::button(ui, "Back", 280.0, gui::TEXT_WHITE, true).clicked() {
            menu.write(MenuChoice::Back);
        }
    });
}

/// Three columns of the cards bought with Scrip, Rares, Legendaries and Pacts, each a button
/// showing its price or that it's Unlocked.
fn unlocks_tab(ui: &mut egui::Ui, file: &GauntletFile, choices: &mut MessageWriter<ArmoryChoice>) {
    gui::label(ui, "Every Common, War Bonds, Barbed Wire and Shrapnel are Unlocked from the start.", 18.0, gui::HINT_GREY);
    let rares = BOONS
        .iter()
        .filter(|boon| boon.rarity == Rarity::Rare && !boon.starts_unlocked)
        .map(|boon| (Card::Boon(boon), boon.name, gui::colour(boon.rarity.colour())));
    let legendaries = BOONS
        .iter()
        .filter(|boon| boon.rarity == Rarity::Legendary && !boon.starts_unlocked)
        .map(|boon| (Card::Boon(boon), boon.name, gui::colour(boon.rarity.colour())));
    let pacts = PACTS.iter().map(|pact| (Card::Pact(pact.id()), pact.name(), gui::colour(CRIMSON)));
    let columns: [(&str, Vec<_>); 3] =
        [("RARES", rares.collect()), ("LEGENDARIES", legendaries.collect()), ("PACTS", pacts.collect())];
    gui::centred_row(ui, "armory-unlocks", |ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        for (heading, cards) in columns {
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                gui::label(ui, heading, 22.0, gui::TEXT_WHITE);
                for (card, name, colour) in cards {
                    let label = match card.unlock_price() {
                        _ if file.is_unlocked(card) => format!("{name}  Unlocked"),
                        Some(price) => format!("{name}  {price}"),
                        None => name.to_string(),
                    };
                    let colour = if file.is_unlocked(card) {
                        gui::GREEN
                    } else if card.unlock_price().is_some_and(|price| price > file.scrip) {
                        gui::HINT_GREY
                    } else {
                        colour
                    };
                    if small_button(ui, &label, 320.0, colour) {
                        choices.write(ArmoryChoice::Unlock(card.id()));
                    }
                }
            });
        }
    });
    duo_codex(ui, file);
}

/// Every Duo Boon's recipe, from the start, with a recipe Boon not yet Unlocked greyed out.
fn duo_codex(ui: &mut egui::Ui, file: &GauntletFile) {
    ui.add_space(6.0);
    gui::label(ui, "DUO CODEX", 22.0, gui::TEXT_WHITE);
    let width = ui.available_width().min(1500.0);
    ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            for duo in DUOS {
                let Some(recipe) = duo.duo else { continue };
                let mut job = egui::text::LayoutJob::default();
                let mut span = |words: &str, colour: egui::Color32| {
                    job.append(words, 0.0, egui::TextFormat { font_id: egui::FontId::proportional(16.0), color: colour, ..default() });
                };
                span(duo.name, gui::colour(Rarity::Legendary.colour()));
                for (at, id) in recipe.recipe.iter().enumerate() {
                    let Some(boon) = find_boon(id) else { continue };
                    let colour = if file.is_unlocked(Card::Boon(boon)) { gui::colour(recipe.families[at].colour()) } else { gui::HINT_GREY };
                    let joiner = if at == 0 { "=" } else { "+" };
                    span(&format!(" {joiner} {}", boon.name), colour);
                }
                ui.label(job);
            }
        });
    });
}

/// Each Commendation by group, its reward and whether it's earned, with the Kit a Family one earns.
fn commendations_tab(ui: &mut egui::Ui, file: &GauntletFile) {
    let earned = COMMENDATIONS.iter().filter(|commendation| file.has_commendation(commendation.id)).count();
    gui::label(
        ui,
        &format!(
            "{earned} of {} earned. Each pays its Scrip once, whatever the Heat. A Family one earns that Family's Kit.",
            COMMENDATIONS.len()
        ),
        18.0,
        gui::HINT_GREY,
    );
    gui::centred_row(ui, "armory-commendations", |ui| {
        ui.spacing_mut().item_spacing.x = 28.0;
        for group in Group::ALL {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                gui::label(ui, group.name(), 22.0, gui::TEXT_WHITE);
                for commendation in COMMENDATIONS.iter().filter(|c| c.group == group) {
                    let done = file.has_commendation(commendation.id);
                    let (mark, colour) = if done { ("[x]", gui::GREEN) } else { ("[ ]", gui::HINT_GREY) };
                    gui::label(ui, &format!("{mark} {}  +{}", commendation.name, commendation.scrip), 17.0, colour);
                }
            });
        }
    });
}

/// "●●○" for `degree` of `max` Degrees.
fn pips(degree: u32, max: u32) -> String {
    (1..=max).map(|at| if at <= degree { '●' } else { '○' }).collect()
}

/// Why the Heat tab can't be changed, when this machine is in a Room: the Host's Degrees are the
/// ones every machine plays.
fn heat_lock(session: &CoopSession) -> Option<&'static str> {
    match session {
        CoopSession::Off => None,
        CoopSession::Host(_) => Some("Locked while in a Room: the Room plays your Degrees."),
        CoopSession::Join(_) => Some("Set by the Host"),
    }
}

/// Heat, once a Run is Won: a row per Condition with its Degree pips and what the Degree does.
/// Clicking a row raises its Degree, wrapping back to 0. The header shows the Heat and the Scrip it
/// pays; before the first Win it just says how to unlock it.
fn heat_tab(ui: &mut egui::Ui, file: &GauntletFile, lock: Option<&'static str>, choices: &mut MessageWriter<ArmoryChoice>) {
    if !file.has_won {
        // In a Room the Host's Heat is played whatever this save says; don't promise an unlock here.
        match lock {
            Some(why) => gui::label(ui, why, 24.0, gui::ROUND_RED),
            None => gui::label(ui, "Win a Run to unlock Heat", 24.0, gui::HINT_GREY),
        };
        return;
    }
    let run = file.run_heat();
    gui::label(ui, &format!("Heat {} · Scrip ×{:.1}", run.total(), scrip_multiplier(run.total())), 26.0, gui::NEW_BEST_GOLD);
    gui::label(
        ui,
        lock.unwrap_or("Each Degree is 1 Heat. Click a Condition to raise it; past its top it goes back to 0."),
        18.0,
        if lock.is_some() { gui::ROUND_RED } else { gui::HINT_GREY },
    );
    for condition in Condition::ALL {
        let degree = run.degree(condition);
        gui::centred_row(ui, &format!("armory-heat-{}", condition.name()), |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let colour = if degree > 0 { gui::ROUND_RED } else { gui::TEXT_WHITE };
            if small_button(ui, condition.name(), 220.0, colour) {
                choices.write(ArmoryChoice::Heat(condition));
            }
            cell(ui, &pips(degree, condition.max_degree()), 90.0, colour);
            cell(ui, &condition.effect(degree), 560.0, if degree > 0 { gui::TEXT_WHITE } else { gui::HINT_GREY });
        });
    }
}

/// A row per Upgrade Track: its Ranks, its effect now and after the next Rank, the next Rank's
/// price, and its free on/off toggle.
fn upgrades_tab(ui: &mut egui::Ui, file: &GauntletFile, choices: &mut MessageWriter<ArmoryChoice>) {
    gui::label(
        ui,
        &format!("Ranks switched on apply to every Gauntlet Run: {} of {} active.", file.active_ranks(), Track::total_ranks()),
        18.0,
        gui::HINT_GREY,
    );
    for track in Track::ALL {
        let ranks = file.ranks(track);
        let on = file.is_on(track);
        gui::centred_row(ui, &format!("armory-track-{}", track.name()), |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let colour = if on { gui::TEXT_WHITE } else { gui::HINT_GREY };
            cell(ui, track.name(), 220.0, colour);
            cell(ui, &format!("Rank {ranks}/{}", track.max_ranks()), 110.0, colour);
            let effect = match track.rank_price(ranks) {
                Some(_) => format!("{} -> {}", track.effect(ranks), track.effect(ranks + 1)),
                None => track.effect(ranks),
            };
            cell(ui, &effect, 220.0, colour);
            match track.rank_price(ranks) {
                Some(price) => {
                    let colour = if price > file.scrip { gui::HINT_GREY } else { gui::NEW_BEST_GOLD };
                    if small_button(ui, &format!("Buy {price}"), 150.0, colour) {
                        choices.write(ArmoryChoice::BuyRank(track));
                    }
                }
                None => cell(ui, "Maxed", 150.0, gui::GREEN),
            }
            let (label, colour) = if on { ("On", gui::GREEN) } else { ("Off", gui::ROUND_RED) };
            if small_button(ui, label, 90.0, colour) {
                choices.write(ArmoryChoice::Toggle(track));
            }
        });
    }
}

/// The Armory's line for a refused purchase.
fn refusal_line(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::TooPoor => "Not enough Scrip.",
        Refusal::AlreadyUnlocked => "Already Unlocked.",
        Refusal::TrackFull => "Every Rank is bought.",
        Refusal::Unknown => "Can't be Unlocked.",
        Refusal::HeatLocked => "Win a Run to unlock Heat.",
    }
}

/// What an Armory button does. A refused purchase changes nothing but the note.
pub fn act_on_armory(
    mut choices: MessageReader<ArmoryChoice>,
    mut tab: ResMut<ArmoryTab>,
    mut note: ResMut<ArmoryNote>,
    mut file: ResMut<GauntletFile>,
    session: Res<CoopSession>,
) {
    for &action in choices.read() {
        let mut next = file.clone();
        let result = match action {
            ArmoryChoice::Tab(picked) => {
                *tab = picked;
                note.0.clear();
                continue;
            }
            ArmoryChoice::Unlock(id) => next.unlock(id),
            ArmoryChoice::BuyRank(track) => next.buy_rank(track),
            ArmoryChoice::Toggle(track) => {
                next.toggle(track);
                Ok(())
            }
            ArmoryChoice::Heat(condition) => {
                if let Some(why) = heat_lock(&session) {
                    note.0 = why.to_string();
                    continue;
                }
                next.cycle_heat(condition)
            }
        };
        match result {
            Ok(()) => {
                *file = next;
                note.0.clear();
            }
            Err(refusal) => note.0 = refusal_line(refusal).to_string(),
        }
    }
}

pub struct ArmoryPlugin;

impl Plugin for ArmoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ArmoryTab>()
            .init_resource::<ArmoryNote>()
            .add_message::<ArmoryChoice>()
            .add_systems(OnEnter(MainMenuScreen::Armory), enter_armory)
            .add_systems(Update, act_on_armory)
            .add_systems(crate::ui::gui::GameUiPass, show_armory.run_if(in_state(MainMenuScreen::Armory)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::link::Hub;
    use crate::net::protocol::Unlocks;
    use crate::net::room::{Hosting, Room};
    use crate::run::mode::Mode;

    fn app(session: CoopSession, file: GauntletFile) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(session)
            .insert_resource(file)
            .init_resource::<ArmoryTab>()
            .init_resource::<ArmoryNote>()
            .add_message::<ArmoryChoice>()
            .add_systems(Update, act_on_armory);
        app
    }

    fn choose(app: &mut App, choice: ArmoryChoice) {
        app.world_mut().write_message(choice);
        app.update();
    }

    #[test]
    fn a_tab_is_picked_and_clears_the_note() {
        let mut app = app(CoopSession::Off, GauntletFile::default());
        app.world_mut().resource_mut::<ArmoryNote>().0 = "Not enough Scrip.".into();
        choose(&mut app, ArmoryChoice::Tab(ArmoryTab::Upgrades));
        assert_eq!(*app.world().resource::<ArmoryTab>(), ArmoryTab::Upgrades);
        assert!(app.world().resource::<ArmoryNote>().0.is_empty());
    }

    #[test]
    fn a_refused_purchase_changes_only_the_note() {
        let mut app = app(CoopSession::Off, GauntletFile::default());
        let before = app.world().resource::<GauntletFile>().clone();
        choose(&mut app, ArmoryChoice::BuyRank(Track::ALL[0]));
        assert_eq!(*app.world().resource::<GauntletFile>(), before);
        assert_eq!(app.world().resource::<ArmoryNote>().0, "Not enough Scrip.");
    }

    #[test]
    fn a_host_in_a_room_cannot_change_heat() {
        let hub = Hub::new(1, 0.0);
        let room = Room::new("Host", Unlocks::default(), Mode::Gauntlet);
        let session = CoopSession::Host(Box::new(Hosting::new(Box::new(hub.host()), room)));
        let mut app = app(session, GauntletFile { has_won: true, ..default() });
        choose(&mut app, ArmoryChoice::Heat(Condition::Inflation));
        assert_eq!(app.world().resource::<GauntletFile>().run_heat(), GauntletFile { has_won: true, ..default() }.run_heat());
        assert!(app.world().resource::<ArmoryNote>().0.starts_with("Locked while in a Room"));
    }

    #[test]
    fn pips_fill_to_the_degree() {
        assert_eq!(pips(2, 3), "●●○");
    }
}

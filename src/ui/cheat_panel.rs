//! The Cheat Panel: the floating panel of Cheat buttons that the backtick key opens and closes
//! (ADR 0010), drawn with egui (ADR 0012). It shows nothing in a normal Run. Open, it frees the
//! cursor and stops the Player's input like a menu (`PanelOpen`), while the world runs on. Under
//! Host only a client's panel has every button disabled and says so; under Off the key does
//! nothing.
//!
//! The Host's Developer mode choice for a Co-op Run in progress is a row of the Pause menu
//! (`DevModeButton`), since under Off there is no panel to put it in.

use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use bevy::window::{CursorGrabMode, CursorOptions};
use bevy_egui::{EguiContext, egui};

use crate::authority::Authority;
use crate::players::player::LocalPlayer;
use crate::run::dev::{Cheat, CheatRequest, Cheats, DevAccess, DevMode, GrantKind, SetDevMode};
use crate::run::mode::Mode;
use crate::ui::hud::overlay::{Overlay, Overlays};
use crate::state::{Choosing, GameState, PanelOpen, Pause};
use crate::ui::gui::{self, GameUiCamera, GameUiPass};
use crate::ui::menu::button;

/// Whether the panel is on screen. It draws in `GameUiPass` while this is set.
#[derive(Resource, Default)]
struct PanelShown(bool);

/// The tab the panel shows: the general Cheats (`None`) or one kind of grant. Kept while the panel
/// is closed.
#[derive(Resource, Default)]
struct PanelTab(Option<GrantKind>);

const TAB_WIDTH: f32 = 126.0;
const GRANT_WIDTH: f32 = 200.0;
const GRANT_COLUMNS: usize = 3;
const TAB_COLUMNS: usize = 4;
const SPAWN_COLUMNS: usize = 3;
const GRID_GAP: f32 = 6.0;

/// The panel's Elite tick: the Spawn buttons ask for an Elite while it is on. Gauntlet's.
#[derive(Resource, Default)]
struct SpawnElite(bool);

/// The Pause menu's button for the Host to change Developer mode during a Co-op Run.
#[derive(Component)]
pub struct DevModeButton;

/// The Pause menu's Developer mode row for the Host.
pub fn dev_mode_button(menu: &mut ChildSpawnerCommands, access: DevMode) {
    button(menu, &dev_mode_label(access), DevModeButton, 320.0);
}

fn dev_mode_label(access: DevMode) -> String {
    format!("Developer mode: {}", access.label())
}

pub struct CheatPanelPlugin;

impl Plugin for CheatPanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpawnElite>()
            .init_resource::<PanelTab>()
            .init_resource::<PanelShown>()
            .add_observer(press_dev_mode)
            .add_systems(Update, (toggle_panel, sync_panel).chain().run_if(in_state(GameState::Playing)))
            .add_systems(OnExit(GameState::Playing), |mut shown: ResMut<PanelShown>| shown.0 = false)
            .add_systems(GameUiPass, show_panel.run_if(in_state(GameState::Playing)))
            .add_systems(Update, refresh_dev_mode_label.run_if(resource_changed::<DevAccess>));
    }
}

/// Backtick opens or closes the panel, unless Developer mode is Off. It opens only over a running
/// world with nothing else open.
fn toggle_panel(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    access: Res<DevAccess>,
    pause: Res<State<Pause>>,
    local: Query<(Entity, Has<PanelOpen>, Has<Choosing>), With<LocalPlayer>>,
) {
    if !keys.just_pressed(KeyCode::Backquote) || access.0 == DevMode::Off {
        return;
    }
    let Ok((player, open, choosing)) = local.single() else { return };
    if open {
        commands.entity(player).remove::<PanelOpen>();
    } else if *pause.get() == Pause::Running && !choosing {
        commands.entity(player).insert(PanelOpen);
    }
}

/// Whether the panel should be on screen: opened, allowed, and nothing else has the screen.
fn panel_wanted(open: bool, access: DevMode, running: bool, choosing: bool) -> bool {
    open && access != DevMode::Off && running && !choosing
}

/// Keeps the panel as `PanelOpen` and Developer mode say: shown when it opens, and gone when it
/// closes, when the setting goes Off, or when anything else takes the screen. The pointer is free
/// while it shows.
fn sync_panel(
    mut commands: Commands,
    access: Res<DevAccess>,
    pause: Res<State<Pause>>,
    mut shown: ResMut<PanelShown>,
    local: Query<(Entity, Has<PanelOpen>, Has<Choosing>), With<LocalPlayer>>,
    mut cursor: Query<&mut CursorOptions>,
) {
    let Ok((player, open, choosing)) = local.single() else { return };
    let running = *pause.get() == Pause::Running;
    let want = panel_wanted(open, access.0, running, choosing);
    if open && !want {
        commands.entity(player).remove::<PanelOpen>();
    }
    if want == shown.0 {
        return;
    }
    shown.0 = want;
    if want {
        set_cursor(&mut cursor, true);
    } else if running && !choosing {
        // Back to the game, unless Pause or an Offer has the pointer.
        set_cursor(&mut cursor, false);
    }
}

fn set_cursor(cursor: &mut Query<&mut CursorOptions>, free: bool) {
    for mut cursor in cursor {
        cursor.visible = free;
        cursor.grab_mode = if free { CursorGrabMode::None } else { CursorGrabMode::Locked };
    }
}

/// A Cheat button's words: a toggle says whether it is on.
fn cheat_label(cheat: Cheat, cheats: Option<&Cheats>) -> String {
    if cheat.is_toggle() {
        let on = cheats.is_some_and(|cheats| cheats.on(cheat));
        format!("{}: {}", cheat.label(), if on { "ON" } else { "OFF" })
    } else {
        cheat.label().to_string()
    }
}

/// Draws the open panel at the top right, and asks for what its buttons are pressed for.
fn show_panel(
    shown: Res<PanelShown>,
    access: Res<DevAccess>,
    authority: Res<State<Authority>>,
    mode: Option<Res<Mode>>,
    mut tab: ResMut<PanelTab>,
    mut elite: ResMut<SpawnElite>,
    mut overlays: ResMut<Overlays>,
    mut next_pulse: Local<usize>,
    local: Query<(Entity, Option<&Cheats>), With<LocalPlayer>>,
    mut contexts: Query<&mut EguiContext, With<GameUiCamera>>,
    mut requests: MessageWriter<CheatRequest>,
) {
    if !shown.0 {
        return;
    }
    let (Ok((player, cheats)), Ok(mut context)) = (local.single(), contexts.single_mut()) else { return };
    let ctx = context.get_mut().clone();
    let host = *authority.get() == Authority::Host;
    let allowed = access.0.allows(host);
    let gauntlet = mode.is_some_and(|mode| *mode == Mode::Gauntlet);
    let rules = if gauntlet { Mode::Gauntlet } else { Mode::Classic };
    let mut asked = Vec::new();
    let screen = ctx.content_rect();
    egui::Area::new(egui::Id::new("cheat-panel"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-24.0, screen.height() * 0.02))
        .order(egui::Order::Foreground)
        .show(&ctx, |ui| {
            egui::Frame::new().fill(gui::PANEL_FILL).inner_margin(16.0).show(ui, |ui| {
                // Never taller than the window: it scrolls instead, and keeps its place when a
                // toggle changes.
                egui::ScrollArea::vertical().id_salt("cheat-panel-scroll").max_height(screen.height() * 0.96 - 32.0).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        gui::label(ui, "CHEAT PANEL", 28.0, gui::TEXT_WHITE);
                        if !allowed {
                            gui::label(ui, "Host only", 22.0, gui::ROUND_RED);
                        }
                        let named = std::iter::once((None, "Cheats")).chain(GrantKind::ALL.into_iter().map(|kind| (Some(kind), kind.label())));
                        grid(ui, "cheat-panel-tabs", TAB_COLUMNS, named, |ui, (kind, label)| {
                            let colour = if kind == tab.0 { gui::ROUND_RED } else { gui::TEXT_WHITE };
                            if gui::button(ui, label, TAB_WIDTH, colour, true).clicked() {
                                tab.0 = kind;
                            }
                        });
                        match tab.0 {
                            None => {
                                for cheat in Cheat::ALL.into_iter().chain(Cheat::TIME).chain(Cheat::WORLD) {
                                    if gui::button(ui, &cheat_label(cheat, cheats), 260.0, gui::TEXT_WHITE, allowed).clicked() {
                                        asked.push(cheat);
                                    }
                                }
                                gui::label(ui, "Spawn ahead", 22.0, gui::TEXT_WHITE);
                                grid(ui, "cheat-panel-spawns", SPAWN_COLUMNS, Cheat::spawns(), |ui, cheat| {
                                    let enabled = allowed && spawn_here(cheat, gauntlet);
                                    if gui::button(ui, cheat.label(), TAB_WIDTH, gui::TEXT_WHITE, enabled).clicked() {
                                        asked.push(cheat);
                                    }
                                });
                                let label = if elite.0 { "Elite: on" } else { "Elite: off" };
                                if gui::button(ui, label, 260.0, gui::TEXT_WHITE, allowed && gauntlet).clicked() {
                                    elite.0 = !elite.0;
                                }
                            }
                            Some(kind) => {
                                grid(ui, "cheat-panel-grants", GRANT_COLUMNS, kind.cheats(), |ui, cheat| {
                                    let enabled = allowed && cheat.available(rules);
                                    if gui::button(ui, cheat.label(), GRANT_WIDTH, gui::TEXT_WHITE, enabled).clicked() {
                                        asked.push(cheat);
                                    }
                                });
                                // Only this machine's HUD sees it, and it changes nothing in the Run,
                                // so it asks for nothing and taints nothing.
                                if kind == GrantKind::Debug && gui::button(ui, "Pulse next overlay (local)", 320.0, gui::TEXT_WHITE, true).clicked() {
                                    const TRIED: [Overlay; 3] = [Overlay::Shellshock, Overlay::NapalmHeat, Overlay::TeleporterDaze];
                                    overlays.pulse(TRIED[*next_pulse % TRIED.len()], 1.0, 4.0);
                                    *next_pulse += 1;
                                }
                                if matches!(kind, GrantKind::Boons | GrantKind::Pacts) && !gauntlet {
                                    gui::label(ui, "Gauntlet only", 22.0, gui::ROUND_RED);
                                }
                            }
                        }
                        gui::label(ui, "` to close", 18.0, gui::HINT_GREY);
                    });
                });
            });
        });
    // The `LocalPlayer` asks; the Host judges it (solo, this machine is the Host).
    for mut cheat in asked {
        if let Cheat::Spawn(spawn) = &mut cheat {
            spawn.elite = elite.0;
        }
        requests.write(CheatRequest { player, cheat });
    }
}

/// Lays `items` out `columns` to a row.
fn grid<T>(ui: &mut egui::Ui, id: &str, columns: usize, items: impl IntoIterator<Item = T>, mut cell: impl FnMut(&mut egui::Ui, T)) {
    egui::Grid::new(id).spacing(egui::vec2(GRID_GAP, GRID_GAP)).show(ui, |ui| {
        for (index, item) in items.into_iter().enumerate() {
            cell(ui, item);
            if index % columns == columns - 1 {
                ui.end_row();
            }
        }
    });
}

/// Whether a Spawn Cheat can be asked for in this Run: the Bosses are Gauntlet's.
fn spawn_here(cheat: Cheat, gauntlet: bool) -> bool {
    gauntlet || !matches!(cheat, Cheat::Spawn(spawn) if spawn.kind.gauntlet_only())
}

/// The Host pressed the Pause menu's Developer mode row: on to the next setting.
fn press_dev_mode(
    activate: On<Activate>,
    buttons: Query<(), With<DevModeButton>>,
    access: Res<DevAccess>,
    mut sets: MessageWriter<SetDevMode>,
) {
    if buttons.contains(activate.entity) {
        sets.write(SetDevMode(access.0.next()));
    }
}

/// The Pause menu's Developer mode row shows the setting as it now is.
fn refresh_dev_mode_label(
    access: Res<DevAccess>,
    rows: Query<&Children, With<DevModeButton>>,
    mut texts: Query<&mut Text>,
) {
    for children in &rows {
        for &child in children {
            if let Ok(mut text) = texts.get_mut(child) {
                text.0 = dev_mode_label(access.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_shows_only_when_opened_allowed_and_nothing_else_has_the_screen() {
        assert!(panel_wanted(true, DevMode::On, true, false));
        assert!(panel_wanted(true, DevMode::HostOnly, true, false));
        assert!(!panel_wanted(false, DevMode::On, true, false));
        assert!(!panel_wanted(true, DevMode::Off, true, false));
        assert!(!panel_wanted(true, DevMode::On, false, false), "Pause takes the screen");
        assert!(!panel_wanted(true, DevMode::On, true, true), "an Offer takes the screen");
    }

    #[test]
    fn the_bosses_spawn_only_in_gauntlet() {
        let bosses: Vec<_> = Cheat::spawns().filter(|cheat| matches!(cheat, Cheat::Spawn(spawn) if spawn.kind.gauntlet_only())).collect();
        assert!(!bosses.is_empty());
        for boss in bosses {
            assert!(!spawn_here(boss, false));
            assert!(spawn_here(boss, true));
        }
        assert!(Cheat::spawns().any(|cheat| spawn_here(cheat, false)));
    }
}

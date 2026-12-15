//! The game's own egui screens (ADR 0012): where they draw, how they look, and the widgets they
//! share. The Map Editor has the primary egui context on its own camera; the game's screens have a
//! second one, on the Player's camera, run in `GameUiPass`. A screen is a system added to that
//! schedule that draws while its state says so, the way `ui::cheat_panel` does.
//!
//! Screens still in Bevy UI draw under egui, and a click on an egui window stops there.

use bevy::ecs::schedule::ScheduleLabel;
use bevy::prelude::*;
use bevy_egui::{EguiContext, EguiGlobalSettings, EguiPlugin, EguiSchedule, egui};

use crate::players::player::PlayerCamera;

/// The schedule the game's egui screens are drawn in, once a frame, with the game's context.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub struct GameUiPass;

/// The camera the game's egui screens draw on. Only one may have it at a time: egui runs one
/// context per schedule.
#[derive(Component)]
pub struct GameUiCamera;

pub const TEXT_WHITE: egui::Color32 = egui::Color32::WHITE;
pub const HINT_GREY: egui::Color32 = egui::Color32::from_rgb(179, 179, 179);
/// `hud::ROUND_RED`.
pub const ROUND_RED: egui::Color32 = egui::Color32::from_rgb(179, 13, 5);
/// A panel over the running world, as the Bevy UI panels' `srgba(0, 0, 0, 0.8)`.
pub const PANEL_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0, 0, 0, 204);
/// The menu buttons' idle, hovered and pressed fills (`menu::BUTTON_*`).
pub const BUTTON_IDLE: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(38, 38, 38, 230);
pub const BUTTON_HOVER: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(77, 20, 15, 242);
const BUTTON_PRESSED: egui::Color32 = egui::Color32::from_rgb(128, 26, 15);
/// `menu::NEW_BEST_GOLD`.
pub const NEW_BEST_GOLD: egui::Color32 = egui::Color32::from_rgb(255, 217, 51);
/// The Main Menu's opaque backdrop (`menu::MENU_BACKGROUND`).
pub const MENU_BACKGROUND: egui::Color32 = egui::Color32::from_rgb(5, 5, 10);
/// What Game Over dims the world with.
pub const DIM_BACKGROUND: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(0, 0, 0, 153);
/// Unlocked and Ready (`READY_GREEN`, `UNLOCKED_GREEN`).
pub const GREEN: egui::Color32 = egui::Color32::from_rgb(115, 230, 115);
pub const BUTTON_HEIGHT: f32 = 48.0;

pub struct GuiPlugin;

impl Plugin for GuiPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin::default());
        }
        // Contexts go only where the game puts them: the Editor's camera and `GameUiCamera`.
        app.world_mut().resource_mut::<EguiGlobalSettings>().auto_create_primary_context = false;
        app.add_plugins(crate::ui::nav::NavPlugin);
        app.add_observer(on_player_camera).add_observer(style_new_context);
    }
}

/// The Player's camera carries the game's screens through a Run. There's one per machine, Co-op
/// clients included, so every Player's screens draw on their own.
fn on_player_camera(add: On<Add<PlayerCamera>>, mut commands: Commands) {
    commands.entity(add.entity).insert((GameUiCamera, EguiSchedule::new(GameUiPass)));
}

/// A new game context gets the game's look before its first frame.
fn style_new_context(add: On<Add<GameUiCamera>>, mut contexts: Query<&mut EguiContext>) {
    if let Ok(mut context) = contexts.get_mut(add.entity) {
        apply_style(context.get_mut());
    }
}

/// The game's look in egui: dark, with the menus' button fills and sizes, white words, red where
/// a button is hovered or held.
pub fn apply_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily, FontId, TextStyle};
        style.text_styles = [
            (TextStyle::Small, FontId::new(18.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(22.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(22.0, FontFamily::Proportional)),
            (TextStyle::Heading, FontId::new(28.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(20.0, FontFamily::Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(6.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 6.0);
        let visuals = &mut style.visuals;
        visuals.override_text_color = None;
        visuals.window_fill = PANEL_FILL;
        visuals.panel_fill = PANEL_FILL;
        let widgets = &mut visuals.widgets;
        for (look, fill) in [
            (&mut widgets.inactive, BUTTON_IDLE),
            (&mut widgets.hovered, BUTTON_HOVER),
            (&mut widgets.active, BUTTON_PRESSED),
        ] {
            look.weak_bg_fill = fill;
            look.bg_fill = fill;
            look.bg_stroke = egui::Stroke::NONE;
            look.corner_radius = egui::CornerRadius::ZERO;
            look.expansion = 0.0;
            look.fg_stroke.color = TEXT_WHITE;
        }
        widgets.noninteractive.fg_stroke.color = TEXT_WHITE;
        // The widget keyboard or gamepad focus is on gets a gold ring, so it shows without a
        // pointer; the hover red still marks the pointer.
        visuals.selection.stroke = egui::Stroke::new(3.0, NEW_BEST_GOLD);
    });
}

/// A menu button at least `width` wide in the menus' look, with its words in `colour`. Greyed and
/// deaf when `enabled` is false.
pub fn button(ui: &mut egui::Ui, label: &str, width: f32, colour: egui::Color32, enabled: bool) -> egui::Response {
    let words = egui::RichText::new(label).color(if enabled { colour } else { egui::Color32::from_gray(102) });
    ui.add_enabled(enabled, egui::Button::new(words).min_size(egui::vec2(width, BUTTON_HEIGHT)))
}

/// A full-window screen: `fill` over the whole window, which also stops clicks reaching what is
/// under it, with the widgets `add` puts in it centred, across and down. `order` says which layer
/// it is on: a screen opened over another takes a higher one.
pub fn screen(ctx: &egui::Context, id: &str, order: egui::Order, fill: egui::Color32, add: impl FnOnce(&mut egui::Ui)) {
    let window = ctx.content_rect();
    // How tall the widgets were last frame, to centre them down the window.
    let remembered = egui::Id::new((id, "height"));
    let height = ctx.data(|data| data.get_temp::<f32>(remembered)).unwrap_or(0.0);
    egui::Area::new(egui::Id::new(id)).order(order).fixed_pos(window.min).show(ctx, |ui| {
        let (backdrop, _) = ui.allocate_exact_size(window.size(), egui::Sense::click());
        ui.painter().rect_filled(backdrop, 0.0, fill);
        ui.scope_builder(egui::UiBuilder::new().max_rect(window).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
            ui.add_space(((window.height() - height) / 2.0).max(0.0));
            let top = ui.cursor().min.y;
            add(ui);
            let used = ui.cursor().min.y - top;
            ctx.data_mut(|data| data.insert_temp(remembered, used));
        });
    });
}

/// A row of widgets side by side, centred across. How wide the row was is remembered from the
/// last frame, so it settles in one frame.
pub fn centred_row(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    let remembered = egui::Id::new((id, "width"));
    let width = ui.ctx().data(|data| data.get_temp::<f32>(remembered)).unwrap_or(0.0);
    let lead = ((ui.available_width() - width) / 2.0).max(0.0);
    let row = ui.horizontal_top(|ui| {
        ui.add_space(lead);
        add(ui);
    });
    ui.ctx().data_mut(|data| data.insert_temp(remembered, row.response.rect.width() - lead));
}

/// A Bevy colour as egui's.
pub fn colour(colour: Color) -> egui::Color32 {
    let [red, green, blue, alpha] = colour.to_srgba().to_u8_array();
    egui::Color32::from_rgba_unmultiplied(red, green, blue, alpha)
}

/// A line of words in the HUD's look.
pub fn label(ui: &mut egui::Ui, words: &str, size: f32, colour: egui::Color32) -> egui::Response {
    ui.label(egui::RichText::new(words).size(size).color(colour))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_camera_carries_the_games_screens() {
        let mut app = App::new();
        app.add_plugins(crate::ui::nav::NavPlugin);
        app.add_observer(on_player_camera);
        let camera = app.world_mut().spawn(PlayerCamera).id();
        app.update();
        let camera = app.world().entity(camera);
        assert!(camera.contains::<GameUiCamera>());
        assert_eq!(camera.get::<EguiSchedule>().map(|schedule| schedule.0), Some(GameUiPass.intern()));
        assert!(camera.contains::<EguiContext>());
    }

    #[test]
    fn the_style_keeps_the_menus_fills() {
        let ctx = egui::Context::default();
        apply_style(&ctx);
        let style = ctx.global_style();
        assert_eq!(style.visuals.widgets.inactive.weak_bg_fill, BUTTON_IDLE);
        assert_eq!(style.visuals.widgets.hovered.weak_bg_fill, BUTTON_HOVER);
        assert_eq!(style.visuals.widgets.active.weak_bg_fill, BUTTON_PRESSED);
        assert_eq!(style.text_styles[&egui::TextStyle::Heading].size, 28.0);
    }
}

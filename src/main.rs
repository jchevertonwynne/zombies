// Bevy systems routinely take many params and complex query types.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod audio;
mod authority;
mod bench;
mod debug;
mod economy;
mod editor;
mod enemies;
mod layers;
mod maps;
mod modifier;
mod net;
mod players;
#[cfg(test)]
mod provenance;
mod run;
mod smoke;
mod state;
mod storage;
mod tour;
mod tuning;
mod ui;
mod weapons;

use avian3d::prelude::*;
use bevy::prelude::*;

fn main() -> AppExit {
    let mut app = App::new();
    // A Map's own models, textures and sounds (`map://`), before the asset plugin is built.
    maps::custom_assets::register_source(&mut app);
    let plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Zombies".into(),
            // The web build draws into the page's canvas, sized to it (see `web/index.html`).
            #[cfg(target_arch = "wasm32")]
            canvas: Some("#zombies".into()),
            #[cfg(target_arch = "wasm32")]
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    });
    // The web build fetches each asset over HTTP, and there are no `.meta` files to ask for first.
    #[cfg(target_arch = "wasm32")]
    let plugins = plugins.set(bevy::asset::AssetPlugin {
        meta_check: bevy::asset::AssetMetaCheck::Never,
        ..default()
    });
    app
        .add_plugins((
            plugins,
            PhysicsPlugins::default(),
        ))
        .add_plugins((
            state::StatePlugin,
            authority::AuthorityPlugin,
            run::leave_run::LeaveRunPlugin,
            run::party::PartyPlugin,
            run::dev::DevPlugin,
            ui::gui::GuiPlugin,
            ui::cheat_panel::CheatPanelPlugin,
            storage::settings::SettingsPlugin,
            ui::menu::MenuPlugin,
            ui::main_menu::MainMenuPlugin,
            ui::mode_screen::ModeScreenPlugin,
            ui::game_over::GameOverPlugin,
            ui::pause::PausePlugin,
            ui::settings::SettingsPlugin,
            ui::coop::CoopPlugin,
        ))
        // The Map and everything played on it.
        .add_plugins((
            maps::map::MapPlugin,
            maps::zone::ZonePlugin,
            enemies::nav::NavPlugin,
            maps::barrier::BarrierPlugin,
            maps::door::DoorPlugin,
            economy::buy::BuyPlugin,
            players::player::PlayerPlugin,
            weapons::weapon::WeaponPlugin,
            weapons::attachment::AttachmentPlugin,
            // Buying and carrying beyond the starting Weapon.
            (
                weapons::wall_weapon::WallWeaponPlugin,
                weapons::mystery_box::MysteryBoxPlugin,
                weapons::equipment::EquipmentPlugin,
                weapons::explosive::ExplosivePlugin,
                weapons::wonder::WonderPlugin,
            ),
            (
                enemies::zombie::ZombiePlugin,
                enemies::zombie::skin::SkinPlugin,
                enemies::hellhound::HellhoundPlugin,
                enemies::nova::NovaPlugin,
                enemies::special::SpecialPlugin,
                enemies::sapper::SapperPlugin,
                enemies::request::RequestPlugin,
                players::shellshock::ShellshockPlugin,
            ),
            run::round::RoundPlugin,
            economy::points::PointsPlugin,
            run::stats::StatsPlugin,
            storage::records::RecordsPlugin,
        ))
        // How the Run looks and sounds, and the debug keys.
        .add_plugins((
            ui::hud::HudPlugin,
            players::sway::SwayPlugin,
            weapons::muzzle::MuzzlePlugin,
            audio::AudioPlugin,
            debug::DebugPlugin,
        ))
        .add_plugins((
            maps::power::PowerPlugin,
            maps::zipline::ZiplinePlugin,
            maps::water::WaterPlugin,
            economy::perk::PerkPlugin,
            players::last_stand::LastStandPlugin,
            players::out_of_bounds::OutOfBoundsPlugin,
            players::revive::RevivePlugin,
            players::respawn::RespawnPlugin,
            weapons::pack_a_punch::PackAPunchPlugin,
            weapons::burn::BurnPlugin,
            maps::trap::TrapPlugin,
            maps::fire::FirePlugin,
            maps::teleporter::TeleporterPlugin,
            weapons::ammo_mod::AmmoModPlugin,
            economy::power_up::PowerUpPlugin,
        ))
        // Gauntlet, layered on top of everything above.
        .add_plugins(run::gauntlet::GauntletPlugin)
        .add_plugins(players::teammate::TeammatePlugin)
        .add_plugins(maps::generator::GeneratorPlugin)
        .add_plugins(maps::script::MapScriptPlugin)
        .add_plugins(maps::shifting::ShiftingPlugin)
        .add_plugins(maps::surge::SurgePlugin)
        .add_plugins(maps::darkness::DarknessPlugin)
        .add_plugins(maps::map::textures::TexturesPlugin)
        .add_plugins(weapons::gun_model::WeaponAtlasPlugin)
        .add_plugins(maps::machine_look::MachineLookPlugin)
        .add_plugins(maps::stacks_look::StacksLookPlugin)
        .add_plugins(maps::fire_look::FireLookPlugin)
        .add_plugins(maps::look::LookPlugin);
    app.add_plugins((editor::EditorPlugin, ui::maps::MapMenusPlugin));
    if let Some(bench) = bench::Bench::from_env() {
        app.add_plugins(bench::BenchPlugin(bench));
    }
    if let Some(tour) = tour::Tour::from_env() {
        app.add_plugins(tour::TourPlugin(tour));
    }
    if let Some(smoke) = smoke::SmokePlugin::from_env() {
        app.add_plugins(smoke);
    }
    app.run()
}

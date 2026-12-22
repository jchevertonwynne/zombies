//! The screenshot tour, for approving a Map's look: `ZOMBIES_TOUR=<map>` (`greybox`, `quarry`, `village`, `dam`, `cove`, `polder`, `sanatorium`, `archive` or `refinery`) skips the menu, stands the Player at each of the Map's views in turn with no Zombies about,
//! saves a 1920×1080 shot of the game window for each into `ZOMBIES_TOUR_OUT` (default `tour/`),
//! and quits. The route views look from Zone to Zone through the Doors, which are hidden for them.
//! `ZOMBIES_TOUR_TIDE=low|rising|high|falling` holds the Polder's Tide at that phase.
//! The Dam's tour Holds every Generator, so its Zones are lit to judge, unless `ZOMBIES_TOUR_POWER=off`.
//! `ZOMBIES_TOUR_POWER=on` throws a Map's Power Switch, so its machines are lit.
//! `ZOMBIES_TOUR_MODE=gauntlet` plays the tour as a Gauntlet Run, the Player holding a dozen Boons
//! so the HUD has something in its corner.
//! `ZOMBIES_TOUR_WEAPON=<weapon id>` hands the Player that Weapon once (the `GiveWeapon` seam of Developer mode, but no Cheat, so
//! the Run is not tainted), in hand for every shot: the Weapon's name in lower case (`ak74u`, `raygun`, `trenchgun`, `hk21`, ...;
//! a wrong one lists them all), with `:upgraded` after it for its Pack-a-Punch form.
//! `ZOMBIES_TOUR_ZOMBIES=<n>` stands `n` Zombies in front of the camera in every view, `<n>:<kind>` of a kind (`walker`, the default,
//! `jogger`, `sprinter`, `crawler`, `napalm`, `shrieker`, `nova`, `hellhound` or `sapper`). They are asked for with a `SpawnZombie`
//! request, so Classic spawns them as it does any, then held where they stand, facing the Player, mid-swing; they harm no one.
//! Without it no Zombie is ever about.
//! `ZOMBIES_TOUR_TEAMMATES=<pose>[,<pose>...]` stands a teammate a pose, up to three, in front of the camera in every view:
//! `stand`, `aim`, `crouch`, `prone`, `run`, `down`, `reload` or `revive`. They are bodies only, and nothing plays them.
//! `ZOMBIES_TOUR_ONLY=<text>[,<text>...]` keeps only the views whose name contains one of the texts, to shoot a few views again.
//! A tour writes only into `ZOMBIES_TOUR_OUT`, and saves no Run Record.
//! Build with `--release`, and run with a scratch `HOME` so no Run Record is kept. Run the built binary (not `cargo run`: a scratch
//! `HOME` hides the Rust toolchain) with `BEVY_ASSET_ROOT` set to the repository, or it looks for `assets/` beside itself, finds none,
//! and every shot comes out in flat fallback colours.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::PrimaryWindow;

use crate::enemies::request::{Requested, RequestedKind, SpawnAt, SpawnProfile, SpawnZombie};
use crate::enemies::zombie::rig::{Activity, Shown, Swing};
use crate::enemies::zombie::{Gibbed, Rising, Zombie};
use crate::weapons::arsenal::WeaponId;
use crate::weapons::weapon::GiveWeapon;
use crate::maps::door::Door;
use crate::maps::generator::Generators;
use crate::maps::power::Power;
use crate::maps::map::{MapId, STOREY};
use crate::run::gauntlet::boon::{BOONS, HeldBoons};
use crate::players::player::{Health, LocalPlayer, Player, PlayerCamera, Teleport};
use crate::run::mode::Mode;
use crate::state::GameState;

/// A shot: its name, where the Player's feet are, a point on the floor it looks towards, the
/// camera's pitch in radians, and whether the Doors are hidden for it.
pub(crate) type View = (&'static str, Vec3, Vec3, f32, bool);

const fn view(name: &'static str, feet: (f32, f32, f32), at: (f32, f32), pitch: f32, doors_hidden: bool) -> View {
    (name, Vec3::new(feet.0, feet.1, feet.2), Vec3::new(at.0, 0.0, at.1), pitch, doors_hidden)
}

/// The views of the Shipped Map File whose Map id is `map`; a Map of a Player's own has none.
pub(crate) fn views(map: uuid::Uuid) -> &'static [View] {
    let of = |name| crate::storage::records::shipped_key(name).is_some_and(|key| key.id == map);
    if of("Greybox") {
        GREYBOX
    } else if of("Quarry") {
        QUARRY
    } else if of("Village") {
        VILLAGE
    } else if of("Dam") {
        DAM
    } else if of("Sanatorium") {
        SANATORIUM
    } else if of("Archive") {
        ARCHIVE
    } else if of("Polder") {
        POLDER
    } else if of("Refinery") {
        REFINERY
    } else if of("Cove") {
        COVE
    } else {
        &[]
    }
}

const GREYBOX: &[View] = &[
    view("start-room", (9.0, 0.0, 24.0), (-12.0, 16.0), -0.08, false),
    view("start-room-wall", (4.0, 0.0, 19.0), (-2.0, 25.0), -0.2, false),
    view("west-hall", (-20.0, 0.0, 24.0), (-20.0, -10.0), 0.08, false),
    view("west-hall-wall", (-16.0, 0.0, 4.0), (-26.0, 1.0), -0.15, false),
    view("dining-room", (-24.0, 0.0, -16.0), (-2.0, -24.0), -0.05, false),
    view("dining-room-wall", (-14.0, 0.0, -17.0), (-11.0, -26.0), -0.2, false),
    view("passage", (-12.0, 0.0, -26.5), (-12.0, -38.0), -0.1, false),
    view("passage-wall", (-10.9, 0.0, -30.0), (-13.5, -33.0), -0.25, false),
    view("workshop", (-32.0, 0.0, -40.0), (-6.0, -48.0), -0.05, false),
    view("workshop-wall", (-24.0, 0.0, -42.0), (-20.0, -50.0), -0.2, false),
    view("yard", (10.0, 0.0, 11.0), (-8.0, -10.0), 0.05, false),
    view("yard-house", (4.0, 0.0, 2.0), (-4.0, 14.0), 0.1, false),
    view("yard-crates", (-9.5, 0.0, -4.4), (-13.2, -4.5), -0.12, false),
    view("yard-sandbags", (-2.0, 0.0, -8.5), (-2.0, -12.5), -0.12, false),
    view("east-hall", (24.0, 0.0, 22.0), (18.0, -10.0), -0.05, false),
    view("east-hall-wall", (16.0, 0.0, 4.0), (26.0, 1.0), -0.15, false),
    view("power-room", (2.0, 0.0, -16.0), (24.0, -22.0), -0.05, false),
    view("power-room-wall", (14.0, 0.0, -17.0), (14.0, -26.0), -0.2, false),
    view("tunnel", (14.0, 0.0, -27.0), (14.0, -38.0), -0.1, false),
    view("storeroom", (0.0, 0.0, -40.0), (0.0, -50.0), -0.08, false),
    view("storeroom-wall", (-2.5, 0.0, -42.0), (4.0, -48.0), -0.2, false),
    view("generator-room", (6.0, 0.0, -41.0), (30.0, -47.0), -0.05, false),
    view("generator-room-wall", (24.0, 0.0, -42.0), (22.0, -50.0), -0.2, false),
    view("balcony", (-12.0, 4.0, 8.0), (-12.0, -12.0), 0.0, false),
    view("balcony-roof", (-12.0, 4.0, -11.0), (-12.0, -17.0), -0.3, false),
    view("outside-ground", (-6.0, 0.0, 29.0), (6.0, 28.0), -0.05, false),
    view("outside-wall", (16.0, 0.0, 29.0), (22.0, 26.0), 0.0, false),
    view("gazebo", (5.0, 0.0, -2.0), (5.0, -9.0), 0.0, true),
    view("start-room-window", (7.0, 0.0, 22.0), (7.0, 26.0), -0.05, false),
    view("start-room-door", (-4.0, 0.0, 20.0), (-14.0, 20.0), -0.02, false),
    view("gazebo-door", (5.0, 0.0, 2.0), (5.0, -4.0), 0.0, false),
    view("box", (-13.5, 0.0, -18.5), (-13.5, -14.65), -0.2, false),
    view("perk-juggernog", (-21.5, 0.0, 10.0), (-25.2, 10.0), -0.12, false),
    view("perk-quick-revive", (11.5, 0.0, 21.8), (11.5, 25.2), -0.12, false),
    view("pack-a-punch", (5.0, 0.0, -5.6), (5.0, -9.2), -0.15, false),
    view("power-switch", (22.6, 0.45, -20.0), (25.6, -20.0), 0.0, false),
    view("trap-switch", (-17.8, 0.0, -10.8), (-17.8, -14.0), -0.1, false),
    view("teleporter-pad", (-28.0, 0.0, -41.0), (-28.0, -44.5), -0.4, false),
    view("mainframe", (-10.5, 0.0, 21.5), (-10.5, 25.4), -0.1, false),
    // The Infills that the room views above leave behind the camera.
    view("infill-west-hall-stair-core", (-21.0, 0.0, 16.0), (-15.0, 25.0), -0.05, false),
    view("infill-east-hall-vestry", (19.0, 0.0, 15.0), (25.0, 25.0), -0.05, false),
    view("infill-power-room-cupboard", (14.0, 0.0, -21.0), (25.0, -14.5), -0.05, false),
    view("infill-storeroom-ducts", (0.0, 0.0, -46.5), (0.0, -38.0), -0.08, false),
    view("infill-generator-room-core", (11.0, 0.0, -47.0), (4.5, -38.5), -0.05, false),
    view("route-1-start-to-west-hall", (-4.0, 0.0, 20.0), (-26.0, 20.0), 0.0, true),
    view("route-2-west-hall-to-dining", (-20.0, 0.0, 0.0), (-20.0, -24.0), 0.0, true),
    view("route-3-dining-to-passage", (-12.0, 0.0, -15.0), (-12.0, -36.0), -0.05, true),
    view("route-4-passage-to-workshop", (-12.0, 0.0, -28.0), (-14.0, -48.0), -0.15, true),
    view("route-5-yard-to-start", (0.0, 0.0, 2.0), (0.0, 24.0), 0.0, true),
    view("route-6-yard-to-dining", (-7.0, 0.0, 8.0), (-7.0, -24.0), 0.0, true),
];
const T1: f32 = STOREY;
const T2: f32 = 2.0 * STOREY;

/// The Quarry: a view of each of its 9 Zones, with a look at the pit's rim against the sky, the
/// Incline's rock cutting, and the Headframe's deck.
pub(crate) const QUARRY: &[View] = &[
    view("pump-house", (5.0, 0.0, -22.0), (-6.0, -29.0), -0.1, false),
    view("quarry-floor", (-15.0, 0.0, -17.0), (10.0, -2.0), 0.05, false),
    view("quarry-floor-east", (17.0, 0.0, -17.0), (-10.0, -4.0), 0.1, false),
    view("pit-sky", (-12.0, 0.0, -14.0), (6.0, 0.0), 0.5, false),
    view("rail-yard", (3.0, T1, 4.0), (15.0, 14.0), -0.05, false),
    view("crusher-shed", (-19.0, T1, 14.0), (-3.0, 4.0), -0.08, false),
    view("winding-house", (2.0, T2, 18.0), (18.0, 26.0), -0.08, false),
    view("offices", (-2.0, T2, 18.0), (-18.0, 26.0), -0.08, false),
    view("headframe", (0.0, T2, 31.0), (0.0, 40.0), 0.25, false),
    view("headframe-deck", (-4.0, 3.0 * STOREY, 37.0), (5.0, 33.0), -0.1, false),
    view("incline", (-25.0, 0.0, -9.0), (-25.0, 25.0), 0.15, false),
    view("incline-top", (-25.0, T2, 28.0), (-25.0, 0.0), -0.12, false),
    view("jump-pad", (6.0, 0.0, -9.0), (6.0, -3.0), -0.35, false),
    view("loading-dock", (22.0, 0.0, -4.0), (30.0, -18.0), -0.05, false),
    view("loading-dock-wagons", (22.0, 0.0, -18.0), (28.0, -4.0), -0.05, false),
    // The Infills that the room views above leave behind the camera.
    view("infill-pump-house-corners", (0.0, 0.0, -22.5), (0.0, -30.0), -0.05, false),
    view("infill-crusher-shed-breast", (-10.0, T1, 4.0), (-10.0, 16.0), -0.05, false),
    view("infill-winding-house-pier", (12.0, T2, 24.0), (13.6, 16.0), -0.05, false),
    view("infill-winding-house-corner", (12.0, T2, 18.5), (19.0, 27.0), -0.05, false),
    view("infill-offices-breast", (-8.0, T2, 19.0), (-15.8, 28.0), -0.05, false),
    view("infill-loading-dock-corners", (28.0, 0.0, -11.0), (34.0, -3.0), -0.05, false),
];

/// The Dam: a view of each of its 12 Zones, then a Generator's plate from off it and from on it,
/// the Weapon Light down a gallery, and the Spillway Gallery's plate from behind it.
const DAM: &[View] = &[
    view("crest-road", (-20.0, 8.0, 26.0), (15.0, 26.0), 0.12, false),
    view("crest-sky", (-4.0, 8.0, 25.0), (8.0, 22.0), 0.45, false),
    view("tower-head", (-32.0, 8.0, 21.0), (-44.0, 30.0), -0.12, false),
    view("spillway-gatehouse", (32.0, 8.0, 21.0), (44.0, 30.0), -0.12, false),
    view("gate-shaft", (-41.0, 4.0, 4.0), (-41.0, 17.0), 0.2, false),
    view("intake-gallery", (-41.0, 4.0, -1.0), (-12.0, -1.0), -0.03, false),
    view("control-room", (0.0, 4.0, -5.0), (0.0, 7.0), -0.06, false),
    view("spillway-gallery", (13.0, 4.0, -1.0), (41.0, -1.0), -0.03, false),
    view("penstock-tunnel", (0.0, 0.0, -26.0), (0.0, -8.0), 0.1, false),
    view("turbine-hall", (-8.0, 0.0, -30.0), (4.0, -52.0), -0.06, false),
    view("switchgear-room", (12.0, 0.0, -46.0), (25.0, -46.0), -0.05, false),
    view("spillway-stair", (41.0, 0.0, -54.0), (41.0, -34.0), 0.12, false),
    view("drainage-gallery", (-25.0, 0.0, -59.0), (35.0, -59.0), -0.02, false),
    view("intake-plate-off", (-35.0, 4.0, -22.0), (-40.5, -22.0), -0.35, false),
    view("intake-plate-on", (-40.5, 4.0, -22.0), (-30.0, -22.0), -0.1, false),
    view("gallery-light", (-39.0, 4.0, -10.0), (-39.0, -30.0), -0.05, false),
    view("gate-trap-switch", (-38.8, 4.0, -1.5), (-38.8, 2.0), -0.1, false),
    view("spillway-plate-off", (35.0, 4.0, -26.0), (40.5, -26.0), -0.35, false),
    // The Infills that the room views above leave behind the camera.
    view("infill-tower-head-cupboard", (-36.0, 8.0, 22.0), (-45.0, 31.0), -0.05, false),
    view("infill-gatehouse-cupboard", (38.0, 8.0, 22.0), (45.0, 31.0), -0.05, false),
    view("infill-intake-gallery-nibs", (-41.0, 4.0, -28.0), (-41.0, -40.0), -0.05, false),
    view("infill-spillway-gallery-piers", (24.0, 4.0, -1.0), (31.0, 2.0), -0.05, false),
    view("infill-control-room-piers", (-5.0, 4.0, -4.5), (-9.5, 4.0), -0.05, false),
    view("infill-penstock-nib", (0.0, 0.0, -20.0), (-2.6, -25.7), -0.05, false),
    view("infill-turbine-hall-housing", (6.0, 0.0, -33.0), (-9.0, -55.0), -0.05, false),
    view("infill-switchgear-nibs", (13.0, 0.0, -48.0), (23.4, -51.5), -0.05, false),
    view("infill-spillway-stair-nibs", (41.0, 0.0, -50.0), (38.5, -54.5), -0.05, false),
    view("infill-drainage-gallery-nibs", (-8.0, 0.0, -59.0), (-2.0, -61.4), -0.05, false),
];

/// The Village: a view of each of its 14 Zones, then the Market's cross and a lane from end to end.
pub(crate) const VILLAGE: &[View] = &[
    view("inn", (0.0, 0.0, 8.0), (0.0, 22.0), -0.05, false),
    view("market", (-18.0, 0.0, 2.0), (6.0, -14.0), 0.0, false),
    view("market-fronts", (12.0, 0.0, -14.0), (-6.0, 6.0), 0.12, false),
    view("west-end", (-26.0, 0.0, 0.0), (-70.0, 0.0), 0.0, false),
    view("east-end", (26.0, 0.0, 0.0), (70.0, 0.0), 0.0, false),
    view("back-lane", (-20.0, 0.0, 26.0), (22.0, 26.0), 0.0, false),
    view("mill-lane", (-28.0, 0.0, 26.0), (-70.0, 26.0), 0.0, false),
    view("church-lane", (28.0, 0.0, 26.0), (70.0, 26.0), 0.0, false),
    view("mill", (-54.0, 0.0, 8.0), (-68.0, 20.0), -0.05, false),
    view("smithy", (-25.0, 0.0, 8.0), (-38.0, 20.0), -0.05, false),
    view("bakery", (-9.0, 0.0, 8.0), (-22.0, 20.0), -0.05, false),
    view("schoolhouse", (25.0, 0.0, 8.0), (38.0, 20.0), -0.05, false),
    view("church", (53.0, 0.0, 14.0), (70.0, 14.0), 0.0, false),
    view("orchard", (-44.0, 0.0, 32.0), (-66.0, 50.0), 0.0, false),
    view("graveyard", (44.0, 0.0, 32.0), (66.0, 50.0), 0.0, false),
    view("sky", (0.0, 0.0, -4.0), (6.0, -16.0), 0.6, false),
    view("lamp-row", (-30.0, 0.0, 0.0), (40.0, 0.0), 0.05, false),
    // The Infills that the building views above leave behind the camera.
    view("infill-inn-chimney", (2.0, 0.0, 12.0), (-7.3, 21.5), -0.05, false),
    view("infill-mill-loft-stair", (-60.0, 0.0, 12.0), (-67.5, 21.3), -0.05, false),
    view("infill-church-vestry", (60.0, 0.0, 12.0), (53.0, 21.0), -0.05, false),
    view("infill-schoolhouse-stove", (31.0, 0.0, 12.0), (24.6, 21.5), -0.05, false),
];

pub(crate) const COVE: &[View] = &[
    view("strand-start", (-1.0, 0.0, -8.0), (-1.0, 6.0), 0.3, false),
    view("sea-over-the-parapet", (-26.0, 0.0, -9.0), (-26.0, -40.0), 0.12, false),
    view("surf-edge", (-9.0, 0.0, -2.0), (-4.0, -13.0), -0.25, false),
    view("strand-east", (14.0, 0.0, -9.0), (-15.0, 0.0), 0.0, false),
    view("shingle", (-28.0, 0.0, -9.0), (-40.0, 4.0), 0.1, false),
    view("sea-cave", (-47.0, 0.0, 3.0), (-50.0, -10.0), -0.1, false),
    view("up-the-cliff", (-10.0, 0.0, -12.0), (-10.0, 40.0), 0.5, false),
    view("fish-market", (-14.0, 4.0, 10.0), (4.0, 22.0), -0.05, false),
    view("piazza", (-8.0, 8.0, 28.0), (-24.0, 36.0), -0.05, false),
    view("chapel", (-33.0, 8.0, 28.0), (-50.0, 40.0), -0.05, false),
    view("lighthouse-yard", (-14.0, 12.0, 48.0), (-35.0, 58.0), 0.0, false),
    view("lighthouse", (-42.0, 12.0, 52.0), (-52.0, 60.0), 0.3, false),
    view("battery", (10.0, 12.0, 50.0), (27.0, 58.0), 0.0, false),
    view("boathouse", (22.0, 0.0, 3.0), (30.0, -8.0), -0.05, false),
    view("washhouse", (-46.0, 4.0, 9.0), (-52.0, 20.0), -0.05, false),
    view("lower-lane", (-42.0, 4.0, 10.0), (-24.0, 14.0), -0.03, false),
    view("taverna", (9.0, 4.0, 12.0), (30.0, 12.0), -0.05, false),
    view("upper-lane", (-2.0, 8.0, 27.0), (14.0, 38.0), -0.03, false),
    view("pensione", (20.0, 8.0, 38.0), (30.0, 27.0), -0.05, false),
    view("keepers-cottage", (-10.0, 12.0, 48.0), (2.0, 58.0), -0.05, false),
    view("sea-from-the-battery", (20.0, 12.0, 52.0), (20.0, -40.0), 0.02, false),
    view("lantern-gallery", (-42.2, 20.0, 60.0), (-50.0, 50.0), -0.3, false),
    view("lighthouse-line-top", (-42.2, 20.0, 60.0), (-31.0, 61.5), -0.15, false),
    view("lighthouse-line-landing", (-24.0, 12.0, 52.0), (-40.0, 60.0), 0.3, false),
    view("belfry-line-top", (-42.0, 16.0, 41.4), (-17.0, 35.0), -0.2, false),
    view("belfry-line-landing", (-6.0, 8.0, 28.0), (-41.0, 41.0), 0.45, false),
    view("pensione-line-top", (32.5, 12.0, 27.0), (32.5, 12.0), -0.4, false),
    view("pergola-deck", (29.0, 4.0, 9.0), (32.5, 20.0), 0.35, false),
    // The Infills that the room views above leave behind the camera.
    view("infill-sea-cave-buttress", (-50.0, 0.0, 1.0), (-45.0, 5.0), -0.05, false),
    view("infill-boathouse-flue", (27.0, 0.0, 0.0), (33.3, 5.0), -0.05, false),
    view("infill-washhouse-boiler", (-50.0, 4.0, 14.0), (-45.0, 7.2), -0.05, false),
    view("infill-taverna-nibs", (18.0, 4.0, 13.0), (18.0, 6.5), -0.05, false),
    view("infill-chapel-vestry", (-37.0, 8.0, 33.0), (-30.8, 42.0), -0.05, false),
    view("infill-pensione-nooks", (24.0, 8.0, 34.0), (18.7, 29.0), -0.05, false),
    view("infill-lighthouse-store", (-48.0, 12.0, 56.0), (-55.4, 63.2), -0.05, false),
    view("infill-lighthouse-buttress", (-47.0, 12.0, 53.0), (-40.8, 49.9), -0.05, false),
    view("infill-keepers-cottage-breast", (-4.0, 12.0, 54.0), (-3.0, 63.5), -0.05, false),
];

/// The Sanatorium: a view of each of its 17 Zones, then its Infills, the stairs, the drop, the bandstand and the gallery.
pub(crate) const SANATORIUM: &[View] = &[
    view("entrance-hall", (0.0, 0.0, 2.5), (0.0, 13.0), -0.05, false),
    view("forecourt", (-30.0, 0.0, -26.0), (0.0, -12.0), -0.02, false),
    view("west-corridor", (-47.0, 0.0, 11.0), (-12.0, 11.0), 0.0, false),
    view("east-corridor", (47.0, 0.0, 11.0), (12.0, 11.0), 0.0, false),
    view("garden-court", (-22.0, 0.0, 17.0), (0.0, 28.0), -0.02, false),
    view("refectory", (-23.0, 0.0, 44.0), (22.0, 52.0), -0.05, false),
    view("boiler-house", (-53.0, 0.0, -11.0), (-68.0, 8.0), -0.05, false),
    view("mortuary", (53.0, 0.0, -11.0), (68.0, 8.0), -0.05, false),
    view("long-ward", (-47.0, 0.0, 16.0), (-38.0, 40.0), -0.05, false),
    view("day-room", (-47.0, 0.0, 44.0), (-28.0, 54.0), -0.05, false),
    view("bath-hall", (47.0, 0.0, 16.0), (38.0, 40.0), -0.05, false),
    view("treatment-room", (47.0, 0.0, 44.0), (28.0, 54.0), -0.05, false),
    view("upper-landing", (0.0, 4.0, 44.0), (0.0, 62.0), -0.05, false),
    view("operating-theatre", (12.0, 4.0, 44.0), (30.0, 50.0), -0.05, false),
    view("sun-roof", (-32.0, 4.0, 17.0), (-45.0, 40.0), -0.02, false),
    view("isolation-ward", (-12.5, 4.0, 54.5), (-24.0, 46.0), -0.05, false),
    view("childrens-ward", (-28.0, 4.0, 44.0), (-48.0, 54.0), -0.05, false),
    // The Infills that the room views above leave behind the camera.
    view("infill-hall-lodge", (0.0, 0.0, 6.5), (8.3, 0.7), -0.05, false),
    view("infill-west-corridor-ducts", (-29.0, 0.0, 12.0), (-29.0, 8.0), -0.05, false),
    view("infill-west-corridor-hatch", (-34.0, 0.0, 11.5), (-42.0, 8.2), -0.05, false),
    view("infill-east-corridor-nibs", (28.5, 0.0, 12.0), (28.5, 8.0), -0.05, false),
    view("infill-east-corridor-chute", (42.0, 0.0, 11.0), (50.0, 13.5), -0.05, false),
    view("infill-refectory-breast", (-12.0, 0.0, 47.0), (-12.0, 56.0), -0.05, false),
    view("infill-refectory-servery", (8.0, 0.0, 50.0), (15.0, 54.5), -0.05, false),
    view("infill-boiler-house-chimney-base", (-58.0, 0.0, 6.0), (-70.0, 12.0), -0.05, false),
    view("infill-boiler-house-bunker", (-58.0, 0.0, -3.0), (-70.5, -7.0), -0.05, false),
    view("infill-mortuary-cold-room", (58.0, 0.0, 5.0), (70.3, 11.6), -0.05, false),
    view("infill-mortuary-pier", (60.0, 0.0, 0.5), (72.0, 0.7), -0.05, false),
    view("infill-long-ward-piers", (-40.0, 0.0, 24.0), (-49.5, 24.5), -0.05, false),
    view("infill-day-room-nib", (-40.0, 0.0, 50.0), (-49.5, 48.3), -0.05, false),
    view("infill-bath-hall-calorifier", (36.0, 0.0, 24.0), (48.0, 15.5), -0.05, false),
    view("infill-bath-hall-pier", (38.0, 0.0, 29.0), (49.7, 28.8), -0.05, false),
    view("infill-treatment-room-cupboard", (36.0, 0.0, 48.0), (48.5, 54.5), -0.05, false),
    view("infill-upper-landing-cupboards", (0.0, 4.0, 55.0), (0.0, 42.5), -0.05, false),
    view("infill-theatre-scrub-room", (20.0, 4.0, 48.0), (12.0, 43.5), -0.05, false),
    view("infill-isolation-ward-partitions", (-18.5, 4.0, 52.0), (-18.5, 43.0), -0.05, false),
    view("infill-childrens-ward-breast", (-40.0, 4.0, 46.0), (-40.9, 55.6), -0.05, false),
    view("main-stair", (2.0, 0.0, 58.5), (-2.0, 63.0), 0.2, false),
    view("fire-escape", (-27.8, 0.0, 16.0), (-27.5, 26.0), 0.3, false),
    view("sun-roof-drop", (-40.0, 4.0, 32.5), (-26.0, 32.5), -0.1, false),
    view("bandstand", (-12.0, 0.0, 28.0), (0.0, 28.0), -0.02, false),
    view("observation-gallery", (20.0, 4.0, 45.0), (22.0, 56.0), 0.05, false),
    // The Quarantine's stages, each held while its view settles (see `quarantine_hold`): the West
    // Wing Sealed from inside (its Crash Bar and repeater) and from outside, and Q6's beacon on the
    // Sun Roof through its Warning. The doors are hidden, so the Leaves and the doorway show.
    view("quarantine-sealed-from-inside", (-40.0, 0.0, 17.5), (-40.0, 14.0), 0.12, true),
    view("quarantine-sealed-from-outside", (-40.0, 0.0, 9.0), (-40.0, 14.0), 0.2, true),
    view("quarantine-q6-beacon-warning", (-38.0, 4.0, 33.5), (-38.0, 42.0), 0.32, true),
];

/// The stage a Sanatorium view holds the Quarantine at, from its name: the Wing out and the stage.
fn quarantine_hold(name: &str) -> Option<(crate::maps::quarantine::Stage, u8, f32)> {
    use crate::maps::quarantine::Stage;
    match name {
        "quarantine-sealed-from-inside" | "quarantine-sealed-from-outside" => Some((Stage::Sealed, 0, 20.0)),
        "quarantine-q6-beacon-warning" => Some((Stage::Warning, 2, 3.0)),
        _ => None,
    }
}

/// The Archive: a view of each of its 14 Zones, then the Great Range, the ring's Ranges, the stairs, the Causeway, the Theatre's tiers and the Infills.
pub(crate) const ARCHIVE: &[View] = &[
    view("catalogue-hall", (-15.0, 8.0, 3.2), (15.0, 8.8), -0.02, false),
    view("reading-room", (-17.0, 8.0, 16.5), (10.0, 28.0), -0.05, false),
    view("map-room", (-23.0, 8.0, 14.5), (-32.0, 30.0), -0.05, false),
    view("lecture-theatre", (27.0, 4.0, 20.0), (28.0, 6.0), 0.12, false),
    view("old-stacks", (-18.0, 4.0, 6.0), (-6.0, 14.0), -0.03, false),
    view("folio-stacks", (-18.0, 4.0, 25.3), (-6.0, 31.0), -0.03, false),
    view("periodical-stacks", (18.5, 4.0, 25.3), (6.0, 31.0), -0.03, false),
    view("new-stacks", (18.5, 4.0, 7.95), (6.0, 14.0), -0.03, false),
    view("bindery", (23.0, 4.0, 26.0), (30.0, 32.0), -0.05, false),
    view("well-stair", (-28.0, 4.0, 10.0), (-22.0, 3.0), -0.15, false),
    view("flooded-cellar", (-15.2, 0.6, 10.0), (10.0, 10.0), -0.03, false),
    view("undercroft", (-17.5, 0.0, 22.0), (-5.0, 32.0), -0.03, false),
    view("strong-room", (4.0, 0.0, 24.5), (10.0, 30.0), -0.03, false),
    view("pump-room", (24.0, 0.0, 4.0), (32.0, 14.0), -0.03, false),
    view("great-range", (0.0, 8.0, 5.0), (0.0, 14.0), -0.02, false),
    view("range-ra", (-12.8, 4.0, 14.0), (-12.8, 20.0), -0.02, false),
    view("range-rd", (-8.0, 4.0, 11.7), (0.0, 11.7), -0.02, false),
    view("map-stair", (-35.0, 8.0, 31.0), (-27.0, 34.5), -0.35, false),
    view("bindery-stair", (34.2, 4.0, 33.4), (34.2, 26.0), -0.35, false),
    view("causeway", (-15.2, 0.6, 10.0), (15.0, 10.0), -0.02, false),
    view("lecture-theatre-tiers", (28.0, 4.0, 22.0), (28.0, 2.0), 0.2, false),
    // The Infills (#536) that the room views above leave behind the camera: the book-lift core's quarters top to bottom, then the rest.
    view("infill-catalogue-hall-quad-stair", (-12.0, 8.0, 7.5), (-19.0, 1.0), -0.05, false),
    view("infill-catalogue-hall-flue-breast", (12.0, 8.0, 7.0), (19.8, 11.0), -0.05, false),
    view("infill-reading-room-wall-case-nib", (-14.0, 8.0, 27.0), (-19.8, 27.8), -0.05, false),
    view("infill-reading-room-stair-tower", (10.0, 8.0, 28.0), (18.0, 34.0), -0.05, false),
    view("infill-reading-room-chimney-breast", (13.0, 8.0, 19.5), (19.8, 19.5), -0.05, false),
    view("infill-map-room-plan-store", (-30.0, 8.0, 22.0), (-22.0, 31.5), -0.05, false),
    view("infill-lecture-theatre-projection-box", (28.0, 8.0, 3.0), (29.5, 0.3), -0.05, false),
    view("infill-lecture-theatre-organ-loft", (28.0, 4.0, 19.5), (35.2, 22.6), -0.05, false),
    view("infill-old-stacks-core", (-6.0, 4.0, 12.0), (-1.5, 18.5), -0.05, false),
    view("infill-folio-stacks-core", (-6.0, 4.0, 26.0), (-1.5, 21.5), -0.05, false),
    view("infill-periodical-stacks-core", (6.0, 4.0, 26.0), (1.5, 21.5), -0.05, false),
    view("infill-new-stacks-core", (6.0, 4.0, 12.0), (1.5, 18.5), -0.05, false),
    view("infill-stacks-piers", (-8.0, 4.0, 8.0), (-14.0, 4.5), -0.05, false),
    view("infill-bindery-chimney-breast", (27.0, 4.0, 29.0), (32.0, 35.6), -0.05, false),
    view("infill-well-stair-newel-wall", (-29.0, 4.0, 8.0), (-29.0, 11.7), -0.05, false),
    view("infill-flooded-cellar-lift-pit", (0.6, 0.6, 10.0), (0.0, 18.5), -0.02, false),
    view("infill-flooded-cellar-pump-sump", (13.0, 0.0, 9.0), (18.5, 13.0), -0.05, false),
    view("infill-undercroft-lift-pit", (-8.0, 0.0, 24.0), (-1.5, 20.4), -0.05, false),
    view("infill-strong-room-lift-pit", (8.0, 0.0, 26.0), (1.3, 21.5), -0.05, false),
    view("infill-strong-room-vault-door-reveal", (9.0, 0.0, 25.0), (7.5, 20.6), -0.05, false),
    view("infill-pump-room-boiler-flue", (30.0, 0.0, 8.0), (35.4, 8.8), -0.05, false),
    // The Great Range's Wheels and Aisle lamps, each held at a phase (see `range_hold`): Waiting (amber, flashing), Swinging
    // (steady amber, the Bookcases part-way), at Rest (green at the open Aisle) and Sabotaged (red, a chain through the spokes).
    view("range-waiting", (0.0, 8.0, 5.0), (0.0, 14.0), -0.1, true),
    view("range-swinging", (0.0, 8.0, 5.0), (0.0, 14.0), -0.1, true),
    view("range-at-rest", (0.0, 8.0, 5.0), (0.0, 14.0), -0.1, true),
    view("range-sabotaged-wheel", (0.0, 8.0, 6.4), (0.0, 9.2), -0.3, true),
];

/// What an Archive view holds the Great Range at: its phase and whether it is Sabotaged.
fn range_hold(name: &str) -> Option<(crate::maps::shifting::PiecePhase, bool)> {
    use crate::maps::shifting::PiecePhase;
    match name {
        "range-waiting" => Some((PiecePhase::Waiting { from: 2, to: 3 }, false)),
        "range-swinging" => Some((PiecePhase::Swinging { from: 2, to: 3, elapsed: crate::tuning::SWING_SECS / 2.0 }, false)),
        "range-at-rest" => Some((PiecePhase::Rest(2), false)),
        "range-sabotaged-wheel" => Some((PiecePhase::Rest(2), true)),
        _ => None,
    }
}

/// The Refinery: a view of each of its 15 Zones, then the Ledge, the Girder Ring, S3's flight and the weighbridge loop.
pub(crate) const REFINERY: &[View] = &[
    view("gatehouse", (-8.0, 0.0, 3.5), (0.0, 14.0), -0.03, false),
    view("tanker-dock", (-28.0, 0.0, 2.5), (-44.0, 12.0), -0.03, false),
    view("fitting-shop", (24.0, 0.0, 3.0), (48.0, 12.0), -0.03, false),
    view("tank-farm", (-26.0, 0.0, 24.0), (-44.0, 40.0), 0.05, false),
    view("rack-road", (-12.0, 0.0, 23.0), (-12.0, 50.0), 0.0, false),
    view("compressor-house", (26.0, 0.0, 24.0), (48.0, 44.0), -0.03, false),
    view("flare-yard", (-24.0, 0.0, 64.0), (-40.0, 84.0), 0.05, false),
    view("column-yard", (-14.0, 0.0, 64.0), (0.0, 80.0), 0.1, false),
    view("substation", (24.0, 0.0, 64.0), (40.0, 76.0), 0.0, false),
    view("rack-walk", (0.0, 4.0, 22.0), (0.0, 60.0), -0.02, false),
    view("tank-walk", (-48.0, 4.0, 32.0), (-30.0, 52.0), -0.05, false),
    view("pipe-bridge", (6.0, 4.0, 57.0), (34.0, 57.0), -0.03, false),
    view("control-house", (28.0, 4.0, 66.0), (50.0, 80.0), -0.03, false),
    view("column-platform", (-9.0, 4.0, 67.0), (5.0, 82.0), 0.05, false),
    view("tower-deck", (-5.0, 8.0, 71.0), (0.0, 82.0), -0.05, false),
    view("rack-ledge", (2.0, 4.0, 30.0), (9.0, 30.0), -0.25, false),
    view("girder-ring", (-56.0, 4.0, 48.0), (-48.0, 38.0), -0.1, false),
    view("s3-stair", (-56.0, 0.0, 66.5), (-56.0, 56.0), 0.3, false),
    view("weighbridge", (-14.0, 0.0, 4.0), (0.0, 12.0), 0.0, false),
    // The Fire (#572): a Rack Line Blaze Lit, Flaring up (the blue pilot) and Shut (the scorched bed); the Rack Line's Valve close up in each of
    // its phases (lamp, gauge and wheel); and the Furnace Blaze under the Column Platform, from the transfer lane and from the platform
    // above. Each holds the Rack Line at the phase it shows (see `fire_hold`).
    view("fire-rack-blaze-lit", (0.0, 0.0, 21.0), (0.0, 30.0), 0.05, false),
    view("fire-rack-blaze-flaring", (0.0, 0.0, 21.0), (0.0, 30.0), 0.05, false),
    view("fire-rack-blaze-shut", (0.0, 0.0, 21.0), (0.0, 30.0), 0.05, false),
    view("fire-valve-lit", (-4.5, 0.0, 27.0), (-4.5, 24.0), 0.12, false),
    view("fire-valve-shut", (-4.5, 0.0, 27.0), (-4.5, 24.0), 0.12, false),
    view("fire-valve-flare-up", (-4.5, 0.0, 27.0), (-4.5, 24.0), 0.12, false),
    view("fire-furnace-blaze", (5.5, 0.0, 68.0), (5.5, 76.0), 0.25, false),
    view("fire-furnace-from-column-platform", (5.5, 4.0, 70.0), (5.5, 76.0), -0.08, false),
];

/// The Fuel Line and phase a Fire view holds it at, from its name: the Rack Line (0) in all of them.
fn fire_hold(name: &str) -> Option<(crate::maps::fire::FuelLineId, crate::maps::fire::LinePhase)> {
    use crate::maps::fire::{FuelLineId, LinePhase};
    match name {
        "fire-rack-blaze-flaring" | "fire-valve-flare-up" => Some((FuelLineId(0), LinePhase::FlareUp { elapsed: 3.2 })),
        "fire-rack-blaze-shut" | "fire-valve-shut" => Some((FuelLineId(0), LinePhase::Shut { elapsed: 12.0 })),
        _ => None,
    }
}

/// The Polder: a view of each of its 16 Zones, then its bridges, the lock gates, the water and the dyke.
pub(crate) const POLDER: &[View] = &[
    view("town-square-pump", (-12.0, 0.0, -34.0), (-4.0, -24.0), -0.05, false),
    view("town-square-canal", (-6.0, 0.0, -16.0), (-6.0, 8.0), 0.05, false),
    view("weigh-house", (-54.0, 0.0, -36.0), (-32.0, -20.0), -0.05, false),
    view("brewery", (-68.0, 0.0, -50.0), (-68.0, -20.0), -0.05, false),
    view("humpback-bridge", (-68.0, 0.0, -21.0), (-68.0, 8.0), 0.1, false),
    view("cheese-market", (22.0, 0.0, -36.0), (44.0, -18.0), -0.05, false),
    view("almshouse-court", (-22.0, 0.0, -44.0), (30.0, -50.0), -0.02, false),
    view("windmill", (-62.0, 0.0, 10.0), (-70.0, 34.0), 0.2, false),
    view("windmill-stage", (-68.0, 4.0, 27.0), (-68.0, 35.0), -0.05, false),
    view("warehouse", (-54.0, 0.0, 22.0), (-40.0, 6.0), -0.05, false),
    view("lock-yard", (-30.0, 0.0, 3.0), (-13.0, 12.0), 0.0, false),
    view("sluice-house", (-4.0, 0.0, 2.5), (0.0, 10.0), -0.05, false),
    view("pack-a-punch", (0.0, 0.0, 15.5), (0.0, 8.0), -0.1, false),
    view("toll-quay", (16.0, 0.0, 4.0), (30.0, 18.0), 0.0, false),
    view("shipyard", (38.0, 0.0, 3.0), (48.0, 14.0), 0.0, false),
    view("coal-yard", (62.0, 0.0, 4.0), (70.0, 30.0), 0.05, false),
    view("herring-quay", (-54.0, 0.0, 38.0), (-10.0, 42.0), 0.0, false),
    view("customs-house", (16.0, 0.0, 38.0), (55.0, 42.0), 0.0, false),
    view("dyke-road", (-76.0, 4.0, 52.0), (20.0, 52.0), 0.0, false),
    view("pumping-station", (48.0, 4.0, 52.0), (78.0, 56.0), 0.0, false),
    view("sea-from-the-dyke", (-20.0, 4.0, 56.0), (-20.0, 66.0), 0.1, false),
    view("market-bridge", (-22.0, 0.0, -18.0), (-22.0, 6.0), 0.0, false),
    view("market-bridge-side", (-16.0, 0.0, -14.0), (-22.0, -5.0), -0.12, false),
    view("market-lever", (-25.0, 0.0, -18.0), (-25.0, -12.5), 0.0, false),
    view("herring-bridge", (-24.0, 0.0, 18.0), (-24.0, 40.0), 0.0, false),
    view("ford-f1-stair", (-43.0, 0.0, -14.0), (-43.0, 0.0), -0.45, false),
    view("inland-gate", (-22.0, 0.0, 2.5), (-8.0, 2.5), -0.1, false),
    view("sea-gate", (22.0, 0.0, 21.5), (8.0, 21.5), -0.1, false),
    view("harbour", (0.0, 0.0, 38.0), (-40.0, 30.0), 0.0, false),
    view("town-canal", (-6.0, 0.0, -14.0), (40.0, -6.0), 0.0, false),
    // The Infills that the room views above leave behind the camera.
    view("infill-weigh-house-breast", (-46.0, 0.0, -24.0), (-56.0, -19.0), -0.05, false),
    view("infill-weigh-house-pier", (-46.0, 0.0, -30.0), (-46.0, -40.0), -0.05, false),
    view("infill-brewery-corners", (-70.0, 0.0, -46.0), (-80.0, -34.0), -0.05, false),
    view("infill-brewery-pier", (-66.0, 0.0, -46.0), (-68.0, -56.0), -0.05, false),
    view("infill-warehouse-corner", (-46.0, 0.0, 10.0), (-56.0, 0.5), -0.05, false),
    view("infill-warehouse-nib", (-46.0, 0.0, 12.0), (-56.0, 16.0), -0.05, false),
    view("infill-warehouse-buttress", (-44.0, 0.0, 19.0), (-34.0, 21.0), -0.05, false),
    view("infill-sluice-house-housings", (0.0, 0.0, 15.0), (-5.0, 10.0), -0.05, false),
    view("infill-customs-house-pier", (36.0, 0.0, 42.0), (39.0, 48.0), -0.05, false),
    view("infill-customs-house-strongroom", (24.0, 0.0, 42.0), (14.0, 46.0), -0.05, false),
    view("infill-customs-house-nib", (50.0, 0.0, 41.0), (58.0, 45.5), -0.05, false),
    view("infill-pumping-station-corners", (52.0, 4.0, 54.0), (44.0, 48.0), -0.05, false),
    view("infill-pumping-station-piers", (66.0, 4.0, 55.0), (79.5, 59.5), -0.05, false),
];

/// Frames before the first shot, for every file to load.
const WARM_UP: u32 = 240;
/// Frames each view settles for before its shot.
const SETTLE: u32 = 40;
/// Frames a view with risen Zombies settles for: some kinds climb out of the ground.
const ZOMBIE_SETTLE: u32 = 360;
/// The `Requested::tag` of the tour's Zombies, plus the slot each stands in.
const ZOMBIE_TAG: u32 = 0x544F_5552;
/// Frames a view has settled before its Zombies are stood in it, so the last shot has been taken.
const ZOMBIES_AFTER: u32 = 3;
/// Frames a Quarantine view settles for: its doors take `SWING_SECS` to swing shut.
const QUARANTINE_SETTLE: u32 = 480;

#[derive(Resource)]
pub struct Tour {
    map: MapId,
    views: &'static [View],
    dir: String,
    frames: u32,
    /// Whether to Hold every Generator, so a Map with Darkness is lit.
    power: bool,
    /// Whether to throw the Power Switch, so a Map's machines are lit (`ZOMBIES_TOUR_POWER=on`).
    switched: bool,
    /// The Tide phase to hold the water at (`ZOMBIES_TOUR_TIDE=low|rising|high|falling`).
    tide: Option<crate::maps::tide::TidePhase>,
    /// The Weapon to hold, and whether it is Pack-a-Punched (`ZOMBIES_TOUR_WEAPON`).
    weapon: Option<(WeaponId, bool)>,
    /// How many Zombies to stand in each view, and of what kind (`ZOMBIES_TOUR_ZOMBIES`).
    zombies: Option<(usize, TourKind)>,
    shot: usize,
    settle: u32,
}

/// A kind of Zombie a tour can stand in its views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TourKind {
    Requested(RequestedKind),
    /// A Walker whose legs go, as a blast would take them.
    Crawler,
}

const TOUR_KINDS: [(&str, TourKind); 9] = [
    ("walker", TourKind::Requested(RequestedKind::Walker)),
    ("jogger", TourKind::Requested(RequestedKind::Jogger)),
    ("sprinter", TourKind::Requested(RequestedKind::Sprinter)),
    ("crawler", TourKind::Crawler),
    ("napalm", TourKind::Requested(RequestedKind::Napalm)),
    ("shrieker", TourKind::Requested(RequestedKind::Shrieker)),
    ("nova", TourKind::Requested(RequestedKind::NovaCrawler)),
    ("hellhound", TourKind::Requested(RequestedKind::Hellhound)),
    ("sapper", TourKind::Requested(RequestedKind::Sapper)),
];

impl TourKind {
    /// Whether it is on its feet the moment it spawns, so the view need not wait for it to rise.
    fn stands_at_once(self) -> bool {
        matches!(
            self,
            TourKind::Crawler | TourKind::Requested(RequestedKind::Walker | RequestedKind::Jogger | RequestedKind::Sprinter)
        )
    }
}

/// The Weapon `ZOMBIES_TOUR_WEAPON` names: its `WeaponId` in lower case, then `:upgraded` for its Pack-a-Punch form.
fn parse_weapon(text: &str) -> (WeaponId, bool) {
    let (name, upgraded) = match text.split_once(':') {
        Some((name, "upgraded")) => (name, true),
        Some(_) => panic!("ZOMBIES_TOUR_WEAPON={text}: only `:upgraded` may follow the id"),
        None => (text, false),
    };
    let id = WeaponId::ALL.into_iter().find(|id| format!("{id:?}").eq_ignore_ascii_case(name)).unwrap_or_else(|| {
        let all: Vec<_> = WeaponId::ALL.iter().map(|id| format!("{id:?}").to_ascii_lowercase()).collect();
        panic!("ZOMBIES_TOUR_WEAPON={text}: one of {}", all.join(", "))
    });
    (id, upgraded)
}

/// The Zombies `ZOMBIES_TOUR_ZOMBIES` asks for: `<n>` or `<n>:<kind>`.
fn parse_zombies(text: &str) -> (usize, TourKind) {
    let (count, kind) = text.split_once(':').unwrap_or((text, "walker"));
    let count = count.parse().unwrap_or_else(|_| panic!("ZOMBIES_TOUR_ZOMBIES={text}: a count, then optionally `:<kind>`"));
    let kind = TOUR_KINDS.iter().find(|(name, _)| name.eq_ignore_ascii_case(kind)).map(|&(_, kind)| kind).unwrap_or_else(|| {
        let all: Vec<_> = TOUR_KINDS.iter().map(|(name, _)| *name).collect();
        panic!("ZOMBIES_TOUR_ZOMBIES={text}: a kind of {}", all.join(", "))
    });
    (count, kind)
}

impl Tour {
    /// The tour asked for by `ZOMBIES_TOUR`, if any.
    pub fn from_env() -> Option<Self> {
        let name = std::env::var("ZOMBIES_TOUR").ok()?;
        let map = crate::maps::map::loaded_maps().iter().copied().find(|map| map.name().eq_ignore_ascii_case(&name));
        let Some(map) = map.filter(|map| !map.layout().tour.is_empty()) else { panic!("ZOMBIES_TOUR={name}: not a Map with views") };
        let views = map.layout().tour;
        let dir = std::env::var("ZOMBIES_TOUR_OUT").unwrap_or_else(|_| "tour".into());
        std::fs::create_dir_all(&dir).expect("ZOMBIES_TOUR_OUT is writable");
        let switched = std::env::var("ZOMBIES_TOUR_POWER").is_ok_and(|power| power.eq_ignore_ascii_case("on"));
        let power = !map.layout().generators.is_empty() && !std::env::var("ZOMBIES_TOUR_POWER").is_ok_and(|power| power.eq_ignore_ascii_case("off"));
        use crate::maps::tide::TidePhase;
        let tide = std::env::var("ZOMBIES_TOUR_TIDE").ok().map(|phase| match phase.to_ascii_lowercase().as_str() {
            "low" => TidePhase::Low,
            "rising" => TidePhase::Rising,
            "high" => TidePhase::High,
            "falling" => TidePhase::Falling,
            other => panic!("ZOMBIES_TOUR_TIDE={other}: low, rising, high or falling"),
        });
        let weapon = std::env::var("ZOMBIES_TOUR_WEAPON").ok().map(|text| parse_weapon(&text));
        let zombies = std::env::var("ZOMBIES_TOUR_ZOMBIES").ok().map(|text| parse_zombies(&text)).filter(|&(count, _)| count > 0);
        let views = match std::env::var("ZOMBIES_TOUR_ONLY") {
            Ok(only) => {
                let kept: Vec<View> = views.iter().copied().filter(|&(name, ..)| only.split(',').any(|text| name.contains(text))).collect();
                assert!(!kept.is_empty(), "ZOMBIES_TOUR_ONLY={only}: no view of that name");
                &*Box::leak(kept.into_boxed_slice())
            }
            Err(_) => views,
        };
        Some(Self { map, views, dir, frames: 0, power, switched, tide, weapon, zombies, shot: 0, settle: 0 })
    }
}

pub struct TourPlugin(pub Tour);

impl Plugin for TourPlugin {
    fn build(&self, app: &mut App) {
        let tour = Tour { dir: self.0.dir.clone(), ..self.0 };
        app.insert_resource(tour)
            .add_systems(Startup, set_window)
            .add_systems(OnEnter(GameState::MainMenu), start_run)
            // Before Update, so a Zombie is gone before the skin systems reach it, not despawned under their queued commands.
            .add_systems(PreUpdate, clear.run_if(in_state(GameState::Playing)))
            .add_systems(
                Update,
                (stand_teammates.after(shoot), shoot, give_boons, give_weapon, keep_unrecorded, stand_zombies.after(shoot), pose_zombies.after(stand_zombies), hold_generators, throw_switch, hold_tide)
                    .run_if(in_state(GameState::Playing)),
            )
            // Whatever the Zombies' own systems did in a step, they are back where the view stands them.
            .add_systems(FixedUpdate, hold_zombies.after(crate::authority::HostSimulation).run_if(in_state(GameState::Playing)))
            .add_systems(Update, hold_zombies.after(crate::authority::HostSimulation).after(pose_zombies).run_if(in_state(GameState::Playing)))
            .add_systems(Update, hold_quarantine.before(crate::maps::quarantine::QuarantineClock).run_if(in_state(GameState::Playing)))
            // After the Host's clock and before the Fire's look reads the lines, so the Rack Line shows the phase the view asks for.
            .add_systems(
                Update,
                hold_fire.after(crate::maps::fire::FireClock).before(crate::maps::fire::FireShown).run_if(in_state(GameState::Playing)).run_if(resource_exists::<crate::maps::fire::FuelLines>),
            )
            // After the Host's own systems have run on the Pieces, so the Range keeps the phase the view asks for.
            .add_systems(
                Update,
                hold_range.after(crate::authority::HostSimulation).before(crate::maps::stacks_look::RangeLookSet).before(shoot).run_if(in_state(GameState::Playing)),
            );
    }
}

/// Holds the Tide at the phase `ZOMBIES_TOUR_TIDE` asks for, so a shot shows the water there.
fn hold_tide(tour: Res<Tour>, mut tide: ResMut<crate::maps::tide::Tide>) {
    if let Some(phase) = tour.tide {
        *tide = crate::maps::tide::Tide { phase, turn: crate::maps::tide::TurnState::Still, ..Default::default() };
    }
}

/// While a Quarantine view is up, the Quarantine held at the stage it shows (as the Developer mode
/// stage key would step it there).
fn hold_quarantine(tour: Res<Tour>, mut quarantine: ResMut<crate::maps::quarantine::Quarantine>) {
    let Some(&(name, ..)) = tour.views.get(tour.shot) else { return };
    if tour.frames < WARM_UP {
        return;
    }
    if let Some((stage, wing, elapsed)) = quarantine_hold(name) {
        quarantine.show(stage, Some(crate::maps::quarantine::WingId(wing)), elapsed);
    }
}

/// While a Fire view is up, the Rack Line held at the phase it shows; in every other view it is Lit.
fn hold_fire(tour: Res<Tour>, mut lines: ResMut<crate::maps::fire::FuelLines>) {
    use crate::maps::fire::{FuelLineId, LinePhase};
    if tour.map.layout().fuel_lines.is_empty() || lines.count() == 0 {
        return;
    }
    match tour.views.get(tour.shot).and_then(|&(name, ..)| fire_hold(name)) {
        Some((line, phase)) if tour.frames >= WARM_UP => lines.show(line, phase),
        Some(_) => {}
        None => {
            if lines.phase(FuelLineId(0)) != LinePhase::Lit {
                lines.show(FuelLineId(0), LinePhase::Lit);
            }
        }
    }
}

/// While a Range view is up, the Great Range held at the phase it shows, and Sabotaged or not.
fn hold_range(tour: Res<Tour>, mut commands: Commands, mut pieces: Query<(Entity, &mut crate::maps::shifting::PieceState, Has<crate::enemies::sapper::Sabotaged>)>) {
    use crate::enemies::sapper::Sabotaged;
    use crate::maps::shifting::PieceId;
    if tour.frames < WARM_UP {
        return;
    }
    let hold = tour.views.get(tour.shot).and_then(|&(name, ..)| range_hold(name));
    for (entity, mut state, sabotaged) in &mut pieces {
        if state.id() != PieceId(0) {
            continue;
        }
        let Some((phase, wanted)) = hold else {
            if sabotaged {
                commands.entity(entity).remove::<Sabotaged>();
            }
            continue;
        };
        state.show(phase);
        match (wanted, sabotaged) {
            (true, false) => {
                commands.entity(entity).insert(Sabotaged);
            }
            (false, true) => {
                commands.entity(entity).remove::<Sabotaged>();
            }
            _ => {}
        }
    }
}

fn set_window(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.resolution.set_scale_factor_override(Some(1.0));
    window.resolution.set(1920.0, 1080.0);
}

fn start_run(tour: Res<Tour>, mut map: ResMut<MapId>, mut mode: ResMut<Mode>, mut next: ResMut<NextState<GameState>>) {
    *map = tour.map;
    *mode = if std::env::var("ZOMBIES_TOUR_MODE").is_ok_and(|mode| mode.eq_ignore_ascii_case("gauntlet")) {
        Mode::Gauntlet
    } else {
        Mode::Classic
    };
    next.set(GameState::Playing);
}

/// In a Gauntlet tour, a dozen Boons for the Player once, so the HUD's corner has something in it.
fn give_boons(mode: Res<Mode>, mut done: Local<bool>, mut players: Query<&mut HeldBoons, With<LocalPlayer>>) {
    if *done || *mode != Mode::Gauntlet {
        return;
    }
    for mut held in &mut players {
        for boon in BOONS.iter().take(12) {
            held.add(boon);
        }
        *done = true;
    }
}

/// In a tour that asks for it, every Generator Held once, so every Zone is Powered.
fn hold_generators(tour: Res<Tour>, mut done: Local<bool>, mut generators: ResMut<Generators>) {
    if *done || !tour.power || !generators.on_map() {
        return;
    }
    for index in 0..generators.states().len() {
        generators.hold(index);
    }
    *done = true;
}

/// In a tour that asks for it, the Power on once, so the machines are lit.
fn throw_switch(tour: Res<Tour>, power: Option<ResMut<Power>>) {
    if let Some(mut power) = power
        && tour.switched
    {
        power.switch_on();
    }
}

/// A tour is no Run to keep: its Run Record is marked saved already, so quitting writes none. (No Cheat is used, so the
/// Run is not Tainted.)
fn keep_unrecorded(mut recorded: ResMut<crate::storage::records::RunRecorded>) {
    recorded.0 = true;
}

/// A teammate the tour stands in its views, and how far right of the middle.
#[derive(Component)]
struct TourTeammate(f32);

/// Stands the teammates `ZOMBIES_TOUR_TEAMMATES` asks for in front of the camera, side on by turns.
fn stand_teammates(
    mut commands: Commands,
    mut done: Local<bool>,
    camera: Option<Single<&GlobalTransform, With<PlayerCamera>>>,
    mut bodies: Query<(&TourTeammate, &mut Transform, &crate::players::teammate::Pose), Without<LocalPlayer>>,
    player: Option<Single<&Transform, (With<LocalPlayer>, Without<TourTeammate>)>>,
) {
    use crate::players::player::{MoveInput, PlayerName, Seat, Stance};
    use crate::players::teammate::{Action, HeldWeapon, Pose, Shots, Told};
    let (Some(camera), Some(player)) = (camera, player) else { return };
    if !*done {
        *done = true;
        let Ok(poses) = std::env::var("ZOMBIES_TOUR_TEAMMATES") else { return };
        let poses: Vec<&str> = poses.split(',').take(3).collect();
        let guns = [WeaponId::Galil, WeaponId::M1911, WeaponId::TrenchGun];
        for (i, name) in poses.iter().enumerate() {
            let mut pose = Pose::default();
            match *name {
                "stand" => {}
                "aim" => pose.aiming = true,
                "crouch" => pose.stance = Stance::Crouched,
                "prone" => pose.stance = Stance::Prone,
                "run" => pose.sprinting = true,
                "down" => pose.last_stand = true,
                "reload" => pose.action = Action::Reload,
                "revive" => pose.action = Action::Revive,
                other => panic!("ZOMBIES_TOUR_TEAMMATES={other}: stand, aim, crouch, prone, run, down, reload or revive"),
            }
            let id = if pose.last_stand { WeaponId::M1911 } else { guns[i] };
            commands.spawn((
                crate::state::InRun,
                TourTeammate((i as f32 - (poses.len() - 1) as f32 / 2.0) * 1.3),
                Player,
                Seat(i as u8 + 1),
                PlayerName(format!("P{}", i + 2)),
                (pose, Shots::default(), HeldWeapon { id, ..default() }, Told, MoveInput::default()),
                Transform::default(),
                Visibility::default(),
            ));
        }
        return;
    }
    let ahead = camera.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = ahead.cross(Vec3::Y);
    let floor = player.translation.y - Stance::Standing.half_height();
    for (at, mut transform, pose) in &mut bodies {
        let place = player.translation.with_y(floor + pose.feet_below_centre()) + ahead * 2.6 + right * at.0;
        // Facing the camera, turned a little so the Weapon shows.
        *transform = Transform::from_translation(place).looking_to(-ahead + right * 0.9, Vec3::Y);
    }
}

/// Hands the Player the Weapon `ZOMBIES_TOUR_WEAPON` names, once, well before the first shot.
fn give_weapon(tour: Res<Tour>, mut done: Local<bool>, player: Option<Single<Entity, With<LocalPlayer>>>, mut gifts: MessageWriter<GiveWeapon>) {
    let (Some((id, upgraded)), false, Some(player)) = (tour.weapon, *done, player) else { return };
    if tour.frames < 30 {
        return;
    }
    gifts.write(GiveWeapon { player: *player, id, upgraded });
    *done = true;
}

/// Where a tour Zombie stands, held there so a shot is steady: its place and the way it faces. Its height is left to the floor.
#[derive(Component, Debug, Clone, Copy)]
struct Stands {
    at: Vec2,
    facing: Quat,
}

/// Whether a `Requested::tag` is one of the tour's Zombies, and if so which slot.
fn tour_slot(requested: &Requested) -> Option<usize> {
    requested.tag?.checked_sub(ZOMBIE_TAG).filter(|&slot| slot < 64).map(|slot| slot as usize)
}

/// Where Zombie `slot` of `count` stands for a view: in front of the camera, spread across the picture, a little
/// nearer or further each.
fn zombie_place(view: View, slot: usize, count: usize) -> Vec3 {
    let (_, feet, at, ..) = view;
    let forward = Vec3::new(at.x - feet.x, 0.0, at.z - feet.z).normalize_or_zero();
    let right = forward.cross(Vec3::Y);
    let across = slot as f32 - (count as f32 - 1.0) / 2.0;
    let ahead = 4.5 + 1.1 * ((slot % 3) as f32) + 0.3 * count as f32;
    feet + forward * ahead + right * across * 1.6
}

/// With the view up, the previous view's Zombies gone and this one's asked for, once.
fn stand_zombies(
    mut commands: Commands,
    tour: Res<Tour>,
    mut last: Local<Option<usize>>,
    old: Query<(Entity, &Requested)>,
    mut requests: MessageWriter<SpawnZombie>,
) {
    let Some((count, kind)) = tour.zombies else { return };
    if tour.shot >= tour.views.len() || tour.frames < WARM_UP || tour.settle < ZOMBIES_AFTER || *last == Some(tour.shot) {
        return;
    }
    *last = Some(tour.shot);
    for (entity, requested) in &old {
        if tour_slot(requested).is_some() {
            commands.entity(entity).despawn();
        }
    }
    let kind = match kind {
        TourKind::Requested(kind) => kind,
        TourKind::Crawler => RequestedKind::Walker,
    };
    for slot in 0..count.min(64) {
        requests.write(SpawnZombie {
            kind,
            health_factor: 1.0,
            scale: 1.0,
            at: SpawnAt::Point(zombie_place(tour.views[tour.shot], slot, count)),
            holds_round: false,
            profile: SpawnProfile { detonates: false, ..SpawnProfile::default() },
            heavyweight: None,
            tag: Some(ZOMBIE_TAG + slot as u32),
            outside_cap: true,
        });
    }
}

/// A tour Zombie that has just spawned is told where it stands, from its slot, and a Crawler loses its legs.
/// Once it is up (a Riser climbs out first) it is held mid-swing, an arm or both overhead.
fn pose_zombies(
    mut commands: Commands,
    tour: Res<Tour>,
    new: Query<(Entity, &Requested), (With<Zombie>, Without<Stands>)>,
    posed: Query<(Entity, &Requested, Has<Rising>), (With<Stands>, Without<Shown>)>,
    mut gibs: MessageWriter<Gibbed>,
) {
    let Some((count, kind)) = tour.zombies else { return };
    let Some(&view) = tour.views.get(tour.shot) else { return };
    let (_, feet, ..) = view;
    for (entity, requested) in &new {
        let Some(slot) = tour_slot(requested) else { continue };
        let place = zombie_place(view, slot, count);
        let facing = Transform::from_translation(place).looking_at(Vec3::new(feet.x, place.y, feet.z), Vec3::Y).rotation;
        commands.entity(entity).insert(Stands { at: Vec2::new(place.x, place.z), facing });
        if kind == TourKind::Crawler {
            gibs.write(Gibbed { zombie: entity });
        }
    }
    for (entity, requested, rising) in &posed {
        if rising || kind == TourKind::Crawler {
            continue;
        }
        let slot = tour_slot(requested).unwrap_or(0);
        let arm = if slot % 3 == 2 { Swing::Both } else { Swing::Arm(slot % 2) };
        commands.entity(entity).insert(Shown(Activity::Swinging { progress: 0.55, arm }));
    }
}

/// Every tour Zombie back at its place after a step: they stand, facing the Player, and go nowhere.
fn hold_zombies(mut zombies: Query<(&mut Transform, &Stands), Without<Rising>>) {
    for (mut transform, stands) in &mut zombies {
        transform.translation.x = stands.at.x;
        transform.translation.z = stands.at.y;
        transform.rotation = stands.facing;
    }
}

/// No Zombies in the shots but the ones the tour stands there, and no harm to the Player.
fn clear(mut commands: Commands, mut players: Query<&mut Health, With<Player>>, zombies: Query<(Entity, Option<&Requested>), With<Zombie>>) {
    for mut health in &mut players {
        health.current = health.max;
    }
    for (zombie, requested) in &zombies {
        if !requested.is_some_and(|requested| tour_slot(requested).is_some()) {
            commands.entity(zombie).despawn();
        }
    }
}

fn shoot(
    mut commands: Commands,
    mut tour: ResMut<Tour>,
    mut doors: Query<&mut Visibility, With<Door>>,
    player: Single<Entity, With<LocalPlayer>>,
    mut body: Single<&mut Transform, (With<LocalPlayer>, Without<PlayerCamera>)>,
    mut camera: Query<&mut Transform, (With<PlayerCamera>, Without<LocalPlayer>)>,
    mut teleports: MessageWriter<Teleport>,
    mut exit: MessageWriter<AppExit>,
) {
    tour.frames += 1;
    if tour.frames < WARM_UP {
        return;
    }
    if tour.shot == tour.views.len() {
        tour.settle += 1;
        if tour.settle > SETTLE {
            exit.write(AppExit::Success);
        }
        return;
    }
    let (name, feet, at, pitch, doors_hidden) = tour.views[tour.shot];
    let facing = Transform::from_translation(feet).looking_at(Vec3::new(at.x, feet.y, at.z), Vec3::Y).rotation;
    body.rotation = facing;
    for mut transform in &mut camera {
        transform.rotation = Quat::from_rotation_x(pitch);
    }
    if tour.settle == 0 {
        teleports.write(Teleport { player: *player, feet, facing: Some(facing) });
        for mut visibility in &mut doors {
            *visibility = if doors_hidden { Visibility::Hidden } else { Visibility::Inherited };
        }
    }
    tour.settle += 1;
    let settle = if quarantine_hold(name).is_some() {
        QUARANTINE_SETTLE
    } else if tour.zombies.is_some_and(|(_, kind)| !kind.stands_at_once()) {
        ZOMBIE_SETTLE
    } else {
        SETTLE
    };
    if tour.settle < settle {
        return;
    }
    let path = format!("{}/{:02}-{name}.png", tour.dir, tour.shot);
    info!("tour: {path}");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    tour.settle = 0;
    tour.shot += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::shifting::PiecePhase;

    #[test]
    fn every_weapon_has_an_id_the_tour_can_name() {
        for id in WeaponId::ALL {
            assert_eq!(parse_weapon(&format!("{id:?}").to_ascii_lowercase()), (id, false));
        }
        assert_eq!(parse_weapon("raygun:upgraded"), (WeaponId::RayGun, true));
    }

    #[test]
    fn the_tours_zombies_default_to_walkers_and_name_every_kind() {
        assert_eq!(parse_zombies("4"), (4, TourKind::Requested(RequestedKind::Walker)));
        assert_eq!(parse_zombies("3:crawler"), (3, TourKind::Crawler));
        for (name, kind) in TOUR_KINDS {
            assert_eq!(parse_zombies(&format!("2:{name}")), (2, kind));
        }
    }

    #[test]
    fn the_tours_zombies_stand_in_front_of_the_camera_clear_of_the_player() {
        let view = view("test", (0.0, 1.0, 0.0), (0.0, -10.0), 0.0, false);
        for count in 1..=6 {
            for slot in 0..count {
                let place = zombie_place(view, slot, count);
                assert_eq!(place.y, 1.0);
                assert!(place.z < -4.0, "ahead of the Player, out of reach of a swing: {place}");
            }
        }
    }

    #[test]
    fn every_fire_hold_names_a_refinery_view_and_a_phase_its_line_has() {
        use crate::maps::fire::LinePhase;
        let held: Vec<_> = REFINERY.iter().filter_map(|&(name, ..)| fire_hold(name).map(|hold| (name, hold))).collect();
        assert_eq!(held.len(), 4, "flaring and shut, for the Blaze and the Valve");
        for (name, (line, phase)) in held {
            assert!(usize::from(line.0) < MapId::Refinery.layout().fuel_lines.len(), "{name}");
            match phase {
                LinePhase::Shut { elapsed } => assert!((0.0..=crate::tuning::SHUT_SECS).contains(&elapsed)),
                LinePhase::FlareUp { elapsed } => assert!((0.0..=crate::tuning::FLARE_UP_SECS).contains(&elapsed)),
                LinePhase::Lit => {}
            }
        }
        // The shots the ticket asks for are all there: a Blaze Lit, Flaring and Shut, a Valve close-up and the Furnace Blaze from the platform.
        for name in ["fire-rack-blaze-lit", "fire-rack-blaze-flaring", "fire-rack-blaze-shut", "fire-valve-lit", "fire-furnace-from-column-platform"] {
            assert!(REFINERY.iter().any(|&(view, ..)| view == name), "{name}");
        }
    }

    #[test]
    fn every_range_hold_names_an_archive_view_and_a_phase_the_great_range_has() {
        let piece = &MapId::Archive.layout().shifting[0];
        let held: Vec<_> = ARCHIVE.iter().filter_map(|&(name, ..)| range_hold(name).map(|hold| (name, hold))).collect();
        assert_eq!(held.len(), 4, "waiting, swinging, at rest and Sabotaged");
        for (name, (phase, _)) in held {
            let rests = match phase {
                PiecePhase::Rest(at) | PiecePhase::Cooling { at, .. } => vec![at],
                PiecePhase::Warning { from, to, .. } | PiecePhase::Waiting { from, to } | PiecePhase::Swinging { from, to, .. } => vec![from, to],
            };
            assert!(rests.iter().all(|&rest| usize::from(rest) < piece.rests.len()), "{name}: {phase:?}");
        }
        // Exactly one view shows the chain.
        assert_eq!(ARCHIVE.iter().filter(|&&(name, ..)| range_hold(name).is_some_and(|(_, sabotaged)| sabotaged)).count(), 1);
    }
}

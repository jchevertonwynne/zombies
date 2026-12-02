//! Every gameplay number lives here, so balancing never means hunting through systems.

use std::f32::consts::FRAC_PI_4;

use bevy::color::Color;
use bevy::math::Vec3;

use crate::weapons::arsenal::{
    Availability, Burn, Falloff, FireMode, Handling, Penetration, ReloadTime, Splash, WeaponClass, WeaponId,
    WeaponStats,
};

// Player
pub const PLAYER_RADIUS: f32 = 0.35;
pub const PLAYER_CAPSULE_LENGTH: f32 = 1.1;
pub const PLAYER_EYE_HEIGHT: f32 = 0.7; // above the capsule centre
// Faster than BO1 on purpose (playtest): walking just out-paces a Sprinter (5.5), and sprinting
// clearly escapes one while stamina lasts.
pub const PLAYER_WALK_SPEED: f32 = 6.5;
pub const PLAYER_SPRINT_SPEED: f32 = 9.0;
/// Flying with noclip (Developer mode): metres per second, and the multiple Sprint gives.
pub const NOCLIP_SPEED: f32 = 8.0;
pub const NOCLIP_SPRINT_MULT: f32 = 3.0;
pub const PLAYER_ACCELERATION: f32 = 60.0;
pub const PLAYER_JUMP_SPEED: f32 = 5.5;
pub const GRAVITY: f32 = 18.0;
/// Ground steeper than this (the up-component of its normal below it) is a wall, not floor.
/// The West Hall ramp is 0.89.
pub const PLAYER_GROUND_NORMAL_Y: f32 = 0.7;
/// How far below the Player's feet a step looks for floor to stay on. Covers walking down the
/// ramp at a sprint (about 7 cm a step) and stops well short of any drop.
pub const PLAYER_GROUND_PROBE: f32 = 0.1;
/// Radians of look per pixel of mouse motion at the default sensitivity.
pub const MOUSE_SENSITIVITY: f32 = 0.0025;

// Health
pub const PLAYER_MAX_HEALTH: f32 = 100.0;
pub const HEALTH_REGEN_DELAY_SECS: f32 = 3.0;
/// Seconds a regen takes from empty to full, whatever the max Health, so the rate scales with it.
pub const HEALTH_REGEN_FULL_SECS: f32 = 1.67;

// Sprint
pub const SPRINT_DURATION_SECS: f32 = 4.0;
/// Seconds to recharge a fully spent sprint (approx).
pub const SPRINT_RECHARGE_SECS: f32 = 2.0;

// Stance (all tuned by feel, per the Crouch and prone spec)
/// Seconds of the Stand↔Crouch transition.
pub const STANCE_CROUCH_SECS: f32 = 0.25;
/// The crouched eye's height above the feet.
pub const CROUCH_EYE_HEIGHT: f32 = 1.05;
/// The crouched capsule's length between its caps (with `PLAYER_RADIUS`, a 1.2 m body).
pub const CROUCH_COLLIDER_LENGTH: f32 = 0.5;
/// The crouched movement's factor on walk speed.
pub const CROUCH_SPEED_MULT: f32 = 0.65;
/// The Crouched Stance's factor on the hip spread, fresh and fully bloomed.
pub const CROUCH_SPREAD_MULT: f32 = 0.75;
/// Seconds of the Crouched↔Prone transition.
pub const STANCE_PRONE_SECS: f32 = 0.4;
/// Seconds of the Standing↔Prone transition, through Crouched.
pub const STANCE_PRONE_FROM_STAND_SECS: f32 = 0.6;
/// The prone eye's height above the feet.
pub const PRONE_EYE_HEIGHT: f32 = 0.35;
/// The prone body's height end to end: a short upright shape, `PLAYER_RADIUS` round with no length.
pub const PRONE_COLLIDER_HEIGHT: f32 = 0.7;
/// The prone Crawl's factor on walk speed. The Last Stand Crawl starts at the same value but
/// keeps its own constant, whose rules are Last Stand's alone.
pub const PRONE_SPEED_MULT: f32 = 0.15;
/// The Prone Stance's factor on the hip spread, fresh and fully bloomed.
pub const PRONE_SPREAD_MULT: f32 = 0.5;
/// How far up a prone Player can look, in radians above level. Looking down and turning stay free.
pub const PRONE_LOOK_UP_MAX: f32 = FRAC_PI_4;

// The Dive (all tuned by feel, per the Crouch and prone spec)
/// The Dive's lunge, in metres.
pub const DIVE_DISTANCE: f32 = 2.5;
/// About how long the Dive's airborne arc takes, in seconds.
pub const DIVE_FLIGHT_SECS: f32 = 0.5;
/// How hard the held direction steers a Dive in flight, in m/s². The lunge keeps its speed;
/// letting the keys go changes nothing.
pub const DIVE_STEER_ACCEL: f32 = 4.0;
/// Seconds after landing that the Dive's recovery blocks firing, aiming and stance changes.
pub const DIVE_RECOVERY_SECS: f32 = 0.4;
/// Seconds after landing before the next Dive, recovery included.
pub const DIVE_COOLDOWN_SECS: f32 = 1.0;

// Weapons
pub const STARTING_WEAPON: WeaponId = WeaponId::M1911;
/// Weapon slots the Player carries, before any stat entry adds more.
pub const WEAPON_SLOTS: u32 = 2;
/// How far a bullet reaches.
pub const HITSCAN_RANGE: f32 = 100.0;

/// Aiming narrows the FOV ×0.77 down iron sights and ×0.46 through a scope.
pub const ADS_FOV_IRON: f32 = 0.77;
pub const ADS_FOV_SCOPE: f32 = 0.46;
/// Seconds to bring the sights fully up, or down (approx).
pub const ADS_SECS: f32 = 0.2;
/// The share of the hip spread range (fresh to fully bloomed) each shot adds (approx).
pub const SPREAD_BLOOM_PER_SHOT: f32 = 0.25;
/// Seconds for a full bloom to settle back to fresh (approx).
pub const SPREAD_RECOVERY_SECS: f32 = 0.6;
pub const SPRINT_OUT_SECS: f32 = 0.3;
/// Sprint-out for LMGs and dual-wield.
pub const SPRINT_OUT_HEAVY_SECS: f32 = 0.45;
/// Extra Zombies a bullet passes through, by penetration tier.
pub const PENETRATION_SMALL: u32 = 1;
pub const PENETRATION_MEDIUM: u32 = 2;
pub const PENETRATION_LARGE: u32 = 4;
/// Damage kept for each Zombie a bullet has already passed through (approx).
pub const PENETRATION_DAMAGE_FACTOR: f32 = 0.75;

const fn inches(inches: f32) -> f32 {
    inches * 0.0254
}

const fn falloff(start_inches: f32, end_inches: f32) -> Falloff {
    Falloff {
        start: inches(start_inches),
        end: inches(end_inches),
    }
}

/// SMGs and pistols start falling off at 700–800 in; this takes the middle.
const FALLOFF_SHORT: Falloff = falloff(750.0, 1800.0);

/// The defaults every handling row starts from.
const HANDLING: Handling = Handling {
    class: WeaponClass::Pistol,
    raise_secs: 0.0,
    drop_secs: 0.0,
    hip_spread: (0.0, 0.0),
    aimed_spread: 0.0,
    ads_fov: Some(1.0),
    sprint_out_secs: SPRINT_OUT_SECS,
    move_speed: 1.0,
    falloff: Falloff::NONE,
};

// Weapon handling by class (Appendix A2, approx), in `WeaponClass` order. Spreads are in degrees.
pub const WEAPON_HANDLING: [Handling; 12] = [
    Handling {
        class: WeaponClass::Pistol,
        raise_secs: 0.55,
        drop_secs: 0.45,
        hip_spread: (3.0, 6.0),
        falloff: FALLOFF_SHORT,
        ..HANDLING
    },
    Handling {
        class: WeaponClass::DualWield,
        raise_secs: 0.3,
        drop_secs: 0.3,
        hip_spread: (4.0, 7.0),
        ads_fov: None,
        sprint_out_secs: SPRINT_OUT_HEAVY_SECS,
        falloff: FALLOFF_SHORT,
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Smg,
        raise_secs: 0.75,
        drop_secs: 0.5,
        hip_spread: (2.0, 5.0),
        ads_fov: Some(ADS_FOV_IRON),
        falloff: FALLOFF_SHORT,
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Rifle,
        raise_secs: 0.8,
        drop_secs: 0.6,
        hip_spread: (3.0, 7.0),
        ads_fov: Some(ADS_FOV_IRON),
        move_speed: 0.95,
        falloff: falloff(1600.0, 3000.0),
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Shotgun,
        raise_secs: 0.75,
        drop_secs: 0.6,
        // A2 gives 4–5 → 7–8 across the shotguns; this takes the middle.
        hip_spread: (4.5, 7.5),
        aimed_spread: 4.25,
        ads_fov: Some(ADS_FOV_IRON),
        falloff: falloff(256.0, 800.0),
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Sniper,
        raise_secs: 1.2,
        drop_secs: 0.9,
        hip_spread: (10.0, 15.0),
        ads_fov: Some(ADS_FOV_SCOPE),
        move_speed: 0.95,
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Lmg,
        raise_secs: 0.95,
        drop_secs: 0.65,
        hip_spread: (2.5, 7.0),
        ads_fov: Some(ADS_FOV_IRON),
        sprint_out_secs: SPRINT_OUT_HEAVY_SECS,
        move_speed: 0.85,
        falloff: falloff(1024.0, 2400.0),
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Launcher,
        raise_secs: 1.2,
        drop_secs: 1.05,
        hip_spread: (5.0, 6.0),
        aimed_spread: 1.7,
        ads_fov: Some(0.85),
        move_speed: 0.8,
        ..HANDLING
    },
    Handling {
        class: WeaponClass::RayGun,
        raise_secs: 0.8,
        drop_secs: 0.8,
        hip_spread: (1.0, 2.0),
        sprint_out_secs: 0.2,
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Thundergun,
        raise_secs: 1.1,
        drop_secs: 0.83,
        hip_spread: (2.0, 4.0),
        ..HANDLING
    },
    Handling {
        class: WeaponClass::Crossbow,
        raise_secs: 0.9,
        drop_secs: 0.75,
        hip_spread: (2.0, 4.0),
        ads_fov: Some(0.85),
        ..HANDLING
    },
    Handling {
        class: WeaponClass::BallisticKnife,
        raise_secs: 0.35,
        drop_secs: 0.35,
        ads_fov: Some(0.85),
        ..HANDLING
    },
];

/// Seconds between shots at a rate of fire.
const fn rpm(rounds_per_minute: f32) -> f32 {
    60.0 / rounds_per_minute
}

const fn reload(tactical: f32, empty: f32) -> ReloadTime {
    ReloadTime::Magazine { tactical, empty }
}

const fn shells(start: f32, per_bullet: f32, end: f32) -> ReloadTime {
    ReloadTime::PerBullet { start, per_bullet, end }
}

/// Semi-auto pistols and rifles are capped at 625 RPM.
const SEMI_CAP: f32 = rpm(625.0);
const SHOTGUN_PELLETS: u32 = 8;

/// The defaults every row starts from.
const ROW: WeaponStats = WeaponStats {
    id: WeaponId::M1911,
    name: "",
    class: WeaponClass::Pistol,
    fire: FireMode::Semi,
    availability: Availability::Box,
    damage_max: 0.0,
    damage_min: 0.0,
    pellets: 1,
    splash: None,
    burn: None,
    magazine: 0,
    reserve_max: 0,
    reserve_start: None,
    fire_interval: SEMI_CAP,
    reload: reload(0.0, 0.0),
    headshot: 1.0,
    neck: 1.0,
    torso: 1.0,
    penetration: Penetration::None,
    hip_spread: None,
    aimed_spread: None,
    ads_fov: None,
    falloff: None,
};

/// Snipers' multipliers beyond the head.
const SNIPER_NECK: f32 = 5.0;
const SNIPER_TORSO: f32 = 1.5;

/// Every base Weapon (Appendix A1), in `WeaponId` order. Splash radii are in metres.
/// Single-shot Weapons with no rate of fire listed can fire again as soon as their Reload ends.
pub const WEAPONS: [WeaponStats; 28] = [
    WeaponStats {
        id: WeaponId::M1911,
        name: "M1911",
        availability: Availability::Start,
        damage_max: 20.0,
        damage_min: 20.0,
        magazine: 8,
        reserve_max: 80,
        reserve_start: Some(32),
        reload: reload(1.63, 1.8),
        headshot: 3.5,
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Olympia,
        name: "Olympia",
        class: WeaponClass::Shotgun,
        availability: Availability::Wall(500),
        damage_max: 80.0,
        damage_min: 80.0,
        pellets: SHOTGUN_PELLETS,
        magazine: 2,
        reserve_max: 38,
        fire_interval: rpm(212.0),
        reload: reload(3.3, 3.9),
        penetration: Penetration::Small,
        aimed_spread: Some(5.5),
        falloff: Some(falloff(300.0, 900.0)),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::M14,
        name: "M14",
        class: WeaponClass::Rifle,
        availability: Availability::Wall(500),
        damage_max: 105.0,
        damage_min: 80.0,
        magazine: 8,
        reserve_max: 96,
        reload: reload(2.4, 3.45),
        headshot: 3.0,
        penetration: Penetration::Large,
        falloff: Some(falloff(1400.0, 2500.0)),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Mp40,
        name: "MP40",
        class: WeaponClass::Smg,
        fire: FireMode::Auto,
        availability: Availability::Wall(1000),
        damage_max: 100.0,
        damage_min: 60.0,
        magazine: 32,
        reserve_max: 192,
        fire_interval: rpm(536.0),
        reload: reload(2.3, 2.9),
        headshot: 4.0,
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::TrenchGun,
        name: "Trench Gun",
        class: WeaponClass::Shotgun,
        availability: Availability::Wall(1500),
        damage_max: 160.0,
        damage_min: 15.0,
        pellets: SHOTGUN_PELLETS,
        magazine: 6,
        reserve_max: 60,
        fire_interval: rpm(212.0),
        reload: shells(0.9, 0.6, 0.95),
        penetration: Penetration::Medium,
        aimed_spread: Some(5.5),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Ak74u,
        name: "AK-74u",
        class: WeaponClass::Smg,
        fire: FireMode::Auto,
        availability: Availability::Wall(1200),
        damage_max: 120.0,
        damage_min: 80.0,
        magazine: 20,
        reserve_max: 160,
        fire_interval: rpm(750.0),
        reload: reload(2.1, 2.8),
        headshot: 4.0,
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Cz75,
        name: "CZ75",
        damage_max: 150.0,
        damage_min: 100.0,
        magazine: 15,
        reserve_max: 135,
        reload: reload(1.63, 2.01),
        headshot: 3.5,
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Cz75DualWield,
        name: "CZ75 Dual Wield",
        class: WeaponClass::DualWield,
        damage_max: 150.0,
        damage_min: 100.0,
        magazine: 24, // 12 + 12
        reserve_max: 228,
        reload: reload(1.9, 2.2),
        headshot: 3.5,
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Python,
        name: "Python",
        damage_max: 1000.0,
        damage_min: 300.0,
        magazine: 6,
        reserve_max: 84,
        reload: ReloadTime::Revolver {
            start: 1.6,
            per_bullet: 0.65,
            empty: 1.0,
        },
        headshot: 3.5,
        penetration: Penetration::Medium,
        hip_spread: Some((2.0, 4.0)),
        falloff: Some(falloff(384.0, 1200.0)),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Spectre,
        name: "Spectre",
        class: WeaponClass::Smg,
        fire: FireMode::Auto,
        damage_max: 90.0,
        damage_min: 50.0,
        magazine: 30,
        reserve_max: 120,
        fire_interval: rpm(937.0),
        reload: reload(2.3, 3.0),
        headshot: 4.0,
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::G11,
        name: "G11",
        class: WeaponClass::Rifle,
        fire: FireMode::Burst(3),
        damage_max: 100.0,
        damage_min: 70.0,
        magazine: 48,
        reserve_max: 144,
        fire_interval: rpm(1250.0), // within a burst
        reload: reload(2.7, 3.85),
        headshot: 4.0,
        penetration: Penetration::Medium,
        ads_fov: Some(ADS_FOV_SCOPE),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Famas,
        name: "FAMAS",
        class: WeaponClass::Rifle,
        fire: FireMode::Auto,
        damage_max: 100.0,
        damage_min: 70.0,
        magazine: 30,
        reserve_max: 150,
        fire_interval: rpm(937.0),
        reload: reload(2.5, 3.3),
        headshot: 4.0,
        penetration: Penetration::Medium,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Aug,
        name: "AUG",
        class: WeaponClass::Rifle,
        fire: FireMode::Auto,
        damage_max: 140.0,
        damage_min: 90.0,
        magazine: 30,
        reserve_max: 270,
        fire_interval: rpm(937.0),
        reload: reload(2.6, 3.05),
        headshot: 4.0,
        penetration: Penetration::Medium,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Commando,
        name: "Commando",
        class: WeaponClass::Rifle,
        fire: FireMode::Auto,
        damage_max: 150.0,
        damage_min: 100.0,
        magazine: 30,
        reserve_max: 270,
        fire_interval: rpm(750.0),
        reload: reload(2.05, 2.55),
        headshot: 4.0,
        penetration: Penetration::Medium,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Galil,
        name: "Galil",
        class: WeaponClass::Rifle,
        fire: FireMode::Auto,
        damage_max: 150.0,
        damage_min: 100.0,
        magazine: 35,
        reserve_max: 315,
        fire_interval: rpm(750.0),
        reload: reload(2.8, 3.8),
        headshot: 4.0,
        penetration: Penetration::Medium,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::FnFal,
        name: "FN FAL",
        class: WeaponClass::Rifle,
        damage_max: 160.0, // approx
        damage_min: 130.0, // approx
        magazine: 20,
        reserve_max: 180,
        reload: reload(2.5, 3.1),
        headshot: 4.0,
        penetration: Penetration::Medium,
        hip_spread: Some((5.0, 9.0)),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Hs10,
        name: "HS-10",
        class: WeaponClass::Shotgun,
        damage_max: 160.0,
        damage_min: 15.0,
        pellets: SHOTGUN_PELLETS,
        magazine: 6,
        reserve_max: 36,
        fire_interval: rpm(341.0),
        reload: shells(1.35, 0.65, 1.0),
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Spas12,
        name: "SPAS-12",
        class: WeaponClass::Shotgun,
        damage_max: 160.0,
        damage_min: 15.0,
        pellets: SHOTGUN_PELLETS,
        magazine: 8,
        reserve_max: 32,
        fire_interval: rpm(312.0),
        reload: shells(1.5, 0.567, 1.0),
        penetration: Penetration::Small,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Dragunov,
        name: "Dragunov",
        class: WeaponClass::Sniper,
        damage_max: 300.0,
        damage_min: 300.0,
        magazine: 10,
        reserve_max: 40,
        fire_interval: rpm(234.0),
        reload: reload(2.95, 3.75),
        headshot: 10.0,
        neck: SNIPER_NECK,
        torso: SNIPER_TORSO,
        penetration: Penetration::Large,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::L96a1,
        name: "L96A1",
        class: WeaponClass::Sniper,
        damage_max: 500.0, // approx
        damage_min: 500.0, // approx
        magazine: 5,
        reserve_max: 45,
        fire_interval: 1.0, // bolt rechamber
        reload: reload(3.3, 3.5),
        headshot: 10.0,
        neck: SNIPER_NECK,
        torso: SNIPER_TORSO,
        penetration: Penetration::Large,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Rpk,
        name: "RPK",
        class: WeaponClass::Lmg,
        fire: FireMode::Auto,
        damage_max: 130.0,
        damage_min: 90.0,
        magazine: 100,
        reserve_max: 400,
        fire_interval: rpm(750.0),
        reload: reload(4.0, 5.5),
        headshot: 3.0,
        penetration: Penetration::Large,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Hk21,
        name: "HK21",
        class: WeaponClass::Lmg,
        fire: FireMode::Auto,
        damage_max: 150.0,
        damage_min: 110.0,
        magazine: 125,
        reserve_max: 500,
        fire_interval: rpm(536.0),
        reload: reload(3.75, 4.75),
        headshot: 3.0,
        penetration: Penetration::Large,
        ..ROW
    },
    WeaponStats {
        id: WeaponId::M72Law,
        name: "M72 LAW",
        class: WeaponClass::Launcher,
        damage_max: 2000.0, // approx
        damage_min: 2000.0, // approx
        splash: Some(Splash {
            max: 320.0, // approx
            min: 100.0, // approx
            radius: 5.7,
        }),
        magazine: 1,
        reserve_max: 20,
        fire_interval: 0.0,
        reload: reload(3.0, 3.0),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::ChinaLake,
        name: "China Lake",
        class: WeaponClass::Launcher,
        damage_max: 600.0,
        damage_min: 600.0,
        splash: Some(Splash {
            max: 600.0,
            min: 75.0,
            radius: 5.0,
        }),
        magazine: 2,
        reserve_max: 20,
        fire_interval: 2.05, // pump rechamber
        reload: shells(2.0, 1.0, 0.0),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::RayGun,
        name: "Ray Gun",
        class: WeaponClass::RayGun,
        damage_max: 1000.0,
        damage_min: 1000.0,
        splash: Some(Splash {
            max: 1500.0,
            min: 300.0,
            radius: 1.6,
        }),
        magazine: 20,
        reserve_max: 160,
        fire_interval: rpm(181.0),
        reload: reload(3.0, 3.0),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Thundergun,
        name: "Thundergun",
        class: WeaponClass::Thundergun,
        availability: Availability::LimitedBox,
        // Its damage is scripted by distance, not a number per bullet.
        magazine: 2,
        reserve_max: 12,
        fire_interval: 0.95,
        reload: reload(2.1, 2.0),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::Crossbow,
        name: "Crossbow",
        class: WeaponClass::Crossbow,
        availability: Availability::LimitedBox,
        damage_max: 750.0,
        damage_min: 750.0,
        // The bolt explodes 1.5 s after it sticks.
        splash: Some(Splash {
            max: 400.0,
            min: 75.0,
            radius: 5.0,
        }),
        magazine: 1,
        reserve_max: 12,
        fire_interval: 0.0,
        reload: reload(2.75, 2.75),
        ..ROW
    },
    WeaponStats {
        id: WeaponId::BallisticKnife,
        name: "Ballistic Knife",
        class: WeaponClass::BallisticKnife,
        availability: Availability::LimitedBox,
        damage_max: 500.0,
        damage_min: 500.0,
        magazine: 1,
        reserve_max: 4,
        fire_interval: 0.0,
        reload: reload(1.5, 1.5),
        headshot: 1.5,
        ..ROW
    },
];

/// A base row, for an upgraded row to start from: a dash in Appendix A3 means unchanged.
const fn base(id: WeaponId) -> WeaponStats {
    WEAPONS[id as usize]
}

/// The Hades' incendiary pellets (approx: A3 only says "burn damage").
pub const HADES_BURN: Burn = Burn {
    damage: 50.0,
    tick_secs: 0.5,
    secs: 3.0,
};

/// Every Weapon's hand-written Pack-a-Punch form (Appendix A3), in `WeaponId` order. Each row
/// starts from its base row and writes out what A3 changes; nothing is a multiplier.
pub const UPGRADED_WEAPONS: [WeaponStats; 28] = [
    WeaponStats {
        name: "Mustang & Sally",
        class: WeaponClass::DualWield,
        damage_max: 1000.0,
        damage_min: 1000.0,
        // Fires grenades. The splash radius is unverified.
        splash: Some(Splash {
            max: 1200.0, // approx
            min: 100.0,  // approx
            radius: 3.0, // approx
        }),
        magazine: 12, // 6 + 6
        reserve_max: 50,
        reserve_start: None,
        fire_interval: rpm(300.0),
        reload: reload(1.6, 1.6),
        penetration: Penetration::None,
        ..base(WeaponId::M1911)
    },
    WeaponStats {
        name: "Hades",
        damage_max: 200.0,
        damage_min: 200.0,
        pellets: 12,
        burn: Some(HADES_BURN),
        magazine: 2,
        reserve_max: 60,
        reload: reload(2.0, 2.5),
        ..base(WeaponId::Olympia)
    },
    WeaponStats {
        name: "Mnesia",
        damage_max: 200.0,
        damage_min: 150.0,
        headshot: 6.0,
        torso: 2.0,
        magazine: 16,
        reserve_max: 192,
        ..base(WeaponId::M14)
    },
    WeaponStats {
        name: "The Afterburner",
        damage_max: 200.0,
        damage_min: 120.0,
        headshot: 5.0,
        magazine: 64,
        reserve_max: 192,
        fire_interval: rpm(600.0),
        ..base(WeaponId::Mp40)
    },
    WeaponStats {
        name: "Gut Shot",
        damage_max: 300.0,
        damage_min: 300.0,
        magazine: 10,
        reserve_max: 60,
        // Two shells at a time: half the time per shell.
        reload: shells(0.9, 0.3, 0.95),
        ..base(WeaponId::TrenchGun)
    },
    WeaponStats {
        name: "AK-74fu2",
        damage_max: 190.0,
        damage_min: 140.0,
        headshot: 5.0,
        magazine: 40,
        reserve_max: 280,
        ..base(WeaponId::Ak74u)
    },
    WeaponStats {
        name: "Calamity",
        fire: FireMode::Auto,
        damage_max: 300.0,
        damage_min: 200.0,
        magazine: 20,
        reserve_max: 240,
        fire_interval: rpm(535.0),
        ..base(WeaponId::Cz75)
    },
    WeaponStats {
        name: "Calamity & Jane",
        fire: FireMode::Auto,
        damage_max: 300.0,
        damage_min: 200.0,
        magazine: 40, // 20 + 20
        reserve_max: 320,
        fire_interval: rpm(535.0),
        ..base(WeaponId::Cz75DualWield)
    },
    WeaponStats {
        name: "Cobra",
        damage_max: 1000.0,
        damage_min: 600.0,
        headshot: 3.0,
        magazine: 12,
        reserve_max: 96,
        // The whole cylinder at once.
        reload: reload(2.6, 2.6),
        ..base(WeaponId::Python)
    },
    WeaponStats {
        name: "Phantom",
        damage_max: 130.0,
        damage_min: 80.0,
        headshot: 5.0,
        magazine: 45,
        reserve_max: 225,
        ..base(WeaponId::Spectre)
    },
    WeaponStats {
        name: "G115 Generator",
        fire: FireMode::Auto,
        damage_max: 150.0,
        damage_min: 100.0,
        headshot: 5.0,
        magazine: 48,
        reserve_max: 288,
        ..base(WeaponId::G11)
    },
    WeaponStats {
        name: "G16-GL35",
        damage_max: 150.0,
        damage_min: 100.0,
        headshot: 5.0,
        magazine: 45,
        reserve_max: 225,
        ..base(WeaponId::Famas)
    },
    WeaponStats {
        // Its built-in Masterkey arrives with Underbarrels.
        name: "AUG-50M3",
        damage_max: 200.0,
        damage_min: 140.0,
        headshot: 5.0,
        magazine: 30,
        reserve_max: 390,
        ..base(WeaponId::Aug)
    },
    WeaponStats {
        name: "Predator",
        damage_max: 210.0,
        damage_min: 150.0,
        headshot: 4.0,
        magazine: 40,
        reserve_max: 360,
        reload: reload(1.7, 2.1),
        ..base(WeaponId::Commando)
    },
    WeaponStats {
        name: "Lamentation",
        damage_max: 220.0,
        damage_min: 150.0,
        headshot: 5.0,
        magazine: 35,
        reserve_max: 490,
        ..base(WeaponId::Galil)
    },
    WeaponStats {
        name: "EPC WN",
        fire: FireMode::Burst(3),
        damage_max: 240.0,
        damage_min: 180.0,
        headshot: 5.0,
        magazine: 30,
        reserve_max: 360,
        ..base(WeaponId::FnFal)
    },
    WeaponStats {
        name: "Typhoid & Mary",
        class: WeaponClass::DualWield,
        damage_max: 300.0,
        damage_min: 300.0,
        magazine: 16, // 8 + 8
        reserve_max: 80,
        fire_interval: rpm(340.0),
        // The whole Magazine at once.
        reload: reload(3.0, 3.4),
        // Still a shotgun at range.
        falloff: Some(WEAPON_HANDLING[WeaponClass::Shotgun as usize].falloff),
        ..base(WeaponId::Hs10)
    },
    WeaponStats {
        name: "SPAZ-24",
        fire: FireMode::Auto,
        damage_max: 300.0,
        damage_min: 300.0,
        magazine: 24,
        reserve_max: 72,
        // The whole Magazine at once (~1 s).
        reload: reload(1.0, 1.0),
        ..base(WeaponId::Spas12)
    },
    WeaponStats {
        name: "D115 Disassembler",
        damage_max: 1000.0,
        damage_min: 1000.0,
        torso: 3.0,
        magazine: 10,
        reserve_max: 80,
        ..base(WeaponId::Dragunov)
    },
    WeaponStats {
        // Its body multipliers are unverified, so it keeps the L96A1's.
        name: "L115 Isolator",
        damage_max: 1000.0,
        damage_min: 1000.0,
        magazine: 8,
        reserve_max: 72,
        ..base(WeaponId::L96a1)
    },
    WeaponStats {
        name: "R115 Resonator",
        damage_max: 180.0,
        damage_min: 130.0,
        magazine: 125,
        reserve_max: 500,
        ..base(WeaponId::Rpk)
    },
    WeaponStats {
        name: "H115 Oscillator",
        damage_max: 210.0,
        damage_min: 150.0,
        magazine: 150,
        reserve_max: 750,
        ..base(WeaponId::Hk21)
    },
    WeaponStats {
        name: "M72 Anarchy",
        fire: FireMode::Auto,
        damage_max: 3000.0, // approx
        damage_min: 3000.0, // approx
        splash: Some(Splash {
            max: 600.0, // approx
            min: 100.0, // approx
            radius: 5.7,
        }),
        magazine: 10,
        reserve_max: 40,
        fire_interval: rpm(56.0),
        reload: reload(3.0, 3.0),
        ..base(WeaponId::M72Law)
    },
    WeaponStats {
        name: "China Beach",
        damage_max: 1000.0, // approx
        damage_min: 1000.0, // approx
        splash: Some(Splash {
            max: 1000.0, // approx
            min: 75.0,   // approx
            radius: 5.0,
        }),
        magazine: 5,
        reserve_max: 40,
        // One Reload loads every grenade.
        reload: reload(1.0, 1.0),
        ..base(WeaponId::ChinaLake)
    },
    WeaponStats {
        name: "Porter's X2 Ray Gun",
        splash: Some(Splash {
            max: 2000.0,
            min: 300.0,
            radius: 1.6,
        }),
        magazine: 40,
        reserve_max: 200,
        ..base(WeaponId::RayGun)
    },
    WeaponStats {
        // Ammo only.
        name: "ZeusCannon",
        magazine: 4,
        reserve_max: 24,
        ..base(WeaponId::Thundergun)
    },
    WeaponStats {
        // Its 4 s fuse and Monkey Bomb pull are the bolt's (`AWFUL_LAWTON_FUSE_SECS`).
        name: "Awful Lawton",
        splash: Some(Splash {
            max: 2500.0,
            min: 225.0,
            radius: 5.0,
        }),
        ..base(WeaponId::Crossbow)
    },
    WeaponStats {
        name: "Krauss Refibrillator",
        damage_max: 1000.0,
        damage_min: 1000.0,
        headshot: 3.0,
        reserve_max: 9,
        reload: reload(0.75, 0.75),
        ..base(WeaponId::BallisticKnife)
    },
];

// Knife
pub const KNIFE_DAMAGE: f32 = 150.0;
pub const KNIFE_RANGE: f32 = 1.6;
pub const KNIFE_RADIUS: f32 = 0.3;
pub const KNIFE_COOLDOWN_SECS: f32 = 0.6;
/// The Bowie Knife's melee damage, in place of the Knife's.
pub const BOWIE_KNIFE_DAMAGE: f32 = 1000.0;

// Equipment
/// Frags the Player starts a Run with.
pub const FRAG_START: u32 = 2;
/// Frags given at the start of each Round after the first, up to the most carried.
pub const FRAG_PER_ROUND: u32 = 2;
pub const FRAG_MAX: u32 = 4;
/// Seconds from pulling the pin to the blast; cooking spends it in the hand.
pub const FRAG_FUSE_SECS: f32 = 3.5;
pub const FRAG_SPLASH: Splash = Splash {
    max: 300.0, // approx
    min: 75.0,  // approx
    radius: inches(256.0), // approx
};
/// Claymores a bought Claymore wall gives, and refills to every Round.
pub const CLAYMORE_PER_ROUND: u32 = 2;
/// A Zombie this close (96 in), inside the front cone and in sight, sets a Claymore off.
pub const CLAYMORE_TRIGGER_RANGE: f32 = 2.4;
/// The whole width of a Claymore's front cone, in degrees.
pub const CLAYMORE_TRIGGER_CONE_DEGREES: f32 = 70.0;
/// Seconds from a Claymore being set off to its blast.
pub const CLAYMORE_DELAY_SECS: f32 = 0.4;
pub const CLAYMORE_SPLASH: Splash = Splash {
    max: 200.0,
    min: 50.0,
    radius: 5.0,
};
/// Taking the Monkey Bomb from the Mystery Box fills the Tactical slot to this. It never refills by Round.
pub const MONKEY_BOMB_CARRY: u32 = 3;
/// Seconds from a Monkey Bomb landing to its blast.
pub const MONKEY_BOMB_FUSE_SECS: f32 = 8.0;
/// The most Zombies one Monkey Bomb pulls, and how far away they can be.
pub const MONKEY_BOMB_LURE_MAX: usize = 96;
pub const MONKEY_BOMB_LURE_RANGE: f32 = 39.0;
pub const MONKEY_BOMB_SPLASH: Splash = Splash {
    max: 5000.0,
    min: 450.0,
    radius: 2.5,
};
/// A thrown Monkey Bomb that never lands (out of the Map) is cleaned up after this long.
pub const MONKEY_BOMB_LOST_SECS: f32 = 10.0;
/// How fast Equipment leaves the hand, and the upward lift added to the throw (approx).
pub const EQUIPMENT_THROW_SPEED: f32 = 14.0;
pub const EQUIPMENT_THROW_LIFT: f32 = 3.0;
/// Seconds a frag takes to come up into the hand while it cooks.
pub const COOK_RAISE_SECS: f32 = 0.25;
/// Seconds an overarm throw takes, and how far (0 to 1) through it the frag or Monkey Bomb leaves
/// the hand.
pub const THROW_SECS: f32 = 0.55;
pub const THROW_RELEASE_AT: f32 = 0.4;
/// Seconds planting a Claymore takes, and how far through it the hand lets go.
pub const PLANT_SECS: f32 = 0.8;
pub const PLANT_RELEASE_AT: f32 = 0.6;
/// How far ahead of the camera a throw is aimed at, so it flies to the crosshair from the hand.
pub const THROW_AIM_DISTANCE: f32 = 20.0;
/// The least fuse a frag has left once it leaves the hand, after the wind-up burned some.
pub const FRAG_MIN_FUSE_SECS: f32 = 0.1;
/// The radius of a thrown frag or Monkey Bomb's collider.
pub const THROWN_RADIUS: f32 = 0.08;
/// How much of its speed a thrown frag or Monkey Bomb keeps off a bounce (approx).
pub const THROWN_RESTITUTION: f32 = 0.3;
/// The Player's own explosive costs this flat amount while their Health is above it, and full
/// damage at or below it.
pub const SELF_EXPLOSIVE_DAMAGE: f32 = 75.0;

// Projectiles
/// The M72 LAW's rocket flies straight at this speed (approx).
pub const LAW_ROCKET_SPEED: f32 = 60.0;
/// The China Lake's grenade leaves at this speed and drops under gravity (approx).
pub const CHINA_LAKE_GRENADE_SPEED: f32 = 30.0;
/// A projectile that hits nothing bursts in the air after this long.
pub const PROJECTILE_LIFETIME_SECS: f32 = 5.0;
/// On a client, a thrown or launched thing the Host has said goes up flies for show until its
/// burst arrives, and is let go of after this long if none does.
pub const COSMETIC_FLIGHT_SECS: f32 = 12.0;
/// A burst the Host reports ends the nearest thing flying for show within this many metres.
pub const COSMETIC_BURST_MATCH_METRES: f32 = 6.0;
/// On a client, a burst the Host reports this near a blast the shooter already heard is that
/// blast.
pub const HEARD_BLAST_MATCH_METRES: f32 = 0.05;
/// How fast a Wonder Weapon's shot is drawn flying on a machine that did not fire it (it is
/// instant on the Host).
pub const COSMETIC_WONDER_SPEED: f32 = 90.0;

// Special Box Weapons
/// The Thundergun's blast hits every Zombie in sight inside a cylinder this long and this wide
/// (radius) along the Player's aim.
pub const THUNDERGUN_RANGE: f32 = 30.0;
pub const THUNDERGUN_RADIUS: f32 = 4.6;
/// Under this distance the blast kills outright; beyond it, it knocks down for
/// `THUNDERGUN_KNOCKDOWN_DAMAGE`. It never makes Crawlers.
pub const THUNDERGUN_KILL_RANGE: f32 = 12.0;
pub const THUNDERGUN_KNOCKDOWN_DAMAGE: f32 = 30.0;
/// How long a knocked-down Zombie lies before it gets up (approx).
pub const THUNDERGUN_KNOCKDOWN_SECS: f32 = 1.5;
/// How fast the blast flings a Zombie it knocks down, slowing to a stop as it lies (approx).
pub const THUNDERGUN_FLING_SPEED: f32 = 8.0;
/// The Crossbow's bolt explodes this long after it sticks; the Awful Lawton's waits longer and
/// pulls Zombies like a Monkey Bomb meanwhile.
pub const CROSSBOW_FUSE_SECS: f32 = 1.5;
pub const AWFUL_LAWTON_FUSE_SECS: f32 = 4.0;
/// The Knife's melee damage while the Ballistic Knife (or the Krauss Refibrillator) is in hand,
/// without and with the Bowie Knife.
pub const BALLISTIC_KNIFE_MELEE_DAMAGE: f32 = 500.0;
pub const BALLISTIC_KNIFE_BOWIE_MELEE_DAMAGE: f32 = 1000.0;
pub const KRAUSS_MELEE_DAMAGE: f32 = 1000.0;
pub const KRAUSS_BOWIE_MELEE_DAMAGE: f32 = 1500.0;
/// How close the Player walks to a stuck blade to pick it back up (approx).
pub const BALLISTIC_KNIFE_PICKUP_RANGE: f32 = 1.5;

// Zombie
pub const ZOMBIE_RADIUS: f32 = 0.35;
pub const ZOMBIE_CAPSULE_LENGTH: f32 = 0.8;
pub const ZOMBIE_HEAD_RADIUS: f32 = 0.2;
// Zombie hit areas (box sizes, width × height × depth). They decide the hit zone, so damage and kill Points.
// Torso and legs span the body capsule's full diameter both ways, so no edge shot slips through.
pub const ZOMBIE_ARM_SIZE: Vec3 = Vec3::new(0.12, 0.12, 0.6);
pub const ZOMBIE_LEG_SIZE: Vec3 = Vec3::new(0.35, 0.55, 0.7);
/// Each leg's sideways offset from the Zombie's centre.
pub const ZOMBIE_LEG_OFFSET: f32 = 0.175;
/// The torso fills the gap between the legs and the neck, so only its width and depth are set.
pub const ZOMBIE_TORSO_WIDTH: f32 = 0.7;
pub const ZOMBIE_TORSO_DEPTH: f32 = 0.7;
pub const ZOMBIE_NECK_SIZE: Vec3 = Vec3::new(0.22, 0.12, 0.22);
pub const ZOMBIE_WALK_SPEED: f32 = 1.5;
pub const ZOMBIE_JOG_SPEED: f32 = 3.5;
pub const ZOMBIE_SPRINT_SPEED: f32 = 5.5;
/// Centre-to-centre distance at which a Zombie starts (and lands) a swing.
pub const ZOMBIE_REACH: f32 = 1.2;
pub const ZOMBIE_WIND_UP_SECS: f32 = 0.5;
/// After a Zombie's swipe lands, that Zombie can't hit the Player again for this long.
pub const ZOMBIE_HIT_COOLDOWN_SECS: f32 = 0.4;
/// Two swipes Down a Player without Juggernog.
pub const ZOMBIE_SWIPE_DAMAGE: f32 = 60.0;
/// Hit Grace: after a Zombie-family melee hit lands on a Player, no Zombie-family melee hurts
/// them for this long, so a pile-up can't land two swipes at once. Explosions, Traps and fire
/// still do. Tuned by feel; no Perk, Boon or Pact changes it.
pub const HIT_GRACE_SECS: f32 = 0.5;
/// The height above the Player's feet that melee and reach-through sight rays aim at, whatever
/// their Stance, so knee-high cover never shields a Player from a swipe. A standing Player's
/// capsule centre sits exactly this high, so against them nothing changes.
pub const SWIPE_CHEST_HEIGHT: f32 = 0.9;
pub const ZOMBIE_FALL_SECS: f32 = 0.4;
pub const ZOMBIE_CORPSE_SECS: f32 = 2.0;

// Crawlers
/// An explosive hit a normal Zombie survives, of at least this share of its pre-hit health, has
/// a `CRAWLER_GIB_CHANCE` chance of blowing its legs off.
pub const CRAWLER_GIB_MIN_FRACTION: f32 = 0.1;
pub const CRAWLER_GIB_CHANCE: f64 = 0.5;
pub const CRAWLER_SPEED: f32 = 1.0;
/// A Crawler's body is a ball this big, so it's about 0.6 m tall and the Player can jump over it.
pub const CRAWLER_RADIUS: f32 = 0.3;
/// The length of a Crawler's lying body between its rounded ends.
pub const CRAWLER_BODY_LENGTH: f32 = 0.6;
/// A Crawler never tears Planks: it waits for an open Barrier, then climbs in over this long.
pub const CRAWLER_VAULT_SECS: f32 = 2.0;
/// Waiting this long at a planked Barrier counts as stuck.
pub const CRAWLER_PLANKED_STUCK_SECS: f32 = 10.0;

// Navigation and spawning
/// Seconds between a Zombie's re-plans, or `ZOMBIE_REPATH_FAR_SECS` beyond `ZOMBIE_REPATH_FAR_DIST` of the Player.
pub const ZOMBIE_REPATH_SECS: f32 = 0.25;
pub const ZOMBIE_REPATH_FAR_SECS: f32 = 1.0;
pub const ZOMBIE_REPATH_FAR_DIST: f32 = 30.0;
/// Seconds between a Zombie picking which Player to go after. Each pick plans a route to every
/// Player who is up, which costs more than the one re-plan a Zombie makes every
/// `ZOMBIE_REPATH_SECS`, so it's as slow as the slowest of those, `ZOMBIE_REPATH_FAR_SECS`: a
/// pick always lands on a re-plan, and a Train can still pass between Players within a second.
/// A Zombie whose Player goes down picks again at once.
pub const ZOMBIE_RETARGET_SECS: f32 = 1.0;
/// How close (horizontally) a Zombie gets to a path node before heading for the next one.
pub const ZOMBIE_WAYPOINT_REACH: f32 = 0.6;
/// A walking Zombie looks ahead along its route this often (a Zombie's own period varies by up to
/// half again, so they drift apart rather than all casting on one frame), and skips to the
/// furthest of the next `ZOMBIE_LOOK_AHEAD_NODES` waypoints it has a clear walk to.
pub const ZOMBIE_LOOK_AHEAD_SECS: f32 = 0.3;
pub const ZOMBIE_LOOK_AHEAD_NODES: usize = 3;
/// At a node where the route turns right round, a Zombie counts it reached this much further out
/// (scaled by the turn, and only with a clear walk on to the next node), and bends its steering
/// towards the next node over that distance, so it arcs through the turn.
pub const ZOMBIE_CORNER_REACH: f32 = 1.4;
/// The furthest a Zombie's own sideways offset moves it off the line to a node, where there's
/// room to walk it (seeded per Zombie, so a Train doesn't file along the node line).
pub const ZOMBIE_SIDE_OFFSET: f32 = 0.7;
/// The most the Player's feet can be above or below a Zombie's for it to steer straight at them.
/// More than the Props a Player can clamber onto (up to about 1.2 m), so one standing on a crate
/// or the sandbags is swiped from beside it, and far less than the Balcony's 4 m, which is a
/// separate floor reached by the ramp.
pub const ZOMBIE_DIRECT_MAX_RISE: f32 = 1.2;
/// The most the floor may rise between two samples a Zombie's straight walk is checked at: about
/// a step, which a ramp or a flight of steps never beats. More is a Ledge, a crate or a table it
/// would only push against, so it takes the path nodes round instead. A drop is always fine.
pub const ZOMBIE_STEP_UP: f32 = 0.3;
/// How far apart along a straight walk the floor under it is sampled.
pub const ZOMBIE_FLOOR_SAMPLE: f32 = 0.25;
/// A Zombie stopped short of its target by a table, a Ledge or a crate still walks straight at it
/// if that leaves it within this share of its reach, to swipe across, rather than going round.
pub const ZOMBIE_CLOSE_IN_SHARE: f32 = 0.9;
/// Separation steering: Zombies closer than this push apart, by up to this weight of their stride.
pub const ZOMBIE_SEPARATION_DIST: f32 = 1.0;
pub const ZOMBIE_SEPARATION_WEIGHT: f32 = 0.6;
/// Seconds a Riser takes to climb out of the ground; it can be shot but can't attack meanwhile.
pub const ZOMBIE_RISE_SECS: f32 = 1.5;
/// Seconds a Zombie takes to stand up out of Shallow Water at a Wading Point: a little slower than
/// a Riser, which has dirt to push through but no water to stand up in.
pub const ZOMBIE_WADE_RISE_SECS: f32 = 2.0;
/// Stuck cleanup: a Zombie that makes no progress for `ZOMBIE_CLEANUP_SECS` despawns and goes
/// back into the Horde. So does one whose route to its Player is over `ZOMBIE_CLEANUP_DIST` long
/// and that hasn't closed in on them for `ZOMBIE_LOST_SECS`, or for as long as it takes to walk
/// `ZOMBIE_LOST_DIST` if that's longer (a Crawler's leash is the longest). A Zombie that keeps
/// moving along its route is never lost to distance alone.
pub const ZOMBIE_CLEANUP_DIST: f32 = 40.0;
pub const ZOMBIE_CLEANUP_SECS: f32 = 10.0;
pub const ZOMBIE_LOST_SECS: f32 = 30.0;
pub const ZOMBIE_LOST_DIST: f32 = 60.0;
/// Out of Bounds: how far below its Map's lowest floor anyone has fallen once they're out.
pub const OUT_OF_BOUNDS_DROP: f32 = 3.0;
/// A new Zombie comes from a Spawn Point this near a Player when any in an Active Zone is, so it
/// isn't lost far off and cleaned up before it arrives. Comfortably inside `ZOMBIE_CLEANUP_DIST`.
pub const ZOMBIE_SPAWN_MAX_DIST: f32 = 35.0;
/// Moving this far counts as progress for the stuck rule.
pub const ZOMBIE_PROGRESS_DIST: f32 = 1.0;
/// Seconds a Zombie takes to climb in through a Barrier with no Planks left. It can be shot
/// meanwhile, and a vault that has started always completes.
pub const ZOMBIE_VAULT_SECS: f32 = 1.0;
/// The longest a Zombie waits, still in its window pose, between the window clearing and its
/// vault starting. Each Zombie rolls its own from 0 up to this, so those freed together don't
/// climb in lockstep.
pub const ZOMBIE_VAULT_DELAY_SECS: f32 = 0.15;
/// How many ways a walking Zombie can vault; each holds one for its whole vault.
pub const ZOMBIE_VAULT_VARIATIONS: u8 = 3;

// Barriers
/// A window's Sill: solid wall from the floor up to this height, which a Zombie climbs over. BO1's
/// Sills sit at about 0.9–1.0 m, recalled rather than checked, so tune by feel.
pub const WINDOW_SILL_HEIGHT: f32 = 0.9;
/// The top of a window's opening, above the floor. The opening runs from the Sill up to here.
pub const WINDOW_HEIGHT: f32 = 2.2;
/// Planks on every Barrier. They never repair themselves.
pub const BARRIER_PLANKS: u8 = 6;
/// Places outside each window a Zombie can tear at it from; extra Zombies wait outside.
pub const BARRIER_ATTACK_SPOTS: usize = 3;
/// Each attack spot tears one Plank this often, independently of the others.
pub const ZOMBIE_PLANK_TEAR_SECS: f32 = 1.5;
/// A reach-through swipe hits for `ZOMBIE_SWIPE_DAMAGE` with this chance per swing, planked or not.
pub const BARRIER_SWIPE_CHANCE: f64 = 0.5;
/// A Zombie at a window can swipe the Player only within this distance of the Zombie (90 in)…
pub const BARRIER_SWIPE_PLAYER_DIST: f32 = 2.3;
/// …and this distance of the Barrier (51 in).
pub const BARRIER_SWIPE_WINDOW_DIST: f32 = 1.3;
/// Holding Use puts one Plank back per `BARRIER_REBUILD_SECS`, paying `BARRIER_REBUILD_POINTS`.
pub const BARRIER_REBUILD_SECS: f32 = 1.0;
pub const BARRIER_REBUILD_POINTS: u64 = 10;
/// A rebuilt Plank slides into its slot from inside the room over `PLANK_SLIDE_SECS`, starting
/// `PLANK_SLIDE_FROM` metres back from the window.
pub const PLANK_SLIDE_SECS: f32 = 0.25;
pub const PLANK_SLIDE_FROM: f32 = 1.1;
/// How long the rebuild hand takes to come up when the Use key goes down at a Barrier, and to go
/// away again when it's let go.
pub const REBUILD_HAND_SECS: f32 = 0.2;
/// A bought Wall Weapon's copy lifts off the chalk toward the Player over `WALL_LIFT_SECS`, this
/// many metres of the way.
pub const WALL_LIFT_SECS: f32 = 0.4;
pub const WALL_LIFT_REACH: f32 = 0.7;
/// An ammo buy plays its pose on the held Weapon for this long: a quick tilt and a magazine slap.
pub const AMMO_BUY_SECS: f32 = 0.45;
/// The Round cap on rebuild Points: `min(BARRIER_REBUILD_CAP_PER_ROUND × round, BARRIER_REBUILD_CAP_MAX)`.
pub const BARRIER_REBUILD_CAP_PER_ROUND: u64 = 50;
pub const BARRIER_REBUILD_CAP_MAX: u64 = 500;

// Rounds
pub const ZOMBIE_HEALTH_START: u64 = 150;
/// Added each Round through Round 9.
pub const ZOMBIE_HEALTH_PER_ROUND: u64 = 100;
/// From Round 10, `health += floor(health × growth)` each Round.
pub const ZOMBIE_HEALTH_GROWTH: f64 = 0.1;
/// Solo Horde: `HORDE_BASE + int(HORDE_SOLO_BONUS × multiplier)`.
pub const HORDE_BASE: u32 = 24;
pub const HORDE_SOLO_BONUS: f64 = 3.0;
/// Each Player past the first adds this much to the Horde bonus's multiplier:
/// `HORDE_BASE + int((N − 1) × HORDE_COOP_PER_PLAYER × m)`.
pub const HORDE_COOP_PER_PLAYER: f64 = 6.0;
/// Horde scale for Rounds 1–5.
pub const HORDE_EARLY_SCALE: [f64; 5] = [0.25, 0.3, 0.5, 0.7, 0.9];
/// The Alive Cap through Round `ALIVE_CAP_GROWTH_FROM_ROUND`, and the floor Solo plays on.
pub const ALIVE_CAP: u32 = 24;
/// The floor a Co-op Run's Alive Cap holds up until the Round ramp passes it.
pub const ALIVE_CAP_COOP: u32 = 32;
/// The Alive Cap starts growing the Round after this one.
pub const ALIVE_CAP_GROWTH_FROM_ROUND: u32 = 10;
/// Added to the Alive Cap each Round past `ALIVE_CAP_GROWTH_FROM_ROUND`.
pub const ALIVE_CAP_PER_ROUND: u32 = 2;
/// The most the Round's Alive Cap grows to, from Round 22.
pub const ALIVE_CAP_MAX: u32 = 48;
/// Speed roll: `rand[base, base + SPREAD]`, base 1 in Round 1, else `(round − 1) × PER_ROUND`.
pub const SPEED_ROLL_PER_ROUND: u32 = 8;
pub const SPEED_ROLL_SPREAD: u32 = 34;
/// Rolls up to this are Walkers; up to `SPEED_ROLL_JOGGER_MAX` Joggers; above that Sprinters.
pub const SPEED_ROLL_WALKER_MAX: u32 = 35;
pub const SPEED_ROLL_JOGGER_MAX: u32 = 70;
/// Rounds in which the Horde's last Zombie sprints.
pub const LAST_ZOMBIE_SPRINT_ROUNDS: std::ops::RangeInclusive<u32> = 4..=9;
pub const SPAWN_DELAY_START_SECS: f32 = 2.0;
pub const SPAWN_DELAY_FACTOR: f32 = 0.95;
pub const SPAWN_DELAY_MIN_SECS: f32 = 0.08;
pub const INTERMISSION_SECS: f32 = 10.0;

// Hellhounds
/// The first Hellhound Round is drawn uniformly from these Rounds…
pub const HELLHOUND_FIRST_ROUNDS: std::ops::RangeInclusive<u32> = 5..=7;
/// …then each next one comes this many Rounds after the last, drawn uniformly.
pub const HELLHOUND_ROUND_GAPS: std::ops::RangeInclusive<u32> = 4..=5;
/// A Hellhound Round's Horde: `HELLHOUND_HORDE_EARLY` for the first `HELLHOUND_HORDE_EARLY_ROUNDS`
/// Hellhound Rounds, then `HELLHOUND_HORDE`.
pub const HELLHOUND_HORDE_EARLY: u32 = 6;
pub const HELLHOUND_HORDE_EARLY_ROUNDS: u32 = 2;
pub const HELLHOUND_HORDE: u32 = 8;
// (each is per Player: a Hellhound Round's Horde is N times these)
/// Hounds alive at once in a Hellhound Round, for each Player who is up (at least 1 in all).
pub const HELLHOUND_ALIVE_PER_PLAYER: u32 = 2;
/// The wait before a Hellhound Round's first hound.
pub const HELLHOUND_FIRST_SPAWN_SECS: f32 = 7.0;
/// Seconds between hounds in Hellhound Round #1, #2, #3 and #4 on.
pub const HELLHOUND_SPAWN_GAPS_SECS: [f32; 4] = [3.0, 2.5, 2.0, 1.5];
/// Hounds come in at Hellhound Spawn Points this far from the Player.
pub const HELLHOUND_SPAWN_MIN_DIST: f32 = 10.0;
pub const HELLHOUND_SPAWN_MAX_DIST: f32 = 25.0;
/// The lightning strike before a hound arrives; it can't be hurt, move or bite meanwhile.
pub const HELLHOUND_TELEGRAPH_SECS: f32 = 1.5;
/// Hound health in Hellhound Round #1, #2, #3 and #4 on.
pub const HELLHOUND_HEALTH: [f32; 4] = [400.0, 900.0, 1300.0, 1600.0];
pub const HELLHOUND_BITE_DAMAGE: f32 = 40.0;
/// Centre-to-centre distance at which a hound starts (and lands) a bite.
pub const HELLHOUND_REACH: f32 = 2.5;
/// Bites land this far apart while the Player stays in reach.
pub const HELLHOUND_BITE_SECS: f32 = 1.0;
/// The snap before a bite lands (invented); it's part of `HELLHOUND_BITE_SECS`.
pub const HELLHOUND_BITE_WIND_UP_SECS: f32 = 0.2;
/// Invented.
pub const HELLHOUND_SPEED: f32 = 7.0;
/// A hound's body is a ball this big, so it stands about 0.7 m tall.
pub const HELLHOUND_RADIUS: f32 = 0.35;
/// Mixed hounds: from each listed Round, this share of normal spawns are hounds instead.
pub const HELLHOUND_MIXED_CHANCE: [(u32, f64); 3] = [(16, 0.01), (21, 0.02), (31, 0.03)];
/// The most mixed hounds alive at once.
pub const HELLHOUND_MIXED_MAX_ALIVE: u32 = 2;
/// Hounds called in around a point (the Teleporter's) land between these distances from it (approx).
pub const HELLHOUND_AROUND_MIN_DIST: f32 = 2.0;
pub const HELLHOUND_AROUND_MAX_DIST: f32 = 5.0;

// Napalm and Shrieker, sharing one special slot
/// The first Napalm Round is drawn uniformly from these Rounds; after each Napalm's death the next
/// comes this many Rounds later.
pub const NAPALM_FIRST_ROUNDS: std::ops::RangeInclusive<u32> = 5..=7;
pub const NAPALM_ROUND_GAPS: std::ops::RangeInclusive<u32> = 1..=2;
/// Likewise for the Shrieker.
pub const SHRIEKER_FIRST_ROUNDS: std::ops::RangeInclusive<u32> = 4..=7;
pub const SHRIEKER_ROUND_GAPS: std::ops::RangeInclusive<u32> = 1..=3;
/// A special spawns once this share of the Horde has spawned, drawn uniformly each Round.
pub const SPECIAL_SPAWN_HORDE_FRACTION: std::ops::RangeInclusive<f64> = 0.25..=0.75;
/// A special never rises this close to the Player.
pub const SPECIAL_SPAWN_MIN_DIST: f32 = 5.0;
pub const NAPALM_RISE_SECS: f32 = 1.5;
pub const SHRIEKER_RISE_SECS: f32 = 1.0;
/// Health as a multiple of the Round's Zombie health.
pub const NAPALM_HEALTH_MULTIPLIER: f32 = 4.0;
pub const SHRIEKER_HEALTH_MULTIPLIER: f32 = 2.5;
pub const NAPALM_SWIPE_DAMAGE: f32 = 60.0;
/// A Napalm self-detonates with the Player within this far horizontally and vertically…
pub const NAPALM_DETONATE_HORIZONTAL: f32 = 2.3;
pub const NAPALM_DETONATE_VERTICAL: f32 = 1.3;
/// …at least this long after it spawned, after this wind-up.
pub const NAPALM_DETONATE_MIN_AGE_SECS: f32 = 2.0;
pub const NAPALM_WIND_UP_SECS: f32 = 0.75;
/// A Napalm's explosion hurts the Player in sight: `NAPALM_BLAST_CLOSE_DAMAGE` under
/// `NAPALM_BLAST_CLOSE_DIST`, `NAPALM_BLAST_MID_DAMAGE` out to `NAPALM_BLAST_MID_DIST`, then falling
/// to `NAPALM_BLAST_FAR_DAMAGE` at `NAPALM_BLAST_FAR_DIST`.
pub const NAPALM_BLAST_CLOSE_DIST: f32 = 2.3;
pub const NAPALM_BLAST_CLOSE_DAMAGE: f32 = 250.0;
pub const NAPALM_BLAST_MID_DIST: f32 = 3.8;
pub const NAPALM_BLAST_MID_DAMAGE: f32 = 100.0;
pub const NAPALM_BLAST_FAR_DIST: f32 = 10.2;
pub const NAPALM_BLAST_FAR_DAMAGE: f32 = 50.0;
/// Shellshock from a Napalm's blast: the longest at its centre, the shortest at its edge.
pub const NAPALM_SHELLSHOCK_SECS: std::ops::RangeInclusive<f32> = 1.5..=3.0;
/// The blast kills every Zombie in sight within this.
pub const NAPALM_KILL_RADIUS: f32 = 6.35;
/// The heat tint shows within this of a living Napalm.
pub const NAPALM_HEAT_DIST: f32 = 10.2;
/// Fire pools: on death, `NAPALM_DEATH_POOL_DAMAGE` to the Player every `NAPALM_POOL_TICK_SECS`
/// for `NAPALM_DEATH_POOL_SECS`; on spawn, `NAPALM_SPAWN_POOL_DAMAGE` for `NAPALM_SPAWN_POOL_SECS`.
pub const NAPALM_POOL_RADIUS: f32 = 2.0;
pub const NAPALM_POOL_TICK_SECS: f32 = 0.5;
pub const NAPALM_DEATH_POOL_SECS: f32 = 20.0;
pub const NAPALM_DEATH_POOL_DAMAGE: f32 = 40.0;
pub const NAPALM_SPAWN_POOL_SECS: f32 = 6.0;
pub const NAPALM_SPAWN_POOL_DAMAGE: f32 = 10.0;
/// Zombies walking into a fire pool burn and die, at most this many burning at once…
pub const NAPALM_POOL_MAX_BURNING: usize = 6;
/// …after burning this long (invented).
pub const NAPALM_POOL_BURN_SECS: f32 = 1.0;
/// A Player's kill of a Napalm pays this on top of its kill Points.
pub const NAPALM_KILL_BONUS: u64 = 300;
/// A Shrieker screams with the Player within this far horizontally and vertically, in front of
/// it (the dot of its facing with the way to the Player at least `SHRIEKER_SCREAM_MIN_DOT`)…
pub const SHRIEKER_SCREAM_HORIZONTAL: f32 = 7.6;
pub const SHRIEKER_SCREAM_VERTICAL: f32 = 1.8;
pub const SHRIEKER_SCREAM_MIN_DOT: f32 = 0.4;
/// …after this wind-up, then waits this long, drawn uniformly, before the next.
pub const SHRIEKER_WIND_UP_SECS: f32 = 0.5;
pub const SHRIEKER_COOLDOWN_SECS: std::ops::RangeInclusive<f32> = 6.0..=10.0;
/// A scream blurs the Player's view and shakes it.
pub const SHRIEKER_BLUR_SECS: f32 = 4.0;
pub const SHRIEKER_SHAKE_SECS: f32 = 3.0;
/// How far the view shakes at first, in metres (invented).
pub const SHRIEKER_SHAKE_AMPLITUDE: f32 = 0.05;
/// The death scream kills every Zombie in sight within this, after a delay drawn uniformly.
pub const SHRIEKER_DEATH_SCREAM_RADIUS: f32 = 12.2;
pub const SHRIEKER_DEATH_SCREAM_DELAY_SECS: std::ops::RangeInclusive<f32> = 0.0..=1.0;
/// A Shrieker pays hit Points on every this-many-th hit only.
pub const SHRIEKER_HIT_POINTS_EVERY: u32 = 2;
/// Seconds between a Shrieker's idle gasps, drawn uniformly.
pub const SHRIEKER_IDLE_SECS: std::ops::RangeInclusive<f32> = 2.0..=4.0;
// The Sapper
/// The first Sapper Round is drawn uniformly from these Rounds; each time one appears the next is
/// due this many Rounds later, drawn uniformly.
pub const SAPPER_FIRST_ROUNDS: std::ops::RangeInclusive<u32> = 8..=10;
pub const SAPPER_ROUND_GAPS: std::ops::RangeInclusive<u32> = 4..=6;
/// The Dam brings its Sappers sooner and more often: the first in one of these Rounds, the rest
/// this many Rounds apart.
pub const DAM_SAPPER_FIRST_ROUNDS: std::ops::RangeInclusive<u32> = 6..=8;
pub const DAM_SAPPER_ROUND_GAPS: std::ops::RangeInclusive<u32> = 3..=5;
/// The announcer's warning plays this long before the Sapper comes through its window.
pub const SAPPER_WARNING_SECS: f32 = 2.0;
/// Health as a multiple of the Round's Zombie health, with no cap.
pub const SAPPER_HEALTH_MULTIPLIER: f32 = 8.0;
/// Its helmet comes off once it has lost this share of its max health; until then a Headshot
/// counts as a body hit.
pub const SAPPER_HELMET_FRACTION: f32 = 0.15;
pub const SAPPER_SPEED: f32 = 4.5;
/// The slam: `SAPPER_SLAM_DAMAGE` to a Player within `SAPPER_SLAM_REACH` in a
/// `SAPPER_SLAM_ARC_DEGREES` arc in front of it, after the wind-up, then the cooldown.
pub const SAPPER_SLAM_DAMAGE: f32 = 150.0;
pub const SAPPER_SLAM_REACH: f32 = 3.0;
pub const SAPPER_SLAM_ARC_DEGREES: f32 = 60.0;
pub const SAPPER_SLAM_WIND_UP_SECS: f32 = 0.8;
pub const SAPPER_SLAM_COOLDOWN_SECS: f32 = 2.5;
/// A Sabotage takes this long. Damage doesn't interrupt it; a stun starts it over.
pub const SAPPER_SABOTAGE_SECS: f32 = 3.0;
/// How long the Sapper works on a Held Generator before it's Lost. A stun pauses it.
pub const SAPPER_TAKE_GENERATOR_SECS: f32 = 8.0;
/// How close to a system it must stand to Sabotage it (invented).
pub const SAPPER_SABOTAGE_REACH: f32 = 3.0;
/// Holding the Use key on a Sabotaged system restores it for this.
pub const SAPPER_RESTORE_PRICE: u64 = 2000;
/// A Player's kill of the Sapper pays this on top of its kill Points.
pub const SAPPER_KILL_BONUS: u64 = 500;
/// The Thundergun stuns it for this long instead of killing or knocking it down.
pub const SAPPER_THUNDERGUN_STUN_SECS: f32 = 1.5;
/// An Ammo Mod proc that would kill it deals this share of its max health instead.
pub const SAPPER_AMMO_MOD_HEALTH_FRACTION: f32 = 0.05;
/// A Knife kill roll (none in Classic) deals this share of its max health instead of killing it.
pub const SAPPER_KNIFE_KILL_HEALTH_FRACTION: f32 = 0.02;
/// Dead Wire stuns it for this long as well.
pub const SAPPER_DEAD_WIRE_STUN_SECS: f32 = 1.0;
/// Stuck this long without progress toward its goal, it's moved to the path node nearest its
/// target instead of being cleaned up.
pub const SAPPER_STUCK_SECS: f32 = 10.0;
/// Seconds between its footsteps while it walks (invented).
pub const SAPPER_STEP_SECS: f32 = 0.55;
// Nova Crawlers
/// After Power, this share of normal spawns are Nova Crawlers instead, with at most
/// `NOVA_CRAWLER_MAX_ALIVE` alive and none on Hellhound Rounds.
pub const NOVA_CRAWLER_SPAWN_CHANCE: f64 = 0.10;
pub const NOVA_CRAWLER_MAX_ALIVE: u32 = 6;
/// A Nova Crawler's health, as a share of a normal Zombie's in the same Round.
pub const NOVA_CRAWLER_HEALTH_MULT: f32 = 0.75;
pub const NOVA_CRAWLER_SWIPE_DAMAGE: f32 = 45.0;
pub const NOVA_CRAWLER_SPEED: f32 = 4.0;
/// A Nova Crawler's body is a ball this big, so it's about 0.6 m tall.
pub const NOVA_CRAWLER_RADIUS: f32 = 0.3;
/// Seconds a Nova Crawler takes to drop from its Vent to the floor; it can be shot meanwhile.
pub const NOVA_VENT_DROP_SECS: f32 = 1.0;
/// How far above the floor a Vent opens.
pub const NOVA_VENT_HEIGHT: f32 = 3.5;
/// A bullet killing blow bursts a gas cloud this big, lasting this long, that blurs the Player
/// inside it.
pub const NOVA_GAS_RADIUS: f32 = 3.2;
pub const NOVA_GAS_SECS: f32 = 7.0;
/// How strongly the gas blurs the Player's view while they stand in it (invented).
pub const NOVA_GAS_BLUR_STRENGTH: f32 = 0.6;
/// The burst Shellshocks the Player within this distance, for `NOVA_SHELLSHOCK_SECS`, and kills
/// other Zombies within it (Unpaid).
pub const NOVA_BLAST_RADIUS: f32 = 2.4;
pub const NOVA_SHELLSHOCK_SECS: f32 = 2.5;

// Shellshock
/// The Player moves at this factor of their speed while Shellshocked.
pub const SHELLSHOCK_SPEED_MULT: f32 = 0.5;
/// Every other sound plays at this factor of its volume while Shellshocked: the muffled mix
/// (invented).
pub const SHELLSHOCK_MUFFLE_GAIN: f32 = 0.3;
/// How strongly the Shellshock overlay blurs the view (invented).
pub const SHELLSHOCK_OVERLAY_STRENGTH: f32 = 1.0;

// Audio (per-cue gains live beside the audio code)
/// At most this many idle Zombie vocals play at once, the nearest Zombies first.
pub const IDLE_VOCAL_CAP: usize = 6;
/// Seconds between one Zombie's idle vocals, by what it is (invented): a Walker moans slowly, a
/// Sprinter shrieks often.
pub const WALKER_IDLE_SECS: std::ops::RangeInclusive<f32> = 5.0..=9.0;
pub const JOGGER_IDLE_SECS: std::ops::RangeInclusive<f32> = 3.0..=6.0;
pub const SPRINTER_IDLE_SECS: std::ops::RangeInclusive<f32> = 1.5..=3.5;
pub const CRAWLER_IDLE_SECS: std::ops::RangeInclusive<f32> = 4.0..=8.0;
pub const NOVA_CRAWLER_IDLE_SECS: std::ops::RangeInclusive<f32> = 2.0..=4.0;
pub const HELLHOUND_IDLE_SECS: std::ops::RangeInclusive<f32> = 2.0..=4.0;
/// A Zombie due a vocal with no voice free tries again this soon (invented).
pub const IDLE_VOCAL_RETRY_SECS: f32 = 0.5;
/// At most this many voices of one gunshot cue sound at once, the Player's own and every
/// teammate's together. A clip that outlasts its fire interval would otherwise stack its tails
/// over each new shot's attack (#422); past the cap the oldest voice is cut (invented).
pub const GUNSHOT_MAX_VOICES: usize = 4;
/// A voice cut by the cap fades out over this long, so it ends without a click (invented).
pub const GUNSHOT_CUT_FADE_SECS: f32 = 0.03;
/// A powered Perk machine plays its jingle this often, at random within the range.
pub const PERK_JINGLE_SECS: std::ops::RangeInclusive<f32> = 120.0..=240.0;
/// The heartbeat loops while the Player's Health is below this fraction of its max.
pub const LOW_HEALTH_FRACTION: f32 = 0.4;

// Fog
/// The Player's fog, linear from start to end.
pub const FOG_START: f32 = 10.0;
pub const FOG_END: f32 = 45.0;
/// The fog pulls in to this for a Hellhound Round (approx)…
pub const HELLHOUND_FOG_START: f32 = 3.0;
pub const HELLHOUND_FOG_END: f32 = 20.0;
/// …moving at this many metres a second (approx).
pub const FOG_PULL_SPEED: f32 = 8.0;
/// On a roofed Map the fog's colour follows the Zone the eye is in, closing on its target at this
/// rate a second (about 0.5 s to settle, #327).
pub const FOG_COLOUR_RATE: f32 = 6.0;

// Darkness
/// The ambient light's brightness on a Map without Darkness.
pub const AMBIENT_BRIGHTNESS: f32 = 120.0;
/// On a Map with Darkness, the black fog is linear from start to end (#283).
pub const DARK_FOG_START: f32 = 8.0;
pub const DARK_FOG_END: f32 = 40.0;
/// A chalk outline in a Dark Zone glows this much (#283).
pub const CHALK_GLOW: f32 = 0.25;
/// Every other chalk outline glows this faintly, so a Wall Weapon reads across a dusk room (#336).
pub const CHALK_FAINT_GLOW: f32 = 0.06;
/// A lamp's full intensity, in lumens.
pub const LAMP_INTENSITY: f32 = 400_000.0;
/// A roofed Map's lamp is a downward spot of this many lumens, as `LAMP_INTENSITY` is for a point
/// lamp (#327).
pub const SPOT_LAMP_INTENSITY: f32 = 1_500_000.0;
/// A spot lamp's cone, in radians from straight down to its edge.
pub const SPOT_LAMP_CONE: f32 = 1.45;
/// How many spot lamps cast shadows: the ones nearest the eye (#327; cut to 2 if the bench needs).
pub const SHADOWED_LAMPS: usize = 2;
/// Every point of a roofed Zone's floor, clear of the walls, is within about this many metres
/// across the plan of a lamp in its Zone (#327).
#[cfg(test)]
pub const LAMP_REACH: f32 = 6.5;
/// How much of its Zone's constant-colour light probe a roofed room gets, in cd/m2 (#327).
pub const INDOOR_PROBE_BRIGHTNESS: f32 = 90.0;
/// A Zone's lamps fade up over this long as it goes lit (#283)…
pub const LAMP_FADE_UP_SECS: f32 = 1.2;
/// …and drop over this long as it goes Dark (invented: "faster").
pub const LAMP_FADE_DOWN_SECS: f32 = 0.3;
/// On the way up they stutter down to this fraction of their light, this often over the fade
/// (invented).
pub const LAMP_FLICKER_DIP: f32 = 0.15;
pub const LAMP_FLICKER_RATE: f32 = 47.0;
/// They dip while the sine of the level times `LAMP_FLICKER_RATE` is below this.
pub const LAMP_FLICKER_BELOW: f32 = -0.3;
/// Every Player's Weapon Light: a torch-wide spot, always on, casting shadows (#283; the intensity,
/// in lumens, and colour from the prototype).
pub const WEAPON_LIGHT_INTENSITY: f32 = 900_000.0;
pub const WEAPON_LIGHT_COLOR: Color = Color::srgb(1.0, 0.95, 0.85);
pub const WEAPON_LIGHT_RANGE: f32 = 30.0;
/// The cone, in radians. A spot's lumens set its centre's brightness whatever the angle, so widening it
/// (0.12/0.30 before) leaves the centre as bright and spreads the light wider.
pub const WEAPON_LIGHT_INNER_ANGLE: f32 = 0.2;
pub const WEAPON_LIGHT_OUTER_ANGLE: f32 = 0.42;
/// How far ahead of the eye a Weapon Light sits: past the longest view model's muzzle, so it never
/// lights the Weapon it's on.
pub const WEAPON_LIGHT_AHEAD: f32 = 1.3;
/// How far short of a wall within that reach it comes in, so it never lights the far side.
pub const WEAPON_LIGHT_WALL_GAP: f32 = 0.1;
/// The Weapon Light's spill back onto the local Player's own Weapon: a faint, shadowless point
/// light at the eye, so in a Dark Zone the view model (and the sights under the crosshair) reads
/// as a dim Weapon and not a black block over the middle of the screen (#587). In lumens.
pub const WEAPON_SPILL_INTENSITY: f32 = 400.0;
/// How far the spill reaches: past the view model, but short of a wall's far side (the eye is
/// never nearer a wall than `PLAYER_RADIUS`, and a wall is 0.4 m thick).
pub const WEAPON_SPILL_RANGE: f32 = 0.7;

// Points
pub const STARTING_POINTS: u64 = 500;
/// Paid for each hit a Zombie survives. The killing hit pays kill Points only.
pub const POINTS_PER_HIT: u64 = 10;
pub const POINTS_LIMB_KILL: u64 = 50;
pub const POINTS_TORSO_KILL: u64 = 60;
pub const POINTS_NECK_KILL: u64 = 70;
pub const POINTS_HEADSHOT_KILL: u64 = 100;
pub const POINTS_KNIFE_KILL: u64 = 130;

// Doors
pub const DOOR_PRICE_START_WEST: u64 = 750;
pub const DOOR_PRICE_START_EAST: u64 = 750;
pub const DOOR_PRICE_WEST_DINING: u64 = 1000;
pub const DOOR_PRICE_EAST_POWER: u64 = 1000;
pub const DOOR_PRICE_DINING_POWER: u64 = 1250;
pub const DOOR_PRICE_START_YARD: u64 = 1000;
pub const DOOR_PRICE_YARD_DINING: u64 = 1250;
/// The south wing: into the Passage and the Tunnel from the rooms above, and through the
/// Storeroom between the Workshop and the Generator Room.
pub const DOOR_PRICE_DINING_PASSAGE: u64 = 1000;
pub const DOOR_PRICE_POWER_TUNNEL: u64 = 1000;
pub const DOOR_PRICE_WORKSHOP_STOREROOM: u64 = 1250;
pub const DOOR_PRICE_STOREROOM_GENERATOR: u64 = 1250;
/// The Quarry's Doors, dearer the higher the climb: out of the Pump House, up the ramp to the
/// Rail Yard, into the Crusher Shed, up the steps to the Winding House, through to the Offices,
/// and out to the Headframe.
pub const DOOR_PRICE_PUMP_FLOOR: u64 = 750;
pub const DOOR_PRICE_FLOOR_RAIL_YARD: u64 = 1000;
pub const DOOR_PRICE_RAIL_YARD_CRUSHER: u64 = 1000;
pub const DOOR_PRICE_RAIL_YARD_WINDING: u64 = 1250;
pub const DOOR_PRICE_WINDING_OFFICES: u64 = 1000;
pub const DOOR_PRICE_WINDING_HEADFRAME: u64 = 1500;
/// The Quarry's side ways: into the Loading Dock off the pit, into the foot of the Incline, and
/// off its landings into the Crusher Shed and the Offices.
pub const DOOR_PRICE_FLOOR_DOCK: u64 = 750;
pub const DOOR_PRICE_FLOOR_INCLINE: u64 = 1000;
pub const DOOR_PRICE_INCLINE_CRUSHER: u64 = 1000;
pub const DOOR_PRICE_INCLINE_OFFICES: u64 = 1250;
/// The Village's Doors: out of the Inn either way, into the Bakery, along the High Street past
/// the barricades, and through each building between the street and its lane. The buildings at
/// the far ends, the Mill with the Power and the Church with Pack-a-Punch, cost most to get into
/// from the street.
pub const DOOR_PRICE_INN_MARKET: u64 = 750;
pub const DOOR_PRICE_INN_BACK_LANE: u64 = 750;
pub const DOOR_PRICE_MARKET_BAKERY: u64 = 1000;
pub const DOOR_PRICE_BAKERY_BACK_LANE: u64 = 750;
pub const DOOR_PRICE_MARKET_WEST_END: u64 = 1000;
pub const DOOR_PRICE_MARKET_EAST_END: u64 = 1000;
pub const DOOR_PRICE_WEST_END_SMITHY: u64 = 1000;
pub const DOOR_PRICE_SMITHY_MILL_LANE: u64 = 1000;
pub const DOOR_PRICE_WEST_END_MILL: u64 = 1250;
pub const DOOR_PRICE_MILL_MILL_LANE: u64 = 1000;
pub const DOOR_PRICE_EAST_END_SCHOOLHOUSE: u64 = 1000;
pub const DOOR_PRICE_SCHOOLHOUSE_CHURCH_LANE: u64 = 1000;
pub const DOOR_PRICE_EAST_END_CHURCH: u64 = 1250;
pub const DOOR_PRICE_CHURCH_CHURCH_LANE: u64 = 1000;
/// The Dam's Doors: off the Crest Road either way, down into the dark, round the two loops of the
/// Control Room, and the foot ring along the toe that closes them.
pub const DOOR_PRICE_CREST_TOWER_HEAD: u64 = 750;
pub const DOOR_PRICE_CREST_GATEHOUSE: u64 = 750;
pub const DOOR_PRICE_TOWER_HEAD_GATE_SHAFT: u64 = 1000;
pub const DOOR_PRICE_GATE_SHAFT_INTAKE: u64 = 1000;
pub const DOOR_PRICE_GATEHOUSE_SPILLWAY_GALLERY: u64 = 1000;
pub const DOOR_PRICE_SPILLWAY_GALLERY_STAIR: u64 = 1000;
pub const DOOR_PRICE_INTAKE_CONTROL: u64 = 1250;
pub const DOOR_PRICE_SPILLWAY_GALLERY_CONTROL: u64 = 1250;
pub const DOOR_PRICE_CONTROL_PENSTOCK: u64 = 1000;
pub const DOOR_PRICE_PENSTOCK_TURBINE_HALL: u64 = 1250;
pub const DOOR_PRICE_TURBINE_HALL_SWITCHGEAR: u64 = 1000;
pub const DOOR_PRICE_TURBINE_HALL_DRAINAGE: u64 = 1000;
pub const DOOR_PRICE_DRAINAGE_INTAKE: u64 = 1250;
pub const DOOR_PRICE_SPILLWAY_STAIR_DRAINAGE: u64 = 1000;
/// The Cove's Doors, by the Zones they join: the shore's three, the stairs up through the town
/// and the Headland's. The Power Door into the Sea Cave has no price. The cheapest way to the Power
/// is Strand, Fish Market, Piazza, Chapel, Lighthouse Yard, Lighthouse: 5500.
pub const DOOR_PRICE_STRAND_BOATHOUSE: u64 = 750;
pub const DOOR_PRICE_STRAND_FISH_MARKET: u64 = 750;
pub const DOOR_PRICE_STRAND_SHINGLE: u64 = 1000;
pub const DOOR_PRICE_BOATHOUSE_TAVERNA: u64 = 1000;
pub const DOOR_PRICE_FISH_MARKET_TAVERNA: u64 = 1000;
pub const DOOR_PRICE_FISH_MARKET_LOWER_LANE: u64 = 750;
pub const DOOR_PRICE_SHINGLE_LOWER_LANE: u64 = 1000;
pub const DOOR_PRICE_LOWER_LANE_WASHHOUSE: u64 = 1000;
pub const DOOR_PRICE_WASHHOUSE_CHAPEL: u64 = 1250;
pub const DOOR_PRICE_FISH_MARKET_PIAZZA: u64 = 1250;
pub const DOOR_PRICE_CHAPEL_PIAZZA: u64 = 1000;
pub const DOOR_PRICE_PIAZZA_UPPER_LANE: u64 = 1000;
pub const DOOR_PRICE_UPPER_LANE_PENSIONE: u64 = 1000;
pub const DOOR_PRICE_UPPER_LANE_BATTERY: u64 = 1250;
pub const DOOR_PRICE_CHAPEL_LIGHTHOUSE_YARD: u64 = 1250;
pub const DOOR_PRICE_YARD_KEEPERS_COTTAGE: u64 = 1000;
pub const DOOR_PRICE_KEEPERS_COTTAGE_BATTERY: u64 = 1000;
pub const DOOR_PRICE_YARD_LIGHTHOUSE: u64 = 1250;
/// The Polder's bought Doors, by the Zones they join: D1-D23 of the layout. The Power Doors (PD1-PD3)
/// have no price. The cheapest way to the Power is Town Square, Lock Yard, Herring Quay, Dyke Road,
/// Pumping Station over the Market and Herring Bridges: 5500.
pub const DOOR_PRICE_BREWERY_WINDMILL: u64 = 1250;
pub const DOOR_PRICE_CHEESE_MARKET_ALMSHOUSE_COURT: u64 = 1000;
pub const DOOR_PRICE_CHEESE_MARKET_SHIPYARD: u64 = 1250;
pub const DOOR_PRICE_CHEESE_MARKET_TOLL_QUAY: u64 = 1000;
pub const DOOR_PRICE_CUSTOMS_HOUSE_COAL_YARD: u64 = 1000;
pub const DOOR_PRICE_CUSTOMS_HOUSE_SHIPYARD: u64 = 1000;
pub const DOOR_PRICE_DYKE_ROAD_PUMPING_STATION: u64 = 1500;
pub const DOOR_PRICE_HERRING_QUAY_CUSTOMS_HOUSE: u64 = 1000;
pub const DOOR_PRICE_HERRING_QUAY_DYKE_ROAD: u64 = 1500;
pub const DOOR_PRICE_HERRING_QUAY_WAREHOUSE: u64 = 1000;
pub const DOOR_PRICE_LOCK_YARD_HERRING_QUAY: u64 = 1250;
pub const DOOR_PRICE_SHIPYARD_COAL_YARD: u64 = 1250;
pub const DOOR_PRICE_TOLL_QUAY_CUSTOMS_HOUSE: u64 = 1250;
pub const DOOR_PRICE_TOLL_QUAY_SHIPYARD: u64 = 1000;
pub const DOOR_PRICE_TOWN_SQUARE_ALMSHOUSE_COURT: u64 = 1000;
pub const DOOR_PRICE_TOWN_SQUARE_CHEESE_MARKET: u64 = 750;
pub const DOOR_PRICE_TOWN_SQUARE_LOCK_YARD: u64 = 1250;
pub const DOOR_PRICE_TOWN_SQUARE_WEIGH_HOUSE: u64 = 750;
pub const DOOR_PRICE_WAREHOUSE_LOCK_YARD: u64 = 1000;
pub const DOOR_PRICE_WEIGH_HOUSE_BREWERY: u64 = 1000;
pub const DOOR_PRICE_WEIGH_HOUSE_WAREHOUSE: u64 = 1000;
pub const DOOR_PRICE_WINDMILL_DYKE_ROAD: u64 = 1250;
pub const DOOR_PRICE_WINDMILL_WAREHOUSE: u64 = 1000;

// Buying
/// How far from a Buyable's use point the Player can buy it, height included.
pub const USE_RANGE: f32 = 2.0;
/// How far off the crosshair a Buyable's use point can be and still be bought.
pub const USE_ANGLE: f32 = 45.0_f32.to_radians();
/// How near a Barrier's inside face the Player must be to rebuild it, looking anywhere.
pub const BARRIER_REBUILD_RANGE: f32 = 2.5;
/// A Door's range override: its use point sits mid-Door, so this reaches the Door's full width.
pub const DOOR_USE_RANGE: f32 = USE_RANGE + 1.2;
/// An opening Door shakes for this long, then sinks into the floor over `DOOR_SINK_SECS`.
pub const DOOR_SHAKE_SECS: f32 = 0.25;
/// How long an opening Door takes to sink out of sight.
pub const DOOR_SINK_SECS: f32 = 0.6;
/// How far an opening Door sinks: a little more than its height, so it ends fully underground.
pub const DOOR_SINK_DEPTH: f32 = 3.2;
/// How far an opening Door shakes side to side, at most.
pub const DOOR_SHAKE_AMPLITUDE: f32 = 0.04;
pub const CANT_AFFORD_FLASH_SECS: f32 = 0.5;
/// An ammo buy costs half the Wall Weapon's price, rounded up to a multiple of this.
pub const AMMO_PRICE_STEP: u64 = 10;
/// The Dining Room's frag wall, which fills the Lethal slot to the most carried.
pub const FRAG_WALL_PRICE: u64 = 250;
/// The Power Room's Claymore wall and the Balcony's Bowie Knife are one-time buys.
pub const CLAYMORE_WALL_PRICE: u64 = 1000;
pub const BOWIE_KNIFE_WALL_PRICE: u64 = 3000;

/// An Upgraded Weapon's ammo buy, whatever its wall price.
pub const PAP_AMMO_PRICE: u64 = 4500;

// Pack-a-Punch
pub const PAP_PRICE: u64 = 5000;
/// How long the machine works on a Weapon before it can be taken.
pub const PAP_PROCESS_SECS: f32 = 3.0;
/// Seconds the Weapon takes to slide into the machine's slot, and again to slide back out.
pub const PAP_SLIDE_SECS: f32 = 0.6;
/// How long the Upgraded Weapon waits to be taken before it's lost, with no refund.
pub const PAP_PICKUP_SECS: f32 = 15.0;
/// Seconds after a Player takes a Weapon out during which the machine ignores their Use, so the
/// press (or held key) that took it can't also put a Weapon back in.
pub const PAP_REUSE_SECS: f32 = 0.6;
/// Seconds for the glint band to sweep once along an Upgraded Weapon.
pub const GLINT_SWEEP_SECS: f32 = 1.2;

// Repack
/// A tap Repack: a random Ammo Mod the Upgraded Weapon lacks.
pub const REPACK_AMMO_MOD_PRICE: u64 = 2500;
/// Each earlier Repack of the same copy adds this to the price.
pub const REPACK_PRICE_STEP: u64 = 1000;
/// Ammo Mods one Weapon can hold.
pub const MAX_AMMO_MODS: usize = 2;
/// A hold Repack: a random Attachment in a free mount.
pub const REPACK_ATTACHMENT_PRICE: u64 = 2000;
/// How long the Use key is held to buy the hold half of a Buyable, like a Repack's Attachment
/// (approx). A shorter press is a tap.
pub const HOLD_BUY_SECS: f32 = 0.6;

// Attachments (Appendix A4). Each is its own modifier source on the Weapon copy.
/// Red Dot Sight: aimed Headshots, on top of the Headshot multiplier.
pub const RED_DOT_HEADSHOT_MULT: f32 = 1.5;
/// ACOG Sight: aimed shots pass this many more Zombies, keeping full damage through each.
pub const ACOG_EXTRA_PIERCE: f32 = 2.0;
pub const ACOG_PIERCE_DAMAGE_FACTOR: f32 = 1.0;
/// ACOG Sight: the factor on the aimed FOV.
pub const ACOG_ADS_FOV_MULT: f32 = 0.55;
pub const RAPID_FIRE_INTERVAL_MULT: f32 = 0.8;
pub const EXTENDED_MAG_MAGAZINE_MULT: f32 = 1.5;
pub const EXTENDED_MAG_RESERVE_MULT: f32 = 1.25;
/// Dual Mag: every second Reload takes this, flat; Speed Cola doesn't shorten it.
pub const DUAL_MAG_RELOAD_SECS: f32 = 0.4;
pub const GRIP_HIP_SPREAD_MULT: f32 = 0.6;
/// Seconds to bring the Underbarrel up, or back to the main gun.
pub const UNDERBARREL_TOGGLE_SECS: f32 = 0.5;
/// The Grenade Launcher's grenade speed (approx, as the China Lake's).
pub const GRENADE_LAUNCHER_SPEED: f32 = 30.0;
/// The Flamethrower's cone: its reach, and its half-angle in degrees (approx).
pub const FLAMETHROWER_RANGE: f32 = 6.0;
pub const FLAMETHROWER_CONE_DEGREES: f32 = 15.0;
/// Flamethrower ticks a second. Its tank and reserve are counted in ticks: 10 s and 30 s.
pub const FLAMETHROWER_TICKS_PER_SEC: f32 = 10.0;
/// Seconds of tank refilled from the reserve per second the Flamethrower isn't firing.
pub const FLAMETHROWER_RECHARGE_RATE: f32 = 1.0;
/// The Burn the Flamethrower leaves on every Zombie it touches (approx, as the Hades').
pub const FLAMETHROWER_BURN: Burn = HADES_BURN;

/// The Underbarrels as Weapon rows, so they fire, fall off and reload by the same rules. An
/// Underbarrel row's `id` is never read; each borrows the base Weapon nearest it.
pub const MASTERKEY: WeaponStats = WeaponStats {
    name: "Masterkey",
    damage_max: 240.0,
    damage_min: 240.0,
    magazine: 6,
    reserve_max: 30,
    // Two shells at a time, as Gut Shot.
    reload: shells(0.9, 0.3, 0.95),
    penetration: Penetration::Small,
    ..base(WeaponId::TrenchGun)
};
pub const GRENADE_LAUNCHER: WeaponStats = WeaponStats {
    name: "Grenade Launcher",
    damage_max: 1000.0,
    damage_min: 1000.0,
    splash: Some(Splash {
        max: 1000.0,
        min: 75.0,
        radius: 5.0,
    }),
    magazine: 1,
    reserve_max: 5,
    reserve_start: None,
    reload: reload(2.0, 2.0), // approx
    ..base(WeaponId::ChinaLake)
};
pub const FLAMETHROWER: WeaponStats = WeaponStats {
    name: "Flamethrower",
    fire: FireMode::Auto,
    damage_max: 100.0,
    damage_min: 100.0,
    pellets: 1,
    splash: None,
    burn: Some(FLAMETHROWER_BURN),
    magazine: (10.0 * FLAMETHROWER_TICKS_PER_SEC) as u32,
    reserve_max: (30.0 * FLAMETHROWER_TICKS_PER_SEC) as u32,
    reserve_start: None,
    fire_interval: 1.0 / FLAMETHROWER_TICKS_PER_SEC,
    falloff: Some(Falloff::NONE),
    ..base(WeaponId::ChinaLake)
};

// Ammo Mods: chance per damage event, and the cooldown a trigger starts.
pub const BLAST_FURNACE_CHANCE: f32 = 0.15;
pub const BLAST_FURNACE_COOLDOWN_SECS: f32 = 15.0;
pub const DEAD_WIRE_CHANCE: f32 = 0.20;
pub const DEAD_WIRE_COOLDOWN_SECS: f32 = 5.0;
pub const FIREWORKS_CHANCE: f32 = 0.10;
pub const FIREWORKS_COOLDOWN_SECS: f32 = 20.0;
pub const THUNDER_WALL_CHANCE: f32 = 0.25;
pub const THUNDER_WALL_COOLDOWN_SECS: f32 = 10.0;
pub const TURNED_CHANCE: f32 = 0.15;
pub const TURNED_COOLDOWN_SECS: f32 = 15.0;
/// Blast Furnace sets alight everything within this of the shot Zombie (120 in). Each burns for
/// `1 / BLAST_FURNACE_BURN_TICKS` of its health a tick and dies on the last.
pub const BLAST_FURNACE_RADIUS: f32 = 3.05;
pub const BLAST_FURNACE_BURN_TICKS: u32 = 6;
pub const BLAST_FURNACE_TICK_SECS: f32 = 0.5;
/// Dead Wire's jump radii by depth (100, 80, 60, 40, 20 in); the chain stops after the last.
pub const DEAD_WIRE_JUMP_RADII: [f32; 5] = [2.54, 2.03, 1.52, 1.02, 0.51];
/// Zombies one chain can hit, the shot one included.
pub const DEAD_WIRE_MAX_ZOMBIES: usize = 9;
/// Each Zombie hit takes its health plus this.
pub const DEAD_WIRE_EXTRA_DAMAGE: f32 = 666.0;
/// A Zombie deeper than the first jump is hit after a random delay in this range, times its depth.
pub const DEAD_WIRE_DELAY_MIN_SECS: f32 = 0.2;
pub const DEAD_WIRE_DELAY_MAX_SECS: f32 = 0.6;
/// The Fireworks phantom gun rises this far (56 in) over the rise, then fires its shots at
/// random Zombies within range, then sinks back over the rise.
pub const FIREWORKS_RISE: f32 = 1.42;
pub const FIREWORKS_RISE_SECS: f32 = 0.5;
pub const FIREWORKS_SHOTS: u32 = 10;
pub const FIREWORKS_SHOT_SECS: f32 = 0.1;
pub const FIREWORKS_RANGE: f32 = 15.2;
/// Candidates a shot checks for line of sight; past these it fires at the next one regardless.
pub const FIREWORKS_SIGHT_CHECKS: usize = 3;
/// Thunder Wall kills and flings up to this many, the shot Zombie included, within its radius
/// (180 in) and in front of the Player.
pub const THUNDER_WALL_RADIUS: f32 = 4.6;
pub const THUNDER_WALL_MAX_ZOMBIES: usize = 6;
/// How hard a Thunder Wall flings a body away, and its upward lift (approx).
pub const THUNDER_WALL_FLING_SPEED: f32 = 10.0;
pub const THUNDER_WALL_FLING_LIFT: f32 = 5.0;
/// The turn kills up to this many other Zombies within its radius (90 in), flinging them.
pub const TURNED_BLAST_RADIUS: f32 = 2.3;
pub const TURNED_BLAST_MAX_ZOMBIES: usize = 3;
pub const TURNED_FLING_SPEED: f32 = 6.0;
pub const TURNED_FLING_LIFT: f32 = 2.0;
/// A Turned ally dies after this long or this many kills, its last swing finishing first.
pub const TURNED_LIFETIME_SECS: f32 = 20.0;
pub const TURNED_MAX_KILLS: u32 = 12;
pub const TURNED_LAST_SWING_SECS: f32 = 0.5;
/// A `CastEffect`'s accent ring on its target: its radius and how long it shows.
pub const CAST_ACCENT_RADIUS: f32 = 0.8;
pub const CAST_ACCENT_SECS: f32 = 0.25;

// Power and Perks
/// How long the Power Switch's lever takes to throw.
pub const POWER_SWITCH_FLIP_SECS: f32 = 0.3;

// Contested Power: the Surge
/// While a Generator is Charging, one Surge Zombie comes this often. A fixed gap: it doesn't
/// follow the Round's spawn gap.
pub const SURGE_SPAWN_GAP_SECS: f32 = 1.5;
/// The most Surge Zombies alive at once with one Player up.
pub const SURGE_ALIVE_MAX: u32 = 6;
/// More Surge Zombies alive at once for each Player up past the first.
pub const SURGE_ALIVE_PER_EXTRA_PLAYER: u32 = 2;

// Contested Power: Generators
/// The Dam's Generators' Claim prices. No Co-op scaling; Gold Rush applies as to any price.
pub const GENERATOR_PRICE_INTAKE_TOWER: u64 = 1500;
pub const GENERATOR_PRICE_SPILLWAY_GALLERY: u64 = 1500;
/// Deeper in: two more Doors, and the main Train space.
pub const GENERATOR_PRICE_TURBINE_HALL: u64 = 2000;
/// Seconds of Charge a Claim takes, however many Players stand on the plate.
pub const GENERATOR_CLAIM_CHARGE_SECS: f32 = 20.0;
/// Seconds of Charge a Reclaim of a Lost Generator takes. It's free.
pub const GENERATOR_RECLAIM_CHARGE_SECS: f32 = 10.0;
/// How far from the middle of a Generator's plate a Player's feet can be and still Charge it.
pub const GENERATOR_PLATE_RADIUS: f32 = 2.0;
/// How far a Player's feet can be above or below the plate and still be on it.
pub const GENERATOR_PLATE_SLACK: f32 = 0.4;
/// The plate's glow while a Player stands on it, as an emissive colour; it has none otherwise.
pub const GENERATOR_PLATE_GLOW: Color = Color::srgb(1.0, 0.55, 0.08);
/// How many times brighter than `GENERATOR_PLATE_GLOW` the plate's emissive is, while it glows.
pub const GENERATOR_PLATE_GLOW_STRENGTH: f32 = 3.0;
/// A Generator's console at the back of its plate: across, high, and deep from its face.
pub const GENERATOR_CONSOLE: Vec3 = Vec3::new(1.4, 1.8, 0.5);
/// How high up its console a Generator's dial and Prompt sit…
pub const GENERATOR_DIAL_HEIGHT: f32 = 1.3;
/// …and how far out in front of the console's face the Prompt is used from.
pub const GENERATOR_PROMPT_OUT: f32 = 0.1;
/// A client runs a live Charge on to at most this share of what it needs: only the Host's word
/// makes it Held.
pub const GENERATOR_SHOWN_CHARGE_MAX: f32 = 0.999;
/// How often, at most, the Host tells everyone how far a Charge has come.
pub const GENERATOR_CHARGE_TELL_SECS: f32 = 0.5;
/// How long drinking a Perk takes. The Perk applies at the end.
pub const PERK_DRINK_SECS: f32 = 2.8;
/// Which Zone a Perk machine is in is the Zone this far out in front of it and this far up.
pub const PERK_MACHINE_ZONE_PROBE_OUT: f32 = 0.5;
pub const PERK_MACHINE_ZONE_PROBE_UP: f32 = 0.5;
pub const PERK_PRICE_JUGGERNOG: u64 = 2500;
pub const PERK_PRICE_SPEED_COLA: u64 = 3000;
pub const PERK_PRICE_DOUBLE_TAP: u64 = 2000;
/// Max Health with Juggernog, up from `PLAYER_MAX_HEALTH`.
pub const JUGGERNOG_MAX_HEALTH: f32 = 160.0;
pub const SPEED_COLA_RELOAD_MULT: f32 = 0.5;
pub const DOUBLE_TAP_FIRE_INTERVAL_MULT: f32 = 0.75;
/// Quick Revive needs no Power.
pub const PERK_PRICE_QUICK_REVIVE: u64 = 500;
/// In Co-op, Quick Revive costs this and needs the Power.
pub const PERK_PRICE_QUICK_REVIVE_COOP: u64 = 1500;
/// Solo Quick Revive sells this many times, then its machine leaves.
pub const QUICK_REVIVE_SOLO_BUYS: u32 = 3;
/// After the last buy, the machine waits this long, then floats away over `QUICK_REVIVE_FLOAT_SECS`.
pub const QUICK_REVIVE_LEAVE_DELAY_SECS: f32 = 2.0;
pub const QUICK_REVIVE_FLOAT_SECS: f32 = 3.0;
/// How high the machine rises as it floats away (approx).
pub const QUICK_REVIVE_FLOAT_HEIGHT: f32 = 12.0;

// Traps
pub const TRAP_PRICE: u64 = 1000;
/// How long a Trap's switch takes to throw before the Trap starts running.
pub const TRAP_FLIP_SECS: f32 = 0.5;
pub const TRAP_RUN_SECS: f32 = 40.0;
/// After running, how long until the Trap can be bought again.
pub const TRAP_COOLDOWN_SECS: f32 = 60.0;
/// A Trap's volume across its doorway: width along the wall, height, depth through the doorway.
/// How big the machines that stand on a floor are: what they block, and what a Zombie's path
/// goes round.
pub const PERK_MACHINE_SIZE: Vec3 = Vec3::new(1.2, 2.2, 0.9);
pub const PACK_A_PUNCH_SIZE: Vec3 = Vec3::new(1.6, 1.6, 0.9);
pub const MYSTERY_BOX_SIZE: Vec3 = Vec3::new(1.6, 0.8, 0.9);
pub const MAINFRAME_SIZE: Vec3 = Vec3::new(1.4, 2.0, 0.8);

pub const TRAP_SIZE: Vec3 = Vec3::new(2.4, 3.0, 2.5);
/// A Zombie touching a running Trap dies after a random delay up to this.
pub const TRAP_KILL_DELAY_MAX_SECS: f32 = 1.25;
/// With Juggernog, each touch of a running Trap does this much and shocks the Player.
pub const TRAP_PLAYER_DAMAGE: f32 = 50.0;
/// How long a shock lasts. Still inside when it ends is another touch.
pub const TRAP_SHOCK_SECS: f32 = 2.5;
/// The shock's factor on move speed (approx).
pub const TRAP_SHOCK_SPEED_MULT: f32 = 0.5;
/// The Sapper takes this fraction of its max Health once per entry, plus a stun, instead of dying.
pub const TRAP_SAPPER_HEALTH_FRACTION: f32 = 0.2;
pub const TRAP_SAPPER_STUN_SECS: f32 = 2.0;

// Shifting: Swing Bridges and Levers
/// A Lever's price. Flat: no Co-op scaling, no Power, and no Trap Boon applies.
pub const LEVER_PRICE: u64 = 500;
/// How long a Swing's warning bell and amber lamps run before it can start.
pub const SWING_WARN_SECS: f32 = 2.0;
/// How long a Swing takes from Rest to Rest. It never stops once started.
pub const SWING_SECS: f32 = 5.0;
/// After a Swing ends, how long until the bridge's Levers can be pulled again.
pub const LEVER_COOLDOWN_SECS: f32 = 30.0;

// Moving Stacks: the Archive's Ranges of rolling Bookcases (a Roll reuses `SWING_WARN_SECS` and `SWING_SECS`)
/// How deep a Bookcase is, along its Range's rail (double-sided shelving).
pub const BOOKCASE_DEPTH: f32 = 1.2;
/// How long a Bookcase is, across its rail: the length of an Aisle.
pub const BOOKCASE_LENGTH: f32 = 5.0;
/// How tall a Bookcase is, up to its soffit: nothing climbs over it.
pub const BOOKCASE_HEIGHT: f32 = 3.0;
/// How wide a Range's one open Aisle is.
pub const AISLE_WIDTH: f32 = 3.0;
/// After a Range's Roll lands, how long until its Wheels turn again. Per Range, and shorter than a Lever's
/// 30 s: a Wheel is a free routing tool, not a Trap.
pub const RANGE_COOLDOWN_SECS: f32 = 8.0;
/// How far a Leaf's reach goes below its deck, down into the water, for what is in its way.
pub const SWING_REACH_BELOW: f32 = 5.5;
/// How far below its foot a door's reach goes: a body a little under the floor it stands on.
pub const SWING_DOOR_REACH_BELOW: f32 = 0.6;
/// How far a Leaf's reach goes above its deck: a body standing or jumping on it.
pub const SWING_REACH_ABOVE: f32 = 2.5;
/// How far past a Leaf's edge a body's centre still counts as on it or in its sweep.
pub const SWING_MARGIN: f32 = 0.4;
/// How tall a Leaf's rails stand over its deck, and how thick they are.
pub const LEAF_RAIL_HEIGHT: f32 = 1.1;
pub const LEAF_RAIL_THICKNESS: f32 = 0.2;
/// How fast a Tipped body is thrown off the side of a bridge, and how long it takes to fall into
/// the canal.
pub const TIPPED_THROW_SPEED: f32 = 3.0;
pub const TIPPED_FALL_SECS: f32 = 0.7;

// The Quarantine (the Sanatorium's clock that seals its Wings)
/// How long every Wing stands Open between one Wing opening and the next Warning.
pub const QUARANTINE_ALL_CLEAR_SECS: f32 = 30.0;
/// How long the klaxon sounds and the beacons spin before a Wing's doors start to close.
pub const QUARANTINE_WARNING_SECS: f32 = 10.0;
/// How long a Wing stays Sealed.
pub const QUARANTINE_SEALED_SECS: f32 = 60.0;
/// How long the green beacons and the chime run before a Sealed Wing's doors start to open.
pub const QUARANTINE_RELEASE_SECS: f32 = 3.0;
/// A Quarantine Door's Leaf: 1.2 m wide, 2.4 m high and 0.06 m thick.
pub const QUARANTINE_LEAF_SIZE: (f32, f32, f32) = (1.2, 2.4, 0.06);
/// How close to a Sealed Quarantine Door's inside face a Player must stand to push its Crash Bar.
pub const CRASH_BAR_RANGE: f32 = 1.2;
/// How long a Zombie with no route to any Player it could go after, while a Wing is Sealed or
/// Sealing, goes before it is Stranded.
pub const QUARANTINE_STRAND_SECS: f32 = 5.0;
/// How long a Stranded Zombie pounds on the Quarantine Door before it goes back into the Horde.
pub const QUARANTINE_POUND_SECS: f32 = 5.0;
/// The longest a Stranded Zombie walks to its door before it goes back into the Horde anyway.
pub const QUARANTINE_STRAND_WALK_SECS: f32 = 15.0;
/// How close to the door's face (flat) a Stranded Zombie stands to pound on it.
pub const QUARANTINE_POUND_REACH: f32 = 1.6;
/// How often a Zombie's route to the Players is checked for being cut off.
pub const QUARANTINE_STRAND_CHECK_SECS: f32 = 0.5;

// Fire (the Refinery's Fuel Lines)
/// A Valve's price to Shut a Lit Fuel Line. Flat: no Power, no Co-op scaling, and no Trap Boon applies.
pub const VALVE_PRICE: u64 = 250;
/// How long a Fuel Line stays Shut before its gas comes back.
pub const SHUT_SECS: f32 = 45.0;
/// How long the gas hisses before a Fuel Line lights again. It burns nothing, but Zombies still avoid it.
pub const FLARE_UP_SECS: f32 = 4.0;
/// How long a Fuel Line must have been Shut before either of its Valves relights it, for free, straight into a Flare-up.
pub const RELIGHT_AFTER_SECS: f32 = 10.0;
/// How far a body's feet may be above or below a Blaze's floor and still be in it: a hop over a Blaze is out of it.
pub const BLAZE_REACH: f32 = 0.5;
/// How far a Zombie's straight walk keeps from a closed Blaze's rectangle.
pub const BLAZE_WALK_MARGIN: f32 = 0.3;
/// What a Lit Blaze takes from a Player standing in it, every `BLAZE_PLAYER_TICK_SECS`, the first tick that long after stepping in.
pub const BLAZE_PLAYER_DAMAGE: f32 = 15.0;
/// Seconds between a Lit Blaze's ticks on a Player.
pub const BLAZE_PLAYER_TICK_SECS: f32 = 0.5;
/// A Player's move speed with their feet in a Lit Blaze.
pub const BLAZE_SPEED_MULT: f32 = 0.8;
/// The share of a Zombie's max health each tick of a Blaze's Burn takes (four ticks: 80% in all).
pub const BLAZE_BURN_SHARE: f32 = 0.2;
/// Seconds between the ticks of a Blaze's Burn.
pub const BLAZE_BURN_TICK_SECS: f32 = 0.5;
/// How long a Blaze's Burn lasts, and is lit again while the Zombie is still inside.
pub const BLAZE_BURN_SECS: f32 = 2.0;
/// A burning Zombie's move speed with its feet in a Lit Blaze.
pub const BLAZE_ZOMBIE_SPEED_MULT: f32 = 0.6;
/// How far outside every Lit Blaze a Dragged Clear, a Washed Up or a Respawn must land a body.
pub const BLAZE_CLEAR_MARGIN: f32 = 0.5;

// Teleporter
/// After activating a Pad, the Player has this long to use the Mainframe and Link it.
pub const TELEPORTER_LINK_SECS: f32 = 30.0;
pub const TELEPORTER_PRICE: u64 = 1500;
/// Shared by both Pads, from the end of a trip.
pub const TELEPORTER_COOLDOWN_SECS: f32 = 5.0;
/// The Pad charges this long before the Player leaves.
pub const TELEPORTER_CHARGE_SECS: f32 = 2.0;
/// The charge kills up to `TELEPORTER_CHARGE_KILL_MAX` Zombies within this of the Pad (300 in).
pub const TELEPORTER_CHARGE_KILL_RADIUS: f32 = 7.6;
pub const TELEPORTER_CHARGE_KILL_MAX: usize = 20;
/// The Player must still be this close to the Pad when the charge ends (176 in), or the Points
/// are lost.
pub const TELEPORTER_STAY_RADIUS: f32 = 4.5;
/// How far apart, along the floor, a trip sets down the Players it carries in the holding space
/// and at the Mainframe.
pub const TELEPORTER_RIDER_SPACING: f32 = 1.2;
/// Seconds in the black holding space between the Pad and the Mainframe.
pub const TELEPORTER_HOLDING_SECS: f32 = 2.0;
/// On arrival, every Zombie within this of the Mainframe dies (300 in).
pub const TELEPORTER_ARRIVAL_KILL_RADIUS: f32 = 7.6;
/// The random aftereffect on arrival, fading out over its last `TELEPORTER_AFTEREFFECT_FADE_SECS`.
pub const TELEPORTER_AFTEREFFECT_SECS: f32 = 4.0;
pub const TELEPORTER_AFTEREFFECT_FADE_SECS: f32 = 1.0;
/// The FOV warp swings the FOV by up to this fraction, this many times a second (invented).
pub const TELEPORTER_FOV_WARP: f32 = 0.25;
pub const TELEPORTER_FOV_WARP_HZ: f32 = 1.5;
/// The arrival drop comes this long after arrival.
pub const TELEPORTER_DROP_DELAY_SECS: f32 = 2.0;
/// From this Round, 1 arrival in 6 spawns a Hellhound instead of a Power-up.
pub const TELEPORTER_HOUND_FROM_ROUND: u32 = 15;
pub const TELEPORTER_HOUND_CHANCE: f64 = 1.0 / 6.0;
/// From the Round after this one, each Round past it adds this chance that nothing drops.
pub const TELEPORTER_NOTHING_AFTER_ROUND: u32 = 15;
pub const TELEPORTER_NOTHING_CHANCE_PER_ROUND: f64 = 0.05;
/// Teleporting again within this long, above `TELEPORTER_RETELEPORT_ABOVE_ROUND`, with both Pads
/// Linked, spawns `TELEPORTER_RETELEPORT_HOUNDS` Hellhounds and gives no Power-up.
pub const TELEPORTER_RETELEPORT_SECS: f32 = 60.0;
pub const TELEPORTER_RETELEPORT_ABOVE_ROUND: u32 = 20;
pub const TELEPORTER_RETELEPORT_HOUNDS: u32 = 4;
/// A Pad's radius, and how far from its centre it can be used (approx).
pub const TELEPORTER_PAD_RADIUS: f32 = 1.2;
pub const TELEPORTER_PAD_USE_RANGE: f32 = 2.5;

// Jump Pads
/// A Jump Pad's plate: how far a Player's feet can be from its middle and still be thrown, and how
/// thick it is, low enough to walk onto like a step.
pub const JUMP_PAD_RADIUS: f32 = 0.9;
pub const JUMP_PAD_PLATE: f32 = 0.06;
/// How high over the higher of its two ends a Jump Pad's throw peaks.
pub const JUMP_PAD_APEX: f32 = 2.5;

// Ziplines
/// How far over the feet line a Zipline's cable runs: just over a raised hand.
pub const ZIPLINE_HANG: f32 = 2.1;
/// How far from a Zipline's `from` a Player's feet can be and still grab it.
pub const ZIPLINE_GRAB_RADIUS: f32 = 1.2;
/// A ride's pace: it starts at `ZIPLINE_START_SPEED`, speeds up at `ZIPLINE_ACCEL` to
/// `ZIPLINE_TOP_SPEED` and stays there. No Boon, Perk or slow changes it.
pub const ZIPLINE_START_SPEED: f32 = 4.0;
pub const ZIPLINE_TOP_SPEED: f32 = 13.0;
pub const ZIPLINE_ACCEL: f32 = 6.0;
/// How thick the cable is drawn.
pub const ZIPLINE_CABLE_THICKNESS: f32 = 0.03;

// Last Stand
pub const LAST_STAND_SECS: f32 = 10.0;
/// A Co-op Last Stand lasts this long, then the Player Bleeds Out.
pub const LAST_STAND_COOP_SECS: f32 = 45.0;
/// A Co-op Down takes this percent of the Player's Points, and a Revive gives it to the reviver.
pub const LAST_STAND_COOP_POINTS_LOSS_PERCENT: u64 = 5;
/// A Bleed Out takes this fraction of every other Player's Points.
pub const BLEED_OUT_TEAM_LOSS_FRACTION: f32 = 0.10;
/// From this Round on, a Player who Respawns has at least `RESPAWN_POINTS_FLOOR` Points.
pub const RESPAWN_FLOOR_FROM_ROUND: u32 = 7;
pub const RESPAWN_POINTS_FLOOR: u64 = 1500;
/// A Respawned Player appears this far to the side of the teammate they come back beside, in metres.
pub const RESPAWN_BESIDE_DISTANCE: f32 = 1.5;
/// A Respawn spot needs floor within this far below the Player's feet, in metres.
pub const RESPAWN_FLOOR_REACH: f32 = 1.0;
/// A Player waiting to Respawn watches from this far behind, and this far above, the teammate they follow.
pub const SPECTATE_BEHIND_DISTANCE: f32 = 2.5;
pub const SPECTATE_LIFT: f32 = 0.6;
/// How close a reviver must stand to the Player in Last Stand, in metres (BO1's 75 units).
pub const REVIVE_REACH: f32 = 2.0;
/// How long the reviver holds Use to Revive, and with Quick Revive.
pub const REVIVE_SECS: f32 = 3.0;
pub const REVIVE_QUICK_SECS: f32 = 1.5;
/// The crawl's factor on walk speed.
pub const LAST_STAND_CRAWL_MULT: f32 = 0.15;
/// The Last Stand's pistol, Upgraded (Mustang & Sally), with a full Magazine and this many more
/// in Reserve Ammo.
pub const LAST_STAND_WEAPON: WeaponId = WeaponId::M1911;
pub const LAST_STAND_SPARE_MAGAZINES: u32 = 2;
/// Zombies walk away from a Player in Last Stand until they're about this far off.
pub const LAST_STAND_ZOMBIE_RETREAT_DISTANCE: f32 = 15.0;
/// Seconds a Down's collapse takes from Standing: the eye drops from the standing eye to the
/// prone eye (which the Down shares) at the speed this sets, so from Crouched or Prone, where the
/// drop starts lower, it's quicker. The rise after a Revive or Self-Revive mirrors it.
pub const LAST_STAND_COLLAPSE_SECS: f32 = 1.0 / 3.0;
/// Health after a Self-Revive.
pub const SELF_REVIVE_HEALTH: f32 = 100.0;

// Mystery Box
pub const BOX_PRICE: u64 = 950;
/// A spin: 40 slowing steps through the pool before the Weapon shows.
pub const BOX_SPIN_SECS: f32 = 2.85;
pub const BOX_SPIN_STEPS: u32 = 40;
/// How long a spun Weapon waits to be taken before it's lost, with no refund.
pub const BOX_PICKUP_SECS: f32 = 12.0;
/// After a Weapon is taken or lost, how long until the Box can be spun again.
pub const BOX_REARM_SECS: f32 = 3.0;
/// The Teddy table, by completed pulls at this location: none before `FREE`, then the early
/// chance, then after `LATE` pulls certain at the first location, else the late chance, and the
/// latest chance from `LATEST` pulls.
pub const BOX_TEDDY_FREE_PULLS: u32 = 4;
pub const BOX_TEDDY_LATE_PULLS: u32 = 8;
pub const BOX_TEDDY_LATEST_PULLS: u32 = 13;
pub const BOX_TEDDY_CHANCE_EARLY: f64 = 0.15;
pub const BOX_TEDDY_CHANCE_FIRST_LOCATION: f64 = 1.0;
pub const BOX_TEDDY_CHANCE_LATE: f64 = 0.30;
pub const BOX_TEDDY_CHANCE_LATEST: f64 = 0.50;
/// The Teddy Bear sits this long, then flies up for `BOX_TEDDY_FLY_SECS`.
pub const BOX_TEDDY_RISE_SECS: f32 = 0.5;
pub const BOX_TEDDY_FLY_SECS: f32 = 4.0;
/// Then the Box shakes before it vanishes.
pub const BOX_SHAKE_SECS: f32 = 5.0;
/// How long after vanishing the Box reappears at its next location.
pub const BOX_MOVE_SECS: f32 = 12.0;

// Power-ups
/// A drop is armed once Points Earned passes the threshold: first `START`, then each gap is the
/// last ×`GROWTH`, counted from the Points Earned when it armed. A Co-op Run's first threshold is
/// `START + PER_PLAYER × N`, N the Players it starts with; Solo's is `START`.
pub const POWER_UP_THRESHOLD_START: f64 = 2000.0;
pub const POWER_UP_THRESHOLD_PER_PLAYER: f64 = 500.0;
pub const POWER_UP_THRESHOLD_GROWTH: f64 = 1.14;
/// The chance any eligible kill drops one anyway.
pub const POWER_UP_KILL_CHANCE: f64 = 0.03;
pub const POWER_UPS_PER_ROUND: u32 = 4;
/// A Power-up sits solid this long, then blinks for `POWER_UP_BLINK_DROP_SECS` and vanishes.
pub const POWER_UP_SOLID_SECS: f32 = 15.0;
pub const POWER_UP_BLINK_DROP_SECS: f32 = 11.5;
/// How long each blink shows, and hides, the Power-up.
pub const POWER_UP_BLINK_INTERVAL_SECS: f32 = 0.25;
/// How close the Player walks to take a Power-up (64 in, roughly), and how high it floats.
pub const POWER_UP_PICKUP_RADIUS: f32 = 1.6;
pub const POWER_UP_FLOAT_HEIGHT: f32 = 0.7;
/// Insta-Kill, Double Points and Fire Sale last this long. Picking one up again restarts it.
pub const POWER_UP_TIMED_SECS: f32 = 30.0;
/// Carpenter needs this many fully broken Barriers to come out of the bag.
pub const CARPENTER_MIN_BROKEN_BARRIERS: usize = 5;
pub const CARPENTER_POINTS: u64 = 200;
/// The Nuke kills each Zombie in play after a random delay in this range.
pub const NUKE_POINTS: u64 = 400;
pub const NUKE_DELAY_SECS: std::ops::RangeInclusive<f32> = 0.1..=0.7;
/// A Fire Sale Box's price.
pub const FIRE_SALE_BOX_PRICE: u64 = 10;

// HUD
/// The Round counter shows chalk tallies up to this Round, then numerals.
pub const ROUND_TALLY_MAX: u32 = 5;
/// How long a ±N Points popup lasts.
pub const HUD_POPUP_SECS: f32 = 1.2;
/// The Reload hint shows once the Magazine is down to this fraction of its size.
pub const LOW_MAGAZINE_FRACTION: f32 = 0.25;
/// A timed Power-up's bar blinks for its last this many seconds, at `POWER_UP_BLINK_INTERVAL_SECS`.
pub const POWER_UP_BLINK_SECS: f32 = 5.0;
/// An instant Power-up's name shows this long.
pub const INSTANT_POWER_UP_BANNER_SECS: f32 = 2.0;
/// A damage indicator shows this long after a hit, fading out over its last
/// `DAMAGE_INDICATOR_FADE_SECS`.
pub const DAMAGE_INDICATOR_SECS: f32 = 1.6;
pub const DAMAGE_INDICATOR_FADE_SECS: f32 = 1.0;
/// The ring the damage indicators sit on around the crosshair: its radius and thickness in pixels,
/// and how wide an arc of it one indicator covers, in degrees.
pub const DAMAGE_INDICATOR_RADIUS_PX: f32 = 90.0;
pub const DAMAGE_INDICATOR_THICKNESS_PX: f32 = 14.0;
pub const DAMAGE_INDICATOR_ARC_DEGREES: f32 = 50.0;
/// A hit within this many degrees of a showing indicator refreshes it instead of adding another.
pub const DAMAGE_INDICATOR_MERGE_DEGREES: f32 = 30.0;
/// At most this many indicators show at once; a new one past it replaces the oldest.
pub const DAMAGE_INDICATOR_MAX: usize = 6;
/// A source closer than this along the floor has no direction to show.
pub const DAMAGE_INDICATOR_MIN_DISTANCE: f32 = 0.1;

// Settings
/// Sensitivity runs 1–10; the default plays exactly like `MOUSE_SENSITIVITY` and the rest scale it.
pub const SENSITIVITY_MIN: u8 = 1;
pub const SENSITIVITY_MAX: u8 = 10;
pub const SENSITIVITY_DEFAULT: u8 = 5;
/// Master volume in percent.
pub const MASTER_VOLUME_DEFAULT: u8 = 80;
pub const MASTER_VOLUME_STEP: u8 = 5;
/// Vertical field of view in degrees.
pub const FOV_MIN: u8 = 65;
pub const FOV_MAX: u8 = 110;
pub const FOV_DEFAULT: u8 = 80;
pub const FOV_STEP: u8 = 5;

// Camera sway (all approx, tuned by feel). Offsets are in metres, rates per second.
/// Ground covered by one full stride (two footsteps), which sets the bob's frequency.
pub const BOB_STRIDE_METRES: f32 = 4.4;
/// Side-to-side and downward head bob at walk speed, growing to the sprint values at sprint speed.
pub const BOB_WALK_LATERAL: f32 = 0.02;
pub const BOB_WALK_VERTICAL: f32 = 0.03;
pub const BOB_SPRINT_LATERAL: f32 = 0.04;
pub const BOB_SPRINT_VERTICAL: f32 = 0.055;
/// The Last Stand crawl's slow sway: one stride per this much ground, at full crawl speed.
pub const CRAWL_SWAY_STRIDE_METRES: f32 = 1.5;
pub const CRAWL_SWAY_LATERAL: f32 = 0.05;
pub const CRAWL_SWAY_VERTICAL: f32 = 0.02;
/// The prone Crawl's sway: one stride per this much ground at full Crawl speed — slow — heavy on
/// the side-to-side, light on the dip.
pub const PRONE_BOB_STRIDE_METRES: f32 = 2.0;
pub const PRONE_BOB_LATERAL: f32 = 0.06;
pub const PRONE_BOB_VERTICAL: f32 = 0.01;
/// The crouched bob: one stride per this much ground at full crouch speed, and its amplitudes.
pub const CROUCH_BOB_STRIDE_METRES: f32 = 5.0;
pub const CROUCH_BOB_LATERAL: f32 = 0.012;
pub const CROUCH_BOB_VERTICAL: f32 = 0.018;
/// How quickly the bob eases in and out (starting, stopping, leaving the ground, aiming).
pub const SWAY_EASE_RATE: f32 = 10.0;
/// Landing dip: none below the minimum fall speed, then deeper per m/s, up to the max.
/// The Balcony drop lands at about 12 m/s.
pub const LANDING_DIP_MIN_SPEED: f32 = 3.0;
pub const LANDING_DIP_PER_SPEED: f32 = 0.012;
pub const LANDING_DIP_MAX: f32 = 0.12;
pub const LANDING_DIP_SECS: f32 = 0.35;
/// The view model's own bob against the camera, as a share of the head bob.
pub const WEAPON_BOB_SCALE: f32 = 0.5;
/// The view model trails mouse look: metres per radian per second of turn, up to the max, and a
/// matching tilt at the max.
pub const WEAPON_SWAY_LAG: f32 = 0.006;
pub const WEAPON_SWAY_LAG_MAX: f32 = 0.03;
pub const WEAPON_SWAY_TILT_MAX: f32 = 0.08;
pub const WEAPON_SWAY_EASE_RATE: f32 = 12.0;

// Records
/// Run Records kept per (Map, Mode, Player count).
pub const RECORDS_KEPT: usize = 10;

// Gauntlet
/// The Boon Offer opens this long after a Round's last kill.
pub const BOON_OFFER_DELAY_SECS: f32 = 2.0;
/// Distinct Boons on one Offer, or fewer if fewer are eligible.
pub const BOON_OFFER_SIZE: usize = 3;
/// Clicks are ignored for this long after the Offer appears, so a trigger finger can't pick.
pub const BOON_OFFER_INPUT_LOCKOUT_SECS: f32 = 0.5;
/// In Co-op the Intermission waits this long at most for every Player's pick, then the next Round
/// starts with any Offer still open.
pub const BOON_OFFER_COOP_TIMEOUT_SECS: f32 = 30.0;
/// In Co-op each Player's Win screen stays open this long at most, and the Boss Offer and the next
/// Round wait this long at most for every Player's choice. No choice counts as Keep going.
pub const GAUNTLET_WIN_COOP_TIMEOUT_SECS: f32 = BOON_OFFER_COOP_TIMEOUT_SECS;
/// A Reroll's price in Points when none has been made in the Offer; each Reroll already made in
/// the Offer doubles it. Paid through `SpendPoints`, so `Price` never scales it.
pub const GAUNTLET_REROLL_BASE_PRICE: u64 = 1000;
/// Banish charges a Player starts a Run with.
pub const GAUNTLET_BANISHES_START: u32 = 1;
/// Banish charges a cleared Boss Round gives every Player.
pub const GAUNTLET_BANISHES_PER_BOSS: u32 = 1;
/// A Boon's Offer weight by Rarity: Common, Rare, Legendary.
pub const BOON_RARITY_WEIGHTS: [f64; 3] = [60.0, 30.0, 10.0];
/// Each Stack held multiplies a Boon's Offer weight by this.
pub const BOON_STACK_WEIGHT_FACTOR: f64 = 0.98;

// Boons (Appendix B), per Stack
pub const BOON_BLOOD_MONEY_POINTS_PER_KILL: u64 = 10;
pub const BOON_HOLLOW_POINTS_DAMAGE_INCREASE: f32 = 0.10;
pub const BOON_LIGHT_FEET_MOVE_SPEED_INCREASE: f32 = 0.05;
/// Added to the held Weapon's Headshot multiplier.
pub const BOON_MARKSMANS_EYE_HEADSHOT_MULTIPLIER: f32 = 0.5;
pub const BOON_FULL_BELT_MAGAZINE_INCREASE: f32 = 0.20;
pub const BOON_STRIPPER_CLIPS_BULLETS_PER_KILL: u32 = 1;
pub const BOON_SECOND_WIND_REGEN_DELAY_FACTOR: f32 = 0.85;
pub const BOON_TEDDYS_TITHE_POINTS: u64 = 500;
pub const BOON_BOTTOMLESS_CUP_PERK_PRICE_FACTOR: f32 = 0.9;
pub const BOON_LONG_FUSE_DURATION_SECS: f32 = 10.0;
pub const BOON_SCROUNGER_POWER_UPS_PER_ROUND: u32 = 1;
pub const BOON_SHORT_CIRCUIT_TRAP_COOLDOWN_FACTOR: f32 = 0.8;
pub const BOON_UNION_RATES_POINTS_PER_PLANK: u64 = 10;
/// Each Stack adds this many times the Classic Round cap on rebuild Points: (1 + n) × the cap.
pub const BOON_UNION_RATES_CAP_INCREASE: f32 = 1.0;
pub const BOON_TRENCH_RAIDER_KNIFE_DAMAGE_INCREASE: f32 = 0.50;
pub const BOON_BANDOLIER_LETHALS_CARRIED: u32 = 1;
pub const BOON_BANDOLIER_LETHALS_PER_ROUND: u32 = 1;
pub const BOON_WAR_BONDS_POINTS_PER_ROUND: u64 = 50;
pub const BOON_LOADED_DICE_FREE_SPIN_CHANCE: f32 = 0.15;
pub const BOON_FIELD_ENGINEER_PRICE_FACTOR: f32 = 0.9;
pub const BOON_LIVE_WIRE_COOLDOWN_FACTOR: f32 = 0.85;
pub const BOON_IRON_STOMACH_PERKS_KEPT: u32 = 1;
pub const BOON_LAST_RITES_QUICK_REVIVE_BUYS: u32 = 1;
pub const BOON_BOUNTY_POINTS_PER_TRAP_KILL: u64 = 50;
/// The fraction of its max Health a Zombie loses for each Plank it tears off.
pub const BOON_BARBED_WIRE_HEALTH_FRACTION: f32 = 0.10;
pub const BOON_BUTCHERS_BILL_DROP_CHANCE: f64 = 0.10;
pub const BOON_SHRAPNEL_DAMAGE_INCREASE: f32 = 0.25;
pub const BOON_SHRAPNEL_RADIUS_INCREASE: f32 = 0.10;
pub const BOON_THIRD_HAND_WEAPON_SLOTS: u32 = 1;
pub const BOON_THROUGH_AND_THROUGH_ZOMBIES: u32 = 1;
pub const BOON_BLACK_MARKET_UPGRADE_CHANCE: f32 = 0.20;
pub const BOON_DOUBLE_PUNCHED_AMMO_MOD_SLOTS: u32 = 1;
pub const BOON_LUCKY_STRIKE_CHANCE: f64 = 0.20;
// The three Commons new in spec #182 (Appendix A2), per Stack.
pub const BOON_LONG_ARM_KNIFE_RANGE_M: f32 = 0.25;
pub const BOON_KINDLING_FIRE_RADIUS_INCREASE: f32 = 0.10;
pub const BOON_BLACK_POWDER_RADIUS_INCREASE: f32 = 0.15;

// Proc Boons (spec #182, Appendix A3): each one's Effect at 1 Stack, what each extra Stack adds,
// its Trigger chance and its cooldown. Stacks grow only the Effect.
pub const BOON_ARC_LIGHT_CHAIN_ZOMBIES: u32 = 3;
pub const BOON_ARC_LIGHT_CHAIN_ZOMBIES_PER_STACK: u32 = 2;
pub const BOON_ARC_LIGHT_COOLDOWN_SECS: f32 = 2.0;
pub const BOON_HOT_BRASS_RADIUS_M: f32 = 2.5;
pub const BOON_HOT_BRASS_RADIUS_M_PER_STACK: f32 = 0.5;
pub const BOON_HOT_BRASS_COOLDOWN_SECS: f32 = 8.0;
pub const BOON_ELBOW_ROOM_ZOMBIES: u32 = 6;
pub const BOON_ELBOW_ROOM_ZOMBIES_PER_STACK: u32 = 3;
/// How close a Zombie must be to be flung.
pub const BOON_ELBOW_ROOM_RADIUS_M: f32 = 4.0;
pub const BOON_ELBOW_ROOM_COOLDOWN_SECS: f32 = 15.0;
pub const BOON_PARTING_SHOT_RADIUS_M: f32 = 2.0;
pub const BOON_PARTING_SHOT_RADIUS_M_PER_STACK: f32 = 0.5;
pub const BOON_FROSTBITE_SECS: f32 = 3.0;
pub const BOON_FROSTBITE_SECS_PER_STACK: f32 = 1.0;
/// Every Zombie this close to the Knife kill is Frosted.
pub const BOON_FROSTBITE_RADIUS_M: f32 = 4.0;
pub const BOON_SPOILS_OF_WAR_SHOTS: u32 = 10;
pub const BOON_SPOILS_OF_WAR_SHOTS_PER_STACK: u32 = 5;
pub const BOON_TURNCOAT_CHANCE: f64 = 0.05;
pub const BOON_TURNCOAT_SECS: f32 = 20.0;
pub const BOON_TURNCOAT_SECS_PER_STACK: f32 = 5.0;
pub const BOON_TURNCOAT_COOLDOWN_SECS: f32 = 20.0;
pub const BOON_FIREBRAND_RADIUS_M: f32 = 2.0;
pub const BOON_FIREBRAND_RADIUS_M_PER_STACK: f32 = 0.5;
pub const BOON_FIREBRAND_POOL_SECS: f32 = 5.0;
pub const BOON_STATIC_DISCHARGE_RADIUS_M: f32 = 5.0;
pub const BOON_STATIC_DISCHARGE_RADIUS_M_PER_STACK: f32 = 1.0;
pub const BOON_STATIC_DISCHARGE_COOLDOWN_SECS: f32 = 30.0;
pub const BOON_WILDFIRE_CHANCE: f64 = 0.15;
pub const BOON_WILDFIRE_RADIUS_M: f32 = 3.0;
pub const BOON_WILDFIRE_RADIUS_M_PER_STACK: f32 = 1.0;
pub const BOON_WILDFIRE_COOLDOWN_SECS: f32 = 1.0;
pub const BOON_FIRING_SQUAD_SHOTS: u32 = 10;
pub const BOON_FIRING_SQUAD_SHOTS_PER_STACK: u32 = 5;
pub const BOON_FIRING_SQUAD_COOLDOWN_SECS: f32 = 10.0;
pub const BOON_RAISE_THE_DEAD_CHANCE: f64 = 0.10;
/// Zombies turned: the killed one, and one more nearest per extra Stack.
pub const BOON_RAISE_THE_DEAD_ZOMBIES: u32 = 1;
pub const BOON_RAISE_THE_DEAD_ZOMBIES_PER_STACK: u32 = 1;
pub const BOON_RAISE_THE_DEAD_COOLDOWN_SECS: f32 = 5.0;

// Gauntlet v2 (spec #182)
/// Frost slows a Zombie to this share of its speed.
pub const GAUNTLET_FROST_SPEED_FACTOR: f32 = 0.5;
/// The most Turned allies alive at once in a Gauntlet Run, from Ammo Mods and Procs together.
pub const GAUNTLET_TURNED_ALLY_CAP: u32 = 3;
/// Each Family's colour (sRGB): Lead, Blade, Spark, Ember, Gold, Grit.
pub const GAUNTLET_FAMILY_COLOURS: [[u8; 3]; 6] = [
    [0x8A, 0x96, 0xA3],
    [0x9F, 0xD8, 0xF0],
    [0xF2, 0xD9, 0x3B],
    [0xF2, 0x8C, 0x28],
    [0xD4, 0xAF, 0x37],
    [0xA3, 0x20, 0x1E],
];
/// Offer bias: a Boon's weight is ×this per distinct held Boon of its Family (and once more for a
/// matching Kit), up to `GAUNTLET_FAMILY_BIAS_CAP`.
pub const GAUNTLET_FAMILY_BIAS_FACTOR: f64 = 1.5;
pub const GAUNTLET_FAMILY_BIAS_CAP: f64 = 3.0;
/// A Family's Set Bonus tiers come at these counts of distinct held Boons of it.
pub const SET_BONUS_TIERS: [u32; 3] = [2, 4, 6];

// Set Bonuses (spec #182, Appendix A4)
pub const SET_LEAD_2_HEADSHOT_MULTIPLIER: f32 = 0.5;
/// Lead 4's damage holds while the held Weapon's Magazine is at or below this share of full.
pub const SET_LEAD_4_MAGAZINE_FRACTION: f64 = 1.0 / 3.0;
pub const SET_LEAD_4_DAMAGE_INCREASE: f32 = 0.5;
/// Ricochet: a Headshot kill's bullet goes on to the nearest other Zombie's head this close.
pub const SET_LEAD_6_RICOCHET_RANGE_M: f32 = 8.0;
pub const SET_BLADE_2_KNIFE_DAMAGE_INCREASE: f32 = 0.25;
/// Health a Knife kill gives back at Blade 4.
pub const SET_BLADE_4_HEAL: f32 = 10.0;
/// Cleave strikes every other Zombie in Knife range within this arc, centred on the swing.
pub const SET_BLADE_6_ARC_DEGREES: f32 = 120.0;
pub const SET_BLADE_6_TRAIL_RADIUS_M: f32 = 1.0;
pub const SET_BLADE_6_TRAIL_SECS: f32 = 2.0;
/// Seconds of Frost a Cleave trail patch gives a Zombie in it.
pub const SET_BLADE_6_TRAIL_FROST_SECS: f32 = 1.0;
pub const SET_SPARK_2_COOLDOWN_FACTOR: f32 = 0.9;
pub const SET_SPARK_6_AURA_TICK_SECS: f32 = 1.0;
pub const SET_SPARK_6_AURA_RADIUS_M: f32 = 3.0;
pub const SET_EMBER_2_DAMAGE_INCREASE: f32 = 0.2;
pub const SET_EMBER_2_BURN_SPEED_FACTOR: f32 = 1.2;
/// A burning Zombie takes this much damage, body and head, at Ember 4.
pub const SET_EMBER_4_DAMAGE_TAKEN_FACTOR: f32 = 1.25;
pub const SET_EMBER_6_PATCH_RADIUS_M: f32 = 1.5;
pub const SET_EMBER_6_PATCH_SECS: f32 = 2.0;
pub const SET_GOLD_2_POINTS_RATE: f32 = 0.1;
/// Jackpot: every this many Points earned drops a Power-up at the Player's feet.
pub const SET_GOLD_6_POINTS_PER_DROP: u64 = 4000;
pub const SET_GRIT_2_REGEN_FACTOR: f32 = 1.5;
/// Down guards Grit 4 gives at each Round's start.
pub const SET_GRIT_4_GUARDS_PER_ROUND: u32 = 1;
/// A Set Bonus tier's banner stays up this long.
pub const GAUNTLET_SET_BANNER_SECS: f32 = 2.5;

// Duo Boons (spec #182, Appendix A5)
/// Bullets a Knife kill puts back in the held Weapon's Magazine.
pub const DUO_GUN_AND_BLADE_BULLETS: u32 = 3;
/// Zombies each Zombie a Parting Shot Blast kills chains Shock to.
pub const DUO_BALL_LIGHTNING_CHAIN_ZOMBIES: u32 = 2;
/// A Headshot kill pays Blood Money this many times in all.
pub const DUO_GOLD_STANDARD_FACTOR: u64 = 2;
pub const DUO_CONSCRIPTS_SHOTS: u32 = 5;
pub const DUO_CONSCRIPTS_INTERVAL_SECS: f32 = 6.0;
/// Static Discharge also fires with this many Zombies or more within `DUO_STORM_SHELL_RADIUS_M`.
pub const DUO_STORM_SHELL_CROWD: usize = 5;
pub const DUO_STORM_SHELL_RADIUS_M: f32 = 3.0;
pub const DUO_STORM_SHELL_COOLDOWN_FACTOR: f32 = 0.5;
pub const DUO_THERMAL_SHOCK_RADIUS_M: f32 = 1.5;
/// Power-ups each Butcher's Bill drop makes in all.
pub const DUO_CUT_OF_THE_TAKE_DROPS: u32 = 2;
/// The share of its max health a Zombie Elbow Room flings outside loses.
pub const DUO_REPEL_BOARDERS_HEALTH_FRACTION: f32 = 0.10;
pub const DUO_LIVE_FUSE_TICK_SECS: f32 = 1.0;
pub const DUO_HOUSE_EDGE_AMMO_MODS: f32 = 1.0;
pub const DUO_GALVANISED_DEAD_CHAIN_ZOMBIES: u32 = 2;
/// One ally's hits set off Galvanised Dead at most this often.
pub const DUO_GALVANISED_DEAD_COOLDOWN_SECS: f32 = 2.0;
pub const DUO_SUPPLY_DROP_LETHALS: u32 = 1;
/// The free frag lands on the densest Zombie point this close to the Player.
pub const DUO_SUPPLY_DROP_RANGE_M: f32 = 10.0;
pub const DUO_SUPPLY_DROP_FLIGHT_SECS: f32 = 1.0;
/// How high the free frag's drawn arc rises above the straight line.
pub const DUO_SUPPLY_DROP_ARC_HEIGHT_M: f32 = 3.0;
pub const DUO_MARTYRS_RADIUS_M: f32 = 2.5;
/// A Proc's Family-coloured accent ring lasts this long; so does a Blast's sphere.
pub const GAUNTLET_PROC_ACCENT_SECS: f32 = 0.25;
/// A Proc borrowing an Ammo Mod's cue plays it at this pitch and share of its volume.
pub const GAUNTLET_PROC_CUE_PITCH: f32 = 1.2;
pub const GAUNTLET_PROC_CUE_GAIN: f32 = 0.7;
/// Thinning: one Proc cue plays at most once per gap, and at most this many of it at once.
pub const GAUNTLET_CUE_MIN_GAP_SECS: f32 = 0.08;
pub const GAUNTLET_CUE_MAX_VOICES: usize = 4;
/// How long a Proc cue counts as playing, for the voice cap (the spec gives no length; the
/// placeholder cues are about this long).
pub const GAUNTLET_CUE_VOICE_SECS: f32 = 0.5;
/// Thinning: past this many Proc visuals alive, a Proc casts without showing.
pub const GAUNTLET_PROC_FLASH_CAP: usize = 8;
/// Thinning: past this many accent rings alive, a Proc gets none.
pub const GAUNTLET_ACCENT_RING_CAP: usize = 4;

// The Gauntlet Run arc (spec #182: The Run arc; Threats: Bosses; Appendix B1)
/// A Run is this many Acts of `GAUNTLET_ACT_ROUNDS` Rounds; the last Round of each is a Boss Round,
/// and clearing the last Act's is the Win.
pub const GAUNTLET_ACTS: u32 = 3;
pub const GAUNTLET_ACT_ROUNDS: u32 = 10;
/// A Pact Offer replaces the Boon Offer after these Rounds; in Endless, after each Act's midpoint
/// (35, 45…) while unheld Pacts remain.
pub const GAUNTLET_PACT_ROUNDS: [u32; 3] = [5, 15, 25];
/// Scrip a cleared Boss Round adds to the Run's total, by Act; Endless pays the last.
pub const GAUNTLET_ACT_SCRIP_BONUS: [u64; 3] = [50, 100, 200];
/// A Boss's death pays every Player this × its Act in Points; Endless pays as Act 3.
pub const GAUNTLET_BOSS_POINTS_PER_ACT: u64 = 1000;
/// The warning cue and banner run this long before a Boss Round's Boss comes.
pub const GAUNTLET_BOSS_WARNING_SECS: f32 = 5.0;
/// A Boss's health: the Round's base Zombie health × this, by Act; Endless uses the last.
/// A Boss's health in Co-op, as a factor on the solo figure by Players (N = 1-4): BO1's Pentagon
/// Thief ratios. Stacks with Heat's Boss factor.
pub const BOSS_HEALTH_BY_PLAYERS: [f32; 4] = [1.0, 2.0, 2.67, 3.33];
pub const GAUNTLET_BOSS_HEALTH_MULTIPLIER: [f32; 3] = [30.0, 40.0, 50.0];
/// A Boss Round's Horde is this much of the usual (`HordeSize` ×).
pub const GAUNTLET_BOSS_ROUND_HORDE_FACTOR: f32 = 0.5;
/// The share of a Boss's max health a Knife kill roll (Cold Steel) takes instead of killing it.
pub const GAUNTLET_BOSS_KNIFE_KILL_SHARE: f32 = 0.02;
/// The Bloater: a Napalm that never detonates, at this scale. It drops a fire pool (Classic's
/// Napalm pool, `NAPALM_POOL_RADIUS` wide) lasting `_POOL_SECS` every `_POOL_EVERY_SECS`. At each
/// `_BURST_AT` share of its health it bursts a ring of fire that grows to `_BURST_RADIUS_M` over
/// `_BURST_SECS`, setting alight every Zombie it passes and hurting each Player it passes for
/// `_BURST_DAMAGE`.
pub const GAUNTLET_BLOATER_SCALE: f32 = 2.0;
pub const GAUNTLET_BLOATER_POOL_SECS: f32 = 6.0;
pub const GAUNTLET_BLOATER_POOL_EVERY_SECS: f32 = 1.5;
pub const GAUNTLET_BLOATER_BURST_AT: [f32; 2] = [0.66, 0.33];
pub const GAUNTLET_BLOATER_BURST_RADIUS_M: f32 = 6.0;
pub const GAUNTLET_BLOATER_BURST_SECS: f32 = 1.0;
pub const GAUNTLET_BLOATER_BURST_DAMAGE: f32 = 50.0;
/// The Pack Alpha: a Hellhound at this scale, with a Hellhound's speed and bite. Every
/// `_HOWL_SECS` it howls and calls `_PACK_SIZE` Hellhounds (at the latest Hellhound health tier,
/// outside the Horde), with at most `_MAX_HOUNDS` of its pack alive. They die Unpaid with it.
pub const GAUNTLET_PACK_ALPHA_SCALE: f32 = 2.0;
pub const GAUNTLET_PACK_ALPHA_HOWL_SECS: f32 = 20.0;
pub const GAUNTLET_PACK_ALPHA_PACK_SIZE: u32 = 4;
pub const GAUNTLET_PACK_ALPHA_MAX_HOUNDS: u32 = 8;
/// The Warden: a Sapper at this scale. At each `_HELMET_REFORMS_AT` share of its health its helmet
/// re-forms (holding until it has lost `SAPPER_HELMET_FRACTION` of its max health again), and each
/// Sabotage takes `_SABOTAGES` systems at once. Each costs `SAPPER_RESTORE_PRICE` to restore.
pub const GAUNTLET_WARDEN_SCALE: f32 = 1.5;
pub const GAUNTLET_WARDEN_HELMET_REFORMS_AT: [f32; 2] = [0.66, 0.33];
pub const GAUNTLET_WARDEN_SABOTAGES: u32 = 2;

/// Elites: an ordinary Zombie that gets one Elite Trait as it spawns. From Round
/// `_FIRST_ROUND` the chance is `_CHANCE_BASE` + `_CHANCE_PER_ROUND` per Round past it, capped at
/// `_CHANCE_MAX`, and at most `_MAX_ALIVE` are alive at once. An Elite kill pays its kill Points
/// `_POINTS_FACTOR` times over in all, and its Power-up drop chance is ×`_DROP_FACTOR`.
pub const GAUNTLET_ELITE_FIRST_ROUND: u32 = 6;
pub const GAUNTLET_ELITE_CHANCE_BASE: f64 = 0.02;
pub const GAUNTLET_ELITE_CHANCE_PER_ROUND: f64 = 0.005;
pub const GAUNTLET_ELITE_CHANCE_MAX: f64 = 0.15;
pub const GAUNTLET_ELITE_MAX_ALIVE: u32 = 3;
pub const GAUNTLET_ELITE_POINTS_FACTOR: u64 = 2;
pub const GAUNTLET_ELITE_DROP_FACTOR: f32 = 3.0;
/// Armoured: body hits do this share of their damage until the armour has soaked `_SOAK_FRACTION`
/// of its max health. Headshots are unarmoured.
pub const GAUNTLET_ELITE_ARMOURED_BODY_FACTOR: f32 = 0.25;
pub const GAUNTLET_ELITE_ARMOURED_SOAK_FRACTION: f32 = 0.5;
/// Splitter: on death, `_COUNT` Walkers each at `_HEALTH_FRACTION` of its max health.
pub const GAUNTLET_ELITE_SPLITTER_COUNT: u32 = 2;
pub const GAUNTLET_ELITE_SPLITTER_HEALTH_FRACTION: f32 = 0.3;
/// Volatile: on death, explodes after `_FUSE_SECS`, hurting a Player within `_RADIUS_M` for up to
/// `_DAMAGE`.
pub const GAUNTLET_ELITE_VOLATILE_FUSE_SECS: f32 = 1.0;
pub const GAUNTLET_ELITE_VOLATILE_RADIUS_M: f32 = 3.0;
pub const GAUNTLET_ELITE_VOLATILE_DAMAGE: f32 = 60.0;
/// Regenerating: after `_DELAY_SECS` without damage, heals `_FRACTION_PER_SEC` of its max health a second.
pub const GAUNTLET_ELITE_REGEN_DELAY_SECS: f32 = 3.0;
pub const GAUNTLET_ELITE_REGEN_FRACTION_PER_SEC: f32 = 0.10;
/// Rallying: other Zombies within `_RADIUS_M` move `_SPEED_FACTOR` times as fast.
pub const GAUNTLET_ELITE_RALLY_RADIUS_M: f32 = 6.0;
pub const GAUNTLET_ELITE_RALLY_SPEED_FACTOR: f32 = 1.25;
/// An Elite's emissive tint by trait: Armoured, Splitter, Volatile, Regenerating, Rallying.
pub const GAUNTLET_ELITE_TINTS: [[f32; 3]; 5] = [
    [0.55, 0.6, 0.65],
    [0.6, 0.15, 0.9],
    [1.0, 0.45, 0.05],
    [0.15, 0.9, 0.2],
    [0.95, 0.1, 0.1],
];

// Round variety (Appendix B3, B4, C): the Round Choice, its Challenges and Twists
/// The Round Choice's safe option carries a Challenge this often, otherwise it's Plain.
pub const GAUNTLET_SAFE_CHALLENGE_CHANCE: f64 = 0.6;
/// The Round Choice's Twist option carries a Challenge this often.
pub const GAUNTLET_TWIST_CHALLENGE_CHANCE: f64 = 0.5;
/// In Co-op the Round Choice's vote waits this long at most, then the votes cast decide it (no vote
/// at all picks the safe option). The world runs meanwhile, as it does for Offers.
pub const GAUNTLET_ROUND_CHOICE_COOP_SECS: f32 = BOON_OFFER_COOP_TIMEOUT_SECS;
/// The first Round a Round Choice can decide: Rounds 1 and 2 are always Plain.
pub const GAUNTLET_ROUND_CHOICE_FIRST_ROUND: u32 = 3;
/// Extra picks from the next Offer for surviving a Twist and meeting a Challenge in one Round.
pub const GAUNTLET_BOTH_EXTRA_PICKS: u32 = 1;
/// Blitz: seconds allowed per Zombie of the Horde, and the least it allows, from the first spawn.
pub const GAUNTLET_BLITZ_SECS_PER_ZOMBIE: f32 = 1.5;
pub const GAUNTLET_BLITZ_MIN_SECS: f32 = 45.0;
/// Fog: how far the Player can see through it, in metres.
pub const GAUNTLET_FOG_DISTANCE: f32 = 12.0;
/// Swarm: the Horde's factor and the Alive Cap's addition.
pub const GAUNTLET_SWARM_HORDE_FACTOR: f32 = 1.5;
pub const GAUNTLET_SWARM_ALIVE_CAP_BONUS: u32 = 8;
/// Low Gravity: the factor on the Player's gravity. Zombies are unchanged.
pub const GAUNTLET_LOW_GRAVITY_FACTOR: f32 = 0.4;
/// The Twist's colour (sRGB, warning violet).
pub const GAUNTLET_TWIST_COLOUR: [u8; 3] = [0x9B, 0x59, 0xD0];
/// How long the Twist banner shows beside the Round-start banner.
pub const GAUNTLET_TWIST_BANNER_SECS: f32 = 3.0;
/// How long a broken Challenge's line flashes red before it dims.
pub const GAUNTLET_CHALLENGE_BREACH_FLASH_SECS: f32 = 1.0;

// Pacts (Appendix B): fixed, held once, never scaled by Round
/// Distinct Pacts on one Pact Offer, or fewer if fewer are left.
pub const PACT_OFFER_SIZE: usize = 3;
pub const PACT_GLASS_JAW_DAMAGE_FACTOR: f32 = 2.0;
/// Taken off max Health: one swipe Downs without Juggernog.
pub const PACT_GLASS_JAW_MAX_HEALTH_LOSS: f32 = 40.0;
/// All Points ×2, added to Double Points' ×2 (×3 during it).
pub const PACT_GOLD_RUSH_POINTS_FACTOR: f32 = 2.0;
pub const PACT_GOLD_RUSH_PRICE_FACTOR: f32 = 1.25;
/// A killed Zombie's blast does this fraction of its max Health.
pub const PACT_SCORCHED_EARTH_HEALTH_FRACTION: f32 = 0.5;
pub const PACT_SCORCHED_EARTH_RADIUS_M: f32 = 2.0;
/// The blast goes off this high above the dead Zombie's feet, about its middle.
pub const PACT_SCORCHED_EARTH_BLAST_HEIGHT_M: f32 = 1.0;
pub const PACT_SCORCHED_EARTH_ZOMBIE_SPEED_FACTOR: f32 = 1.2;
pub const PACT_OPEN_BAR_HORDE_FACTOR: f32 = 1.25;
/// Self-Revives without Quick Revive, on top of it.
pub const PACT_UNDYING_SELF_REVIVES: u32 = 2;
pub const PACT_ARSENAL_BOX_PRICE_FACTOR: f32 = 2.0;
pub const PACT_ARSENAL_TEDDY_CHANCE_FACTOR: f32 = 2.0;
/// Pack-a-Punch and Repack prices.
pub const PACT_OVERCLOCKED_PRICE_FACTOR: f32 = 2.0;
pub const PACT_COLD_STEEL_RESERVE_FACTOR: f32 = 0.5;
pub const PACT_LIGHTNING_ROD_DROP_CHANCE_FACTOR: f32 = 0.5;
/// Damage beyond a kill carries to the nearest Zombie this close.
pub const PACT_OVERKILL_CARRY_RADIUS_M: f32 = 5.0;
/// Added to the Round's Alive Cap.
pub const PACT_OVERKILL_ALIVE_CAP_BONUS: u32 = 8;
pub const PACT_DEAD_RUN_MOVE_SPEED_FACTOR: f32 = 1.3;

// Scrip, Unlocks and Upgrade Tracks (Appendix B)
/// Unlock prices in Scrip. Commons and a few Rares are Unlocked from the first launch.
pub const UNLOCK_PRICE_RARE: u64 = 100;
pub const UNLOCK_PRICE_LEGENDARY: u64 = 250;
pub const UNLOCK_PRICE_PACT: u64 = 200;
/// Each Upgrade Track's Rank prices in Scrip, first Rank first. A Track has this many Ranks.
pub const UPGRADE_TRACK_RANK_PRICES: [u64; 5] = [50, 100, 150, 200, 250];
pub const TRACK_STARTING_POINTS_PER_RANK: u64 = 100;
pub const TRACK_WEAPON_DAMAGE_INCREASE_PER_RANK: f32 = 0.03;
pub const TRACK_MOVE_SPEED_INCREASE_PER_RANK: f32 = 0.02;
/// The Box spin price is multiplied by this once per Rank.
pub const TRACK_BOX_PRICE_FACTOR_PER_RANK: f32 = 0.95;
/// Extra seconds on timed Power-ups per Rank.
pub const TRACK_POWER_UP_DURATION_SECS_PER_RANK: f32 = 2.0;
/// The Banish Track's Rank prices in Scrip, first Rank first. The Track has this many Ranks.
pub const TRACK_BANISH_RANK_PRICES: [u64; 2] = [300, 600];
/// Banish charges each Banish Track Rank adds to a Run's start.
pub const TRACK_BANISHES_PER_RANK: u32 = 1;

// Kits (Appendix B6)
/// The Lead Kit starts with this Weapon in place of the M1911.
pub const KIT_LEAD_WEAPON: WeaponId = WeaponId::M14;
/// Spare Magazines of Reserve the Lead Kit's Weapon starts with.
pub const KIT_LEAD_RESERVE_MAGAZINES: u32 = 1;
/// Cards of the Blade Family the first Boon Offer is guaranteed under the Blade Kit.
pub const KIT_BLADE_FIRST_OFFER_FAMILY_CARDS: u32 = 1;
/// Points off Pack-a-Punch under the Spark Kit, until the first Pack-a-Punch is bought.
pub const KIT_SPARK_FIRST_PAP_DISCOUNT: u32 = 2500;
/// Lethals the Ember Kit starts with, in place of `FRAG_START`.
pub const KIT_EMBER_STARTING_LETHALS: u32 = 4;
/// Extra Lethals each new Round restocks under the Ember Kit.
pub const KIT_EMBER_RESTOCK_BONUS: u32 = 2;
/// Mystery Box spins the Gold Kit makes free (and Teddy-proof), the first one.
pub const KIT_GOLD_FREE_SPINS: u32 = 1;
/// Extra Self-Revives the Grit Kit gives.
pub const KIT_GRIT_SELF_REVIVES: u32 = 1;

// Commendations (Appendix B7): Scrip each pays once, by stable ID.
pub const COMMENDATION_FAMILY_SCRIP: u64 = 100;
pub const COMMENDATION_CLEAR_ACT_1_SCRIP: u64 = 100;
pub const COMMENDATION_CLEAR_ACT_2_SCRIP: u64 = 150;
pub const COMMENDATION_WIN_SCRIP: u64 = 300;
pub const COMMENDATION_ENDLESS_50_SCRIP: u64 = 300;
pub const COMMENDATION_HEAT_5_SCRIP: u64 = 400;
pub const COMMENDATION_HEAT_10_SCRIP: u64 = 500;
pub const COMMENDATION_HOLD_DUO_SCRIP: u64 = 100;
pub const COMMENDATION_THREE_DUOS_SCRIP: u64 = 300;
pub const COMMENDATION_SET_TIER_6_SCRIP: u64 = 250;
pub const COMMENDATION_FAMILY_WIN_SCRIP: u64 = 400;
pub const COMMENDATION_NO_PACT_SCRIP: u64 = 250;
pub const COMMENDATION_NO_JUGGERNOG_SCRIP: u64 = 250;
pub const COMMENDATION_NO_TRACKS_SCRIP: u64 = 400;
pub const COMMENDATION_NO_TOOLS_SCRIP: u64 = 300;
pub const COMMENDATION_ELITES_SCRIP: u64 = 200;
/// Elites to kill, across Runs, for its Commendation.
pub const COMMENDATION_ELITE_KILLS: u64 = 100;
/// The Endless Round to reach for its Commendation.
pub const COMMENDATION_ENDLESS_ROUND: u32 = 50;
/// The Heats a Win is had at for the two Heat Commendations.
pub const COMMENDATION_HEAT_WINS: [u32; 2] = [5, 10];
/// Distinct Boons of one Family for the 4-Boon and 6-Boon Set Bonus Commendations.
pub const COMMENDATION_FAMILY_TIER_BOONS: u32 = 4;
pub const COMMENDATION_SET_CAPSTONE_BOONS: u32 = 6;
/// Duo Boons held in one Run for its Commendation.
pub const COMMENDATION_DUOS_HELD: u32 = 3;
/// Seconds the Commendation banner shows.
pub const GAUNTLET_COMMENDATION_BANNER_SECS: f32 = 2.5;

// Muzzle flash, tracers and impact puffs
/// How long the muzzle flash and its light last after a shot, in seconds.
pub const MUZZLE_FLASH_SECS: f32 = 0.06;
/// The muzzle flash's size (edge of its cube, in metres) per class of Weapon.
pub const MUZZLE_FLASH_SIZE_SMALL: f32 = 0.05;
pub const MUZZLE_FLASH_SIZE_MEDIUM: f32 = 0.075;
pub const MUZZLE_FLASH_SIZE_LARGE: f32 = 0.115;
/// The muzzle light's brightness (lumens) at the instant of the shot, and how far it reaches.
pub const MUZZLE_LIGHT_INTENSITY: f32 = 120_000.0;
pub const MUZZLE_LIGHT_RANGE: f32 = 9.0;
/// How long an impact puff lasts, and the fastest it flies out, in metres per second.
pub const IMPACT_PUFF_SECS: f32 = 0.25;
pub const IMPACT_PUFF_SPEED: f32 = 2.5;
/// Puffs thrown by one impact on the world, on a Zombie, and on a Zombie's head.
pub const IMPACT_PUFFS_WORLD: u32 = 3;
pub const IMPACT_PUFFS_ZOMBIE: u32 = 4;
pub const IMPACT_PUFFS_HEADSHOT: u32 = 10;
/// Puff cube edge, in metres, for a normal impact and for a Headshot.
pub const IMPACT_PUFF_SIZE: f32 = 0.06;
pub const IMPACT_PUFF_SIZE_HEADSHOT: f32 = 0.09;
/// The most puffs alive at once, so a Train with an LMG stays cheap.
pub const IMPACT_PUFF_CAP: usize = 64;
/// Every this-many impacts draws a tracer from the muzzle, which lasts this long.
pub const TRACER_EVERY: u32 = 3;
pub const TRACER_SECS: f32 = 0.05;
pub const TRACER_WIDTH: f32 = 0.012;
/// How far a teammate's tracer reaches along their aim, in metres. Theirs has no impact to end at.
pub const TEAMMATE_TRACER_LENGTH: f32 = 14.0;
/// With sprites loaded, a flash card is this much longer than it is wide, and an impact sprite is
/// this many times the edge of the cube it replaces.
pub const MUZZLE_FLASH_CARD_ASPECT: f32 = 1.6;
pub const IMPACT_SPRITE_SCALE: f32 = 3.0;
/// How bright a flash sprite is drawn (it is added to the scene, so above 1 blooms).
pub const MUZZLE_FLASH_SPRITE_GAIN: f32 = 2.5;

// Co-op: teammate footsteps
/// Seconds between a walking teammate's footsteps, and a sprinting one's.
pub const TEAMMATE_STEP_SECS: f32 = 0.5;
pub const TEAMMATE_SPRINT_STEP_SECS: f32 = 0.3;
/// A teammate slower than this, in metres per second, makes no footsteps.
pub const TEAMMATE_STEP_MIN_SPEED: f32 = 0.5;
/// A teammate's stance rustle, as a linear volume: a touch over the Player's own.
pub const TEAMMATE_STANCE_RUSTLE_GAIN: f32 = 0.4;

// Co-op: the Room
/// The longest a Player's Name may be, in characters.
pub const PLAYER_NAME_MAX_CHARS: usize = 12;
/// The longest a Room's password may be, in characters.
pub const ROOM_PASSWORD_MAX_CHARS: usize = 16;
/// How many Players a Room holds: the Seats.
pub const ROOM_SEATS: usize = 4;
/// How many Players a Room needs before its Host can Start: a lone Host plays solo.
pub const ROOM_MIN_PLAYERS: usize = 2;
/// How often the Host tells the lobby the Room is still there, in seconds.
pub const LOBBY_BEAT_SECS: f32 = 10.0;
/// How long to wait before asking the lobby again after it couldn't be reached, in seconds.
pub const LOBBY_RETRY_SECS: f32 = 2.0;
/// How often the Join screen asks the lobby for the list afresh, in seconds.
pub const LOBBY_LIST_SECS: f32 = 5.0;

/// How far from a teammate a name tag is at full strength, and how far it has faded away to nothing.
pub const NAME_TAG_FADE_START: f32 = 12.0;
pub const NAME_TAG_FADE_END: f32 = 32.0;
/// How far above a teammate's head their name tag floats.
pub const NAME_TAG_LIFT: f32 = 0.3;
/// The size of a name tag's letters, in pixels.
pub const NAME_TAG_FONT_PX: f32 = 18.0;

// Co-op: movement over the network
/// How often the simulation steps: Bevy's default fixed rate, which the game never changes.
pub const FIXED_HZ: u32 = 64;
/// How often the Host tells each Player how things stand.
pub const SNAPSHOT_HZ: u32 = 32;
/// How many of a Player's last ticks of input each datagram carries, so one lost costs nothing.
pub const INPUT_RESEND: usize = 4;
/// How many snapshots behind the newest the other Players are shown, to always have two to
/// show between.
pub const INTERPOLATION_SNAPSHOTS: u32 = 2;
/// How many ticks of a remote Player's input the Host keeps in hand to start with, and how many
/// ticks it watches before keeping more or fewer.
pub const REMOTE_INPUT_DEPTH: u32 = 2;
pub const REMOTE_INPUT_WINDOW: u32 = 60;
/// A remote Player whose input has stopped coming for this many ticks stands still.
pub const REMOTE_STALL_TICKS: u32 = 32;
/// How many ticks of its own input a client keeps to replay, two seconds' worth.
pub const REPLAY_TICKS: usize = 128;

// Co-op: reconnects
/// How long a client whose way to the Host has broken keeps redialling before it offers Rejoin or
/// Leave, and how long it waits between dials, in seconds.
pub const RECONNECT_REDIAL_SECS: f32 = 30.0;
pub const RECONNECT_INTERVAL_SECS: f32 = 2.0;
/// How long a link may hear nothing from the other game before it counts as lost, in seconds.
pub const LINK_LOST_SILENCE_SECS: u64 = 5;
/// The most cosmetic effects (`Fx`) the Host sends in one frame; over it the newest are dropped.
pub const NET_FX_MAX_PER_FRAME: usize = 24;
/// How far a position is told to, in metres: the 1 cm that three `i16`s give a 650 m box around the
/// middle of the Map (see `wire_origin`).
pub const WIRE_POSITION_STEP: f32 = 0.01;
/// How far a puppet may stray from where it should be, in ticks, before it eases back, and how far
/// before it jumps.
pub const PUPPET_SLACK_TICKS: f32 = 2.0;
pub const PUPPET_JUMP_TICKS: f32 = 8.0;
/// How far ahead of where it should be the moment a puppet is shown at may be, in ticks, before it
/// is put back. Snapshots coming late only ever stop it, about 22 ticks ahead (see
/// `show_puppets`), so only a break in the Host's count of ticks goes past this.
pub const PUPPET_REWIND_TICKS: f32 = 32.0;
/// How long a correction of the `LocalPlayer`'s place takes to ease out of how it is drawn: the
/// time for the gap to shrink to about a third, in seconds. About 95% has gone in three times this.
pub const CORRECTION_EASE_SECS: f32 = 0.05;
/// A correction past this, in metres, is not eased: the Player has been moved, not put right.
pub const CORRECTION_SNAP_METRES: f32 = 1.0;
/// The most a snapshot may come to, in bytes: one QUIC datagram.
pub const SNAPSHOT_MAX_BYTES: usize = 1000;
/// The most Zombies, Hellhounds and Turned allies together a snapshot tells of. The worst a Run can have alive
/// at once is 78: the Alive Cap's top end of 48 with Overkill's 8 and Swarm's 8 (64, every Horde
/// Zombie, Hellhound, special and Nova Crawler counts toward it), 5 more from Splitter Elites
/// splitting past it (2 Walkers for each of Elite Surge's 5), and a Pack Alpha with its pack of 8,
/// who come outside the Horde. Allies sit outside the Alive Cap too: `GAUNTLET_TURNED_ALLY_CAP` (3)
/// plus up to 4 Bodyguards (Grit 6, one per Player) make 7 more (Classic's 15 s Turned cooldown
/// against the 20 s lifetime keeps it to about 8). Past that the dead and then the highest ids
/// are left out. The
/// worst case of each Gauntlet system is pinned in `run::gauntlet::snapshot_tests`.
pub const SNAPSHOT_MAX_CREATURES: usize = 87;
/// The most Special Zombies a snapshot names: the special slot's one, the Sapper, a Boss (the
/// Bloater is a Napalm and the Warden a Sapper) and the most Nova Crawlers alive, with room to
/// spare.
pub const SNAPSHOT_MAX_SPECIALS: usize = 12;
/// A Zombie that a snapshot has farther from where the one before had it than this has been
/// moved, not walked, and is shown there at once.
pub const PUPPET_SNAP_METRES: f32 = 6.0;
/// How long a Host keeps counting a client's Revive hold after the last word of it, in seconds:
/// a client sends one every frame it holds Use, and the stream can bunch them.
pub const REVIVE_HOLD_GRACE_SECS: f32 = 0.2;
/// How much a client's Health may regenerate before the Host tells it again, so the regen is not
/// a message every frame. A hit, a Down and a full bar are always told.
pub const HEALTH_TELL_STEP: f32 = 5.0;

// Water
/// How deep still water has to be, over its bed, to be Deep Water rather than Shallow.
pub const DEEP_WATER_DEPTH: f32 = 1.0;
/// The factor on a Player's or a Zombie's speed while their feet are in Shallow Water.
pub const WADE_SPEED_MULT: f32 = 0.7;
/// How far below its bed a pool still counts feet as in it (a body sinks a little into the floor).
pub const WATER_BED_SLACK: f32 = 0.5;
/// How high over a Deep Water pool's surface the invisible walls round it reach.
pub const WATER_EDGE_HEIGHT: f32 = 2.5;
/// How wide the foam strip is where Shallow Water meets Deep.
pub const WATER_FOAM_WIDTH: f32 = 0.6;

// Wading Points
/// How far a Wading Point is, at least, from Deep Water and from dry ground, so the spawn jitter
/// always lands in the surf.
pub const WADING_DEEP_CLEARANCE: f32 = 1.5;
/// How far, at most, a Wading Point is from the path node a risen Zombie sets off from.
#[cfg(test)]
pub const WADING_NAV_REACH: f32 = 3.5;
/// How wide (across) the ring of foam is when it has spread, and how long it takes.
pub const WADE_FOAM_RING_SIZE: f32 = 1.5;
pub const WADE_FOAM_RING_SECS: f32 = 1.0;
/// The drops of spray thrown up as a Zombie surfaces: how many, how high and how long they fly.
pub const WADE_SPRAY_DROPS: usize = 7;
pub const WADE_SPRAY_HEIGHT: f32 = 1.1;
pub const WADE_SPRAY_SECS: f32 = 0.6;

// The Tide (#374)
/// How long the bells toll before a Turn, in seconds, one toll a second.
pub const TIDE_BELL_SECS: f32 = 3.0;
/// How long the water takes to move to its next level, smoothstep-eased, in seconds.
pub const TIDE_TURN_SECS: f32 = 5.0;
/// How high over Deep Water a Player in the air is still Washed Up when the Tide lands.
pub const WASHED_UP_AIR_REACH: f32 = 3.0;
/// How long the white-blue splash over the screen lasts when a Player is Washed Up.
pub const WASHED_UP_SPLASH_SECS: f32 = 0.4;
/// How far a Player must be moved in a frame as the Tide lands to count as Washed Up on screen.
pub const WASHED_UP_MIN_MOVE: f32 = 1.0;

// Interactables' looks (#336)
/// A powered Perk Machine's or Pack-a-Punch's one small unshadowed point light, in lumens and
/// metres of reach, in its colour.
pub const MACHINE_LIGHT_INTENSITY: f32 = 30_000.0;
pub const MACHINE_LIGHT_RANGE: f32 = 5.0;

// Heat (Appendix B5): one entry per Degree, each Degree worth 1 Heat.
/// Scrip a Win adds per point of Heat: the Run's total is multiplied by `1 + this × Heat`.
pub const GAUNTLET_HEAT_SCRIP_PER_POINT: f64 = 0.1;
/// Inflation: `Price` ×.
pub const GAUNTLET_HEAT_INFLATION_PRICE_FACTOR: [f32; 3] = [1.10, 1.20, 1.35];
/// Thick Hide: `ZombieHealth` × on every kind but Bosses.
pub const GAUNTLET_HEAT_THICK_HIDE_HEALTH_FACTOR: [f32; 3] = [1.10, 1.20, 1.35];
/// Slow Mend: `HealthRegenDelay` × and `RoundRegen` ×.
pub const GAUNTLET_HEAT_SLOW_MEND_REGEN_DELAY_FACTOR: [f32; 2] = [2.0, 2.0];
pub const GAUNTLET_HEAT_SLOW_MEND_ROUND_REGEN: [f32; 2] = [1.0, 0.0];
/// Restless: `SprinterChance` Flat.
pub const GAUNTLET_HEAT_RESTLESS_SPRINTER_CHANCE: [f32; 3] = [0.10, 0.20, 0.35];
/// Lean Pickings: `PowerUpDropChance` × and `MaxAmmoInBag` ×.
pub const GAUNTLET_HEAT_LEAN_PICKINGS_DROP_FACTOR: [f32; 2] = [0.5, 0.5];
pub const GAUNTLET_HEAT_LEAN_PICKINGS_MAX_AMMO_IN_BAG: [f32; 2] = [1.0, 0.0];
/// Elite Surge: the Elite chance ×, its cap, the first Elite Round and the most alive at once.
pub const GAUNTLET_HEAT_ELITE_SURGE_CHANCE_FACTOR: [f32; 2] = [1.5, 2.0];
pub const GAUNTLET_HEAT_ELITE_SURGE_MAX: [f32; 2] = [0.225, 0.30];
pub const GAUNTLET_HEAT_ELITE_SURGE_FIRST_ROUND: [u32; 2] = [6, 3];
pub const GAUNTLET_HEAT_ELITE_SURGE_MAX_ALIVE: [u32; 2] = [3, 5];
/// Iron Bosses: a Boss's health × and the Boss Round's Horde factor.
pub const GAUNTLET_HEAT_IRON_BOSSES_HEALTH_FACTOR: [f32; 3] = [1.25, 1.5, 1.5];
pub const GAUNTLET_HEAT_IRON_BOSSES_HORDE_FACTOR: [f32; 3] = [0.5, 0.5, 1.0];
/// Tight Offers: the Reroll's base price and the base starting Banishes.
pub const GAUNTLET_HEAT_TIGHT_OFFERS_REROLL_BASE_PRICE: [u64; 2] = [2000, 2000];
pub const GAUNTLET_HEAT_TIGHT_OFFERS_STARTING_BANISHES: [u32; 2] = [1, 0];

// Map validation (`maps::validate`)
/// The most Zones a Map has (ADR 0011).
pub const MAP_MOST_ZONES: usize = 255;
/// The world bounds: no part of a Map is further than this from the origin along any axis. Within
/// it, every position goes on the wire (`WIRE_POSITION_STEP` reaches about 327 m from the middle of
/// a Map).
pub const MAP_BOUND: f32 = 320.0;
/// How far a Map's middle may be from x = 0 (ADR 0009) without a warning.
pub const MAP_OFF_CENTRE: f32 = 1.0;
/// A custom model's triangle cap (ADR 0011). The game's own models have about 2000.
pub const MODEL_TRIANGLE_CAP: u64 = 20_000;
/// A custom texture's longest side, in pixels (ADR 0011).
pub const TEXTURE_SIDE_CAP: u32 = 2048;
/// The performance budget: past these a Map is warned about, not refused. Triangles are those of
/// its floors, Walls and placed custom models.
pub const MAP_TRIANGLE_BUDGET: u64 = 250_000;
pub const MAP_PROP_BUDGET: usize = 300;
/// The most lamps that may be in sight (in range, nothing solid between) from one spot.
pub const MAP_LAMPS_IN_SIGHT_BUDGET: usize = 40;
/// Past this many lamps a Map is warned about outright, and sight isn't counted.
pub const MAP_LAMP_BUDGET: usize = 512;
/// A lamp that states no range is taken to reach this far, as an indoor lamp does.
pub const MAP_LAMP_RANGE: f32 = 25.0;
/// How high over a Zone's floor a lamp may hang and still be its Zone's: a street's lamp on a post
/// stands well over the Zone's top.
pub const MAP_LAMP_HEIGHT: f32 = 10.0;
/// How near a path node a Player must be able to come to something to buy or use it.
pub const MAP_BUY_REACH: f32 = 6.0;

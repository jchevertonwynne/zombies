//! What a Map File's `look` says of the sky, the fog and the ambient light, over its preset:
//!
//! - `sky`: the name of a built-in sky cubemap (a folder of `assets/skies/`), shown as the Skybox.
//!   It keeps the preset's sky brightness, or `DEFAULT_SKY_BRIGHTNESS` if the preset had none.
//! - `ambient_light`: the colour (red, green, blue, each 0 to 1) of the ambient light; all zero
//!   keeps the preset's. The preset's strength is kept, or `AMBIENT_BRIGHTNESS` if it had none.
//! - `fog_color`: the colour of the distance fog out of doors; all zero keeps the preset's.
//! - `fog_density`: 1 over the distance, in metres, at which the fog is thick; 0 keeps the
//!   preset's range. The fog starts at the same fraction of that distance as the usual fog does.

use bevy::prelude::Color;

use crate::maps::look::Look;
use crate::tuning::{AMBIENT_BRIGHTNESS, FOG_END, FOG_START};

use super::{Resolve, leak_str};

/// The skies the game ships, by folder name under `assets/skies/`.
pub const SKIES: [&str; 5] = ["belfast_sunset_puresky", "evening_road_01_puresky", "kloofendal_overcast_puresky", "overcast_soil_puresky", "qwantani_night_puresky"];

/// How bright a sky named by a Map File shows, in cd/m2, where its preset has no sky of its own.
pub const DEFAULT_SKY_BRIGHTNESS: f32 = 200.0;

/// The fog is never thicker than this (a density of 1 is fog ending a metre away).
const MAX_FOG_DENSITY: f32 = 1.0;

/// Whether `rgb` is a colour a Map File can set: each channel from 0 to 1.
fn colour_ok(rgb: [f32; 3]) -> bool {
    rgb.iter().all(|c| c.is_finite() && (0.0..=1.0).contains(c))
}

impl Resolve<'_> {
    /// `preset` with the Map File's own sky, ambient light and fog laid over it.
    pub(super) fn look_numbers(&mut self, mut look: Look) -> Look {
        let file = &self.map.look;
        if let Some(name) = file.sky.as_deref() {
            if SKIES.contains(&name) {
                let brightness = look.sky_map.map_or(DEFAULT_SKY_BRIGHTNESS, |(_, brightness)| brightness);
                look.sky_map = Some((leak_str(&format!("skies/{name}/sky.ktx2")), brightness));
            } else {
                self.refuse(format!("there is no sky called {name:?}"));
            }
        }
        let (ambient, fog, density) = (file.ambient_light, file.fog_color, file.fog_density);
        if !colour_ok(ambient) {
            self.refuse("its ambient light is a colour with a channel outside 0 to 1");
        } else if ambient != [0.0; 3] {
            look.ambient_colour = Color::srgb(ambient[0], ambient[1], ambient[2]);
            if look.ambient_brightness <= 0.0 {
                look.ambient_brightness = AMBIENT_BRIGHTNESS;
            }
        }
        if !colour_ok(fog) {
            self.refuse("its fog is a colour with a channel outside 0 to 1");
        } else if fog != [0.0; 3] {
            look.fog = Color::srgb(fog[0], fog[1], fog[2]);
        }
        if !density.is_finite() || !(0.0..=MAX_FOG_DENSITY).contains(&density) {
            self.refuse("its fog density is not from 0 to 1");
        } else if density > 0.0 {
            let end = 1.0 / density;
            look.fog_range = (end * FOG_START / FOG_END, end);
        }
        look
    }
}

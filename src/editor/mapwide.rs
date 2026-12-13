//! The Map-wide settings the editor changes: its name and description, its Look, the tint of each
//! Zone, and its ambient sounds. Plain edits of the `MapFile`, tested without a window;
//! `settings_panel` draws them.

use crate::storage::map_file::model::{MapFile, Outside, Paint, Rgb, Zone, ZoneDressing};

/// The longest a Map's name is (the file's own cap, `storage::map_file::load`).
pub const MAX_NAME: usize = 100;
/// The longest a Map's description is.
pub const MAX_DESCRIPTION: usize = 4000;

/// The Looks the game has, by the name a Map File gives (see `maps::look::preset`).
pub const PRESETS: [&str; 10] = ["night", "dam_night", "village_night", "dusk", "golden_hour", "overcast", "northern_dusk", "fogbound", "lamplight", "flare_night"];
/// The lamp styles a Map File names (see `maps::map::file::lighting`); none is bulbs.
pub const LAMP_STYLES: [&str; 4] = ["bulb", "tube", "pendant", "sodium"];
/// Where the sun's light falls when the file doesn't say (see `maps::map::file`).
pub const USUAL_SUN: [f32; 3] = [-1.0, -3.0, -2.0];
/// What a Zone is painted when it has no paint of its own: the outside's (`maps::map`).
pub const OUTSIDE_PAINT: Paint = Paint { floor: [0.15, 0.17, 0.12], wall: [0.3, 0.21, 0.17], trim: [0.42, 0.4, 0.36], light: [1.0, 0.75, 0.45] };

/// A name or text as typed, made one the file holds: no control characters (a description may
/// keep line breaks), cut to `most` characters.
fn tidy(typed: &str, most: usize, lines: bool) -> String {
    typed.chars().filter(|c| !c.is_control() || (lines && *c == '\n')).take(most).collect()
}

/// Names the Map. A name the file wouldn't take (empty) is left alone.
pub fn set_name(map: &mut MapFile, typed: &str) {
    let name = tidy(typed.trim(), MAX_NAME, false).trim_end().to_string();
    if !name.is_empty() {
        map.name = name;
    }
}

pub fn set_description(map: &mut MapFile, typed: &str) {
    map.description = tidy(typed, MAX_DESCRIPTION, true);
}

/// Picks the Look by name, or the game's usual with `None`.
pub fn set_preset(map: &mut MapFile, name: Option<&str>) {
    map.look.preset = name.map(str::to_string);
}

pub fn set_lamp_style(map: &mut MapFile, style: Option<&str>) {
    map.look.lamp_style = style.map(str::to_string);
}

/// Aims the sun's light, or goes back to the usual way with `None`.
pub fn set_sun(map: &mut MapFile, to: Option<[f32; 3]>) {
    map.look.sun = to.filter(|sun| sun.iter().all(|v| v.is_finite()) && sun.iter().any(|v| *v != 0.0));
}

/// The sky cubemap the Look shows, or the preset's with `None` (or a name the game hasn't).
pub fn set_sky(map: &mut MapFile, name: Option<&str>) {
    map.look.sky = name.filter(|name| crate::maps::map::file::sky::SKIES.contains(name)).map(str::to_string);
}

/// The ambient light's colour, each channel kept from 0 to 1; all zero keeps the preset's.
pub fn set_ambient_light(map: &mut MapFile, rgb: [f32; 3]) {
    map.look.ambient_light = clamp_rgb(rgb);
}

/// The distance fog's colour, each channel kept from 0 to 1; all zero keeps the preset's.
pub fn set_fog_color(map: &mut MapFile, rgb: [f32; 3]) {
    map.look.fog_color = clamp_rgb(rgb);
}

/// The fog's density (1 over the distance at which it is thick), kept from 0 to 1; 0 keeps the
/// preset's range.
pub fn set_fog_density(map: &mut MapFile, density: f32) {
    map.look.fog_density = if density.is_finite() { density.clamp(0.0, 1.0) } else { 0.0 };
}

fn clamp_rgb(rgb: [f32; 3]) -> [f32; 3] {
    rgb.map(|c| if c.is_finite() { c.clamp(0.0, 1.0) } else { 0.0 })
}

/// What the ground and the outer walls wear, or nothing of their own with `None`.
pub fn set_outside(map: &mut MapFile, to: Option<(String, String)>) {
    map.look.outside = to.map(|(floor, wall)| Outside { floor, wall });
}

/// Which part of a Zone's paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coat {
    Floor,
    Wall,
    Trim,
    Light,
}

impl Coat {
    pub const ALL: [Coat; 4] = [Coat::Floor, Coat::Wall, Coat::Trim, Coat::Light];

    pub fn label(self) -> &'static str {
        match self {
            Coat::Floor => "Floor",
            Coat::Wall => "Walls",
            Coat::Trim => "Trim",
            Coat::Light => "Lamps",
        }
    }

    fn of(self, paint: &mut Paint) -> &mut Rgb {
        match self {
            Coat::Floor => &mut paint.floor,
            Coat::Wall => &mut paint.wall,
            Coat::Trim => &mut paint.trim,
            Coat::Light => &mut paint.light,
        }
    }
}

/// What Zone `zone` is painted.
pub fn tint(map: &MapFile, zone: usize, coat: Coat) -> Option<Rgb> {
    let mut paint = map.zones.get(zone)?.dressing.as_ref().map_or(OUTSIDE_PAINT, |dressing| dressing.paint.clone());
    Some(*coat.of(&mut paint))
}

fn dressing(zone: &mut Zone) -> &mut ZoneDressing {
    zone.dressing.get_or_insert_with(|| ZoneDressing { paint: OUTSIDE_PAINT, ..ZoneDressing::default() })
}

/// Paints `coat` of Zone `zone`, giving the Zone paint of its own if it had none.
pub fn set_tint(map: &mut MapFile, zone: usize, coat: Coat, rgb: Rgb) {
    let Some(zone) = map.zones.get_mut(zone) else { return };
    let rgb = rgb.map(|channel| if channel.is_finite() { channel.clamp(0.0, 1.0) } else { 0.0 });
    *coat.of(&mut dressing(zone).paint) = rgb;
}

// ---- sound ----

/// The slot for the Map's bed loop, empty for none.
pub fn set_bed(map: &mut MapFile, typed: &str) {
    let name = typed.trim();
    map.ambient.bed = (!name.is_empty()).then(|| name.to_string());
}

pub fn add_sting(map: &mut MapFile, name: &str) {
    let name = name.trim();
    if !name.is_empty() {
        map.ambient.stings.push(name.to_string());
    }
}

pub fn remove_sting(map: &mut MapFile, n: usize) {
    if n < map.ambient.stings.len() {
        map.ambient.stings.remove(n);
    }
}

/// Adds a line to the soundscape (see `maps::map::file::ambience`).
pub fn add_scape_line(map: &mut MapFile, line: &str) {
    let line = line.trim();
    if !line.is_empty() {
        map.ambient.scape.push(line.to_string());
    }
}

pub fn remove_scape_line(map: &mut MapFile, n: usize) {
    if n < map.ambient.scape.len() {
        map.ambient.scape.remove(n);
    }
}

pub fn set_scape_line(map: &mut MapFile, n: usize, line: &str) {
    if let Some(slot) = map.ambient.scape.get_mut(n) {
        *slot = line.trim().to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox_dir;
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    fn greybox_mine() -> MapFile {
        let mut map = crate::editor::doc::tests::greybox().map().clone();
        map.creator = "Bo".into();
        map
    }
    use crate::editor::trial;
    use crate::storage::map_file::load::{self, MapSource};
    use crate::storage::save::tests::TempDir;

    fn built(map: &MapFile) -> crate::maps::map::MapId {
        let temp = TempDir::new(&format!("mapwide-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let dir = temp.0.join("map");
        load::store(&dir, map).unwrap();
        let back = load::load_dir(&dir, MapSource::Player).unwrap().map;
        assert_eq!(&back, map, "it comes back from the file as it went");
        trial::build(&back, &greybox_dir()).unwrap_or_else(|why| panic!("{why:?}"))
    }

    #[test]
    fn the_presets_are_the_games_looks() {
        for name in PRESETS {
            assert!(crate::maps::look::preset(name).is_some(), "{name}");
        }
        for style in LAMP_STYLES {
            let mut map = greybox_mine();
            set_lamp_style(&mut map, Some(style));
            built(&map);
        }
    }

    #[test]
    fn name_description_and_look_are_set_and_play() {
        let mut map = greybox_mine();
        set_name(&mut map, "  Fort\u{7}ress ");
        assert_eq!(map.name, "Fortress");
        set_name(&mut map, "   ");
        assert_eq!(map.name, "Fortress", "a blank name is not one");
        set_name(&mut map, &"x".repeat(MAX_NAME + 50));
        assert_eq!(map.name.chars().count(), MAX_NAME);
        set_name(&mut map, "Fortress");
        set_description(&mut map, "A keep.\nTwo\u{7} gates.");
        assert_eq!(map.description, "A keep.\nTwo gates.");
        set_preset(&mut map, Some("dusk"));
        set_sun(&mut map, Some([0.5, -2.0, 1.0]));
        set_sun(&mut map.clone(), Some([0.0; 3]));
        map.look.roofed = !map.look.roofed;
        map.look.bare_trees = true;
        let layout = built(&map).layout();
        assert_eq!(layout.name, "Fortress");
        assert_eq!(layout.sun, bevy::prelude::Vec3::new(0.5, -2.0, 1.0));
        assert_eq!(layout.roofed, map.look.roofed);
        assert_eq!(layout.look.sky, crate::maps::look::preset("dusk").unwrap().sky);
        // A zero sun points nowhere: it goes back to the usual.
        set_sun(&mut map, Some([0.0; 3]));
        assert_eq!(map.look.sun, None);
        // A Look the game hasn't is refused by validation, not played.
        set_preset(&mut map, Some("no-such-look"));
        let why = trial::build(&map, &greybox_dir()).unwrap_err();
        assert!(why.iter().any(|said| said.contains("no-such-look")), "{why:?}");
    }

    #[test]
    fn the_look_setters_keep_the_numbers_playable() {
        let mut map = greybox_mine();
        set_sky(&mut map, Some("no-such-sky"));
        assert_eq!(map.look.sky, None);
        set_sky(&mut map, Some("qwantani_night_puresky"));
        assert!(map.look.sky.is_some());
        set_ambient_light(&mut map, [2.0, -1.0, f32::NAN]);
        assert_eq!(map.look.ambient_light, [1.0, 0.0, 0.0]);
        set_fog_color(&mut map, [0.2, 0.3, 0.4]);
        set_fog_density(&mut map, 5.0);
        assert_eq!(map.look.fog_density, 1.0);
        set_fog_density(&mut map, f32::NAN);
        assert_eq!(map.look.fog_density, 0.0);
        set_ambient_light(&mut map, [0.1, 0.2, 0.3]);
        set_fog_density(&mut map, 0.02);
        built(&map);
    }

    #[test]
    fn the_looks_sky_fog_and_ambient_light_play_over_its_preset() {
        let mut map = greybox_mine();
        set_preset(&mut map, Some("dusk"));
        let usual = built(&map).layout().look;
        map.look.sky = Some("qwantani_night_puresky".into());
        map.look.ambient_light = [0.1, 0.2, 0.3];
        map.look.fog_color = [0.4, 0.5, 0.6];
        map.look.fog_density = 0.02;
        let look = built(&map).layout().look;
        assert_eq!(look.sky_map.map(|(file, _)| file), Some("skies/qwantani_night_puresky/sky.ktx2"));
        assert_eq!(look.sky_map.map(|(_, brightness)| brightness), usual.sky_map.map(|(_, brightness)| brightness));
        assert_eq!(look.ambient_colour, bevy::prelude::Color::srgb(0.1, 0.2, 0.3));
        assert_eq!(look.ambient_brightness, usual.ambient_brightness);
        assert_eq!(look.fog, bevy::prelude::Color::srgb(0.4, 0.5, 0.6));
        assert!((look.fog_range.1 - 50.0).abs() < 1e-3 && look.fog_range.0 < look.fog_range.1);
        // Zero numbers and no sky keep the preset's.
        map.look.sky = None;
        map.look.ambient_light = [0.0; 3];
        map.look.fog_color = [0.0; 3];
        map.look.fog_density = 0.0;
        assert_eq!(built(&map).layout().look, usual);
    }

    #[test]
    fn a_sky_fog_or_ambient_light_the_game_cannot_play_is_refused() {
        for (what, edit) in [
            ("no-such-sky", (|map: &mut MapFile| map.look.sky = Some("no-such-sky".into())) as fn(&mut MapFile)),
            ("ambient light", |map| map.look.ambient_light = [2.0, 0.0, 0.0]),
            ("fog is a colour", |map| map.look.fog_color = [f32::NAN, 0.0, 0.0]),
            ("fog density", |map| map.look.fog_density = -1.0),
            ("fog density", |map| map.look.fog_density = f32::INFINITY),
        ] {
            let mut map = greybox_mine();
            edit(&mut map);
            let why = trial::build(&map, &greybox_dir()).unwrap_err();
            assert!(why.iter().any(|said| said.contains(what)), "{what}: {why:?}");
        }
    }

    #[test]
    fn a_zone_is_tinted_and_the_tint_plays() {
        let mut map = greybox_mine();
        let was = tint(&map, 1, Coat::Wall).unwrap();
        set_tint(&mut map, 1, Coat::Wall, [0.9, 0.1, 2.0]);
        assert_eq!(tint(&map, 1, Coat::Wall), Some([0.9, 0.1, 1.0]));
        assert_ne!(tint(&map, 1, Coat::Wall).unwrap(), was);
        let id = built(&map);
        let painted = crate::maps::map::palette(id, Some(crate::maps::zone::ZoneId(1))).wall.to_srgba();
        assert!((painted.red - 0.9).abs() < 1e-4 && (painted.green - 0.1).abs() < 1e-4);
        assert_eq!(tint(&map, 99, Coat::Floor), None);
    }

    #[test]
    fn a_zone_that_had_no_paint_keeps_the_outsides_for_what_is_not_changed() {
        let mut map = greybox_mine();
        map.zones[0].dressing = None;
        set_tint(&mut map, 0, Coat::Light, [0.2, 0.3, 0.4]);
        assert_eq!(tint(&map, 0, Coat::Floor), Some(OUTSIDE_PAINT.floor));
        assert_eq!(tint(&map, 0, Coat::Light), Some([0.2, 0.3, 0.4]));
    }

    #[test]
    fn the_soundscape_is_edited_line_by_line_and_plays() {
        let mut map = greybox_mine();
        add_scape_line(&mut map, "  hums ");
        add_scape_line(&mut map, "");
        add_scape_line(&mut map, "bed RoomTone Indoors");
        assert_eq!(map.ambient.scape, ["hums", "bed RoomTone Indoors"]);
        set_scape_line(&mut map, 1, "bed RoomTone Outdoors");
        let layout = built(&map).layout();
        assert!(layout.sound.hums);
        remove_scape_line(&mut map, 0);
        assert_eq!(map.ambient.scape, ["bed RoomTone Outdoors"]);
        // Slots are kept as typed.
        set_bed(&mut map, " Wind ");
        add_sting(&mut map, "Crow");
        assert_eq!((map.ambient.bed.as_deref(), map.ambient.stings.len()), (Some("Wind"), 1));
        remove_sting(&mut map, 0);
        set_bed(&mut map, "");
        assert_eq!((map.ambient.bed.clone(), map.ambient.stings.len()), (None, 0));
    }
}

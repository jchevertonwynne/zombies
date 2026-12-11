//! The Map-wide panel, in `bevy_egui`: the Map's name and description, its thumbnail, Look, a tint
//! for each Zone, its mechanics each on or off with their numbers and placed parts, its ambient
//! sounds, and the Bench. What each button does to the Map is in `mapwide` and `mechanics`, which
//! are tested; this only draws them and passes on what was picked.

use bevy::prelude::*;
use bevy_egui::egui;

use crate::maps::map::textures::Material;
use crate::storage::map_file::model::MapFile;

use super::mapwide::{self, Coat};
use super::mechanics::{self, Kind};
use super::{Editor, benching, capture};

const ERROR: egui::Color32 = egui::Color32::from_rgb(255, 110, 90);
const GOOD: egui::Color32 = egui::Color32::LIGHT_GREEN;
/// No number typed into the panel goes further than this.
const FAR: f32 = 1000.0;

/// A Wing being made: the two Doors picked, its name, and which side is inside.
#[derive(Clone, Default)]
struct WingDraft {
    doors: [Option<usize>; 2],
    name: String,
    flip: bool,
}

pub fn show(ui: &mut egui::Ui, editor: &mut Editor, name: &str) {
    egui::CollapsingHeader::new("Map settings").default_open(true).show(ui, |ui| {
        let geometry = editor.geometry();
        let mut map = editor.doc.map().clone();
        let mut said = None;
        about(ui, &mut map);
        ui.separator();
        thumbnail(ui, editor, &map);
        ui.separator();
        look(ui, &mut map);
        ui.separator();
        tints(ui, &mut map);
        ui.separator();
        ui.strong("Mechanics");
        for kind in Kind::ALL {
            said = mechanic(ui, &mut map, &geometry, kind).or(said);
        }
        ui.separator();
        sounds(ui, &mut map);
        ui.separator();
        bench(ui, editor, name);
        // An unfinished edit stays one step of undo until the pointer and the keys are let go.
        editor.doc.replace(map);
        if let Some(said) = said {
            editor.say(said);
        }
    });
}

fn about(ui: &mut egui::Ui, map: &mut MapFile) {
    ui.strong("The Map");
    let mut name = map.name.clone();
    ui.horizontal(|ui| {
        ui.label("Name");
        if ui.add(egui::TextEdit::singleline(&mut name).char_limit(mapwide::MAX_NAME)).changed() {
            mapwide::set_name(map, &name);
        }
    });
    let mut description = map.description.clone();
    ui.label("Description");
    if ui.add(egui::TextEdit::multiline(&mut description).desired_rows(3).desired_width(f32::INFINITY).char_limit(mapwide::MAX_DESCRIPTION)).changed() {
        mapwide::set_description(map, &description);
    }
    ui.weak(format!("by {}", map.creator));
    for parent in map.lineage.iter().rev() {
        ui.weak(format!("from {} by {}", parent.name, parent.creator));
    }
}

fn thumbnail(ui: &mut egui::Ui, editor: &mut Editor, map: &MapFile) {
    ui.strong("Thumbnail");
    ui.horizontal(|ui| {
        if ui.button(format!("Take from the camera ({})", capture::KEY_NAME)).clicked() {
            editor.capture.ask();
        }
        match &map.thumbnail {
            Some(hash) => ui.colored_label(GOOD, format!("set ({})", hash.chars().take(8).collect::<String>())),
            None => ui.weak("none yet"),
        };
    });
    ui.weak(format!("Fly the camera to a good view, then press {} or the button: the panels go for a moment and the view is kept as the Map's picture.", capture::KEY_NAME));
}

fn pick<T: PartialEq + Clone>(ui: &mut egui::Ui, label: &str, current: &mut Option<T>, none: &str, options: impl IntoIterator<Item = (T, String)>) -> bool {
    let before = current.clone();
    let options: Vec<(T, String)> = options.into_iter().collect();
    let shown = options.iter().find(|(value, _)| Some(value) == current.as_ref()).map_or_else(|| none.to_string(), |(_, label)| label.clone());
    egui::ComboBox::from_label(label).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(current, None, none);
        for (value, name) in options {
            ui.selectable_value(current, Some(value), name);
        }
    });
    *current != before
}

fn look(ui: &mut egui::Ui, map: &mut MapFile) {
    ui.strong("Look");
    let mut preset = map.look.preset.clone();
    if pick(ui, "Sky, fog and light", &mut preset, "night (usual)", mapwide::PRESETS.map(|name| (name.to_string(), name.replace('_', " "))).to_vec()) {
        mapwide::set_preset(map, preset.as_deref());
    }
    let mut style = map.look.lamp_style.clone();
    if pick(ui, "Lamps", &mut style, "bulbs (usual)", mapwide::LAMP_STYLES.map(|name| (name.to_string(), name.to_string())).to_vec()) {
        mapwide::set_lamp_style(map, style.as_deref());
    }
    let mut own_sun = map.look.sun.is_some();
    if ui.checkbox(&mut own_sun, "Aim the sun or moon").changed() {
        mapwide::set_sun(map, own_sun.then_some(mapwide::USUAL_SUN));
    }
    if let Some(mut sun) = map.look.sun {
        let mut moved = false;
        ui.horizontal(|ui| {
            ui.label("Light falls toward x y z");
            for v in &mut sun {
                moved |= ui.add(egui::DragValue::new(v).speed(0.05).range(-FAR..=FAR).max_decimals(3)).changed();
            }
        });
        if moved {
            // A sun that is zero in all three points nowhere: it is kept as it was until one isn't.
            map.look.sun = Some(sun);
        }
    }
    ui.checkbox(&mut map.look.roofed, "Indoor Zones are roofed, lit by spot lamps");
    ui.checkbox(&mut map.look.bare_trees, "Trees are dead");
    let mut roof = map.look.ground_roof.is_some();
    if ui.checkbox(&mut roof, "Ground-floor roofs stop at their own height").changed() {
        map.look.ground_roof = roof.then_some(4.0);
    }
    if let Some(height) = &mut map.look.ground_roof {
        ui.horizontal(|ui| {
            ui.label("Roof height");
            ui.add(egui::DragValue::new(height).speed(0.05).range(0.5..=FAR));
        });
    }
    let mut outside = map.look.outside.is_some();
    if ui.checkbox(&mut outside, "Ground and outer walls have their own materials").changed() {
        let usual = || Material::ALL.first().map_or_else(String::new, |material| material.def().0.to_string());
        mapwide::set_outside(map, outside.then(|| (usual(), usual())));
    }
    if let Some(wears) = &mut map.look.outside {
        let materials = || Material::ALL.into_iter().map(|material| material.def().0.to_string());
        for (label, slot) in [("Ground", &mut wears.floor), ("Outer walls", &mut wears.wall)] {
            egui::ComboBox::from_label(label).selected_text(slot.clone()).show_ui(ui, |ui| {
                for material in materials() {
                    ui.selectable_value(slot, material.clone(), material);
                }
            });
        }
    }
    ui.weak("The Look sets the sky, fog and ambient light as a whole; the file's own sky, fog and light numbers are not played yet.");
}

fn tints(ui: &mut egui::Ui, map: &mut MapFile) {
    ui.strong("Zone tints");
    for zone in 0..map.zones.len() {
        let title = map.zones[zone].name.clone();
        egui::CollapsingHeader::new(title).id_salt(("tint", zone)).show(ui, |ui| {
            ui.horizontal(|ui| {
                for coat in Coat::ALL {
                    let Some(mut rgb) = mapwide::tint(map, zone, coat) else { continue };
                    ui.label(coat.label());
                    if ui.color_edit_button_rgb(&mut rgb).changed() {
                        mapwide::set_tint(map, zone, coat, rgb);
                    }
                }
            });
        });
    }
}

fn zone_names(map: &MapFile) -> Vec<(usize, String)> {
    map.zones.iter().enumerate().map(|(i, zone)| (i, zone.name.clone())).collect()
}

/// One mechanic: its switch, its numbers and its parts. Says what went wrong, if anything did.
fn mechanic(ui: &mut egui::Ui, map: &mut MapFile, geometry: &crate::maps::geometry::Geometry, kind: Kind) -> Option<String> {
    let mut said = None;
    let mut on = mechanics::is_on(map, kind);
    ui.horizontal(|ui| {
        if ui.checkbox(&mut on, kind.label()).changed() {
            let mut after = map.clone();
            match mechanics::set_on(&mut after, kind, on) {
                Ok(()) => *map = after,
                Err(why) => said = Some(why),
            }
        }
    });
    ui.weak(kind.blurb());
    let on = mechanics::is_on(map, kind);
    ui.add_enabled_ui(on, |ui| {
        for number in mechanics::numbers(kind, map) {
            let mut v = mechanics::value(map, kind, number.key).unwrap_or(number.default);
            ui.horizontal(|ui| {
                ui.label(number.label);
                let speed = if number.whole { 0.2 } else { 0.1 };
                if ui.add(egui::DragValue::new(&mut v).speed(speed).range(number.least..=number.most.max(number.least)).max_decimals(2)).changed() {
                    mechanics::set_value(map, kind, number.key, v);
                }
                if on && (v - number.default).abs() > f32::EPSILON {
                    ui.weak(format!("usual {}", number.default));
                }
            });
        }
    });
    let parts = match kind {
        Kind::Tide if on => tide_parts(ui, map),
        Kind::Quarantine => wing_parts(ui, map, geometry),
        Kind::Shifting if on => piece_parts(ui, map),
        _ => None,
    };
    ui.add_space(4.0);
    parts.or(said)
}

fn tide_parts(ui: &mut egui::Ui, map: &mut MapFile) -> Option<String> {
    let mut said = None;
    ui.label("Canals: the surface at Low, Mid and High");
    let mut remove = None;
    if let Some(tide) = &mut map.mechanics.tide {
        for (n, canal) in tide.canals.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut canal.name).desired_width(80.0));
                for level in [&mut canal.low, &mut canal.mid, &mut canal.high] {
                    ui.add(egui::DragValue::new(level).speed(0.05).range(-FAR..=FAR).max_decimals(3));
                }
                if ui.small_button("Remove").clicked() {
                    remove = Some(n);
                }
            });
        }
    }
    if let Some(n) = remove {
        said = mechanics::remove_canal(map, n).err();
    }
    if ui.button("Add a Canal").clicked() {
        said = mechanics::add_canal(map).err().or(said);
    }
    let canals = mechanics::canals(map).to_vec();
    for (zone, pool, canal) in mechanics::pools(map) {
        let mut chosen = canal;
        let label = format!("{} pool {}", map.zones[zone].name, pool + 1);
        if pick(ui, &label, &mut chosen, "still water", canals.iter().enumerate().map(|(n, canal)| (n as u8, canal.name.clone()))) {
            mechanics::set_pool_canal(map, zone, pool, chosen);
        }
    }
    ui.weak("Each Canal is outlined in the world at its three levels: blue low, cyan mid, white high.");
    said
}

fn wing_parts(ui: &mut egui::Ui, map: &mut MapFile, geometry: &crate::maps::geometry::Geometry) -> Option<String> {
    let mut said = None;
    let mut remove = None;
    for (n, wing) in mechanics::wings(map).iter().enumerate() {
        ui.horizontal(|ui| {
            let mut name = wing.name.clone();
            if ui.add(egui::TextEdit::singleline(&mut name).desired_width(120.0)).changed() {
                mechanics::rename_wing(map, n, &name);
            }
            ui.weak(format!("doorways at {:.0},{:.0} and {:.0},{:.0}", wing.doorways[0].at[0], wing.doorways[0].at[2], wing.doorways[1].at[0], wing.doorways[1].at[2]));
            if ui.small_button("Remove").clicked() {
                remove = Some(n);
            }
        });
    }
    if let Some(n) = remove {
        mechanics::remove_wing(map, n);
    }
    let id = ui.id().with("wing-draft");
    let mut draft: WingDraft = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
    let doors = mechanics::wing_doors(map, geometry);
    ui.label("Make a Wing from two bought Doors");
    for slot in 0..2 {
        pick(ui, &format!("Doorway {}", slot + 1), &mut draft.doors[slot], "(pick a Door)", doors.iter().map(|(door, label)| (*door, label.clone())));
    }
    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut draft.name).desired_width(120.0));
    });
    ui.checkbox(&mut draft.flip, "The Zone each Door names first is the inside");
    let ready = draft.doors[0].is_some() && draft.doors[1].is_some();
    if ui.add_enabled(ready, egui::Button::new("Add the Wing")).clicked()
        && let [Some(a), Some(b)] = draft.doors
    {
        match mechanics::add_wing(map, geometry, a, b, &draft.name, draft.flip) {
            Ok(()) => draft = WingDraft::default(),
            Err(why) => said = Some(why),
        }
    }
    ui.data_mut(|data| data.insert_temp(id, draft));
    if mechanics::is_on(map, Kind::Quarantine) {
        ui.weak("Each doorway is marked in the world with its Door's frame and an arrow out toward the outside.");
    }
    said
}

fn piece_parts(ui: &mut egui::Ui, map: &mut MapFile) -> Option<String> {
    let mut said = None;
    let mut remove = None;
    let zones = zone_names(map);
    for (n, piece) in map.mechanics.pieces.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("Piece {} in {}", n + 1, zones.get(usize::from(piece.zone)).map_or("?", |(_, name)| name.as_str())));
            if ui.small_button("Remove").clicked() {
                remove = Some(n);
            }
        });
        for (l, leaf) in piece.leaves.iter_mut().enumerate() {
            for (label, value) in [("Leaf hinge", &mut leaf.hinge), ("Leaf size", &mut leaf.size)] {
                ui.horizontal(|ui| {
                    ui.label(format!("{label} {}", l + 1));
                    for v in value.iter_mut() {
                        ui.add(egui::DragValue::new(v).speed(0.05).range(-FAR..=FAR).max_decimals(3));
                    }
                });
            }
        }
        for (r, rest) in piece.rests.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Rest {} slides each Leaf to", r + 1));
                for v in &mut rest.at {
                    ui.add(egui::DragValue::new(v).speed(0.05).range(-FAR..=FAR).max_decimals(3));
                }
            });
        }
        for (v, lever) in piece.levers.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Lever {} at", v + 1));
                for c in &mut lever.at {
                    ui.add(egui::DragValue::new(c).speed(0.05).range(-FAR..=FAR).max_decimals(3));
                }
            });
        }
    }
    if let Some(n) = remove {
        mechanics::remove_piece(map, n);
    }
    if ui.button("Add a Piece in the first Zone").clicked() {
        said = mechanics::add_piece(map, 0).err();
    }
    ui.weak("Pieces are drawn in the world in orange, a sphere at each Lever.");
    said
}

fn sounds(ui: &mut egui::Ui, map: &mut MapFile) {
    ui.strong("Ambient sound");
    let mut lines = map.ambient.scape.clone();
    let mut remove = None;
    for (n, line) in lines.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            if ui.add(egui::TextEdit::singleline(line).desired_width(200.0)).changed() {
                mapwide::set_scape_line(map, n, line);
            }
            if ui.small_button("Remove").clicked() {
                remove = Some(n);
            }
        });
    }
    if let Some(n) = remove {
        mapwide::remove_scape_line(map, n);
    }
    let id = ui.id().with("scape-draft");
    let mut draft: String = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut draft).hint_text("hums, boilers 6, bed RoomTone Indoors").desired_width(200.0));
        if ui.button("Add a sound").clicked() {
            mapwide::add_scape_line(map, &draft);
            draft.clear();
        }
    });
    ui.data_mut(|data| data.insert_temp(id, draft));
    let mut bed = map.ambient.bed.clone().unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Bed slot");
        if ui.add(egui::TextEdit::singleline(&mut bed).desired_width(140.0)).changed() {
            mapwide::set_bed(map, &bed);
        }
    });
    let id = ui.id().with("sting-draft");
    let mut sting: String = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();
    let mut remove = None;
    for (n, name) in map.ambient.stings.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("Sting: {name}"));
            if ui.small_button("Remove").clicked() {
                remove = Some(n);
            }
        });
    }
    if let Some(n) = remove {
        mapwide::remove_sting(map, n);
    }
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut sting).hint_text("sting name").desired_width(140.0));
        if ui.button("Add a sting").clicked() {
            mapwide::add_sting(map, &sting);
            sting.clear();
        }
    });
    ui.data_mut(|data| data.insert_temp(id, sting));
    if map.ambient.bed.is_some() || !map.ambient.stings.is_empty() {
        ui.colored_label(ERROR, "The bed and stings slots are kept in the file, but the game can't play them from a file yet: validation refuses the Map until they are empty.");
    }
}

fn bench(ui: &mut egui::Ui, editor: &mut Editor, name: &str) {
    ui.strong("Bench");
    ui.horizontal(|ui| {
        if ui.add_enabled(!editor.bench.running(), egui::Button::new("Bench this Map")).clicked() {
            editor.doc.commit();
            let map = editor.doc.as_mine(name);
            editor.bench = match benching::start(&map, editor.doc.dir()) {
                Ok(run) => benching::State::Running(run),
                Err(why) => benching::State::Done(Err(why)),
            };
        }
        if let Some(elapsed) = editor.bench.elapsed() {
            ui.spinner();
            ui.label(format!("{} s of about 70", elapsed.as_secs()));
        }
    });
    match &editor.bench {
        benching::State::Idle => {
            ui.weak("A late Round at the Alive Cap in Co-op, timed at 1080p, in a second window. Keep that window in front and leave it alone; the editor stays yours.");
        }
        benching::State::Running(_) => {
            ui.weak("Running in its own window: keep it in front and the machine idle until it closes.");
        }
        benching::State::Done(Ok(report)) => {
            let colour = if report.within_budget() && report.trusted() { GOOD } else { ERROR };
            ui.colored_label(colour, report.summary());
        }
        benching::State::Done(Err(why)) => {
            ui.colored_label(ERROR, why);
        }
    }
}

//! The editor's panels, in `bevy_egui`: the tool bar, the outliner of everything in the Map by
//! kind, the selection's properties, the catalogue, and what validation says.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use crate::economy::perk::Perk;
use crate::maps::map::PropKind;
use crate::maps::map::textures::Material;
use crate::maps::validate::{MachineList, Severity};
use crate::storage::map_file::model::{DoorKind, MapFile, SpawnKind};
use crate::storage::settings::{SaveDir, Settings};
use crate::tuning::PLAYER_NAME_MAX_CHARS;
use crate::weapons::arsenal::WeaponId;
use crate::weapons::wall_weapon::wall_price;

use super::catalogue;
use super::mechanics;
use super::draw;
use super::paths;
use super::settings_panel;
use super::item::{self, Item, Part};
use super::ops::{self, Turning};
use super::tools::{GizmoMode, snapped_spot};
use super::{Ask, Editor, trial};

const GRIDS: [f32; 5] = [0.0, 0.1, 0.25, 0.5, 1.0];
/// Rotation snaps, in degrees.
const TURNS: [f32; 5] = [0.0, 5.0, 15.0, 45.0, 90.0];
const ERROR: egui::Color32 = egui::Color32::from_rgb(255, 110, 90);
const WARNING: egui::Color32 = egui::Color32::from_rgb(240, 190, 70);
/// No coordinate typed into a panel goes further than this.
const FAR: f32 = 1000.0;

/// A Name as typed, made one the game keeps.
pub fn clean_name(typed: &str) -> String {
    typed.trim().chars().filter(|c| !c.is_control()).take(PLAYER_NAME_MAX_CHARS).collect::<String>().trim_end().to_string()
}

pub fn show(mut contexts: EguiContexts, mut editor: ResMut<Editor>, mut settings: ResMut<Settings>, save_dir: Res<SaveDir>) -> Result {
    let ctx = contexts.ctx_mut()?.clone();
    if editor.needs_name() {
        ask_name(&ctx, &mut editor, &mut settings);
        return Ok(());
    }
    // A picture of the view is being taken: nothing of the panels is in it.
    if editor.capture.hides_panels() {
        return Ok(());
    }
    let mut root = egui::Ui::new(ctx.clone(), "map-editor".into(), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()));
    egui::Panel::top("editor-tools").show(&mut root, |ui| toolbar(ui, &mut editor, &settings.name));
    egui::Panel::bottom("editor-checks").resizable(true).default_size(130.0).show(&mut root, |ui| checks(ui, &mut editor));
    egui::Panel::left("editor-outliner").resizable(true).default_size(230.0).show(&mut root, |ui| outliner(ui, &mut editor));
    egui::Panel::right("editor-properties").resizable(true).default_size(300.0).show(&mut root, |ui| {
        egui::ScrollArea::vertical().id_salt("editor-right").auto_shrink([false, false]).show(ui, |ui| {
            properties(ui, &mut editor);
            ui.separator();
            super::assets::section(ui, &mut editor, &settings.name, save_dir.0.as_deref());
            ui.separator();
            draw_section(ui, &mut editor);
            ui.separator();
            paths_section(ui, &mut editor);
            ui.separator();
            settings_panel::show(ui, &mut editor, &settings.name);
            ui.separator();
            catalogue_list(ui, &mut editor);
        });
    });
    Ok(())
}

/// Before anything else, a Name: it is who a saved Map is by.
fn ask_name(ctx: &egui::Context, editor: &mut Editor, settings: &mut Settings) {
    egui::Modal::new("editor-name".into()).show(ctx, |ui| {
        ui.heading("Your Name");
        ui.label("Maps you save are yours, under this Name.");
        let typed = ui.add(egui::TextEdit::singleline(&mut editor.name_entry).char_limit(PLAYER_NAME_MAX_CHARS));
        typed.request_focus();
        let name = clean_name(&editor.name_entry);
        let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
        if (ui.add_enabled(!name.is_empty(), egui::Button::new("Open the Map Editor")).clicked() || entered) && !name.is_empty() {
            settings.name = name;
        }
    });
}

fn toolbar(ui: &mut egui::Ui, editor: &mut Editor, name: &str) {
    ui.horizontal_wrapped(|ui| {
        let map = editor.doc.map();
        let star = if editor.doc.dirty() { " *" } else { "" };
        ui.strong(format!("{}{star}", map.name));
        ui.label(if editor.doc.is_mine(name) { format!("yours, {name}") } else { format!("by {}: saving Forks it", map.creator) });
        ui.separator();
        if ui.add_enabled(editor.doc.can_undo(), egui::Button::new("Undo")).clicked() {
            editor.undo();
        }
        if ui.add_enabled(editor.doc.can_redo(), egui::Button::new("Redo")).clicked() {
            editor.redo();
        }
        if ui.button("Save").clicked() {
            editor.asked = Some(Ask::Save);
        }
        if ui.button(format!("Play from here ({})", trial::KEY_NAME)).clicked() {
            editor.asked = Some(Ask::Play);
        }
        ui.separator();
        for (mode, label) in [(GizmoMode::Move, "1 Move"), (GizmoMode::Rotate, "2 Rotate"), (GizmoMode::Scale, "3 Scale")] {
            ui.selectable_value(&mut editor.mode, mode, label);
        }
        egui::ComboBox::from_id_salt("editor-grid").selected_text(format!("Grid {} m", editor.grid)).show_ui(ui, |ui| {
            for grid in GRIDS {
                ui.selectable_value(&mut editor.grid, grid, if grid == 0.0 { "Off".into() } else { format!("{grid} m") });
            }
        });
        egui::ComboBox::from_id_salt("editor-turn").selected_text(format!("Turn {:.0} deg", editor.turn.to_degrees())).show_ui(ui, |ui| {
            for turn in TURNS {
                ui.selectable_value(&mut editor.turn, turn.to_radians(), if turn == 0.0 { "Free".into() } else { format!("{turn} deg") });
            }
        });
        ui.checkbox(&mut editor.ceilings, "Ceilings");
        if ui.button("Close").clicked() {
            editor.asked = Some(Ask::Close);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.weak("Right mouse + WASD, Q/E to fly. R turns, Del deletes, Cmd/Ctrl+Z undoes, +Shift redoes, Cmd/Ctrl+S saves.");
        if !editor.status.is_empty() {
            ui.separator();
            ui.label(&editor.status);
        }
    });
}

fn checks(ui: &mut egui::Ui, editor: &mut Editor) {
    let revision = editor.doc.revision();
    let mut chosen = None;
    let (errors, warnings) = editor.checker.found.as_ref().map_or((0, 0), |found| (found.report.errors().count() + found.unplayable.len(), found.report.warnings().count()));
    ui.horizontal(|ui| {
        ui.strong("Validation");
        ui.colored_label(if errors > 0 { ERROR } else { egui::Color32::LIGHT_GREEN }, format!("{errors} errors"));
        ui.colored_label(if warnings > 0 { WARNING } else { egui::Color32::GRAY }, format!("{warnings} warnings"));
        if editor.checker.stale(revision) {
            ui.spinner();
            ui.weak("checking...");
        }
    });
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for refusal in &editor.refusals {
            ui.colored_label(ERROR, format!("Can't play: {refusal}"));
        }
        let Some(found) = &editor.checker.found else { return };
        for (item, why) in &found.unplayable {
            if ui.link(egui::RichText::new(format!("Error: {why}")).color(ERROR)).clicked() {
                chosen = Some(*item);
            }
        }
        let findings = found.report.errors().chain(found.report.warnings());
        for finding in findings {
            let (colour, kind) = if finding.severity() == Severity::Error { (ERROR, "Error") } else { (WARNING, "Warning") };
            if ui.link(egui::RichText::new(format!("{kind}: {finding}")).color(colour)).clicked() {
                chosen = item::of_place(finding.place);
            }
        }
    });
    if let Some(item) = chosen {
        editor.focus(item);
    }
}

fn outliner(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.strong("In this Map");
    let mut chosen = None;
    let mut focused = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let map = editor.doc.map();
        for (kind, items) in item::all(map) {
            let holds = editor.selected.is_some_and(|selected| items.contains(&selected));
            let header = egui::CollapsingHeader::new(format!("{kind} ({})", items.len())).id_salt(kind);
            // The group with the selection opens itself as the selection changes.
            let header = if holds && editor.reveal { header.open(Some(true)) } else { header };
            header.show(ui, |ui| {
                for item in items {
                    let response = ui.selectable_label(editor.selected == Some(item), item::label(map, item));
                    if holds && editor.reveal && editor.selected == Some(item) {
                        response.scroll_to_me(Some(egui::Align::Center));
                    }
                    if response.clicked() {
                        chosen = Some(item);
                    }
                    if response.double_clicked() {
                        focused = Some(item);
                    }
                }
            });
        }
    });
    editor.reveal = false;
    if let Some(item) = chosen {
        editor.selected = Some(item);
    }
    if let Some(item) = focused {
        editor.focus(item);
    }
}

fn number(ui: &mut egui::Ui, value: &mut f32, speed: f32) -> bool {
    ui.add(egui::DragValue::new(value).speed(speed).range(-FAR..=FAR).max_decimals(3)).changed()
}

fn triple(ui: &mut egui::Ui, label: &str, value: &mut [f32; 3]) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        value.iter_mut().fold(false, |changed, v| number(ui, v, 0.05) | changed)
    })
    .inner
}

/// A choice of names. Says whether another was picked.
fn choice(ui: &mut egui::Ui, label: &str, current: &mut String, options: impl IntoIterator<Item = String>) -> bool {
    let mut changed = false;
    egui::ComboBox::from_label(label).selected_text(current.clone()).show_ui(ui, |ui| {
        for option in options {
            changed |= ui.selectable_value(current, option.clone(), option).changed();
        }
    });
    changed
}

fn material(ui: &mut egui::Ui, label: &str, current: &mut Option<String>) {
    let mut name = current.clone().unwrap_or_else(|| "(none)".into());
    let options = std::iter::once("(none)".to_string()).chain(Material::ALL.into_iter().map(|material| material.def().0.to_string()));
    if choice(ui, label, &mut name, options) {
        *current = Some(name).filter(|name| name != "(none)");
    }
}

fn zone_choice(ui: &mut egui::Ui, label: &str, names: &[String], current: &mut Option<u8>, none: Option<&str>) {
    let name = |zone: Option<u8>| zone.and_then(|zone| names.get(usize::from(zone))).map_or_else(|| none.unwrap_or("?").to_string(), Clone::clone);
    egui::ComboBox::from_label(label).selected_text(name(*current)).show_ui(ui, |ui| {
        if none.is_some() {
            ui.selectable_value(current, None, name(None));
        }
        for (zone, name) in (0..=u8::MAX).zip(names) {
            ui.selectable_value(current, Some(zone), name);
        }
    });
}

fn wall_and_along(ui: &mut egui::Ui, on: &mut crate::storage::map_file::model::OnWall, walls: usize) {
    ui.horizontal(|ui| {
        ui.label("Wall");
        ui.add(egui::DragValue::new(&mut on.wall).range(0..=walls.saturating_sub(1) as u32));
        ui.label("along");
        number(ui, &mut on.at, 0.05);
    });
}

/// The rows every item that has them shares: where it is, which way it faces and how big it is.
fn shared(ui: &mut egui::Ui, editor: &mut Editor, map: &mut MapFile, item: Item) {
    let geometry = editor.geometry();
    let placed = !matches!(item, Item::Window(_) | Item::Door(_) | Item::Opening(_)) && !matches!(item, Item::Machine(list, i) if item::machine(map, list, i).is_some_and(|machine| machine.mount.is_some()));
    if placed && let Some(spot) = snapped_spot(map, &geometry, item) {
        let mut at = spot.to_array();
        if triple(ui, "At x y z", &mut at) {
            ops::translate(map, item, Vec3::from(at) - spot);
        }
    }
    match ops::turning(map, item) {
        Turning::None => {}
        Turning::Quarter => {
            ui.horizontal(|ui| {
                ui.label("Turn");
                if ui.button("Quarter left").clicked() {
                    ops::rotate(map, item, FRAC_PI_2);
                }
                if ui.button("Quarter right").clicked() {
                    ops::rotate(map, item, -FRAC_PI_2);
                }
            });
        }
        Turning::Free => {
            let yaw = match item {
                Item::SpawnPoint(i) => map.spawn_points.get(i).map(|spawn| spawn.at.yaw),
                Item::Seat(i) => map.seats.get(i).map(|seat| seat.yaw),
                Item::Prop(i) => map.props.get(i).map(|prop| prop.at.yaw),
                Item::Machine(list, i) => item::machine(map, list, i).map(|machine| machine.at.yaw),
                Item::Mainframe => map.machines.mainframe.as_ref().map(|mainframe| mainframe.at.yaw),
                _ => None,
            };
            if let Some(yaw) = yaw {
                let mut degrees = yaw.to_degrees();
                ui.horizontal(|ui| {
                    ui.label("Facing (degrees from south)");
                    if ui.add(egui::DragValue::new(&mut degrees).speed(1.0).range(-360.0..=360.0)).changed() {
                        ops::rotate(map, item, degrees.to_radians() - yaw);
                    }
                });
            }
        }
    }
    let scaling = ops::scaling(item);
    if scaling.contains(&true) && !matches!(item, Item::Wall(_) | Item::Opening(_)) && let Some(bounds) = item::bounds(map, &geometry, item) {
        let size = bounds.half * 2.0;
        ui.horizontal(|ui| {
            ui.label("Size");
            for axis in 0..3 {
                let mut value = size[axis];
                if ui.add_enabled(scaling[axis], egui::DragValue::new(&mut value).speed(0.05).range(ops::LEAST_SIZE..=FAR).max_decimals(3)).changed() && size[axis] > 1e-3 {
                    let mut factor = Vec3::ONE;
                    factor[axis] = value / size[axis];
                    ops::scale(map, item, factor);
                }
            }
        });
    }
}

/// The rows that are one kind of item's own.
fn own(ui: &mut egui::Ui, map: &mut MapFile, item: Item) {
    let zones: Vec<String> = map.zones.iter().map(|zone| zone.name.clone()).collect();
    let walls = map.walls.len();
    match item {
        Item::Zone(i) => {
            let Some(zone) = map.zones.get_mut(i) else { return };
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut zone.name);
            });
            ui.checkbox(&mut zone.indoor, "Indoor");
            material(ui, "Floor", &mut zone.material);
        }
        Item::Wall(i) => {
            let Some(wall) = map.walls.get_mut(i) else { return };
            for (label, end) in [("From x z", &mut wall.from), ("To x z", &mut wall.to)] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    end.iter_mut().for_each(|v| {
                        number(ui, v, 0.05);
                    });
                });
            }
            ui.horizontal(|ui| {
                ui.label("Base at each end, height, thickness");
                wall.base.iter_mut().for_each(|v| {
                    number(ui, v, 0.05);
                });
                number(ui, &mut wall.height, 0.05);
                number(ui, &mut wall.thickness, 0.01);
            });
            material(ui, "Material", &mut wall.material);
        }
        Item::Block(i) => {
            if let Some(block) = map.blocks.get_mut(i) {
                material(ui, "Material", &mut block.material);
            }
        }
        Item::Ground(i) => {
            if let Some(ground) = map.ground.get_mut(i) {
                material(ui, "Material", &mut ground.material);
            }
        }
        Item::Window(i) => {
            let Some(window) = map.windows.get_mut(i) else { return };
            wall_and_along(ui, &mut window.on, walls);
        }
        Item::Door(i) => {
            let Some(door) = map.doors.get_mut(i) else { return };
            wall_and_along(ui, &mut door.on, walls);
            ui.horizontal(|ui| {
                ui.label("Cost");
                ui.add(egui::DragValue::new(&mut door.cost).speed(10.0).range(0..=100_000));
            });
            egui::ComboBox::from_label("Opens by").selected_text(format!("{:?}", door.kind)).show_ui(ui, |ui| {
                for kind in [DoorKind::Bought, DoorKind::Power, DoorKind::Linked] {
                    ui.selectable_value(&mut door.kind, kind, format!("{kind:?}"));
                }
            });
        }
        Item::Opening(i) => {
            let Some(opening) = map.openings.get_mut(i) else { return };
            wall_and_along(ui, &mut opening.on, walls);
            let mut height = opening.height.unwrap_or(crate::maps::map::DOOR_HEIGHT);
            ui.horizontal(|ui| {
                ui.label("Width, height");
                number(ui, &mut opening.width, 0.05);
                if number(ui, &mut height, 0.05) {
                    opening.height = Some(height);
                }
            });
        }
        Item::SpawnPoint(i) => {
            let Some(spawn) = map.spawn_points.get_mut(i) else { return };
            egui::ComboBox::from_label("Kind").selected_text(format!("{:?}", spawn.kind)).show_ui(ui, |ui| {
                use SpawnKind::*;
                for kind in [Riser, Wading, Hellhound, Special, Vent] {
                    ui.selectable_value(&mut spawn.kind, kind, format!("{kind:?}"));
                }
            });
            let mut zone = Some(spawn.zone);
            zone_choice(ui, "Serves", &zones, &mut zone, None);
            spawn.zone = zone.unwrap_or(spawn.zone);
        }
        Item::Prop(i) => {
            let custom = map.props.get(i).is_some_and(|prop| crate::maps::custom_assets::is_custom_model(&map.assets, &prop.model));
            let Some(prop) = map.props.get_mut(i) else { return };
            if custom {
                ui.label(format!("Your model {}. It turns freely, and is solid as its collider says (see Assets).", prop.model.get(..8).unwrap_or(&prop.model)));
                return;
            }
            choice(ui, "Kind", &mut prop.model, PropKind::ALL.into_iter().map(|kind| format!("{kind:?}")));
            let facing = ops::prop_facing(prop);
            let way = if facing.y > 0.5 { "south" } else if facing.y < -0.5 { "north" } else if facing.x > 0.5 { "east" } else { "west" };
            ui.label(format!("Faces {way}, or the nearest quarter to it. A turn off the quarters turns its box too."));
        }
        Item::Lamp(i) => {
            if let Some(lamp) = map.lamps.get_mut(i) {
                zone_choice(ui, "Tint of", &zones, &mut lamp.zone, Some("the Zone it hangs in"));
            }
        }
        Item::Machine(MachineList::Generator, i) => section(ui, map, i, &zones),
        Item::Machine(list, i) => {
            let Some(machine) = item::machine_mut(map, list, i) else { return };
            match list {
                MachineList::PerkMachine => {
                    choice(ui, "Perk", &mut machine.kind, Perk::ALL.into_iter().map(|perk| perk.name().to_string()));
                }
                MachineList::WallWeapon => {
                    choice(ui, "Weapon", &mut machine.kind, WeaponId::ALL.into_iter().filter(|&weapon| wall_price(weapon).is_some()).map(|weapon| format!("{weapon:?}")));
                }
                MachineList::EquipmentWall => {
                    choice(ui, "Equipment", &mut machine.kind, catalogue::EQUIPMENT.into_iter().map(|wall| format!("{wall:?}")));
                }
                _ => {}
            }
            if let Some(mount) = &mut machine.mount {
                wall_and_along(ui, &mut mount.on, walls);
                ui.checkbox(&mut mount.back, "On the Wall's back face");
                let mut height = mount.height.unwrap_or(crate::maps::geometry::MOUNT_HEIGHT);
                ui.horizontal(|ui| {
                    ui.label("Height");
                    if number(ui, &mut height, 0.05) {
                        mount.height = Some(height);
                    }
                });
            }
            for (key, value) in &mut machine.settings {
                ui.horizontal(|ui| {
                    ui.label(key.as_str());
                    ui.text_edit_singleline(value);
                });
            }
        }
        Item::Mainframe => {
            if let Some(mainframe) = &mut map.machines.mainframe {
                triple(ui, "Arrival", &mut mainframe.arrival);
                triple(ui, "Hounds", &mut mainframe.hounds);
                triple(ui, "Holding space", &mut mainframe.holding);
            }
        }
        Item::Part(zone, Part::Pool, i) => {
            if let Some(pool) = map.zones.get_mut(zone).and_then(|zone| zone.pools.get_mut(i)) {
                ui.horizontal(|ui| {
                    ui.label("Surface");
                    number(ui, &mut pool.surface, 0.05);
                });
            }
        }
        Item::Part(zone, Part::Ramp, i) => {
            if let Some(ramp) = map.zones.get_mut(zone).and_then(|zone| zone.ramps.get_mut(i)) {
                ui.checkbox(&mut ramp.steps, "Drawn as steps");
            }
        }
        Item::Part(..) | Item::Seat(_) | Item::Node(..) => {}
    }
}

/// A Generator: the Section it Powers, what a Claim costs, and which Zones are in the Section. A
/// Zone another Section has can't be ticked until it is taken out of there.
fn section(ui: &mut egui::Ui, map: &mut MapFile, n: usize, zones: &[String]) {
    let Some(generator) = map.machines.generators.get(n) else { return };
    let mut name = generator.kind.clone();
    let mut cost = generator.cost;
    ui.horizontal(|ui| {
        ui.label("Section");
        ui.text_edit_singleline(&mut name);
    });
    if name != map.machines.generators[n].kind {
        // A name another Section has is kept off: the Map would not play.
        let _ = mechanics::rename_section(map, n, &name);
    }
    ui.horizontal(|ui| {
        ui.label("A Claim costs");
        ui.add(egui::DragValue::new(&mut cost).speed(10.0).range(0..=100_000));
    });
    if let Some(generator) = map.machines.generators.get_mut(n) {
        generator.cost = cost;
    }
    ui.label("Zones it Powers");
    let has = mechanics::section_zones(&map.machines.generators[n]);
    for (zone, title) in (0..=u8::MAX).zip(zones) {
        let mut on = has.contains(&zone);
        let other = mechanics::zone_taken_by(map, n, zone).map(str::to_string);
        let was = on;
        ui.add_enabled_ui(other.is_none(), |ui| {
            let shown = other.as_ref().map_or_else(|| title.clone(), |other| format!("{title} (in {other})"));
            ui.checkbox(&mut on, shown);
        });
        if on != was {
            let _ = mechanics::toggle_section_zone(map, n, zone, on);
        }
    }
}

fn properties(ui: &mut egui::Ui, editor: &mut Editor) {
    let geometry = editor.geometry();
    let selected = editor.selected.filter(|&item| item::bounds(editor.doc.map(), &geometry, item).is_some() || matches!(item, Item::Machine(..)));
    let Some(item) = selected else {
        let map = editor.doc.map();
        ui.strong("The Map");
        ui.label(format!("{} by {}", map.name, map.creator));
        if !map.description.is_empty() {
            ui.label(&map.description);
        }
        for parent in map.lineage.iter().rev() {
            ui.label(format!("from {} by {}", parent.name, parent.creator));
        }
        ui.weak("Click something in the world or the outliner to change it.");
        return;
    };
    ui.strong(item::label(editor.doc.map(), item).trim().to_string());
    let mut map = editor.doc.map().clone();
    shared(ui, editor, &mut map, item);
    own(ui, &mut map, item);
    // An unfinished edit stays one step of undo until the pointer and the keys are let go.
    editor.doc.replace(map);
    ui.horizontal(|ui| {
        if ui.button("Delete").clicked() {
            editor.delete_selected();
        }
        if ui.button("Look at it").clicked() {
            editor.focus(item);
        }
    });
}

/// Drawing Footprints and Walls: corners clicked on the ground at a height.
fn draw_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.strong("Draw");
    ui.horizontal(|ui| {
        ui.label("At height");
        let was = editor.level;
        number(ui, &mut editor.level, 0.05);
        // Corners already clicked go up or down with it.
        if let Some(sketch) = &mut editor.sketch {
            sketch.level = editor.level;
        }
        if was != editor.level {
            editor.status.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        for shape in draw::Shape::ALL {
            let on = editor.sketch.as_ref().is_some_and(|sketch| sketch.shape == shape);
            if ui.selectable_label(on, shape.label()).clicked() {
                if on {
                    editor.sketch = None;
                } else {
                    editor.start_sketch(shape);
                }
            }
        }
    });
    match &editor.sketch {
        Some(sketch) => {
            ui.label(format!("{}: {} corners clicked. Click the ground to add one; Backspace takes one back, Enter finishes, Esc stops.", sketch.shape.label(), sketch.points.len()));
            let mut finish = false;
            ui.horizontal(|ui| {
                finish = ui.button("Finish").clicked();
                if ui.button("Cancel").clicked() {
                    editor.sketch = None;
                }
            });
            if finish {
                editor.finish_sketch();
            }
        }
        None => {
            ui.weak("A Zone floor is its own Zone; Infills and Raised Floors go in the Zone of the first corner. Walls chain: each starts where the last ended.");
        }
    }
}

/// The path-node graph: shown over the Map, and edited by clicking nodes and edges.
fn paths_section(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.strong("Path graph");
    ui.checkbox(&mut editor.show_paths, "Show path graph");
    ui.horizontal_wrapped(|ui| {
        for tool in paths::Tool::ALL {
            if ui.selectable_label(editor.path_tool == Some(tool), tool.label()).clicked() {
                let on = editor.path_tool == Some(tool);
                editor.path_tool = if on { None } else { Some(tool) };
                editor.edge_from = None;
                editor.sketch = None;
                editor.placing = None;
                if !on {
                    editor.show_paths = true;
                }
            }
        }
    });
    match editor.path_tool {
        Some(tool) => ui.label(format!("{} Esc stops. Edits are kept in the Map and kept by the generator: yellow is pinned, cyan added, red deleted.", tool.hint())),
        None => ui.weak("Green is what the generator made. Pick a tool to pin, add or delete nodes and edges."),
    };
}

fn catalogue_list(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.strong("Catalogue");
    match editor.placing {
        Some(entry) => ui.label(format!("Click to place: {}. Shift keeps placing, Esc stops.", catalogue::label(entry))),
        None => ui.weak("Pick one, then click in the world."),
    };
    for (section, entries) in catalogue::all_sections() {
        egui::CollapsingHeader::new(section).id_salt(("catalogue", section)).show(ui, |ui| {
            for entry in entries {
                if ui.selectable_label(editor.placing == Some(entry), catalogue::label(entry)).clicked() {
                    editor.placing = Some(entry);
                    editor.sketch = None;
                    editor.path_tool = None;
                    editor.edge_from = None;
                }
            }
        });
    }
    let models: Vec<(usize, String)> = editor
        .doc
        .map()
        .assets
        .iter()
        .enumerate()
        .filter(|(_, asset)| asset.kind == crate::storage::map_file::model::AssetKind::Model)
        .map(|(n, asset)| (n, format!("Your model {}", asset.hash.get(..8).unwrap_or(&asset.hash))))
        .collect();
    if !models.is_empty() {
        egui::CollapsingHeader::new("Your models").id_salt(("catalogue", "models")).show(ui, |ui| {
            for (n, name) in models {
                if ui.selectable_label(editor.placing == Some(catalogue::Entry::Model(n)), name).clicked() {
                    editor.placing = Some(catalogue::Entry::Model(n));
                    editor.sketch = None;
                    editor.path_tool = None;
                    editor.edge_from = None;
                }
            }
        });
    }
    ui.weak("Jump Pads and Ziplines can't yet be played from a Map File.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_cut_to_length() {
        assert_eq!(clean_name("  Ana \n"), "Ana");
        assert_eq!(clean_name("   "), "");
        assert_eq!(clean_name("abcdefghijklmnopqrst").chars().count(), PLAYER_NAME_MAX_CHARS);
        assert_eq!(clean_name("a very long name indeed"), "a very long");
    }
}

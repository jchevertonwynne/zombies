//! The pointer and the keys in the world: clicking picks or places, the gizmo moves, turns and
//! resizes what is selected with grid snap, and a whole drag is one step of undo.

use std::f32::consts::TAU;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::input::EguiWantsInput;

use crate::maps::geometry::Geometry;
use crate::maps::validate::Severity;
use crate::storage::map_file::model::MapFile;

use super::camera::{Fly, commanding};
use super::catalogue::{self, Entry};
use super::draw;
use super::item::{self, Bounds, Item};
use super::ops::{self, Turning};
use super::{Ask, Editor, trial};

/// How near the cursor has to be to a handle to take it, in logical pixels.
const REACH: f32 = 11.0;
/// How long the handles are, per metre they are from the camera.
const HANDLE: f32 = 0.14;
/// Pixels of dragging that double the size with the middle handle.
const DOUBLE: f32 = 150.0;
/// Pixels the pointer must travel with the button down before a press on the selection drags it.
const SLACK: f32 = 4.0;
const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

/// What the gizmo does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GizmoMode {
    #[default]
    Move,
    Rotate,
    Scale,
}

/// What of the gizmo is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// One of the world's axes, to move or resize along.
    Axis(usize),
    /// The turning ring.
    Ring,
    /// The middle handle: every side at once.
    Middle,
    /// The selection itself, to slide over the ground.
    Ground,
}

/// A drag under way.
#[derive(Debug, Clone, Copy)]
pub struct Drag {
    pub item: Item,
    pub grip: Grip,
    pub mode: GizmoMode,
    /// The middle of the selection's box when taken.
    anchor: Vec3,
    /// The spot of the thing that snaps to the grid, when taken.
    origin: Vec3,
    /// Its size when taken.
    size: Vec3,
    /// Where the pointer took it: along the axis, round the ring or on the ground.
    start: Vec3,
    /// The pointer on the screen when taken.
    cursor: Vec2,
}

/// How far along `axis` from `anchor` the point nearest a ray is. `None` when they run alongside.
pub fn along_axis(ray: Ray3d, anchor: Vec3, axis: Vec3) -> Option<f32> {
    let direction = *ray.direction;
    let between = anchor - ray.origin;
    let lean = axis.dot(direction);
    let spread = 1.0 - lean * lean;
    (spread > 1e-4).then(|| (lean * direction.dot(between) - axis.dot(between)) / spread)
}

/// Where a ray crosses the level `y`.
pub fn on_level(ray: Ray3d, y: f32) -> Option<Vec3> {
    let direction = *ray.direction;
    if direction.y.abs() < 1e-4 {
        return None;
    }
    let along = (y - ray.origin.y) / direction.y;
    (along > 0.0).then(|| ray.origin + direction * along)
}

/// The spot of `item` that is kept on the grid: where it is filed as standing, or the low corner
/// of a thing that is a shape.
pub fn snapped_spot(map: &MapFile, geometry: &Geometry, item: Item) -> Option<Vec3> {
    let at = |at: [f32; 3]| Some(Vec3::from(at));
    match item {
        Item::Prop(i) => at(map.props.get(i)?.at.at),
        Item::Lamp(i) => at(map.lamps.get(i)?.at),
        Item::SpawnPoint(i) => at(map.spawn_points.get(i)?.at.at),
        Item::Seat(i) => at(map.seats.get(i)?.at),
        Item::Machine(list, i) if item::machine(map, list, i)?.mount.is_none() => at(item::machine(map, list, i)?.at.at),
        Item::Mainframe => at(map.machines.mainframe.as_ref()?.at.at),
        Item::Node(list, i) => at(*list.nodes(map).get(i)?),
        Item::Wall(i) => {
            let wall = map.walls.get(i)?;
            Some(Vec3::new(wall.from[0], wall.base[0], wall.from[1]))
        }
        // What is cut into or hung on a Wall snaps along it (see `ops::translate_snapped`).
        Item::Window(_) | Item::Door(_) | Item::Opening(_) | Item::Machine(..) => item::bounds(map, geometry, item).map(|bounds| bounds.centre),
        _ => item::bounds(map, geometry, item).map(|bounds| bounds.centre - bounds.half),
    }
}

fn on_a_wall(map: &MapFile, item: Item) -> bool {
    match item {
        Item::Window(_) | Item::Door(_) | Item::Opening(_) => true,
        Item::Machine(list, i) => item::machine(map, list, i).is_some_and(|machine| machine.mount.is_some()),
        _ => false,
    }
}

impl Drag {
    /// Takes hold of `grip` of the gizmo on `item`, with the pointer's ray and place on screen.
    pub fn take(map: &MapFile, geometry: &Geometry, item: Item, mode: GizmoMode, grip: Grip, ray: Ray3d, cursor: Vec2) -> Option<Self> {
        let bounds = item::bounds(map, geometry, item)?;
        let anchor = bounds.centre;
        // The size on the world's axes of a box that may be turned.
        let size = (Mat3::from_quat(bounds.rotation()).abs() * bounds.half) * 2.0;
        let start = match (mode, grip) {
            (GizmoMode::Rotate, _) | (_, Grip::Ground) => on_level(ray, anchor.y)?,
            (_, Grip::Axis(axis)) => AXES[axis] * along_axis(ray, anchor, AXES[axis])?,
            _ => Vec3::ZERO,
        };
        Some(Self { item, grip, mode, anchor, origin: snapped_spot(map, geometry, item)?, size, start, cursor })
    }

    /// The Map as `before` the drag becomes it with the pointer now here. `grid` and `turn` are
    /// the snaps.
    pub fn apply(&self, before: &MapFile, ray: Ray3d, cursor: Vec2, grid: f32, turn: f32) -> MapFile {
        let mut map = before.clone();
        match (self.mode, self.grip) {
            (GizmoMode::Rotate, _) => {
                let Some(now) = on_level(ray, self.anchor.y) else { return map };
                let angle = |at: Vec3| (at.x - self.anchor.x).atan2(at.z - self.anchor.z);
                let swept = (angle(now) - angle(self.start) + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
                ops::rotate(&mut map, self.item, ops::snap(swept, turn));
            }
            (GizmoMode::Scale, grip) => {
                // The new size is what is snapped, so a thing resized lands on the grid.
                let resized = |size: f32, factor: f32| {
                    let wanted = ops::snap(size * factor.max(0.0), grid).max(ops::LEAST_SIZE);
                    if size < 1e-3 { 1.0 } else { wanted / size }
                };
                let factor = match grip {
                    Grip::Axis(axis) => {
                        let Some(now) = along_axis(ray, self.anchor, AXES[axis]) else { return map };
                        let taken = self.start.dot(AXES[axis]);
                        if taken.abs() < 1e-3 {
                            return map;
                        }
                        let mut factor = Vec3::ONE;
                        let pulled = now / taken;
                        if (pulled - 1.0).abs() > 1e-3 {
                            factor[axis] = resized(self.size[axis], pulled);
                        }
                        factor
                    }
                    _ => {
                        let pulled = 1.0 + (self.cursor.y - cursor.y) / DOUBLE;
                        if (pulled - 1.0).abs() < 1e-3 {
                            return map;
                        }
                        Vec3::from_array(std::array::from_fn(|axis| resized(self.size[axis], pulled)))
                    }
                };
                ops::scale(&mut map, self.item, factor);
            }
            (GizmoMode::Move, grip) => {
                let raw = match grip {
                    Grip::Axis(axis) => along_axis(ray, self.anchor, AXES[axis]).map(|now| AXES[axis] * (now - self.start.dot(AXES[axis]))),
                    _ => on_level(ray, self.anchor.y).map(|now| now - self.start),
                };
                let Some(raw) = raw else { return map };
                if on_a_wall(before, self.item) {
                    ops::translate_snapped(&mut map, self.item, raw, grid);
                    return map;
                }
                // Only the axes dragged are put on the grid.
                let delta = Vec3::from_array(std::array::from_fn(|axis| {
                    let held = match grip {
                        Grip::Axis(held) => held == axis,
                        _ => axis != 1,
                    };
                    if held && raw[axis] != 0.0 { ops::snap(self.origin[axis] + raw[axis], grid) - self.origin[axis] } else { 0.0 }
                }));
                ops::translate(&mut map, self.item, delta);
            }
        }
        map
    }
}

/// How far the cursor is from the segment between two spots on the screen.
fn off_segment(cursor: Vec2, from: Vec2, to: Vec2) -> f32 {
    let run = to - from;
    let t = if run.length_squared() > 0.0 { ((cursor - from).dot(run) / run.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    cursor.distance(from + run * t)
}

fn handle_length(eye: Vec3, anchor: Vec3) -> f32 {
    (eye.distance(anchor) * HANDLE).clamp(0.3, 8.0)
}

/// Which grip of the gizmo is under the cursor.
fn grip_under(camera: &Camera, view: &GlobalTransform, cursor: Vec2, bounds: Bounds, mode: GizmoMode, turning: Turning, scaling: [bool; 3]) -> Option<Grip> {
    let anchor = bounds.centre;
    let length = handle_length(view.translation(), anchor);
    let screen = |at: Vec3| camera.world_to_viewport(view, at).ok();
    let middle = screen(anchor)?;
    let near = |points: &mut dyn Iterator<Item = Option<Vec2>>| {
        let points: Vec<Option<Vec2>> = points.collect();
        points.windows(2).filter_map(|pair| Some(off_segment(cursor, pair[0]?, pair[1]?))).fold(f32::INFINITY, f32::min)
    };
    match mode {
        GizmoMode::Rotate => (turning != Turning::None && near(&mut (0..=32).map(|i| screen(anchor + Quat::from_rotation_y(TAU * i as f32 / 32.0) * Vec3::Z * length))) < REACH).then_some(Grip::Ring),
        _ => {
            if mode == GizmoMode::Scale && scaling.contains(&true) && cursor.distance(middle) < REACH {
                return Some(Grip::Middle);
            }
            (0..3)
                .filter(|&axis| mode == GizmoMode::Move || scaling[axis])
                .map(|axis| (near(&mut [Some(middle), screen(anchor + AXES[axis] * length)].into_iter()), axis))
                .filter(|(off, _)| *off < REACH)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, axis)| Grip::Axis(axis))
        }
    }
}

/// What a click while placing puts down, and where.
fn put(editor: &mut Editor, entry: Entry, ray: Ray3d) {
    let geometry = editor.geometry();
    let map = editor.doc.map();
    let spot = if catalogue::on_wall(entry) {
        (0..map.walls.len())
            .filter_map(|i| item::bounds(map, &geometry, Item::Wall(i))?.struck(ray.origin, *ray.direction).map(|along| (along, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            // Just short of the face, so which face is clear.
            .map(|(along, wall)| (ray.origin + *ray.direction * (along - 0.01), Some(wall)))
    } else {
        item::floor_struck(map, ray.origin, *ray.direction).map(|(_, at)| (at, None))
    };
    let Some((point, wall)) = spot else {
        editor.say(if catalogue::on_wall(entry) { "click on a Wall's face" } else { "click on a floor" });
        return;
    };
    editor.place(entry, point, wall);
}

/// The mouse in the world: placing, picking and the gizmo.
pub fn pointer(
    mut editor: ResMut<Editor>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    egui: Res<EguiWantsInput>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<Fly>>,
    mut pressed: Local<Option<(Item, Ray3d, Vec2)>>,
) {
    if buttons.just_released(MouseButton::Left) {
        *pressed = None;
        if editor.drag.take().is_some() {
            editor.doc.commit();
        }
    }
    let (Ok(window), Ok((camera, view))) = (window.single(), camera.single()) else { return };
    let Some(cursor) = window.cursor_position() else { return };
    let Ok(ray) = camera.viewport_to_world(view, cursor) else { return };
    let ground = editor.sketch.as_ref().and_then(|sketch| on_level(ray, sketch.level));
    editor.sketch_cursor = ground.filter(|_| !egui.is_pointer_over_area()).map(|at| draw::snapped(at, editor.grid));

    if let Some(drag) = editor.drag {
        let map = drag.apply(editor.doc.before(), ray, cursor, editor.grid, editor.turn);
        editor.doc.replace(map);
        return;
    }
    // A press on the selection drags it once the pointer has gone far enough.
    if let Some((item, from, at)) = *pressed
        && cursor.distance(at) > SLACK
    {
        *pressed = None;
        let geometry = editor.geometry();
        if let Some(drag) = Drag::take(editor.doc.map(), &geometry, item, GizmoMode::Move, Grip::Ground, from, at) {
            editor.doc.begin();
            editor.drag = Some(drag);
        }
        return;
    }
    if !buttons.just_pressed(MouseButton::Left) || egui.is_pointer_over_area() || editor.needs_name() {
        return;
    }
    if editor.sketch.is_some() {
        match ground {
            Some(at) => {
                let at = draw::snapped(at, editor.grid);
                editor.sketch_click(at);
            }
            None => editor.say("click on the ground in front of the camera"),
        }
        return;
    }
    if editor.path_tool.is_some() {
        editor.path_click(ray);
        return;
    }
    if let Some(entry) = editor.placing {
        put(&mut editor, entry, ray);
        // Shift places one after another.
        if !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
            editor.placing = None;
        }
        return;
    }
    let geometry = editor.geometry();
    if let Some(item) = editor.selected
        && let Some(bounds) = item::bounds(editor.doc.map(), &geometry, item)
        && let Some(grip) = grip_under(camera, view, cursor, bounds, editor.mode, ops::turning(editor.doc.map(), item), ops::scaling(item))
        && let Some(drag) = Drag::take(editor.doc.map(), &geometry, item, editor.mode, grip, ray, cursor)
    {
        editor.doc.begin();
        editor.drag = Some(drag);
        return;
    }
    let picked = item::pick(editor.doc.map(), &geometry, ray.origin, *ray.direction);
    // Floors are big: a press on a selected one picks again, and only the gizmo moves it.
    if picked == editor.selected
        && editor.mode == GizmoMode::Move
        && let Some(item) = picked.filter(|item| !matches!(item, Item::Zone(_) | Item::Ground(_) | Item::Wall(_)))
    {
        *pressed = Some((item, ray, cursor));
    }
    editor.selected = picked;
}

/// The editor's keys.
pub fn keys(mut editor: ResMut<Editor>, keys: Res<ButtonInput<KeyCode>>, egui: Res<EguiWantsInput>) {
    if egui.wants_keyboard_input() || editor.needs_name() || editor.drag.is_some() {
        return;
    }
    if commanding(&keys) {
        let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        if keys.just_pressed(KeyCode::KeyZ) {
            if shift { editor.redo() } else { editor.undo() }
        } else if keys.just_pressed(KeyCode::KeyY) {
            editor.redo();
        } else if keys.just_pressed(KeyCode::KeyS) {
            editor.asked = Some(Ask::Save);
        }
        return;
    }
    for (key, mode) in [(KeyCode::Digit1, GizmoMode::Move), (KeyCode::Digit2, GizmoMode::Rotate), (KeyCode::Digit3, GizmoMode::Scale)] {
        if keys.just_pressed(key) {
            editor.mode = mode;
        }
    }
    if keys.just_pressed(KeyCode::KeyR) {
        editor.turn_selected();
    }
    if let Some(sketch) = &mut editor.sketch {
        if keys.just_pressed(KeyCode::Backspace) {
            sketch.back();
        }
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
            editor.finish_sketch();
        }
    } else if keys.any_just_pressed([KeyCode::Delete, KeyCode::Backspace]) {
        editor.delete_selected();
    }
    if keys.just_pressed(KeyCode::Escape) {
        if editor.sketch.take().is_some() {
            editor.say("Stopped drawing.");
        } else if editor.path_tool.take().is_some() {
            editor.edge_from = None;
        } else if editor.placing.take().is_none() {
            editor.selected = None;
        }
    }
    if keys.just_pressed(trial::KEY) {
        editor.asked = Some(Ask::Play);
    }
}

/// The gizmo's own lines, drawn over the Map.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct Handles;

pub fn draw(
    mut editor: ResMut<Editor>,
    mut gizmos: Gizmos<Handles>,
    camera: Query<&GlobalTransform, With<Fly>>,
) {
    let Ok(view) = camera.single() else { return };
    // A picture of the view is being taken: no handles or marks in it.
    if editor.capture.hides_panels() {
        return;
    }
    if let Some(found) = &editor.checker.found {
        let red = Color::srgb(1.0, 0.15, 0.1);
        let amber = Color::srgb(1.0, 0.7, 0.1);
        for finding in &found.report.findings {
            if let Some(at) = finding.at {
                let colour = if finding.severity() == Severity::Error { red } else { amber };
                gizmos.line(at, at + Vec3::Y * 1.5, colour);
                gizmos.sphere(at + Vec3::Y * 1.65, 0.15, colour);
            }
        }
    }
    draw_sketch(&editor, &mut gizmos);
    draw_paths(&editor, &mut gizmos);
    let Some(item) = editor.selected else { return };
    let geometry = editor.geometry();
    let Some(bounds) = item::bounds(editor.doc.map(), &geometry, item) else { return };
    gizmos.cube(Transform::from_translation(bounds.centre).with_rotation(bounds.rotation()).with_scale(bounds.half * 2.0 + Vec3::splat(0.04)), Color::srgb(1.0, 0.85, 0.2));
    let anchor = bounds.centre;
    let length = handle_length(view.translation(), anchor);
    let colours = [Color::srgb(1.0, 0.2, 0.2), Color::srgb(0.3, 0.95, 0.3), Color::srgb(0.3, 0.5, 1.0)];
    match editor.mode {
        GizmoMode::Move => {
            for (axis, colour) in AXES.into_iter().zip(colours) {
                gizmos.arrow(anchor, anchor + axis * length, colour);
            }
        }
        GizmoMode::Rotate => {
            if ops::turning(editor.doc.map(), item) != Turning::None {
                let turns = (0..=48).map(|i| anchor + Quat::from_rotation_y(TAU * i as f32 / 48.0) * Vec3::Z * length);
                gizmos.linestrip(turns, colours[1]);
            }
        }
        GizmoMode::Scale => {
            let scaling = ops::scaling(item);
            for ((axis, colour), on) in AXES.into_iter().zip(colours).zip(scaling) {
                if on {
                    gizmos.line(anchor, anchor + axis * length, colour);
                    gizmos.cube(Transform::from_translation(anchor + axis * length).with_scale(Vec3::splat(length * 0.12)), colour);
                }
            }
            if scaling.contains(&true) {
                gizmos.cube(Transform::from_translation(anchor).with_scale(Vec3::splat(length * 0.16)), Color::WHITE);
            }
        }
    }
}

/// The corners clicked so far, and the side being made, over the Map.
fn draw_sketch(editor: &Editor, gizmos: &mut Gizmos<Handles>) {
    let Some(sketch) = &editor.sketch else { return };
    let colour = Color::srgb(0.2, 0.9, 1.0);
    let up = |at: Vec2| Vec3::new(at.x, sketch.level + 0.05, at.y);
    for (i, &at) in sketch.points.iter().enumerate() {
        // The first corner is the one to click to close the shape.
        let first = i == 0 && sketch.points.len() >= 3;
        gizmos.sphere(up(at), if first { draw::CLOSE / 2.0 } else { 0.12 }, if first { Color::srgb(0.4, 1.0, 0.4) } else { colour });
    }
    let mut line: Vec<Vec3> = sketch.points.iter().copied().map(up).collect();
    line.extend(editor.sketch_cursor.map(up));
    if sketch.shape.is_area() && line.len() >= 3 {
        line.push(line[0]);
    }
    gizmos.linestrip(line, colour);
}

/// The path-node graph the generator made, and the hand edits to it.
fn draw_paths(editor: &Editor, gizmos: &mut Gizmos<Handles>) {
    if !editor.show_paths && editor.path_tool.is_none() {
        return;
    }
    let lift = Vec3::Y * 0.15;
    if let Some(found) = &editor.checker.found {
        let (edge, node) = (Color::srgba(0.3, 0.9, 0.4, 0.8), Color::srgb(0.6, 1.0, 0.7));
        for &(a, b) in &found.paths.edges {
            if let (Some(&a), Some(&b)) = (found.paths.nodes.get(a), found.paths.nodes.get(b)) {
                gizmos.line(a + lift, b + lift, edge);
            }
        }
        for &at in &found.paths.nodes {
            gizmos.cross(at + lift, 0.1, node);
        }
    }
    let nav = &editor.doc.map().nav;
    let marks = [(&nav.pinned_nodes, Color::srgb(1.0, 0.85, 0.2)), (&nav.added_nodes, Color::srgb(0.2, 0.9, 1.0)), (&nav.removed_nodes, Color::srgb(1.0, 0.2, 0.2))];
    for (nodes, colour) in marks {
        for &at in nodes {
            gizmos.sphere(Vec3::from(at) + lift, 0.22, colour);
        }
    }
    for &(a, b) in &nav.added_edges {
        gizmos.line(Vec3::from(a) + lift, Vec3::from(b) + lift, Color::srgb(0.2, 0.9, 1.0));
    }
    for &(a, b) in &nav.removed_edges {
        gizmos.line(Vec3::from(a) + lift, Vec3::from(b) + lift, Color::srgb(1.0, 0.2, 0.2));
    }
    if let Some(from) = editor.edge_from {
        gizmos.sphere(from + lift, 0.3, Color::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;

    fn down(over: Vec3) -> Ray3d {
        Ray3d::new(over + Vec3::new(0.0, 8.0, 6.0), Dir3::new(Vec3::new(0.0, -8.0, -6.0)).unwrap())
    }

    #[test]
    fn dragging_an_axis_moves_along_it_alone_and_onto_the_grid() {
        let doc = greybox();
        let geometry = Geometry::new(doc.map());
        let item = Item::Prop(2);
        let middle = item::bounds(doc.map(), &geometry, item).unwrap().centre;
        let drag = Drag::take(doc.map(), &geometry, item, GizmoMode::Move, Grip::Axis(0), down(middle + Vec3::X), Vec2::ZERO).unwrap();
        let moved = drag.apply(doc.map(), down(middle + Vec3::X * 2.9), Vec2::ZERO, 0.5, 0.0);
        let (was, now) = (doc.map().props[2].at.at, moved.props[2].at.at);
        // From -13.15, 1.9 m along comes to -11.25, which the 0.5 m grid takes to -11.5 or -11.
        assert!((now[0] / 0.5 - (now[0] / 0.5).round()).abs() < 1e-3, "{now:?}");
        assert!((now[0] - was[0] - 1.9).abs() <= 0.25 + 1e-3, "{was:?} {now:?}");
        assert_eq!((now[1], now[2]), (was[1], was[2]));
    }

    #[test]
    fn dragging_the_ring_turns_by_the_step_and_the_scale_handle_resizes_onto_the_grid() {
        let doc = greybox();
        let geometry = Geometry::new(doc.map());
        let item = Item::SpawnPoint(0);
        let middle = item::bounds(doc.map(), &geometry, item).unwrap().centre;
        let drag = Drag::take(doc.map(), &geometry, item, GizmoMode::Rotate, Grip::Ring, down(middle + Vec3::Z), Vec2::ZERO).unwrap();
        let turned = drag.apply(doc.map(), down(middle + Vec3::new(1.0, 0.0, 0.9)), Vec2::ZERO, 0.0, TAU / 8.0);
        assert!((turned.spawn_points[0].at.yaw - doc.map().spawn_points[0].at.yaw - TAU / 8.0).abs() < 1e-4);

        let item = Item::Prop(0);
        let middle = item::bounds(doc.map(), &geometry, item).unwrap().centre;
        let drag = Drag::take(doc.map(), &geometry, item, GizmoMode::Scale, Grip::Axis(0), down(middle + Vec3::X), Vec2::ZERO).unwrap();
        let wider = drag.apply(doc.map(), down(middle + Vec3::X * 1.5), Vec2::ZERO, 0.25, 0.0);
        let (was, now) = (doc.map().props[0].size.unwrap(), wider.props[0].size.unwrap());
        assert!((now[0] - 5.5).abs() < 1e-3, "{was:?} {now:?}");
        assert_eq!((now[1], now[2]), (was[1], was[2]));
    }
}

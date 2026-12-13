//! The Map Editor (ADR 0011): a mode of the game that changes a Map File. It owns its copy of the
//! Map ([`doc`]), draws it ([`preview`]) with a free-fly camera ([`camera`]), picks and drags with
//! gizmos ([`tools`]), lists and sets things in panels ([`panels`]), places from a catalogue
//! ([`catalogue`]), validates as it goes ([`check`]) and plays what it has from where the camera
//! is ([`trial`]).
//!
//! It is used on one machine; the Maps it makes are what have to play in Co-op as they do solo.
//! It is opened from the Main Menu (`ui::maps`), which asks for a Map with [`EditorRequest`]. A dev
//! switch asks at launch: `ZOMBIES_EDITOR=greybox` (a folder of `assets/maps/`), a Map id of one of
//! your own Maps, or the path of a Map File's folder. `ZOMBIES_EDITOR_DRIVE` drives it for
//! screenshots (see [`drive`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::asset::io::file::FileAssetReader;
use bevy::prelude::*;
use bevy::window::{ClosingWindow, CursorGrabMode, CursorOptions, WindowCloseRequested};
use bevy_egui::input::EguiWantsInput;
use bevy_egui::{EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext};

mod assets;
mod benching;
mod camera;
mod capture;
mod catalogue;
mod check;
mod cuts;
pub mod doc;
mod draw;
mod drive;
mod item;
mod mapwide;
mod mechanics;
mod ops;
mod panels;
mod parts_view;
mod paths;
mod pieces;
mod preview;
mod settings_panel;
mod tools;
pub mod trial;

use crate::maps::geometry::Geometry;
use crate::maps::map::MapId;
use crate::players::player::SpawnPlayers;
use crate::run::mode::Mode;
use crate::state::{GameState, MainMenuScreen};
use crate::storage::map_file::load::{self, MapSource};
use crate::storage::settings::{SaveDir, Settings};

use camera::Fly;
use catalogue::Entry;
use check::Checker;
use doc::Document;
use item::Item;
use tools::{Drag, GizmoMode};

/// Something asked of the editor that needs more than the editor to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Save,
    Play,
    Close,
}

/// The editor's session: the Map open in it and where the Player is with it. It outlasts a trial.
#[derive(Resource)]
pub struct Editor {
    doc: Document,
    selected: Option<Item>,
    /// Set when the selection should be scrolled to in the outliner.
    reveal: bool,
    mode: GizmoMode,
    /// The grid snap in metres, and the rotation snap in radians. Zero is no snap.
    grid: f32,
    turn: f32,
    placing: Option<Entry>,
    /// Corners being clicked out: a Footprint, or a chain of Walls.
    sketch: Option<draw::Sketch>,
    /// The height new shapes and Walls are drawn at.
    level: f32,
    /// Where the pointer is on the sketch's level, to draw the side being made.
    sketch_cursor: Option<Vec2>,
    /// What a click does to the path graph, when it is being edited.
    path_tool: Option<paths::Tool>,
    /// The first node of an edge being added.
    edge_from: Option<Vec3>,
    show_paths: bool,
    ceilings: bool,
    drag: Option<Drag>,
    status: String,
    /// Why the last try to play couldn't.
    refusals: Vec<String>,
    checker: Checker,
    camera: Fly,
    /// Where the camera has been told to go.
    fly_to: Option<Fly>,
    nameless: bool,
    name_entry: String,
    asked: Option<Ask>,
    /// Close was pressed with changes unsaved.
    closing: bool,
    /// The Editor has been closed, and its Map is to be let go of.
    closed: bool,
    geometry: Option<(u64, Arc<Geometry>)>,
    /// Taking the Map's thumbnail: the panels are away while the picture is.
    capture: capture::Capture,
    /// The Bench of the Map, under way or done.
    bench: benching::State,
}

impl Editor {
    fn new(doc: Document) -> Self {
        let start = doc.map().seats.first().map_or(Vec3::ZERO, |seat| Vec3::from(seat.at));
        Self {
            doc,
            selected: None,
            reveal: false,
            mode: GizmoMode::Move,
            grid: 0.25,
            turn: 15.0_f32.to_radians(),
            placing: None,
            sketch: None,
            level: 0.0,
            sketch_cursor: None,
            path_tool: None,
            edge_from: None,
            show_paths: false,
            ceilings: false,
            drag: None,
            status: String::new(),
            refusals: Vec::new(),
            checker: Checker::default(),
            camera: Fly::over(start),
            fly_to: None,
            nameless: false,
            name_entry: String::new(),
            asked: None,
            closing: false,
            closed: false,
            geometry: None,
            capture: capture::Capture::default(),
            bench: benching::State::default(),
        }
    }

    /// The Map's geometry as it is now.
    fn geometry(&mut self) -> Arc<Geometry> {
        let revision = self.doc.revision();
        match &self.geometry {
            Some((of, geometry)) if *of == revision => geometry.clone(),
            _ => {
                let geometry = Arc::new(Geometry::new(self.doc.map()));
                self.geometry = Some((revision, geometry.clone()));
                geometry
            }
        }
    }

    fn needs_name(&self) -> bool {
        self.nameless
    }

    fn say(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    /// Selects `item` and takes the camera to look at it.
    fn focus(&mut self, item: Item) {
        self.selected = Some(item);
        self.reveal = true;
        let geometry = self.geometry();
        if let Some(bounds) = item::bounds(self.doc.map(), &geometry, item) {
            let off = (bounds.half.max_element() * 2.0).clamp(4.0, 25.0);
            self.fly_to = Some(Fly::looking(bounds.centre + Vec3::new(0.3, 1.0, 0.8) * off, bounds.centre));
        }
    }

    /// Forgets a selection that is no longer in the Map.
    fn keep_selection(&mut self) {
        let geometry = self.geometry();
        self.selected = self.selected.filter(|&item| item::bounds(self.doc.map(), &geometry, item).is_some());
        self.refusals.clear();
        self.closing = false;
    }

    fn undo(&mut self) {
        if self.doc.undo() {
            self.keep_selection();
        }
    }

    fn redo(&mut self) {
        if self.doc.redo() {
            self.keep_selection();
        }
    }

    fn delete_selected(&mut self) {
        if let Some(item) = self.selected.take() {
            self.doc.edit(|map| ops::delete(map, item));
            self.keep_selection();
        }
    }

    /// Turns the selection a step: its quarter, or the rotation snap.
    fn turn_selected(&mut self) {
        let Some(item) = self.selected else { return };
        let step = match ops::turning(self.doc.map(), item) {
            ops::Turning::None => return,
            ops::Turning::Quarter => std::f32::consts::FRAC_PI_2,
            ops::Turning::Free if self.turn > 0.0 => self.turn,
            ops::Turning::Free => 15.0_f32.to_radians(),
        };
        self.doc.edit(|map| ops::rotate(map, item, step));
        self.keep_selection();
    }

    /// Places `entry` at `point` (on the Wall `wall`, for what hangs on one) and selects it.
    fn place(&mut self, entry: Entry, point: Vec3, wall: Option<usize>) {
        let geometry = self.geometry();
        let grid = self.grid;
        let dir = self.doc.dir().to_path_buf();
        let placed = match entry {
            Entry::Model(n) => self.doc.edit(|map| assets::place_at(map, &geometry, &dir, n, point, grid)),
            _ => self.doc.edit(|map| catalogue::place(map, &geometry, entry, point, wall, grid)),
        };
        match placed {
            Ok(item) => {
                self.selected = Some(item);
                self.reveal = true;
                self.say(format!("Placed: {}", catalogue::label(entry)));
                self.refusals.clear();
            }
            Err(why) => self.say(why),
        }
    }

    /// Starts clicking out a `shape`.
    fn start_sketch(&mut self, shape: draw::Shape) {
        self.placing = None;
        self.path_tool = None;
        self.edge_from = None;
        self.sketch = Some(draw::Sketch::new(shape, self.level));
        self.say(if shape.is_area() {
            "Click the corners round it; click the first corner or press Enter to finish."
        } else {
            "Click where each Wall starts and ends; Enter finishes, clicking the first corner closes the loop."
        });
    }

    /// A click on the ground at `at` while sketching: a corner, and the shape is made when the
    /// last one closes it.
    fn sketch_click(&mut self, at: Vec2) {
        let Some(sketch) = &mut self.sketch else { return };
        if sketch.click(at) {
            self.finish_sketch();
        }
    }

    /// Makes what is sketched. If it can't be, says why and keeps the corners.
    fn finish_sketch(&mut self) {
        let Some(sketch) = self.sketch.take() else { return };
        let geometry = self.geometry();
        match self.doc.edit(|map| sketch.finish(map, &geometry)) {
            Ok(item) => {
                self.selected = Some(item);
                self.reveal = true;
                self.say(format!("Drew {}", item::label(self.doc.map(), item).trim()));
                self.refusals.clear();
            }
            Err(why) => {
                self.say(format!("Can't make that: {why}"));
                let mut sketch = sketch;
                // A loop that wouldn't do is still open to carry on from.
                sketch.closed = false;
                self.sketch = Some(sketch);
            }
        }
    }

    /// A click on the path graph with the path tool: `ray` is the pointer's.
    fn path_click(&mut self, ray: Ray3d) {
        let Some(tool) = self.path_tool else { return };
        let shown = self.checker.found.as_ref().map(|found| found.paths.clone()).unwrap_or_default();
        let (origin, direction) = (ray.origin, *ray.direction);
        let node = paths::pick_node(&shown.nodes, origin, direction).map(|i| shown.nodes[i]);
        let result = match tool {
            paths::Tool::AddNode => match item::floor_struck(self.doc.map(), origin, direction) {
                Some((_, at)) => {
                    let grid = self.grid;
                    let at = Vec3::new(ops::snap(at.x, grid), ops::tidy(at.y), ops::snap(at.z, grid));
                    self.doc.edit(|map| paths::add_node(map, at)).map(|()| "Added a node")
                }
                None => Err("click on a floor".to_string()),
            },
            _ if shown.nodes.is_empty() => Err("there are no path nodes to show yet: the Map needs a Zone with a floor, and the graph is still being worked out".to_string()),
            paths::Tool::Pin | paths::Tool::DeleteNode | paths::Tool::AddEdge => match node {
                None => Err("click on a node: they are shown with Show path graph on".to_string()),
                Some(at) => match tool {
                    paths::Tool::Pin => self.doc.edit(|map| paths::pin(map, at)).map(|()| "Pinned the node"),
                    paths::Tool::DeleteNode => self.doc.edit(|map| paths::delete_node(map, at)).map(|()| "Deleted the node"),
                    _ => match self.edge_from.take() {
                        None => {
                            self.edge_from = Some(at);
                            Ok("Now click the node it goes to")
                        }
                        Some(from) => self.doc.edit(|map| paths::add_edge(map, from, at)).map(|()| "Joined the two nodes"),
                    },
                },
            },
            paths::Tool::DeleteEdge => match paths::pick_edge(&shown, origin, direction) {
                None => Err("click on an edge".to_string()),
                Some(i) => {
                    let (a, b) = shown.edges[i];
                    let (a, b) = (shown.nodes[a], shown.nodes[b]);
                    self.doc.edit(|map| paths::delete_edge(map, a, b)).map(|()| "Deleted the edge")
                }
            },
        };
        match result {
            Ok(said) => self.say(said),
            Err(why) => {
                self.edge_from = None;
                self.say(why);
            }
        }
    }

    fn save(&mut self, name: &str, save_dir: Option<&Path>) {
        match self.doc.save(name, save_dir) {
            Ok(saved) => {
                let forked = if saved.forked { "Forked and saved" } else { "Saved" };
                let backup = saved.backup.map_or_else(String::new, |path| format!(" (the Map that was there is kept as {})", path.display()));
                self.say(format!("{forked} to {}{backup}", saved.dir.display()));
                self.closing = false;
            }
            Err(error) => self.say(error.to_string()),
        }
    }
}

/// Which Map the dev switch asks for: a Map File's folder and where it came from.
fn wanted(value: &str, assets: &Path, save_dir: Option<&Path>) -> (PathBuf, MapSource) {
    let shipped = assets.join("maps");
    let value = if value.is_empty() || value == "1" { "greybox" } else { value };
    if let (Ok(id), Some(save_dir)) = (value.parse::<uuid::Uuid>(), save_dir) {
        return (load::player_map_dir(save_dir, id), MapSource::Player);
    }
    let path = Path::new(value);
    if path.join(load::MAP_RON).is_file() {
        let source = if path.starts_with(&shipped) { MapSource::Shipped } else { MapSource::Player };
        return (path.to_path_buf(), source);
    }
    (shipped.join(value), MapSource::Shipped)
}

/// A Map File someone has asked the Editor to open: its folder and where it came from.
#[derive(Resource, Default)]
pub struct EditorRequest(pub Option<(PathBuf, MapSource)>);

/// Why the Editor couldn't open what was asked, for the menu to say.
#[derive(Resource, Default)]
pub struct EditorTrouble(pub String);

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        // The game's own screens may have added it already (`ui::gui`).
        if !app.is_plugin_added::<EguiPlugin>() {
            app.add_plugins(EguiPlugin::default());
        }
        // The editor's camera alone has the panels: the game's own cameras get nothing of egui.
        app.world_mut().resource_mut::<EguiGlobalSettings>().auto_create_primary_context = false;
        app.init_resource::<EditorRequest>()
            .init_resource::<EditorTrouble>()
            .init_resource::<trial::Trial>()
            .init_resource::<preview::Shown>()
            .init_gizmo_group::<tools::Handles>()
            .add_systems(Startup, (configure_handles, dev_switch))
            .add_systems(Update, (open_requested, come_in.run_if(resource_exists::<Editor>)).run_if(in_state(GameState::MainMenu)))
            .add_systems(Update, go_back.run_if(in_state(GameState::Playing).or_else(in_state(GameState::GameOver))))
            .add_systems(Last, hold_close.after(bevy::window::close_when_requested).run_if(resource_exists::<Editor>))
            .add_systems(OnEnter(GameState::Editor), enter)
            .add_systems(OnExit(GameState::Editor), (leave, preview::clear))
            .add_systems(
                Update,
                (watch_name, tools::pointer, tools::keys, settle, answer, camera_orders, camera::fly, preview::rebuild, tools::draw, parts_view::draw, capture::drive, poll_bench)
                    .chain()
                    .run_if(in_state(GameState::Editor)),
            )
            .add_systems(EguiPrimaryContextPass, panels::show.run_if(in_state(GameState::Editor)))
            .add_systems(OnEnter(GameState::Playing), trial::arrive.after(SpawnPlayers));
        if let Some(drive) = drive::Drive::from_env() {
            drive::add(app, drive);
        }
    }
}

fn configure_handles(mut gizmos: ResMut<GizmoConfigStore>) {
    let config = gizmos.config_mut::<tools::Handles>().0;
    config.depth_bias = -1.0;
    config.line.width = 3.0;
}

/// `ZOMBIES_EDITOR` asks for a Map at launch.
fn dev_switch(mut request: ResMut<EditorRequest>, save_dir: Res<SaveDir>) {
    if let Ok(value) = std::env::var("ZOMBIES_EDITOR") {
        request.0 = Some(wanted(&value, &FileAssetReader::get_base_path().join("assets"), save_dir.0.as_deref()));
    }
}

/// Opens the Map File asked for and goes into the Editor with it.
fn open_requested(
    mut commands: Commands,
    mut request: ResMut<EditorRequest>,
    mut trouble: ResMut<EditorTrouble>,
    mut next: ResMut<NextState<GameState>>,
) {
    let Some((dir, source)) = request.0.take() else { return };
    match Document::open(&dir, source) {
        Ok(doc) => {
            trouble.0.clear();
            commands.insert_resource(Editor::new(doc));
            next.set(GameState::Editor);
        }
        Err(error) => {
            error!("The Map Editor can't open {}: {error}", dir.display());
            trouble.0 = format!("Couldn't open the Map: {error}");
        }
    }
}

/// What the Main Menu is passed through for while the Editor has a Map: on into a trial, and back
/// from one.
fn come_in(mut trial: ResMut<trial::Trial>, mut map: ResMut<MapId>, mut mode: ResMut<Mode>, mut next: ResMut<NextState<GameState>>) {
    if trial.starting {
        trial.starting = false;
        if let Some(active) = trial.active {
            *map = active.playing;
            *mode = Mode::Classic;
            next.set(GameState::Playing);
        }
    } else if let Some(active) = trial.active.take() {
        *map = active.previous_map;
        *mode = active.previous_mode;
        next.set(GameState::Editor);
    }
}

/// Closing the window with changes unsaved takes asking twice, as the Close button does. From a
/// trial, the first goes back to the Editor to say so.
fn hold_close(
    mut commands: Commands,
    mut requests: MessageReader<WindowCloseRequested>,
    mut editor: ResMut<Editor>,
    state: Res<State<GameState>>,
    mut next: ResMut<NextState<GameState>>,
) {
    for request in requests.read() {
        if editor.doc.dirty() && !editor.closing {
            editor.closing = true;
            editor.say("There are unsaved changes: close the window again to leave them.");
            commands.entity(request.window).try_remove::<ClosingWindow>();
            if *state.get() != GameState::Editor {
                next.set(GameState::MainMenu);
            }
        }
    }
}

/// The key that played the Map comes back. It goes by way of the Main Menu, which clears the Run
/// away as quitting does.
fn go_back(keys: Res<ButtonInput<KeyCode>>, trial: Res<trial::Trial>, mut next: ResMut<NextState<GameState>>) {
    if trial.active.is_some() && keys.just_pressed(trial::KEY) {
        next.set(GameState::MainMenu);
    }
}

fn enter(mut commands: Commands, editor: Res<Editor>, mut ambient: ResMut<GlobalAmbientLight>, clear: Option<ResMut<ClearColor>>) {
    commands.spawn((Camera3d::default(), PrimaryEguiContext, editor.camera, editor.camera.transform(), DespawnOnExit(GameState::Editor)));
    commands.spawn((
        DirectionalLight { illuminance: 2500.0, ..default() },
        Transform::default().looking_to(Vec3::new(-1.0, -3.0, -2.0), Vec3::Y),
        DespawnOnExit(GameState::Editor),
    ));
    *ambient = GlobalAmbientLight { color: Color::srgb(0.75, 0.78, 0.85), brightness: 250.0, ..default() };
    if let Some(mut clear) = clear {
        clear.0 = Color::srgb(0.08, 0.09, 0.12);
    }
}

fn leave(mut commands: Commands, mut editor: ResMut<Editor>, cameras: Query<&Fly>, mut cursor: Query<&mut CursorOptions>) {
    if editor.closed {
        commands.remove_resource::<Editor>();
    }
    if let Some(&fly) = cameras.iter().next() {
        editor.camera = fly;
    }
    editor.drag = None;
    editor.placing = None;
    editor.doc.commit();
    for mut cursor in &mut cursor {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

fn watch_name(mut editor: ResMut<Editor>, settings: Res<Settings>) {
    let nameless = settings.name.trim().is_empty();
    if editor.nameless != nameless {
        editor.nameless = nameless;
    }
}

/// Ends an edit once the pointer and keys have let go of it, and keeps validation up to date.
fn settle(mut editor: ResMut<Editor>, settings: Res<Settings>, egui: Option<Res<EguiWantsInput>>) {
    let busy = editor.drag.is_some() || egui.is_some_and(|egui| egui.is_using_pointer() || egui.wants_keyboard_input());
    if busy {
        return;
    }
    let editor = &mut *editor;
    editor.doc.commit();
    let doc = &editor.doc;
    editor.checker.poll(doc.revision(), || (doc.as_mine(&settings.name), doc.dir().to_path_buf()));
}

fn answer(
    mut editor: ResMut<Editor>,
    settings: Res<Settings>,
    save_dir: Res<SaveDir>,
    mut trial: ResMut<trial::Trial>,
    map: Res<MapId>,
    mode: Res<Mode>,
    (mut next, mut next_screen): (ResMut<NextState<GameState>>, ResMut<NextState<MainMenuScreen>>),
    cameras: Query<&Fly>,
) {
    let Some(ask) = editor.asked.take() else { return };
    if editor.needs_name() {
        return;
    }
    match ask {
        Ask::Save => editor.save(&settings.name, save_dir.0.as_deref()),
        Ask::Play => {
            editor.doc.commit();
            match trial::build(&editor.doc.as_mine(&settings.name), editor.doc.dir()) {
                Ok(playing) => {
                    let fly = cameras.iter().next().copied().unwrap_or(editor.camera);
                    let stand = trial::stand(editor.doc.map(), fly.at, fly.yaw, fly.pitch);
                    editor.refusals.clear();
                    editor.say(if stand.at_seat { "There was no Zone under the camera, so the trial began at the first Seat." } else { "" });
                    *trial = trial::Trial { active: Some(trial::Active { playing, stand, previous_map: *map, previous_mode: *mode }), starting: true };
                    next.set(GameState::MainMenu);
                }
                Err(why) => {
                    editor.say("The Map can't be played yet: see below.");
                    editor.refusals = why;
                }
            }
        }
        Ask::Close => {
            if editor.doc.dirty() && !editor.closing {
                editor.closing = true;
                editor.say("There are unsaved changes: press Close again to leave them.");
            } else {
                editor.closed = true;
                next.set(GameState::MainMenu);
                next_screen.set(MainMenuScreen::MapEditor);
            }
        }
    }
}

/// Notices when the Bench's game has finished.
fn poll_bench(mut editor: ResMut<Editor>) {
    if editor.bench.running() {
        benching::poll(&mut editor.bench);
    }
}

fn camera_orders(mut editor: ResMut<Editor>, mut cameras: Query<&mut Fly>) {
    let Some(to) = editor.fly_to else { return };
    for mut fly in &mut cameras {
        *fly = to;
        editor.fly_to = None;
    }
}

#[cfg(test)]
mod mechanics_tests;
#[cfg(test)]
mod pieces_tests;
#[cfg(test)]
mod tests;

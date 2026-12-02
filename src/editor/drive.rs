//! A dev switch that works the editor from code, to screenshot it: `ZOMBIES_EDITOR_DRIVE=<folder>`
//! beside `ZOMBIES_EDITOR=greybox`. It plays the Map looking at a crate in the Yard, comes back,
//! moves the crate, saves, opens what was saved, plays it from the same spot, and quits. It saves
//! into the game's save folder, so run it with a scratch `HOME`.

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

use crate::state::GameState;
use crate::storage::map_file::load::MapSource;
use crate::storage::settings::Settings;

use super::camera::Fly;
use super::doc::Document;
use super::item::{self, Item};
use super::{Ask, Editor, ops};

/// The Prop moved: a crate by the Yard's west side.
const PROP: usize = 2;
const MOVE: Vec3 = Vec3::new(2.5, 0.0, 1.5);

#[derive(Resource)]
pub struct Drive {
    dir: String,
    step: usize,
    /// Seconds spent in this step.
    spent: f32,
    /// Where the crate was to begin with.
    crate_was: Option<Vec3>,
}

impl Drive {
    pub fn from_env() -> Option<Self> {
        std::env::var("ZOMBIES_EDITOR_DRIVE").ok().map(|dir| Self { dir, step: 0, spent: 0.0, crate_was: None })
    }
}

pub fn add(app: &mut App, drive: Drive) {
    app.insert_resource(drive).add_systems(Update, step.run_if(resource_exists::<Editor>));
}

fn step(
    mut commands: Commands,
    mut drive: ResMut<Drive>,
    mut editor: ResMut<Editor>,
    mut settings: ResMut<Settings>,
    state: Res<State<GameState>>,
    time: Res<Time<Real>>,
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    let editing = *state.get() == GameState::Editor;
    let playing = *state.get() == GameState::Playing;
    // Each step waits to be in the editor, or for the two that look at a trial, in a Run.
    let wants_play = matches!(drive.step, 3 | 8);
    if (wants_play && !playing) || (!wants_play && !editing) {
        drive.spent = 0.0;
        return;
    }
    drive.spent += time.delta_secs();
    let was = *drive.crate_was.get_or_insert_with(|| Vec3::from(editor.doc.map().props[PROP].at.at));
    // Every shot is from the one spot, off to one side of where the crate began. The camera is
    // held there, whatever the real mouse does over the window.
    if editing {
        editor.fly_to = Some(Fly::looking(was + Vec3::new(5.0, 2.2, 4.5), was + Vec3::new(1.0, 0.4, 0.6)));
    }
    let wait = match drive.step {
        1 => 8.0,
        3 | 8 => 4.0,
        _ => 2.0,
    };
    if drive.spent < wait {
        return;
    }
    let mut shot = |name: &str| {
        let path = format!("{}/{name}.png", drive.dir);
        info!("editor drive: {path}");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    };
    match drive.step {
        0 => {
            if settings.name.is_empty() {
                settings.name = "Driver".into();
            }
            editor.selected = Some(Item::Prop(PROP));
            editor.reveal = true;
        }
        1 => shot("1-editor"),
        2 => editor.asked = Some(Ask::Play),
        3 => shot("2-played-before"),
        4 => {
            editor.doc.edit(|map| ops::translate(map, Item::Prop(PROP), MOVE));
            editor.selected = Some(Item::Prop(PROP));
            editor.reveal = true;
        }
        5 => shot("3-editor-moved"),
        6 => editor.asked = Some(Ask::Save),
        7 => {
            info!("editor drive: {}", editor.status);
            // Open what was saved, so what is played next has been through the file.
            let dir = editor.doc.dir().to_path_buf();
            match Document::open(&dir, MapSource::Player) {
                Ok(doc) => {
                    info!("editor drive: opened {} with the {} at {:?}", dir.display(), item::label(doc.map(), Item::Prop(PROP)).trim(), doc.map().props[PROP].at.at);
                    editor.doc = doc;
                    editor.geometry = None;
                    editor.asked = Some(Ask::Play);
                }
                Err(error) => error!("editor drive: {error}"),
            }
        }
        8 => shot("4-played-after"),
        _ => {
            exit.write(AppExit::Success);
        }
    }
    if !editor.refusals.is_empty() {
        error!("editor drive: can't play: {:?}", editor.refusals);
    }
    // Back from a trial.
    if playing {
        next.set(GameState::MainMenu);
    }
    drive.step += 1;
    drive.spent = 0.0;
}

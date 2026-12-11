//! The Map's thumbnail: one key takes a picture of what the editor camera sees, with the panels and
//! handles out of the way, and keeps it as the Map's picture (`MapFile::thumbnail`).
//!
//! The screenshot is of the window, so the editor's panels and gizmos are held back for a couple of
//! frames first (see [`Capture::hides_panels`]); the picture is cut down to [`WIDTH`] by [`HEIGHT`]
//! and kept as a PNG asset in the Map's folder (`Document::set_thumbnail`).

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy_egui::input::EguiWantsInput;

use super::Editor;

/// The key that takes the thumbnail.
pub const KEY: KeyCode = KeyCode::KeyT;
pub const KEY_NAME: &str = "T";
/// The most the picture is wide and tall, in pixels.
pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 180;
/// Frames the panels stay hidden before the picture is taken, so the frame it is taken of is bare.
const BARE_FRAMES: u8 = 3;
/// Frames a picture can take to come back before it is given up on.
const LONGEST: u32 = 600;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Capture {
    #[default]
    Idle,
    /// The panels are away, and the picture is taken when the count reaches zero.
    Hiding(u8),
    /// The picture has been asked for; the count is how many frames it has taken.
    Waiting(u32),
}

impl Capture {
    /// Asks for a picture.
    pub fn ask(&mut self) {
        if *self == Capture::Idle {
            *self = Capture::Hiding(BARE_FRAMES);
        }
    }

    /// The panels and handles are away, for a clean picture.
    pub fn hides_panels(self) -> bool {
        self != Capture::Idle
    }
}

/// `image` cut down to fit the thumbnail's size, as PNG bytes.
pub fn encode(image: Image) -> Result<Vec<u8>, String> {
    let picture = image.try_into_dynamic().map_err(|error| error.to_string())?;
    let small = picture.thumbnail(WIDTH, HEIGHT).to_rgb8();
    // The image library writes to a path; a file of its own in the temp folder carries it back.
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    let path = std::env::temp_dir().join(format!("zombies-thumbnail-{}-{nanos}.png", std::process::id()));
    let written = small.save(&path).map_err(|error| error.to_string()).and_then(|()| std::fs::read(&path).map_err(|error| error.to_string()));
    let _ = std::fs::remove_file(&path);
    written
}

/// The key asks for a picture, and a picture asked for is taken once the panels have gone.
pub fn drive(mut commands: Commands, mut editor: ResMut<Editor>, keys: Res<ButtonInput<KeyCode>>, egui: Res<EguiWantsInput>) {
    if keys.just_pressed(KEY) && !egui.wants_keyboard_input() && !editor.needs_name() && editor.drag.is_none() && !super::camera::commanding(&keys) {
        editor.capture.ask();
    }
    editor.capture = match editor.capture {
        Capture::Hiding(0) => {
            commands.spawn(Screenshot::primary_window()).observe(keep);
            Capture::Waiting(0)
        }
        Capture::Hiding(frames) => Capture::Hiding(frames - 1),
        Capture::Waiting(frames) if frames > LONGEST => {
            editor.say("The thumbnail never came back.");
            Capture::Idle
        }
        Capture::Waiting(frames) => Capture::Waiting(frames + 1),
        Capture::Idle => Capture::Idle,
    };
}

/// The picture came back: keep it as the Map's.
fn keep(captured: On<ScreenshotCaptured>, mut editor: ResMut<Editor>) {
    editor.capture = Capture::Idle;
    let said = match encode(captured.image.clone()).map_err(|error| error.to_string()).and_then(|png| editor.doc.set_thumbnail(&png).map_err(|error| error.to_string())) {
        Ok(()) => "Took the Map's thumbnail: save to keep it.".to_string(),
        Err(why) => format!("Couldn't take the thumbnail: {why}"),
    };
    editor.say(said);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::doc::tests::greybox;
    use crate::editor::doc::SaveError;
    use crate::storage::map_file::load::{self, MapSource};
    use crate::storage::map_file::model::AssetKind;
    use crate::storage::save::tests::TempDir;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    /// A window-sized screenshot of one colour.
    fn screenshot(width: u32, height: u32) -> Image {
        Image::new_fill(Extent3d { width, height, depth_or_array_layers: 1 }, TextureDimension::D2, &[40, 90, 160, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
    }

    fn png_size(png: &[u8]) -> (u32, u32) {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let at = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
        (at(16), at(20))
    }

    #[test]
    fn a_screenshot_is_cut_down_to_a_png_that_fits_the_thumbnail() {
        let wide = encode(screenshot(1920, 1080)).unwrap();
        assert_eq!(png_size(&wide), (WIDTH, HEIGHT));
        let tall = encode(screenshot(600, 1200)).unwrap();
        let (w, h) = png_size(&tall);
        assert!(w <= WIDTH && h <= HEIGHT && h == HEIGHT, "{w}x{h}: its shape is kept");
    }

    #[test]
    fn asking_hides_the_panels_until_the_picture_is_kept() {
        let mut capture = Capture::Idle;
        assert!(!capture.hides_panels());
        capture.ask();
        assert!(capture.hides_panels());
        let before = capture;
        capture.ask();
        assert_eq!(capture, before, "asking again while one is under way changes nothing");
    }

    #[test]
    fn the_thumbnail_is_kept_as_an_asset_of_the_saved_map_and_plays() {
        let temp = TempDir::new("editor-thumbnail");
        let mut doc = greybox();
        // A Shipped Map has no folder of the Player's to keep a picture in.
        assert!(matches!(doc.set_thumbnail(&encode(screenshot(64, 36)).unwrap()), Err(SaveError::NoFolderOfYours)));
        doc.edit(|map| map.name = "Pictured".into());
        let saved = doc.save("Bo", Some(&temp.0)).unwrap();
        let first = encode(screenshot(64, 36)).unwrap();
        doc.set_thumbnail(&first).unwrap();
        let hash = doc.map().thumbnail.clone().expect("it has a thumbnail");
        assert!(doc.map().assets.iter().any(|asset| asset.hash == hash && asset.kind == AssetKind::Texture));
        assert!(doc.dirty());
        // A second picture takes its place; the first is let go.
        let mut second = screenshot(64, 36);
        second.data = Some(vec![200; 64 * 36 * 4]);
        doc.set_thumbnail(&encode(second).unwrap()).unwrap();
        assert_ne!(doc.map().thumbnail, Some(hash));
        assert_eq!(doc.map().assets.len(), 1);
        // It undoes, and saved and read back it is the Map's.
        assert!(doc.undo());
        assert_eq!(doc.map().assets.len(), 1);
        assert!(doc.redo());
        doc.save("Bo", Some(&temp.0)).unwrap();
        let loaded = load::load_dir(&saved.dir, MapSource::Player).unwrap();
        assert_eq!(&loaded.map, doc.map());
        crate::editor::trial::build(&loaded.map, &saved.dir).unwrap_or_else(|why| panic!("{why:?}"));
    }
}

//! The browser's stand-ins for the file browser and for a folder a Player can reach (#718): an
//! `<input type=file>` to bring a model, texture, sound or whole Map file in, and a download to
//! take a Map file out. Compiled for the web build only; it has been written against the web-sys
//! docs and compiled, not run (browser verification is #719).
//!
//! A picked file is read in the browser's event loop, so the bytes arrive some frames after the
//! click: the Assets section takes what has arrived with [`take`] each frame.

use std::sync::{Mutex, PoisonError};

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, BlobPropertyBag, HtmlAnchorElement, HtmlInputElement, Url};

/// What a picked file is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A model, texture or sound to import into the open Map.
    Asset,
    /// A Map file (a bundle) to add to the Player's Maps.
    MapFile,
}

/// A file the Player picked.
pub struct Picked {
    pub purpose: Purpose,
    pub name: String,
    pub bytes: Vec<u8>,
}

static ARRIVED: Mutex<Vec<Picked>> = Mutex::new(Vec::new());

/// The files that have been picked and read since the last call.
pub fn take() -> Vec<Picked> {
    std::mem::take(&mut *ARRIVED.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Opens the browser's file picker, taking only files ending in one of `accept` (`".png,.glb"`).
pub fn pick(purpose: Purpose, accept: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let input: HtmlInputElement = document.create_element("input").map_err(|e| format!("{e:?}"))?.unchecked_into();
    input.set_type("file");
    input.set_accept(accept);
    let source = input.clone();
    let onchange = Closure::<dyn FnMut()>::new(move || {
        let Some(file) = source.files().and_then(|files| files.get(0)) else { return };
        let name = file.name();
        wasm_bindgen_futures::spawn_local(async move {
            let Ok(buffer) = JsFuture::from(file.array_buffer()).await else { return };
            let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
            ARRIVED.lock().unwrap_or_else(PoisonError::into_inner).push(Picked { purpose, name, bytes });
        });
    });
    input.set_onchange(Some(onchange.as_ref().unchecked_ref()));
    // The picker lives as long as the page; one closure per click is a few bytes.
    onchange.forget();
    input.click();
    Ok(())
}

/// Offers `bytes` to the Player as a download called `name`.
pub fn download(name: &str, bytes: &[u8]) -> Result<(), String> {
    let document = web_sys::window().and_then(|window| window.document()).ok_or("no document")?;
    let part = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::of1(&part);
    let options = BlobPropertyBag::new();
    options.set_type("application/octet-stream");
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(|e| format!("{e:?}"))?;
    let url = Url::create_object_url_with_blob(&blob).map_err(|e| format!("{e:?}"))?;
    let link: HtmlAnchorElement = document.create_element("a").map_err(|e| format!("{e:?}"))?.unchecked_into();
    link.set_href(&url);
    link.set_download(name);
    link.click();
    let _ = Url::revoke_object_url(&url);
    Ok(())
}

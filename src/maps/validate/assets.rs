//! A Map's custom assets held to their caps (ADR 0011): 64 MB together, a triangle cap for each
//! model, and 2048² for each texture, a model's own included.
//!
//! Only headers are read: how big a texture says it is, and how many triangles a glTF's JSON
//! counts. Nothing is decoded, and no name in a file becomes a path.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use serde_json::Value;

use crate::storage::map_file::MapHash;
use crate::storage::map_file::load::{ASSETS_DIR, MAX_ASSET_BYTES};
use crate::storage::map_file::model::{AssetKind, AssetRef, MapFile};
use crate::tuning::*;

use super::{Cap, Check, Place, Report};

/// Enough of a texture to say how big it is.
const HEADER: u64 = 24;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const OGG: &[u8] = b"OggS";
const KTX2: &[u8] = b"\xabKTX 20\xbb\r\n\x1a\n";

/// A texture's width and height, from the start of a PNG or KTX2.
pub(crate) fn texture_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let word = |at: usize| bytes.get(at..at + 4).map(|word| [word[0], word[1], word[2], word[3]]);
    if bytes.starts_with(PNG) && bytes.get(12..16) == Some(b"IHDR") {
        Some((u32::from_be_bytes(word(16)?), u32::from_be_bytes(word(20)?)))
    } else if bytes.starts_with(KTX2) {
        Some((u32::from_le_bytes(word(20)?), u32::from_le_bytes(word(24)?)))
    } else {
        None
    }
}

/// The bytes a base64 `data:` URI carries, or `None` for any other URI.
pub(crate) fn data_uri(uri: &str) -> Option<Vec<u8>> {
    let (_, data) = uri.strip_prefix("data:")?.split_once(";base64,")?;
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    let (mut bits, mut held) = (0u32, 0);
    for c in data.bytes().take_while(|&c| c != b'=') {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        bits = (bits << 6 | u32::from(value)) & 0xffffff;
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
        }
    }
    Some(out)
}

/// What a model comes to.
struct Model {
    triangles: u64,
    /// The longer side of each of its own textures.
    textures: Vec<u32>,
}

/// The JSON and binary chunks of a GLB, or the whole of a glTF as its JSON.
pub(crate) fn chunks(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    if !bytes.starts_with(b"glTF") {
        return Some((bytes, &[]));
    }
    let chunk = |at: usize, kind: &[u8]| {
        let length = u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize;
        (bytes.get(at + 4..at + 8)? == kind).then_some(())?;
        bytes.get(at + 8..(at + 8).checked_add(length)?)
    };
    let json = chunk(12, b"JSON")?;
    Some((json, chunk(20 + json.len(), b"BIN\0").unwrap_or(&[])))
}

pub(crate) fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

pub(crate) fn index(value: &Value) -> Option<usize> {
    value.as_u64().and_then(|n| usize::try_from(n).ok())
}

/// The triangles of a glTF, counting a mesh once for each node that places it.
fn triangles(gltf: &Value) -> Option<u64> {
    let accessors = list(gltf, "accessors");
    let mut placed: HashMap<usize, u64> = HashMap::new();
    for node in list(gltf, "nodes") {
        if let Some(mesh) = index(&node["mesh"]) {
            *placed.entry(mesh).or_default() += 1;
        }
    }
    let mut total = 0u64;
    for (i, mesh) in list(gltf, "meshes").iter().enumerate() {
        let mut each = 0u64;
        for primitive in list(mesh, "primitives") {
            let corners = if primitive["indices"].is_null() { &primitive["attributes"]["POSITION"] } else { &primitive["indices"] };
            let count = accessors.get(index(corners)?)?["count"].as_u64()?;
            each = each.saturating_add(match primitive["mode"].as_u64().unwrap_or(4) {
                4 => count / 3,
                5 | 6 => count.saturating_sub(2),
                _ => 0,
            });
        }
        total = total.saturating_add(each.saturating_mul(placed.get(&i).copied().unwrap_or(1)));
    }
    Some(total)
}

fn model(bytes: &[u8]) -> Result<Model, &'static str> {
    const NOT: &str = "the model isn't a glTF or GLB";
    const OUTSIDE: &str = "the model names a file outside the Map";
    let (json, bin) = chunks(bytes).ok_or(NOT)?;
    let gltf: Value = serde_json::from_slice(json).map_err(|_| NOT)?;
    if !gltf["asset"].is_object() {
        return Err(NOT);
    }
    // Each buffer: the binary chunk, or carried in its own URI. A Map's assets have no names but
    // their hashes, so no other URI can be followed. The chunk is borrowed: a file from someone
    // else can name any number of buffers.
    let mut buffers: Vec<Cow<[u8]>> = Vec::new();
    for buffer in list(&gltf, "buffers") {
        buffers.push(match buffer["uri"].as_str() {
            Some(uri) => Cow::Owned(data_uri(uri).ok_or(OUTSIDE)?),
            None => Cow::Borrowed(bin),
        });
    }
    let mut textures = Vec::new();
    for image in list(&gltf, "images") {
        let carried;
        let bytes: &[u8] = match image["uri"].as_str() {
            Some(uri) => {
                carried = data_uri(uri).ok_or(OUTSIDE)?;
                &carried
            }
            None => {
                let view = index(&image["bufferView"]).and_then(|i| list(&gltf, "bufferViews").get(i)).ok_or(NOT)?;
                let buffer = index(&view["buffer"]).and_then(|i| buffers.get(i)).ok_or(NOT)?;
                let from = index(&view["byteOffset"]).unwrap_or(0);
                let to = index(&view["byteLength"]).and_then(|length| from.checked_add(length)).ok_or(NOT)?;
                buffer.get(from..to).ok_or(NOT)?
            }
        };
        let (width, height) = texture_size(bytes).ok_or("the model has a texture that isn't a PNG or KTX2")?;
        textures.push(width.max(height));
    }
    Ok(Model { triangles: triangles(&gltf).ok_or(NOT)?, textures })
}

/// The asset's file, and how big it is. It is a plain file in the Map's `assets`.
fn open(dir: &Path, asset: &AssetRef) -> Option<(File, u64)> {
    // Only a name made of a hash and an allowed extension becomes a path.
    if !MapHash::is_hex(&asset.hash) || !asset.kind.extensions().contains(&asset.ext.as_str()) {
        return None;
    }
    let path = dir.join(ASSETS_DIR).join(asset.file_name());
    let meta = fs::symlink_metadata(&path).ok().filter(fs::Metadata::is_file)?;
    Some((File::open(path).ok()?, meta.len()))
}

/// Checks every asset of `map`, whose folder is `dir`, and returns the triangles of each model by
/// its hash.
pub fn check(map: &MapFile, dir: &Path, report: &mut Report) -> HashMap<String, u64> {
    let mut models = HashMap::new();
    let mut total = 0u64;
    for (i, asset) in map.assets.iter().enumerate() {
        let place = Place::Asset(i);
        let missing = || Check::BadAsset(format!("the asset isn't a file in {ASSETS_DIR}/"));
        let Some((file, size)) = open(dir, asset) else {
            report.add(missing(), place, None);
            continue;
        };
        total = total.saturating_add(size);
        // Nothing bigger than all of them may be is read.
        if total > MAX_ASSET_BYTES {
            continue;
        }
        let limit = match asset.kind {
            AssetKind::Texture => HEADER + 4,
            AssetKind::Model => size,
            AssetKind::Sound => OGG.len() as u64,
            // One byte over the cap is enough to know it's over.
            AssetKind::Script => size.min(crate::maps::script::vm::MAX_SCRIPT_BYTES as u64 + 1),
        };
        let mut bytes = Vec::new();
        if file.take(limit).read_to_end(&mut bytes).is_err() {
            report.add(missing(), place, None);
            continue;
        }
        let textures = match asset.kind {
            AssetKind::Sound => {
                if !bytes.starts_with(OGG) {
                    report.add(Check::BadAsset("the sound isn't an OGG".to_string()), place, None);
                }
                continue;
            }
            AssetKind::Script => {
                if let Err(why) = crate::maps::script::check_source("the Script", &bytes) {
                    report.add(Check::BadAsset(why.to_string()), place, None);
                }
                continue;
            }
            AssetKind::Model => match model(&bytes) {
                Ok(model) => {
                    if model.triangles > MODEL_TRIANGLE_CAP {
                        report.add(Check::AssetOverCap { what: Cap::ModelTriangles, size: model.triangles, cap: MODEL_TRIANGLE_CAP }, place, None);
                    }
                    models.insert(asset.hash.clone(), model.triangles);
                    model.textures
                }
                Err(why) => {
                    report.add(Check::BadAsset(why.to_string()), place, None);
                    continue;
                }
            },
            _ => match texture_size(&bytes) {
                Some((width, height)) => vec![width.max(height)],
                None => {
                    report.add(Check::BadAsset("the texture isn't a PNG or KTX2".to_string()), place, None);
                    continue;
                }
            },
        };
        if let Some(side) = textures.into_iter().filter(|&side| side > TEXTURE_SIDE_CAP).max() {
            report.add(Check::AssetOverCap { what: Cap::TextureSide, size: u64::from(side), cap: u64::from(TEXTURE_SIDE_CAP) }, place, None);
        }
    }
    if total > MAX_ASSET_BYTES {
        report.add(Check::AssetOverCap { what: Cap::TotalBytes, size: total, cap: MAX_ASSET_BYTES }, Place::Map, None);
    }
    models
}

/// Holds `bytes`, the whole of a file about to join a Map, to the same caps as `check` holds the
/// ones already in it (its triangles, if it is a model). The reason it can't join otherwise.
pub fn vet(kind: AssetKind, bytes: &[u8]) -> Result<Option<u64>, String> {
    let over = |what, size: u64, cap: u64| Check::AssetOverCap { what, size, cap }.to_string();
    let side_cap = u64::from(TEXTURE_SIDE_CAP);
    match kind {
        AssetKind::Sound => bytes.starts_with(OGG).then_some(None).ok_or_else(|| "the sound isn't an OGG".to_string()),
        AssetKind::Script => crate::maps::script::check_source("the Script", bytes).map(|()| None).map_err(|why| why.to_string()),
        AssetKind::Texture => {
            let (width, height) = texture_size(bytes).ok_or("the texture isn't a PNG or KTX2")?;
            match u64::from(width.max(height)) {
                0 => Err("the texture has no size".to_string()),
                side if side > side_cap => Err(over(Cap::TextureSide, side, side_cap)),
                _ => Ok(None),
            }
        }
        AssetKind::Model => {
            let model = model(bytes)?;
            if model.triangles > MODEL_TRIANGLE_CAP {
                return Err(over(Cap::ModelTriangles, model.triangles, MODEL_TRIANGLE_CAP));
            }
            match model.textures.into_iter().max() {
                Some(side) if u64::from(side) > side_cap => Err(over(Cap::TextureSide, u64::from(side), side_cap)),
                _ => Ok(Some(model.triangles)),
            }
        }
    }
}

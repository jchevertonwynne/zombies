//! A Map File as one file, for a Player who can't reach the folder: a browser downloads a Map as a
//! bundle and takes one back (#718). Native builds can use it too; the folder stays the format.
//!
//! The bundle is `ZMAPFIL1`, `map.ron`'s length (u32, little endian) and bytes, then each asset
//! `map.ron` names, in its order, as its length (u64) and bytes. It holds nothing a folder
//! doesn't, so a bundle is as untrusted as one: [`import`] writes it to a scratch folder,
//! loads it with every check `load_dir` makes (sizes, hashes), and only then files it as the
//! Player's own through `library::keep`.

use std::path::{Path, PathBuf};

use super::load::{self, MAP_RON, MAX_ASSET_BYTES, MAX_MAP_RON_BYTES, MapSource};
use crate::maps::library;
use crate::storage::vfs;

const MAGIC: &[u8; 8] = b"ZMAPFIL1";

/// The Map in `dir` as a bundle. The Map is loaded first, so a Map that wouldn't load isn't sent.
pub fn pack(dir: &Path) -> Result<Vec<u8>, String> {
    let loaded = load::load_dir(dir, MapSource::Player).map_err(|error| error.to_string())?;
    let ron = vfs::read(&dir.join(MAP_RON)).map_err(|error| error.to_string())?;
    let mut out = Vec::with_capacity(ron.len() + 64);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(ron.len() as u32).to_le_bytes());
    out.extend_from_slice(&ron);
    for asset in &loaded.map.assets {
        let bytes = vfs::read(&loaded.asset_path(asset)).map_err(|error| error.to_string())?;
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(&bytes);
    }
    Ok(out)
}

fn take<'a>(rest: &mut &'a [u8], n: u64, what: &str) -> Result<&'a [u8], String> {
    if n > rest.len() as u64 {
        return Err(format!("the file ends inside {what}"));
    }
    let (head, tail) = rest.split_at(n as usize);
    *rest = tail;
    Ok(head)
}

/// Writes the bundle into the folder `scratch` and loads it from there.
fn unpack(bytes: &[u8], scratch: &Path) -> Result<load::LoadedMap, String> {
    let mut rest = bytes;
    if take(&mut rest, MAGIC.len() as u64, "its header")? != MAGIC {
        return Err("that isn't a Map file from this game".into());
    }
    let len = u32::from_le_bytes(take(&mut rest, 4, "its header")?.try_into().expect("four bytes")) as u64;
    if len > MAX_MAP_RON_BYTES {
        return Err(format!("map.ron is {len} bytes, over the limit of {MAX_MAP_RON_BYTES}"));
    }
    let ron = take(&mut rest, len, "map.ron")?;
    let text = std::str::from_utf8(ron).map_err(|_| "map.ron isn't UTF-8 text".to_string())?;
    let map = load::parse(text).map_err(|error| error.to_string())?;
    load::check(&map).map_err(|error| error.to_string())?;
    let mut remaining = MAX_ASSET_BYTES;
    for asset in &map.assets {
        let len = u64::from_le_bytes(take(&mut rest, 8, "an asset's length")?.try_into().expect("eight bytes"));
        if len > remaining {
            return Err(format!("the Map's assets are over the limit of {MAX_ASSET_BYTES} bytes"));
        }
        remaining -= len;
        let stored = load::store_asset(scratch, asset.kind, &asset.ext, take(&mut rest, len, "an asset")?).map_err(|error| error.to_string())?;
        if stored.hash != asset.hash {
            return Err(format!("asset {} isn't what its name says", asset.file_name()));
        }
    }
    vfs::create_dir_all(scratch).map_err(|error| error.to_string())?;
    vfs::write(&scratch.join(MAP_RON), ron).map_err(|error| error.to_string())?;
    load::load_dir(scratch, MapSource::Player).map_err(|error| error.to_string())
}

/// Files the Map in `bundle` among the Player's own, as `library::keep` does a received one (an
/// earlier version of it is kept as a backup), and says where. Nothing is left behind if it is refused.
pub fn import(bundle: &[u8], save_dir: Option<&Path>) -> Result<PathBuf, String> {
    let save_dir = save_dir.ok_or("there is nowhere to save: the game doesn't know your home folder")?;
    let scratch = save_dir.join("incoming-file");
    let _ = vfs::remove_dir_all(&scratch);
    let kept = unpack(bundle, &scratch).and_then(|loaded| library::keep(&loaded, Some(save_dir)));
    let _ = vfs::remove_dir_all(&scratch);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::kv::tests::MemoryKv;
    use crate::storage::map_file::model::{AssetKind, MapFile};
    use crate::storage::save::tests::TempDir;
    use crate::storage::vfs::{KvFs, with_backend};

    fn map_with_asset(dir: &Path) -> MapFile {
        let mut map = MapFile::new(uuid::Uuid::from_u128(9), "Ada", "Bundled");
        map.assets.push(load::store_asset(dir, AssetKind::Texture, "png", b"pixels").unwrap());
        load::store(dir, &map).unwrap();
        map
    }

    #[test]
    fn a_bundle_carries_a_map_and_its_assets_to_another_folder() {
        let here = TempDir::new("bundle-here");
        let dir = load::player_map_dir(&here.0, uuid::Uuid::from_u128(9));
        let map = map_with_asset(&dir);
        let bundle = pack(&dir).unwrap();

        let there = TempDir::new("bundle-there");
        let kept = import(&bundle, Some(&there.0)).unwrap();
        let loaded = load::load_dir(&kept, MapSource::Player).unwrap();
        assert_eq!(loaded.hash, load::load_dir(&dir, MapSource::Player).unwrap().hash);
        assert_eq!(loaded.map, map);
        assert!(!there.0.join("incoming-file").exists());
    }

    #[test]
    fn a_bundle_goes_through_the_browsers_store_as_it_goes_through_files() {
        let kv = KvFs(MemoryKv::default());
        with_backend(&kv, || {
            let dir = load::player_map_dir(Path::new("zombies"), uuid::Uuid::from_u128(9));
            map_with_asset(&dir);
            let bundle = pack(&dir).unwrap();
            vfs::remove_dir_all(&dir).unwrap();
            let kept = import(&bundle, Some(Path::new("zombies"))).unwrap();
            assert_eq!(kept, dir);
            assert!(load::load_dir(&kept, MapSource::Player).is_ok());
        });
    }

    #[test]
    fn a_bad_bundle_is_refused_and_leaves_nothing() {
        let here = TempDir::new("bundle-bad");
        let dir = load::player_map_dir(&here.0, uuid::Uuid::from_u128(9));
        map_with_asset(&dir);
        let bundle = pack(&dir).unwrap();
        let there = TempDir::new("bundle-bad-there");

        assert!(import(b"nonsense", Some(&there.0)).is_err());
        assert!(import(&bundle[..bundle.len() - 2], Some(&there.0)).unwrap_err().contains("ends inside"));
        let mut tampered = bundle.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert!(import(&tampered, Some(&there.0)).unwrap_err().contains("isn't what its name says"));
        assert!(!there.0.join("incoming-file").exists());
        assert!(load::load_player_maps(&there.0).is_empty());
    }
}

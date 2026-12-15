//! The files Custom Maps live in (Map folders, assets by hash, the Map Editor's saves), behind one
//! seam so the web build, which has no filesystem, can keep them too (ADR 0012, #718).
//!
//! Natively every call is `std::fs`, unchanged. In a browser the same calls run over
//! [`KvFs`]: each file is one key in `localStorage` (through `storage::kv`, the backend Settings
//! and Run Records use), its bytes base64 text, and a folder is whatever keys share its prefix.
//! `KvFs` is generic over [`KeyValue`], so its rules are tested natively against `MemoryKv`, and
//! the Map File code is tested over it through [`with_backend`].
//!
//! # Size
//!
//! `localStorage` holds about 5 million characters per origin, shared with Settings and Run
//! Records, and base64 makes a file a third bigger, so a browser holds roughly 3.5 MB of Custom
//! Maps and their assets together, against the native 64 MB a Map. A write past the quota fails
//! with an `io::Error` that says so, and the Map Editor shows it as any save failure. IndexedDB
//! would lift that, but it is async and everything here is a plain blocking call; moving to it
//! means a [`Vfs`] that answers from memory loaded at start-up and writes through, which is local
//! to this file. That waits until a Player outgrows 3.5 MB (a follow-up on #718).

use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[cfg(any(target_arch = "wasm32", test))]
use crate::storage::kv::KeyValue;

/// What Custom Map storage needs of a filesystem.
pub trait Vfs {
    /// The whole file.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// A reader over the file, for hashing it in chunks.
    fn open(&self, path: &Path) -> io::Result<Box<dyn Read + Send + Sync>>;
    /// The size of a plain file. `NotFound` if there is none, `InvalidInput` if it isn't a plain
    /// file (a folder, or a symlink, which is never followed).
    fn file_len(&self, path: &Path) -> io::Result<u64>;
    /// Writes the file whole or not at all, replacing any there. The folder must exist natively.
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    fn create_dir_all(&self, path: &Path) -> io::Result<()>;
    /// Whether a file or folder is there.
    fn exists(&self, path: &Path) -> bool;
    fn is_file(&self, path: &Path) -> bool;
    /// The paths directly inside a folder.
    fn list(&self, path: &Path) -> io::Result<Vec<PathBuf>>;
    /// Moves a file, or a folder and all in it, replacing a file there.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_dir_all(&self, path: &Path) -> io::Result<()>;
    /// When the file was last written, where the backend knows.
    fn modified(&self, path: &Path) -> Option<SystemTime>;
}

/// The operating system's files.
#[cfg(not(target_arch = "wasm32"))]
pub struct NativeFs;

#[cfg(not(target_arch = "wasm32"))]
impl Vfs for NativeFs {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn open(&self, path: &Path) -> io::Result<Box<dyn Read + Send + Sync>> {
        Ok(Box::new(std::fs::File::open(path)?))
    }

    fn file_len(&self, path: &Path) -> io::Result<u64> {
        let meta = std::fs::symlink_metadata(path)?;
        if meta.is_file() { Ok(meta.len()) } else { Err(io::Error::new(io::ErrorKind::InvalidInput, "isn't a plain file")) }
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        let temp = path.with_extension("tmp");
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&temp, path)
    }

    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir_all(path)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn list(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        std::fs::read_dir(path)?.map(|entry| entry.map(|entry| entry.path())).collect()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::copy(from, to).map(drop)
    }

    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_dir_all(path)
    }

    fn modified(&self, path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path).and_then(|meta| meta.modified()).ok()
    }
}

/// Files kept as base64 text under keys, for a place with no folders.
#[cfg(any(target_arch = "wasm32", test))]
pub struct KvFs<K>(pub K);

#[cfg(any(target_arch = "wasm32", test))]
const KEY_PREFIX: &str = "vfs:";

#[cfg(any(target_arch = "wasm32", test))]
fn key_of(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .filter_map(|part| match part {
            std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    format!("{KEY_PREFIX}{}", parts.join("/"))
}

#[cfg(any(target_arch = "wasm32", test))]
fn other(error: String) -> io::Error {
    io::Error::other(error)
}

#[cfg(any(target_arch = "wasm32", test))]
fn not_found(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{} isn't there", path.display()))
}

#[cfg(any(target_arch = "wasm32", test))]
impl<K: KeyValue> KvFs<K> {
    fn get(&self, path: &Path) -> io::Result<Option<Vec<u8>>> {
        match self.0.get(&key_of(path)).map_err(other)? {
            None => Ok(None),
            Some(text) => decode(&text).map(Some).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("{} is damaged", path.display()))),
        }
    }

    /// The keys under the folder `path`.
    fn under(&self, path: &Path) -> io::Result<Vec<String>> {
        self.0.keys(&format!("{}/", key_of(path))).map_err(other)
    }
}

#[cfg(any(target_arch = "wasm32", test))]
impl<K: KeyValue> Vfs for KvFs<K> {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.get(path)?.ok_or_else(|| not_found(path))
    }

    fn open(&self, path: &Path) -> io::Result<Box<dyn Read + Send + Sync>> {
        self.read(path).map(|bytes| Box::new(Cursor::new(bytes)) as Box<dyn Read + Send + Sync>)
    }

    fn file_len(&self, path: &Path) -> io::Result<u64> {
        match self.get(path)? {
            Some(bytes) => Ok(bytes.len() as u64),
            None if self.exists(path) => Err(io::Error::new(io::ErrorKind::InvalidInput, "isn't a plain file")),
            None => Err(not_found(path)),
        }
    }

    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.0.set(&key_of(path), &encode(bytes)).map_err(|error| {
            other(format!(
                "couldn't keep {} ({} bytes): {error}. The browser's storage holds about 3.5 MB of Maps in all; delete a Map to make room",
                path.display(),
                bytes.len()
            ))
        })
    }

    fn create_dir_all(&self, _path: &Path) -> io::Result<()> {
        // A folder is only the keys under it.
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        self.is_file(path) || self.under(path).is_ok_and(|keys| !keys.is_empty())
    }

    fn is_file(&self, path: &Path) -> bool {
        self.0.get(&key_of(path)).is_ok_and(|text| text.is_some())
    }

    fn list(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        let prefix = format!("{}/", key_of(path));
        let mut names: Vec<String> = self
            .under(path)?
            .iter()
            .filter_map(|key| key.strip_prefix(&prefix)?.split('/').next().map(str::to_string))
            .collect();
        if names.is_empty() {
            return Err(not_found(path));
        }
        names.sort();
        names.dedup();
        Ok(names.into_iter().map(|name| path.join(name)).collect())
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if let Some(bytes) = self.get(from)? {
            self.write(to, &bytes)?;
            return self.0.remove(&key_of(from)).map_err(other);
        }
        let keys = self.under(from)?;
        if keys.is_empty() {
            return Err(not_found(from));
        }
        let (from_key, to_key) = (key_of(from), key_of(to));
        for key in keys {
            let text = self.0.get(&key).map_err(other)?.unwrap_or_default();
            self.0.set(&format!("{to_key}{}", &key[from_key.len()..]), &text).map_err(other)?;
            self.0.remove(&key).map_err(other)?;
        }
        Ok(())
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let bytes = self.read(from)?;
        self.write(to, &bytes)
    }

    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        let keys = self.under(path)?;
        if keys.is_empty() {
            return Err(not_found(path));
        }
        for key in keys {
            self.0.remove(&key).map_err(other)?;
        }
        Ok(())
    }

    fn modified(&self, _path: &Path) -> Option<SystemTime> {
        None
    }
}

// ---- base64, so bytes fit in a string value ----

#[cfg(any(target_arch = "wasm32", test))]
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[cfg(any(target_arch = "wasm32", test))]
fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(any(target_arch = "wasm32", test))]
fn decode(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for quad in text.chunks(4) {
        let mut n = 0u32;
        let mut real = 0;
        for &c in quad {
            n <<= 6;
            if c != b'=' {
                n |= ALPHABET.iter().position(|&a| a == c)? as u32;
                real += 1;
            }
        }
        if real < 2 {
            return None;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..real]);
    }
    Some(out)
}

// ---- the backend in use ----

#[cfg(all(test, not(target_arch = "wasm32")))]
thread_local! {
    static OVERRIDE: std::cell::Cell<Option<&'static dyn Vfs>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with this thread's calls going to `backend` instead of the real one, so the Map File
/// code can be tested over [`KvFs`] without a browser.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) fn with_backend<T>(backend: &dyn Vfs, f: impl FnOnce() -> T) -> T {
    struct Reset(Option<&'static dyn Vfs>);
    impl Drop for Reset {
        fn drop(&mut self) {
            OVERRIDE.with(|cell| cell.set(self.0));
        }
    }
    // SAFETY: the reference is put back before `backend`'s borrow ends, by `Reset`, and is only
    // read on this thread while `f` runs.
    let backend: &'static dyn Vfs = unsafe { std::mem::transmute::<&dyn Vfs, &'static dyn Vfs>(backend) };
    let _reset = Reset(OVERRIDE.with(|cell| cell.replace(Some(backend))));
    f()
}

#[cfg(not(target_arch = "wasm32"))]
fn backend() -> &'static dyn Vfs {
    #[cfg(test)]
    if let Some(backend) = OVERRIDE.with(std::cell::Cell::get) {
        return backend;
    }
    &NativeFs
}

#[cfg(target_arch = "wasm32")]
fn backend() -> &'static dyn Vfs {
    // `LocalStorage` holds nothing, so one value serves every call.
    static WEB: KvFs<crate::storage::kv::LocalStorage> = KvFs(crate::storage::kv::LocalStorage);
    &WEB
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    backend().read(path)
}

pub fn open(path: &Path) -> io::Result<Box<dyn Read + Send + Sync>> {
    backend().open(path)
}

pub fn file_len(path: &Path) -> io::Result<u64> {
    backend().file_len(path)
}

pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    backend().write(path, bytes)
}

pub fn create_dir_all(path: &Path) -> io::Result<()> {
    backend().create_dir_all(path)
}

pub fn exists(path: &Path) -> bool {
    backend().exists(path)
}

pub fn is_file(path: &Path) -> bool {
    backend().is_file(path)
}

pub fn list(path: &Path) -> io::Result<Vec<PathBuf>> {
    backend().list(path)
}

pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    backend().rename(from, to)
}

pub fn copy(from: &Path, to: &Path) -> io::Result<()> {
    backend().copy(from, to)
}

pub fn remove_dir_all(path: &Path) -> io::Result<()> {
    backend().remove_dir_all(path)
}

pub fn modified(path: &Path) -> Option<SystemTime> {
    backend().modified(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::kv::tests::MemoryKv;

    fn fs() -> KvFs<MemoryKv> {
        KvFs(MemoryKv::default())
    }

    #[test]
    fn base64_round_trips_every_length() {
        for len in 0..40usize {
            let bytes: Vec<u8> = (0..len).map(|n| (n * 37 + 11) as u8).collect();
            assert_eq!(decode(&encode(&bytes)).unwrap(), bytes, "length {len}");
        }
        assert_eq!(encode(b"Man"), "TWFu");
        assert_eq!(encode(b"Ma"), "TWE=");
        assert_eq!(encode(b"M"), "TQ==");
        assert!(decode("TWF").is_none() && decode("T!Fu").is_none());
    }

    #[test]
    fn a_file_reads_back_and_a_missing_one_is_not_found() {
        let fs = fs();
        fs.write(Path::new("zombies/maps/a/map.ron"), b"\x00\xffhello").unwrap();
        assert_eq!(fs.read(Path::new("zombies/maps/a/map.ron")).unwrap(), b"\x00\xffhello");
        assert_eq!(fs.file_len(Path::new("zombies/maps/a/map.ron")).unwrap(), 7);
        assert_eq!(fs.read(Path::new("zombies/maps/a/nope")).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(fs.file_len(Path::new("zombies/maps/a/nope")).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_folder_is_the_keys_under_it() {
        let fs = fs();
        fs.write(Path::new("zombies/maps/b/map.ron"), b"1").unwrap();
        fs.write(Path::new("zombies/maps/a/assets/x.png"), b"2").unwrap();
        fs.write(Path::new("zombies/maps/a/map.ron"), b"3").unwrap();
        fs.write(Path::new("zombies/mapsx"), b"4").unwrap();
        let listed = fs.list(Path::new("zombies/maps")).unwrap();
        assert_eq!(listed, [PathBuf::from("zombies/maps/a"), PathBuf::from("zombies/maps/b")]);
        assert!(fs.exists(Path::new("zombies/maps/a/assets")) && !fs.is_file(Path::new("zombies/maps/a/assets")));
        assert_eq!(fs.file_len(Path::new("zombies/maps/a/assets")).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(fs.list(Path::new("zombies/none")).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_folder_renames_and_removes_with_all_in_it() {
        let fs = fs();
        fs.write(Path::new("c/incoming/map.ron"), b"1").unwrap();
        fs.write(Path::new("c/incoming/assets/y.png"), b"2").unwrap();
        fs.rename(Path::new("c/incoming"), Path::new("c/cache")).unwrap();
        assert!(!fs.exists(Path::new("c/incoming")));
        assert_eq!(fs.read(Path::new("c/cache/assets/y.png")).unwrap(), b"2");
        fs.rename(Path::new("c/cache/map.ron"), Path::new("c/cache/map.bak")).unwrap();
        assert!(!fs.is_file(Path::new("c/cache/map.ron")) && fs.is_file(Path::new("c/cache/map.bak")));
        fs.remove_dir_all(Path::new("c/cache")).unwrap();
        assert!(!fs.exists(Path::new("c")));
        assert!(fs.remove_dir_all(Path::new("c/cache")).is_err());
    }

    #[test]
    fn a_full_store_is_an_error_that_says_so() {
        let fs = KvFs(MemoryKv { fail_writes: true, ..Default::default() });
        let error = fs.write(Path::new("zombies/maps/a/map.ron"), b"x").unwrap_err();
        assert!(error.to_string().contains("3.5 MB"), "{error}");
    }

    #[test]
    fn a_damaged_value_is_invalid_data() {
        let fs = fs();
        fs.0.set("vfs:a/b", "not base64!").unwrap();
        assert_eq!(fs.read(Path::new("a/b")).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    /// The Map File code, run over `KvFs` as the browser runs it.
    mod map_files {
        use uuid::Uuid;

        use super::*;
        use crate::maps::{custom_assets, library};
        use crate::storage::map_file::load::{self, MapFileError, MapSource};
        use crate::storage::map_file::model::{AssetKind, MapFile};

        #[test]
        fn a_map_with_an_asset_saves_lists_loads_and_deletes_in_a_key_value_store() {
            let kv = fs();
            with_backend(&kv, || {
                let save = Path::new("zombies");
                let dir = library::create("Ada", Some(save)).unwrap();
                let mut map = load::load_dir(&dir, MapSource::Player).unwrap().map;
                let asset = load::store_asset(&dir, AssetKind::Texture, "png", b"\x89PNG not really").unwrap();
                map.assets.push(asset.clone());
                let hash = load::store(&dir, &map).unwrap();

                let listed = load::load_player_maps(save);
                assert_eq!(listed.len(), 1);
                let loaded = listed.into_iter().next().unwrap().1.unwrap();
                assert_eq!((loaded.hash, loaded.map.name.as_str()), (hash, "New Map"));
                assert_eq!(custom_assets::read(&dir, &asset).unwrap(), b"\x89PNG not really");

                // Another asset of the same bytes is the same file; a changed one no longer loads.
                kv.0.set(&format!("vfs:{}/assets/{}", dir.display(), asset.file_name()), &encode(b"changed")).unwrap();
                assert!(matches!(load::load_dir(&dir, MapSource::Player), Err(MapFileError::AssetHashMismatch { .. })));

                library::delete(&dir, Some(save)).unwrap();
                assert!(load::load_player_maps(save).is_empty());
            });
            assert!(kv.0.map.borrow().keys().all(|key| key.starts_with("vfs:") && !key.contains("maps/")), "nothing of the Map is left");
        }

        #[test]
        fn keeping_a_received_map_copies_it_and_backs_up_an_older_version() {
            let kv = fs();
            with_backend(&kv, || {
                let save = Path::new("zombies");
                let theirs = MapFile::new(Uuid::from_u128(5), "Bo", "Alpha");
                let hash = load::store(&save.join("scratch"), &theirs).unwrap();
                load::store(&load::cache_map_dir(save, hash), &theirs).unwrap();
                let received = load::load_cached(save, hash).unwrap();
                let kept = library::keep(&received, Some(save)).unwrap();
                assert_eq!(load::load_dir(&kept, MapSource::Player).unwrap().hash, hash);
                assert!(library::holds(&hash.to_string()[..8], &library::Library::default(), Some(save)));
            });
        }
    }
}

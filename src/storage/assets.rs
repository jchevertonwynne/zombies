//! The game's `assets/` folder: where it is, and which files it holds.
//!
//! Natively the folder is read where Bevy finds it (under `BEVY_ASSET_ROOT`, the crate under
//! `cargo`, or beside the exe). A browser fetches assets over HTTP and can't list or test a
//! folder, so the web build carries the list of files `build.rs` saw when it was built (ADR 0012).

use std::path::PathBuf;

/// The `assets/` folder. In the web build it is the path assets are fetched under, beside the page.
pub fn root() -> PathBuf {
    #[cfg(not(target_arch = "wasm32"))]
    return bevy::asset::io::file::FileAssetReader::get_base_path().join("assets");
    #[cfg(target_arch = "wasm32")]
    return PathBuf::from("assets");
}

/// Whether the file at `path` (under `assets/`, with `/` separators) is there.
pub fn has(path: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    return root().join(path).is_file();
    #[cfg(target_arch = "wasm32")]
    return built_in().binary_search(&path).is_ok();
}

/// Every file under `dir` (under `assets/`), as paths relative to it with `/` separators. A
/// missing folder has none.
pub fn files_under(dir: &str) -> Vec<String> {
    #[cfg(not(target_arch = "wasm32"))]
    return crate::audio::slots::list_files(&root().join(dir));
    #[cfg(target_arch = "wasm32")]
    {
        let prefix = format!("{}/", dir.trim_end_matches('/'));
        built_in()
            .iter()
            .filter_map(|file| file.strip_prefix(prefix.as_str()))
            .map(str::to_string)
            .collect()
    }
}

/// The files under `assets/` when the web build was made, sorted.
#[cfg(target_arch = "wasm32")]
fn built_in() -> &'static [&'static str] {
    use std::sync::OnceLock;
    static FILES: OnceLock<Vec<&'static str>> = OnceLock::new();
    FILES.get_or_init(|| include_str!(concat!(env!("OUT_DIR"), "/asset_files.txt")).lines().collect())
}

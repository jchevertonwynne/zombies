//! Save files kept as text under keys, for a platform with no folders: the web build keeps them in
//! the browser's `localStorage` (ADR 0012, #717). Native builds use files (`storage::save`) and
//! only the tests reach this, through [`MemoryKv`], which pins the load and store rules the web
//! build runs.

use bevy::log::{info, warn};

use crate::storage::save::{SaveFile, parse};

/// A place text is kept under a key.
pub trait KeyValue {
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
    fn remove(&self, key: &str) -> Result<(), String>;
    /// Every key that starts with `prefix`, in no particular order.
    fn keys(&self, prefix: &str) -> Result<Vec<String>, String>;
}

/// The key a save file lives under: the save directory's name and the file's, as on disk.
pub fn key_of<T: SaveFile>(dir: &str) -> String {
    format!("{dir}/{}", T::FILE_NAME)
}

/// Loads `T` from `kv`, falling back to defaults. A corrupt value is moved to `<key>.bak`.
pub fn load<T: SaveFile>(kv: &dyn KeyValue, dir: &str) -> T {
    let key = key_of::<T>(dir);
    let text = match kv.get(&key) {
        Ok(Some(text)) => text,
        Ok(None) => return T::default(),
        Err(err) => {
            warn!("Couldn't read {key}: {err}. Using defaults.");
            return T::default();
        }
    };
    if let Some(value) = parse(&text) {
        return value;
    }
    let backup = format!("{key}.bak");
    match kv.set(&backup, &text).and_then(|()| kv.remove(&key)) {
        Ok(()) => warn!("{key} was corrupt; kept it as {backup}. Using defaults."),
        Err(err) => warn!("{key} was corrupt and couldn't be kept as .bak ({err}). Using defaults."),
    }
    T::default()
}

/// Writes `value` to `kv` under its key.
pub fn store<T: SaveFile>(kv: &dyn KeyValue, dir: &str, value: &T) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|err| err.to_string())?;
    let key = key_of::<T>(dir);
    kv.set(&key, &text)?;
    info!("Saved {key}");
    Ok(())
}

/// The browser's `localStorage`.
#[cfg(target_arch = "wasm32")]
pub struct LocalStorage;

#[cfg(target_arch = "wasm32")]
impl LocalStorage {
    fn storage() -> Result<web_sys::Storage, String> {
        web_sys::window()
            .ok_or_else(|| "no window".to_string())?
            .local_storage()
            .map_err(|err| format!("{err:?}"))?
            .ok_or_else(|| "localStorage is unavailable".to_string())
    }
}

#[cfg(target_arch = "wasm32")]
impl KeyValue for LocalStorage {
    fn get(&self, key: &str) -> Result<Option<String>, String> {
        Self::storage()?.get_item(key).map_err(|err| format!("{err:?}"))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        Self::storage()?.set_item(key, value).map_err(|err| format!("{err:?}"))
    }

    fn remove(&self, key: &str) -> Result<(), String> {
        Self::storage()?.remove_item(key).map_err(|err| format!("{err:?}"))
    }

    fn keys(&self, prefix: &str) -> Result<Vec<String>, String> {
        let storage = Self::storage()?;
        let len = storage.length().map_err(|err| format!("{err:?}"))?;
        let mut keys = Vec::new();
        for n in 0..len {
            if let Some(key) = storage.key(n).map_err(|err| format!("{err:?}"))?
                && key.starts_with(prefix)
            {
                keys.push(key);
            }
        }
        Ok(keys)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use serde::{Deserialize, Serialize};

    use super::*;

    /// A `KeyValue` in memory.
    #[derive(Default)]
    pub(crate) struct MemoryKv {
        pub(crate) map: RefCell<HashMap<String, String>>,
        pub(crate) fail_writes: bool,
    }

    impl KeyValue for MemoryKv {
        fn get(&self, key: &str) -> Result<Option<String>, String> {
            Ok(self.map.borrow().get(key).cloned())
        }

        fn set(&self, key: &str, value: &str) -> Result<(), String> {
            if self.fail_writes {
                return Err("quota exceeded".into());
            }
            self.map.borrow_mut().insert(key.into(), value.into());
            Ok(())
        }

        fn remove(&self, key: &str) -> Result<(), String> {
            self.map.borrow_mut().remove(key);
            Ok(())
        }

        fn keys(&self, prefix: &str) -> Result<Vec<String>, String> {
            Ok(self.map.borrow().keys().filter(|key| key.starts_with(prefix)).cloned().collect())
        }
    }

    #[derive(Serialize, Deserialize, Debug, PartialEq)]
    struct Example {
        version: u32,
        value: i32,
    }

    impl Default for Example {
        fn default() -> Self {
            Self { version: 2, value: 7 }
        }
    }

    impl SaveFile for Example {
        const FILE_NAME: &'static str = "example.ron";
        const VERSION: u32 = 2;

        fn version(&self) -> u32 {
            self.version
        }
    }

    #[test]
    fn a_missing_key_means_defaults_and_no_backup() {
        let kv = MemoryKv::default();
        assert_eq!(load::<Example>(&kv, "zombies"), Example::default());
        assert!(kv.map.borrow().is_empty());
    }

    #[test]
    fn a_stored_value_loads_back_unchanged() {
        let kv = MemoryKv::default();
        let saved = Example { version: 2, value: -42 };
        store(&kv, "zombies", &saved).unwrap();
        assert!(kv.map.borrow().contains_key("zombies/example.ron"));
        assert_eq!(load::<Example>(&kv, "zombies"), saved);
    }

    #[test]
    fn a_corrupt_value_means_defaults_and_is_kept_as_bak() {
        let kv = MemoryKv::default();
        kv.set("zombies/example.ron", "(version: 2, value: oops").unwrap();
        assert_eq!(load::<Example>(&kv, "zombies"), Example::default());
        let map = kv.map.borrow();
        assert!(!map.contains_key("zombies/example.ron"));
        assert_eq!(map["zombies/example.ron.bak"], "(version: 2, value: oops");
    }

    #[test]
    fn an_unknown_version_is_corrupt() {
        let kv = MemoryKv::default();
        kv.set("zombies/example.ron", "(version: 99, value: 1)").unwrap();
        assert_eq!(load::<Example>(&kv, "zombies"), Example::default());
        assert!(kv.map.borrow().contains_key("zombies/example.ron.bak"));
    }

    #[test]
    fn a_failed_write_is_an_error() {
        let kv = MemoryKv { fail_writes: true, ..Default::default() };
        assert!(store(&kv, "zombies", &Example::default()).is_err());
    }
}

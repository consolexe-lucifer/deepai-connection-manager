//! On-disk state in %LOCALAPPDATA%\DeepAI Connection Manager.
//!
//! settings.json is plain configuration (no secrets). secrets.bin is a single
//! DPAPI-protected JSON map profile-id -> password, readable only by the same
//! Windows user on this machine.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::Profile;
use crate::secure;
use crate::util::now_unix;

const APP_DIR: &str = "DeepAI Connection Manager";
const SECRET_ENTROPY: &[u8] = b"DeepAI Connection Manager / credentials / v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "Системная",
            ThemeMode::Light => "Светлая",
            ThemeMode::Dark => "Тёмная",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub deepai_path: Option<String>,
    #[serde(default)]
    pub active_profile: Option<String>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub window_hint_shown: bool,
}

fn default_version() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            theme: ThemeMode::System,
            minimize_to_tray: true,
            autostart: false,
            deepai_path: None,
            active_profile: None,
            profiles: Vec::new(),
            window_hint_shown: false,
        }
    }
}

impl Settings {
    pub fn active(&self) -> Option<&Profile> {
        let id = self.active_profile.as_deref()?;
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn active_index(&self) -> Option<usize> {
        let id = self.active_profile.as_deref()?;
        self.profiles.iter().position(|p| p.id == id)
    }

    pub fn ensure_active(&mut self) {
        let valid = self
            .active_profile
            .as_deref()
            .map(|id| self.profiles.iter().any(|p| p.id == id))
            .unwrap_or(false);
        if !valid {
            self.active_profile = self.profiles.first().map(|p| p.id.clone());
        }
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_DIR)
}

pub fn ensure_data_dir() -> Result<PathBuf, String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку данных: {e}"))?;
    Ok(dir)
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn secrets_path() -> PathBuf {
    data_dir().join("secrets.bin")
}

pub fn log_path() -> PathBuf {
    data_dir().join("manager.log")
}

fn write_atomic(path: &PathBuf, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("Не удалось записать файл настроек: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("Не удалось заменить файл настроек: {e}"))?;
    Ok(())
}

/// Loads settings. Returns a warning when the file was corrupt and had to be
/// set aside; the caller writes it into the diagnostic log.
pub fn load_settings() -> (Settings, Option<String>) {
    let path = settings_path();
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return (Settings::default(), None)
        }
        Err(err) => {
            return (
                Settings::default(),
                Some(format!("Не удалось прочитать настройки: {err}")),
            )
        }
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(mut settings) => {
            settings.ensure_active();
            (settings, None)
        }
        Err(err) => {
            let backup = data_dir().join(format!("settings.corrupt-{}.json", now_unix()));
            let _ = fs::rename(&path, &backup);
            (
                Settings::default(),
                Some(format!(
                    "Файл настроек повреждён ({err}). Он сохранён как {}.",
                    backup.display()
                )),
            )
        }
    }
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    ensure_data_dir()?;
    let json = serde_json::to_vec_pretty(settings)
        .map_err(|e| format!("Не удалось сериализовать настройки: {e}"))?;
    write_atomic(&settings_path(), &json)
}

pub struct SecretStore {
    map: BTreeMap<String, String>,
}

impl SecretStore {
    pub fn load() -> (Self, Option<String>) {
        let path = secrets_path();
        let blob = match fs::read(&path) {
            Ok(data) => data,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return (
                    Self {
                        map: BTreeMap::new(),
                    },
                    None,
                )
            }
            Err(err) => {
                return (
                    Self {
                        map: BTreeMap::new(),
                    },
                    Some(format!("Не удалось прочитать файл учётных данных: {err}")),
                )
            }
        };
        let plain = match secure::unprotect(&blob, SECRET_ENTROPY) {
            Ok(data) => data,
            Err(err) => {
                return (
                    Self {
                        map: BTreeMap::new(),
                    },
                    Some(format!("Хранилище учётных данных недоступно: {err}")),
                )
            }
        };
        match serde_json::from_slice::<BTreeMap<String, String>>(&plain) {
            Ok(map) => (Self { map }, None),
            Err(_) => (
                Self {
                    map: BTreeMap::new(),
                },
                Some("Файл учётных данных повреждён. Пароли потребуется ввести заново.".into()),
            ),
        }
    }

    pub fn get(&self, id: &str) -> Option<&str> {
        self.map.get(id).map(|s| s.as_str())
    }

    pub fn set(&mut self, id: &str, password: &str) {
        self.map.insert(id.to_string(), password.to_string());
    }

    pub fn remove(&mut self, id: &str) {
        self.map.remove(id);
    }

    pub fn save(&self) -> Result<(), String> {
        ensure_data_dir()?;
        let json = serde_json::to_vec(&self.map)
            .map_err(|e| format!("Не удалось сериализовать учётные данные: {e}"))?;
        let protected = secure::protect(&json, SECRET_ENTROPY)?;
        write_atomic(&secrets_path(), &protected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_have_safe_values() {
        let settings = Settings::default();
        assert_eq!(settings.version, 1);
        assert!(settings.minimize_to_tray);
        assert!(!settings.autostart);
        assert!(settings.active_profile.is_none());
    }

    #[test]
    fn active_profile_selection() {
        let mut settings = Settings::default();
        settings.profiles.push(Profile {
            id: "a".into(),
            name: "A".into(),
            protocol: Default::default(),
            host: "h".into(),
            port: 1,
            username: String::new(),
            last_check: None,
        });
        settings.ensure_active();
        assert_eq!(settings.active_profile.as_deref(), Some("a"));
        settings.active_profile = Some("missing".into());
        settings.ensure_active();
        assert_eq!(settings.active_profile.as_deref(), Some("a"));
    }
}

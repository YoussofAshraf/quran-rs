//! Where things are kept: `config.json` (preferences) in the platform config
//! directory and `state.json` (position, progress, reminders) in the data
//! directory. Both are written atomically: a temporary file, then a rename.
//!
//! | | Linux | macOS | Windows |
//! | --- | --- | --- | --- |
//! | config | `~/.config/quran` | `~/Library/Application Support/io.github.youssofashraf.quran` | `%APPDATA%\youssofashraf\quran\config` |
//! | data | `~/.local/share/quran` | same as config | `%APPDATA%\youssofashraf\quran\data` |

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::i18n::Lang;
use crate::model::{State, adopt_state};

/// Files bigger than this are not ours: ignored rather than parsed.
const MAX_FILE: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LangChoice {
    #[default]
    Auto,
    En,
    Ar,
}

impl LangChoice {
    pub fn resolve(self) -> Lang {
        match self {
            LangChoice::Auto => Lang::from_system(),
            LangChoice::En => Lang::En,
            LangChoice::Ar => Lang::Ar,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    Auto,
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum QuranFont {
    /// Amiri Quran, bundled.
    #[default]
    #[serde(rename = "amiri")]
    Amiri,
    /// Noto Naskh Arabic, bundled.
    #[serde(rename = "naskh")]
    Naskh,
}

/// Preferences, as `config.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub language: LangChoice,
    pub theme: ThemeChoice,
    pub quran_font: QuranFont,
    /// 0–1.
    pub volume: f32,
    /// Closing the reader keeps the app (and the recitation) running in the
    /// tray, when there is one.
    pub close_to_tray: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            language: LangChoice::Auto,
            theme: ThemeChoice::Auto,
            quran_font: QuranFont::Amiri,
            volume: 1.0,
            close_to_tray: true,
        }
    }
}

impl Config {
    /// Validates a parsed config; anything off falls back to its default.
    pub fn adopt(v: &Value) -> Config {
        let d = Config::default();
        let get = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
        Config {
            language: serde_json::from_value(get("language")).unwrap_or(d.language),
            theme: serde_json::from_value(get("theme")).unwrap_or(d.theme),
            quran_font: serde_json::from_value(get("quranFont")).unwrap_or(d.quran_font),
            volume: get("volume")
                .as_f64()
                .filter(|f| (0.0..=1.0).contains(f))
                .map_or(d.volume, |f| f as f32),
            close_to_tray: get("closeToTray").as_bool().unwrap_or(d.close_to_tray),
        }
    }
}

/// The app's directories.
#[derive(Debug, Clone)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
}

impl Paths {
    pub fn system() -> Option<Paths> {
        let p = ProjectDirs::from("io.github", "youssofashraf", "quran")?;
        Some(Paths {
            config: p.config_dir().to_path_buf(),
            data: p.data_dir().to_path_buf(),
        })
    }

    pub fn config_file(&self) -> PathBuf {
        self.config.join("config.json")
    }

    pub fn state_file(&self) -> PathBuf {
        self.data.join("state.json")
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Writes `bytes` to `path` through a temporary file in the same directory.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| std::io::Error::other("no parent directory"))?;
    fs::create_dir_all(dir)?;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// Quran for Omarchy's state file, read once (never written) when this app
/// has no state of its own yet, so position and progress carry over.
fn omarchy_state() -> Option<Value> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let home = directories::BaseDirs::new()?.home_dir().to_path_buf();
    read_json(&home.join(".local/state/omarchy/quran.json"))
}

pub fn load_config(paths: &Paths) -> Config {
    read_json(&paths.config_file())
        .map(|v| Config::adopt(&v))
        .unwrap_or_default()
}

/// The saved state, or the plugin's, or the defaults. The flag says whether
/// it was imported from the plugin.
pub fn load_state(paths: &Paths) -> (State, bool) {
    if let Some(v) = read_json(&paths.state_file()) {
        return (adopt_state(&v), false);
    }
    match omarchy_state() {
        Some(v) => (adopt_state(&v), true),
        None => (State::default(), false),
    }
}

pub fn save_config(paths: &Paths, c: &Config) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec_pretty(c).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    write_atomic(&paths.config_file(), &bytes)
}

pub fn save_state(paths: &Paths, s: &State) -> std::io::Result<()> {
    let mut v = serde_json::to_value(s).map_err(std::io::Error::other)?;
    v["version"] = Value::from(2);
    let mut bytes = serde_json::to_vec(&v).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    write_atomic(&paths.state_file(), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(name: &str) -> Paths {
        let base = std::env::temp_dir().join(format!("quran-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        Paths {
            config: base.join("config"),
            data: base.join("data"),
        }
    }

    #[test]
    fn config_validates() {
        let c = Config::adopt(
            &serde_json::json!({ "language": "ar", "theme": "purple", "volume": 7, "closeToTray": false }),
        );
        assert_eq!(c.language, LangChoice::Ar);
        assert_eq!(c.theme, ThemeChoice::Auto);
        assert_eq!(c.volume, 1.0);
        assert!(!c.close_to_tray);
    }

    #[test]
    fn state_and_config_round_trip_on_disk() {
        let p = temp_paths("rt");
        let s = State {
            surah: 67,
            ayah: 3,
            ..Default::default()
        };
        save_state(&p, &s).unwrap();
        assert_eq!(load_state(&p).0, s);
        let c = Config {
            language: LangChoice::En,
            volume: 0.5,
            ..Config::default()
        };
        save_config(&p, &c).unwrap();
        assert_eq!(load_config(&p), c);
        assert!(!p.data.join("state.json.tmp").exists());
        let _ = fs::remove_dir_all(p.config.parent().unwrap());
    }
}

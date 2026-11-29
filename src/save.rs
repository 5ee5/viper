//! The best score and settings on disk.
//!
//! The C++ game kept a bare integer in `.highscore` in the current
//! directory. This keeps the same format (a decimal number, now with a
//! newline) but puts it in the user's data directory, writes it atomically
//! and moves a damaged file aside instead of silently losing it.
//!
//! Settings sit next to it in `settings`, one `key=value` a line.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::platform;

const FILE_NAME: &str = "highscore";
const SETTINGS_NAME: &str = "settings";

/// Where the best score lives, or `None` when no data folder is known.
pub fn best_path() -> Option<PathBuf> {
    platform::data_dir().map(|dir| dir.join(FILE_NAME))
}

/// The desktop path with the environment lookup passed in, so it can be
/// tested. See `platform::data_dir_from` for the folders.
pub fn best_path_from(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    platform::data_dir_from(env).map(|dir| dir.join(FILE_NAME))
}

/// Read the best score. A missing file is 0. A file that doesn't hold a
/// number is renamed to `highscore.bad` so the next save doesn't destroy it,
/// and the best starts again at 0.
pub fn load(path: &Path) -> u32 {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return 0,
    };
    match text.trim().parse::<u32>() {
        Ok(score) => score,
        Err(_) => {
            let _ = fs::rename(path, path.with_extension("bad"));
            0
        }
    }
}

/// Write the score atomically.
pub fn save(path: &Path, score: u32) -> io::Result<()> {
    write_atomic(path, &format!("{score}\n"))
}

/// A temporary file next to the real one, then a rename over it, so a
/// crash mid-write can't leave half a file.
fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}

/// Save only when `score` beats what is on disk (strictly, as in the C++).
/// Returns whether it wrote.
pub fn save_if_higher(path: &Path, score: u32) -> io::Result<bool> {
    if score > load(path) {
        save(path, score)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

/// Where the settings live, next to the best score.
pub fn settings_path() -> Option<PathBuf> {
    platform::data_dir().map(|dir| dir.join(SETTINGS_NAME))
}

/// The player's choices. `None` means not chosen yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub reduced_motion: Option<bool>,
}

impl Settings {
    /// Whether motion is reduced: `VIPER_REDUCED_MOTION=1` (its value
    /// passed in as `env`) turns it on, then the saved choice, then the
    /// platform's `default`.
    pub fn reduced_motion(&self, env: Option<&str>, default: bool) -> bool {
        env == Some("1") || self.reduced_motion.unwrap_or(default)
    }
}

/// Read the settings. A missing file is the defaults. Unknown keys and
/// lines that don't parse are skipped, so a damaged line costs only
/// itself.
pub fn load_settings(path: &Path) -> Settings {
    let mut settings = Settings::default();
    let Ok(text) = fs::read_to_string(path) else {
        return settings;
    };
    for line in text.lines() {
        if let Some(("reduced_motion", value)) = line.split_once('=') {
            settings.reduced_motion = match value.trim() {
                "1" => Some(true),
                "0" => Some(false),
                _ => settings.reduced_motion,
            };
        }
    }
    settings
}

/// Write the settings atomically. Unchosen ones are left out.
pub fn save_settings(path: &Path, settings: &Settings) -> io::Result<()> {
    let mut text = String::new();
    if let Some(on) = settings.reduced_motion {
        text.push_str(&format!("reduced_motion={}\n", u8::from(on)));
    }
    write_atomic(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh, empty directory for one test.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("viper-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trips_through_a_new_directory() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("nested/viper/highscore");
        save(&path, 1234).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "1234\n");
        assert_eq!(load(&path), 1234);
        assert!(!path.with_extension("tmp").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_file_is_zero() {
        let dir = temp_dir("missing");
        assert_eq!(load(&dir.join("highscore")), 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_a_cpp_style_file_without_newline() {
        let dir = temp_dir("cpp");
        let path = dir.join("highscore");
        fs::write(&path, "87").unwrap();
        assert_eq!(load(&path), 87);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn damaged_file_is_moved_aside() {
        let dir = temp_dir("damaged");
        let path = dir.join("highscore");
        fs::write(&path, "not a number").unwrap();
        assert_eq!(load(&path), 0);
        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(path.with_extension("bad")).unwrap(),
            "not a number"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn saves_only_a_strictly_higher_score() {
        let dir = temp_dir("higher");
        let path = dir.join("highscore");
        assert!(save_if_higher(&path, 10).unwrap());
        assert!(!save_if_higher(&path, 10).unwrap());
        assert!(!save_if_higher(&path, 3).unwrap());
        assert_eq!(load(&path), 10);
        assert!(save_if_higher(&path, 11).unwrap());
        assert_eq!(load(&path), 11);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn settings_round_trip() {
        let dir = temp_dir("settings");
        let path = dir.join("viper/settings");
        assert_eq!(load_settings(&path), Settings::default());
        for on in [true, false] {
            let settings = Settings {
                reduced_motion: Some(on),
            };
            save_settings(&path, &settings).unwrap();
            assert_eq!(load_settings(&path), settings);
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "reduced_motion=0\n");
        assert!(!path.with_extension("tmp").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unknown_and_damaged_setting_lines_are_skipped() {
        let dir = temp_dir("settings-damaged");
        let path = dir.join("settings");
        fs::write(
            &path,
            "volume=3\nreduced_motion=1\ngarbage\nreduced_motion=maybe\n",
        )
        .unwrap();
        assert_eq!(load_settings(&path).reduced_motion, Some(true));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reduced_motion_prefers_the_env_then_the_saved_choice() {
        let unset = Settings::default();
        let off = Settings {
            reduced_motion: Some(false),
        };
        let on = Settings {
            reduced_motion: Some(true),
        };
        assert!(!unset.reduced_motion(None, false));
        assert!(unset.reduced_motion(None, true));
        assert!(!off.reduced_motion(None, true));
        assert!(on.reduced_motion(None, false));
        assert!(off.reduced_motion(Some("1"), false));
        assert!(!off.reduced_motion(Some("0"), true));
        assert!(!unset.reduced_motion(Some("yes"), false));
    }

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        }
    }

    #[cfg(unix)]
    #[test]
    fn absolute_xdg_data_home_wins() {
        let path = best_path_from(env(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/u")]));
        assert_eq!(path, Some(PathBuf::from("/data/viper/highscore")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn relative_or_empty_xdg_falls_back_to_home() {
        for xdg in ["data", ""] {
            let path = best_path_from(env(&[("XDG_DATA_HOME", xdg), ("HOME", "/home/u")]));
            assert_eq!(
                path,
                Some(PathBuf::from("/home/u/.local/share/viper/highscore"))
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn no_home_means_no_path() {
        assert_eq!(best_path_from(env(&[])), None);
    }
}

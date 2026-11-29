//! The best score on disk.
//!
//! The C++ game kept a bare integer in `.highscore` in the current
//! directory. This keeps the same format (a decimal number, now with a
//! newline) but puts it in the user's data directory, writes it atomically
//! and moves a damaged file aside instead of silently losing it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const APP_DIR: &str = "viper";
const FILE_NAME: &str = "highscore";

/// Where the best score lives, or `None` when no home directory is known.
pub fn best_path() -> Option<PathBuf> {
    best_path_from(|key| std::env::var(key).ok())
}

/// Path logic with the environment lookup passed in, so it can be tested.
///
/// - `$XDG_DATA_HOME/viper/highscore` when that is an absolute path
/// - otherwise `~/Library/Application Support/viper` on macOS,
///   `%APPDATA%\viper` on Windows, `~/.local/share/viper` elsewhere
pub fn best_path_from(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let non_empty = |key: &str| env(key).filter(|v| !v.is_empty());
    let base = if let Some(xdg) = non_empty("XDG_DATA_HOME").filter(|v| Path::new(v).is_absolute())
    {
        PathBuf::from(xdg)
    } else if cfg!(target_os = "windows") {
        PathBuf::from(non_empty("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(non_empty("HOME")?).join("Library/Application Support")
    } else {
        PathBuf::from(non_empty("HOME")?).join(".local/share")
    };
    Some(base.join(APP_DIR).join(FILE_NAME))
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

/// Write the score atomically: a temporary file next to the real one, then
/// a rename over it, so a crash mid-write can't leave half a number.
pub fn save(path: &Path, score: u32) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, format!("{score}\n"))?;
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

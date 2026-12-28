//! Moves one file or folder picked on the map to the recycle bin.

use super::{with_node, ScanState};
use crate::clean::{bin, log_path, record};
use crate::projects::is_protected;
use std::path::Path;
use tauri::{AppHandle, Manager};

/// Why something on the map cannot be moved. The window translates it.
fn refusal(path: &Path, home: Option<&Path>) -> Option<&'static str> {
    let Ok(meta) = path.symlink_metadata() else {
        return Some("changed");
    };
    if meta.is_symlink() {
        return Some("changed");
    }
    let system_name = path.file_name().is_none_or(|name| {
        let name = name.to_string_lossy().to_lowercase();
        // The bin itself, page and hibernation files, restore points.
        name.starts_with('$') || name.ends_with(".sys") || name == "system volume information"
    });
    if system_name || is_protected(path) {
        return Some("protected");
    }
    let home = home?;
    // The profile, its standard folders, and settings of every program.
    let standard = meta.is_dir() && path.parent() == Some(home);
    let settings = path
        .strip_prefix(home.join("AppData"))
        .is_ok_and(|rest| rest.components().count() < 3);
    if home.starts_with(path) || standard || settings {
        return Some("protected");
    }
    None
}

/// Resolves to `null` on success, otherwise to a reason.
#[tauri::command]
pub async fn remove_node(
    app: AppHandle,
    scan: u64,
    path: Vec<usize>,
) -> Result<Option<&'static str>, String> {
    let log = log_path(&app)?;
    let home = app.path().home_dir().ok();
    let (size, full) = with_node(&app.state::<ScanState>(), scan, &path, |node, full| {
        (node.size, full)
    })?;
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(reason) = refusal(&full, home.as_deref()) {
            return Some(reason);
        }
        match bin::recycle(&full) {
            Ok(()) => {
                record(&log, &full, size);
                None
            }
            Err(e) => {
                eprintln!("could not recycle {}: {e}", full.display());
                Some("failed")
            }
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_system_places_and_whole_profiles() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("users").join("me");
        let dir = |parts: &[&str]| {
            let path = parts.iter().fold(home.clone(), |p, part| p.join(part));
            std::fs::create_dir_all(&path).unwrap();
            path
        };
        let check = |path: &Path| refusal(path, Some(&home));

        assert_eq!(check(&dir(&["Videos", "trip"])), None);
        assert_eq!(check(&dir(&["AppData", "Local", "App", "Cache"])), None);
        for parts in [
            &["Videos"][..],
            &["AppData", "Local"],
            &["AppData", "Local", "App"],
            &["x", "$Recycle.Bin"],
        ] {
            assert_eq!(check(&dir(parts)), Some("protected"), "{parts:?}");
        }
        assert_eq!(check(&home), Some("protected"));
        assert_eq!(check(home.parent().unwrap()), Some("protected"));
        let file = home.join("film.mp4");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(check(&file), None);
        assert_eq!(check(&home.join("gone")), Some("changed"));
        #[cfg(windows)]
        assert_eq!(check(Path::new(r"C:\Windows\System32")), Some("protected"));
    }
}

//! Shared by everything that removes files: the recycle bin and the log of what went there.

pub mod bin;

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

#[derive(Debug, Serialize, Deserialize)]
pub struct Removed {
    pub at: u64,
    pub path: String,
    pub size: u64,
}

pub fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Notes what went to the bin. The files are already there, so a full disk here must not look
/// like a failed removal.
pub fn record(log: &Path, path: &Path, size: u64) {
    let entry = Removed {
        at: millis(SystemTime::now()),
        path: path.to_string_lossy().into(),
        size,
    };
    if let Err(e) = append(log, &entry) {
        eprintln!("could not write {}: {e}", log.display());
    }
}

fn append(log: &Path, entry: &Removed) -> std::io::Result<()> {
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut line = serde_json::to_string(entry)?;
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)?
        .write_all(line.as_bytes())
}

/// Newest first. Damaged lines are left out.
pub fn read_log(log: &Path) -> Vec<Removed> {
    let mut entries: Vec<Removed> = std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    entries.reverse();
    entries
}

pub fn log_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("removed.jsonl"))
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn removed_items(app: AppHandle) -> Result<Vec<Removed>, String> {
    Ok(read_log(&log_path(&app)?))
}

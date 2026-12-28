//! Project clean-up commands.

mod detect;
mod git;
mod rules;

use crate::clean::{bin, log_path, millis, record};
use crate::scan::ScanState;
pub use detect::{is_foreign, is_protected, Rating};
use detect::{Project, Reason};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

/// What the window was last shown. It can only ask to remove these.
#[derive(Default)]
pub struct Listing(Mutex<Shown>);

#[derive(Default)]
struct Shown {
    next_id: u64,
    items: Vec<Listed>,
}

#[derive(Clone)]
struct Listed {
    id: u64,
    project: PathBuf,
    dir: &'static str,
    size: u64,
    rating: Rating,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    name: String,
    path: String,
    changed: Option<u64>,
    uncommitted: Option<bool>,
    items: Vec<ItemView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ItemView {
    id: u64,
    dir: &'static str,
    path: String,
    size: u64,
    command: String,
    rating: Rating,
    reason: Option<Reason>,
}

#[derive(Debug, Serialize)]
pub struct Outcome {
    id: u64,
    /// `None` on success, otherwise a reason the window can translate.
    error: Option<&'static str>,
}

fn publish(listing: &Listing, projects: Vec<Project>) -> Vec<ProjectView> {
    let mut shown = listing.0.lock().unwrap();
    shown.items.clear();
    projects
        .into_iter()
        .map(|p| ProjectView {
            name: p
                .path
                .file_name()
                .unwrap_or(p.path.as_os_str())
                .to_string_lossy()
                .into(),
            path: p.path.to_string_lossy().into(),
            changed: p.changed.map(millis),
            uncommitted: p.uncommitted,
            items: p
                .items
                .into_iter()
                .map(|item| {
                    let id = shown.next_id;
                    shown.next_id += 1;
                    shown.items.push(Listed {
                        id,
                        project: p.path.clone(),
                        dir: item.dir,
                        size: item.size,
                        rating: item.rating,
                    });
                    ItemView {
                        id,
                        dir: item.dir,
                        path: full_path(&p.path, item.dir).to_string_lossy().into(),
                        size: item.size,
                        command: item.command,
                        rating: item.rating,
                        reason: item.reason,
                    }
                })
                .collect(),
        })
        .collect()
}

fn full_path(project: &Path, dir: &str) -> PathBuf {
    project.join(dir.split('/').collect::<PathBuf>())
}

/// Items are handled one by one, so one locked folder does not stop the rest.
fn remove(listing: &Listing, log: &Path, ids: &[u64]) -> Vec<Outcome> {
    ids.iter()
        .map(|&id| {
            let item = {
                let shown = listing.0.lock().unwrap();
                shown.items.iter().find(|i| i.id == id).cloned()
            };
            let error = match item {
                None => Some("changed"),
                Some(item) if item.rating == Rating::Blocked => Some("tracked"),
                Some(item) => remove_one(&item, log).err(),
            };
            if error.is_none() {
                listing.0.lock().unwrap().items.retain(|i| i.id != id);
            }
            Outcome { id, error }
        })
        .collect()
}

fn remove_one(item: &Listed, log: &Path) -> Result<(), &'static str> {
    detect::verify(&item.project, item.dir)?;
    let path = full_path(&item.project, item.dir);
    bin::recycle(&path).map_err(|e| {
        eprintln!("could not recycle {}: {e}", path.display());
        "failed"
    })?;
    record(log, &path, item.size);
    Ok(())
}

#[tauri::command]
pub async fn find_projects(app: AppHandle, scan: u64) -> Result<Vec<ProjectView>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let found = crate::scan::with_node(&app.state::<ScanState>(), scan, &[], |node, root| {
            detect::detect(&root, node)
        })?;
        Ok(publish(&app.state::<Listing>(), found))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn remove_items(app: AppHandle, ids: Vec<u64>) -> Result<Vec<Outcome>, String> {
    let log = log_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || remove(&app.state::<Listing>(), &log, &ids))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn reveal_item(listing: State<Listing>, id: u64) -> Result<(), String> {
    let path = {
        let shown = listing.0.lock().unwrap();
        let item = shown.items.iter().find(|i| i.id == id);
        item.map(|i| full_path(&i.project, i.dir))
    };
    tauri_plugin_opener::reveal_item_in_dir(path.ok_or("unknown item")?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;

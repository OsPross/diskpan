//! Files that are stored more than once.

mod find;

use crate::clean::{bin, log_path, millis, record};
use crate::projects::is_protected;
use crate::scan::ScanState;
use find::{Counters, Group};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{ipc::Channel, AppHandle, Manager, State};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Duplicates {
    running: Mutex<Option<Arc<Counters>>>,
    shown: Mutex<Shown>,
}

/// What the window was last shown. It can only ask to remove these.
#[derive(Default)]
struct Shown {
    next_id: u64,
    groups: Vec<Listed>,
}

#[derive(Clone)]
struct Listed {
    size: u64,
    hash: blake3::Hash,
    files: Vec<(u64, PathBuf)>,
}

#[derive(Clone, Serialize)]
pub struct Progress {
    read: u64,
    total: u64,
}

#[derive(Serialize)]
pub struct GroupView {
    size: u64,
    /// The best one to keep comes first.
    files: Vec<FileView>,
}

#[derive(Serialize)]
struct FileView {
    id: u64,
    path: String,
    modified: u64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Outcome {
    id: u64,
    /// `None` on success, otherwise a reason the window can translate.
    error: Option<&'static str>,
}

/// Clears the running search even if it panics.
struct RunGuard<'a>(&'a Duplicates);

impl Drop for RunGuard<'_> {
    fn drop(&mut self) {
        *self.0.running.lock().unwrap() = None;
    }
}

struct DoneOnDrop<'a>(&'a AtomicBool);

impl Drop for DoneOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

fn publish(state: &Duplicates, groups: Vec<Group>) -> Vec<GroupView> {
    let mut shown = state.shown.lock().unwrap();
    shown.groups.clear();
    groups
        .into_iter()
        .map(|group| {
            let first = shown.next_id;
            shown.next_id += group.files.len() as u64;
            let view = GroupView {
                size: group.size,
                files: (first..)
                    .zip(&group.files)
                    .map(|(id, f)| FileView {
                        id,
                        path: f.path.to_string_lossy().into(),
                        modified: millis(f.modified),
                    })
                    .collect(),
            };
            shown.groups.push(Listed {
                size: group.size,
                hash: group.hash,
                files: (first..)
                    .zip(group.files.into_iter().map(|f| f.path))
                    .collect(),
            });
            view
        })
        .collect()
}

/// Reads every file again, and moves a copy only while an identical one stays behind.
fn remove(state: &Duplicates, log: &Path, ids: &[u64]) -> Vec<Outcome> {
    let ids: HashSet<u64> = ids.iter().copied().collect();
    let groups = state.shown.lock().unwrap().groups.clone();
    let read = |path: &Path| find::hash(path, &Counters::default());
    let mut outcomes = Vec::new();
    for group in groups {
        let (chosen, kept): (Vec<_>, Vec<_>) =
            group.files.iter().partition(|(id, _)| ids.contains(id));
        if chosen.is_empty() {
            continue;
        }
        let keeper = kept
            .into_iter()
            .map(|(_, path)| path)
            .find(|path| read(path) == Some(group.hash));
        for (id, path) in chosen {
            let error = match keeper {
                None => Some("last"),
                Some(_) if is_protected(path) => Some("protected"),
                // The same file under two names would leave nothing behind.
                Some(keeper)
                    if read(path) != Some(group.hash)
                        || same_file::is_same_file(keeper, path).unwrap_or(true) =>
                {
                    Some("changed")
                }
                Some(_) => match bin::recycle(path) {
                    Ok(()) => {
                        record(log, path, group.size);
                        None
                    }
                    Err(e) => {
                        eprintln!("could not recycle {}: {e}", path.display());
                        Some("failed")
                    }
                },
            };
            outcomes.push(Outcome { id: *id, error });
        }
    }
    let gone: HashSet<u64> = outcomes
        .iter()
        .filter(|o| o.error.is_none())
        .map(|o| o.id)
        .collect();
    for group in &mut state.shown.lock().unwrap().groups {
        group.files.retain(|(id, _)| !gone.contains(id));
    }
    outcomes
}

fn search(
    app: &AppHandle,
    scan: u64,
    on_progress: &(dyn Fn(Progress) + Sync),
) -> Result<Option<Vec<GroupView>>, String> {
    let state = app.state::<Duplicates>();
    let counters = Arc::new(Counters::default());
    {
        let mut running = state.running.lock().unwrap();
        if running.is_some() {
            return Err("a search is already running".into());
        }
        *running = Some(counters.clone());
    }
    let _guard = RunGuard(&state);
    let candidates = crate::scan::with_node(&app.state::<ScanState>(), scan, &[], |node, root| {
        find::candidates(&root, node)
    })?;
    let home = app.path().home_dir().ok();
    let done = AtomicBool::new(false);
    let groups = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Relaxed) {
                on_progress(Progress {
                    read: counters.read.load(Relaxed),
                    total: counters.total.load(Relaxed),
                });
                std::thread::sleep(PROGRESS_INTERVAL);
            }
        });
        let _done = DoneOnDrop(&done);
        find::find(candidates, home, &counters)
    })?;
    Ok(groups.map(|groups| publish(&state, groups)))
}

/// Resolves to `null` when the user cancels.
#[tauri::command]
pub async fn find_duplicates(
    app: AppHandle,
    scan: u64,
    on_progress: Channel<Progress>,
) -> Result<Option<Vec<GroupView>>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        search(&app, scan, &|p| {
            // The window may be gone; the result does not depend on it.
            let _ = on_progress.send(p);
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cancel_duplicates(state: State<Duplicates>) {
    if let Some(counters) = &*state.running.lock().unwrap() {
        counters.cancelled.store(true, Relaxed);
    }
}

#[tauri::command]
pub async fn remove_duplicates(app: AppHandle, ids: Vec<u64>) -> Result<Vec<Outcome>, String> {
    let log = log_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || remove(&app.state::<Duplicates>(), &log, &ids))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn reveal_duplicate(state: State<Duplicates>, id: u64) -> Result<(), String> {
    let path = {
        let shown = state.shown.lock().unwrap();
        let mut files = shown.groups.iter().flat_map(|g| &g.files);
        files.find(|(i, _)| *i == id).map(|(_, path)| path.clone())
    };
    tauri_plugin_opener::reveal_item_in_dir(path.ok_or("unknown file")?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;

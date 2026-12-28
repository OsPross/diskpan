//! Scan commands and the result they keep in memory.

pub mod bin;
mod category;
mod search;
mod view;
pub(crate) mod walk;

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{ipc::Channel, AppHandle, Manager, State};
use view::{BigFile, NodeView};
use walk::{Counters, Node};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct ScanState {
    running: Mutex<Option<Arc<Counters>>>,
    result: RwLock<Option<Tree>>,
}

struct Tree {
    /// Ties requests from the window to this result, not to a newer one.
    id: u64,
    root: PathBuf,
    node: Node,
}

#[derive(Clone, Serialize)]
pub struct Progress {
    files: u64,
    bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    id: u64,
    root: String,
    files: u64,
    bytes: u64,
    skipped: u64,
    elapsed_ms: u64,
}

/// Clears the running scan even if the walk panics.
struct RunGuard<'a>(&'a ScanState);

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

fn run(
    state: &ScanState,
    root: PathBuf,
    on_progress: &(dyn Fn(Progress) + Sync),
) -> Result<Option<Summary>, String> {
    if !root.is_absolute() {
        return Err("path must be absolute".into());
    }
    let counters = Arc::new(Counters::default());
    {
        let mut running = state.running.lock().unwrap();
        if running.is_some() {
            return Err("a scan is already running".into());
        }
        *running = Some(counters.clone());
    }
    let _guard = RunGuard(state);

    let started = Instant::now();
    let done = AtomicBool::new(false);
    let node = std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Relaxed) {
                on_progress(Progress {
                    files: counters.files.load(Relaxed),
                    bytes: counters.bytes.load(Relaxed),
                });
                std::thread::sleep(PROGRESS_INTERVAL);
            }
        });
        let _done = DoneOnDrop(&done);
        walk::walk(&root, &counters)
    })?;
    let Some(node) = node else { return Ok(None) };

    let mut result = state.result.write().unwrap();
    let id = result.as_ref().map_or(1, |t| t.id + 1);
    let summary = Summary {
        id,
        root: root.to_string_lossy().into_owned(),
        files: node.files,
        bytes: node.size,
        skipped: counters.skipped.load(Relaxed),
        elapsed_ms: started.elapsed().as_millis() as u64,
    };
    *result = Some(Tree { id, root, node });
    Ok(Some(summary))
}

impl Tree {
    /// Follows child positions from the root.
    fn find(&self, path: &[usize]) -> Option<(&Node, PathBuf)> {
        let mut node = &self.node;
        let mut full = self.root.clone();
        for &index in path {
            node = node.children.get(index)?;
            full.push(Path::new(&*node.name));
        }
        Some((node, full))
    }
}

pub(crate) fn with_node<T>(
    state: &ScanState,
    scan: u64,
    path: &[usize],
    f: impl FnOnce(&Node, PathBuf) -> T,
) -> Result<T, String> {
    let result = state.result.read().unwrap();
    let (node, full) = result
        .as_ref()
        .filter(|tree| tree.id == scan)
        .and_then(|tree| tree.find(path))
        .ok_or("this scan result is no longer available")?;
    Ok(f(node, full))
}

/// Resolves to `null` when the user cancels.
#[tauri::command]
pub async fn start_scan(
    app: AppHandle,
    path: PathBuf,
    on_progress: Channel<Progress>,
) -> Result<Option<Summary>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<ScanState>();
        let summary = run(&state, path, &|p| {
            // The window may be gone; the scan result does not depend on it.
            let _ = on_progress.send(p);
        })?;
        if let Some(summary) = &summary {
            with_node(&state, summary.id, &[], |node, root| {
                crate::history::remember(&app, &root, node)
            })?;
        }
        Ok(summary)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cancel_scan(state: State<ScanState>) {
    if let Some(counters) = &*state.running.lock().unwrap() {
        counters.cancelled.store(true, Relaxed);
    }
}

#[tauri::command(async)]
pub fn get_node(state: State<ScanState>, scan: u64, path: Vec<usize>) -> Result<NodeView, String> {
    with_node(&state, scan, &path, |node, full| {
        NodeView::new(node, full, path.clone())
    })
}

#[tauri::command(async)]
pub fn biggest_files(
    state: State<ScanState>,
    scan: u64,
    path: Vec<usize>,
) -> Result<Vec<BigFile>, String> {
    with_node(&state, scan, &path, |node, _| view::biggest(node, &path))
}

#[tauri::command(async)]
pub fn search_files(
    state: State<ScanState>,
    scan: u64,
    text: String,
) -> Result<search::Hits, String> {
    with_node(&state, scan, &[], |node, _| search::search(node, &text))
}

/// Full path on the disk, for the clipboard.
#[tauri::command(async)]
pub fn full_path(state: State<ScanState>, scan: u64, path: Vec<usize>) -> Result<String, String> {
    with_node(&state, scan, &path, |_, full| full.to_string_lossy().into())
}

#[tauri::command(async)]
pub fn reveal(state: State<ScanState>, scan: u64, path: Vec<usize>) -> Result<(), String> {
    let full = with_node(&state, scan, &path, |_, full| full)?;
    tauri_plugin_opener::reveal_item_in_dir(full).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_result_and_rejects_stale_requests() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("folder").join("data.bin");
        std::fs::create_dir(file.parent().unwrap()).unwrap();
        std::fs::write(&file, vec![1u8; 2 * 1024 * 1024]).unwrap();

        let state = ScanState::default();
        let scan = || run(&state, tmp.path().into(), &|_| {}).unwrap().unwrap();
        let first = scan();
        assert_eq!(first.files, 1);
        let found = with_node(&state, first.id, &[0, 0], |_, full| full).unwrap();
        assert_eq!(found, file);
        assert!(with_node(&state, first.id, &[7], |_, _| ()).is_err());

        let second = scan();
        assert!(with_node(&state, first.id, &[], |_, _| ()).is_err());
        assert!(with_node(&state, second.id, &[], |_, _| ()).is_ok());
    }

    #[test]
    fn failed_scan_does_not_block_the_next_one() {
        let tmp = tempfile::tempdir().unwrap();
        let state = ScanState::default();
        assert!(run(&state, tmp.path().join("nope"), &|_| {}).is_err());
        assert!(run(&state, "relative".into(), &|_| {}).is_err());
        assert!(run(&state, tmp.path().into(), &|_| {}).is_ok());
    }
}

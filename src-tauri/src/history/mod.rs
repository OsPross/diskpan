//! Keeps folder sizes of past scans on this computer, to show what grew.

mod compare;

use crate::clean::millis;
use crate::scan::walk::{Kind, Node};
use compare::{Comparison, Folder};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tauri::{AppHandle, Manager};

/// Smaller entries only count towards their folder. Keeps a scan of a full drive small.
const MIN_FOLDER: u64 = 2 * 1024 * 1024;
const MIN_FILE: u64 = 10 * 1024 * 1024;
const MAX_PER_ROOT: usize = 20;
const DAY: u64 = 86_400_000;

/// First line of a saved scan. The second line holds the entries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    /// Time in milliseconds, also the file name.
    at: u64,
    root: String,
    size: u64,
}

/// Depth, name, size and whether it is a folder; parents come before their contents.
type Entry = (usize, String, u64, bool);

fn flatten(node: &Node, depth: usize, out: &mut Vec<Entry>) {
    for child in &node.children {
        let dir = child.kind == Kind::Dir;
        let min = if dir { MIN_FOLDER } else { MIN_FILE };
        if child.kind == Kind::SmallFiles || child.size < min {
            continue;
        }
        let name = child.name.to_string_lossy().into_owned();
        out.push((depth, name, child.size, dir));
        flatten(child, depth + 1, out);
    }
}

fn file(dir: &Path, at: u64) -> PathBuf {
    dir.join(format!("{at}.json"))
}

fn save(dir: &Path, root: &Path, node: &Node, at: u64) -> io::Result<()> {
    let header = Header {
        at,
        root: root.to_string_lossy().into(),
        size: node.size,
    };
    let mut entries = Vec::new();
    flatten(node, 0, &mut entries);
    let text = format!(
        "{}\n{}\n",
        serde_json::to_string(&header)?,
        serde_json::to_string(&entries)?
    );
    fs::create_dir_all(dir)?;
    // A crash while writing must not leave a half-saved scan.
    let partial = dir.join("saving.tmp");
    fs::write(&partial, text)?;
    fs::rename(&partial, file(dir, at))?;
    prune(dir, &header.root)
}

/// Keeps the first and the last scan of a day, and only the newest `MAX_PER_ROOT`.
fn prune(dir: &Path, root: &str) -> io::Result<()> {
    let mut scans: Vec<u64> = list(dir)
        .into_iter()
        .filter(|h| h.root == root)
        .map(|h| h.at)
        .collect();
    if let [new, previous, before, ..] = scans[..] {
        if new / DAY == before / DAY {
            fs::remove_file(file(dir, previous))?;
            scans.remove(1);
        }
    }
    for &at in scans.iter().skip(MAX_PER_ROOT) {
        fs::remove_file(file(dir, at))?;
    }
    Ok(())
}

/// Newest first. Damaged files are left out.
fn list(dir: &Path) -> Vec<Header> {
    let mut scans: Vec<Header> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let mut line = String::new();
            BufReader::new(fs::File::open(entry.path()).ok()?)
                .read_line(&mut line)
                .ok()?;
            let header: Header = serde_json::from_str(&line).ok()?;
            (file(dir, header.at) == entry.path()).then_some(header)
        })
        .collect();
    scans.sort_by_key(|h| std::cmp::Reverse(h.at));
    scans
}

fn load(dir: &Path, at: u64) -> Result<(Header, Folder), String> {
    let text = fs::read_to_string(file(dir, at)).map_err(|e| e.to_string())?;
    let (header, entries) = text.split_once('\n').ok_or("damaged scan")?;
    let header: Header = serde_json::from_str(header).map_err(|e| e.to_string())?;
    let entries: Vec<Entry> = serde_json::from_str(entries).map_err(|e| e.to_string())?;
    let folder = Folder::new(header.size, &entries);
    Ok((header, folder))
}

fn compare(dir: &Path, from: u64, to: u64) -> Result<Comparison, String> {
    let (old, before) = load(dir, from)?;
    let (new, after) = load(dir, to)?;
    if old.root != new.root {
        return Err("scans of different folders".into());
    }
    Ok(Comparison::new(Path::new(&new.root), &before, &after))
}

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_local_data_dir()
        .map(|dir| dir.join("scans"))
        .map_err(|e| e.to_string())
}

/// The scan itself is fine without this, so problems are only logged.
pub fn remember(app: &AppHandle, root: &Path, node: &Node) {
    let saved = folder(app).and_then(|dir| {
        save(&dir, root, node, millis(SystemTime::now())).map_err(|e| e.to_string())
    });
    if let Err(e) = saved {
        eprintln!("could not save the scan: {e}");
    }
}

#[tauri::command(async)]
pub fn list_scans(app: AppHandle) -> Result<Vec<Header>, String> {
    Ok(list(&folder(&app)?))
}

#[tauri::command(async)]
pub fn compare_scans(app: AppHandle, from: u64, to: u64) -> Result<Comparison, String> {
    compare(&folder(&app)?, from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::walk::{walk, Counters};

    const MB: u64 = 1024 * 1024;

    fn grow(path: PathBuf, mb: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![1; (mb * MB) as usize]).unwrap();
    }

    #[test]
    fn saved_scans_show_what_grew() {
        let tmp = tempfile::tempdir().unwrap();
        let (root, scans) = (tmp.path().join("disk"), tmp.path().join("scans"));
        let scan = |at| {
            let node = walk(&root, &Counters::default()).unwrap().unwrap();
            save(&scans, &root, &node, at).unwrap();
        };
        grow(root.join("a/b/log.bin"), 12);
        grow(root.join("same.bin"), 11);
        scan(DAY);
        grow(root.join("a/b/log.bin"), 80);
        scan(3 * DAY);

        let found = list(&scans);
        assert_eq!(
            found.iter().map(|h| h.at).collect::<Vec<_>>(),
            [3 * DAY, DAY]
        );
        let result = compare(&scans, DAY, 3 * DAY).unwrap();
        // On Linux sizes are allocated blocks, and the file system may add a few of its own.
        let grew = |bytes: i64| (bytes - 68 * MB as i64).abs() <= 64 * 1024;
        assert!(grew(result.total), "{}", result.total);
        assert_eq!(result.changes.len(), 1);
        assert_eq!(Path::new(&result.changes[0].path), root.join("a/b/log.bin"));
        assert!(grew(result.changes[0].delta), "{}", result.changes[0].delta);
        assert!(compare(&scans, 5, DAY).is_err());
    }

    #[test]
    fn keeps_first_and_last_of_a_day_and_ignores_damage() {
        let tmp = tempfile::tempdir().unwrap();
        let (root, scans) = (tmp.path().join("disk"), tmp.path().join("scans"));
        fs::create_dir(&root).unwrap();
        let node = walk(&root, &Counters::default()).unwrap().unwrap();
        let times = |root: &Path| -> Vec<u64> {
            let root = root.to_string_lossy();
            list(&scans)
                .iter()
                .filter(|h| h.root == root)
                .map(|h| h.at)
                .collect()
        };
        for at in [DAY, DAY + 1, DAY + 2, DAY + 3, 2 * DAY] {
            save(&scans, &root, &node, at).unwrap();
        }
        assert_eq!(times(&root), [2 * DAY, DAY + 3, DAY]);

        fs::write(scans.join("7.json"), "{\"at\":").unwrap();
        save(&scans, Path::new("/other"), &node, 9).unwrap();
        for day in 3..40 {
            save(&scans, &root, &node, day * DAY).unwrap();
        }
        assert_eq!(times(&root).len(), MAX_PER_ROOT);
        assert_eq!(times(&root)[0], 39 * DAY);
        assert_eq!(times(Path::new("/other")), [9]);
    }
}

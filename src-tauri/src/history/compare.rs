//! Finds the folders and files that explain the difference between two scans.

use super::Entry;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Smaller changes are added to the parent folder.
const MIN_CHANGE: i64 = 50 * 1024 * 1024;
const MAX_CHANGES: usize = 200;

#[derive(Debug, Default)]
pub struct Folder {
    size: u64,
    folders: BTreeMap<String, Folder>,
    files: BTreeMap<String, u64>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Change {
    pub path: String,
    pub delta: i64,
    /// Some of the folder's change is listed separately and not counted here.
    pub rest: bool,
}

impl Change {
    fn new(path: &Path, delta: i64, rest: bool) -> Self {
        Self {
            path: path.to_string_lossy().into(),
            delta,
            rest,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Comparison {
    pub total: i64,
    /// Largest first.
    pub changes: Vec<Change>,
}

impl Folder {
    pub fn new(size: u64, entries: &[Entry]) -> Self {
        let mut position = 0;
        Self::read(size, 0, entries, &mut position)
    }

    fn read(size: u64, depth: usize, entries: &[Entry], position: &mut usize) -> Self {
        let mut folder = Folder {
            size,
            ..Default::default()
        };
        while let Some((_, name, size, dir)) = entries.get(*position).filter(|e| e.0 == depth) {
            *position += 1;
            if *dir {
                let inner = Self::read(*size, depth + 1, entries, position);
                folder.folders.insert(name.clone(), inner);
            } else {
                folder.files.insert(name.clone(), *size);
            }
        }
        folder
    }
}

fn names<'a, T>(a: &'a BTreeMap<String, T>, b: &'a BTreeMap<String, T>) -> BTreeSet<&'a String> {
    a.keys().chain(b.keys()).collect()
}

impl Comparison {
    pub fn new(root: &Path, old: &Folder, new: &Folder) -> Self {
        let mut changes = Vec::new();
        diff(root, Some(old), Some(new), &mut changes);
        changes.sort_by_key(|c| std::cmp::Reverse(c.delta.abs()));
        changes.truncate(MAX_CHANGES);
        Self {
            total: new.size as i64 - old.size as i64,
            changes,
        }
    }
}

/// Returns how much of the folder's change is now listed.
fn diff(path: &Path, old: Option<&Folder>, new: Option<&Folder>, out: &mut Vec<Change>) -> i64 {
    let size = |f: Option<&Folder>| f.map_or(0, |f| f.size as i64);
    let delta = size(new) - size(old);
    let (Some(old), Some(new)) = (old, new) else {
        // A folder that appeared or went away is one change, whatever is inside.
        if delta.abs() < MIN_CHANGE {
            return 0;
        }
        out.push(Change::new(path, delta, false));
        return delta;
    };

    let mut listed = 0;
    let mut any = false;
    for name in names(&old.folders, &new.folders) {
        let (old, new) = (old.folders.get(name), new.folders.get(name));
        let before = out.len();
        listed += diff(&path.join(name), old, new, out);
        any |= out.len() > before;
    }

    let size = |files: &BTreeMap<String, u64>, name| files.get(name).map_or(0, |&s| s as i64);
    let mut files: Vec<(i64, &String)> = names(&old.files, &new.files)
        .into_iter()
        .map(|name| (size(&new.files, name) - size(&old.files, name), name))
        .filter(|(d, _)| d.abs() >= MIN_CHANGE)
        .collect();
    files.sort_by_key(|(d, _)| std::cmp::Reverse(d.abs()));
    for (change, name) in files {
        // Name a file only when it is the main cause; otherwise the folder says more.
        let left = delta - listed;
        if change.signum() == left.signum() && change.abs() * 2 >= left.abs() {
            out.push(Change::new(&path.join(name), change, false));
            listed += change;
            any = true;
        }
    }
    let left = delta - listed;
    if left.abs() >= MIN_CHANGE {
        out.push(Change::new(path, left, any));
        listed += left;
    }
    listed
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: i64 = 1024 * 1024;

    fn folder(entries: &[(usize, &str, i64, bool)]) -> Folder {
        let entries: Vec<Entry> = entries
            .iter()
            .map(|&(depth, name, mb, dir)| (depth, name.to_string(), (mb * MB) as u64, dir))
            .collect();
        let size = entries.iter().filter(|e| e.0 == 0).map(|e| e.2).sum();
        Folder::new(size, &entries)
    }

    fn changes(old: &Folder, new: &Folder) -> Vec<(String, i64, bool)> {
        Comparison::new(Path::new("r"), old, new)
            .changes
            .into_iter()
            .map(|c| (c.path.replace('\\', "/"), c.delta / MB, c.rest))
            .collect()
    }

    fn row(path: &str, delta: i64, rest: bool) -> (String, i64, bool) {
        (path.into(), delta, rest)
    }

    #[test]
    fn names_the_deepest_cause_and_whole_new_folders() {
        let old = folder(&[
            (0, "Users", 500, true),
            (1, "me", 500, true),
            (2, "Mail", 200, true),
            (2, "Old", 300, true),
        ]);
        let new = folder(&[
            (0, "Users", 600, true),
            (1, "me", 600, true),
            (2, "Mail", 600, true),
            (0, "Game", 900, true),
            (1, "data", 800, true),
        ]);
        assert_eq!(
            changes(&old, &new),
            [
                row("r/Game", 900, false),
                row("r/Users/me/Mail", 400, false),
                row("r/Users/me/Old", -300, false),
            ]
        );
    }

    #[test]
    fn small_changes_add_up_in_the_parent() {
        let old = folder(&[
            (0, "logs", 40, true),
            (1, "a", 20, true),
            (1, "b", 20, true),
        ]);
        let new = folder(&[
            (0, "logs", 120, true),
            (1, "a", 60, true),
            (1, "b", 60, true),
        ]);
        assert_eq!(changes(&old, &new), [row("r/logs", 80, false)]);
        assert_eq!(changes(&new, &new), []);
    }

    #[test]
    fn many_files_are_shown_as_their_folder() {
        let old = folder(&[(0, "v", 0, true)]);
        let many = folder(&[
            (0, "v", 300, true),
            (1, "1", 100, false),
            (1, "2", 100, false),
            (1, "3", 100, false),
        ]);
        assert_eq!(changes(&old, &many), [row("r/v", 300, false)]);
        let one = folder(&[(0, "v", 400, true), (1, "film", 300, false)]);
        assert_eq!(
            changes(&old, &one),
            [row("r/v/film", 300, false), row("r/v", 100, true)]
        );
    }
}

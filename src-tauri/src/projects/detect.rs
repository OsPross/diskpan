//! Finds projects in a finished scan.

use super::git;
use super::rules::{Match, Rule, RULES};
use crate::scan::walk::{Kind, Node};
use rayon::prelude::*;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MIN_SIZE: u64 = 1024 * 1024;
/// Enough to date a project without reading huge data folders.
const MAX_DATED_FILES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Rating {
    Safe,
    Check,
    Blocked,
}

/// Why an item is not rated safe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    /// No lock file: reinstalling may bring other versions.
    Unpinned,
    /// Finished builds, such as a signed APK, may be inside.
    Outputs,
    /// Git tracks files in it.
    Tracked,
    /// Git could not be asked.
    GitUnknown,
}

#[derive(Clone, Debug)]
pub struct Found {
    pub dir: &'static str,
    pub size: u64,
    pub command: String,
    pub rating: Rating,
    pub reason: Option<Reason>,
}

#[derive(Debug)]
pub struct Project {
    pub path: PathBuf,
    pub changed: Option<SystemTime>,
    pub uncommitted: Option<bool>,
    pub items: Vec<Found>,
}

/// Folders of the system and installed programs. Nothing in them is ever offered or removed.
pub fn is_protected(path: &Path) -> bool {
    #[cfg(windows)]
    let roots = [
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramW6432",
        "ProgramData",
    ]
    .into_iter()
    .filter_map(std::env::var_os)
    .map(PathBuf::from);
    #[cfg(not(windows))]
    let roots = [
        "/usr", "/opt", "/etc", "/var", "/lib", "/lib64", "/bin", "/sbin", "/snap", "/nix", "/boot",
    ]
    .into_iter()
    .map(PathBuf::from);
    let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let path = lower(path);
    let mut roots = roots;
    path.parent().is_none() || roots.any(|r| path.starts_with(lower(&r)))
}

/// Folders whose contents belong to a program rather than to someone's project.
pub fn is_foreign(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with(['.', '$'])
        || [
            "node_modules",
            "AppData",
            "steamapps",
            "site-packages",
            "System Volume Information",
        ]
        .iter()
        .any(|n| n.eq_ignore_ascii_case(&name))
}

fn child<'a>(node: &'a Node, dir: &str) -> Option<&'a Node> {
    dir.split('/').try_fold(node, |node, part| {
        node.children
            .iter()
            .find(|c| c.kind == Kind::Dir && *c.name == *OsStr::new(part))
    })
}

struct Candidate {
    path: PathBuf,
    items: Vec<(&'static str, u64, Match)>,
}

fn collect(node: &Node, path: &Path, out: &mut Vec<Candidate>) {
    if is_protected(path) && path.parent().is_some() {
        return;
    }
    let mut items: Vec<(&'static str, u64, Match)> = Vec::new();
    for rule in RULES.iter() {
        for dir in &rule.dirs {
            let Some(found) = child(node, dir).filter(|c| c.size >= MIN_SIZE) else {
                continue;
            };
            if items.iter().any(|(d, ..)| d == dir) {
                continue;
            }
            if let Some(m) = rule.check(path, dir) {
                items.push((dir, found.size, m));
            }
        }
    }
    for c in node.children.iter().filter(|c| c.kind == Kind::Dir) {
        let taken = items.iter().any(|(d, ..)| *c.name == *OsStr::new(d));
        if !taken && !is_foreign(&c.name) {
            collect(c, &path.join(&*c.name), out);
        }
    }
    if !items.is_empty() {
        items.sort_by_key(|(_, size, _)| std::cmp::Reverse(*size));
        out.push(Candidate {
            path: path.to_path_buf(),
            items,
        });
    }
}

/// Rates one folder. Also used right before removal.
pub fn rate(project: &Path, dir: &str, m: &Match) -> (Rating, Option<Reason>) {
    match git::tracks(project, dir) {
        Some(true) => (Rating::Blocked, Some(Reason::Tracked)),
        None => (Rating::Check, Some(Reason::GitUnknown)),
        Some(false) if m.outputs => (Rating::Check, Some(Reason::Outputs)),
        Some(false) if !m.exact => (Rating::Check, Some(Reason::Unpinned)),
        Some(false) => (Rating::Safe, None),
    }
}

/// Newest change in the project's own files.
fn last_change(project: &Path) -> Option<SystemTime> {
    let generated = |name: &OsStr| {
        let name = name.to_string_lossy();
        [".git", "dist", "out", ".next", ".angular"].contains(&&*name)
            || RULES.iter().any(|r| r.dirs.iter().any(|d| *d == name))
    };
    let mut newest = None;
    let mut seen = 0;
    let mut queue = std::collections::VecDeque::from([project.to_path_buf()]);
    while let Some(dir) = queue.pop_front() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if !generated(&entry.file_name()) {
                    queue.push_back(entry.path());
                }
            } else if meta.is_file() {
                newest = newest.max(meta.modified().ok());
                seen += 1;
                if seen >= MAX_DATED_FILES {
                    return newest;
                }
            }
        }
    }
    newest
}

pub fn detect(root: &Path, node: &Node) -> Vec<Project> {
    let mut candidates = Vec::new();
    collect(node, root, &mut candidates);
    let mut projects: Vec<Project> = candidates
        .into_par_iter()
        .map(|c| Project {
            changed: last_change(&c.path),
            uncommitted: git::has_changes(&c.path),
            items: c
                .items
                .into_iter()
                .map(|(dir, size, m)| {
                    let (rating, reason) = rate(&c.path, dir, &m);
                    Found {
                        dir,
                        size,
                        command: m.command,
                        rating,
                        reason,
                    }
                })
                .collect(),
            path: c.path,
        })
        .collect();
    projects.sort_by_key(|p| std::cmp::Reverse(p.items.iter().map(|i| i.size).sum::<u64>()));
    projects
}

/// Re-checks everything on disk. `Err` holds the reason for refusing.
pub fn verify(project: &Path, dir: &str) -> Result<(), &'static str> {
    if is_protected(project) {
        return Err("protected");
    }
    let m = RULES
        .iter()
        .filter(|r: &&Rule| r.dirs.iter().any(|d| d == dir))
        .find_map(|r| r.check(project, dir))
        .ok_or("changed")?;
    match rate(project, dir, &m).0 {
        Rating::Blocked => Err("tracked"),
        _ => Ok(()),
    }
}

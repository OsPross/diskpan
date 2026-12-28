//! Finds what the junk rules describe.

use crate::projects::{is_protected, Rating};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime};

const MIN_SIZE: u64 = 1024 * 1024;

#[derive(Deserialize)]
pub struct RuleFile {
    #[serde(default)]
    pub rule: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: Text,
    pub note: Text,
    pub paths: Vec<String>,
    #[serde(default)]
    pub days: u64,
    pub rating: Rating,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pl: String,
    en: String,
}

pub static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    // Linux gets its own rules in stage 6.
    let text = if cfg!(windows) {
        include_str!("../../rules/junk-windows.toml")
    } else {
        ""
    };
    toml::from_str::<RuleFile>(text)
        .expect("invalid junk rules")
        .rule
});

/// Folders of the current user that rules may start from.
pub struct Bases {
    pub local: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub home: Option<PathBuf>,
}

impl Bases {
    pub fn from_env() -> Self {
        let get = |name| std::env::var_os(name).map(PathBuf::from);
        Self {
            local: get("LOCALAPPDATA"),
            roaming: get("APPDATA"),
            home: get("USERPROFILE"),
        }
    }

    fn get(&self, name: &str) -> Option<&Path> {
        match name {
            "local" => self.local.as_deref(),
            "roaming" => self.roaming.as_deref(),
            "home" => self.home.as_deref(),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Found {
    pub path: PathBuf,
    pub size: u64,
}

/// Also false for links and junctions, which could lead anywhere.
fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// Folders on disk that match a rule path.
fn resolve(bases: &Bases, pattern: &str) -> Vec<PathBuf> {
    let mut parts = pattern.split('/');
    let base = parts.next().and_then(|name| bases.get(name));
    let Some(base) = base.filter(|b| b.is_absolute() && !is_protected(b)) else {
        return Vec::new();
    };
    let mut found = vec![base.to_path_buf()];
    let mut below = false;
    for part in parts {
        below = true;
        found = found
            .into_iter()
            .flat_map(|dir| match part {
                "*" => fs::read_dir(dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .collect(),
                ".." | "." | "" => Vec::new(),
                _ => vec![dir.join(part)],
            })
            .filter(|p| is_real_dir(p))
            .collect();
    }
    // A bare base would offer everything the user has.
    if below {
        found
    } else {
        Vec::new()
    }
}

/// Size and the newest change inside. `None` when a part cannot be read, so its age is unknown.
fn measure(path: &Path, meta: &Metadata) -> Option<(u64, SystemTime)> {
    // Unpacked files keep an old modification date, so the creation date counts too.
    let modified = meta.modified().ok()?;
    let mut newest = meta.created().map_or(modified, |c| c.max(modified));
    if !meta.is_dir() {
        return Some((if meta.is_file() { meta.len() } else { 0 }, newest));
    }
    let mut size = 0;
    for entry in fs::read_dir(path).ok()? {
        let entry = entry.ok()?;
        let (inner, changed) = measure(&entry.path(), &entry.metadata().ok()?)?;
        size += inner;
        newest = newest.max(changed);
    }
    Some((size, newest))
}

impl Rule {
    pub fn find(&self, bases: &Bases, now: SystemTime) -> Vec<Found> {
        let limit = now - Duration::from_secs(self.days * 86400);
        let entries: Vec<fs::DirEntry> = self
            .paths
            .iter()
            .flat_map(|p| resolve(bases, p))
            .filter_map(|dir| fs::read_dir(dir).ok())
            .flat_map(|entries| entries.flatten())
            .collect();
        let mut found: Vec<Found> = entries
            .into_par_iter()
            .filter_map(|entry| {
                let meta = entry.metadata().ok()?;
                if meta.is_symlink() {
                    return None;
                }
                let path = entry.path();
                let (size, newest) = measure(&path, &meta)?;
                (self.days == 0 || newest <= limit).then_some(Found { path, size })
            })
            .collect();
        found.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
        found
    }
}

pub fn find_all<'a>(
    rules: &'a [Rule],
    bases: &Bases,
    now: SystemTime,
) -> Vec<(&'a Rule, Vec<Found>)> {
    rules
        .iter()
        .map(|rule| (rule, rule.find(bases, now)))
        .filter(|(_, found)| found.iter().map(|f| f.size).sum::<u64>() >= MIN_SIZE)
        .collect()
}

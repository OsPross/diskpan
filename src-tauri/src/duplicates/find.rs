//! Finds files with the same contents: same size, then same ends, then the same full hash.

use crate::projects::{is_foreign, is_protected};
use crate::scan::walk::{Kind, Node};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::SystemTime;

/// Compared before reading whole files.
const SAMPLE: u64 = 64 * 1024;
/// More would only slow down hard drives.
const THREADS: usize = 4;

#[derive(Default)]
pub struct Counters {
    pub read: AtomicU64,
    /// Bytes to read; 0 until the candidates are known.
    pub total: AtomicU64,
    pub cancelled: AtomicBool,
}

#[derive(Debug)]
pub struct Copy {
    pub path: PathBuf,
    pub modified: SystemTime,
}

#[derive(Debug)]
pub struct Group {
    pub size: u64,
    pub hash: blake3::Hash,
    /// The best one to keep comes first.
    pub files: Vec<Copy>,
}

/// Files from the scan that share their size with another one. Reads nothing from the disk.
pub fn candidates(root: &Path, node: &Node) -> Vec<(u64, Vec<PathBuf>)> {
    fn visit(node: &Node, path: &Path, out: &mut HashMap<u64, Vec<PathBuf>>) {
        if is_protected(path) && path.parent().is_some() {
            return;
        }
        for child in &node.children {
            match child.kind {
                Kind::Dir if !is_foreign(&child.name) => {
                    visit(child, &path.join(&*child.name), out)
                }
                Kind::File if !is_library(Path::new(&*child.name)) => out
                    .entry(child.size)
                    .or_default()
                    .push(path.join(&*child.name)),
                _ => {}
            }
        }
    }
    let mut sizes = HashMap::new();
    visit(node, root, &mut sizes);
    sizes.into_iter().filter(|(_, f)| f.len() > 1).collect()
}

/// Programs expect these next to them, even when another program has the same one.
fn is_library(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        ["dll", "sys", "ocx", "so"]
            .iter()
            .any(|l| e.eq_ignore_ascii_case(l))
    })
}

/// Tells folders of programs, games and code projects from folders with someone's files.
struct Programs {
    home: Option<PathBuf>,
    known: HashMap<PathBuf, bool>,
}

impl Programs {
    fn owns(&mut self, dir: &Path) -> bool {
        let Some(parent) = dir.parent() else {
            return false;
        };
        // Downloads and similar may hold an installer next to a library.
        if self.home.as_deref() == Some(dir) || self.home.as_deref() == Some(parent) {
            return false;
        }
        if let Some(&known) = self.known.get(dir) {
            return known;
        }
        let owns = has_markers(dir) || self.owns(parent);
        self.known.insert(dir.to_path_buf(), owns);
        owns
    }
}

fn has_markers(dir: &Path) -> bool {
    let (mut program, mut library) = (false, false);
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if [".git", "package.json", "cargo.toml"].contains(&&*name) {
            return true;
        }
        program |= name.ends_with(".exe");
        library |= name.ends_with(".dll");
    }
    program && library
}

fn sample(path: &Path, size: u64) -> io::Result<blake3::Hash> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    io::copy(&mut (&mut file).take(SAMPLE), &mut hasher)?;
    file.seek(SeekFrom::Start(size.saturating_sub(SAMPLE)))?;
    io::copy(&mut file.take(SAMPLE), &mut hasher)?;
    Ok(hasher.finalize())
}

/// Hash of a whole regular file. `None` when it is gone, a link, unreadable, or on cancel.
pub fn hash(path: &Path, counters: &Counters) -> Option<blake3::Hash> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        if counters.cancelled.load(Relaxed) {
            return None;
        }
        let count = file.read(&mut buffer).ok()?;
        if count == 0 {
            return Some(hasher.finalize());
        }
        hasher.update(&buffer[..count]);
        counters.read.fetch_add(count as u64, Relaxed);
    }
}

type SameSize = (u64, Vec<PathBuf>);

/// Splits groups further by a hash and drops files left without a match.
fn split(
    groups: Vec<SameSize>,
    hash: impl Fn(&Path, u64) -> Option<blake3::Hash> + Sync,
) -> Vec<(u64, blake3::Hash, Vec<PathBuf>)> {
    let hashed: Vec<_> = groups
        .into_iter()
        .flat_map(|(size, files)| files.into_iter().map(move |f| (size, f)))
        .collect::<Vec<_>>()
        .into_par_iter()
        .filter_map(|(size, path)| hash(&path, size).map(|h| ((size, h), path)))
        .collect();
    let mut same: HashMap<_, Vec<PathBuf>> = HashMap::new();
    for (key, path) in hashed {
        same.entry(key).or_default().push(path);
    }
    same.into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|((size, hash), files)| (size, hash, files))
        .collect()
}

/// Several names of one file on disk take its space once, so only one of them counts.
fn distinct(files: Vec<PathBuf>) -> Vec<Copy> {
    let mut seen = HashSet::new();
    files
        .into_iter()
        .filter_map(|path| {
            let handle = same_file::Handle::from_path(&path).ok()?;
            let modified = fs::metadata(&path).ok()?.modified().ok()?;
            seen.insert(handle).then_some(Copy { path, modified })
        })
        .collect()
}

fn looks_like_copy(path: &Path) -> bool {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = name.to_lowercase();
    let numbered = name
        .strip_suffix(')')
        .and_then(|n| n.rsplit_once('('))
        .is_some_and(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    numbered
        || [" - kopia", " - copy", "copy of ", "kopia "]
            .iter()
            .any(|c| name.contains(c))
}

fn in_downloads(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().eq_ignore_ascii_case("downloads"))
}

/// Returns `None` when cancelled. Largest saving first.
pub fn find(
    candidates: Vec<SameSize>,
    home: Option<PathBuf>,
    counters: &Counters,
) -> Result<Option<Vec<Group>>, String> {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(THREADS)
        .build()
        .map_err(|e| e.to_string())?;
    let mut programs = Programs {
        home,
        known: HashMap::new(),
    };
    let own: Vec<SameSize> = candidates
        .into_iter()
        .map(|(size, mut files)| {
            files.retain(|f| f.parent().is_some_and(|dir| !programs.owns(dir)));
            (size, files)
        })
        .filter(|(_, files)| files.len() > 1)
        .collect();

    let groups = pool.install(|| {
        let stop = || counters.cancelled.load(Relaxed);
        let similar: Vec<SameSize> = split(own, |path, size| {
            (!stop()).then(|| sample(path, size).ok())?
        })
        .into_iter()
        .map(|(size, _, files)| (size, files))
        .collect();
        let total = similar.iter().map(|(s, f)| s * f.len() as u64).sum();
        counters.total.store(total, Relaxed);
        split(similar, |path, _| hash(path, counters))
    });
    if counters.cancelled.load(Relaxed) {
        return Ok(None);
    }
    let mut groups: Vec<Group> = groups
        .into_iter()
        .map(|(size, hash, files)| {
            let mut files = distinct(files);
            files.sort_by_cached_key(|f| {
                (
                    looks_like_copy(&f.path),
                    in_downloads(&f.path),
                    f.modified,
                    f.path.clone(),
                )
            });
            Group { size, hash, files }
        })
        .filter(|g| g.files.len() > 1)
        .collect();
    groups.sort_by_cached_key(|g| {
        let saving = g.size * (g.files.len() as u64 - 1);
        (std::cmp::Reverse(saving), g.files[0].path.clone())
    });
    Ok(Some(groups))
}

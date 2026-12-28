//! Parallel directory walk that builds a size tree in memory.

use rayon::prelude::*;
use std::ffi::{OsStr, OsString};
use std::fs::{self, Metadata};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Files below this size are summed into one entry per folder to save memory.
const SMALL_FILE: u64 = 1024 * 1024;
/// Guards the stack against absurdly deep folders.
const MAX_DEPTH: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dir,
    File,
    /// All files of one folder below `SMALL_FILE`.
    SmallFiles,
}

#[derive(Debug)]
pub struct Node {
    pub name: Box<OsStr>,
    pub kind: Kind,
    pub size: u64,
    pub files: u64,
    /// Largest first.
    pub children: Box<[Node]>,
}

#[derive(Default)]
pub struct Counters {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    /// Entries that could not be read.
    pub skipped: AtomicU64,
    pub cancelled: AtomicBool,
}

struct Walk<'a> {
    counters: &'a Counters,
    disk: DiskRules,
}

/// Returns `None` when the walk was cancelled.
pub fn walk(root: &Path, counters: &Counters) -> Result<Option<Node>, String> {
    // Fail loudly on the root; unreadable folders below it are only counted.
    fs::read_dir(root).map_err(|e| e.to_string())?;
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(32 * 1024 * 1024)
        .build()
        .map_err(|e| e.to_string())?;
    let walk = Walk {
        counters,
        disk: DiskRules::new(root).map_err(|e| e.to_string())?,
    };
    let node = pool.install(|| walk.dir(root, root.as_os_str().to_owned(), 0));
    Ok((!counters.cancelled.load(Relaxed)).then_some(node))
}

impl Walk<'_> {
    fn dir(&self, path: &Path, name: OsString, depth: usize) -> Node {
        let mut dirs: Vec<OsString> = Vec::new();
        let mut children: Vec<Node> = Vec::new();
        let mut small = (0u64, 0u64);

        match fs::read_dir(path) {
            Ok(entries) if depth < MAX_DEPTH => {
                for entry in entries {
                    if self.counters.cancelled.load(Relaxed) {
                        break;
                    }
                    let Some((entry, kind)) = entry
                        .ok()
                        .and_then(|e| e.file_type().ok().map(|kind| (e, kind)))
                    else {
                        self.skip();
                        continue;
                    };
                    // Covers junctions too: following links could loop or count data twice.
                    if kind.is_symlink() {
                        continue;
                    }
                    if kind.is_dir() {
                        if self.disk.should_enter(&entry) {
                            dirs.push(entry.file_name());
                        }
                        continue;
                    }
                    let Ok(meta) = entry.metadata() else {
                        self.skip();
                        continue;
                    };
                    let size = self.disk.size(&meta);
                    self.counters.files.fetch_add(1, Relaxed);
                    self.counters.bytes.fetch_add(size, Relaxed);
                    if size < SMALL_FILE {
                        small.0 += size;
                        small.1 += 1;
                    } else {
                        children.push(Node {
                            name: entry.file_name().into(),
                            kind: Kind::File,
                            size,
                            files: 1,
                            children: Box::default(),
                        });
                    }
                }
            }
            _ => self.skip(),
        }

        children.par_extend(dirs.into_par_iter().map(|name| {
            let path = path.join(&name);
            self.dir(&path, name, depth + 1)
        }));
        if small.1 > 0 {
            children.push(Node {
                name: Box::default(),
                kind: Kind::SmallFiles,
                size: small.0,
                files: small.1,
                children: Box::default(),
            });
        }
        children.sort_unstable_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));

        Node {
            name: name.into(),
            kind: Kind::Dir,
            size: children.iter().map(|c| c.size).sum(),
            files: children.iter().map(|c| c.files).sum(),
            children: children.into(),
        }
    }

    fn skip(&self) {
        self.counters.skipped.fetch_add(1, Relaxed);
    }
}

#[cfg(windows)]
struct DiskRules;

#[cfg(windows)]
impl DiskRules {
    fn new(_root: &Path) -> std::io::Result<Self> {
        Ok(Self)
    }

    fn should_enter(&self, _dir: &fs::DirEntry) -> bool {
        true
    }

    /// Cloud files that are not downloaded (OneDrive and similar) use no disk space.
    fn size(&self, meta: &Metadata) -> u64 {
        use std::os::windows::fs::MetadataExt;
        const OFFLINE: u32 = 0x1000;
        const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
        if meta.file_attributes() & (OFFLINE | RECALL_ON_DATA_ACCESS) != 0 {
            0
        } else {
            meta.len()
        }
    }
}

#[cfg(unix)]
struct DiskRules {
    device: u64,
    hard_links: std::sync::Mutex<std::collections::HashSet<u64>>,
}

#[cfg(unix)]
impl DiskRules {
    fn new(root: &Path) -> std::io::Result<Self> {
        use std::os::unix::fs::MetadataExt;
        Ok(Self {
            device: fs::metadata(root)?.dev(),
            hard_links: Default::default(),
        })
    }

    /// Stays on one file system, which also leaves out /proc and network mounts.
    fn should_enter(&self, dir: &fs::DirEntry) -> bool {
        use std::os::unix::fs::MetadataExt;
        dir.metadata().is_ok_and(|m| m.dev() == self.device)
    }

    /// Allocated blocks, counting a file with several names once.
    fn size(&self, meta: &Metadata) -> u64 {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() > 1 && !self.hard_links.lock().unwrap().insert(meta.ino()) {
            return 0;
        }
        meta.blocks() * 512
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: usize = 1024 * 1024;

    fn write(path: &Path, size: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![1u8; size]).unwrap();
    }

    fn child<'a>(node: &'a Node, name: &str) -> &'a Node {
        node.children
            .iter()
            .find(|c| &*c.name == OsStr::new(name))
            .unwrap()
    }

    #[test]
    fn sums_folders_and_groups_small_files() {
        let tmp = tempfile::tempdir().unwrap();
        write(&tmp.path().join("big/movie.bin"), 3 * MB);
        write(&tmp.path().join("big/deep/er/data.bin"), 2 * MB);
        write(&tmp.path().join("small/a.txt"), 8192);
        write(&tmp.path().join("small/b.txt"), 4096);

        let counters = Counters::default();
        let root = walk(tmp.path(), &counters).unwrap().unwrap();

        assert_eq!(root.size, (5 * MB + 12288) as u64);
        assert_eq!(root.files, 4);
        assert_eq!(counters.bytes.load(Relaxed), root.size);
        assert_eq!(counters.files.load(Relaxed), 4);
        assert_eq!(counters.skipped.load(Relaxed), 0);
        assert_eq!(&*root.children[0].name, OsStr::new("big"));
        assert_eq!(child(&root, "big").children[0].kind, Kind::File);
        let small = &child(&root, "small").children;
        assert_eq!(small.len(), 1);
        assert_eq!((small[0].kind, small[0].files), (Kind::SmallFiles, 2));
    }

    #[test]
    fn does_not_follow_links() {
        let tmp = tempfile::tempdir().unwrap();
        write(&tmp.path().join("real/data.bin"), 2 * MB);
        let (link, target) = (tmp.path().join("link"), tmp.path().join("real"));
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, &link).unwrap();
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([&link, &target])
            .output()
            .unwrap()
            .status
            .success());

        let root = walk(tmp.path(), &Counters::default()).unwrap().unwrap();
        assert_eq!(root.size, 2 * MB as u64);
        assert_eq!(root.files, 1);
    }

    #[test]
    fn cancelled_walk_returns_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let counters = Counters::default();
        counters.cancelled.store(true, Relaxed);
        assert!(walk(tmp.path(), &counters).unwrap().is_none());
    }

    #[test]
    fn missing_root_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(walk(&tmp.path().join("nope"), &Counters::default()).is_err());
    }
}

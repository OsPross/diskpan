//! Everything here works on made-up projects in temporary folders.

use super::*;
use crate::clean::read_log;
use crate::scan::walk::{walk, Counters};
use std::fs;
use std::process::Command;
use std::time::SystemTime;

const MB: usize = 1024 * 1024;

fn write(path: PathBuf, size: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![b'x'; size]).unwrap();
}

fn find(root: &Path) -> Vec<Project> {
    let node = walk(root, &Counters::default()).unwrap().unwrap();
    detect::detect(root, &node)
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap()
        .status;
    assert!(status.success(), "git {args:?}");
}

fn node_project(dir: &Path, lock: bool) {
    write(dir.join("package.json"), 10);
    write(dir.join("src/index.js"), 10);
    write(dir.join("node_modules/lib/index.js"), 2 * MB);
    if lock {
        write(dir.join("package-lock.json"), 10);
    }
}

#[test]
fn rates_by_lock_file_and_ignores_namesakes() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    node_project(&root.join("locked"), true);
    node_project(&root.join("loose"), false);
    // Same names, but nothing says they can be recreated.
    write(root.join("photos/node_modules/a.jpg"), 2 * MB);
    write(root.join("shooting/target/score.bin"), 2 * MB);
    write(root.join("rusty/Cargo.toml"), 10);
    write(root.join("rusty/target/mine.bin"), 2 * MB);
    write(root.join("server/env/config.bin"), 2 * MB);
    // Belongs to an installed program.
    node_project(&root.join("AppData/Local/App"), true);
    node_project(&root.join(".tool"), true);

    let found = find(root);
    let mut got: Vec<_> = found
        .iter()
        .map(|p| {
            (
                p.path.file_name().unwrap().to_str().unwrap(),
                p.items[0].rating,
                p.items[0].reason,
            )
        })
        .collect();
    got.sort_by_key(|g| g.0);
    assert_eq!(
        got,
        [
            ("locked", Rating::Safe, None),
            ("loose", Rating::Check, Some(Reason::Unpinned)),
        ]
    );
    assert_eq!(found[0].items[0].size, 2 * MB as u64);
}

#[test]
fn offers_only_the_cache_of_next_builds() {
    let tmp = tempfile::tempdir().unwrap();
    write(tmp.path().join("web/package.json"), 10);
    write(tmp.path().join("web/.next/cache/a.bin"), 2 * MB);
    write(
        tmp.path().join("web/.next/standalone/data/users.db"),
        3 * MB,
    );
    let found = find(tmp.path());
    let dirs: Vec<_> = found[0].items.iter().map(|i| i.dir).collect();
    assert_eq!(dirs, [".next/cache"]);
}

#[test]
fn folders_with_finished_builds_need_a_look() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    write(app.join("build.gradle"), 10);
    write(app.join("build/outputs/apk/release/app.apk"), 2 * MB);
    write(app.join(".gradle/cache.bin"), 3 * MB);
    let found = find(tmp.path());
    let got: Vec<_> = found[0]
        .items
        .iter()
        .map(|i| (i.dir, i.rating, i.reason))
        .collect();
    assert_eq!(
        got,
        [
            (".gradle", Rating::Safe, None),
            ("build", Rating::Check, Some(Reason::Outputs)),
        ]
    );
}

#[test]
fn workspace_packages_use_the_lock_file_of_the_repository() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("mono");
    node_project(&repo.join("packages/a"), false);
    write(repo.join("package-lock.json"), 10);
    assert_eq!(find(tmp.path())[0].items[0].rating, Rating::Check);
    git(&repo, &["init", "-q"]);
    assert_eq!(find(tmp.path())[0].items[0].rating, Rating::Safe);
}

#[test]
fn committed_folders_are_blocked() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("vendored");
    node_project(&project, true);
    git(&project, &["init", "-q"]);
    let found = find(tmp.path());
    assert_eq!(found[0].items[0].rating, Rating::Safe);
    assert_eq!(found[0].uncommitted, Some(true));

    // Committed after the list was shown: the check before removal must notice.
    let listing = Listing::default();
    let view = publish(&listing, found);
    git(&project, &["add", "-A"]);
    git(&project, &["commit", "-qm", "all"]);
    let out = remove(&listing, &tmp.path().join("log"), &[view[0].items[0].id]);
    assert_eq!(out[0].error, Some("tracked"));
    assert!(project.join("node_modules/lib/index.js").exists());

    let found = find(tmp.path());
    assert_eq!(found[0].items[0].rating, Rating::Blocked);
    assert_eq!(found[0].uncommitted, Some(false));
}

#[test]
fn dates_a_project_by_its_own_files() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("old");
    node_project(&project, true);
    let old = SystemTime::now() - std::time::Duration::from_secs(200 * 86400);
    for file in ["package.json", "package-lock.json", "src/index.js"] {
        let file = fs::File::options()
            .write(true)
            .open(project.join(file))
            .unwrap();
        file.set_modified(old).unwrap();
    }
    let changed = find(tmp.path())[0].changed.unwrap();
    assert!(changed
        .duration_since(old)
        .map_or(true, |d| d.as_secs() < 5));
}

#[test]
fn refuses_unknown_changed_and_linked_items() {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("app");
    node_project(&project, true);
    let listing = Listing::default();
    let id = publish(&listing, find(tmp.path()))[0].items[0].id;
    let log = tmp.path().join("log");
    assert_eq!(remove(&listing, &log, &[id + 99])[0].error, Some("changed"));

    // The folder is swapped for a link to someone's files after the scan.
    let precious = tmp.path().join("precious");
    fs::rename(project.join("node_modules"), &precious).unwrap();
    let link = project.join("node_modules");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&precious, &link).unwrap();
    #[cfg(windows)]
    assert!(Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([&link, &precious])
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(remove(&listing, &log, &[id])[0].error, Some("changed"));
    assert!(precious.join("lib/index.js").exists());
    assert!(!log.exists());
}

#[test]
fn system_folders_are_protected() {
    #[cfg(windows)]
    let (inside, outside) = (r"C:\WINDOWS\System32\app", r"C:\Users\x\Windows\app");
    #[cfg(not(windows))]
    let (inside, outside) = ("/usr/lib/app", "/home/x/usr/app");
    assert!(detect::is_protected(Path::new(inside)));
    assert!(!detect::is_protected(Path::new(outside)));
}

#[cfg(windows)]
#[test]
#[ignore = "leaves a 2 MB folder in the real recycle bin; run with --include-ignored"]
fn recycles_and_leaves_locked_folders_whole() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let root = PathBuf::from(root.to_str().unwrap().trim_start_matches(r"\\?\"));
    let (free, busy) = (root.join("free"), root.join("busy"));
    node_project(&free, true);
    node_project(&busy, true);
    for i in 0..20 {
        write(busy.join(format!("node_modules/m{i}/index.js")), 100);
    }
    let count = |dir: &Path| walk(dir, &Counters::default()).unwrap().unwrap().files;
    let before = count(&busy.join("node_modules"));

    let listing = Listing::default();
    let ids: Vec<u64> = publish(&listing, find(&root))
        .iter()
        .map(|p| p.items[0].id)
        .collect();
    let log = root.join("data").join("removed.jsonl");
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(busy.join("node_modules/m7/index.js"))
            .unwrap()
    };
    let out = remove(&listing, &log, &ids);
    drop(lock);

    assert!(!free.join("node_modules").exists());
    assert!(free.join("package.json").exists());
    let left = busy.join("node_modules");
    println!(
        "{out:?}; busy before {before}, after {}",
        if left.exists() { count(&left) } else { 0 }
    );
    assert!(left.exists());
    assert_eq!(count(&left), before);
    let entries = read_log(&log);
    assert_eq!(entries.len(), 1);
    assert!(entries[0].path.ends_with(r"free\node_modules"));
}

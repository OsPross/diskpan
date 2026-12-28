//! Everything here works on made-up files in a temporary place.

use super::*;
use crate::scan::walk::{self, walk};
use std::fs;

const MB: usize = 1024 * 1024;

fn write(path: PathBuf, fill: u8, middle: u8) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut data = vec![fill; 2 * MB];
    data[MB] = middle;
    fs::write(&path, data).unwrap();
    path
}

fn find_in(root: &Path, home: Option<&Path>) -> Vec<Group> {
    let node = walk(root, &walk::Counters::default()).unwrap().unwrap();
    let candidates = find::candidates(root, &node);
    find::find(candidates, home.map(Into::into), &Counters::default())
        .unwrap()
        .unwrap()
}

fn names(group: &Group, root: &Path) -> Vec<String> {
    let name = |p: &Path| {
        p.strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    };
    group.files.iter().map(|f| name(&f.path)).collect()
}

#[test]
fn finds_equal_files_and_keeps_the_original_first() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("disk");
    write(root.join("a/film (1).mp4"), 1, 1);
    write(root.join("Downloads/film.mp4"), 1, 1);
    write(root.join("z/film.mp4"), 1, 1);
    // Same size and same ends, different in the middle.
    write(root.join("a/other.mp4"), 1, 2);
    // Second name of the same data: removing it would free nothing.
    fs::hard_link(root.join("z/film.mp4"), root.join("z/link.mp4")).unwrap();

    let found = find_in(&root, None);
    assert_eq!(found.len(), 1);
    let names = names(&found[0], &root);
    assert_eq!(names.len(), 3);
    assert!(names[0].starts_with("z/"));
    assert_eq!(names[1..], ["Downloads/film.mp4", "a/film (1).mp4"]);
}

#[test]
fn leaves_programs_and_projects_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("me");
    for dir in ["app", "repo/assets", "AppData/x", "lib", "Downloads"] {
        write(home.join("stuff").join(dir).join("data.bin"), 1, 1);
    }
    write(home.join("Downloads/data.bin"), 1, 1);
    for file in [
        "stuff/app/run.exe",
        "stuff/app/a.dll",
        "stuff/repo/package.json",
    ] {
        fs::write(home.join(file), "").unwrap();
    }
    // An installer next to a library does not make Downloads a program.
    for file in ["setup.exe", "b.dll"] {
        fs::write(home.join("Downloads").join(file), "").unwrap();
    }
    write(home.join("stuff/lib/one.dll"), 5, 5);
    write(home.join("stuff/lib/two.dll"), 5, 5);

    let found = find_in(tmp.path(), Some(&home));
    assert_eq!(found.len(), 1);
    let mut names = names(&found[0], &home);
    names.sort();
    assert_eq!(
        names,
        [
            "Downloads/data.bin",
            "stuff/Downloads/data.bin",
            "stuff/lib/data.bin"
        ]
    );
}

#[test]
fn cancelled_search_returns_nothing() {
    let counters = Counters::default();
    counters.cancelled.store(true, Relaxed);
    assert!(find::find(Vec::new(), None, &counters).unwrap().is_none());
}

#[test]
fn never_removes_the_last_copy_or_a_changed_file() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("disk");
    let one = write(root.join("one.bin"), 1, 1);
    let two = write(root.join("two.bin"), 1, 1);
    let log = tmp.path().join("log");
    let state = Duplicates::default();
    let view = publish(&state, find_in(&root, None));
    let ids: Vec<u64> = view[0].files.iter().map(|f| f.id).collect();
    let errors =
        |ids: &[u64]| -> Vec<_> { remove(&state, &log, ids).iter().map(|o| o.error).collect() };

    assert_eq!(errors(&ids), [Some("last"), Some("last")]);
    assert_eq!(errors(&[999]), []);

    // The copy meant to stay was edited, so the other one is now the only original.
    let (keeper, victim) = (&view[0].files[0].path, ids[1]);
    write(keeper.into(), 1, 9);
    assert_eq!(errors(&[victim]), [Some("last")]);
    // The chosen one was edited instead.
    write(keeper.into(), 1, 1);
    write(view[0].files[1].path.clone().into(), 1, 9);
    assert_eq!(errors(&[victim]), [Some("changed")]);
    // Both names lead to one file.
    fs::remove_file(&two).unwrap();
    write(one.clone(), 1, 1);
    fs::hard_link(&one, &two).unwrap();
    assert_eq!(errors(&[victim]), [Some("changed")]);
    assert!(one.exists() && two.exists() && !log.exists());
}

#[cfg(windows)]
#[test]
#[ignore = "leaves a 2 MB file in the real recycle bin; run with --include-ignored"]
fn moves_the_chosen_copy_to_the_bin() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("disk");
    write(root.join("one.bin"), 1, 1);
    write(root.join("two.bin"), 1, 1);
    let state = Duplicates::default();
    let view = publish(&state, find_in(&root, None));
    let [keep, copy] = &view[0].files[..] else {
        panic!("expected two files")
    };
    let log = tmp.path().join("log");
    let expected = |error| vec![Outcome { id: copy.id, error }];
    assert_eq!(remove(&state, &log, &[copy.id]), expected(None));
    assert!(Path::new(&keep.path).exists() && !Path::new(&copy.path).exists());
    assert_eq!(crate::clean::read_log(&log).len(), 1);
    // Only one is left, so it is safe from any further request.
    assert_eq!(remove(&state, &log, &[keep.id])[0].error, Some("last"));
}

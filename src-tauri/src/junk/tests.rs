//! Everything here works on made-up folders in a temporary place.

use super::*;
use std::fs;
use std::time::Duration;

const MB: usize = 1024 * 1024;

struct Fake {
    tmp: tempfile::TempDir,
    bases: Bases,
}

impl Fake {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = |name| Some(tmp.path().join(name));
        let bases = Bases {
            local: base("local"),
            roaming: base("roaming"),
            home: base("home"),
        };
        Self { tmp, bases }
    }

    fn write(&self, path: &str, size: usize) -> PathBuf {
        let path = self.tmp.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![b'x'; size]).unwrap();
        path
    }

    fn names(&self, rule: &Rule, now: SystemTime) -> Vec<String> {
        let mut names: Vec<_> = rule
            .find(&self.bases, now)
            .iter()
            .map(|f| {
                f.path
                    .strip_prefix(self.tmp.path())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        names.sort();
        names
    }
}

fn rule(paths: &str, days: u64) -> &'static Rule {
    let text = format!(
        "[[rule]]\nname = {{ pl = 'a', en = 'a' }}\nnote = {{ pl = 'a', en = 'a' }}\npaths = {paths}\ndays = {days}\nrating = 'safe'"
    );
    let file: find::RuleFile = toml::from_str(&text).unwrap();
    Box::leak(Box::new(file.rule.into_iter().next().unwrap()))
}

fn in_days(days: u64) -> SystemTime {
    SystemTime::now() + Duration::from_secs(days * 86400)
}

#[cfg(windows)]
#[test]
fn shipped_rules_are_valid() {
    assert!(RULES.len() >= 5);
    for path in RULES.iter().flat_map(|r| &r.paths) {
        let parts: Vec<_> = path.split('/').collect();
        assert!(["local", "roaming", "home"].contains(&parts[0]), "{path}");
        assert!(
            parts.len() >= 2 && !["*", "..", ""].contains(&parts[1]),
            "{path}"
        );
    }
}

#[test]
fn young_and_freshly_unpacked_files_stay() {
    let fake = Fake::new();
    let file = fake.write("local/Temp/setup/old.bin", MB);
    // Unpacked today, but dated years ago by the archive.
    let years_ago = SystemTime::now() - Duration::from_secs(900 * 86400);
    let handle = fs::File::options().write(true).open(file).unwrap();
    handle.set_modified(years_ago).unwrap();
    drop(handle);
    let rule = rule("['local/Temp']", 7);
    assert!(fake.names(rule, in_days(6)).is_empty());
    assert_eq!(fake.names(rule, in_days(8)), ["local/Temp/setup"]);
}

#[test]
fn matches_only_what_the_rule_names() {
    let fake = Fake::new();
    fake.write("local/Browser/Default/Cache/data", MB);
    fake.write("local/Browser/Default/Cookies", MB);
    fake.write("local/Browser/Work/Cache/data", MB);
    fake.write("home/photo.jpg", MB);
    let caches = rule("['local/Browser/*/Cache']", 0);
    assert_eq!(
        fake.names(caches, in_days(0)),
        [
            "local/Browser/Default/Cache/data",
            "local/Browser/Work/Cache/data"
        ]
    );
    for unsafe_path in ["home", "home/..", "local/../home", "other/x"] {
        let rule = rule(&format!("['{unsafe_path}']"), 0);
        assert!(fake.names(rule, in_days(0)).is_empty(), "{unsafe_path}");
    }
}

#[test]
fn links_are_not_followed() {
    let fake = Fake::new();
    let precious = fake.write("precious/photo.jpg", MB);
    let target = &fake.tmp.path().join("precious");
    assert!(precious.exists());
    fs::create_dir_all(fake.tmp.path().join("local/Temp")).unwrap();
    // Joined part by part: mklink reads a forward slash as a switch.
    let local = fake.tmp.path().join("local");
    for link in [local.join("Temp").join("inside"), local.join("Cache")] {
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, &link).unwrap();
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([link.as_path(), target])
            .output()
            .unwrap()
            .status
            .success());
    }
    let rule = rule("['local/Temp', 'local/Cache']", 0);
    assert!(fake.names(rule, in_days(0)).is_empty());
}

#[cfg(windows)]
#[test]
#[ignore = "leaves a 1 MB file in the real recycle bin; run with --include-ignored"]
fn moves_only_what_was_shown_and_is_not_in_use() {
    use std::os::windows::fs::OpenOptionsExt;
    let fake = Fake::new();
    let free = fake.write("local/Temp/free.bin", MB);
    let busy = fake.write("local/Temp/busy/used.bin", MB);
    let also = fake.write("local/Temp/busy/other.bin", 10);
    let rule = rule("['local/Temp']", 7);
    let listing = Listing::default();
    let shown = publish(&listing, vec![(rule, rule.find(&fake.bases, in_days(8)))]);
    let late = fake.write("local/Temp/late.bin", MB);

    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&busy)
        .unwrap();
    let log = fake.tmp.path().join("log");
    let run = |ids: &[u64]| remove(&listing, &fake.bases, &log, ids, in_days(8));
    assert_eq!(run(&[shown[0].id + 9]), Outcome::default());
    let expected = Outcome {
        moved: MB as u64,
        left: 1,
    };
    assert_eq!(run(&[shown[0].id]), expected);
    drop(lock);
    assert!(!free.exists());
    assert!(busy.exists() && also.exists() && late.exists());
    assert_eq!(crate::clean::read_log(&log).len(), 1);
    // Used up: the same request does nothing the second time.
    assert_eq!(run(&[shown[0].id]), Outcome::default());
}

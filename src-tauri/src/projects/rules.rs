//! Decides whether a folder is something its project can recreate.

use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

#[derive(Deserialize)]
struct RuleFile {
    rule: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub dirs: Vec<String>,
    #[serde(default)]
    markers: Vec<String>,
    inside: Option<String>,
    #[serde(default)]
    up: bool,
    #[serde(default)]
    outputs: bool,
    restore: Vec<Restore>,
    fallback: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Restore {
    file: String,
    command: String,
}

#[derive(Debug, PartialEq)]
pub struct Match {
    pub command: String,
    /// False when versions are not pinned, so the restored copy may differ.
    pub exact: bool,
    /// True when finished builds may be inside.
    pub outputs: bool,
}

pub static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let file: RuleFile =
        toml::from_str(include_str!("../../rules/projects.toml")).expect("invalid projects.toml");
    file.rule
});

/// Accepts a relative path or a pattern such as `*.csproj` or `*.*proj`.
fn contains(dir: &Path, pattern: &str) -> bool {
    let Some(rest) = pattern.strip_prefix('*') else {
        return dir.join(pattern).exists();
    };
    let suffix = rest.trim_start_matches(".*");
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(suffix))
    })
}

impl Rule {
    /// Checks the disk, not the scan, so it is also used right before removal.
    pub fn check(&self, project: &Path, dir: &str) -> Option<Match> {
        let target = project.join(dir);
        // Every step must be a real folder: a link could lead anywhere.
        let mut step = project.to_path_buf();
        for part in dir.split('/') {
            step.push(part);
            if !std::fs::symlink_metadata(&step).is_ok_and(|m| m.is_dir()) {
                return None;
            }
        }
        if self
            .inside
            .as_ref()
            .is_some_and(|f| !target.join(f).exists())
        {
            return None;
        }
        if !self.markers.is_empty() && !self.markers.iter().any(|m| contains(project, m)) {
            return None;
        }
        let found = self.restore.iter().find(|r| {
            contains(project, &r.file)
                || (self.up
                    && parents_in_repo(project)
                        .iter()
                        .any(|p| contains(p, &r.file)))
        });
        match (found, &self.fallback) {
            (Some(r), _) => Some(Match {
                command: r.command.clone(),
                exact: true,
                outputs: self.outputs,
            }),
            (None, Some(command)) => Some(Match {
                command: command.clone(),
                exact: false,
                outputs: self.outputs,
            }),
            (None, None) => None,
        }
    }
}

pub fn repo_root(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| p.join(".git").exists())
}

fn parents_in_repo(project: &Path) -> Vec<PathBuf> {
    let Some(root) = repo_root(project) else {
        return Vec::new();
    };
    project
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(root))
        .map(Path::to_path_buf)
        .collect()
}

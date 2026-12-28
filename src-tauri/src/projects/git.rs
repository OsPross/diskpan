//! Read-only questions to the installed Git.

use super::rules::repo_root;
use std::path::Path;
use std::process::{Command, Stdio};

/// `None` when Git is missing or refuses to read the repository.
fn output(project: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command
        // A repository's own config must not be able to start programs or write files here.
        .args(["--no-optional-locks", "-c", "core.fsmonitor=false", "-C"])
        .arg(project)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().ok()?;
    output.status.success().then_some(output.stdout)
}

/// Whether files inside `dir` are part of the repository.
pub fn tracks(project: &Path, dir: &str) -> Option<bool> {
    if repo_root(project).is_none() {
        return Some(false);
    }
    output(project, &["ls-files", "-z", "--", dir]).map(|out| !out.is_empty())
}

/// Whether the project has changes that are not committed. `None` also without a repository.
pub fn has_changes(project: &Path) -> Option<bool> {
    repo_root(project)?;
    output(project, &["status", "--porcelain", "--", "."]).map(|out| !out.is_empty())
}

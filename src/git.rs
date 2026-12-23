use std::io;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GitEntry {
    pub(crate) index_status: char,
    pub(crate) worktree_status: char,
    pub(crate) path: String,
}

impl GitEntry {
    pub(crate) fn is_staged(&self) -> bool {
        self.index_status != ' ' && self.index_status != '?'
    }

    pub(crate) fn is_untracked(&self) -> bool {
        self.index_status == '?' && self.worktree_status == '?'
    }

    pub(crate) fn status_badge(&self) -> String {
        format!("{}{}", self.index_status, self.worktree_status)
    }
}

pub(crate) fn is_repo(dir: &Path) -> bool {
    Command::new("git")
        .args(["-C"])
        .arg(dir)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|output| {
            output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "true"
        })
}

pub(crate) fn current_dir_is_repo() -> bool {
    std::env::current_dir()
        .map(|cwd| is_repo(&cwd))
        .unwrap_or(false)
}

pub(crate) fn branch_name(dir: &Path) -> Option<String> {
    if !is_repo(dir) {
        return None;
    }
    let output = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(dir)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!name.is_empty()).then_some(name)
}

pub(crate) fn diff() -> io::Result<String> {
    if !current_dir_is_repo() {
        return Err(io::Error::other(
            "Not a Git repository (run `git init` first)",
        ));
    }
    run(&["diff", "--no-ext-diff", "--"])
}

pub(crate) fn entries() -> io::Result<Vec<GitEntry>> {
    if !current_dir_is_repo() {
        return Err(io::Error::other(
            "Not a Git repository (run `git init` first)",
        ));
    }
    let raw = run(&["status", "--porcelain=v1", "-z"])?;
    let mut out = Vec::new();
    for record in raw.split('\0') {
        if record.len() < 4 {
            continue;
        }
        let mut chars = record.chars();
        let index_status = chars.next().unwrap_or(' ');
        let worktree_status = chars.next().unwrap_or(' ');
        let path = record[3..].to_owned();
        if !path.is_empty() {
            out.push(GitEntry {
                index_status,
                worktree_status,
                path,
            });
        }
    }
    Ok(out)
}

pub(crate) fn diff_for_entry(entry: &GitEntry) -> Vec<String> {
    if entry.is_untracked() {
        let path = Path::new(&entry.path);
        if path.is_dir() {
            return vec![format!("(untracked directory: {})", entry.path)];
        }
        return crate::picker::file_preview(path, 120);
    }
    let mut lines = Vec::new();
    if entry.is_staged() {
        if let Ok(staged) = run(&["diff", "--cached", "--no-ext-diff", "--", &entry.path]) {
            if !staged.trim().is_empty() {
                lines.push("=== STAGED CHANGES ===".to_owned());
                lines.extend(staged.lines().map(str::to_owned));
            }
        }
    }
    if entry.worktree_status != ' ' {
        if let Ok(unstaged) = run(&["diff", "--no-ext-diff", "--", &entry.path]) {
            if !unstaged.trim().is_empty() {
                if !lines.is_empty() {
                    lines.push(String::new());
                }
                lines.push("=== UNSTAGED CHANGES ===".to_owned());
                lines.extend(unstaged.lines().map(str::to_owned));
            }
        }
    }
    if lines.is_empty() {
        lines.push("(no diff output)".to_owned());
    }
    lines
}

pub(crate) fn toggle_stage(entry: &GitEntry) -> io::Result<String> {
    if entry.is_staged() && entry.worktree_status == ' ' {
        run(&["reset", "HEAD", "--", &entry.path])?;
        Ok(format!("Unstaged {}", entry.path))
    } else {
        run(&["add", "--", &entry.path])?;
        Ok(format!("Staged {}", entry.path))
    }
}

pub(crate) fn stage_all() -> io::Result<String> {
    run(&["add", "-A"])?;
    Ok("Staged all changes".to_owned())
}

pub(crate) fn unstage_all() -> io::Result<String> {
    run(&["reset", "HEAD"])?;
    Ok("Unstaged all changes".to_owned())
}

pub(crate) fn commit(message: &str) -> io::Result<String> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err(io::Error::other("Commit message cannot be empty"));
    }
    run(&["commit", "-m", trimmed])
}

fn run(args: &[&str]) -> io::Result<String> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(io::Error::other(if message.is_empty() {
            "git command failed".to_owned()
        } else {
            message
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn detects_non_git_directory_and_git_directory() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let plain = std::env::temp_dir().join(format!("dvim-nogit-{nonce}"));
        std::fs::create_dir_all(&plain).unwrap();
        assert!(!is_repo(&plain));

        let status = Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(&plain)
            .status()
            .unwrap();
        assert!(status.success());
        assert!(is_repo(&plain));
        std::fs::remove_dir_all(&plain).unwrap();
    }

    #[test]
    fn git_entry_status_helpers_report_staged_and_untracked() {
        let staged = GitEntry {
            index_status: 'M',
            worktree_status: ' ',
            path: "src/main.rs".to_owned(),
        };
        assert!(staged.is_staged());
        assert!(!staged.is_untracked());
        assert_eq!(staged.status_badge(), "M ");

        let untracked = GitEntry {
            index_status: '?',
            worktree_status: '?',
            path: "new.rs".to_owned(),
        };
        assert!(!untracked.is_staged());
        assert!(untracked.is_untracked());
        assert_eq!(untracked.status_badge(), "??");
    }
}

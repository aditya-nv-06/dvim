use std::io;
use std::path::Path;
use std::process::Command;

pub(crate) fn is_repo(dir: &Path) -> bool {
    dir.ancestors()
        .any(|ancestor| ancestor.join(".git").exists())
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

pub(crate) fn status() -> io::Result<String> {
    if !current_dir_is_repo() {
        return Err(io::Error::other(
            "Not a Git repository (run `git init` first)",
        ));
    }
    run(&["status", "--short", "--branch"])
}

pub(crate) fn diff() -> io::Result<String> {
    if !current_dir_is_repo() {
        return Err(io::Error::other(
            "Not a Git repository (run `git init` first)",
        ));
    }
    run(&["diff", "--no-ext-diff", "--"])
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

        std::fs::create_dir_all(plain.join(".git")).unwrap();
        assert!(is_repo(&plain));
        std::fs::remove_dir_all(&plain).unwrap();
    }
}

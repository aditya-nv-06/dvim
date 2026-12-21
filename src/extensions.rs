use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PluginKind {
    Dvim,
    Neovim,
    Emacs,
    Unknown,
}

impl PluginKind {
    pub(crate) fn badge(self) -> &'static str {
        match self {
            Self::Dvim => "DVIM ",
            Self::Neovim => "NVIM ",
            Self::Emacs => "EMACS",
            Self::Unknown => "OTHER",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Dvim => "Dvim native plugin",
            Self::Neovim => "Neovim (Lua / Vimscript) plugin",
            Self::Emacs => "Emacs (Emacs Lisp) plugin",
            Self::Unknown => "Unknown plugin layout",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PluginInfo {
    pub(crate) name: String,
    pub(crate) kind: PluginKind,
    pub(crate) entrypoint: Option<String>,
}

fn extension_dir() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("HOME is not set"))?;
    Ok(home.join(".config/dvim/extensions"))
}

pub(crate) fn list_plugins() -> io::Result<Vec<PluginInfo>> {
    let root = extension_dir()?;
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut plugins = Vec::new();
    for entry in fs::read_dir(root)?.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let (kind, entrypoint) = detect_plugin(&path, &name);
        plugins.push(PluginInfo {
            name,
            kind,
            entrypoint,
        });
    }
    plugins.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(plugins)
}

pub(crate) fn detect_plugin(root: &Path, name: &str) -> (PluginKind, Option<String>) {
    if root.join("dvim-plugin").is_file() {
        return (PluginKind::Dvim, Some("dvim-plugin".to_owned()));
    }

    // Neovim: lua/, plugin/, ftplugin/, or *.nvim repo / .lua / .vim files
    let has_lua = root.join("lua").is_dir();
    let has_plugin_dir = root.join("plugin").is_dir();
    if has_lua || has_plugin_dir || name.ends_with(".nvim") || name.starts_with("vim-") {
        let entry = find_nvim_entrypoint(root, name);
        return (PluginKind::Neovim, entry);
    }

    // Emacs: *.el at root or lisp/*.el
    if let Some(el) = find_emacs_entrypoint(root, name) {
        return (PluginKind::Emacs, Some(el));
    }

    (PluginKind::Unknown, None)
}

fn find_nvim_entrypoint(root: &Path, name: &str) -> Option<String> {
    let plugin_dir = root.join("plugin");
    if plugin_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&plugin_dir) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e == "lua" || e == "vim")
                {
                    return Some(format!("plugin/{}", entry.file_name().to_string_lossy()));
                }
            }
        }
    }
    let lua_dir = root.join("lua");
    if lua_dir.is_dir() {
        let mod_name = name.strip_suffix(".nvim").unwrap_or(name).replace('-', "_");
        if lua_dir.join(&mod_name).is_dir() || lua_dir.join(format!("{mod_name}.lua")).is_file() {
            return Some(format!("lua/{mod_name}"));
        }
        if let Ok(entries) = fs::read_dir(&lua_dir) {
            if let Some(first) = entries.filter_map(Result::ok).next() {
                return Some(format!("lua/{}", first.file_name().to_string_lossy()));
            }
        }
    }
    None
}

fn find_emacs_entrypoint(root: &Path, name: &str) -> Option<String> {
    let clean = name.strip_suffix(".el").unwrap_or(name);
    let preferred = format!("{clean}.el");
    if root.join(&preferred).is_file() {
        return Some(preferred);
    }
    for dir in [root.to_path_buf(), root.join("lisp")] {
        if !dir.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut els: Vec<String> = entries
                .filter_map(Result::ok)
                .filter_map(|e| {
                    let p = e.path();
                    if p.extension().and_then(|ext| ext.to_str()) == Some("el") {
                        let fname = e.file_name().to_string_lossy().into_owned();
                        if !fname.ends_with("-test.el") && !fname.ends_with("-tests.el") {
                            return Some(
                                p.strip_prefix(root)
                                    .unwrap_or(&p)
                                    .to_string_lossy()
                                    .into_owned(),
                            );
                        }
                    }
                    None
                })
                .collect();
            els.sort();
            if let Some(first) = els.into_iter().next() {
                return Some(first);
            }
        }
    }
    None
}

pub(crate) fn expand_git_url(spec: &str) -> String {
    let trimmed = spec.trim();
    if trimmed.contains("://")
        || trimmed.starts_with("git@")
        || trimmed.starts_with('/')
        || trimmed.starts_with("./")
    {
        trimmed.to_owned()
    } else if trimmed.split('/').count() == 2 && !trimmed.contains(' ') {
        format!("https://github.com/{trimmed}.git")
    } else {
        trimmed.to_owned()
    }
}

pub(crate) fn install(spec: &str, name: Option<&str>) -> io::Result<String> {
    let url = expand_git_url(spec);
    let name = name.map(str::to_owned).unwrap_or_else(|| repo_name(&url));
    validate_name(&name)?;
    let root = extension_dir()?;
    fs::create_dir_all(&root)?;
    let destination = root.join(&name);
    if destination.exists() {
        return Err(io::Error::other(format!("plugin already exists: {name}")));
    }
    let output = Command::new("git")
        .args(["clone", "--depth", "1", "--", &url])
        .arg(&destination)
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim(),
        ));
    }
    let (kind, _) = detect_plugin(&destination, &name);
    Ok(format!("Installed {} ({name})", kind.label()))
}

pub(crate) fn remove(name: &str) -> io::Result<String> {
    validate_name(name)?;
    let path = extension_dir()?.join(name);
    if !path.is_dir() {
        return Err(io::Error::other(format!("plugin not installed: {name}")));
    }
    fs::remove_dir_all(path)?;
    Ok(format!("Removed plugin {name}"))
}

pub(crate) fn run(name: &str, args: &[&str], file: Option<&Path>) -> io::Result<String> {
    validate_name(name)?;
    let root = extension_dir()?.join(name);
    if !root.is_dir() {
        return Err(io::Error::other(format!("plugin not installed: {name}")));
    }
    let (kind, entrypoint) = detect_plugin(&root, name);
    match kind {
        PluginKind::Dvim => run_dvim(&root, name, args, file),
        PluginKind::Neovim => run_neovim(&root, name, entrypoint.as_deref(), args, file),
        PluginKind::Emacs => run_emacs(&root, name, entrypoint.as_deref(), args, file),
        PluginKind::Unknown => Err(io::Error::other(format!(
            "{name}: could not detect dvim-plugin, Neovim (.lua/.vim), or Emacs (.el) entrypoint"
        ))),
    }
}

fn run_dvim(root: &Path, name: &str, args: &[&str], file: Option<&Path>) -> io::Result<String> {
    let executable = root.join("dvim-plugin");
    let mut command = Command::new(executable);
    command.args(args).current_dir(root);
    if let Some(file) = file {
        command.env("DVIM_CURRENT_FILE", file);
    }
    collect_command_output(command, name)
}

fn run_neovim(
    root: &Path,
    name: &str,
    entrypoint: Option<&str>,
    args: &[&str],
    file: Option<&Path>,
) -> io::Result<String> {
    if !has_binary("nvim") {
        return Err(io::Error::other(
            "Neovim (`nvim`) is not installed on PATH; install nvim to run Neovim plugins",
        ));
    }
    let rtp_cmd = format!("set rtp+={}", root.display());
    let mut command = Command::new("nvim");
    command
        .arg("--headless")
        .args(["-u", "NONE"])
        .args(["--cmd", &rtp_cmd])
        .current_dir(root);

    if let Some(file) = file {
        command.arg(file);
    }

    if !args.is_empty() {
        let joined = args.join(" ");
        command.args(["-c", &joined]);
    } else if let Some(entry) = entrypoint {
        if entry.ends_with(".lua") {
            let full = root.join(entry);
            command.args(["-c", &format!("luafile {}", full.display())]);
        } else if entry.ends_with(".vim") {
            let full = root.join(entry);
            command.args(["-c", &format!("source {}", full.display())]);
        } else if let Some(mod_name) = entry.strip_prefix("lua/") {
            command.args(["-c", &format!("lua require('{mod_name}')")]);
        }
    }
    command.args(["-c", "qa!"]);
    collect_command_output(command, name)
}

fn run_emacs(
    root: &Path,
    name: &str,
    entrypoint: Option<&str>,
    args: &[&str],
    file: Option<&Path>,
) -> io::Result<String> {
    if !has_binary("emacs") {
        return Err(io::Error::other(
            "Emacs (`emacs`) is not installed on PATH; install emacs to run Emacs plugins",
        ));
    }
    let mut command = Command::new("emacs");
    command.arg("--batch").arg("-L").arg(root).current_dir(root);
    let lisp_dir = root.join("lisp");
    if lisp_dir.is_dir() {
        command.arg("-L").arg(&lisp_dir);
    }
    if let Some(entry) = entrypoint {
        command.arg("-l").arg(root.join(entry));
    }
    if let Some(file) = file {
        command.arg(file);
    }
    if !args.is_empty() {
        let expr = args.join(" ");
        command.args(["--eval", &expr]);
    }
    collect_command_output(command, name)
}

fn collect_command_output(mut command: Command, name: &str) -> io::Result<String> {
    let output = command.output()?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    let combined = match (stdout.is_empty(), stderr.is_empty()) {
        (false, false) => format!("{stdout}\n{stderr}"),
        (false, true) => stdout,
        (true, false) => stderr,
        (true, true) => String::new(),
    };
    if !output.status.success() {
        return Err(io::Error::other(if combined.is_empty() {
            format!("plugin exited with {}", output.status)
        } else {
            combined
        }));
    }
    Ok(if combined.is_empty() {
        format!("Plugin {name} loaded successfully")
    } else {
        combined
    })
}

pub(crate) fn has_binary(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
}

fn repo_name(url: &str) -> String {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("extension")
        .strip_suffix(".git")
        .unwrap_or_else(|| {
            url.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("extension")
        })
        .to_owned()
}

fn validate_name(name: &str) -> io::Result<()> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || !name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
    {
        return Err(io::Error::other(
            "plugin name must use letters, digits, ., _ or -",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn expands_github_shorthand_urls() {
        assert_eq!(
            expand_git_url("folke/tokyonight.nvim"),
            "https://github.com/folke/tokyonight.nvim.git"
        );
        assert_eq!(
            expand_git_url("https://github.com/user/repo.git"),
            "https://github.com/user/repo.git"
        );
    }

    #[test]
    fn detects_dvim_neovim_and_emacs_plugins() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("dvim-plug-{nonce}"));

        let dvim_dir = base.join("my-dvim");
        fs::create_dir_all(&dvim_dir).unwrap();
        fs::write(dvim_dir.join("dvim-plugin"), "#!/bin/sh\n").unwrap();
        assert_eq!(detect_plugin(&dvim_dir, "my-dvim").0, PluginKind::Dvim);

        let nvim_dir = base.join("cool.nvim");
        fs::create_dir_all(nvim_dir.join("lua/cool")).unwrap();
        fs::write(nvim_dir.join("lua/cool/init.lua"), "").unwrap();
        let (kind, entry) = detect_plugin(&nvim_dir, "cool.nvim");
        assert_eq!(kind, PluginKind::Neovim);
        assert_eq!(entry.as_deref(), Some("lua/cool"));

        let emacs_dir = base.join("evil");
        fs::create_dir_all(&emacs_dir).unwrap();
        fs::write(emacs_dir.join("evil.el"), "(provide 'evil)").unwrap();
        let (kind, entry) = detect_plugin(&emacs_dir, "evil");
        assert_eq!(kind, PluginKind::Emacs);
        assert_eq!(entry.as_deref(), Some("evil.el"));

        fs::remove_dir_all(base).unwrap();
    }
}

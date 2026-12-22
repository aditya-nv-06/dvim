use std::collections::HashSet;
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
    pub(crate) path: PathBuf,
    pub(crate) entrypoint: Option<String>,
}

impl PluginInfo {
    pub(crate) fn compatibility(&self) -> &'static str {
        match self.kind {
            PluginKind::Dvim => "Detected as Dvim; Enter runs the plugin subprocess",
            PluginKind::Neovim => {
                "Detected as Neovim; Enter checks its load; editor UI stays in Neovim"
            }
            PluginKind::Emacs => {
                "Detected as Emacs; Enter checks its load; interactive UI stays in Emacs"
            }
            PluginKind::Unknown => "Unsupported layout or missing entrypoint",
        }
    }
}

fn extension_dir() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("HOME is not set"))?;
    Ok(home.join(".config/dvim/extensions"))
}

fn extra_plugin_dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let mut dirs = vec![
        home.join(".local/share/nvim/lazy"),
        home.join(".emacs.d/elpa"),
        home.join(".config/emacs/elpa"),
    ];
    let pack_dir = home.join(".local/share/nvim/site/pack");
    if let Ok(entries) = fs::read_dir(pack_dir) {
        for entry in entries.filter_map(Result::ok) {
            let start = entry.path().join("start");
            if start.is_dir() {
                dirs.push(start);
            }
        }
    }
    dirs
}

pub(crate) fn list_plugins() -> io::Result<Vec<PluginInfo>> {
    let mut roots = vec![extension_dir()?];
    roots.extend(extra_plugin_dirs());

    let mut seen = HashSet::new();
    let mut plugins = Vec::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&root)?.filter_map(Result::ok) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name == "archives" || name == "gnupg" {
                continue;
            }
            if !seen.insert(name.clone()) {
                continue;
            }
            let (kind, entrypoint) = detect_plugin(&path, &name);
            plugins.push(PluginInfo {
                name,
                kind,
                path,
                entrypoint,
            });
        }
    }
    plugins.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(active) = crate::user_state::active_profile_plugins() {
        plugins.retain(|plugin| active.contains(&plugin.name));
    }
    Ok(plugins)
}

pub(crate) fn update(name: &str) -> io::Result<String> {
    validate_name(name)?;
    let path = extension_dir()?.join(name);
    if !path.join(".git").exists() {
        return Err(io::Error::other(format!(
            "{name} is not a Dvim-managed Git checkout"
        )));
    }
    let output = Command::new("git")
        .args(["-C"])
        .arg(&path)
        .args(["pull", "--ff-only"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(format!(
        "Updated {name}: {}",
        String::from_utf8_lossy(&output.stdout).trim()
    ))
}

pub(crate) fn check_update(name: &str) -> io::Result<String> {
    validate_name(name)?;
    let path = extension_dir()?.join(name);
    if !path.join(".git").exists() {
        return Err(io::Error::other(format!(
            "{name} is not a Dvim-managed Git checkout"
        )));
    }
    let fetch = Command::new("git")
        .args(["-C"])
        .arg(&path)
        .args(["fetch", "--quiet"])
        .output()?;
    if !fetch.status.success() {
        return Err(io::Error::other(
            String::from_utf8_lossy(&fetch.stderr).trim().to_owned(),
        ));
    }
    let count = Command::new("git")
        .args(["-C"])
        .arg(&path)
        .args(["rev-list", "--count", "HEAD..@{upstream}"])
        .output()?;
    if !count.status.success() {
        return Err(io::Error::other("plugin has no reachable Git upstream"));
    }
    let commits = String::from_utf8_lossy(&count.stdout)
        .trim()
        .parse::<usize>()
        .unwrap_or(0);
    Ok(if commits == 0 {
        format!("{name} is up to date")
    } else {
        format!("{name} has {commits} update(s); press U to fast-forward")
    })
}

pub(crate) fn detect_plugin(root: &Path, name: &str) -> (PluginKind, Option<String>) {
    if root.join("dvim-plugin").is_file() {
        return (PluginKind::Dvim, Some("dvim-plugin".to_owned()));
    }

    // Neovim: lua/, plugin/, ftplugin/, autoload/, colors/, syntax/, or *.nvim / vim-* repo
    let has_nvim_dir = ["lua", "plugin", "ftplugin", "autoload", "colors", "syntax"]
        .iter()
        .any(|d| root.join(d).is_dir());
    if has_nvim_dir || name.ends_with(".nvim") || name.starts_with("vim-") {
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
    // Prefer lua/<module> for modern Neovim plugins
    let lua_dir = root.join("lua");
    if lua_dir.is_dir() {
        let mod_name = name
            .strip_suffix(".nvim")
            .or_else(|| name.strip_suffix(".lua"))
            .unwrap_or(name);
        if lua_dir.join(mod_name).is_dir() || lua_dir.join(format!("{mod_name}.lua")).is_file() {
            return Some(format!("lua/{mod_name}"));
        }
        // Some repositories use a Lua module name that differs from the checkout
        // name (for example, `nvim-lspconfig` exposes `lspconfig`). Use the
        // deterministic fallback below instead of inventing an underscore name.
        if let Ok(entries) = fs::read_dir(&lua_dir) {
            let mut items: Vec<String> = entries
                .filter_map(Result::ok)
                .map(|e| {
                    let fname = e.file_name().to_string_lossy().into_owned();
                    fname.strip_suffix(".lua").unwrap_or(&fname).to_owned()
                })
                .collect();
            items.sort();
            if let Some(first) = items.into_iter().next() {
                return Some(format!("lua/{first}"));
            }
        }
    }
    for sub in ["plugin", "colors"] {
        let dir = root.join(sub);
        if dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&dir) {
                let mut scripts: Vec<String> = entries
                    .filter_map(Result::ok)
                    .filter_map(|e| {
                        let p = e.path();
                        p.extension()
                            .and_then(|ext| ext.to_str())
                            .filter(|ext| *ext == "lua" || *ext == "vim")
                            .map(|_| format!("{sub}/{}", e.file_name().to_string_lossy()))
                    })
                    .collect();
                scripts.sort();
                if let Some(first) = scripts.into_iter().next() {
                    return Some(first);
                }
            }
        }
    }
    None
}

fn find_emacs_entrypoint(root: &Path, name: &str) -> Option<String> {
    let clean = name.strip_suffix(".el").unwrap_or(name);
    // Strip ELPA version suffix like `magit-20240101.1234` -> `magit`
    let base_pkg = clean
        .rsplit_once('-')
        .filter(|(_, ver)| ver.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .map(|(pkg, _)| pkg)
        .unwrap_or(clean);
    for candidate in [format!("{clean}.el"), format!("{base_pkg}.el")] {
        if root.join(&candidate).is_file() {
            return Some(candidate);
        }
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
                        if !fname.ends_with("-test.el")
                            && !fname.ends_with("-tests.el")
                            && !fname.ends_with("-autoloads.el")
                            && !fname.ends_with("-pkg.el")
                        {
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
        return Err(io::Error::other(format!(
            "plugin not installed in ~/.config/dvim/extensions: {name}"
        )));
    }
    fs::remove_dir_all(path)?;
    Ok(format!("Removed plugin {name}"))
}

pub(crate) fn run(name: &str, args: &[&str], file: Option<&Path>) -> io::Result<String> {
    validate_name(name)?;
    let plugins = list_plugins()?;
    let plugin = plugins
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| io::Error::other(format!("plugin not installed: {name}")))?;
    run_plugin(&plugin, args, file)
}

pub(crate) fn run_plugin(
    plugin: &PluginInfo,
    args: &[&str],
    file: Option<&Path>,
) -> io::Result<String> {
    match plugin.kind {
        PluginKind::Dvim => run_dvim(&plugin.path, &plugin.name, args, file),
        PluginKind::Neovim => run_neovim(
            &plugin.path,
            &plugin.name,
            plugin.entrypoint.as_deref(),
            args,
            file,
        ),
        PluginKind::Emacs => run_emacs(
            &plugin.path,
            &plugin.name,
            plugin.entrypoint.as_deref(),
            args,
            file,
        ),
        PluginKind::Unknown => Err(io::Error::other(format!(
            "{}: could not detect dvim-plugin, Neovim (.lua/.vim), or Emacs (.el) entrypoint",
            plugin.name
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

    // Add this plugin and any sibling Neovim plugins to runtimepath so dependencies resolve.
    let mut rtp_paths = vec![root.display().to_string()];
    if let Ok(all) = list_plugins() {
        for p in all {
            if p.kind == PluginKind::Neovim && p.path != root {
                rtp_paths.push(p.path.display().to_string());
            }
        }
    }
    let mut command = Command::new("nvim");
    command
        .arg("--headless")
        .args(["-u", "NONE"])
        .current_dir(root);

    for path in rtp_paths {
        let escaped = path
            .replace('\\', "\\\\")
            .replace(' ', "\\ ")
            .replace(',', "\\,");
        let rtp_cmd = format!("set rtp+={escaped}");
        command.args(["--cmd", &rtp_cmd]);
    }

    if let Some(file) = file {
        command.arg(file);
    }

    if let Some(entry) = entrypoint {
        if entry.ends_with(".lua") {
            let full = root.join(entry);
            command.args(["-c", &format!("luafile {}", vim_escape_path(&full))]);
        } else if entry.ends_with(".vim") {
            let full = root.join(entry);
            command.args(["-c", &format!("source {}", vim_escape_path(&full))]);
        } else if let Some(mod_name) = entry.strip_prefix("lua/") {
            let lua = format!(
                "lua local ok, mod = pcall(require, '{mod_name}'); if not ok then io.stderr:write(tostring(mod)..'\\n'); os.exit(1) end; print('Loaded Neovim module: {mod_name}')"
            );
            command.args(["-c", &lua]);
        }
    } else {
        command.args(["-c", "runtime! plugin/**/*.vim plugin/**/*.lua"]);
    }
    if !args.is_empty() {
        command.args(["-c", &args.join(" ")]);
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
            "Emacs (`emacs`) is not installed on PATH; install emacs with your package manager to run Emacs plugins",
        ));
    }
    let mut command = Command::new("emacs");
    command
        .arg("--batch")
        .arg("-Q")
        .arg("-L")
        .arg(root)
        .current_dir(root);
    let lisp_dir = root.join("lisp");
    if lisp_dir.is_dir() {
        command.arg("-L").arg(&lisp_dir);
    }
    if let Some(autoloads) = find_emacs_autoloads(root) {
        command.arg("-l").arg(autoloads);
    }
    if let Ok(all) = list_plugins() {
        for p in all {
            if p.kind == PluginKind::Emacs && p.path != root {
                command.arg("-L").arg(&p.path);
                let sub = p.path.join("lisp");
                if sub.is_dir() {
                    command.arg("-L").arg(sub);
                }
            }
        }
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
    } else {
        command.args([
            "--eval",
            &format!("(message \"Loaded Emacs plugin: {name}\")"),
        ]);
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
        format!("Plugin {name} loaded in its host editor")
    } else {
        combined
    })
}

fn vim_escape_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "\\\\")
        .replace(' ', "\\ ")
        .replace('|', "\\|")
}

fn find_emacs_autoloads(root: &Path) -> Option<PathBuf> {
    fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("-autoloads.el"))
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

        let elpa_dir = base.join("dash-20240510.123");
        fs::create_dir_all(&elpa_dir).unwrap();
        fs::write(elpa_dir.join("dash.el"), "(provide 'dash)").unwrap();
        let (kind, entry) = detect_plugin(&elpa_dir, "dash-20240510.123");
        assert_eq!(kind, PluginKind::Emacs);
        assert_eq!(entry.as_deref(), Some("dash.el"));

        if has_binary("nvim") {
            let plugin = PluginInfo {
                name: "cool.nvim".to_owned(),
                kind: PluginKind::Neovim,
                path: nvim_dir.clone(),
                entrypoint: Some("lua/cool".to_owned()),
            };
            let out = run_plugin(&plugin, &[], None).unwrap();
            assert!(out.contains("Loaded Neovim module: cool"));
        }

        fs::remove_dir_all(base).unwrap();
    }
}

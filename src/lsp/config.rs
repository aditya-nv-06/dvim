use serde_json::Value;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) struct ServerConfig {
    pub(crate) program: String,
    pub(crate) args: Vec<String>,
    pub(crate) root_path: PathBuf,
}

pub(crate) fn is_supported(path: &Path) -> bool {
    std::env::var_os("DVIM_LSP_COMMAND").is_some()
        || default_server_for_path(path).is_some()
        || has_project_override(path)
}

pub(crate) fn resolve_server(path: &Path) -> io::Result<ServerConfig> {
    let root_path = project_root(path);
    let (program, args) = if let Ok(command) = std::env::var("DVIM_LSP_COMMAND") {
        let mut parts = command.split_whitespace();
        let program = parts
            .next()
            .ok_or_else(|| io::Error::other("DVIM_LSP_COMMAND is empty"))?
            .to_owned();
        let args = parts.map(str::to_owned).collect();
        (program, args)
    } else if let Some(config) = project_server_config(&root_path, path)? {
        config
    } else if let Some((program, args)) = default_server_for_path(path) {
        (program.to_owned(), args)
    } else {
        return Err(io::Error::other(
            "no default language server for this file type",
        ));
    };
    Ok(ServerConfig {
        program,
        args,
        root_path,
    })
}

pub(crate) fn setup_project(path: &Path) -> io::Result<PathBuf> {
    let root = project_root(path);
    let language = settings_language_key(path);
    let (program, args) = default_server_for_path(path).ok_or_else(|| {
        io::Error::other(format!(
            "no suggested language server for {}",
            path.display()
        ))
    })?;
    let dir = root.join(".dvim");
    std::fs::create_dir_all(&dir)?;
    let settings = dir.join("settings.json");
    let mut value = if settings.is_file() {
        let bytes = std::fs::read(&settings)?;
        serde_json::from_slice::<Value>(&bytes)
            .map_err(|error| io::Error::other(format!("invalid {}: {error}", settings.display())))?
    } else {
        serde_json::json!({})
    };
    if !value.is_object() {
        return Err(io::Error::other(
            ".dvim/settings.json must contain a JSON object",
        ));
    }
    if value.get("lsp").is_none() {
        value["lsp"] = serde_json::json!({});
    }
    if !value["lsp"].is_object() {
        return Err(io::Error::other(
            ".dvim/settings.json lsp must be an object",
        ));
    }
    value["lsp"][&language] = serde_json::json!({"command": program, "args": args});
    std::fs::write(
        &settings,
        serde_json::to_vec_pretty(&value).map_err(|error| io::Error::other(error.to_string()))?,
    )?;
    Ok(settings)
}

pub(crate) fn language_id(path: &Path) -> &'static str {
    if is_dockerfile(path) {
        return "dockerfile";
    }
    match ext_of(path).to_ascii_lowercase().as_str() {
        "rs" => "rust",
        "py" | "pyi" => "python",
        "go" => "go",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "cu" | "cuh" => "cuda-cpp",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "javascriptreact",
        "ts" => "typescript",
        "tsx" => "typescriptreact",
        "tf" | "tfvars" => "terraform",
        "yaml" | "yml" => "yaml",
        "sh" | "bash" | "zsh" => "shellscript",
        "json" | "jsonc" => "json",
        "toml" => "toml",
        "mojo" => "mojo",
        _ => "plaintext",
    }
}

pub(crate) fn friendly_stderr_hint(program: &str, stderr: &str) -> String {
    let trimmed = stderr.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if program == "rust-analyzer" && trimmed.contains("Unknown binary") {
        return ": rust-analyzer component not installed; run `rustup component add rust-analyzer` (or `:toolbox`)".to_owned();
    }
    format!(": {trimmed}")
}

fn ext_of(path: &Path) -> &str {
    path.extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
}

fn is_dockerfile(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    name.eq_ignore_ascii_case("Dockerfile")
        || name.starts_with("Dockerfile.")
        || ext_of(path).eq_ignore_ascii_case("dockerfile")
}

fn default_server_for_path(path: &Path) -> Option<(&'static str, Vec<String>)> {
    if is_dockerfile(path) {
        return Some(("docker-langserver", vec!["--stdio".to_owned()]));
    }
    match ext_of(path).to_ascii_lowercase().as_str() {
        // Core languages & AI/ML
        "rs" => Some(("rust-analyzer", Vec::new())),
        "py" | "pyi" => Some(("pyright-langserver", vec!["--stdio".to_owned()])),
        "mojo" => Some(("mojo-lsp-server", Vec::new())),
        "go" => Some(("gopls", Vec::new())),
        "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" | "cu" | "cuh" => {
            Some(("clangd", Vec::new()))
        }
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" => {
            Some(("typescript-language-server", vec!["--stdio".to_owned()]))
        }
        // DevOps & Configs
        "tf" | "tfvars" => Some(("terraform-ls", vec!["serve".to_owned()])),
        "yaml" | "yml" => Some(("yaml-language-server", vec!["--stdio".to_owned()])),
        "sh" | "bash" | "zsh" => Some(("bash-language-server", vec!["start".to_owned()])),
        "json" | "jsonc" => Some(("vscode-json-language-server", vec!["--stdio".to_owned()])),
        "toml" => Some(("taplo", vec!["lsp".to_owned(), "stdio".to_owned()])),
        _ => None,
    }
}

fn settings_language_key(path: &Path) -> String {
    if is_dockerfile(path) {
        return "dockerfile".to_owned();
    }
    match ext_of(path).to_ascii_lowercase().as_str() {
        "rs" => "rust",
        "py" | "pyi" => "python",
        "mojo" => "mojo",
        "go" => "go",
        "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" | "cu" | "cuh" => "cpp",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "ts" | "tsx" => "typescript",
        "tf" | "tfvars" => "terraform",
        "yaml" | "yml" => "yaml",
        "sh" | "bash" | "zsh" => "bash",
        "json" | "jsonc" => "json",
        "toml" => "toml",
        other => other,
    }
    .to_owned()
}

fn has_project_override(path: &Path) -> bool {
    let root = project_root(path);
    matches!(project_server_config(&root, path), Ok(Some(_)))
}

fn project_server_config(root: &Path, path: &Path) -> io::Result<Option<(String, Vec<String>)>> {
    let settings = root.join(".dvim/settings.json");
    if !settings.is_file() {
        return Ok(None);
    }
    let bytes = std::fs::read(&settings)?;
    let value: Value = serde_json::from_slice(&bytes)
        .map_err(|error| io::Error::other(format!("invalid {}: {error}", settings.display())))?;
    let language = settings_language_key(path);
    let Some(server) = value.pointer(&format!("/lsp/{language}")) else {
        return Ok(None);
    };
    let Some(command) = server.get("command").and_then(Value::as_str) else {
        return Err(io::Error::other(format!(
            ".dvim/settings.json: lsp.{language}.command must be a string"
        )));
    };
    let args = match server.get("args") {
        None => Vec::new(),
        Some(Value::Array(args)) => args
            .iter()
            .map(|arg| {
                arg.as_str().map(str::to_owned).ok_or_else(|| {
                    io::Error::other(format!(
                        ".dvim/settings.json: every lsp.{language}.args item must be a string"
                    ))
                })
            })
            .collect::<io::Result<Vec<_>>>()?,
        Some(_) => {
            return Err(io::Error::other(format!(
                ".dvim/settings.json: lsp.{language}.args must be an array"
            )))
        }
    };
    Ok(Some((command.to_owned(), args)))
}

fn project_root(path: &Path) -> PathBuf {
    let start_raw = path.parent().unwrap_or_else(|| Path::new("."));
    let start_canon = std::fs::canonicalize(start_raw).unwrap_or_else(|_| start_raw.to_path_buf());
    let root = start_canon
        .ancestors()
        .find(|directory| {
            [
                ".git",
                "Cargo.toml",
                "package.json",
                "pyproject.toml",
                "go.mod",
                "compile_commands.json",
                "main.tf",
                ".dvim",
            ]
            .iter()
            .any(|marker| directory.join(marker).exists())
        })
        .unwrap_or(&start_canon);
    std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

use std::io::{self, BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub(crate) struct ToolInfo {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) category: &'static str,
    pub(crate) executable: &'static str,
    pub(crate) extensions: &'static [&'static str],
    pub(crate) ext_label: &'static str,
    pub(crate) install_label: &'static str,
    pub(crate) install: Option<&'static [&'static str]>,
}

pub(crate) const TOOLS: &[ToolInfo] = &[
    // Core & AI/ML
    ToolInfo {
        id: "rust",
        name: "Rust",
        category: "Systems",
        executable: "rust-analyzer",
        extensions: &["rs"],
        ext_label: ".rs",
        install_label: "rustup component add rust-analyzer",
        install: Some(&["rustup", "component", "add", "rust-analyzer"]),
    },
    ToolInfo {
        id: "python",
        name: "Python / AI (Pyright)",
        category: "AI / ML",
        executable: "pyright-langserver",
        extensions: &["py", "pyi"],
        ext_label: ".py .pyi",
        install_label: "python3 -m pip install --user pyright",
        install: Some(&["python3", "-m", "pip", "install", "--user", "pyright"]),
    },
    ToolInfo {
        id: "ruff",
        name: "Python / AI (Ruff)",
        category: "AI / ML",
        executable: "ruff",
        extensions: &["py", "pyi"],
        ext_label: ".py .pyi (lint/fmt)",
        install_label: "python3 -m pip install --user ruff",
        install: Some(&["python3", "-m", "pip", "install", "--user", "ruff"]),
    },
    ToolInfo {
        id: "mojo",
        name: "Mojo AI",
        category: "AI / ML",
        executable: "mojo-lsp-server",
        extensions: &["mojo"],
        ext_label: ".mojo",
        install_label: "install Modular Mojo SDK (modular install mojo)",
        install: None,
    },
    ToolInfo {
        id: "cpp",
        name: "C / C++ / CUDA",
        category: "AI / Systems",
        executable: "clangd",
        extensions: &[
            "c", "h", "cc", "cpp", "cxx", "hpp", "hh", "hxx", "cu", "cuh",
        ],
        ext_label: ".c .cpp .cu .cuh",
        install_label: "install clangd with your system package manager",
        install: None,
    },
    ToolInfo {
        id: "typescript",
        name: "JavaScript / TypeScript",
        category: "Web / AI",
        executable: "typescript-language-server",
        extensions: &["js", "jsx", "mjs", "cjs", "ts", "tsx"],
        ext_label: ".js .jsx .ts .tsx",
        install_label: "npm install --global typescript-language-server typescript",
        install: Some(&[
            "npm",
            "install",
            "--global",
            "typescript-language-server",
            "typescript",
        ]),
    },
    ToolInfo {
        id: "go",
        name: "Go",
        category: "Backend",
        executable: "gopls",
        extensions: &["go"],
        ext_label: ".go",
        install_label: "go install golang.org/x/tools/gopls@latest",
        install: Some(&["go", "install", "golang.org/x/tools/gopls@latest"]),
    },
    // DevOps & Infra
    ToolInfo {
        id: "terraform",
        name: "Terraform / HCL",
        category: "DevOps",
        executable: "terraform-ls",
        extensions: &["tf", "tfvars"],
        ext_label: ".tf .tfvars",
        install_label: "install terraform-ls via system package manager or brew",
        install: None,
    },
    ToolInfo {
        id: "docker",
        name: "Docker",
        category: "DevOps",
        executable: "docker-langserver",
        extensions: &["dockerfile"],
        ext_label: "Dockerfile *.dockerfile",
        install_label: "npm install --global dockerfile-language-server-nodejs",
        install: Some(&[
            "npm",
            "install",
            "--global",
            "dockerfile-language-server-nodejs",
        ]),
    },
    ToolInfo {
        id: "yaml",
        name: "YAML / K8s / Actions",
        category: "DevOps",
        executable: "yaml-language-server",
        extensions: &["yaml", "yml"],
        ext_label: ".yaml .yml",
        install_label: "npm install --global yaml-language-server",
        install: Some(&["npm", "install", "--global", "yaml-language-server"]),
    },
    ToolInfo {
        id: "bash",
        name: "Bash / Shell",
        category: "DevOps",
        executable: "bash-language-server",
        extensions: &["sh", "bash", "zsh"],
        ext_label: ".sh .bash .zsh",
        install_label: "npm install --global bash-language-server",
        install: Some(&["npm", "install", "--global", "bash-language-server"]),
    },
    ToolInfo {
        id: "toml",
        name: "TOML (Taplo)",
        category: "DevOps",
        executable: "taplo",
        extensions: &["toml"],
        ext_label: ".toml",
        install_label: "cargo install taplo-cli --locked",
        install: Some(&["cargo", "install", "taplo-cli", "--locked"]),
    },
    ToolInfo {
        id: "json",
        name: "JSON / Schemas",
        category: "DevOps",
        executable: "vscode-json-language-server",
        extensions: &["json", "jsonc"],
        ext_label: ".json .jsonc",
        install_label: "npm install --global vscode-langservers-extracted",
        install: Some(&["npm", "install", "--global", "vscode-langservers-extracted"]),
    },
];

#[derive(Clone, Debug)]
pub(crate) enum ToolAvailability {
    Ready { version: String, path: String },
    ProxyOnly { path: String, note: String },
    NeedsCheck { path: String },
    Missing,
}

#[derive(Clone)]
pub(crate) struct ToolEntry {
    pub(crate) info: &'static ToolInfo,
    pub(crate) availability: ToolAvailability,
}

pub(crate) enum InstallEvent {
    Log(String),
    Finished {
        tool_id: &'static str,
        success: bool,
    },
}

pub(crate) struct ToolboxState {
    pub(crate) entries: Vec<ToolEntry>,
    pub(crate) selected: usize,
    pub(crate) installing: Option<&'static str>,
    pub(crate) log: Vec<String>,
    pub(crate) spinner_tick: usize,
    rx: Option<Receiver<InstallEvent>>,
    scanned: bool,
}

impl Default for ToolboxState {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolboxState {
    pub(crate) fn new() -> Self {
        let entries = TOOLS
            .iter()
            .map(|info| ToolEntry {
                info,
                availability: ToolAvailability::Missing,
            })
            .collect();
        Self {
            entries,
            selected: 0,
            installing: None,
            log: Vec::new(),
            spinner_tick: 0,
            rx: None,
            scanned: false,
        }
    }

    pub(crate) fn ensure_scanned(&mut self) {
        if !self.scanned {
            self.scan_all();
        }
    }

    pub(crate) fn scan_all(&mut self) {
        self.entries = TOOLS
            .iter()
            .map(|info| ToolEntry {
                info,
                availability: probe_tool(info),
            })
            .collect();
        self.scanned = true;
    }

    pub(crate) fn selected_entry(&self) -> Option<&ToolEntry> {
        self.entries.get(self.selected)
    }

    pub(crate) fn ready_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| matches!(e.availability, ToolAvailability::Ready { .. }))
            .count()
    }

    pub(crate) fn push_log(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    pub(crate) fn start_install_selected(&mut self) -> Result<&'static str, String> {
        if let Some(current) = self.installing {
            return Err(format!(
                "Already installing {current}; wait for it to finish"
            ));
        }
        let Some(entry) = self.selected_entry() else {
            return Err("No language server selected".to_owned());
        };
        let info = entry.info;
        let Some(cmd) = info.install else {
            let msg = format!(
                "{}: {} (system package manager required)",
                info.name, info.install_label
            );
            self.push_log(msg.clone());
            return Err(msg);
        };

        self.log.clear();
        self.push_log(format!("$ {}", cmd.join(" ")));
        self.installing = Some(info.id);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let tool_id = info.id;
        thread::spawn(move || {
            let spawned = Command::new(cmd[0])
                .args(&cmd[1..])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();
            let mut child = match spawned {
                Ok(child) => child,
                Err(error) => {
                    let _ = tx.send(InstallEvent::Log(format!("error: {error}")));
                    let _ = tx.send(InstallEvent::Finished {
                        tool_id,
                        success: false,
                    });
                    return;
                }
            };
            let tx_out = tx.clone();
            let out_handle = child.stdout.take().map(|stdout| {
                thread::spawn(move || {
                    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                        if tx_out.send(InstallEvent::Log(line)).is_err() {
                            break;
                        }
                    }
                })
            });
            let tx_err = tx.clone();
            let err_handle = child.stderr.take().map(|stderr| {
                thread::spawn(move || {
                    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                        if tx_err.send(InstallEvent::Log(line)).is_err() {
                            break;
                        }
                    }
                })
            });
            let success = child.wait().is_ok_and(|status| status.success());
            if let Some(h) = out_handle {
                let _ = h.join();
            }
            if let Some(h) = err_handle {
                let _ = h.join();
            }
            let _ = tx.send(InstallEvent::Finished { tool_id, success });
        });
        Ok(info.name)
    }

    pub(crate) fn poll(&mut self) -> Option<(&'static str, bool)> {
        if self.installing.is_some() {
            self.spinner_tick = self.spinner_tick.wrapping_add(1);
        }
        let mut finished = None;
        let mut disconnect = false;
        let mut logs = Vec::new();
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok(InstallEvent::Log(line)) => logs.push(line),
                    Ok(InstallEvent::Finished { tool_id, success }) => {
                        finished = Some((tool_id, success));
                        disconnect = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnect = true;
                        break;
                    }
                }
            }
        }
        for line in logs {
            self.push_log(line);
        }
        if disconnect {
            self.rx = None;
            self.installing = None;
        }
        if let Some((tool_id, success)) = finished {
            if success {
                self.push_log(format!(
                    "✓ Installed {tool_id}. Restarting matching buffers..."
                ));
            } else {
                self.push_log(format!("✗ Install failed for {tool_id}."));
            }
            self.scan_all();
        }
        finished
    }
}

pub(crate) fn matches_path(tool: &ToolInfo, path: &Path) -> bool {
    if tool.id == "docker" {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name.eq_ignore_ascii_case("Dockerfile") || name.starts_with("Dockerfile.") {
            return true;
        }
    }
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            tool.extensions
                .iter()
                .any(|candidate| ext.eq_ignore_ascii_case(candidate))
        })
}

pub(crate) fn install(name: &str) -> io::Result<String> {
    let aliases: &[(&str, &str)] = &[
        ("rust", "rust"),
        ("python", "python"),
        ("ruff", "ruff"),
        ("mojo", "mojo"),
        ("typescript", "typescript"),
        ("javascript", "typescript"),
        ("js", "typescript"),
        ("ts", "typescript"),
        ("go", "go"),
        ("c", "cpp"),
        ("cpp", "cpp"),
        ("cuda", "cpp"),
        ("clangd", "cpp"),
        ("terraform", "terraform"),
        ("tf", "terraform"),
        ("docker", "docker"),
        ("dockerfile", "docker"),
        ("yaml", "yaml"),
        ("yml", "yaml"),
        ("k8s", "yaml"),
        ("bash", "bash"),
        ("sh", "bash"),
        ("toml", "toml"),
        ("json", "json"),
    ];
    let canonical = aliases
        .iter()
        .find(|(alias, _)| *alias == name.to_ascii_lowercase())
        .map(|(_, canonical)| *canonical)
        .ok_or_else(|| {
            io::Error::other(
                "choose rust, python, ruff, typescript, go, docker, yaml, bash, toml, or json",
            )
        })?;
    let tool = TOOLS
        .iter()
        .find(|tool| tool.id == canonical)
        .ok_or_else(|| io::Error::other("unknown language tool"))?;
    let Some(install) = tool.install else {
        return Err(io::Error::other(tool.install_label));
    };
    let output = Command::new(install[0]).args(&install[1..]).output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        return Err(io::Error::other(if detail.is_empty() {
            format!("installer exited with {}", output.status)
        } else {
            detail
        }));
    }
    Ok(format!(
        "{} language server installed. Restart it with :lsp",
        tool.name
    ))
}

fn find_in_path(executable: &str) -> Option<String> {
    let paths = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&paths) {
        let candidate = directory.join(executable);
        if candidate.is_file() {
            return Some(candidate.display().to_string());
        }
    }
    None
}

fn probe_tool(tool: &ToolInfo) -> ToolAvailability {
    let Some(path) = find_in_path(tool.executable) else {
        return ToolAvailability::Missing;
    };
    match Command::new(tool.executable).arg("--version").output() {
        Ok(output) if output.status.success() => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let version = stdout
                .lines()
                .next()
                .unwrap_or("installed")
                .trim()
                .to_owned();
            ToolAvailability::Ready { version, path }
        }
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if tool.executable == "rust-analyzer" && stderr.contains("Unknown binary") {
                ToolAvailability::ProxyOnly {
                    path,
                    note: "rustup proxy only; component not installed".to_owned(),
                }
            } else {
                ToolAvailability::NeedsCheck { path }
            }
        }
        Err(_) => ToolAvailability::Missing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_path_checks_core_devops_and_ai_extensions() {
        let rust = TOOLS.iter().find(|t| t.id == "rust").unwrap();
        assert!(matches_path(rust, Path::new("src/main.rs")));

        let cpp = TOOLS.iter().find(|t| t.id == "cpp").unwrap();
        assert!(matches_path(cpp, Path::new("kernel.cu")));

        let docker = TOOLS.iter().find(|t| t.id == "docker").unwrap();
        assert!(matches_path(docker, Path::new("Dockerfile")));
        assert!(matches_path(docker, Path::new("api.dockerfile")));

        let tf = TOOLS.iter().find(|t| t.id == "terraform").unwrap();
        assert!(matches_path(tf, Path::new("infra/main.tf")));
    }

    #[test]
    fn toolbox_scan_populates_all_tools() {
        let mut state = ToolboxState::new();
        state.scan_all();
        assert_eq!(state.entries.len(), TOOLS.len());
        assert!(state.scanned);
    }
}

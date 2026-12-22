use std::io;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AiProvider {
    Codex,
    Copilot,
    Claude,
    OpenCode,
}

impl AiProvider {
    pub(crate) const ALL: [Self; 4] = [Self::Codex, Self::Copilot, Self::Claude, Self::OpenCode];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Copilot => "GitHub Copilot",
            Self::Claude => "Claude Code",
            Self::OpenCode => "OpenCode",
        }
    }

    pub(crate) fn binary(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Copilot => "copilot",
            Self::Claude => "claude",
            Self::OpenCode => "opencode",
        }
    }

    pub(crate) fn login_args(self) -> &'static [&'static str] {
        match self {
            Self::Codex => &["login"],
            Self::Copilot => &["login"],
            Self::Claude => &["auth", "login"],
            Self::OpenCode => &["auth", "login"],
        }
    }

    fn prompt_args(self, prompt: &str) -> Vec<String> {
        match self {
            Self::Codex => vec![
                "exec".into(),
                "--ephemeral".into(),
                "--sandbox".into(),
                "read-only".into(),
                "--skip-git-repo-check".into(),
                prompt.to_owned(),
            ],
            Self::Copilot => vec![
                "-s".into(),
                "-p".into(),
                prompt.to_owned(),
                "--no-ask-user".into(),
            ],
            Self::Claude => vec![
                "-p".into(),
                "--tools".into(),
                String::new(),
                prompt.to_owned(),
            ],
            Self::OpenCode => vec![
                "run".into(),
                "--agent".into(),
                "plan".into(),
                prompt.to_owned(),
            ],
        }
    }

    pub(crate) fn available(self) -> bool {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|directory| directory.join(self.binary()).is_file())
        })
    }
}

#[derive(Clone)]
pub(crate) struct AiMessage {
    pub(crate) role: &'static str,
    pub(crate) text: String,
}

pub(crate) struct AiChatState {
    pub(crate) provider: AiProvider,
    pub(crate) messages: Vec<AiMessage>,
    pub(crate) input: String,
    pub(crate) status: String,
    pub(crate) proposed_file: Option<String>,
    pub(crate) target_buffer: Option<usize>,
    rx: Option<Receiver<io::Result<String>>>,
}

impl Default for AiChatState {
    fn default() -> Self {
        Self {
            provider: AiProvider::Codex,
            messages: Vec::new(),
            input: String::new(),
            status: "Choose a provider and ask a question".to_owned(),
            proposed_file: None,
            target_buffer: None,
            rx: None,
        }
    }
}

impl AiChatState {
    pub(crate) fn cycle_provider(&mut self, direction: isize) {
        if self.rx.is_some() {
            return;
        }
        let len = AiProvider::ALL.len() as isize;
        let current = AiProvider::ALL
            .iter()
            .position(|provider| *provider == self.provider)
            .unwrap_or(0) as isize;
        self.provider = AiProvider::ALL[((current + direction + len) % len) as usize];
    }

    pub(crate) fn submit(
        &mut self,
        prompt: &str,
        cwd: Option<&Path>,
        buffer: Option<(usize, &str, &str)>,
    ) {
        if self.rx.is_some() {
            self.status = "Wait for the current request to finish".to_owned();
            return;
        }
        if !self.provider.available() {
            self.status = format!(
                "{} CLI is not installed or not on PATH",
                self.provider.name()
            );
            return;
        }
        let mut full_prompt = String::from(
            "You are answering inside Dvim, a terminal editor. Give a helpful, concise response. \
             If asked to edit the active file, return the complete updated file in one fenced code block \
             and do not omit unchanged lines. Do not use tools or modify disk files.\n\n",
        );
        for message in self
            .messages
            .iter()
            .rev()
            .take(8)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            full_prompt.push_str(message.role);
            full_prompt.push_str(":\n");
            full_prompt.push_str(&message.text);
            full_prompt.push_str("\n\n");
        }
        if let Some((buffer_id, path, text)) = buffer {
            self.target_buffer = Some(buffer_id);
            full_prompt.push_str("Active buffer (complete contents):\n");
            full_prompt.push_str("Path: ");
            full_prompt.push_str(path);
            full_prompt.push_str("\n```\n");
            full_prompt.push_str(text);
            full_prompt.push_str("\n```\n\n");
        } else {
            self.target_buffer = None;
        }
        full_prompt.push_str("User:\n");
        full_prompt.push_str(prompt);
        self.messages.push(AiMessage {
            role: "You",
            text: prompt.to_owned(),
        });
        self.status = format!("{} is thinking…", self.provider.name());
        let provider = self.provider;
        let prompt = full_prompt;
        let cwd = cwd.map(Path::to_path_buf);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let result = run_prompt(provider, &prompt, cwd.as_deref());
            let _ = tx.send(result);
        });
        self.input.clear();
        self.proposed_file = None;
    }

    pub(crate) fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
                self.status = "AI provider process ended unexpectedly".to_owned();
                return;
            }
        };
        self.rx = None;
        match result {
            Ok(text) => {
                self.proposed_file = extract_code_block(&text);
                self.messages.push(AiMessage {
                    role: self.provider.name(),
                    text,
                });
                self.status = if self.proposed_file.is_some() {
                    "Code block ready · press a to apply it to the active buffer".to_owned()
                } else {
                    "Reply received".to_owned()
                };
            }
            Err(error) => self.status = format!("{}: {error}", self.provider.name()),
        }
    }
}

fn run_prompt(provider: AiProvider, prompt: &str, cwd: Option<&Path>) -> io::Result<String> {
    let mut command = Command::new(provider.binary());
    command.args(provider.prompt_args(prompt));
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let output = command.output().map_err(|error| {
        io::Error::other(format!("could not start {}: {error}", provider.binary()))
    })?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if !output.status.success() {
        return Err(io::Error::other(if stderr.is_empty() {
            if stdout.is_empty() {
                format!("provider exited with {}", output.status)
            } else {
                stdout
            }
        } else {
            stderr
        }));
    }
    Ok(if stdout.is_empty() { stderr } else { stdout })
}

fn extract_code_block(text: &str) -> Option<String> {
    let mut in_block = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if !in_block {
            if line.trim_start().starts_with("```") {
                in_block = true;
            }
        } else if line.trim_start().starts_with("```") {
            if !lines.is_empty() {
                return Some(lines.join("\n"));
            }
        } else {
            lines.push(line.to_owned());
        }
    }
    None
}

pub(crate) fn login_command(provider: AiProvider) -> (&'static str, &'static [&'static str]) {
    (provider.binary(), provider.login_args())
}

use super::{Editor, Mode, Overlay};
use crate::layout::SplitDirection;
use std::path::Path;

impl Editor {
    pub(crate) fn execute_command(&mut self, input: &str) {
        let command = input.trim();
        self.mode = Mode::Normal;
        self.command.clear();

        if self.command_prefix == "Open file: " {
            self.command_prefix = ":".to_owned();
            if !command.is_empty() {
                self.open_file(Path::new(command));
            }
            return;
        }
        if self.command_prefix == "Save as: " {
            self.command_prefix = ":".to_owned();
            self.save_active(Some(command));
            return;
        }
        if self.command_prefix == "Git commit message: " {
            self.command_prefix = ":".to_owned();
            if !command.is_empty() {
                match crate::git::commit(command) {
                    Ok(_) => {
                        self.message = format!("Committed: {command}");
                        self.open_git_ui();
                    }
                    Err(err) => self.message = format!("Git commit: {err}"),
                }
            }
            return;
        }
        if self.command_prefix == "Install plugin (url or owner/repo): " {
            self.command_prefix = ":".to_owned();
            if !command.is_empty() {
                let mut parts = command.split_whitespace();
                if let Some(url) = parts.next() {
                    let name = parts.next();
                    match crate::extensions::install(url, name) {
                        Ok(msg) => {
                            self.message = msg;
                            self.open_extensions_overlay();
                        }
                        Err(err) => self.message = format!("Plugins: {err}"),
                    }
                }
            }
            return;
        }
        if self.command_prefix == "M-x " {
            self.command_prefix = ":".to_owned();
            if command == "find-file" {
                self.start_picker();
                return;
            }
            let mapped = match command {
                "save-buffer" | "save" => "w",
                "save-buffers-kill-terminal" => "wqa",
                "quit" => "q",
                "switch-to-buffer" | "list-buffers" => "ls",
                "kill-buffer" => "bd",
                "split-window-below" => "split",
                "split-window-right" => "vsplit",
                "delete-window" => "close",
                "delete-other-windows" => "only",
                "other-window" => "wincmd w",
                "new-tab" => "tabnew",
                "next-tab" => "tabnext",
                "prev-tab" => "tabprev",
                "close-tab" => "tabclose",
                "file-tree" | "toggle-tree" => "NvimTreeToggle",
                "lsp-manager" => "toolbox",
                "jobs" | "background-jobs" => "jobs",
                "themes" | "change-theme" => "themes",
                "toggle-fold" => "za",
                "toggle-line-numbers" => "numbers",
                "lsp-hover" => "hover",
                "lsp-definition" => "definition",
                "lsp-references" => "references",
                "lsp-completion" => "completion",
                "lsp-signature" => "signature",
                "lsp-diagnostics" => "diagnostics",
                "lsp-format" => "format",
                "lsp-actions" => "actions",
                "lsp-semantic" => "semantic",
                "lsp-inlay" => "inlay",
                other => other,
            };
            self.execute_command(mapped);
            return;
        }

        match command {
            // File & quit commands
            "w" | "write" => self.save_active(None),
            "wa" | "wall" => match self.save_all_buffers() {
                Ok(count) => {
                    if self.any_dirty() {
                        self.message = format!(
                            "Saved {count} buffer(s); unnamed scratch buffer(s) still unsaved"
                        );
                    } else if count == 0 {
                        self.message = "All buffers up to date".to_owned();
                    } else {
                        self.message = format!("Written {count} buffer(s)");
                    }
                }
                Err(err) => self.message = err,
            },
            "wq" | "x" => {
                let had_path = self.active_path().is_some();
                self.save_active(None);
                if had_path && !self.active_dirty() {
                    self.close_active_window(false);
                }
            }
            "wqa" | "xa" => match self.save_all_buffers() {
                Ok(_) => {
                    if self.any_dirty() {
                        self.message =
                            "Some scratch buffers are unsaved; save them or use :qa!".to_owned();
                    } else {
                        self.quit = true;
                    }
                }
                Err(err) => self.message = err,
            },
            "q" | "quit" => self.close_active_window(false),
            "q!" | "quit!" => self.close_active_window(true),
            "qa" | "qall" => {
                if self.any_dirty() {
                    self.message = "Unsaved buffers. Use :qa! or :wqa".to_owned();
                } else {
                    self.quit = true;
                }
            }
            "qa!" | "qall!" => {
                self.force_quit = true;
                self.quit = true;
            }

            // Buffer commands
            "ls" | "buffers" => self.open_buffer_list(),
            "bn" | "bnext" => self.cycle_buffer(1),
            "bp" | "bprev" | "bprevious" => self.cycle_buffer(-1),
            "bd" | "bdelete" => self.delete_buffer(self.active_buffer_id(), false),
            "bd!" | "bdelete!" => self.delete_buffer(self.active_buffer_id(), true),
            "enew" | "newbuf" => self.new_scratch_buffer(),

            // Tab commands
            "tabnew" | "tabe" | "tabedit" => self.new_tab(None),
            "tabn" | "tabnext" => self.cycle_tab(1),
            "tabp" | "tabprev" | "tabprevious" => self.cycle_tab(-1),
            "tabc" | "tabclose" => self.close_tab(false),
            "tabo" | "tabonly" => self.keep_only_tab(),

            // Window / pane commands
            "sp" | "split" => self.split_active_window(SplitDirection::Horizontal),
            "vsp" | "vsplit" => self.split_active_window(SplitDirection::Vertical),
            "close" | "clo" => self.close_active_window(false),
            "only" | "on" => self.keep_only_active_window(),
            "wincmd w" => self.cycle_window(),
            "wincmd =" => self.equalize_windows(),

            // Display / editing
            "numbers" | "set number" | "set nu" => {
                self.show_numbers = true;
                self.message = "Line numbers on".to_owned();
            }
            "nonumbers" | "set nonumber" | "set nonu" => {
                self.show_numbers = false;
                self.message = "Line numbers off".to_owned();
            }
            "help" | "h" => self.overlay = Some(Overlay::Help),
            "find" | "files" | "Files" => self.start_picker(),
            "undo" => self.undo(),
            "redo" => self.redo(),
            "nohl" => {
                self.search_term.clear();
                self.message = "Search cleared".to_owned();
            }

            // LSP / IntelliSense
            "lsp restart" => {
                let id = self.active_buffer_id();
                if self.active_path().is_some() {
                    self.start_lsp_for_buffer(id);
                    self.message = self.active_buf().lsp_status.clone().unwrap_or_else(|| {
                        "No language server is configured for this file".to_owned()
                    });
                } else {
                    self.message = "Open a source file before restarting its LSP server".to_owned();
                }
            }
            "lsp status" => {
                self.message = self
                    .active_buf()
                    .lsp_status
                    .clone()
                    .unwrap_or_else(|| "No LSP server is active for this buffer".to_owned());
            }
            "lsp health" => self.open_lsp_health(),
            "ai" | "chat" => self.open_ai_chat(),
            "ai auth" | "ai login" => self.open_ai_auth(),
            "api" | "apitest" | "request" => self.open_api_tester(),
            "lsp" => {
                let buf_id = self.active_buffer_id();
                if self.active_path().is_some() {
                    self.start_lsp_for_buffer(buf_id);
                    if let Some(status) = self.active_buf().lsp_status.clone() {
                        self.message = status;
                    }
                } else {
                    self.message = "Open a source file to start an LSP server".to_owned();
                }
            }
            "hover" => self.request_hover(),
            "diagnostics" | "diag" => self.show_diagnostics(),
            "definition" | "def" => self.request_definition(),
            "references" | "refs" => self.request_references(),
            "completion" | "complete" => self.request_completion(None, false),
            "signature" | "sig" => self.request_signature(),
            "format" | "fmt" => self.request_format(),
            "semantic" => self.request_semantic_tokens(),
            "inlay" => self.toggle_or_request_inlay_hints(),
            "codeaction" | "actions" => self.request_code_actions(),

            // Project tools, jobs & themes
            "toolbox" | "tools" | "mason" | "lsp manager" => self.open_toolbox(),
            "keymaps" | "keymap" => self.open_keymaps(),
            "project setup" => {
                if let Some(path) = self.active_path() {
                    match crate::lsp::config::setup_project(&path) {
                        Ok(settings) => {
                            self.message =
                                format!("Project LSP settings written to {}", settings.display());
                            self.start_lsp_for_buffer(self.active_buffer_id());
                        }
                        Err(error) => self.message = format!("Project setup: {error}"),
                    }
                } else {
                    self.message = "Open a source file before running :project setup".to_owned();
                }
            }
            "profile list" => {
                let active = crate::user_state::active_profile_name()
                    .unwrap_or_else(|| "all installed plugins".to_owned());
                self.message = format!(
                    "Profiles: {} · active: {active}",
                    crate::user_state::profile_names().join(", ")
                );
            }
            "jobs" | "bg" => self.open_jobs_overlay(),
            "themes" | "theme" => self.open_theme_picker(),
            "NvimTreeToggle" | "tree" => self.toggle_file_tree(),
            "NvimTreeFocus" => self.focus_file_tree(),
            "formatonsave" | "set formatonsave" => {
                self.format_on_save = !self.format_on_save;
                self.message = format!(
                    "Format on save {}",
                    if self.format_on_save { "on" } else { "off" }
                );
            }
            "za" => self.toggle_fold_at_cursor(),
            "zM" => self.close_all_folds(),
            "zR" => self.open_all_folds(),
            "extensions" | "ext" | "plugins" => self.open_extensions_overlay(),
            "gs" | "G" | "Git" | "git status" => self.open_git_ui(),
            "gd" | "git diff" => {
                self.open_output_buffer("[git diff]", crate::git::diff());
            }

            // Parameterized commands
            _ if command.starts_with("filter! ") => {
                self.filter_lines(&command[8..], true);
            }
            _ if command.starts_with("vfilter ") => {
                self.filter_lines(&command[8..], true);
            }
            _ if command.starts_with("filter ") => {
                self.filter_lines(&command[7..], false);
            }
            _ if command == "filter" || command == "filter!" => {
                self.message =
                    "Usage: :filter <pattern> or :filter! <pattern> (exclude)".to_owned();
            }
            _ if command.starts_with("occur ") || command.starts_with("grep ") => {
                let pat = command.split_once(' ').map(|(_, r)| r).unwrap_or("");
                self.occur_lines(pat);
            }
            _ if command.starts_with('!') => {
                let raw = command[1..].trim();
                if let Some(bg_cmd) = raw.strip_suffix('&') {
                    self.run_shell_command(bg_cmd, true);
                } else {
                    self.run_shell_command(raw, false);
                }
            }
            _ if command.starts_with("bg ") => {
                self.run_shell_command(&command[3..], true);
            }
            _ if command.starts_with("serve ") => {
                self.run_shell_command(&command[6..], true);
            }
            _ if command.starts_with("sh ") || command.starts_with("shell ") => {
                let cmd = command.split_once(' ').map(|(_, rest)| rest).unwrap_or("");
                self.run_shell_command(cmd, false);
            }
            _ if command.starts_with("theme ") => self.set_theme(&command[6..]),
            _ if command.starts_with("profile save ") => {
                let name = command[13..].trim();
                let plugins: Vec<String> = crate::extensions::list_plugins()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|plugin| plugin.name)
                    .collect();
                self.message = match crate::user_state::save_profile(name, &plugins) {
                    Ok(()) => format!("Saved plugin profile {name} ({} plugins)", plugins.len()),
                    Err(error) => format!("Plugin profile: {error}"),
                };
            }
            _ if command.starts_with("profile use ") => {
                let name = command[12..].trim();
                self.message = match crate::user_state::activate_profile(Some(name)) {
                    Ok(()) => format!("Activated plugin profile {name}"),
                    Err(error) => format!("Plugin profile: {error}"),
                };
            }
            "profile off" => {
                self.message = match crate::user_state::activate_profile(None) {
                    Ok(()) => "Showing all installed plugins".to_owned(),
                    Err(error) => format!("Plugin profile: {error}"),
                };
            }
            _ if command.starts_with("plugins update ") => {
                let name = command[15..].trim();
                if name == "all" {
                    self.message = crate::extensions::list_plugins()
                        .unwrap_or_default()
                        .iter()
                        .map(|plugin| match crate::extensions::update(&plugin.name) {
                            Ok(message) => message,
                            Err(error) => format!("{}: {error}", plugin.name),
                        })
                        .collect::<Vec<_>>()
                        .join(" · ");
                } else {
                    self.message = match crate::extensions::update(name) {
                        Ok(message) => message,
                        Err(error) => format!("Plugin update: {error}"),
                    };
                }
            }
            _ if command.starts_with("plugins check ") => {
                let name = command[14..].trim();
                self.message = if name == "all" {
                    crate::extensions::list_plugins()
                        .unwrap_or_default()
                        .iter()
                        .map(
                            |plugin| match crate::extensions::check_update(&plugin.name) {
                                Ok(message) => message,
                                Err(error) => format!("{}: {error}", plugin.name),
                            },
                        )
                        .collect::<Vec<_>>()
                        .join(" · ")
                } else {
                    match crate::extensions::check_update(name) {
                        Ok(message) => message,
                        Err(error) => format!("Plugin update check: {error}"),
                    }
                };
            }
            _ if command.starts_with("ai ask ") => {
                self.open_ai_chat();
                self.ai_chat.input = command[7..].to_owned();
                self.send_ai_prompt();
                self.overlay = Some(Overlay::AiChat);
            }
            _ if command.starts_with("map ") => {
                let mut parts = command[4..].trim().splitn(2, char::is_whitespace);
                let key = parts.next().unwrap_or("");
                let action = parts.next().unwrap_or("").trim();
                let mut chars = key.chars();
                if let (Some(ch), true) = (chars.next(), chars.next().is_none()) {
                    if action.is_empty() {
                        self.message = "Usage: :map <single-key> <Dvim command>".to_owned();
                    } else {
                        self.custom_keymaps.insert(ch, action.to_owned());
                        self.message = match crate::user_state::save_keymaps(&self.custom_keymaps) {
                            Ok(()) => format!("Mapped {ch} to :{action}"),
                            Err(error) => format!("Could not save keymap: {error}"),
                        };
                    }
                } else {
                    self.message = "Keymaps use one character per key".to_owned();
                }
            }
            _ if command.starts_with("unmap ") => {
                let key = command[6..].trim();
                let mut chars = key.chars();
                if let (Some(ch), true) = (chars.next(), chars.next().is_none()) {
                    self.custom_keymaps.remove(&ch);
                    self.message = match crate::user_state::save_keymaps(&self.custom_keymaps) {
                        Ok(()) => format!("Removed mapping for {ch}"),
                        Err(error) => format!("Could not save keymap: {error}"),
                    };
                } else {
                    self.message = "Usage: :unmap <single-key>".to_owned();
                }
            }
            _ if command.starts_with("tabnew ") || command.starts_with("tabedit ") => {
                let target = command
                    .split_once(' ')
                    .map(|(_, rest)| rest.trim())
                    .unwrap_or("");
                if target.is_empty() {
                    self.new_tab(None);
                } else {
                    self.new_tab(Some(Path::new(target)));
                }
            }
            _ if command.starts_with("tab ") => {
                let target = command[4..].trim();
                if let Ok(n) = target.parse::<usize>() {
                    if n >= 1 {
                        self.goto_tab(n - 1);
                    }
                } else {
                    self.message = "Usage: :tab <number>".to_owned();
                }
            }
            _ if command.starts_with("w ") => self.save_active(Some(command[2..].trim())),
            _ if command.starts_with("sp ") || command.starts_with("split ") => {
                let target = command
                    .split_once(' ')
                    .map(|(_, rest)| rest.trim())
                    .unwrap_or("");
                self.split_active_window(SplitDirection::Horizontal);
                if !target.is_empty() {
                    self.open_file(Path::new(target));
                }
            }
            _ if command.starts_with("vsp ") || command.starts_with("vsplit ") => {
                let target = command
                    .split_once(' ')
                    .map(|(_, rest)| rest.trim())
                    .unwrap_or("");
                self.split_active_window(SplitDirection::Vertical);
                if !target.is_empty() {
                    self.open_file(Path::new(target));
                }
            }
            _ if command.starts_with("b ") || command.starts_with("buffer ") => {
                let target = command
                    .split_once(' ')
                    .map(|(_, rest)| rest.trim())
                    .unwrap_or("");
                if let Ok(id) = target.parse::<usize>() {
                    if self.buffer(id).is_some() {
                        self.switch_active_window_to_buffer(id);
                        self.message = format!("Buffer {}", self.active_buf().display_name());
                    } else {
                        self.message = format!("No buffer with id {id}");
                    }
                } else if let Some(buf_id) = self
                    .buffers
                    .iter()
                    .find(|b| b.title.to_lowercase().contains(&target.to_lowercase()))
                    .map(|b| b.id)
                {
                    self.switch_active_window_to_buffer(buf_id);
                    self.message = format!("Buffer {}", self.active_buf().display_name());
                } else {
                    self.message = format!("No buffer matching: {target}");
                }
            }
            _ if command.starts_with("e ") || command.starts_with("edit ") => {
                if let Some((_, name)) = command.split_once(' ') {
                    self.open_file(Path::new(name.trim()));
                }
            }
            _ if command.starts_with("toolbox install ") => {
                let name = command[16..].trim();
                match crate::toolbox::install(name) {
                    Ok(message) => self.message = message,
                    Err(error) => self.message = format!("Toolbox: {error}"),
                }
            }
            _ if command.starts_with("rename ") => {
                let name = command[7..].trim().to_owned();
                self.request_rename(&name);
            }
            _ if command.starts_with("action ") => {
                let index = command[7..]
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1));
                if let Some(action) =
                    index.and_then(|i| self.active_buf().lsp_actions.get(i).cloned())
                {
                    self.apply_code_action(&action);
                } else {
                    self.message = "Choose an action number from :actions".to_owned();
                }
            }
            _ if command.starts_with("extensions install ")
                || command.starts_with("plugins install ")
                || command.starts_with("nvim install ")
                || command.starts_with("emacs install ") =>
            {
                let rest = command
                    .split_once(" install ")
                    .map(|(_, r)| r)
                    .unwrap_or("");
                let mut parts = rest.split_whitespace();
                let url = parts.next();
                let name = parts.next();
                match url {
                    Some(url) => match crate::extensions::install(url, name) {
                        Ok(message) => self.message = message,
                        Err(error) => self.message = format!("Plugins: {error}"),
                    },
                    None => {
                        self.message =
                            "Usage: :plugins install <git-url|owner/repo> [name]".to_owned()
                    }
                }
            }
            _ if command.starts_with("extensions remove ")
                || command.starts_with("plugins remove ") =>
            {
                let rest = command.split_once(" remove ").map(|(_, r)| r).unwrap_or("");
                match crate::extensions::remove(rest.trim()) {
                    Ok(message) => self.message = message,
                    Err(error) => self.message = format!("Plugins: {error}"),
                }
            }
            _ if command.starts_with("extensions run ")
                || command.starts_with("plugins run ")
                || command.starts_with("nvim ")
                || command.starts_with("emacs ") =>
            {
                let rest = if let Some((_, r)) = command.split_once(" run ") {
                    r
                } else {
                    command.split_once(' ').map(|(_, r)| r).unwrap_or("")
                };
                let mut parts = rest.split_whitespace();
                if let Some(name) = parts.next() {
                    let path = self.active_path();
                    let buffer_text = self.active_buf().text();
                    let result = crate::extensions::run_with_buffer(
                        name,
                        &parts.collect::<Vec<_>>(),
                        path.as_deref(),
                        &buffer_text,
                    )
                    .map(|(output, updated)| {
                        if let Some(text) = updated {
                            self.apply_plugin_buffer(&text);
                        }
                        output
                    });
                    self.open_output_buffer(&format!("[plugin:{name}]"), result);
                } else {
                    self.message = "Usage: :plugins run <name> [args...]".to_owned();
                }
            }
            _ if command.starts_with("git ") => match command[4..].trim() {
                "status" => self.open_git_ui(),
                "diff" => self.open_output_buffer("[git diff]", crate::git::diff()),
                _ => self.message = "Supported Git commands: status, diff".to_owned(),
            },
            "" => {}
            _ => self.message = format!("Unknown command: {command}"),
        }
        if self.mode != Mode::Command {
            self.command_prefix = ":".to_owned();
        }
    }
}

use super::{Editor, Mode, Overlay};
use crate::input::Key;
use crate::layout::SplitDirection;
use std::path::{Path, PathBuf};

impl Editor {
    pub(super) fn handle_key(&mut self, key: Key) {
        // When completion menu is open in Insert mode, route navigation/accept keys to it
        // while letting normal typing continue to edit the buffer and filter the menu.
        if matches!(self.overlay, Some(Overlay::Completion(_))) {
            if self.handle_completion_key(key) {
                return;
            }
        } else if self.overlay.is_some() {
            self.handle_overlay_key(key);
            return;
        }

        if self.dashboard {
            self.handle_dashboard(key);
            return;
        }
        if self.mode == Mode::Normal {
            if let Key::Char(ch) = key {
                if let Some(command) = self.custom_keymaps.get(&ch).cloned() {
                    self.execute_command(&command);
                    return;
                }
            }
        }
        if self.tree_focused && self.mode == Mode::Normal {
            self.handle_tree_key(key);
            return;
        }
        if key == Key::AltX && self.mode == Mode::Normal {
            self.begin_prompt("M-x ");
            return;
        }
        if self.mode == Mode::Normal && self.active_buf().is_browser() {
            self.handle_browser_key(key);
            self.clamp_active();
            return;
        }
        match self.mode {
            Mode::Insert => self.handle_insert(key),
            Mode::Normal => self.handle_normal(key),
            Mode::Visual => self.handle_visual(key),
            Mode::Command => self.handle_command_input(key),
        }
        self.clamp_active();
    }

    fn handle_completion_key(&mut self, key: Key) -> bool {
        match key {
            Key::Escape => {
                self.overlay = None;
                true
            }
            Key::Up | Key::Ctrl('p') => {
                if let Some(Overlay::Completion(menu)) = self.overlay.as_mut() {
                    menu.selected = menu.selected.saturating_sub(1);
                }
                true
            }
            Key::Down | Key::Ctrl('n') => {
                if let Some(Overlay::Completion(menu)) = self.overlay.as_mut() {
                    let max = menu.filtered().len().saturating_sub(1);
                    menu.selected = (menu.selected + 1).min(max);
                }
                true
            }
            Key::Enter | Key::Tab => {
                self.accept_completion();
                true
            }
            Key::Backspace => {
                self.backspace();
                self.refresh_completion_filter();
                true
            }
            Key::Char(ch) if ch.is_alphanumeric() || ch == '_' => {
                self.insert_char(ch);
                self.refresh_completion_filter();
                true
            }
            _ => {
                self.overlay = None;
                false
            }
        }
    }

    fn refresh_completion_filter(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        let (start_col, prefix) = self.active_buf().word_prefix_at(row, col);
        let close = if let Some(Overlay::Completion(menu)) = self.overlay.as_mut() {
            if start_col != menu.start_col {
                true
            } else {
                menu.prefix = prefix;
                menu.selected = 0;
                menu.filtered().is_empty()
            }
        } else {
            false
        };
        if close {
            self.overlay = None;
        }
    }

    fn handle_overlay_key(&mut self, key: Key) {
        let Some(mut overlay) = self.overlay.take() else {
            return;
        };
        let mut keep = true;
        match &mut overlay {
            Overlay::Help => {
                keep = false;
                self.message.clear();
            }
            Overlay::LspHealth | Overlay::Keymaps => {
                keep = false;
            }
            Overlay::AiChat => match key {
                Key::Tab | Key::Right => self.ai_chat.cycle_provider(1),
                Key::BackTab | Key::Left => self.ai_chat.cycle_provider(-1),
                Key::Enter => {
                    if !self.ai_chat.input.trim().is_empty() {
                        self.send_ai_prompt();
                    }
                }
                Key::Backspace => {
                    self.ai_chat.input.pop();
                }
                Key::Char('a') if self.ai_chat.input.is_empty() => self.apply_ai_proposal(),
                Key::Char('A') if self.ai_chat.input.is_empty() => {
                    self.open_ai_auth();
                    keep = false;
                }
                Key::Escape | Key::Ctrl('c') => keep = false,
                Key::Char(ch) => self.ai_chat.input.push(ch),
                _ => {}
            },
            Overlay::AiAuth { selected } => {
                let providers = crate::ai::AiProvider::ALL;
                match key {
                    Key::Char('j') | Key::Down => {
                        *selected = (*selected + 1).min(providers.len().saturating_sub(1));
                    }
                    Key::Char('k') | Key::Up => *selected = selected.saturating_sub(1),
                    Key::Enter | Key::Char('l') => {
                        if let Some(provider) = providers.get(*selected) {
                            if provider.available() {
                                self.pending_ai_login = Some(*provider);
                                self.ai_chat.status =
                                    format!("Starting {} web sign-in…", provider.name());
                            } else {
                                self.ai_chat.status =
                                    format!("{} CLI is not installed", provider.name());
                            }
                        }
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                    _ => {}
                }
            }
            Overlay::ApiTester => {
                if self.api_tester.editing {
                    match key {
                        Key::Enter => self.api_tester.commit_edit(),
                        Key::Escape => {
                            self.api_tester.editing = false;
                            self.api_tester.status = "Field edit cancelled".to_owned();
                        }
                        Key::Backspace => {
                            self.api_tester.edit_value.pop();
                        }
                        Key::Char(ch) if !ch.is_control() => self.api_tester.edit_value.push(ch),
                        _ => {}
                    }
                } else {
                    match key {
                        Key::Char('j') | Key::Down => self.api_tester.cycle_field(1),
                        Key::Char('k') | Key::Up => self.api_tester.cycle_field(-1),
                        Key::Tab | Key::Right => self.api_tester.cycle_field(1),
                        Key::BackTab | Key::Left => self.api_tester.cycle_field(-1),
                        Key::Char('e') => self.api_tester.edit_selected(),
                        Key::Char('m') => self.api_tester.cycle_method(),
                        Key::Char('r') | Key::Enter => self.api_tester.send(),
                        Key::Char('s') => self.api_tester.save(),
                        Key::Char('n') => self.api_tester.new_request(),
                        Key::Char('f') => {
                            self.api_tester.request.follow_redirects =
                                !self.api_tester.request.follow_redirects;
                        }
                        Key::Char('v') => {
                            self.api_tester.request.verify_tls =
                                !self.api_tester.request.verify_tls;
                        }
                        Key::Char(']') => {
                            if !self.api_tester.saved.is_empty() {
                                self.api_tester.selected_request =
                                    (self.api_tester.selected_request + 1)
                                        .min(self.api_tester.saved.len() - 1);
                                self.api_tester.load_selected();
                            }
                        }
                        Key::Char('[') => {
                            self.api_tester.selected_request =
                                self.api_tester.selected_request.saturating_sub(1);
                            self.api_tester.load_selected();
                        }
                        Key::PageUp => {
                            self.api_tester.response_scroll =
                                self.api_tester.response_scroll.saturating_sub(8);
                        }
                        Key::PageDown => {
                            self.api_tester.response_scroll =
                                self.api_tester.response_scroll.saturating_add(8)
                        }
                        Key::Home => self.api_tester.response_scroll = 0,
                        Key::End => self.api_tester.response_scroll = usize::MAX,
                        Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                        _ => {}
                    }
                }
            }
            Overlay::Picker(picker) => {
                let results = picker.results();
                match key {
                    Key::Escape | Key::Ctrl('c') => {
                        keep = false;
                    }
                    Key::Enter => {
                        if let Some(rel) = results.get(picker.selected) {
                            let path = picker.resolve(rel);
                            self.open_file(&path);
                            return;
                        }
                        keep = false;
                    }
                    Key::Ctrl('v') => {
                        if let Some(rel) = results.get(picker.selected) {
                            let path = picker.resolve(rel);
                            self.split_active_window(SplitDirection::Vertical);
                            self.open_file(&path);
                            return;
                        }
                        keep = false;
                    }
                    Key::Ctrl('s') => {
                        if let Some(rel) = results.get(picker.selected) {
                            let path = picker.resolve(rel);
                            self.split_active_window(SplitDirection::Horizontal);
                            self.open_file(&path);
                            return;
                        }
                        keep = false;
                    }
                    Key::Up | Key::Ctrl('p') => {
                        picker.selected = picker.selected.saturating_sub(1);
                    }
                    Key::Down | Key::Ctrl('n') => {
                        picker.selected =
                            (picker.selected + 1).min(results.len().saturating_sub(1));
                    }
                    Key::PageUp => {
                        picker.selected = picker.selected.saturating_sub(10);
                    }
                    Key::PageDown => {
                        picker.selected =
                            (picker.selected + 10).min(results.len().saturating_sub(1));
                    }
                    Key::Backspace => {
                        picker.query.pop();
                        picker.selected = 0;
                    }
                    Key::Char(ch) if !ch.is_control() => {
                        picker.query.push(ch);
                        picker.selected = 0;
                    }
                    _ => {}
                }
            }
            Overlay::Hover { scroll, lines, .. } | Overlay::Signature { scroll, lines } => {
                match key {
                    Key::Char('j') | Key::Down => {
                        *scroll = (*scroll + 1).min(lines.len().saturating_sub(1));
                    }
                    Key::Char('k') | Key::Up => {
                        *scroll = scroll.saturating_sub(1);
                    }
                    Key::PageDown => {
                        *scroll = (*scroll + 8).min(lines.len().saturating_sub(1));
                    }
                    Key::PageUp => {
                        *scroll = scroll.saturating_sub(8);
                    }
                    _ => keep = false,
                }
            }
            Overlay::Diagnostics { selected } => {
                let len = self.active_buf().diagnostics.len();
                match key {
                    Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                        *selected = (*selected + 1).min(len.saturating_sub(1));
                    }
                    Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                        *selected = selected.saturating_sub(1);
                    }
                    Key::Enter => {
                        if let Some(diag) = self.active_buf().diagnostics.get(*selected).cloned() {
                            let max_row = self.active_buf().lines.len().saturating_sub(1);
                            let win = self.active_win_mut();
                            win.row = diag.row.min(max_row);
                            win.col = diag.col;
                            self.clamp_active();
                            self.message = diag.format_line();
                        }
                        keep = false;
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                    _ => {}
                }
            }
            Overlay::Git(state) => {
                let len = state.entries.len();
                match key {
                    Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                        if len > 0 {
                            state.selected = (state.selected + 1).min(len - 1);
                            state.refresh_diff();
                        }
                    }
                    Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                        state.selected = state.selected.saturating_sub(1);
                        state.refresh_diff();
                    }
                    Key::Char('J') | Key::PageDown => {
                        state.diff_scroll =
                            (state.diff_scroll + 5).min(state.diff_lines.len().saturating_sub(1));
                    }
                    Key::Char('K') | Key::PageUp => {
                        state.diff_scroll = state.diff_scroll.saturating_sub(5);
                    }
                    Key::Char('s') | Key::Char(' ') => {
                        if let Some(entry) = state.selected_entry().cloned() {
                            match crate::git::toggle_stage(&entry) {
                                Ok(msg) => {
                                    self.message = msg;
                                    state.refresh();
                                }
                                Err(err) => self.message = format!("Git: {err}"),
                            }
                        }
                    }
                    Key::Char('a') => match crate::git::stage_all() {
                        Ok(msg) => {
                            self.message = msg;
                            state.refresh();
                        }
                        Err(err) => self.message = format!("Git: {err}"),
                    },
                    Key::Char('u') => match crate::git::unstage_all() {
                        Ok(msg) => {
                            self.message = msg;
                            state.refresh();
                        }
                        Err(err) => self.message = format!("Git: {err}"),
                    },
                    Key::Char('c') => {
                        self.begin_prompt("Git commit message: ");
                        keep = false;
                    }
                    Key::Char('r') => {
                        state.refresh();
                        self.message = "Refreshed Git status".to_owned();
                    }
                    Key::Enter => {
                        if let Some(entry) = state.selected_entry() {
                            let path = PathBuf::from(&entry.path);
                            self.open_file(&path);
                            return;
                        }
                        keep = false;
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                    _ => {}
                }
            }
            Overlay::Extensions { plugins, selected } => {
                let len = plugins.len();
                match key {
                    Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                        *selected = (*selected + 1).min(len.saturating_sub(1));
                    }
                    Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                        *selected = selected.saturating_sub(1);
                    }
                    Key::Enter | Key::Char('r') => {
                        if let Some(plugin) = plugins.get(*selected) {
                            let plugin = plugin.clone();
                            let path = self.active_path();
                            let buffer_text = self.active_buf().text();
                            let result = crate::extensions::run_plugin_with_buffer(
                                &plugin,
                                &[],
                                path.as_deref(),
                                &buffer_text,
                            )
                            .map(|(output, updated)| {
                                if let Some(text) = updated {
                                    self.apply_plugin_buffer(&text);
                                }
                                output
                            });
                            self.open_output_buffer(&format!("[plugin:{}]", plugin.name), result);
                        }
                        keep = false;
                    }
                    Key::Char('i') => {
                        self.begin_prompt("Install plugin (url or owner/repo): ");
                        keep = false;
                    }
                    Key::Char('d') | Key::Char('x') => {
                        if let Some(plugin) = plugins.get(*selected) {
                            let name = plugin.name.clone();
                            match crate::extensions::remove(&name) {
                                Ok(msg) => {
                                    self.message = msg;
                                    *plugins =
                                        crate::extensions::list_plugins().unwrap_or_default();
                                    *selected = (*selected).min(plugins.len().saturating_sub(1));
                                }
                                Err(err) => self.message = format!("Plugins: {err}"),
                            }
                        }
                    }
                    Key::Char('U') => {
                        if let Some(plugin) = plugins.get(*selected) {
                            self.message = match crate::extensions::update(&plugin.name) {
                                Ok(message) => message,
                                Err(error) => format!("Plugin update: {error}"),
                            };
                        }
                    }
                    Key::Char('c') => {
                        if let Some(plugin) = plugins.get(*selected) {
                            self.message = match crate::extensions::check_update(&plugin.name) {
                                Ok(message) => message,
                                Err(error) => format!("Plugin update check: {error}"),
                            };
                        }
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                    _ => {}
                }
            }
            Overlay::Locations {
                items, selected, ..
            } => match key {
                Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                    *selected = (*selected + 1).min(items.len().saturating_sub(1));
                }
                Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                    *selected = selected.saturating_sub(1);
                }
                Key::Enter => {
                    if let Some(loc) = items.get(*selected).cloned() {
                        if self.active_path().as_ref() != Some(&loc.path) {
                            self.open_file(&loc.path);
                        }
                        let max_row = self.active_buf().lines.len().saturating_sub(1);
                        let row = loc.row.min(max_row);
                        let col = self
                            .active_buf()
                            .lines
                            .get(row)
                            .map_or(0, |line| crate::buffer::utf16_to_char(line, loc.col));
                        let win = self.active_win_mut();
                        win.row = row;
                        win.col = col;
                        self.message = format!("{}:{}:{}", loc.path.display(), row + 1, col + 1);
                    }
                    keep = false;
                }
                Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                _ => {}
            },
            Overlay::Actions { items, selected } => match key {
                Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                    *selected = (*selected + 1).min(items.len().saturating_sub(1));
                }
                Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                    *selected = selected.saturating_sub(1);
                }
                Key::Enter => {
                    if let Some(action) = items.get(*selected).cloned() {
                        self.apply_code_action(&action.raw);
                    }
                    keep = false;
                }
                Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                _ => {}
            },
            Overlay::Buffers { selected } => {
                let len = self.buffers.len();
                match key {
                    Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                        *selected = (*selected + 1).min(len.saturating_sub(1));
                    }
                    Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                        *selected = selected.saturating_sub(1);
                    }
                    Key::Enter => {
                        if let Some(buf_id) = self.buffers.get(*selected).map(|b| b.id) {
                            self.switch_active_window_to_buffer(buf_id);
                            self.message = format!("Buffer: {}", self.active_buf().display_name());
                        }
                        keep = false;
                    }
                    Key::Char('d') => {
                        if let Some(buf_id) = self.buffers.get(*selected).map(|b| b.id) {
                            self.delete_buffer(buf_id, false);
                            let new_len = self.buffers.len();
                            *selected = (*selected).min(new_len.saturating_sub(1));
                        }
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                    _ => {}
                }
            }
            Overlay::Themes { selected, previous } => {
                let themes = crate::theme::THEMES;
                match key {
                    Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                        *selected = (*selected + 1).min(themes.len().saturating_sub(1));
                        self.theme = themes[*selected];
                    }
                    Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                        *selected = selected.saturating_sub(1);
                        self.theme = themes[*selected];
                    }
                    Key::Enter => {
                        self.theme = themes[*selected];
                        self.message = format!("Theme: {}", self.theme.name);
                        keep = false;
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => {
                        self.theme = *previous;
                        keep = false;
                    }
                    _ => {}
                }
            }
            Overlay::Jobs { selected } => {
                let len = self.jobs.jobs.len();
                match key {
                    Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                        *selected = (*selected + 1).min(len.saturating_sub(1));
                    }
                    Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                        *selected = selected.saturating_sub(1);
                    }
                    Key::Enter => {
                        if let Some(job_id) = self.jobs.jobs.get(*selected).map(|j| j.id) {
                            self.open_job_output(job_id);
                        }
                        keep = false;
                    }
                    Key::Char('x') | Key::Char('K') => {
                        if let Some(job) = self.jobs.jobs.get_mut(*selected) {
                            let id = job.id;
                            if job.kill() {
                                self.message = format!("Killed job #{id}");
                            } else {
                                self.message = format!("Job #{id} is not running");
                            }
                        }
                    }
                    Key::Char('c') => {
                        self.jobs.clear_finished();
                        let new_len = self.jobs.jobs.len();
                        *selected = (*selected).min(new_len.saturating_sub(1));
                        self.message = "Cleared finished jobs".to_owned();
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                    _ => {}
                }
            }
            Overlay::Toolbox => {
                let len = self.toolbox.entries.len();
                match key {
                    Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                        self.toolbox.selected =
                            (self.toolbox.selected + 1).min(len.saturating_sub(1));
                    }
                    Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                        self.toolbox.selected = self.toolbox.selected.saturating_sub(1);
                    }
                    Key::Char('i') | Key::Enter => match self.toolbox.start_install_selected() {
                        Ok(name) => {
                            self.message = format!("Installing {name} language server...");
                        }
                        Err(err) => self.message = err,
                    },
                    Key::Char('r') => {
                        if let Some(id) = self.toolbox.selected_entry().map(|e| e.info.id) {
                            self.toolbox.scan_all();
                            self.restart_lsp_for_tool(id);
                        }
                    }
                    Key::Char('s') => {
                        let buf_id = self.active_buffer_id();
                        if self.active_path().is_some() {
                            self.start_lsp_for_buffer(buf_id);
                            if let Some(status) = self.active_buf().lsp_status.clone() {
                                self.toolbox.push_log(format!("active buffer: {status}"));
                                self.message = status;
                            }
                        } else {
                            self.message = "Open a source file first to attach an LSP".to_owned();
                        }
                    }
                    Key::Char('d') | Key::Char('x') => {
                        if let Some(id) = self.toolbox.selected_entry().map(|e| e.info.id) {
                            self.stop_lsp_for_tool(id);
                        }
                    }
                    Key::Char('a') | Key::Char('R') => {
                        self.toolbox.scan_all();
                        self.toolbox.push_log("Re-scanned all language servers.");
                        self.message = format!(
                            "Toolbox: {}/{} ready",
                            self.toolbox.ready_count(),
                            self.toolbox.entries.len()
                        );
                    }
                    Key::Escape | Key::Char('q') | Key::Ctrl('c') => keep = false,
                    _ => {}
                }
            }
            Overlay::Completion(_) => keep = false,
        }
        if keep {
            self.overlay = Some(overlay);
        }
    }

    pub(super) fn handle_tree_key(&mut self, key: Key) {
        let Some(tree) = self.file_tree.as_mut() else {
            self.tree_focused = false;
            return;
        };
        match key {
            Key::Char('j') | Key::Down | Key::Ctrl('n') => {
                if !tree.entries.is_empty() {
                    tree.selected = (tree.selected + 1).min(tree.entries.len() - 1);
                }
            }
            Key::Char('k') | Key::Up | Key::Ctrl('p') => {
                tree.selected = tree.selected.saturating_sub(1);
            }
            Key::Enter | Key::Char('l') => {
                if let Some(path) = tree.toggle_expand() {
                    self.tree_focused = false;
                    self.open_file(&path);
                }
            }
            Key::Char('h') | Key::Backspace => tree.collapse_or_parent(),
            Key::Char('r') => {
                tree.refresh();
                self.message = "Refreshed file tree".to_owned();
            }
            Key::Char('q') | Key::Ctrl('b') => self.toggle_file_tree(),
            Key::Escape | Key::Ctrl('w') => self.tree_focused = false,
            Key::Char(':') => self.begin_prompt(":"),
            _ => {}
        }
    }

    pub(super) fn handle_browser_key(&mut self, key: Key) {
        let len = self.active_buf().browser_entries.len();
        match key {
            Key::Up | Key::Char('k') => {
                let win = self.active_win_mut();
                win.row = win.row.saturating_sub(1);
            }
            Key::Down | Key::Char('j') => {
                if len > 0 {
                    let win = self.active_win_mut();
                    win.row = (win.row + 1).min(len - 1);
                }
            }
            Key::Enter | Key::Char('l') => {
                let row = self.active_win().row;
                if let Some(path) = self.active_buf().browser_entries.get(row).cloned() {
                    self.open_file(&path);
                }
            }
            Key::Backspace | Key::Char('h') => {
                let parent = self
                    .active_buf()
                    .browser_dir
                    .as_deref()
                    .and_then(Path::parent)
                    .map(Path::to_path_buf);
                if let Some(parent) = parent {
                    self.open_directory(&parent);
                }
            }
            Key::Char('r') => {
                if let Some(dir) = self.active_buf().browser_dir.clone() {
                    self.open_directory(&dir);
                    self.message = "Refreshed directory".to_owned();
                }
            }
            Key::Char('q') | Key::Escape => {
                let browser_id = self.active_buffer_id();
                self.delete_buffer(browser_id, true);
            }
            _ => {}
        }
    }

    fn handle_dashboard(&mut self, key: Key) {
        match key {
            Key::Char('f') | Key::Ctrl('p') => self.start_picker(),
            Key::Ctrl('b') => self.toggle_file_tree(),
            Key::Char('b') => {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                self.open_directory(&cwd);
            }
            Key::Char('g') => self.open_git_ui(),
            Key::Char('t') => self.open_toolbox(),
            Key::Char('e') => self.open_extensions_overlay(),
            Key::Char('T') => self.open_theme_picker(),
            Key::Char('K') => self.open_keymaps(),
            Key::Char('a') => self.open_ai_chat(),
            Key::Char('A') => self.open_ai_auth(),
            Key::Char('x') => self.open_api_tester(),
            Key::Char('p') => {
                self.begin_prompt(":");
                self.command = "profile ".to_owned();
            }
            Key::Char(ch @ '1'..='5') => {
                if let Some(path) =
                    crate::user_state::recent_paths().get(ch as usize - '1' as usize)
                {
                    self.open_file(path);
                }
            }
            Key::Char('r') => self.open_lsp_health(),
            Key::Char('i') | Key::Enter | Key::Escape => {
                self.dashboard = false;
                self.message = "Scratch buffer".to_owned();
            }
            Key::Char('?') => self.overlay = Some(Overlay::Help),
            Key::Char(':') => {
                self.dashboard = false;
                self.begin_prompt(":");
            }
            Key::Char('q') => self.quit = true,
            _ => {}
        }
    }

    fn handle_command_input(&mut self, key: Key) {
        match key {
            Key::Escape | Key::Ctrl('c') => {
                self.mode = Mode::Normal;
                self.command.clear();
                self.command_prefix = ":".to_owned();
            }
            Key::Enter => {
                let value = self.command.clone();
                if self.command_prefix == "/" {
                    self.search_term = value;
                    self.mode = Mode::Normal;
                    self.search(true);
                    self.command_prefix = ":".to_owned();
                } else {
                    self.execute_command(&value);
                }
            }
            Key::Backspace => {
                self.command.pop();
            }
            Key::Char(ch) if !ch.is_control() => self.command.push(ch),
            _ => {}
        }
    }

    fn handle_ctrl_x_prefix(&mut self, key: Key) {
        match key {
            Key::Ctrl('s') => self.save_active(None),
            Key::Ctrl('c') => {
                if self.any_dirty() {
                    self.message = "Unsaved changes. Use :wqa or :qa!".to_owned();
                } else {
                    self.quit = true;
                }
            }
            Key::Char('b') | Key::Ctrl('b') => self.open_buffer_list(),
            Key::Char('k') => self.delete_buffer(self.active_buffer_id(), false),
            Key::Char('o') => self.cycle_window(),
            Key::Char('0') => self.close_active_window(false),
            Key::Char('1') => self.keep_only_active_window(),
            Key::Char('2') => self.split_active_window(SplitDirection::Horizontal),
            Key::Char('3') => self.split_active_window(SplitDirection::Vertical),
            Key::Char('t') => self.new_tab(None),
            Key::Char('f') | Key::Ctrl('f') => self.start_picker(),
            _ => {
                self.message =
                    "C-x: C-s save, C-c quit, b buffers, k kill, t tab, 0/1/2/3/o panes".to_owned()
            }
        }
    }

    fn handle_insert(&mut self, key: Key) {
        if self.pending == Some('x') {
            self.pending = None;
            self.handle_ctrl_x_prefix(key);
            return;
        }
        match key {
            Key::Escape => {
                self.mode = Mode::Normal;
                let win = self.active_win_mut();
                win.col = win.col.saturating_sub(1);
                self.message = "-- NORMAL --".to_owned();
            }
            Key::CtrlSpace => self.request_completion(None, false),
            Key::Backspace => self.backspace(),
            Key::Delete => self.delete_forward(),
            Key::Enter => self.insert_newline(false),
            Key::Tab => {
                for _ in 0..4 {
                    self.insert_char(' ');
                }
            }
            Key::Left | Key::Ctrl('b') => {
                let win = self.active_win_mut();
                win.col = win.col.saturating_sub(1);
            }
            Key::Right | Key::Ctrl('f') => {
                let max = self.active_buf().char_len(self.active_win().row);
                let win = self.active_win_mut();
                win.col = (win.col + 1).min(max);
            }
            Key::Up | Key::Ctrl('p') => self.move_vertical(-1),
            Key::Down | Key::Ctrl('n') => self.move_vertical(1),
            Key::PageUp => self.move_vertical(-15),
            Key::PageDown => self.move_vertical(15),
            Key::Home | Key::Ctrl('a') => self.active_win_mut().col = 0,
            Key::End | Key::Ctrl('e') => {
                let end = self.active_buf().char_len(self.active_win().row);
                self.active_win_mut().col = end;
            }
            Key::Ctrl('k') => {
                let (row, col) = (self.active_win().row, self.active_win().col);
                let chars = self.active_buf().char_vec(row);
                self.kill_ring = chars[col.min(chars.len())..].iter().collect();
                if col < chars.len() && !self.active_buf().readonly {
                    let buf = self.active_buf_mut();
                    buf.save_undo(row, col);
                    buf.set_line(row, &chars[..col]);
                    buf.dirty = true;
                }
            }
            Key::Ctrl('u') => {
                let (row, col) = (self.active_win().row, self.active_win().col);
                let chars = self.active_buf().char_vec(row);
                let split = col.min(chars.len());
                self.kill_ring = chars[..split].iter().collect();
                if !self.active_buf().readonly {
                    let buf = self.active_buf_mut();
                    buf.save_undo(row, col);
                    buf.set_line(row, &chars[split..]);
                    buf.dirty = true;
                    self.active_win_mut().col = 0;
                }
            }
            Key::Ctrl('w') => {
                let (row, col) = (self.active_win().row, self.active_win().col);
                let chars = self.active_buf().char_vec(row);
                let end = col.min(chars.len());
                let mut start = end;
                while start > 0 && chars[start - 1].is_whitespace() {
                    start -= 1;
                }
                while start > 0 && !chars[start - 1].is_whitespace() {
                    start -= 1;
                }
                if start < end && !self.active_buf().readonly {
                    self.kill_ring = chars[start..end].iter().collect();
                    let buf = self.active_buf_mut();
                    buf.save_undo(row, col);
                    let mut updated = chars[..start].to_vec();
                    updated.extend_from_slice(&chars[end..]);
                    buf.set_line(row, &updated);
                    buf.dirty = true;
                    self.active_win_mut().col = start;
                }
            }
            Key::Ctrl('y') => {
                let text = if self.kill_ring.is_empty() {
                    crate::clipboard::get().unwrap_or_default()
                } else {
                    self.kill_ring.clone()
                };
                for ch in text.chars() {
                    self.insert_char(ch);
                }
            }
            Key::Ctrl('s') => self.save_active(None),
            Key::Ctrl('x') => self.pending = Some('x'),
            Key::Char(ch) if !ch.is_control() => {
                self.insert_char_autopair(ch);
                self.maybe_trigger_completion(ch);
            }
            _ => {}
        }
    }

    fn handle_normal(&mut self, key: Key) {
        if let Some(pending) = self.pending.take() {
            match pending {
                'x' => self.handle_ctrl_x_prefix(key),
                'w' => self.handle_window_prefix(key),
                'g' => match key {
                    Key::Char('g') => {
                        let win = self.active_win_mut();
                        win.row = 0;
                        win.col = 0;
                    }
                    Key::Char('t') => self.cycle_tab(1),
                    Key::Char('T') => self.cycle_tab(-1),
                    Key::Char('c') => self.pending = Some('C'),
                    _ => {}
                },
                'C' => {
                    if key == Key::Char('c') {
                        let row = self.active_win().row;
                        self.toggle_comment_range(row, row);
                    }
                }
                '[' => {
                    if key == Key::Char('b') {
                        self.cycle_buffer(-1);
                    }
                }
                ']' => {
                    if key == Key::Char('b') {
                        self.cycle_buffer(1);
                    }
                }
                'z' => match key {
                    Key::Char('a') => self.toggle_fold_at_cursor(),
                    Key::Char('c') => self.close_fold_at_cursor(),
                    Key::Char('o') => self.open_fold_at_cursor(),
                    Key::Char('M') => self.close_all_folds(),
                    Key::Char('R') => self.open_all_folds(),
                    _ => {}
                },
                'd' => match key {
                    Key::Char('d') => {
                        let row = self.active_win().row;
                        let line = self.active_buf().lines[row].clone();
                        crate::clipboard::set(&line);
                        self.delete_line();
                    }
                    Key::Char('w') => self.delete_or_yank_word(true),
                    _ => {}
                },
                'y' => match key {
                    Key::Char('y') => {
                        let row = self.active_win().row;
                        let line = self.active_buf().lines[row].clone();
                        crate::clipboard::set(&line);
                        self.register = (line, true);
                        self.message = "Yanked line".to_owned();
                    }
                    Key::Char('w') => self.delete_or_yank_word(false),
                    _ => {}
                },
                _ => {}
            }
            return;
        }
        match key {
            Key::Char('i') => self.mode = Mode::Insert,
            Key::Char('a') => {
                let max = self.active_buf().char_len(self.active_win().row);
                let win = self.active_win_mut();
                win.col = (win.col + 1).min(max);
                self.mode = Mode::Insert;
            }
            Key::Char('A') => {
                let end = self.active_buf().char_len(self.active_win().row);
                self.active_win_mut().col = end;
                self.mode = Mode::Insert;
            }
            Key::Char('I') => {
                let line = self.active_buf().char_vec(self.active_win().row);
                self.active_win_mut().col = line.iter().take_while(|ch| ch.is_whitespace()).count();
                self.mode = Mode::Insert;
            }
            Key::Char('o') => {
                self.insert_newline(true);
                self.mode = Mode::Insert;
            }
            Key::Char('O') => {
                if !self.active_buf().readonly {
                    let (row, col) = (self.active_win().row, self.active_win().col);
                    let buf = self.active_buf_mut();
                    buf.save_undo(row, col);
                    buf.lines.insert(row, String::new());
                    buf.dirty = true;
                    self.active_win_mut().col = 0;
                    self.mode = Mode::Insert;
                }
            }
            Key::Char('h') | Key::Left => {
                let win = self.active_win_mut();
                win.col = win.col.saturating_sub(1);
            }
            Key::Char('l') | Key::Right | Key::Ctrl('f') => {
                let max = self
                    .active_buf()
                    .char_len(self.active_win().row)
                    .saturating_sub(1);
                let win = self.active_win_mut();
                win.col = (win.col + 1).min(max);
            }
            Key::Char('j') | Key::Down | Key::Ctrl('n') => self.move_vertical(1),
            Key::Char('k') | Key::Up => self.move_vertical(-1),
            Key::PageUp => self.move_vertical(-15),
            Key::PageDown => self.move_vertical(15),
            Key::Char('0') | Key::Home | Key::Ctrl('a') => self.active_win_mut().col = 0,
            Key::Char('$') | Key::End | Key::Ctrl('e') => {
                let end = self
                    .active_buf()
                    .char_len(self.active_win().row)
                    .saturating_sub(1);
                self.active_win_mut().col = end;
            }
            Key::Char('^') => {
                let line = self.active_buf().char_vec(self.active_win().row);
                self.active_win_mut().col = line.iter().take_while(|ch| ch.is_whitespace()).count();
            }
            Key::Char('w') => self.word_forward(),
            Key::Char('b') => self.word_backward(),
            Key::Char('e') => self.word_end(),
            Key::Char('G') => {
                let last = self.active_buf().lines.len().saturating_sub(1);
                let end = self.active_buf().char_len(last).saturating_sub(1);
                let win = self.active_win_mut();
                win.row = last;
                win.col = end;
            }
            Key::Char('x') | Key::Delete => self.delete_forward(),
            Key::Char('d') => self.pending = Some('d'),
            Key::Char('y') => self.pending = Some('y'),
            Key::Char('g') => self.pending = Some('g'),
            Key::Char('z') => self.pending = Some('z'),
            Key::Char('[') => self.pending = Some('['),
            Key::Char(']') => self.pending = Some(']'),
            Key::Tab => {
                if self.active_tab_ref().windows.len() > 1 {
                    self.cycle_window_step(1);
                } else {
                    self.cycle_buffer(1);
                }
            }
            Key::BackTab => {
                if self.active_tab_ref().windows.len() > 1 {
                    self.cycle_window_step(-1);
                } else {
                    self.cycle_buffer(-1);
                }
            }
            Key::Alt('h') => self.focus_window_direction(crate::layout::MoveDirection::Left),
            Key::Alt('j') => self.focus_window_direction(crate::layout::MoveDirection::Down),
            Key::Alt('k') => self.focus_window_direction(crate::layout::MoveDirection::Up),
            Key::Alt('l') => self.focus_window_direction(crate::layout::MoveDirection::Right),
            Key::Alt('[') => self.cycle_buffer(-1),
            Key::Alt(']') => self.cycle_buffer(1),
            Key::Alt('t') => self.open_toolbox(),
            Key::Alt(ch @ '1'..='9') => {
                self.goto_tab((ch as u8 - b'1') as usize);
            }
            Key::Char('p') => self.paste(false),
            Key::Char('P') => self.paste(true),
            Key::Char('u') => self.undo(),
            Key::Ctrl('r') => self.redo(),
            Key::Char('v') => {
                let pos = (self.active_win().row, self.active_win().col);
                self.mode = Mode::Visual;
                self.visual_anchor = Some(pos);
            }
            Key::Char('V') => {
                let row = self.active_win().row;
                self.mode = Mode::Visual;
                self.visual_anchor = Some((row, 0));
            }
            Key::Char(':') => self.begin_prompt(":"),
            Key::Char('/') => self.begin_prompt("/"),
            Key::Ctrl('p') => self.start_picker(),
            Key::Char('?') => self.overlay = Some(Overlay::Help),
            Key::Char('n') => self.search(true),
            Key::Char('N') => self.search(false),
            Key::Char('K') => self.request_hover(),
            Key::CtrlSpace => self.request_completion(None, false),
            Key::Ctrl('b') => self.toggle_file_tree(),
            Key::Ctrl('s') => self.save_active(None),
            Key::Ctrl('x') => self.pending = Some('x'),
            Key::Ctrl('w') => self.pending = Some('w'),
            Key::AltX => self.begin_prompt("M-x "),
            Key::Ctrl('c') => {
                if self.any_dirty() {
                    self.message = "Unsaved changes. Use :wqa or :qa!".to_owned();
                } else {
                    self.quit = true;
                }
            }
            _ => {}
        }
    }

    fn handle_visual(&mut self, key: Key) {
        if self.pending == Some('z') {
            self.pending = None;
            if key == Key::Char('f') {
                self.fold_visual_selection();
            }
            return;
        }
        if self.pending == Some('g') {
            self.pending = None;
            if key == Key::Char('c') {
                if let Some(((sr, _), (er, _))) = self.selection() {
                    self.toggle_comment_range(sr, er);
                    self.mode = Mode::Normal;
                    self.visual_anchor = None;
                }
            }
            return;
        }
        match key {
            Key::Escape | Key::Char('v') => {
                self.mode = Mode::Normal;
                self.visual_anchor = None;
            }
            Key::Char('h') | Key::Left => {
                let win = self.active_win_mut();
                win.col = win.col.saturating_sub(1);
            }
            Key::Char('l') | Key::Right => {
                let max = self
                    .active_buf()
                    .char_len(self.active_win().row)
                    .saturating_sub(1);
                let win = self.active_win_mut();
                win.col = (win.col + 1).min(max);
            }
            Key::Char('j') | Key::Down => self.move_vertical(1),
            Key::Char('k') | Key::Up => self.move_vertical(-1),
            Key::Char('y') | Key::Ctrl('y') => self.copy_selection(false),
            Key::Char('d') | Key::Char('x') => self.copy_selection(true),
            Key::Char('z') => self.pending = Some('z'),
            Key::Char('g') => self.pending = Some('g'),
            Key::Char('o') => {
                if let Some(anchor) = self.visual_anchor {
                    let cur = (self.active_win().row, self.active_win().col);
                    self.visual_anchor = Some(cur);
                    let win = self.active_win_mut();
                    win.row = anchor.0;
                    win.col = anchor.1;
                }
            }
            _ => {}
        }
    }
}

mod buffers;
mod commands;
mod edits;
mod intellisense;
mod keys;
mod windows;

use crate::buffer::{Buffer, BufferId};
use crate::input::read_key;
use crate::jobs::JobManager;
use crate::layout::{Tab, Window, WindowId};
use crate::lsp::protocol::{ActionItem, CompletionItem, LocationItem};
use crate::picker::FilePicker;
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::toolbox::ToolboxState;
use crate::tree::FileTree;
use ratatui::layout::Rect;
use std::io;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Normal,
    Insert,
    Visual,
    Command,
}

#[derive(Clone, Debug)]
pub(crate) struct CompletionMenu {
    pub(crate) items: Vec<CompletionItem>,
    pub(crate) selected: usize,
    pub(crate) prefix: String,
    pub(crate) start_col: usize,
}

impl CompletionMenu {
    pub(crate) fn filtered(&self) -> Vec<(usize, &CompletionItem)> {
        let lower = self.prefix.to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| lower.is_empty() || item.label.to_lowercase().contains(&lower))
            .collect()
    }
}

pub(crate) enum Overlay {
    Picker(FilePicker),
    Completion(CompletionMenu),
    Hover {
        title: String,
        lines: Vec<String>,
        scroll: usize,
    },
    Diagnostics {
        selected: usize,
    },
    Locations {
        title: String,
        items: Vec<LocationItem>,
        selected: usize,
    },
    Actions {
        items: Vec<ActionItem>,
        selected: usize,
    },
    Signature {
        lines: Vec<String>,
        scroll: usize,
    },
    Buffers {
        selected: usize,
    },
    Themes {
        selected: usize,
        previous: Theme,
    },
    Jobs {
        selected: usize,
    },
    Git(crate::view::git_ui::GitOverlayState),
    Extensions {
        plugins: Vec<crate::extensions::PluginInfo>,
        selected: usize,
    },
    Toolbox,
    LspHealth,
    Keymaps,
    AiChat,
    AiAuth {
        selected: usize,
    },
    ApiTester,
    Help,
}

pub(crate) struct Editor {
    pub(crate) buffers: Vec<Buffer>,
    next_buffer_id: BufferId,
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active_tab: usize,
    next_window_id: WindowId,
    pub(crate) last_pane_area: Rect,
    pub(crate) theme: Theme,
    pub(crate) toolbox: ToolboxState,
    pub(crate) jobs: JobManager,
    pub(crate) file_tree: Option<FileTree>,
    pub(crate) tree_focused: bool,
    pub(crate) format_on_save: bool,
    pub(crate) mode: Mode,
    pub(crate) command: String,
    pub(crate) command_prefix: String,
    pub(crate) pending: Option<char>,
    pub(crate) show_numbers: bool,
    pub(crate) search_term: String,
    pub(crate) register: (String, bool),
    pub(crate) kill_ring: String,
    pub(crate) visual_anchor: Option<(usize, usize)>,
    pub(crate) message: String,
    pub(crate) quit: bool,
    pub(crate) force_quit: bool,
    pub(crate) dashboard: bool,
    pub(crate) overlay: Option<Overlay>,
    pub(crate) completion_pending: Option<(usize, usize, bool)>,
    pub(crate) custom_keymaps: std::collections::BTreeMap<char, String>,
    pub(crate) ai_chat: crate::ai::AiChatState,
    pub(crate) pending_ai_login: Option<crate::ai::AiProvider>,
    pub(crate) api_tester: crate::api::ApiTester,
}

impl Editor {
    pub(crate) fn new(path: Option<PathBuf>) -> Self {
        let dashboard = path.is_none();
        if let Ok(cwd) = std::env::current_dir() {
            crate::user_state::record_recent(&cwd);
        }
        let initial_buffer = Buffer::new_scratch(0);
        let initial_tab = Tab::new(Window::new(0, 0));
        let mut editor = Self {
            buffers: vec![initial_buffer],
            next_buffer_id: 1,
            tabs: vec![initial_tab],
            active_tab: 0,
            next_window_id: 1,
            last_pane_area: Rect::new(0, 0, 80, 24),
            theme: Theme::default(),
            toolbox: ToolboxState::new(),
            jobs: JobManager::new(),
            file_tree: None,
            tree_focused: false,
            format_on_save: false,
            mode: Mode::Normal,
            command: String::new(),
            command_prefix: ":".to_owned(),
            pending: None,
            show_numbers: true,
            search_term: String::new(),
            register: (String::new(), false),
            kill_ring: String::new(),
            visual_anchor: None,
            message:
                "NORMAL: hjkl move  gt/gT tabs  C-w panes  C-x b buffers  :toolbox LSP  :h help"
                    .to_owned(),
            quit: false,
            force_quit: false,
            dashboard,
            overlay: None,
            completion_pending: None,
            custom_keymaps: crate::user_state::load_keymaps(),
            ai_chat: crate::ai::AiChatState::default(),
            pending_ai_login: None,
            api_tester: crate::api::ApiTester::default(),
        };
        if let Some(path) = path {
            editor.open_file(&path);
        }
        editor
    }

    pub(crate) fn run(&mut self) -> io::Result<()> {
        let mut terminal = Terminal::enter()?;
        while !self.quit {
            terminal.ui.draw(|frame| crate::view::draw(frame, self))?;
            if let Some(key) = read_key(&mut terminal.io)? {
                self.handle_key(key);
            }
            if let Some(provider) = self.pending_ai_login.take() {
                let (program, args) = crate::ai::login_command(provider);
                self.ai_chat.status = format!("Opening {} web sign-in…", provider.name());
                match terminal.run_external(program, args) {
                    Ok(status) if status.success() => {
                        self.ai_chat.status = format!("{} sign-in completed", provider.name());
                    }
                    Ok(status) => {
                        self.ai_chat.status =
                            format!("{} login exited with {status}", provider.name());
                    }
                    Err(error) => {
                        self.ai_chat.status = format!("{} login: {error}", provider.name())
                    }
                }
                self.message = self.ai_chat.status.clone();
            }
            self.poll_all_lsp();
            self.ai_chat.poll();
            self.api_tester.poll();
            self.poll_toolbox();
            self.poll_jobs();
        }
        if self.any_dirty() && !self.force_quit {
            self.message = "Unsaved changes were not written".to_owned();
        }
        Ok(())
    }

    // --- Active tab, window & buffer accessors ---

    pub(crate) fn active_tab_ref(&self) -> &Tab {
        &self.tabs[self.active_tab]
    }

    pub(crate) fn active_tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active_tab]
    }

    pub(crate) fn active_window_id(&self) -> WindowId {
        self.active_tab_ref().active_window
    }

    pub(crate) fn window(&self, id: WindowId) -> &Window {
        self.active_tab_ref().window(id)
    }

    pub(crate) fn window_mut(&mut self, id: WindowId) -> &mut Window {
        self.active_tab_mut().window_mut(id)
    }

    pub(crate) fn active_win(&self) -> &Window {
        self.active_tab_ref().active_win()
    }

    pub(crate) fn active_win_mut(&mut self) -> &mut Window {
        self.active_tab_mut().active_win_mut()
    }

    pub(crate) fn active_buffer_id(&self) -> BufferId {
        self.active_win().buffer_id
    }

    pub(crate) fn buffer(&self, id: BufferId) -> Option<&Buffer> {
        self.buffers.iter().find(|b| b.id == id)
    }

    pub(crate) fn buffer_mut(&mut self, id: BufferId) -> Option<&mut Buffer> {
        self.buffers.iter_mut().find(|b| b.id == id)
    }

    pub(crate) fn active_buf(&self) -> &Buffer {
        let id = self.active_buffer_id();
        self.buffer(id).expect("active buffer must exist")
    }

    pub(crate) fn active_buf_mut(&mut self) -> &mut Buffer {
        let id = self.active_buffer_id();
        self.buffer_mut(id).expect("active buffer must exist")
    }

    pub(crate) fn active_path(&self) -> Option<PathBuf> {
        self.active_buf().path.clone()
    }

    pub(crate) fn active_dirty(&self) -> bool {
        self.active_buf().dirty
    }

    pub(crate) fn any_dirty(&self) -> bool {
        self.buffers.iter().any(|b| b.dirty)
    }

    pub(crate) fn clamp_active(&mut self) {
        let buf_id = self.active_buffer_id();
        if let Some(buf) = self.buffer_mut(buf_id) {
            buf.ensure_valid();
        }
        let max_row = self.active_buf().lines.len().saturating_sub(1);
        let row = self.active_win().row.min(max_row);
        let max_col = self.active_buf().char_len(row);
        let col = self.active_win().col.min(max_col);
        let win = self.active_win_mut();
        win.row = row;
        win.col = col;
    }

    pub(crate) fn selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let anchor = self.visual_anchor?;
        let win = self.active_win();
        let cursor = (win.row, win.col);
        Some(if anchor <= cursor {
            (anchor, cursor)
        } else {
            (cursor, anchor)
        })
    }

    pub(crate) fn open_toolbox(&mut self) {
        self.toolbox.ensure_scanned();
        self.dashboard = false;
        self.overlay = Some(Overlay::Toolbox);
    }

    pub(crate) fn open_lsp_health(&mut self) {
        self.dashboard = false;
        self.overlay = Some(Overlay::LspHealth);
    }

    pub(crate) fn open_keymaps(&mut self) {
        self.dashboard = false;
        self.overlay = Some(Overlay::Keymaps);
    }

    pub(crate) fn open_ai_chat(&mut self) {
        self.dashboard = false;
        self.overlay = Some(Overlay::AiChat);
    }

    pub(crate) fn open_ai_auth(&mut self) {
        self.dashboard = false;
        self.overlay = Some(Overlay::AiAuth { selected: 0 });
    }

    pub(crate) fn open_api_tester(&mut self) {
        self.dashboard = false;
        self.overlay = Some(Overlay::ApiTester);
    }

    pub(crate) fn send_ai_prompt(&mut self) {
        let Some(buffer) = self.buffer(self.active_buffer_id()) else {
            return;
        };
        let context = (!buffer.readonly).then(|| {
            (
                buffer.id,
                buffer
                    .path
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| buffer.title.clone()),
                buffer.lines.join("\n"),
            )
        });
        let cwd = std::env::current_dir().ok();
        let input = self.ai_chat.input.clone();
        let buffer_context = context
            .as_ref()
            .map(|(id, path, text)| (*id, path.as_str(), text.as_str()));
        self.ai_chat.submit(&input, cwd.as_deref(), buffer_context);
    }

    pub(crate) fn apply_ai_proposal(&mut self) {
        let (Some(buffer_id), Some(content)) = (
            self.ai_chat.target_buffer,
            self.ai_chat.proposed_file.clone(),
        ) else {
            self.ai_chat.status = "No complete file proposal is available".to_owned();
            return;
        };
        let (row, col) = self
            .buffers
            .iter()
            .find(|buffer| buffer.id == buffer_id)
            .map(|_| (self.active_win().row, self.active_win().col))
            .unwrap_or((0, 0));
        let Some(buffer) = self.buffer_mut(buffer_id) else {
            self.ai_chat.status = "The target buffer was closed".to_owned();
            return;
        };
        if buffer.readonly {
            self.ai_chat.status = "The target buffer is read-only".to_owned();
            return;
        }
        buffer.save_undo(row, col);
        buffer.lines = crate::buffer::split_lines_posix(&content);
        buffer.dirty = true;
        let changed = buffer.id;
        let _ = self
            .buffer_mut(changed)
            .and_then(|buffer| buffer.lsp.as_mut().map(|lsp| lsp.sync(&buffer.lines).ok()));
        self.ai_chat.proposed_file = None;
        self.ai_chat.status = "Applied AI code block to buffer · u to undo · :w to save".to_owned();
        self.message = self.ai_chat.status.clone();
        self.clamp_active();
    }

    pub(crate) fn open_theme_picker(&mut self) {
        let selected = crate::theme::THEMES
            .iter()
            .position(|t| t.name == self.theme.name)
            .unwrap_or(0);
        self.dashboard = false;
        self.overlay = Some(Overlay::Themes {
            selected,
            previous: self.theme,
        });
    }

    pub(crate) fn set_theme(&mut self, name: &str) {
        if let Some(theme) = Theme::by_name(name) {
            self.theme = theme;
            self.message = format!("Theme: {}", theme.name);
        } else {
            self.message = format!(
                "Unknown theme '{name}'. Available: catppuccin, tokyo-night, gruvbox, dracula, nord, light"
            );
        }
    }

    pub(crate) fn apply_plugin_buffer(&mut self, text: &str) {
        if self.active_buf().readonly {
            self.message = "Plugin cannot edit a read-only buffer".to_owned();
            return;
        }
        let next_lines = crate::buffer::split_lines_posix(text);
        if self.active_buf().lines == next_lines {
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let buffer = self.active_buf_mut();
        buffer.save_undo(row, col);
        buffer.lines = next_lines;
        buffer.ensure_valid();
        buffer.dirty = true;
        buffer.semantic_tokens.clear();
        buffer.inlay_hints.clear();
        let lines = buffer.lines.clone();
        if let Some(lsp) = buffer.lsp.as_mut() {
            if let Err(error) = lsp.sync(&lines) {
                self.message = format!("Plugin updated buffer; LSP sync failed: {error}");
            }
        }
        self.clamp_active();
    }

    pub(crate) fn poll_toolbox(&mut self) {
        if let Some((tool_id, success)) = self.toolbox.poll() {
            if success {
                self.restart_lsp_for_tool(tool_id);
                self.message = format!("Installed {tool_id} language server");
            } else {
                let detail = self
                    .toolbox
                    .log
                    .iter()
                    .rev()
                    .find(|line| !line.starts_with('✗'))
                    .cloned()
                    .unwrap_or_else(|| "see :toolbox for installer output".to_owned());
                let detail: String = detail.chars().take(100).collect();
                self.message = format!("Install failed for {tool_id}: {detail}");
            }
        }
    }

    pub(crate) fn open_jobs_overlay(&mut self) {
        self.dashboard = false;
        self.overlay = Some(Overlay::Jobs { selected: 0 });
    }

    pub(crate) fn open_git_ui(&mut self) {
        match crate::view::git_ui::GitOverlayState::load() {
            Ok(state) => {
                self.dashboard = false;
                self.overlay = Some(Overlay::Git(state));
            }
            Err(err) => self.message = err,
        }
    }

    pub(crate) fn toggle_file_tree(&mut self) {
        self.dashboard = false;
        if self.file_tree.is_some() {
            self.file_tree = None;
            self.tree_focused = false;
            self.message = "Closed file tree".to_owned();
        } else {
            let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            self.file_tree = Some(FileTree::new(root));
            self.tree_focused = true;
            self.message = "File tree (j/k move, Enter open, h collapse, q close)".to_owned();
        }
    }

    pub(crate) fn focus_file_tree(&mut self) {
        self.dashboard = false;
        if self.file_tree.is_none() {
            let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            self.file_tree = Some(FileTree::new(root));
        }
        self.tree_focused = true;
    }

    pub(crate) fn open_extensions_overlay(&mut self) {
        let plugins = crate::extensions::list_plugins().unwrap_or_default();
        self.dashboard = false;
        self.overlay = Some(Overlay::Extensions {
            plugins,
            selected: 0,
        });
    }

    pub(crate) fn run_shell_command(&mut self, command: &str, background: bool) {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            self.message = "Usage: :!<command> or :bg <command>".to_owned();
            return;
        }
        let short: String = trimmed.chars().take(24).collect();
        let title = format!("[shell: {short}]");
        if background {
            let id = self.jobs.spawn(trimmed, Some(title));
            self.message = format!("Started background job #{id}: {trimmed}");
        } else {
            let id = self.jobs.spawn(trimmed, Some(title.clone()));
            let initial = self
                .jobs
                .get(id)
                .map(|j| j.output.join("\n"))
                .unwrap_or_default();
            self.open_output_buffer(&title, Ok(initial));
            self.message = format!("Running job #{id}: {trimmed} (:jobs to manage)");
        }
    }

    pub(crate) fn open_job_output(&mut self, job_id: crate::jobs::JobId) {
        let Some(job) = self.jobs.get(job_id) else {
            return;
        };
        let short: String = job.command.chars().take(24).collect();
        let title = job
            .output_buffer_title
            .clone()
            .unwrap_or_else(|| format!("[shell: {short}]"));
        let text = job.output.join("\n");
        if let Some(job_mut) = self.jobs.get_mut(job_id) {
            job_mut.output_buffer_title = Some(title.clone());
        }
        self.open_output_buffer(&title, Ok(text));
    }

    pub(crate) fn poll_jobs(&mut self) {
        let (updated_ids, notices) = self.jobs.poll();
        for id in updated_ids {
            let (title, lines) = match self.jobs.get(id) {
                Some(job) => (job.output_buffer_title.clone(), job.output.clone()),
                None => continue,
            };
            if let Some(title) = title {
                if let Some(buf) = self
                    .buffers
                    .iter_mut()
                    .find(|b| b.readonly && b.title == title)
                {
                    buf.lines = if lines.is_empty() {
                        vec!["(waiting for output...)".to_owned()]
                    } else {
                        lines
                    };
                }
            }
        }
        if let Some(last_notice) = notices.last() {
            self.message = last_notice.clone();
        }
    }

    pub(crate) fn begin_prompt(&mut self, prefix: &str) {
        self.mode = Mode::Command;
        self.command_prefix = prefix.to_owned();
        self.command.clear();
    }

    pub(crate) fn start_picker(&mut self) {
        self.overlay = Some(Overlay::Picker(FilePicker::new()));
        self.dashboard = false;
        self.message.clear();
    }

    pub(crate) fn open_buffer_list(&mut self) {
        let active = self.active_buffer_id();
        let selected = self
            .buffers
            .iter()
            .position(|b| b.id == active)
            .unwrap_or(0);
        self.overlay = Some(Overlay::Buffers { selected });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Key;
    use crate::layout::SplitDirection;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn insert_undo_and_redo_restore_buffer() {
        let mut editor = Editor::new(None);
        editor.insert_char('a');
        editor.insert_char('b');
        editor.undo();
        assert_eq!(editor.active_buf().lines, vec!["a"]);
        editor.redo();
        assert_eq!(editor.active_buf().lines, vec!["ab"]);
        assert_eq!(editor.active_win().col, 2);
    }

    #[test]
    fn plugin_api_buffer_replacements_are_undoable() {
        let mut editor = Editor::new(None);
        editor.active_buf_mut().lines = vec!["before".to_owned()];
        editor.apply_plugin_buffer("after");
        assert_eq!(editor.active_buf().lines, vec!["after"]);
        assert!(editor.active_buf().dirty);
        editor.undo();
        assert_eq!(editor.active_buf().lines, vec!["before"]);
    }

    #[test]
    fn backspace_at_line_start_joins_lines() {
        let mut editor = Editor::new(None);
        editor.active_buf_mut().lines = vec!["one".to_owned(), "two".to_owned()];
        editor.active_win_mut().row = 1;
        editor.active_win_mut().col = 0;
        editor.backspace();
        assert_eq!(editor.active_buf().lines, vec!["onetwo"]);
        assert_eq!((editor.active_win().row, editor.active_win().col), (0, 3));
    }

    #[test]
    fn delete_last_line_keeps_a_valid_empty_buffer() {
        let mut editor = Editor::new(None);
        editor.delete_line();
        assert_eq!(editor.active_buf().lines, vec![""]);
        assert_eq!((editor.active_win().row, editor.active_win().col), (0, 0));
    }

    #[test]
    fn write_quit_on_scratch_buffer_prompts_for_a_path() {
        let mut editor = Editor::new(None);
        editor.execute_command("wq");
        assert!(!editor.quit);
        assert_eq!(editor.mode, Mode::Command);
        assert_eq!(editor.command_prefix, "Save as: ");
    }

    #[test]
    fn wa_saves_all_named_dirty_buffers() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("dvim-wa-{nonce}"));
        std::fs::create_dir(&dir).unwrap();
        let f1 = dir.join("one.txt");
        let f2 = dir.join("two.txt");
        std::fs::write(&f1, "a\n").unwrap();
        std::fs::write(&f2, "b\n").unwrap();

        let mut editor = Editor::new(Some(f1.clone()));
        editor.insert_char('X');
        editor.open_file(&f2);
        editor.insert_char('Y');
        assert!(editor.any_dirty());

        editor.execute_command("wa");
        assert!(!editor.any_dirty());
        assert_eq!(std::fs::read_to_string(&f1).unwrap(), "Xa\n");
        assert_eq!(std::fs::read_to_string(&f2).unwrap(), "Yb\n");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn directory_browser_opens_selected_file() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("dvim-browser-{nonce}"));
        std::fs::create_dir(&directory).unwrap();
        std::fs::write(directory.join("note.txt"), "hello\n").unwrap();

        let mut editor = Editor::new(None);
        editor.open_file(&directory);
        assert!(editor.active_buf().is_browser());
        let selected = editor
            .active_buf()
            .browser_entries
            .iter()
            .position(|path| path.file_name().is_some_and(|name| name == "note.txt"))
            .unwrap();
        editor.active_win_mut().row = selected;
        editor.handle_browser_key(Key::Enter);

        assert!(!editor.active_buf().is_browser());
        assert_eq!(editor.active_buf().lines, vec!["hello"]);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn short_help_command_activates_help_overlay() {
        let mut editor = Editor::new(None);
        editor.execute_command("h");
        assert!(matches!(editor.overlay, Some(Overlay::Help)));
    }

    #[test]
    fn lsp_edits_use_utf16_positions() {
        let mut editor = Editor::new(None);
        editor
            .active_buf_mut()
            .update_path(PathBuf::from("/tmp/dvim-lsp-test.rs"));
        editor.active_buf_mut().lines = vec!["a🦀b".to_owned()];
        let edits = serde_json::json!([{
            "range": {
                "start": {"line": 0, "character": 3},
                "end": {"line": 0, "character": 4}
            },
            "newText": "c"
        }]);
        assert_eq!(editor.apply_lsp_edits(&edits), 1);
        assert_eq!(editor.active_buf().lines, vec!["a🦀c"]);
    }

    #[test]
    fn split_panes_share_buffer_with_independent_cursors() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.active_buf_mut().lines = vec!["first".to_owned(), "second".to_owned()];
        editor.split_active_window(SplitDirection::Vertical);
        assert_eq!(editor.active_tab_ref().windows.len(), 2);
        editor.active_win_mut().row = 1;
        editor.active_win_mut().col = 2;
        editor.cycle_window();
        assert_eq!(editor.active_win().row, 0);
        assert_eq!(editor.active_win().col, 0);
        editor.insert_char('!');
        assert_eq!(editor.active_buf().lines[0], "!first");
        editor.close_active_window(false);
        assert_eq!(editor.active_tab_ref().windows.len(), 1);
    }

    #[test]
    fn tabs_keep_independent_pane_layouts_and_navigate_cleanly() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.split_active_window(SplitDirection::Vertical);
        assert_eq!(editor.tabs.len(), 1);
        assert_eq!(editor.active_tab_ref().windows.len(), 2);

        editor.new_tab(None);
        assert_eq!(editor.tabs.len(), 2);
        assert_eq!(editor.active_tab, 1);
        assert_eq!(editor.active_tab_ref().windows.len(), 1);

        editor.cycle_tab(-1);
        assert_eq!(editor.active_tab, 0);
        assert_eq!(editor.active_tab_ref().windows.len(), 2);

        editor.goto_tab(1);
        assert_eq!(editor.active_tab, 1);

        editor.close_tab(false);
        assert_eq!(editor.tabs.len(), 1);
        assert_eq!(editor.active_tab, 0);
    }

    #[test]
    fn toolbox_command_opens_interactive_overlay() {
        let mut editor = Editor::new(None);
        editor.execute_command("toolbox");
        assert!(matches!(editor.overlay, Some(Overlay::Toolbox)));
        assert_eq!(editor.toolbox.entries.len(), crate::toolbox::TOOLS.len());
    }

    #[test]
    fn output_buffer_does_not_overwrite_open_file_buffer() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor
            .active_buf_mut()
            .update_path(PathBuf::from("/tmp/keep-me.rs"));
        editor.active_buf_mut().lines = vec!["fn keep() {}".to_owned()];
        let original_id = editor.active_buffer_id();
        editor.open_output_buffer("[git status]", Ok("## main\n".to_owned()));
        assert_ne!(editor.active_buffer_id(), original_id);
        assert_eq!(
            editor.buffer(original_id).unwrap().lines,
            vec!["fn keep() {}"]
        );
    }

    #[test]
    fn no_argument_editor_starts_on_dashboard() {
        let editor = Editor::new(None);
        assert!(editor.dashboard);
    }

    #[test]
    fn autopairs_inserts_and_skips_matching_delimiters() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.insert_char_autopair('(');
        assert_eq!(editor.active_buf().lines, vec!["()"]);
        assert_eq!(editor.active_win().col, 1);
        editor.insert_char_autopair(')');
        assert_eq!(editor.active_buf().lines, vec!["()"]);
        assert_eq!(editor.active_win().col, 2);
        editor.active_win_mut().col = 1;
        editor.backspace();
        assert_eq!(editor.active_buf().lines, vec![""]);
    }

    #[test]
    fn comment_toggle_works_for_rust_and_python() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor
            .active_buf_mut()
            .update_path(PathBuf::from("/tmp/t.rs"));
        editor.active_buf_mut().lines = vec!["    let x = 1;".to_owned()];
        editor.toggle_comment_range(0, 0);
        assert_eq!(editor.active_buf().lines, vec!["    // let x = 1;"]);
        editor.toggle_comment_range(0, 0);
        assert_eq!(editor.active_buf().lines, vec!["    let x = 1;"]);
    }

    #[test]
    fn auto_completion_triggers_for_buffer_words() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.mode = Mode::Insert;
        editor.active_buf_mut().lines = vec!["let fibonacci = 1;".to_owned(), "fi".to_owned()];
        editor.active_win_mut().row = 1;
        editor.active_win_mut().col = 2;
        editor.maybe_trigger_completion('i');
        assert!(matches!(editor.overlay, Some(Overlay::Completion(_))));
    }

    #[test]
    fn empty_scratch_is_replaced_cleanly_without_orphans() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.open_file(std::path::Path::new("/tmp/dvim-keep-first.txt"));
        editor.new_scratch_buffer();
        assert!(editor.active_buf().is_empty_scratch());
        assert_eq!(editor.buffers.len(), 2);

        // Opening a file while on empty scratch replaces it in-place instead of leaving an orphan.
        editor.open_file(std::path::Path::new("/tmp/dvim-no-orphan-test.txt"));
        assert!(!editor.buffers.iter().any(|b| b.is_empty_scratch()));
        assert_eq!(editor.buffers.len(), 2);
    }

    #[test]
    fn closing_directory_browser_removes_browser_buffer_cleanly() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.active_buf_mut().lines = vec!["keep".to_owned()];
        editor
            .active_buf_mut()
            .update_path(PathBuf::from("/tmp/keep-browser.rs"));

        let cwd = std::env::current_dir().unwrap();
        editor.open_directory(&cwd);
        assert!(editor.active_buf().is_browser());
        assert_eq!(editor.buffers.len(), 2);

        editor.handle_browser_key(Key::Char('q'));
        assert!(!editor.active_buf().is_browser());
        assert_eq!(editor.buffers.len(), 1);
        assert_eq!(editor.active_buf().lines, vec!["keep"]);
    }

    #[test]
    fn output_buffer_replaces_empty_scratch_without_orphan() {
        let mut editor = Editor::new(None);
        editor.open_output_buffer("[git status]", Ok("## main\n".to_owned()));
        assert_eq!(editor.buffers.len(), 1);
        assert_eq!(editor.active_buf().title, "[git status]");
        assert!(!editor.dashboard);
    }

    #[test]
    fn multiple_scratch_buffers_get_unique_titles() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.insert_char('a');
        editor.new_scratch_buffer();
        assert_eq!(editor.active_buf().title, "[scratch 2]");
        editor.insert_char('b');
        let first_id = editor.buffers[0].id;
        editor.delete_buffer(first_id, true);
        editor.new_scratch_buffer();
        assert_eq!(editor.active_buf().title, "[scratch]");
    }

    #[test]
    fn filter_and_occur_commands_work_with_undo() {
        let mut editor = Editor::new(None);
        editor.dashboard = false;
        editor.active_buf_mut().lines = vec![
            "alpha one".to_owned(),
            "beta two".to_owned(),
            "alpha three".to_owned(),
        ];

        editor.execute_command("occur alpha");
        assert!(matches!(
            editor.overlay,
            Some(Overlay::Locations { ref items, .. }) if items.len() == 2
        ));
        editor.overlay = None;

        editor.execute_command("filter alpha");
        assert_eq!(editor.active_buf().lines, vec!["alpha one", "alpha three"]);
        editor.undo();
        assert_eq!(editor.active_buf().lines.len(), 3);

        editor.execute_command("filter! beta");
        assert_eq!(editor.active_buf().lines, vec!["alpha one", "alpha three"]);
    }
}

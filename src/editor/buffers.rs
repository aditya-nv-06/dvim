use super::Editor;
use crate::buffer::{absolute_path, Buffer, BufferId};
use std::fs;
use std::io;
use std::path::Path;

impl Editor {
    pub(crate) fn alloc_buffer_id(&mut self) -> BufferId {
        let id = self.next_buffer_id;
        self.next_buffer_id += 1;
        id
    }

    pub(crate) fn open_file(&mut self, path: &Path) {
        let abs = absolute_path(path);
        crate::user_state::record_recent(&abs);
        if abs.is_dir() {
            self.open_directory(&abs);
            return;
        }
        if let Some(existing) = self
            .buffers
            .iter()
            .find(|b| b.path.as_deref() == Some(abs.as_path()) && !b.is_browser())
            .map(|b| b.id)
        {
            self.switch_active_window_to_buffer(existing);
            self.dashboard = false;
            self.overlay = None;
            self.message = format!("Buffer {}", abs.display());
            return;
        }
        let content = match fs::read_to_string(&abs) {
            Ok(content) => Some(content),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                self.message = format!("Open failed: {error}");
                return;
            }
        };
        let existed = content.is_some();
        let target_id = self.alloc_or_reuse_scratch_id();
        let new_buf = Buffer::from_file(target_id, abs.clone(), content.as_deref());
        let buf_id = self.insert_or_replace_buffer(new_buf);
        self.switch_active_window_to_buffer(buf_id);
        self.dashboard = false;
        self.overlay = None;
        self.start_lsp_for_buffer(buf_id);
        if let Some(status) = self.buffer(buf_id).and_then(|b| b.lsp_status.clone()) {
            self.message = format!("{}  ({status})", abs.display());
        } else if existed {
            self.message = format!("Opened {}", abs.display());
        } else {
            self.message = format!("New file {}", abs.display());
        }
    }

    pub(crate) fn open_directory(&mut self, path: &Path) {
        let directory = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let mut entries = match fs::read_dir(&directory) {
            Ok(entries) => entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .collect::<Vec<_>>(),
            Err(error) => {
                self.message = format!("Could not read directory: {error}");
                return;
            }
        };
        entries.sort_by_key(|entry| {
            (
                !entry.is_dir(),
                entry
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase(),
            )
        });
        let parent = directory.parent().map(Path::to_path_buf);
        if let Some(parent) = &parent {
            entries.insert(0, parent.clone());
        }
        let lines = if entries.is_empty() {
            vec!["(empty directory)".to_owned()]
        } else {
            entries
                .iter()
                .map(|entry| {
                    if parent.as_ref() == Some(entry) {
                        "../".to_owned()
                    } else {
                        let name = entry.file_name().unwrap_or_default().to_string_lossy();
                        if entry.is_dir() {
                            format!("{name}/")
                        } else {
                            name.into_owned()
                        }
                    }
                })
                .collect()
        };
        let target_id = self.alloc_or_reuse_scratch_id();
        let buf = Buffer::new_browser(target_id, directory, entries, lines);
        let buf_id = self.insert_or_replace_buffer(buf);
        self.switch_active_window_to_buffer(buf_id);
        self.dashboard = false;
        self.overlay = None;
        self.message = "j/k or arrows select  Enter open  h/Backspace parent  q scratch".to_owned();
    }

    pub(crate) fn open_output_buffer(&mut self, title: &str, result: io::Result<String>) {
        match result {
            Ok(output) => {
                if let Some(existing_id) = self
                    .buffers
                    .iter()
                    .find(|b| b.readonly && b.title == title)
                    .map(|b| b.id)
                {
                    let mut replacement = Buffer::new_output(existing_id, title, &output);
                    std::mem::swap(
                        self.buffer_mut(existing_id).expect("existing buffer"),
                        &mut replacement,
                    );
                    self.switch_active_window_to_buffer(existing_id);
                } else {
                    let id = self.alloc_or_reuse_scratch_id();
                    self.insert_or_replace_buffer(Buffer::new_output(id, title, &output));
                    self.switch_active_window_to_buffer(id);
                }
                self.dashboard = false;
                self.overlay = None;
                self.active_win_mut().row = 0;
                self.active_win_mut().col = 0;
                self.active_win_mut().top = 0;
                self.active_win_mut().left = 0;
                self.message = format!("{title}  (:bd close, C-x b switch)");
            }
            Err(error) => self.message = format!("{title}: {error}"),
        }
    }

    pub(crate) fn new_scratch_buffer(&mut self) {
        if self.active_buf().is_empty_scratch() {
            self.dashboard = false;
            self.overlay = None;
            self.message = "Scratch buffer".to_owned();
            return;
        }
        let id = self.alloc_buffer_id();
        let mut buf = Buffer::new_scratch(id);
        let mut n = 1usize;
        loop {
            let candidate = if n == 1 {
                "[scratch]".to_owned()
            } else {
                format!("[scratch {n}]")
            };
            if !self.buffers.iter().any(|b| b.title == candidate) {
                buf.title = candidate;
                break;
            }
            n += 1;
        }
        self.buffers.push(buf);
        self.switch_active_window_to_buffer(id);
        self.dashboard = false;
        self.overlay = None;
        self.message = format!("New {}", self.active_buf().title);
    }

    fn active_scratch_is_replaceable(&self) -> Option<BufferId> {
        let active_id = self.active_buffer_id();
        let active_buf = self.buffer(active_id)?;
        if !active_buf.is_empty_scratch() {
            return None;
        }
        let active_win_id = self.active_window_id();
        let used_elsewhere = self.tabs.iter().any(|tab| {
            tab.windows
                .iter()
                .any(|w| w.id != active_win_id && w.buffer_id == active_id)
        });
        (!used_elsewhere).then_some(active_id)
    }

    fn alloc_or_reuse_scratch_id(&mut self) -> BufferId {
        if let Some(id) = self.active_scratch_is_replaceable() {
            id
        } else {
            self.alloc_buffer_id()
        }
    }

    fn insert_or_replace_buffer(&mut self, buf: Buffer) -> BufferId {
        let id = buf.id;
        if let Some(slot) = self.buffers.iter_mut().find(|b| b.id == id) {
            *slot = buf;
            for tab in &mut self.tabs {
                for win in &mut tab.windows {
                    if win.buffer_id == id {
                        win.row = 0;
                        win.col = 0;
                        win.top = 0;
                        win.left = 0;
                        win.folds.clear();
                    }
                }
            }
        } else {
            self.buffers.push(buf);
        }
        id
    }

    pub(crate) fn switch_active_window_to_buffer(&mut self, buf_id: BufferId) {
        if self.buffer(buf_id).is_none() {
            return;
        }
        let win = self.active_win_mut();
        if win.buffer_id != buf_id {
            win.buffer_id = buf_id;
            win.row = 0;
            win.col = 0;
            win.top = 0;
            win.left = 0;
            win.folds.clear();
            self.visual_anchor = None;
            if self.mode == super::Mode::Visual {
                self.mode = super::Mode::Normal;
            }
        }
    }

    pub(crate) fn cycle_buffer(&mut self, delta: isize) {
        if self.buffers.len() <= 1 {
            self.message = "Only one buffer".to_owned();
            return;
        }
        let current = self.active_buffer_id();
        let pos = self
            .buffers
            .iter()
            .position(|b| b.id == current)
            .unwrap_or(0);
        let len = self.buffers.len() as isize;
        let next = (pos as isize + delta).rem_euclid(len) as usize;
        let next_id = self.buffers[next].id;
        let name = self.buffers[next].display_name();
        self.switch_active_window_to_buffer(next_id);
        self.message = format!("Buffer: {name}");
    }

    pub(crate) fn delete_buffer(&mut self, buf_id: BufferId, force: bool) {
        let Some(pos) = self.buffers.iter().position(|b| b.id == buf_id) else {
            self.message = "Buffer not found".to_owned();
            return;
        };
        if self.buffers[pos].dirty && !force {
            self.message = "Unsaved changes in buffer. Use :bd! or save first".to_owned();
            return;
        }
        let title = self.buffers[pos].title.clone();
        self.buffers.remove(pos);
        if self.buffers.is_empty() {
            let new_id = self.alloc_buffer_id();
            self.buffers.push(Buffer::new_scratch(new_id));
        }
        let fallback_id = self.buffers[pos.min(self.buffers.len() - 1)].id;
        for tab in &mut self.tabs {
            for win in &mut tab.windows {
                if win.buffer_id == buf_id {
                    win.buffer_id = fallback_id;
                    win.row = 0;
                    win.col = 0;
                    win.top = 0;
                    win.left = 0;
                    win.folds.clear();
                }
            }
        }
        self.visual_anchor = None;
        if self.mode == super::Mode::Visual {
            self.mode = super::Mode::Normal;
        }
        self.message = format!("Closed buffer {title}");
    }

    pub(crate) fn save_active(&mut self, target: Option<&str>) {
        if let Some(name) = target.filter(|n| !n.is_empty()) {
            let abs = absolute_path(Path::new(name));
            self.active_buf_mut().update_path(abs);
        }
        if self.active_buf().path.is_none() {
            self.begin_prompt("Save as: ");
            return;
        }
        if self.format_on_save && self.active_buf().lsp.as_ref().is_some_and(|l| l.is_ready()) {
            self.request_format();
        }
        let buf_id = self.active_buffer_id();
        let save_result = self.active_buf_mut().save_to_disk();
        match save_result {
            Ok(path) => {
                let mut lsp_error = None;
                let mut start_lsp = false;
                if let Some(buf) = self.buffer_mut(buf_id) {
                    if let Some(lsp) = buf.lsp.as_mut() {
                        let lines = buf.lines.clone();
                        if let Err(error) = lsp.sync(&lines).and_then(|()| lsp.saved()) {
                            lsp_error = Some(error.to_string());
                        }
                    } else if crate::lsp::config::is_supported(&path) {
                        start_lsp = true;
                    }
                }
                if start_lsp {
                    self.start_lsp_for_buffer(buf_id);
                }
                self.message = match lsp_error {
                    Some(error) => format!("Saved; LSP notification failed: {error}"),
                    None => format!("Written {}", path.display()),
                };
            }
            Err(error) => self.message = format!("Save failed: {error}"),
        }
    }

    /// Saves every dirty buffer that has a file path and notifies its LSP server.
    /// Returns `Ok(saved_count)` on success, or `Err(error_message)` if a write failed.
    pub(crate) fn save_all_buffers(&mut self) -> Result<usize, String> {
        let ids: Vec<_> = self
            .buffers
            .iter()
            .filter(|b| b.dirty && b.path.is_some())
            .map(|b| b.id)
            .collect();
        let mut saved = 0usize;
        for id in ids {
            let Some(buf) = self.buffer_mut(id) else {
                continue;
            };
            if let Err(err) = buf.save_to_disk() {
                return Err(format!("Save failed: {err}"));
            }
            saved += 1;
            if let Some(lsp) = buf.lsp.as_mut() {
                let lines = buf.lines.clone();
                let _ = lsp.sync(&lines).and_then(|()| lsp.saved());
            }
        }
        Ok(saved)
    }
}

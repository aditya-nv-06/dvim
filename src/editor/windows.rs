use super::{Editor, Mode};
use crate::layout::{LayoutNode, MoveDirection, SplitDirection, Tab, Window};
use std::path::Path;

impl Editor {
    // --- Tab operations ---

    pub(crate) fn new_tab(&mut self, path: Option<&Path>) {
        let buf_id = self.active_buffer_id();
        let win_id = self.next_window_id;
        self.next_window_id += 1;
        self.tabs.push(Tab::new(Window::new(win_id, buf_id)));
        self.active_tab = self.tabs.len() - 1;
        self.visual_anchor = None;
        self.dashboard = false;
        self.overlay = None;
        if let Some(path) = path {
            self.open_file(path);
        } else {
            self.message = format!("Tab {} (gt/gT switch, :tabc close)", self.tabs.len());
        }
    }

    pub(crate) fn move_pane_to_new_tab(&mut self) {
        if self.active_tab_ref().windows.len() <= 1 {
            self.message = "Already the only pane in this tab".to_owned();
            return;
        }
        let buf_id = self.active_buffer_id();
        let (row, col, top, left) = {
            let win = self.active_win();
            (win.row, win.col, win.top, win.left)
        };
        self.close_active_window(false);
        let win_id = self.next_window_id;
        self.next_window_id += 1;
        let mut win = Window::new(win_id, buf_id);
        win.row = row;
        win.col = col;
        win.top = top;
        win.left = left;
        self.tabs.push(Tab::new(win));
        self.active_tab = self.tabs.len() - 1;
        self.visual_anchor = None;
        self.message = format!("Moved pane to tab {}", self.tabs.len());
    }

    pub(crate) fn cycle_tab(&mut self, delta: isize) {
        if self.tabs.len() <= 1 {
            self.cycle_buffer(delta);
            return;
        }
        let len = self.tabs.len() as isize;
        self.active_tab = (self.active_tab as isize + delta).rem_euclid(len) as usize;
        self.visual_anchor = None;
        self.mode = Mode::Normal;
        self.message = format!(
            "Tab {}/{}: {}",
            self.active_tab + 1,
            self.tabs.len(),
            self.active_buf().display_name()
        );
    }

    pub(crate) fn goto_tab(&mut self, index: usize) {
        if self.tabs.len() > 1 {
            if index < self.tabs.len() {
                self.active_tab = index;
                self.visual_anchor = None;
                self.mode = Mode::Normal;
                self.message = format!(
                    "Tab {}/{}: {}",
                    self.active_tab + 1,
                    self.tabs.len(),
                    self.active_buf().display_name()
                );
            } else {
                self.message = format!("No tab {}", index + 1);
            }
        } else if let Some(buf) = self.buffers.get(index) {
            let id = buf.id;
            let name = buf.display_name();
            self.switch_active_window_to_buffer(id);
            self.message = format!("Buffer {}: {name}", index + 1);
        } else {
            self.message = format!("No buffer {}", index + 1);
        }
    }

    pub(crate) fn close_tab(&mut self, force: bool) {
        if self.tabs.len() <= 1 {
            self.close_active_window(force);
            return;
        }
        self.tabs.remove(self.active_tab);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.visual_anchor = None;
        self.mode = Mode::Normal;
        self.message = format!("Closed tab ({} remaining)", self.tabs.len());
    }

    pub(crate) fn keep_only_tab(&mut self) {
        let current = self.tabs.remove(self.active_tab);
        self.tabs = vec![current];
        self.active_tab = 0;
        self.message = "Closed other tabs".to_owned();
    }

    // --- Window / pane operations ---

    pub(crate) fn split_active_window(&mut self, direction: SplitDirection) {
        let new_id = self.next_window_id;
        self.next_window_id += 1;
        let current = self.active_win();
        let mut new_win = Window::new(new_id, current.buffer_id);
        new_win.row = current.row;
        new_win.col = current.col;
        new_win.top = current.top;
        new_win.left = current.left;
        let tab = self.active_tab_mut();
        let active = tab.active_window;
        if tab.layout.split_window(active, new_id, direction) {
            tab.windows.push(new_win);
            tab.focus(new_id);
            self.message = match direction {
                SplitDirection::Horizontal => "Split horizontal (C-w h/j/k/l move)".to_owned(),
                SplitDirection::Vertical => "Split vertical (C-w h/j/k/l move)".to_owned(),
            };
        }
    }

    pub(crate) fn close_active_window(&mut self, force: bool) {
        let closed = {
            let tab = self.active_tab_mut();
            let active = tab.active_window;
            if tab.layout.close_window(active) {
                tab.windows.retain(|w| w.id != active);
                tab.active_window = tab.layout.window_ids()[0];
                tab.previous_window = None;
                true
            } else {
                false
            }
        };
        if closed {
            self.visual_anchor = None;
            self.message = "Closed pane".to_owned();
        } else if self.tabs.len() > 1 {
            self.close_tab(force);
        } else if self.any_dirty() && !force {
            self.message = "Unsaved changes. Use :q! or :wq".to_owned();
        } else {
            if force {
                self.force_quit = true;
            }
            self.quit = true;
        }
    }

    pub(crate) fn keep_only_active_window(&mut self) {
        let tab = self.active_tab_mut();
        let active = tab.active_window;
        tab.layout = LayoutNode::Leaf(active);
        tab.windows.retain(|w| w.id == active);
        tab.previous_window = None;
        self.message = "Closed other panes".to_owned();
    }

    pub(crate) fn focus_window_direction(&mut self, direction: MoveDirection) {
        let area = self.last_pane_area;
        let target = {
            let tab = self.active_tab_ref();
            tab.layout
                .focus_direction(area, tab.active_window, direction)
        };
        if let Some(target) = target {
            self.active_tab_mut().focus(target);
            self.visual_anchor = None;
            self.mode = Mode::Normal;
        }
    }

    pub(crate) fn cycle_window(&mut self) {
        self.cycle_window_step(1);
    }

    pub(crate) fn cycle_window_step(&mut self, delta: isize) {
        let ids = self.active_tab_ref().layout.window_ids();
        if ids.len() <= 1 {
            return;
        }
        let cur = self.active_window_id();
        let pos = ids.iter().position(|&id| id == cur).unwrap_or(0) as isize;
        let next = ids[(pos + delta).rem_euclid(ids.len() as isize) as usize];
        self.active_tab_mut().focus(next);
        self.visual_anchor = None;
        self.mode = Mode::Normal;
    }

    pub(crate) fn focus_previous_window(&mut self) {
        let prev = self.active_tab_ref().previous_window;
        if let Some(prev) = prev {
            self.active_tab_mut().focus(prev);
            self.visual_anchor = None;
            self.mode = Mode::Normal;
        }
    }

    pub(crate) fn resize_active_window(&mut self, direction: SplitDirection, delta: f32) {
        let tab = self.active_tab_mut();
        let active = tab.active_window;
        if tab.layout.resize_window(active, direction, delta) {
            self.message = "Resized pane".to_owned();
        }
    }

    pub(crate) fn equalize_windows(&mut self) {
        self.active_tab_mut().layout.equalize();
        self.message = "Equalized panes".to_owned();
    }
}

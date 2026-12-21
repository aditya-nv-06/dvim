use super::{Editor, Mode};

impl Editor {
    pub(super) fn move_vertical(&mut self, amount: isize) {
        let max_row = self.active_buf().lines.len().saturating_sub(1);
        let current_row = self.active_win().row;
        let goal_col = self.active_win().col;
        let next_row = self
            .active_win()
            .next_visible_row(current_row, amount, max_row);
        let max_col = self.active_buf().char_len(next_row);
        let win = self.active_win_mut();
        win.row = next_row;
        win.col = goal_col.min(max_col);
    }

    pub(super) fn insert_char(&mut self, ch: char) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let buf = self.active_buf_mut();
        buf.save_undo(row, col);
        let mut chars = buf.char_vec(row);
        let at = col.min(chars.len());
        chars.insert(at, ch);
        buf.set_line(row, &chars);
        buf.dirty = true;
        self.active_win_mut().col = at + 1;
    }

    pub(super) fn insert_char_autopair(&mut self, ch: char) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let chars = self.active_buf().char_vec(row);
        let at = col.min(chars.len());

        // Skip over matching closer if already under cursor.
        if matches!(ch, ')' | ']' | '}' | '"' | '\'' | '`') && chars.get(at) == Some(&ch) {
            self.active_win_mut().col = at + 1;
            return;
        }

        let pair = match ch {
            '(' => Some(')'),
            '[' => Some(']'),
            '{' => Some('}'),
            '"' => Some('"'),
            '\'' => Some('\''),
            '`' => Some('`'),
            _ => None,
        };

        if let Some(close) = pair {
            // Avoid auto-pairing quotes right after an alphanumeric char (e.g. `don't`).
            let prev_alnum = at > 0 && chars[at - 1].is_alphanumeric();
            if matches!(ch, '"' | '\'' | '`') && prev_alnum {
                self.insert_char(ch);
                return;
            }
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let mut updated = chars;
            updated.insert(at, ch);
            updated.insert(at + 1, close);
            buf.set_line(row, &updated);
            buf.dirty = true;
            self.active_win_mut().col = at + 1;
        } else {
            self.insert_char(ch);
        }
    }

    pub(super) fn insert_newline(&mut self, below: bool) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let buf = self.active_buf_mut();
        buf.save_undo(row, col);
        let next_row = if below {
            let next = row + 1;
            buf.lines.insert(next, String::new());
            next
        } else {
            let chars = buf.char_vec(row);
            let split = col.min(chars.len());
            let before: String = chars[..split].iter().collect();
            let after: String = chars[split..].iter().collect();
            buf.lines[row] = before;
            let next = row + 1;
            buf.lines.insert(next, after);
            next
        };
        buf.dirty = true;
        let win = self.active_win_mut();
        win.row = next_row;
        win.col = 0;
    }

    pub(super) fn backspace(&mut self) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        if col > 0 {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let mut chars = buf.char_vec(row);
            let is_empty_pair = chars
                .get(col - 1)
                .zip(chars.get(col))
                .is_some_and(|(l, r)| {
                    matches!(
                        (*l, *r),
                        ('(', ')')
                            | ('[', ']')
                            | ('{', '}')
                            | ('"', '"')
                            | ('\'', '\'')
                            | ('`', '`')
                    )
                });
            chars.remove(col - 1);
            if is_empty_pair && col - 1 < chars.len() {
                chars.remove(col - 1);
            }
            buf.set_line(row, &chars);
            buf.dirty = true;
            self.active_win_mut().col = col - 1;
        } else if row > 0 {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let previous_len = buf.char_len(row - 1);
            let current = buf.lines.remove(row);
            buf.lines[row - 1].push_str(&current);
            buf.dirty = true;
            let win = self.active_win_mut();
            win.row = row - 1;
            win.col = previous_len;
        }
    }

    pub(super) fn delete_forward(&mut self) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let len = self.active_buf().char_len(row);
        let line_count = self.active_buf().lines.len();
        if col < len {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let mut chars = buf.char_vec(row);
            chars.remove(col);
            buf.set_line(row, &chars);
            buf.dirty = true;
        } else if row + 1 < line_count {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let next = buf.lines.remove(row + 1);
            buf.lines[row].push_str(&next);
            buf.dirty = true;
        }
    }

    pub(super) fn delete_line(&mut self) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let removed = {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let line = buf.lines.remove(row);
            buf.ensure_valid();
            buf.dirty = true;
            line
        };
        self.register = (removed, true);
        self.clamp_active();
    }

    pub(super) fn undo(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        if let Some((next_row, next_col)) = self.active_buf_mut().undo(row, col) {
            let win = self.active_win_mut();
            win.row = next_row;
            win.col = next_col;
            self.clamp_active();
            self.message = "Undo".to_owned();
        } else {
            self.message = "Nothing to undo".to_owned();
        }
    }

    pub(super) fn redo(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        if let Some((next_row, next_col)) = self.active_buf_mut().redo(row, col) {
            let win = self.active_win_mut();
            win.row = next_row;
            win.col = next_col;
            self.clamp_active();
            self.message = "Redo".to_owned();
        } else {
            self.message = "Nothing to redo".to_owned();
        }
    }

    pub(super) fn search(&mut self, forward: bool) {
        if self.search_term.is_empty() {
            self.message = "No previous search".to_owned();
            return;
        }
        let term = self.search_term.clone();
        let mut hits = Vec::new();
        for (row, line) in self.active_buf().lines.iter().enumerate() {
            let mut from = 0;
            while let Some(offset) = line[from..].find(&term) {
                let byte_index = from + offset;
                let col = line[..byte_index].chars().count();
                hits.push((row, col));
                from = byte_index + term.len();
                if from >= line.len() {
                    break;
                }
            }
        }
        if hits.is_empty() {
            self.message = format!("Pattern not found: {term}");
            return;
        }
        let current = (self.active_win().row, self.active_win().col);
        let target = if forward {
            hits.iter()
                .copied()
                .find(|hit| *hit > current)
                .unwrap_or(hits[0])
        } else {
            hits.iter()
                .copied()
                .rev()
                .find(|hit| *hit < current)
                .unwrap_or(*hits.last().unwrap())
        };
        let win = self.active_win_mut();
        win.row = target.0;
        win.col = target.1;
        self.message = format!("/{term}");
    }

    pub(super) fn copy_selection(&mut self, cut: bool) {
        let Some(((start_row, start_col), (end_row, end_col))) = self.selection() else {
            return;
        };
        if cut && self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let text = {
            let buf = self.active_buf();
            if start_row == end_row {
                let chars = buf.char_vec(start_row);
                let start = start_col.min(chars.len());
                let end = (end_col + 1).min(chars.len()).max(start);
                chars[start..end].iter().collect::<String>()
            } else {
                let mut parts = Vec::new();
                let first = buf.char_vec(start_row);
                parts.push(
                    first[start_col.min(first.len())..]
                        .iter()
                        .collect::<String>(),
                );
                for row in start_row + 1..end_row {
                    parts.push(buf.lines[row].clone());
                }
                let last = buf.char_vec(end_row);
                parts.push(
                    last[..(end_col + 1).min(last.len())]
                        .iter()
                        .collect::<String>(),
                );
                parts.join("\n")
            }
        };
        crate::clipboard::set(&text);
        self.register = (text, false);
        if cut {
            let (cur_row, cur_col) = (self.active_win().row, self.active_win().col);
            let buf = self.active_buf_mut();
            buf.save_undo(cur_row, cur_col);
            if start_row == end_row {
                let mut chars = buf.char_vec(start_row);
                let start = start_col.min(chars.len());
                let end = (end_col + 1).min(chars.len()).max(start);
                chars.drain(start..end);
                buf.set_line(start_row, &chars);
            } else {
                let first = buf.char_vec(start_row);
                let last = buf.char_vec(end_row);
                let mut merged = first[..start_col.min(first.len())].to_vec();
                merged.extend_from_slice(&last[(end_col + 1).min(last.len())..]);
                let line: String = merged.into_iter().collect();
                buf.lines.splice(start_row..=end_row, [line]);
            }
            buf.dirty = true;
            let win = self.active_win_mut();
            win.row = start_row;
            win.col = start_col;
        }
        self.mode = Mode::Normal;
        self.visual_anchor = None;
        self.message = if cut {
            "Cut selection"
        } else {
            "Copied selection"
        }
        .to_owned();
    }

    pub(super) fn paste(&mut self, before: bool) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (mut text, mut linewise) = self.register.clone();
        if let Some(clipboard) = crate::clipboard::get().filter(|value| !value.is_empty()) {
            text = clipboard;
            linewise = false;
        }
        if text.is_empty() {
            self.message = "Register is empty".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let (next_row, next_col) = {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let res = if linewise {
                let index = if before { row } else { row + 1 };
                buf.lines.insert(index, text);
                (index, 0)
            } else {
                let mut chars = buf.char_vec(row);
                let position = if before {
                    col.min(chars.len())
                } else {
                    (col + 1).min(chars.len())
                };
                let pasted: Vec<char> = text.chars().collect();
                let count = pasted.len();
                chars.splice(position..position, pasted);
                buf.set_line(row, &chars);
                (row, position + count.saturating_sub(1))
            };
            buf.dirty = true;
            res
        };
        let win = self.active_win_mut();
        win.row = next_row;
        win.col = next_col;
    }

    pub(super) fn word_forward(&mut self) {
        let row = self.active_win().row;
        let chars = self.active_buf().char_vec(row);
        let mut col = self.active_win().col.min(chars.len());
        while col < chars.len() && !chars[col].is_whitespace() {
            col += 1;
        }
        while col < chars.len() && chars[col].is_whitespace() {
            col += 1;
        }
        if col < chars.len() {
            self.active_win_mut().col = col;
        } else if row + 1 < self.active_buf().lines.len() {
            let win = self.active_win_mut();
            win.row = row + 1;
            win.col = 0;
        }
    }

    pub(super) fn word_backward(&mut self) {
        let row = self.active_win().row;
        let chars = self.active_buf().char_vec(row);
        let mut col = self
            .active_win()
            .col
            .saturating_sub(1)
            .min(chars.len().saturating_sub(1));
        while col > 0 && chars[col].is_whitespace() {
            col -= 1;
        }
        while col > 0 && !chars[col - 1].is_whitespace() {
            col -= 1;
        }
        self.active_win_mut().col = col;
    }

    pub(super) fn word_end(&mut self) {
        let row = self.active_win().row;
        let chars = self.active_buf().char_vec(row);
        if chars.is_empty() {
            return;
        }
        let mut col = (self.active_win().col + 1).min(chars.len() - 1);
        while col < chars.len() - 1 && chars[col].is_whitespace() {
            col += 1;
        }
        while col < chars.len() - 1 && !chars[col + 1].is_whitespace() {
            col += 1;
        }
        self.active_win_mut().col = col;
    }

    pub(super) fn delete_or_yank_word(&mut self, delete: bool) {
        if delete && self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        let chars = self.active_buf().char_vec(row);
        let start = col.min(chars.len());
        let mut end = start;
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
        while end < chars.len() && !chars[end].is_whitespace() {
            end += 1;
        }
        let text: String = chars[start..end].iter().collect();
        crate::clipboard::set(&text);
        self.register = (text, false);
        if delete {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let mut updated = chars[..start].to_vec();
            updated.extend_from_slice(&chars[end..]);
            buf.set_line(row, &updated);
            buf.dirty = true;
        }
    }

    // --- Crease-style code folding ---

    pub(crate) fn toggle_fold_at_cursor(&mut self) {
        let row = self.active_win().row;
        if self.active_win_mut().open_fold_at(row) {
            self.message = "Opened fold".to_owned();
        } else {
            self.close_fold_at_cursor();
        }
    }

    pub(crate) fn close_fold_at_cursor(&mut self) {
        let row = self.active_win().row;
        let range = crate::folds::detect_fold_at(&self.active_buf().lines, row);
        if let Some((start, end)) = range {
            self.active_win_mut().close_fold(start, end);
            self.clamp_active();
            self.message = format!("Folded {} lines", end - start);
        } else {
            self.message = "No foldable block at cursor".to_owned();
        }
    }

    pub(crate) fn open_fold_at_cursor(&mut self) {
        let row = self.active_win().row;
        if self.active_win_mut().open_fold_at(row) {
            self.message = "Opened fold".to_owned();
        } else {
            self.message = "No fold at cursor".to_owned();
        }
    }

    pub(crate) fn close_all_folds(&mut self) {
        let ranges = crate::folds::detect_all_folds(&self.active_buf().lines);
        let count = ranges.len();
        let win = self.active_win_mut();
        win.folds = ranges;
        if win.is_line_hidden(win.row) {
            if let Some(&(start, _)) = win
                .folds
                .iter()
                .find(|&&(s, e)| win.row > s && win.row <= e)
            {
                win.row = start;
            }
        }
        self.clamp_active();
        self.message = format!("Closed {count} fold(s)");
    }

    pub(crate) fn open_all_folds(&mut self) {
        self.active_win_mut().open_all_folds();
        self.message = "Opened all folds".to_owned();
    }

    pub(crate) fn fold_visual_selection(&mut self) {
        let Some(((start_row, _), (end_row, _))) = self.selection() else {
            return;
        };
        self.mode = Mode::Normal;
        self.visual_anchor = None;
        if end_row > start_row {
            self.active_win_mut().close_fold(start_row, end_row);
            self.clamp_active();
            self.message = format!("Folded {} lines", end_row - start_row);
        } else {
            self.message = "Select at least 2 lines to fold".to_owned();
        }
    }

    pub(crate) fn toggle_comment_range(&mut self, start_row: usize, end_row: usize) {
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let prefix = comment_prefix(self.active_path().as_deref());
        let (cur_row, cur_col) = (self.active_win().row, self.active_win().col);
        let buf = self.active_buf_mut();
        let end = end_row.min(buf.lines.len().saturating_sub(1));
        if start_row > end {
            return;
        }
        let all_commented = (start_row..=end)
            .filter(|&r| !buf.lines[r].trim().is_empty())
            .all(|r| buf.lines[r].trim_start().starts_with(prefix));

        buf.save_undo(cur_row, cur_col);
        for r in start_row..=end {
            if buf.lines[r].trim().is_empty() {
                continue;
            }
            if all_commented {
                let indent: String = buf.lines[r]
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .collect();
                let rest = buf.lines[r].trim_start();
                let stripped = rest
                    .strip_prefix(&format!("{prefix} "))
                    .or_else(|| rest.strip_prefix(prefix))
                    .unwrap_or(rest);
                buf.lines[r] = format!("{indent}{stripped}");
            } else {
                let indent: String = buf.lines[r]
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .collect();
                let rest = buf.lines[r].trim_start();
                buf.lines[r] = format!("{indent}{prefix} {rest}");
            }
        }
        buf.dirty = true;
        self.clamp_active();
    }

    pub(crate) fn filter_lines(&mut self, pattern: &str, invert: bool) {
        let pat = pattern.trim();
        if pat.is_empty() {
            self.message = "Usage: :filter <pattern> (or :filter! <pattern> to exclude)".to_owned();
            return;
        }
        if self.active_buf().readonly {
            self.message = "Buffer is read-only".to_owned();
            return;
        }
        let smart_case = !pat.chars().any(char::is_uppercase);
        let pat_lower = pat.to_lowercase();
        let (cur_row, cur_col) = (self.active_win().row, self.active_win().col);
        let buf = self.active_buf_mut();
        let total = buf.lines.len();
        let mut kept: Vec<String> = buf
            .lines
            .iter()
            .filter(|line| {
                let matched = if smart_case {
                    line.to_lowercase().contains(&pat_lower)
                } else {
                    line.contains(pat)
                };
                if invert {
                    !matched
                } else {
                    matched
                }
            })
            .cloned()
            .collect();
        if kept.is_empty() {
            kept.push(String::new());
        }
        let kept_count = kept.len();
        buf.save_undo(cur_row, cur_col);
        buf.lines = kept;
        buf.dirty = true;
        let win = self.active_win_mut();
        win.row = 0;
        win.col = 0;
        win.top = 0;
        win.left = 0;
        win.folds.clear();
        self.clamp_active();
        let verb = if invert { "Excluded" } else { "Kept" };
        self.message = format!("{verb} filter '{pat}': {kept_count}/{total} line(s) (u to undo)");
    }

    pub(crate) fn occur_lines(&mut self, pattern: &str) {
        let pat = pattern.trim();
        if pat.is_empty() {
            self.message = "Usage: :occur <pattern>".to_owned();
            return;
        }
        let smart_case = !pat.chars().any(char::is_uppercase);
        let pat_lower = pat.to_lowercase();
        let path = self
            .active_path()
            .unwrap_or_else(|| std::path::PathBuf::from(&self.active_buf().title));
        let items: Vec<crate::lsp::protocol::LocationItem> = self
            .active_buf()
            .lines
            .iter()
            .enumerate()
            .filter_map(|(row, line)| {
                let col_byte = if smart_case {
                    line.to_lowercase().find(&pat_lower)
                } else {
                    line.find(pat)
                }?;
                let col = line[..col_byte.min(line.len())].chars().count();
                Some(crate::lsp::protocol::LocationItem {
                    path: path.clone(),
                    row,
                    col,
                    label: format!("{:>4}: {}", row + 1, line.trim()),
                })
            })
            .collect();
        if items.is_empty() {
            self.message = format!("No lines matching '{pat}'");
        } else {
            let count = items.len();
            self.overlay = Some(super::Overlay::Locations {
                title: format!("Matches for '{pat}' ({count})"),
                items,
                selected: 0,
            });
        }
    }
}

fn comment_prefix(path: Option<&std::path::Path>) -> &'static str {
    let ext = path
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "py" | "pyi" | "sh" | "bash" | "zsh" | "yaml" | "yml" | "toml" | "tf" | "tfvars" => "#",
        "lua" | "sql" => "--",
        "el" => ";",
        _ => "//",
    }
}

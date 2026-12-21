use super::{Editor, Mode, Overlay};
use crate::layout::{MoveDirection, SplitDirection};
use crate::lsp::protocol;
use crate::lsp::LspClient;
use serde_json::Value;
use std::fs;

impl Editor {
    pub(crate) fn start_lsp_for_buffer(&mut self, buf_id: usize) {
        let Some(buf) = self.buffer_mut(buf_id) else {
            return;
        };
        buf.lsp = None;
        buf.diagnostics.clear();
        buf.semantic_tokens.clear();
        buf.inlay_hints.clear();
        buf.lsp_actions.clear();
        buf.lsp_status = None;
        let Some(path) = buf.path.clone() else {
            return;
        };
        if buf.is_browser() || !crate::lsp::config::is_supported(&path) {
            return;
        }
        match LspClient::start(&path, &buf.lines) {
            Ok(client) => {
                let program = client.program().to_owned();
                buf.lsp_status = Some(format!("starting {program}..."));
                buf.lsp = Some(client);
            }
            Err(error) => {
                buf.lsp_status = Some(format!("LSP unavailable: {error}"));
            }
        }
    }

    pub(crate) fn poll_all_lsp(&mut self) {
        let buf_ids: Vec<_> = self.buffers.iter().map(|b| b.id).collect();
        let active_id = self.active_buffer_id();
        let mut responses_to_handle = Vec::new();
        let mut pending_message: Option<String> = None;
        for id in buf_ids {
            let poll_result = {
                let Some(buf) = self.buffer_mut(id) else {
                    continue;
                };
                let lines = buf.lines.clone();
                let Some(lsp) = buf.lsp.as_mut() else {
                    continue;
                };
                if let Err(error) = lsp.sync(&lines) {
                    buf.lsp_status = Some(format!("LSP sync error: {error}"));
                }
                let result = lsp.poll(&lines);
                if let Some(diagnostics) = result.diagnostics {
                    buf.diagnostics = diagnostics;
                }
                if result.became_ready {
                    let program = lsp.program().to_owned();
                    buf.lsp_status = Some(format!("LSP ready ({program})"));
                    if id == active_id {
                        pending_message = Some(format!(
                            "LSP connected ({program})  K hover  C-Space complete  :diag"
                        ));
                    }
                }
                if let Some(error) = result.error {
                    buf.lsp_status = Some(format!("LSP error: {error}"));
                    if id == active_id {
                        pending_message = Some(format!("LSP error: {error}"));
                    }
                } else if let Some(msg) = result.status_message {
                    if id == active_id {
                        pending_message = Some(msg);
                    }
                }
                result.responses
            };
            for response in poll_result {
                responses_to_handle.push((id, response));
            }
        }
        if let Some(message) = pending_message {
            self.message = message;
        }
        for (buf_id, response) in responses_to_handle {
            self.handle_lsp_response(buf_id, response);
        }
    }

    pub(crate) fn request_hover(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        match self
            .active_buf_mut()
            .lsp
            .as_mut()
            .map(|lsp| lsp.request_hover(row, col))
        {
            Some(Ok(())) => self.message = "LSP hover requested...".to_owned(),
            Some(Err(err)) => self.message = format!("LSP hover: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn request_definition(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        match self
            .active_buf_mut()
            .lsp
            .as_mut()
            .map(|lsp| lsp.request_definition(row, col))
        {
            Some(Ok(())) => self.message = "LSP definition requested...".to_owned(),
            Some(Err(err)) => self.message = format!("LSP definition: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn request_references(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        match self
            .active_buf_mut()
            .lsp
            .as_mut()
            .map(|lsp| lsp.request_references(row, col))
        {
            Some(Ok(())) => self.message = "LSP references requested...".to_owned(),
            Some(Err(err)) => self.message = format!("LSP references: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn request_completion(&mut self, trigger: Option<char>, auto_triggered: bool) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        let (start_col, _) = self.active_buf().word_prefix_at(row, col);
        let lines = self.active_buf().lines.clone();
        let res = self.active_buf_mut().lsp.as_mut().map(|lsp| {
            let _ = lsp.sync(&lines);
            lsp.request_completion(row, col, trigger, auto_triggered)
        });
        match res {
            Some(Ok(())) => {
                self.completion_pending = Some((row, start_col, auto_triggered));
                if !auto_triggered {
                    self.message = "LSP completion requested...".to_owned();
                }
            }
            Some(Err(err)) if !auto_triggered => {
                self.message = format!("LSP completion: {err}");
            }
            None if !auto_triggered => {
                self.message = "No LSP server for this buffer".to_owned();
            }
            _ => {}
        }
    }

    pub(crate) fn request_signature(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        match self
            .active_buf_mut()
            .lsp
            .as_mut()
            .map(|lsp| lsp.request_signature(row, col))
        {
            Some(Ok(())) => self.message = "LSP signature requested...".to_owned(),
            Some(Err(err)) => self.message = format!("LSP signature: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn request_format(&mut self) {
        let lines = self.active_buf().lines.clone();
        match self.active_buf_mut().lsp.as_mut().map(|lsp| {
            let _ = lsp.sync(&lines);
            lsp.request_format()
        }) {
            Some(Ok(())) => self.message = "LSP format requested...".to_owned(),
            Some(Err(err)) => self.message = format!("LSP format: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn request_semantic_tokens(&mut self) {
        let lines = self.active_buf().lines.clone();
        match self.active_buf_mut().lsp.as_mut().map(|lsp| {
            let _ = lsp.sync(&lines);
            lsp.request_semantic_tokens()
        }) {
            Some(Ok(())) => self.message = "LSP semantic tokens requested...".to_owned(),
            Some(Err(err)) => self.message = format!("LSP semantic tokens: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn toggle_or_request_inlay_hints(&mut self) {
        if self.active_buf().show_inlay_hints {
            self.active_buf_mut().show_inlay_hints = false;
            self.message = "Inlay hints hidden".to_owned();
            return;
        }
        let lines = self.active_buf().lines.clone();
        match self.active_buf_mut().lsp.as_mut().map(|lsp| {
            let _ = lsp.sync(&lines);
            lsp.request_inlay_hints(&lines)
        }) {
            Some(Ok(())) => {
                self.active_buf_mut().show_inlay_hints = true;
                self.message = "LSP inlay hints requested...".to_owned();
            }
            Some(Err(err)) => self.message = format!("LSP inlay hints: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn request_code_actions(&mut self) {
        let (row, col) = (self.active_win().row, self.active_win().col);
        let diags = self.active_buf().diagnostics.clone();
        match self
            .active_buf_mut()
            .lsp
            .as_mut()
            .map(|lsp| lsp.request_code_actions(row, col, &diags))
        {
            Some(Ok(())) => self.message = "LSP code actions requested...".to_owned(),
            Some(Err(err)) => self.message = format!("LSP code actions: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn request_rename(&mut self, new_name: &str) {
        if new_name.is_empty() {
            self.message = "Usage: :rename <new-name>".to_owned();
            return;
        }
        let (row, col) = (self.active_win().row, self.active_win().col);
        match self
            .active_buf_mut()
            .lsp
            .as_mut()
            .map(|lsp| lsp.request_rename(row, col, new_name))
        {
            Some(Ok(())) => self.message = format!("LSP rename requested: {new_name}"),
            Some(Err(err)) => self.message = format!("LSP rename: {err}"),
            None => self.message = "No LSP server for this buffer".to_owned(),
        }
    }

    pub(crate) fn show_diagnostics(&mut self) {
        if self.active_buf().lsp.is_none() && self.active_buf().diagnostics.is_empty() {
            self.message = "No LSP server for this buffer".to_owned();
            return;
        }
        let row = self.active_win().row;
        let selected = self
            .active_buf()
            .diagnostics
            .iter()
            .position(|d| d.row >= row)
            .unwrap_or(0);
        self.overlay = Some(Overlay::Diagnostics { selected });
    }

    pub(crate) fn maybe_trigger_completion(&mut self, ch: char) {
        if self.mode != Mode::Insert {
            return;
        }
        let lsp_ready = self
            .active_buf()
            .lsp
            .as_ref()
            .is_some_and(|lsp| lsp.is_ready());
        let trigger_char = self
            .active_buf()
            .lsp
            .as_ref()
            .is_some_and(|lsp| lsp.is_ready() && lsp.completion_triggers().contains(&ch));
        if trigger_char {
            self.request_completion(Some(ch), true);
            return;
        }
        if crate::buffer::is_ident_char(ch) {
            let (row, col) = (self.active_win().row, self.active_win().col);
            let (start_col, prefix) = self.active_buf().word_prefix_at(row, col);
            if prefix.chars().count() >= 2 {
                if lsp_ready {
                    self.request_completion(None, true);
                } else {
                    let items = self.active_buf().collect_word_completions(&prefix, 30);
                    if !items.is_empty() {
                        self.overlay = Some(Overlay::Completion(super::CompletionMenu {
                            items,
                            selected: 0,
                            prefix,
                            start_col,
                        }));
                    }
                }
            }
        }
    }

    pub(crate) fn accept_completion(&mut self) {
        let Some(Overlay::Completion(menu)) = self.overlay.take() else {
            return;
        };
        let selected_item = menu
            .filtered()
            .get(menu.selected)
            .map(|(_, item)| (*item).clone());
        let Some(item) = selected_item else {
            return;
        };
        let (row, col) = (self.active_win().row, self.active_win().col);
        if let Some((sr, sc, er, ec, new_text)) = item.text_edit {
            // Convert char cols to UTF-16 cols cleanly
            let start_u16 = self
                .active_buf()
                .lines
                .get(sr)
                .map_or(sc, |l| crate::buffer::char_to_utf16(l, sc));
            let end_u16 = self
                .active_buf()
                .lines
                .get(er)
                .map_or(ec, |l| crate::buffer::char_to_utf16(l, ec));
            let utf16_edit = serde_json::json!([{
                "range": {
                    "start": {"line": sr, "character": start_u16},
                    "end": {"line": er, "character": end_u16}
                },
                "newText": new_text
            }]);
            self.apply_lsp_edits(&utf16_edit);
            let inserted_len = new_text.lines().next().map_or(0, |l| l.chars().count());
            let win = self.active_win_mut();
            win.row = sr;
            win.col = sc + inserted_len;
        } else {
            let buf = self.active_buf_mut();
            buf.save_undo(row, col);
            let mut chars = buf.char_vec(row);
            let start = menu.start_col.min(chars.len());
            let end = col.min(chars.len()).max(start);
            let insert_chars: Vec<char> = item.insert_text.chars().collect();
            let inserted_len = insert_chars.len();
            chars.splice(start..end, insert_chars);
            buf.set_line(row, &chars);
            buf.dirty = true;
            self.active_win_mut().col = start + inserted_len;
        }
        self.clamp_active();
    }

    pub(crate) fn apply_code_action(&mut self, action: &Value) {
        let edits = action.get("edit").cloned().unwrap_or(Value::Null);
        let applied = self.apply_lsp_edits(&edits);
        let mut command_error = None;
        if let Some(command_obj) = action.get("command") {
            let (cmd_name, args) = if let Some(cmd) = command_obj.as_str() {
                (
                    Some(cmd),
                    action
                        .get("arguments")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                )
            } else {
                (
                    command_obj.get("command").and_then(Value::as_str),
                    command_obj
                        .get("arguments")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                )
            };
            if let Some(cmd) = cmd_name {
                if let Some(lsp) = self.active_buf_mut().lsp.as_mut() {
                    if let Err(error) = lsp.execute_command(cmd, args) {
                        command_error = Some(error.to_string());
                    }
                }
            }
        }
        self.message = command_error.map_or_else(
            || format!("Applied code action ({applied} edit(s))"),
            |error| format!("LSP action: {error}"),
        );
    }

    fn handle_lsp_response(&mut self, buf_id: usize, response: crate::lsp::LspResponse) {
        if let Some(error) = response.result.get("error").and_then(Value::as_str) {
            if buf_id == self.active_buffer_id() && !response.auto_triggered {
                self.message = format!("LSP {}: {error}", response.method);
            }
            return;
        }
        let is_active = buf_id == self.active_buffer_id();
        match response.method.as_str() {
            "textDocument/hover" if is_active => {
                if let Some(text) = protocol::hover_text(&response.result) {
                    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
                    self.overlay = Some(Overlay::Hover {
                        title: "Hover".to_owned(),
                        lines,
                        scroll: 0,
                    });
                } else {
                    self.message = "No hover information".to_owned();
                }
            }
            "textDocument/definition" if is_active => {
                self.jump_to_definition(&response.result);
            }
            "textDocument/references" if is_active => {
                let items = protocol::parse_locations(&response.result);
                if items.is_empty() {
                    self.message = "No references found".to_owned();
                } else {
                    self.overlay = Some(Overlay::Locations {
                        title: format!("References ({})", items.len()),
                        items,
                        selected: 0,
                    });
                }
            }
            "textDocument/completion" if is_active => {
                let lines = self.active_buf().lines.clone();
                let mut items = protocol::parse_completions(&response.result, &lines);
                let (_, start_col, auto_triggered) = self.completion_pending.take().unwrap_or((
                    self.active_win().row,
                    self.active_win().col,
                    response.auto_triggered,
                ));
                if auto_triggered && self.mode != Mode::Insert {
                    return;
                }
                let (row, col) = (self.active_win().row, self.active_win().col);
                let (prefix_start, prefix) = self.active_buf().word_prefix_at(row, col);
                if items.is_empty() && !prefix.is_empty() {
                    items = self.active_buf().collect_word_completions(&prefix, 30);
                }
                if items.is_empty() {
                    if !auto_triggered {
                        self.message = "No completion results".to_owned();
                    }
                    return;
                }
                let start = if prefix_start <= col {
                    prefix_start
                } else {
                    start_col
                };
                self.overlay = Some(Overlay::Completion(super::CompletionMenu {
                    items,
                    selected: 0,
                    prefix,
                    start_col: start,
                }));
            }
            "textDocument/signatureHelp" if is_active => {
                let lines = protocol::parse_signature_help(&response.result);
                if lines.is_empty() {
                    self.message = "No signature information".to_owned();
                } else {
                    self.overlay = Some(Overlay::Signature { lines, scroll: 0 });
                }
            }
            "textDocument/formatting" | "textDocument/rename" if is_active => {
                let count = self.apply_lsp_edits(&response.result);
                self.message = if count == 0 {
                    "LSP returned no edits".to_owned()
                } else {
                    format!("Applied {count} LSP edit(s)")
                };
            }
            "textDocument/codeAction" if is_active => {
                let items = protocol::parse_code_actions(&response.result);
                if let Some(buf) = self.buffer_mut(buf_id) {
                    buf.lsp_actions = items.iter().map(|i| i.raw.clone()).collect();
                }
                if items.is_empty() {
                    self.message = "No code actions available".to_owned();
                } else {
                    self.overlay = Some(Overlay::Actions { items, selected: 0 });
                }
            }
            "textDocument/semanticTokens/full" => {
                if let Some(buf) = self.buffer_mut(buf_id) {
                    buf.semantic_tokens = protocol::parse_semantic_tokens(
                        &response.result,
                        &response.semantic_token_types,
                        &buf.lines,
                    );
                    if is_active {
                        self.message =
                            format!("Applied {} semantic tokens", buf.semantic_tokens.len());
                    }
                }
            }
            "textDocument/inlayHint" => {
                if let Some(buf) = self.buffer_mut(buf_id) {
                    buf.inlay_hints = protocol::parse_inlay_hints(&response.result, &buf.lines);
                    if is_active {
                        self.message = format!(
                            "Showing {} inlay hint(s) (:inlay to hide)",
                            buf.inlay_hints.len()
                        );
                    }
                }
            }
            _ => {}
        }
    }

    pub(crate) fn jump_to_definition(&mut self, result: &Value) {
        let items = protocol::parse_locations(result);
        let Some(first) = items.first() else {
            self.message = "No definition found".to_owned();
            return;
        };
        if self.active_path().as_ref() != Some(&first.path) {
            self.open_file(&first.path);
        }
        let max_row = self.active_buf().lines.len().saturating_sub(1);
        let row = first.row.min(max_row);
        let col = self
            .active_buf()
            .lines
            .get(row)
            .map_or(0, |line| crate::buffer::utf16_to_char(line, first.col));
        let win = self.active_win_mut();
        win.row = row;
        win.col = col;
        self.message = format!(
            "Definition: {}:{}:{}",
            first.path.display(),
            row + 1,
            col + 1
        );
    }

    pub(crate) fn apply_lsp_edits(&mut self, result: &Value) -> usize {
        let current_uri = self
            .active_path()
            .and_then(|p| url::Url::from_file_path(p).ok())
            .map(|u| u.to_string());
        let documents = protocol::extract_document_edits(result, current_uri.as_deref());
        let mut count = 0;
        for (uri, edits) in documents {
            let Some(path) = url::Url::parse(&uri)
                .ok()
                .and_then(|url| url.to_file_path().ok())
            else {
                continue;
            };
            let open_buf_id = self
                .buffers
                .iter()
                .find(|b| b.path.as_ref() == Some(&path) && !b.is_browser())
                .map(|b| b.id);
            let mut text = if let Some(id) = open_buf_id {
                self.buffer(id).expect("buffer exists").text()
            } else {
                match fs::read_to_string(&path) {
                    Ok(text) => text,
                    Err(_) => continue,
                }
            };
            let starts = crate::buffer::line_byte_starts(&text);
            let mut replacements = edits
                .iter()
                .filter_map(|edit| {
                    let start = edit.pointer("/range/start")?;
                    let end = edit.pointer("/range/end")?;
                    let start = crate::buffer::lsp_byte_offset(&text, &starts, start)?;
                    let end = crate::buffer::lsp_byte_offset(&text, &starts, end)?;
                    let replacement = edit.get("newText")?.as_str()?;
                    Some((start, end, replacement.to_owned()))
                })
                .collect::<Vec<_>>();
            if replacements.is_empty() {
                continue;
            }
            replacements.sort_by_key(|(start, _, _)| std::cmp::Reverse(*start));
            let applied = replacements.len();
            if let Some(id) = open_buf_id {
                let (cur_row, cur_col) = (self.active_win().row, self.active_win().col);
                if let Some(buf) = self.buffer_mut(id) {
                    buf.save_undo(cur_row, cur_col);
                }
            }
            for (start, end, replacement) in replacements {
                if start <= end && end <= text.len() {
                    text.replace_range(start..end, &replacement);
                }
            }
            if let Some(id) = open_buf_id {
                let new_lines = crate::buffer::split_lines_posix(&text);
                if let Some(buf) = self.buffer_mut(id) {
                    buf.lines = new_lines;
                    buf.ensure_valid();
                    buf.dirty = true;
                }
                if id == self.active_buffer_id() {
                    self.clamp_active();
                }
            } else if fs::write(&path, text).is_err() {
                self.message = format!("Could not apply LSP edits to {}", path.display());
                continue;
            }
            count += applied;
        }
        count
    }

    pub(super) fn handle_window_prefix(&mut self, key: crate::input::Key) {
        use crate::input::Key;
        match key {
            Key::Char('s') | Key::Ctrl('s') => self.split_active_window(SplitDirection::Horizontal),
            Key::Char('v') | Key::Ctrl('v') => self.split_active_window(SplitDirection::Vertical),
            Key::Char('h') | Key::Left => self.focus_window_direction(MoveDirection::Left),
            Key::Char('j') | Key::Down => self.focus_window_direction(MoveDirection::Down),
            Key::Char('k') | Key::Up => self.focus_window_direction(MoveDirection::Up),
            Key::Char('l') | Key::Right => self.focus_window_direction(MoveDirection::Right),
            Key::Char('w') | Key::Ctrl('w') => self.cycle_window(),
            Key::Char('e') => self.focus_file_tree(),
            Key::Char('p') => self.focus_previous_window(),
            Key::Char('T') => self.move_pane_to_new_tab(),
            Key::Char('q') | Key::Char('c') => self.close_active_window(false),
            Key::Char('o') => self.keep_only_active_window(),
            Key::Char('+') => self.resize_active_window(SplitDirection::Horizontal, 0.08),
            Key::Char('-') => self.resize_active_window(SplitDirection::Horizontal, -0.08),
            Key::Char('>') => self.resize_active_window(SplitDirection::Vertical, 0.08),
            Key::Char('<') => self.resize_active_window(SplitDirection::Vertical, -0.08),
            Key::Char('=') => self.equalize_windows(),
            Key::Char('x') => self.begin_prompt("M-x "),
            _ => self.message =
                "C-w: s/v split, h/j/k/l/w/p focus, T new tab, q close, o only, +/-/</>/= resize"
                    .to_owned(),
        }
    }

    pub(crate) fn restart_lsp_for_tool(&mut self, tool_id: &str) {
        let Some(tool) = crate::toolbox::TOOLS.iter().find(|t| t.id == tool_id) else {
            return;
        };
        let ids: Vec<_> = self
            .buffers
            .iter()
            .filter(|b| {
                !b.is_browser()
                    && b.path
                        .as_deref()
                        .is_some_and(|p| crate::toolbox::matches_path(tool, p))
            })
            .map(|b| b.id)
            .collect();
        let count = ids.len();
        for id in ids {
            self.start_lsp_for_buffer(id);
        }
        if count > 0 {
            self.message = format!("Restarted {} for {count} buffer(s)", tool.executable);
        } else {
            self.message = format!("No open {} buffers to restart", tool.name);
        }
    }

    pub(crate) fn stop_lsp_for_tool(&mut self, tool_id: &str) {
        let Some(tool) = crate::toolbox::TOOLS.iter().find(|t| t.id == tool_id) else {
            return;
        };
        let mut count = 0;
        for buf in &mut self.buffers {
            if buf
                .path
                .as_deref()
                .is_some_and(|p| crate::toolbox::matches_path(tool, p))
                && buf.lsp.is_some()
            {
                buf.lsp = None;
                buf.diagnostics.clear();
                buf.semantic_tokens.clear();
                buf.inlay_hints.clear();
                buf.lsp_status = Some("stopped".to_owned());
                count += 1;
            }
        }
        self.message = if count > 0 {
            format!("Stopped {} in {count} buffer(s)", tool.executable)
        } else {
            format!("No active {} server running", tool.executable)
        };
    }
}

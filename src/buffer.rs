use crate::lsp::LspClient;
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) type BufferId = usize;

#[derive(Clone)]
pub(crate) struct Snapshot {
    pub(crate) lines: Vec<String>,
    pub(crate) row: usize,
    pub(crate) col: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct DiagnosticItem {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) end_row: usize,
    pub(crate) end_col: usize,
    pub(crate) severity: u64,
    pub(crate) message: String,
    pub(crate) raw: Value,
}

impl DiagnosticItem {
    pub(crate) fn severity_label(&self) -> &'static str {
        match self.severity {
            1 => "error",
            2 => "warning",
            3 => "info",
            _ => "hint",
        }
    }

    pub(crate) fn format_line(&self) -> String {
        format!(
            "{}:{}:{}: {}",
            self.severity_label(),
            self.row + 1,
            self.col + 1,
            self.message
        )
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SemanticToken {
    pub(crate) row: usize,
    pub(crate) start_col: usize,
    pub(crate) end_col: usize,
    pub(crate) token_type: String,
}

#[derive(Clone, Debug)]
pub(crate) struct InlayHintItem {
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) label: String,
}

pub(crate) struct Buffer {
    pub(crate) id: BufferId,
    pub(crate) path: Option<PathBuf>,
    pub(crate) title: String,
    pub(crate) readonly: bool,
    pub(crate) lines: Vec<String>,
    pub(crate) dirty: bool,
    pub(crate) undo: Vec<Snapshot>,
    pub(crate) redo: Vec<Snapshot>,
    pub(crate) browser_dir: Option<PathBuf>,
    pub(crate) browser_entries: Vec<PathBuf>,
    pub(crate) diagnostics: Vec<DiagnosticItem>,
    pub(crate) semantic_tokens: Vec<SemanticToken>,
    pub(crate) inlay_hints: Vec<InlayHintItem>,
    pub(crate) show_inlay_hints: bool,
    pub(crate) lsp: Option<LspClient>,
    pub(crate) lsp_status: Option<String>,
    pub(crate) lsp_actions: Vec<Value>,
}

impl Buffer {
    pub(crate) fn new_scratch(id: BufferId) -> Self {
        Self {
            id,
            path: None,
            title: "[scratch]".to_owned(),
            readonly: false,
            lines: vec![String::new()],
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            browser_dir: None,
            browser_entries: Vec::new(),
            diagnostics: Vec::new(),
            semantic_tokens: Vec::new(),
            inlay_hints: Vec::new(),
            show_inlay_hints: false,
            lsp: None,
            lsp_status: None,
            lsp_actions: Vec::new(),
        }
    }

    pub(crate) fn from_file(id: BufferId, path: PathBuf, content: Option<&str>) -> Self {
        let title = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let lines = content
            .map(split_lines_posix)
            .unwrap_or_else(|| vec![String::new()]);
        Self {
            id,
            path: Some(path),
            title,
            readonly: false,
            lines,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            browser_dir: None,
            browser_entries: Vec::new(),
            diagnostics: Vec::new(),
            semantic_tokens: Vec::new(),
            inlay_hints: Vec::new(),
            show_inlay_hints: false,
            lsp: None,
            lsp_status: None,
            lsp_actions: Vec::new(),
        }
    }

    pub(crate) fn new_output(id: BufferId, title: &str, text: &str) -> Self {
        let mut lines = split_lines_posix(text);
        if lines.len() == 1 && lines[0].is_empty() {
            lines[0] = "(no output)".to_owned();
        }
        Self {
            id,
            path: None,
            title: title.to_owned(),
            readonly: true,
            lines,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            browser_dir: None,
            browser_entries: Vec::new(),
            diagnostics: Vec::new(),
            semantic_tokens: Vec::new(),
            inlay_hints: Vec::new(),
            show_inlay_hints: false,
            lsp: None,
            lsp_status: None,
            lsp_actions: Vec::new(),
        }
    }

    pub(crate) fn new_browser(
        id: BufferId,
        directory: PathBuf,
        entries: Vec<PathBuf>,
        lines: Vec<String>,
    ) -> Self {
        let title = directory
            .file_name()
            .map(|name| format!("{}/", name.to_string_lossy()))
            .unwrap_or_else(|| directory.display().to_string());
        Self {
            id,
            path: Some(directory.clone()),
            title,
            readonly: true,
            lines,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            browser_dir: Some(directory),
            browser_entries: entries,
            diagnostics: Vec::new(),
            semantic_tokens: Vec::new(),
            inlay_hints: Vec::new(),
            show_inlay_hints: false,
            lsp: None,
            lsp_status: None,
            lsp_actions: Vec::new(),
        }
    }

    pub(crate) fn is_empty_scratch(&self) -> bool {
        self.path.is_none()
            && !self.readonly
            && !self.dirty
            && self.browser_dir.is_none()
            && self.lines.len() == 1
            && self.lines[0].is_empty()
    }

    pub(crate) fn is_browser(&self) -> bool {
        self.browser_dir.is_some()
    }

    pub(crate) fn display_name(&self) -> String {
        if self.dirty {
            format!("{} *", self.title)
        } else {
            self.title.clone()
        }
    }

    pub(crate) fn update_path(&mut self, path: PathBuf) {
        self.title = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        self.path = Some(path);
        self.readonly = false;
    }

    pub(crate) fn ensure_valid(&mut self) {
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
    }

    pub(crate) fn char_len(&self, row: usize) -> usize {
        self.lines.get(row).map_or(0, |line| line.chars().count())
    }

    pub(crate) fn char_vec(&self, row: usize) -> Vec<char> {
        self.lines
            .get(row)
            .map(|line| line.chars().collect())
            .unwrap_or_default()
    }

    pub(crate) fn set_line(&mut self, row: usize, chars: &[char]) {
        if let Some(line) = self.lines.get_mut(row) {
            *line = chars.iter().collect();
        }
    }

    pub(crate) fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub(crate) fn save_undo(&mut self, row: usize, col: usize) {
        self.undo.push(Snapshot {
            lines: self.lines.clone(),
            row,
            col,
        });
        if self.undo.len() > 250 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub(crate) fn undo(&mut self, row: usize, col: usize) -> Option<(usize, usize)> {
        let snapshot = self.undo.pop()?;
        self.redo.push(Snapshot {
            lines: self.lines.clone(),
            row,
            col,
        });
        self.lines = snapshot.lines;
        self.ensure_valid();
        self.dirty = true;
        Some((snapshot.row, snapshot.col))
    }

    pub(crate) fn redo(&mut self, row: usize, col: usize) -> Option<(usize, usize)> {
        let snapshot = self.redo.pop()?;
        self.undo.push(Snapshot {
            lines: self.lines.clone(),
            row,
            col,
        });
        self.lines = snapshot.lines;
        self.ensure_valid();
        self.dirty = true;
        Some((snapshot.row, snapshot.col))
    }

    pub(crate) fn save_to_disk(&mut self) -> io::Result<PathBuf> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| io::Error::other("buffer has no path"))?;
        let content = format!("{}\n", self.lines.join("\n"));
        fs::write(&path, content)?;
        self.dirty = false;
        self.readonly = false;
        Ok(path)
    }

    pub(crate) fn word_prefix_at(&self, row: usize, col: usize) -> (usize, String) {
        let chars = self.char_vec(row);
        let end = col.min(chars.len());
        let mut start = end;
        while start > 0 && is_ident_char(chars[start - 1]) {
            start -= 1;
        }
        let prefix: String = chars[start..end].iter().collect();
        (start, prefix)
    }

    pub(crate) fn collect_word_completions(
        &self,
        prefix: &str,
        limit: usize,
    ) -> Vec<crate::lsp::protocol::CompletionItem> {
        use std::collections::BTreeSet;
        let lower = prefix.to_lowercase();
        let mut seen = BTreeSet::new();
        for line in &self.lines {
            let mut word = String::new();
            for ch in line.chars() {
                if is_ident_char(ch) {
                    word.push(ch);
                } else if !word.is_empty() {
                    if word.len() >= 2
                        && word != prefix
                        && (lower.is_empty() || word.to_lowercase().starts_with(&lower))
                    {
                        seen.insert(word.clone());
                    }
                    word.clear();
                }
            }
            if word.len() >= 2
                && word != prefix
                && (lower.is_empty() || word.to_lowercase().starts_with(&lower))
            {
                seen.insert(word);
            }
        }
        seen.into_iter()
            .take(limit)
            .map(|label| crate::lsp::protocol::CompletionItem {
                insert_text: label.clone(),
                label,
                detail: "buffer".to_owned(),
                documentation: String::new(),
                kind_label: "txt",
                text_edit: None,
            })
            .collect()
    }

    pub(crate) fn lsp_status_badge(&self) -> Option<String> {
        if let Some(lsp) = &self.lsp {
            let errors = self.diagnostics.iter().filter(|d| d.severity == 1).count();
            let warnings = self.diagnostics.iter().filter(|d| d.severity == 2).count();
            let label = match lsp.state_label() {
                "initializing" => "LSP...".to_owned(),
                "ready" if errors > 0 || warnings > 0 => format!("LSP E:{errors} W:{warnings}"),
                "ready" => "LSP:ok".to_owned(),
                other => format!("LSP:{other}"),
            };
            Some(label)
        } else {
            None
        }
    }
}

pub(crate) fn is_ident_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

pub(crate) fn absolute_path(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    fs::canonicalize(&joined).unwrap_or(joined)
}

pub(crate) fn split_lines_posix(text: &str) -> Vec<String> {
    let trimmed = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix('\n'))
        .unwrap_or(text);
    if trimmed.is_empty() {
        return vec![String::new()];
    }
    trimmed
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
        .collect()
}

pub(crate) fn utf16_to_char(line: &str, column: usize) -> usize {
    let mut utf16 = 0;
    for (index, ch) in line.chars().enumerate() {
        if utf16 >= column {
            return index;
        }
        utf16 += ch.len_utf16();
    }
    line.chars().count()
}

pub(crate) fn char_to_utf16(line: &str, column: usize) -> usize {
    line.chars().take(column).map(char::len_utf16).sum()
}

pub(crate) fn line_byte_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    starts
}

pub(crate) fn lsp_byte_offset(text: &str, starts: &[usize], position: &Value) -> Option<usize> {
    let row = position.get("line")?.as_u64()? as usize;
    let character = position.get("character")?.as_u64()? as usize;
    let start = *starts.get(row)?;
    let line_end = text[start..]
        .find('\n')
        .map(|offset| start + offset)
        .unwrap_or(text.len());
    let line = &text[start..line_end];
    let mut utf16 = 0;
    for (offset, ch) in line.char_indices() {
        if utf16 >= character {
            return Some(start + offset);
        }
        utf16 += ch.len_utf16();
    }
    Some(line_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_lines_preserves_internal_blank_lines_and_single_trailing_newline() {
        assert_eq!(split_lines_posix(""), vec![""]);
        assert_eq!(split_lines_posix("\n"), vec![""]);
        assert_eq!(split_lines_posix("a\nb\n"), vec!["a", "b"]);
        assert_eq!(split_lines_posix("a\n\n"), vec!["a", ""]);
        assert_eq!(split_lines_posix("a\r\nb\r\n"), vec!["a", "b"]);
    }

    #[test]
    fn utf16_round_trip_handles_multibyte_chars() {
        let line = "a🦀b";
        assert_eq!(char_to_utf16(line, 0), 0);
        assert_eq!(char_to_utf16(line, 1), 1);
        assert_eq!(char_to_utf16(line, 2), 3);
        assert_eq!(char_to_utf16(line, 3), 4);
        assert_eq!(utf16_to_char(line, 0), 0);
        assert_eq!(utf16_to_char(line, 1), 1);
        assert_eq!(utf16_to_char(line, 3), 2);
        assert_eq!(utf16_to_char(line, 4), 3);
    }
}

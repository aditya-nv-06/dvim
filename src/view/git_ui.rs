use super::overlays::centered_rect;
use crate::git::GitEntry;
use crate::picker;
use crate::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;
use std::path::Path;

pub(crate) struct GitOverlayState {
    pub(crate) branch: String,
    pub(crate) entries: Vec<GitEntry>,
    pub(crate) selected: usize,
    pub(crate) diff_lines: Vec<String>,
    pub(crate) diff_scroll: usize,
}

impl GitOverlayState {
    pub(crate) fn load() -> Result<Self, String> {
        let cwd = std::env::current_dir().unwrap_or_default();
        if !crate::git::is_repo(&cwd) {
            return Err("Not a Git repository (run `git init` first)".to_owned());
        }
        let branch = crate::git::branch_name(&cwd).unwrap_or_else(|| "HEAD".to_owned());
        let entries = crate::git::entries().map_err(|e| format!("Git: {e}"))?;
        let mut state = Self {
            branch,
            entries,
            selected: 0,
            diff_lines: Vec::new(),
            diff_scroll: 0,
        };
        state.refresh_diff();
        Ok(state)
    }

    pub(crate) fn refresh(&mut self) {
        let cwd = std::env::current_dir().unwrap_or_default();
        self.branch = crate::git::branch_name(&cwd).unwrap_or_else(|| "HEAD".to_owned());
        if let Ok(entries) = crate::git::entries() {
            self.entries = entries;
        }
        if !self.entries.is_empty() {
            self.selected = self.selected.min(self.entries.len() - 1);
        } else {
            self.selected = 0;
        }
        self.refresh_diff();
    }

    pub(crate) fn refresh_diff(&mut self) {
        self.diff_scroll = 0;
        self.diff_lines = if let Some(entry) = self.entries.get(self.selected) {
            crate::git::diff_for_entry(entry)
        } else {
            vec!["Working tree clean — nothing to commit.".to_owned()]
        };
    }

    pub(crate) fn selected_entry(&self) -> Option<&GitEntry> {
        self.entries.get(self.selected)
    }
}

pub(super) fn draw_git(frame: &mut Frame<'_>, state: &GitOverlayState, theme: &Theme) {
    let area = centered_rect(90, 84, frame.area());
    frame.render_widget(Clear, area);

    let outer = Block::default()
        .title(" DVIM GIT · Interactive Status & Diff ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border_active))
        .style(Style::default().bg(theme.overlay_bg).fg(theme.fg));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // branch & summary bar
            Constraint::Min(6),    // split status + diff
            Constraint::Length(1), // footer
        ])
        .split(inner);

    let staged = state.entries.iter().filter(|e| e.is_staged()).count();
    let untracked = state.entries.iter().filter(|e| e.is_untracked()).count();
    let modified = state.entries.len().saturating_sub(staged + untracked);

    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                format!(" ⎇ {} ", state.branch),
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.success)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(
                format!("{staged} staged"),
                Style::default()
                    .fg(theme.success)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" · ", Style::default().fg(theme.muted)),
            Span::styled(
                format!("{modified} modified"),
                Style::default()
                    .fg(theme.warning)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" · ", Style::default().fg(theme.muted)),
            Span::styled(
                format!("{untracked} untracked"),
                Style::default().fg(theme.info).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            "─".repeat(sections[0].width as usize),
            Style::default().fg(theme.border),
        )),
    ]);
    frame.render_widget(header, sections[0]);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(sections[1]);

    // Left: changed files list
    let list_w = cols[0].width.saturating_sub(2) as usize;
    let list_h = cols[0].height.saturating_sub(2) as usize;
    let first = state
        .selected
        .saturating_sub(list_h.saturating_sub(1))
        .min(state.entries.len().saturating_sub(list_h));

    let mut list_lines = Vec::new();
    if state.entries.is_empty() {
        list_lines.push(Line::from(Span::styled(
            " ✓ Working tree clean",
            Style::default().fg(theme.success),
        )));
    } else {
        for (idx, entry) in state.entries.iter().enumerate().skip(first).take(list_h) {
            let is_selected = idx == state.selected;
            let row_bg = if is_selected {
                theme.surface_alt
            } else {
                theme.overlay_bg
            };
            let status_color = if entry.is_staged() {
                theme.success
            } else if entry.is_untracked() {
                theme.info
            } else if entry.worktree_status == 'D' {
                theme.error
            } else {
                theme.warning
            };
            let (badge, badge_color) = picker::file_badge(Path::new(&entry.path));
            let marker = if is_selected { "▸ " } else { "  " };
            let status = format!("{} ", entry.status_badge());
            let max_path = list_w.saturating_sub(9);
            let path_disp: String = entry.path.chars().take(max_path).collect();
            let used = 2 + 3 + 3 + path_disp.chars().count();
            let pad = " ".repeat(list_w.saturating_sub(used));

            list_lines.push(Line::from(vec![
                Span::styled(
                    marker,
                    Style::default()
                        .fg(theme.accent)
                        .bg(row_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    status,
                    Style::default()
                        .fg(status_color)
                        .bg(row_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{badge} "),
                    Style::default().fg(badge_color).bg(row_bg),
                ),
                Span::styled(
                    path_disp,
                    Style::default()
                        .fg(if is_selected { theme.fg } else { theme.muted })
                        .bg(row_bg)
                        .add_modifier(if is_selected {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                ),
                Span::styled(pad, Style::default().bg(row_bg)),
            ]));
        }
    }
    let list_block = Paragraph::new(list_lines).block(
        Block::default()
            .title(" Changes ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.overlay_bg)),
    );
    frame.render_widget(list_block, cols[0]);

    // Right: diff preview
    let diff_w = cols[1].width.saturating_sub(2) as usize;
    let diff_h = cols[1].height.saturating_sub(2) as usize;
    let diff_lines: Vec<Line<'_>> = state
        .diff_lines
        .iter()
        .skip(state.diff_scroll)
        .take(diff_h)
        .map(|line| {
            let clipped: String = line.chars().take(diff_w).collect();
            let style = diff_line_style(&clipped, theme);
            Line::from(Span::styled(clipped, style))
        })
        .collect();
    let diff_title = state
        .selected_entry()
        .map(|e| format!(" Diff: {} ", e.path))
        .unwrap_or_else(|| " Diff ".to_owned());
    let diff_block = Paragraph::new(diff_lines).block(
        Block::default()
            .title(diff_title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.bg)),
    );
    frame.render_widget(diff_block, cols[1]);

    let footer = Paragraph::new(
        " j/k select · s/Space stage/unstage · a stage all · u unstage · c commit · J/K scroll diff · Enter open · r refresh · q/Esc close ",
    )
    .style(
        Style::default()
            .fg(theme.accent_fg)
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD),
    );
    frame.render_widget(footer, sections[2]);
}

pub(super) fn diff_line_style(line: &str, theme: &Theme) -> Style {
    if line.starts_with("+++") || line.starts_with("---") || line.starts_with("diff ") {
        Style::default()
            .fg(theme.fg)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD)
    } else if line.starts_with("===") {
        Style::default()
            .fg(theme.accent)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD)
    } else if line.starts_with("@@") {
        Style::default().fg(theme.info).bg(theme.bg)
    } else if line.starts_with('+') {
        Style::default().fg(theme.success).bg(theme.bg)
    } else if line.starts_with('-') {
        Style::default().fg(theme.error).bg(theme.bg)
    } else {
        Style::default().fg(theme.muted).bg(theme.bg)
    }
}

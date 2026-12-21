use super::overlays::centered_rect;
use crate::picker::{self, FilePicker};
use crate::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout, Position};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

pub(super) fn draw_picker(frame: &mut Frame<'_>, picker_state: &FilePicker, theme: &Theme) {
    let area = centered_rect(88, 80, frame.area());
    frame.render_widget(Clear, area);

    let outer = Block::default()
        .title(" Find File · Enter open · C-v vsplit · C-s split · Esc close ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border_active))
        .style(Style::default().bg(theme.overlay_bg).fg(theme.fg));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // search input bar
            Constraint::Min(4),    // results + preview
        ])
        .split(inner);

    let results = picker_state.results();
    let total = picker_state.files.len();
    let count_badge = format!(" {}/{total} ", results.len());
    let query_display = if picker_state.query.is_empty() {
        Span::styled("type to filter files...", Style::default().fg(theme.muted))
    } else {
        Span::styled(
            picker_state.query.clone(),
            Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
        )
    };
    let input_block = Paragraph::new(Line::from(vec![
        Span::styled(
            " ❯ ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        query_display,
    ]))
    .block(
        Block::default()
            .title(format!(" Search{count_badge}"))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.accent))
            .style(Style::default().bg(theme.surface)),
    );
    frame.render_widget(input_block, rows[0]);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(rows[1]);

    // Left: matching files with type badges, fuzzy highlights, and full-width selection bar
    let list_inner_w = cols[0].width.saturating_sub(2) as usize;
    let list_height = cols[0].height.saturating_sub(2) as usize;
    let first = picker_state
        .selected
        .saturating_sub(list_height.saturating_sub(1))
        .min(results.len().saturating_sub(list_height));

    let mut list_lines = Vec::new();
    for (index, path) in results.iter().enumerate().skip(first).take(list_height) {
        let is_selected = index == picker_state.selected;
        let label = path.to_string_lossy().to_string();
        let (badge, badge_color) = picker::file_badge(path);
        let row_bg = if is_selected {
            theme.surface_alt
        } else {
            theme.overlay_bg
        };
        let marker = if is_selected { "▸ " } else { "  " };
        let matched = picker::match_indices(&label, &picker_state.query);
        let max_label = list_inner_w.saturating_sub(5);
        let mut spans = vec![
            Span::styled(
                marker,
                Style::default()
                    .fg(theme.accent)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{badge} "),
                Style::default()
                    .fg(badge_color)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD),
            ),
        ];
        let mut drawn = 5usize;
        for (ci, ch) in label.chars().take(max_label).enumerate() {
            let is_match = matched.contains(&ci);
            let style = if is_match {
                Style::default()
                    .fg(theme.warning)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD)
            } else if is_selected {
                Style::default()
                    .fg(theme.fg)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.muted).bg(row_bg)
            };
            spans.push(Span::styled(ch.to_string(), style));
            drawn += 1;
        }
        let pad = list_inner_w.saturating_sub(drawn);
        if pad > 0 {
            spans.push(Span::styled(" ".repeat(pad), Style::default().bg(row_bg)));
        }
        list_lines.push(Line::from(spans));
    }
    if results.is_empty() {
        list_lines.push(Line::from(Span::styled(
            "  No matching files",
            Style::default().fg(theme.muted),
        )));
    }
    let list_block = Paragraph::new(list_lines).block(
        Block::default()
            .title(" Files ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.overlay_bg)),
    );
    frame.render_widget(list_block, cols[0]);

    // Right: live file preview
    let preview_height = cols[1].height.saturating_sub(2) as usize;
    let preview_width = cols[1].width.saturating_sub(6) as usize;
    let (preview_title, preview_lines) = if let Some(rel) = results.get(picker_state.selected) {
        let abs = picker_state.resolve(rel);
        let lines = picker::file_preview(&abs, preview_height);
        let syntax = crate::syntax::styles(&abs, &lines);
        let rendered: Vec<Line<'_>> = lines
            .iter()
            .enumerate()
            .map(|(r, line)| {
                let mut spans = vec![Span::styled(
                    format!("{:>3} ", r + 1),
                    Style::default().fg(theme.muted).bg(theme.bg),
                )];
                if let Some(styles) = syntax.as_ref().and_then(|s| s.get(r)) {
                    for (c, ch) in line.chars().take(preview_width).enumerate() {
                        let st = styles
                            .get(c)
                            .copied()
                            .unwrap_or(Style::default().fg(theme.fg))
                            .bg(theme.bg);
                        spans.push(Span::styled(ch.to_string(), st));
                    }
                } else {
                    let truncated: String = line.chars().take(preview_width).collect();
                    spans.push(Span::styled(
                        truncated,
                        Style::default().fg(theme.fg).bg(theme.bg),
                    ));
                }
                Line::from(spans)
            })
            .collect();
        (format!(" Preview: {} ", rel.display()), rendered)
    } else {
        (
            " Preview ".to_owned(),
            vec![Line::from(Span::styled(
                " No file selected",
                Style::default().fg(theme.muted),
            ))],
        )
    };
    let preview_block = Paragraph::new(preview_lines).block(
        Block::default()
            .title(preview_title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.bg)),
    );
    frame.render_widget(preview_block, cols[1]);

    let cursor = Position::new(
        rows[0]
            .x
            .saturating_add(4)
            .saturating_add(picker_state.query.chars().count() as u16),
        rows[0].y.saturating_add(1),
    );
    if rows[0].contains(cursor) {
        frame.set_cursor_position(cursor);
    }
}

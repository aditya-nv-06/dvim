use crate::buffer::Buffer;
use crate::picker;
use crate::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;
use std::fs;
use std::path::Path;

pub(super) fn draw_browser(
    frame: &mut Frame<'_>,
    buf: &Buffer,
    selected: usize,
    scroll_top: &mut usize,
    area: Rect,
    theme: &Theme,
) {
    if area.height < 4 || area.width < 12 {
        return;
    }

    let dir_path = buf
        .browser_dir
        .as_deref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| ".".to_owned());

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // directory header bar
            Constraint::Min(2),    // entries + preview
        ])
        .split(area);

    let dir_count = buf.browser_entries.iter().filter(|p| p.is_dir()).count();
    let file_count = buf.browser_entries.len().saturating_sub(dir_count);

    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                " DIR ",
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.info)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {dir_path}"),
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  ({dir_count} dirs, {file_count} files)"),
                Style::default().fg(theme.muted),
            ),
        ]),
        Line::from(Span::styled(
            "─".repeat(sections[0].width as usize),
            Style::default().fg(theme.border),
        )),
    ])
    .style(Style::default().bg(theme.bg));
    frame.render_widget(header, sections[0]);

    let (list_area, preview_area) = if sections[1].width >= 52 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
            .split(sections[1]);
        (cols[0], Some(cols[1]))
    } else {
        (sections[1], None)
    };

    let list_inner_h = list_area.height.saturating_sub(2) as usize;
    let list_inner_w = list_area.width.saturating_sub(2) as usize;
    if selected < *scroll_top {
        *scroll_top = selected;
    }
    if list_inner_h > 0 && selected >= *scroll_top + list_inner_h {
        *scroll_top = selected.saturating_sub(list_inner_h.saturating_sub(1));
    }

    let mut list_lines = Vec::new();
    for (idx, entry_path) in buf
        .browser_entries
        .iter()
        .enumerate()
        .skip(*scroll_top)
        .take(list_inner_h)
    {
        let is_selected = idx == selected;
        let row_bg = if is_selected {
            theme.surface_alt
        } else {
            theme.bg
        };
        let label = buf
            .lines
            .get(idx)
            .cloned()
            .unwrap_or_else(|| entry_path.display().to_string());
        let is_parent = label == "../";
        let is_dir = entry_path.is_dir();

        let (badge, badge_color, name_color) = if is_parent {
            ("↑ ".to_owned(), theme.warning, theme.warning)
        } else if is_dir {
            ("▸ ".to_owned(), theme.accent, theme.info)
        } else {
            let (b, c) = picker::file_badge(entry_path);
            (format!("{b} "), c, theme.fg)
        };

        let size_str = if is_dir {
            if is_parent {
                "parent".to_owned()
            } else {
                "dir".to_owned()
            }
        } else {
            format_size(entry_path)
        };

        let marker = if is_selected { "▸ " } else { "  " };
        let badge_w = badge.chars().count();
        let size_w = size_str.chars().count();
        let max_name = list_inner_w.saturating_sub(2 + badge_w + size_w + 2);
        let name_disp: String = label.chars().take(max_name).collect();
        let used = 2 + badge_w + name_disp.chars().count() + size_w + 1;
        let pad = " ".repeat(list_inner_w.saturating_sub(used));

        list_lines.push(Line::from(vec![
            Span::styled(
                marker,
                Style::default()
                    .fg(theme.accent)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                badge,
                Style::default()
                    .fg(badge_color)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                name_disp,
                Style::default()
                    .fg(if is_selected { theme.fg } else { name_color })
                    .bg(row_bg)
                    .add_modifier(if is_selected || is_dir {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(pad, Style::default().bg(row_bg)),
            Span::styled(
                format!("{size_str} "),
                Style::default().fg(theme.muted).bg(row_bg),
            ),
        ]));
    }

    let list_block = Paragraph::new(list_lines).block(
        Block::default()
            .title(" Entries · Enter open · h/BS up · q close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.bg).fg(theme.fg)),
    );
    frame.render_widget(list_block, list_area);

    if let Some(p_area) = preview_area {
        let preview_h = p_area.height.saturating_sub(2) as usize;
        let preview_w = p_area.width.saturating_sub(6) as usize;
        let (title, lines) = if let Some(selected_path) = buf.browser_entries.get(selected) {
            if selected_path.is_dir() {
                let mut entries: Vec<String> = fs::read_dir(selected_path)
                    .ok()
                    .into_iter()
                    .flatten()
                    .filter_map(Result::ok)
                    .map(|e| {
                        let p = e.path();
                        let name = e.file_name().to_string_lossy().into_owned();
                        if p.is_dir() {
                            format!("  ▸ {name}/")
                        } else {
                            format!("  · {name}")
                        }
                    })
                    .collect();
                entries.sort();
                let rendered: Vec<Line<'_>> = if entries.is_empty() {
                    vec![Line::from(Span::styled(
                        "  (empty directory)",
                        Style::default().fg(theme.muted),
                    ))]
                } else {
                    entries
                        .into_iter()
                        .take(preview_h)
                        .map(|line| {
                            let color = if line.trim_start().starts_with('▸') {
                                theme.info
                            } else {
                                theme.fg
                            };
                            Line::from(Span::styled(line, Style::default().fg(color)))
                        })
                        .collect()
                };
                (
                    format!(
                        " Folder: {} ",
                        selected_path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                    ),
                    rendered,
                )
            } else {
                let raw = picker::file_preview(selected_path, preview_h);
                let syntax = crate::syntax::styles(selected_path, &raw);
                let rendered: Vec<Line<'_>> = raw
                    .iter()
                    .enumerate()
                    .map(|(r, line)| {
                        let mut spans = vec![Span::styled(
                            format!("{:>3} ", r + 1),
                            Style::default().fg(theme.muted).bg(theme.bg),
                        )];
                        if let Some(styles) = syntax.as_ref().and_then(|s| s.get(r)) {
                            for (c, ch) in line.chars().take(preview_w).enumerate() {
                                let st = styles
                                    .get(c)
                                    .copied()
                                    .unwrap_or(Style::default().fg(theme.fg))
                                    .bg(theme.bg);
                                spans.push(Span::styled(ch.to_string(), st));
                            }
                        } else {
                            let clipped: String = line.chars().take(preview_w).collect();
                            spans.push(Span::styled(
                                clipped,
                                Style::default().fg(theme.fg).bg(theme.bg),
                            ));
                        }
                        Line::from(spans)
                    })
                    .collect();
                (
                    format!(
                        " Preview: {} ",
                        selected_path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                    ),
                    rendered,
                )
            }
        } else {
            (" Preview ".to_owned(), Vec::new())
        };

        let preview_block = Paragraph::new(lines).block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .style(Style::default().bg(theme.bg).fg(theme.fg)),
        );
        frame.render_widget(preview_block, p_area);
    }
}

fn format_size(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else {
        return "—".to_owned();
    };
    let bytes = meta.len();
    if bytes < 1024 {
        format!("{bytes}B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1}K", bytes as f64 / 1024.0)
    } else {
        format!("{:.1}M", bytes as f64 / (1024.0 * 1024.0))
    }
}

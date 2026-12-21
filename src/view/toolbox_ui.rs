use crate::buffer::Buffer;
use crate::theme::Theme;
use crate::toolbox::{self, ToolAvailability, ToolboxState};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub(super) fn draw_toolbox(
    frame: &mut Frame<'_>,
    state: &ToolboxState,
    buffers: &[Buffer],
    theme: &Theme,
) {
    let area = centered_rect(88, 84, frame.area());
    frame.render_widget(Clear, area);

    let outer = Block::default()
        .title(" DVIM TOOLBOX · Language Server Manager (Core · AI/ML · DevOps) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.border_active))
        .style(Style::default().bg(theme.overlay_bg).fg(theme.fg));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // summary header
            Constraint::Min(8),    // scrollable server table
            Constraint::Length(6), // selected details
            Constraint::Min(4),    // live install / action log
            Constraint::Length(1), // keybinding footer
        ])
        .split(inner);

    // 1. Summary header
    let ready = state.ready_count();
    let total = state.entries.len();
    let active_servers = buffers.iter().filter(|b| b.lsp.is_some()).count();
    let installing_badge = state.installing.map(|id| {
        let glyph = SPINNER[state.spinner_tick % SPINNER.len()];
        Span::styled(
            format!("   {glyph} installing {id}..."),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )
    });
    let mut header_spans = vec![
        Span::styled(
            format!(" {ready}/{total} ready "),
            Style::default()
                .fg(theme.accent_fg)
                .bg(if ready > 0 {
                    theme.success
                } else {
                    theme.warning
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format!("{active_servers} active buffer(s)"),
            Style::default().fg(theme.info),
        ),
    ];
    if let Some(badge) = installing_badge {
        header_spans.push(badge);
    }
    let header = Paragraph::new(vec![
        Line::from(header_spans),
        Line::from(Span::styled(
            "─".repeat(sections[0].width as usize),
            Style::default().fg(theme.border),
        )),
    ]);
    frame.render_widget(header, sections[0]);

    // 2. Server list (scrollable)
    let mut list_lines = vec![Line::from(vec![
        Span::styled(
            "  STATUS     ",
            Style::default()
                .fg(theme.muted)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "CATEGORY     ",
            Style::default()
                .fg(theme.muted)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "LANGUAGE                 ",
            Style::default()
                .fg(theme.muted)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "SERVER                       ",
            Style::default()
                .fg(theme.muted)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "BUFFERS",
            Style::default()
                .fg(theme.muted)
                .add_modifier(Modifier::BOLD),
        ),
    ])];

    let visible_rows = sections[1].height.saturating_sub(1) as usize;
    let first = state
        .selected
        .saturating_sub(visible_rows.saturating_sub(1))
        .min(state.entries.len().saturating_sub(visible_rows));

    for (idx, entry) in state
        .entries
        .iter()
        .enumerate()
        .skip(first)
        .take(visible_rows)
    {
        let is_selected = idx == state.selected;
        let is_installing = state.installing == Some(entry.info.id);
        let running_count = buffers
            .iter()
            .filter(|b| {
                b.lsp.is_some()
                    && b.path
                        .as_deref()
                        .is_some_and(|p| toolbox::matches_path(entry.info, p))
            })
            .count();

        let (badge, badge_color) = if is_installing {
            let glyph = SPINNER[state.spinner_tick % SPINNER.len()];
            (format!("{glyph} install  "), theme.accent)
        } else {
            match &entry.availability {
                ToolAvailability::Ready { .. } => ("● ready    ".to_owned(), theme.success),
                ToolAvailability::ProxyOnly { .. } => ("▲ proxy    ".to_owned(), theme.warning),
                ToolAvailability::NeedsCheck { .. } => ("? check    ".to_owned(), theme.info),
                ToolAvailability::Missing => ("○ missing  ".to_owned(), theme.error),
            }
        };

        let row_bg = if is_selected {
            theme.surface_alt
        } else {
            theme.overlay_bg
        };
        let row_fg = if is_selected { theme.fg } else { theme.muted };
        let marker = if is_selected { "▸ " } else { "  " };
        let buf_label = if running_count > 0 {
            format!("● {running_count} active")
        } else {
            "–".to_owned()
        };
        let buf_color = if running_count > 0 {
            theme.info
        } else {
            theme.muted
        };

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
                format!("{:<13}", entry.info.category),
                Style::default().fg(theme.hint).bg(row_bg),
            ),
            Span::styled(
                format!("{:<25}", entry.info.name),
                Style::default()
                    .fg(row_fg)
                    .bg(row_bg)
                    .add_modifier(if is_selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(
                format!("{:<29}", entry.info.executable),
                Style::default().fg(theme.fg).bg(row_bg),
            ),
            Span::styled(
                format!("{buf_label:<10}"),
                Style::default().fg(buf_color).bg(row_bg),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(list_lines), sections[1]);

    // 3. Selected tool details
    let detail_lines = if let Some(entry) = state.selected_entry() {
        let (status_text, path_text) = match &entry.availability {
            ToolAvailability::Ready { version, path } => (version.clone(), path.clone()),
            ToolAvailability::ProxyOnly { path, note } => (note.clone(), path.clone()),
            ToolAvailability::NeedsCheck { path } => {
                ("found on PATH; verify with r/s".to_owned(), path.clone())
            }
            ToolAvailability::Missing => ("not found on PATH".to_owned(), "—".to_owned()),
        };
        vec![
            Line::from(vec![
                Span::styled(" file types  ", Style::default().fg(theme.muted)),
                Span::styled(entry.info.ext_label, Style::default().fg(theme.warning)),
            ]),
            Line::from(vec![
                Span::styled(" binary path ", Style::default().fg(theme.muted)),
                Span::styled(path_text, Style::default().fg(theme.fg)),
            ]),
            Line::from(vec![
                Span::styled(" status      ", Style::default().fg(theme.muted)),
                Span::styled(status_text, Style::default().fg(theme.info)),
            ]),
            Line::from(vec![
                Span::styled(" install cmd ", Style::default().fg(theme.muted)),
                Span::styled(entry.info.install_label, Style::default().fg(theme.success)),
            ]),
        ]
    } else {
        vec![]
    };
    let detail_block = Paragraph::new(detail_lines).block(
        Block::default()
            .title(" Details ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(detail_block, sections[2]);

    // 4. Live output log
    let log_height = sections[3].height.saturating_sub(2) as usize;
    let log_lines: Vec<Line<'_>> = if state.log.is_empty() {
        vec![Line::from(Span::styled(
            " Press i/Enter to install the selected server, or r to restart active buffers.",
            Style::default().fg(theme.muted),
        ))]
    } else {
        let skip = state.log.len().saturating_sub(log_height);
        state
            .log
            .iter()
            .skip(skip)
            .map(|line| {
                let color = if line.starts_with('✓') {
                    theme.success
                } else if line.starts_with('✗') || line.starts_with("error") {
                    theme.error
                } else if line.starts_with('$') {
                    theme.accent
                } else {
                    theme.fg
                };
                Line::from(Span::styled(format!(" {line}"), Style::default().fg(color)))
            })
            .collect()
    };
    let log_block = Paragraph::new(log_lines).wrap(Wrap { trim: false }).block(
        Block::default()
            .title(" Output Log ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border)),
    );
    frame.render_widget(log_block, sections[3]);

    // 5. Keybinding footer
    let footer = Paragraph::new(
        " j/k select · i/Enter install · r restart · s start active · d stop · a rescan · q/Esc close ",
    )
    .style(
        Style::default()
            .fg(theme.accent_fg)
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD),
    );
    frame.render_widget(footer, sections[4]);
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

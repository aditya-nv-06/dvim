use crate::editor::Editor;
use crate::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

pub(super) fn draw_dashboard(frame: &mut Frame<'_>, editor: &Editor) {
    let theme = &editor.theme;
    let area = frame.area();
    frame.render_widget(
        Paragraph::new("").style(Style::default().bg(theme.bg).fg(theme.fg)),
        area,
    );

    // Center the dashboard on wide terminals while filling smaller ones cleanly.
    let container = centered_dashboard(area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4), // hero header
            Constraint::Min(10),   // two-column cards
            Constraint::Length(1), // live status / hint bar
        ])
        .split(container);

    let cwd = std::env::current_dir().unwrap_or_default();
    let project = cwd
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| cwd.display().to_string());
    let git_repo = crate::git::is_repo(&cwd);
    let branch_span = if let Some(branch) = crate::git::branch_name(&cwd) {
        Span::styled(
            format!(" ⎇ {branch} "),
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.success)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " no git ",
            Style::default().fg(theme.muted).bg(theme.surface_alt),
        )
    };

    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                "  DVIM  ",
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "  THE MODAL WORKBENCH  ",
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" v{} ", env!("CARGO_PKG_VERSION")),
                Style::default().fg(theme.muted),
            ),
            Span::raw(" "),
            Span::styled(
                format!(" {} ", theme.name),
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.mode_visual)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("project  ", Style::default().fg(theme.muted)),
            Span::styled(
                project,
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            branch_span,
            Span::styled(
                format!("  {}", cwd.display()),
                Style::default().fg(theme.muted),
            ),
        ]),
    ])
    .block(
        Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.bg)),
    );
    frame.render_widget(header, rows[0]);

    let compact = area.width < 94 || area.height < 20;
    let columns = if compact {
        vec![rows[1]]
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(54), Constraint::Percentage(46)])
            .split(rows[1])
            .to_vec()
    };

    let git_label = if git_repo {
        "Interactive Git UI (stage, diff, commit)"
    } else {
        "Git UI (initialize with `git init`)"
    };
    let git_color = if git_repo { theme.warning } else { theme.muted };

    let mut action_lines = vec![
        Line::from(""),
        dashboard_action("Ctrl-p", "Find file with live preview", theme.accent, theme),
        dashboard_action("x", "API request tester", theme.success, theme),
        dashboard_action("b", "Browse directory (two-pane)", theme.success, theme),
        dashboard_action("g", git_label, git_color, theme),
        dashboard_action(
            "t",
            "LSP Manager / Toolbox (AI & DevOps)",
            theme.mode_visual,
            theme,
        ),
        dashboard_action(
            "a",
            "AI chat · Codex · Copilot · Claude · OpenCode",
            theme.info,
            theme,
        ),
        dashboard_action("e", "Plugins (Dvim · Neovim · Emacs)", theme.hint, theme),
        dashboard_action(
            "T",
            "Switch color theme (live preview)",
            theme.warning,
            theme,
        ),
        dashboard_action("Enter", "Start a scratch buffer", theme.mode_normal, theme),
        dashboard_action("?", "Open keybindings & help", theme.info, theme),
        dashboard_action("q", "Quit Dvim", theme.error, theme),
    ];
    if compact {
        action_lines.truncate((rows[1].height.saturating_sub(2) as usize).min(6));
    } else {
        action_lines.insert(
            2,
            dashboard_action("Ctrl-b", "Toggle left file tree sidebar", theme.info, theme),
        );
    }
    let actions = Paragraph::new(action_lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(" Quick Actions ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border_active))
                .style(Style::default().bg(theme.surface).fg(theme.fg)),
        );
    frame.render_widget(actions, columns[0]);

    if !compact {
        let mut feature_lines = vec![
            Line::from(""),
            Line::from(Span::styled(
                " RECENT FILES · press 1–5 to reopen",
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            )),
        ];
        feature_lines.extend(crate::user_state::recent_paths().iter().enumerate().map(
            |(index, path)| {
                Line::from(Span::styled(
                    format!(
                        " {}  {}{}",
                        index + 1,
                        if path.is_dir() { "[project] " } else { "" },
                        path.display()
                    ),
                    Style::default().fg(theme.muted),
                ))
            },
        ));
        feature_lines.extend(vec![
            Line::from(Span::styled(
                " 01  Tabs, Panes & Buffers",
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "     gt/gT tabs · C-w s/v split · C-x b list",
                Style::default().fg(theme.muted),
            )),
            Line::from(""),
            Line::from(Span::styled(
                " 02  IntelliSense & Folding",
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "     Auto-complete · K hover · za/zM/zR folds",
                Style::default().fg(theme.muted),
            )),
            Line::from(""),
            Line::from(Span::styled(
                " 03  Editing & Search",
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "     Autopairs · gcc comment · :filter / :occur",
                Style::default().fg(theme.muted),
            )),
            Line::from(""),
            Line::from(Span::styled(
                " 04  Shell & Background Jobs",
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                "     :!<cmd> shell · :bg <server> · :jobs",
                Style::default().fg(theme.muted),
            )),
        ]);
        let features = Paragraph::new(feature_lines)
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .title(" Workbench ")
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(theme.border))
                    .style(Style::default().bg(theme.surface).fg(theme.fg)),
            );
        frame.render_widget(features, columns[1]);
    }

    // Show live feedback message on the dashboard (e.g. "Not a Git repository") or the hint bar.
    let footer_default = if compact {
        " a AI chat · A auth · 1–5 recent · r LSP health · Ctrl-p find · : cmd "
    } else {
        " a AI chat · A auth · 1–5 recent · r LSP health · K keymaps · p profiles · : cmd "
    };
    let is_notice = !editor.message.is_empty() && !editor.message.starts_with("NORMAL:");
    let (footer_text, footer_style) = if is_notice {
        (
            format!(" {} ", editor.message),
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.warning)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        (
            footer_default.to_owned(),
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )
    };
    frame.render_widget(Paragraph::new(footer_text).style(footer_style), rows[2]);
}

fn centered_dashboard(area: Rect) -> Rect {
    let max_w = area.width.min(116);
    let max_h = area.height.min(28);
    let x = area.x + area.width.saturating_sub(max_w) / 2;
    let y = area.y + area.height.saturating_sub(max_h) / 2;
    Rect::new(x, y, max_w, max_h)
}

fn dashboard_action<'a>(key: &'a str, label: &'a str, color: Color, theme: &Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!(" {key:<7} "),
            Style::default()
                .fg(theme.accent_fg)
                .bg(color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {label}"), Style::default().fg(theme.fg)),
    ])
}

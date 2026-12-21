use crate::theme::Theme;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

pub(super) fn draw_dashboard(frame: &mut Frame<'_>, theme: &Theme) {
    let area = frame.area();
    frame.render_widget(
        Paragraph::new("").style(Style::default().bg(theme.bg).fg(theme.fg)),
        area,
    );

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(8),
            Constraint::Length(1),
        ])
        .margin(1)
        .split(area);
    let cwd = std::env::current_dir().unwrap_or_default();
    let project = cwd.file_name().unwrap_or_default().to_string_lossy();
    let git_repo = crate::git::is_repo(&cwd);
    let branch_span = if let Some(branch) = crate::git::branch_name(&cwd) {
        Span::styled(
            format!("  ⎇ {branch}"),
            Style::default()
                .fg(theme.success)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled("  (no git)", Style::default().fg(theme.muted))
    };

    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                " DVIM ",
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "  THE MODAL WORKBENCH  ",
                Style::default()
                    .fg(theme.muted)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" theme: {} ", theme.name),
                Style::default().fg(theme.mode_visual),
            ),
        ]),
        Line::from(vec![
            Span::styled("project  ", Style::default().fg(theme.muted)),
            Span::styled(
                project.to_string(),
                Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
            ),
            branch_span,
            Span::styled(
                format!("   {}", cwd.display()),
                Style::default().fg(theme.muted),
            ),
        ]),
    ]);
    frame.render_widget(header, rows[0]);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(56), Constraint::Percentage(44)])
        .split(rows[1]);
    let git_label = if git_repo {
        "Review Git changes"
    } else {
        "Git status (requires git init)"
    };
    let git_color = if git_repo { theme.warning } else { theme.muted };
    let actions = Paragraph::new(vec![
        Line::from(Span::styled(
            "QUICK ACTIONS",
            Style::default()
                .fg(theme.muted)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        dashboard_action(
            "Ctrl-p",
            "Find a file (with live preview)",
            theme.accent,
            theme,
        ),
        dashboard_action("b", "Browse project directory", theme.success, theme),
        dashboard_action("g", git_label, git_color, theme),
        dashboard_action(
            "t",
            "LSP Manager / Toolbox (Core · AI · DevOps)",
            theme.mode_visual,
            theme,
        ),
        dashboard_action("e", "Manage third-party extensions", theme.info, theme),
        dashboard_action("Enter", "Start a scratch buffer", theme.mode_normal, theme),
        dashboard_action("q", "Quit Dvim", theme.error, theme),
        Line::from(""),
        Line::from(Span::styled(
            "  :themes to switch colorscheme · :h for all shortcuts",
            Style::default().fg(theme.muted),
        )),
    ])
    .block(
        Block::default()
            .title(" Start here ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.surface).fg(theme.fg)),
    );
    frame.render_widget(actions, columns[0]);

    let features = Paragraph::new(vec![
        Line::from(Span::styled(
            "WORKBENCH HIGHLIGHTS",
            Style::default()
                .fg(theme.muted)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "01  Tabs, panes & buffers",
            Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "    gt/gT tabs · C-w s/v split · C-x b buffers",
            Style::default().fg(theme.muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "02  IntelliSense & Folding",
            Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "    C-Space complete · K hover · za/zM/zR folds",
            Style::default().fg(theme.muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "03  AI & DevOps LSPs",
            Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "    Python/Ruff/Mojo/CUDA · Terraform/Docker/YAML",
            Style::default().fg(theme.muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "04  Themes & Tree-sitter",
            Style::default().fg(theme.fg).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "    catppuccin · tokyo-night · gruvbox · dracula · nord",
            Style::default().fg(theme.muted),
        )),
    ])
    .block(
        Block::default()
            .title(" Dvim ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border))
            .style(Style::default().bg(theme.surface).fg(theme.fg)),
    );
    frame.render_widget(features, columns[1]);

    frame.render_widget(
        Paragraph::new(
            " ? help · Ctrl-p find · b browse · g git · t lsp toolbox · :themes · e extensions ",
        )
        .style(
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        rows[2],
    );
}

fn dashboard_action<'a>(key: &'a str, label: &'a str, color: Color, theme: &Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!(" {key:<8} "),
            Style::default()
                .fg(theme.accent_fg)
                .bg(color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {label}"), Style::default().fg(theme.fg)),
    ])
}

mod browser_ui;
mod dashboard;
pub(crate) mod git_ui;
pub(crate) mod markdown;
mod overlays;
mod pane;
mod picker_ui;
mod toolbox_ui;
mod tree_ui;

use crate::editor::{Editor, Mode, Overlay};
use ratatui::layout::{Constraint, Direction, Layout, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub(crate) fn draw(frame: &mut Frame<'_>, editor: &mut Editor) {
    let theme = editor.theme;
    if editor.dashboard {
        dashboard::draw_dashboard(frame, editor);
        if let Some(Overlay::Help) = &editor.overlay {
            overlays::draw_help(frame, &theme);
        }
        return;
    }

    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // tab / buffer bar
            Constraint::Min(2),    // panes area
            Constraint::Length(1), // command / message bar
        ])
        .split(area);

    draw_tab_bar(frame, chunks[0], editor);

    let pane_area = if editor.file_tree.is_some() && chunks[1].width > 32 {
        let split = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(26), Constraint::Min(10)])
            .split(chunks[1]);
        let tree_focused = editor.tree_focused;
        if let Some(tree) = editor.file_tree.as_mut() {
            tree_ui::draw_tree(frame, tree, split[0], tree_focused, &theme);
        }
        split[1]
    } else {
        chunks[1]
    };
    editor.last_pane_area = pane_area;
    let active_win_id = editor.active_window_id();
    let (panes, dividers) = editor.active_tab_ref().layout.compute_rects(pane_area);

    for divider in dividers {
        let lines: Vec<Line<'_>> = (0..divider.height)
            .map(|_| {
                Line::from(Span::styled(
                    "│",
                    Style::default().fg(theme.border).bg(theme.bg),
                ))
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), divider);
    }

    let mut active_cursor: Option<Position> = None;
    for (win_id, rect) in panes {
        let is_active = win_id == active_win_id;
        if let Some(cursor) = pane::draw_pane(frame, editor, win_id, rect, is_active) {
            if is_active {
                active_cursor = Some(cursor);
            }
        }
    }

    // Command line / status message
    let cmd_line = if editor.mode == Mode::Command {
        Line::from(vec![
            Span::styled(
                format!(" {} ", editor.command_prefix.trim()),
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.mode_command)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {}", editor.command),
                Style::default().fg(theme.fg).bg(theme.surface),
            ),
        ])
    } else {
        let right_hint = if editor.jobs.running_count() > 0 {
            format!(" :jobs ({} running) ", editor.jobs.running_count())
        } else {
            " :!<cmd> shell · :bg <cmd> server · :h help ".to_owned()
        };
        let msg = format!(" {}", editor.message);
        let used = msg.chars().count() + right_hint.chars().count();
        let pad = " ".repeat((chunks[2].width as usize).saturating_sub(used));
        Line::from(vec![
            Span::styled(msg, Style::default().fg(theme.fg).bg(theme.bg)),
            Span::styled(pad, Style::default().bg(theme.bg)),
            Span::styled(right_hint, Style::default().fg(theme.muted).bg(theme.bg)),
        ])
    };
    frame.render_widget(
        Paragraph::new(cmd_line).style(Style::default().bg(if editor.mode == Mode::Command {
            theme.surface
        } else {
            theme.bg
        })),
        chunks[2],
    );

    // Position terminal cursor in active pane (unless an overlay claims it).
    let mut overlay_cursor = false;
    if let Some(overlay) = &editor.overlay {
        match overlay {
            Overlay::Picker(picker) => {
                picker_ui::draw_picker(frame, picker, &theme);
                overlay_cursor = true;
            }
            Overlay::Completion(menu) => {
                let anchor =
                    active_cursor.unwrap_or_else(|| Position::new(pane_area.x, pane_area.y));
                overlays::draw_completion(frame, menu, anchor, pane_area, &theme);
            }
            Overlay::Hover {
                title,
                lines,
                scroll,
            } => overlays::draw_scrollable_text(frame, title, lines, *scroll, theme.accent, &theme),
            Overlay::Signature { lines, scroll } => overlays::draw_scrollable_text(
                frame,
                "Signature Help",
                lines,
                *scroll,
                theme.mode_visual,
                &theme,
            ),
            Overlay::Diagnostics { selected } => {
                overlays::draw_diagnostics(
                    frame,
                    &editor.active_buf().diagnostics,
                    *selected,
                    &theme,
                );
            }
            Overlay::Locations {
                title,
                items,
                selected,
            } => overlays::draw_locations(frame, title, items, *selected, &theme),
            Overlay::Actions { items, selected } => {
                overlays::draw_actions(frame, items, *selected, &theme);
            }
            Overlay::Buffers { selected } => {
                overlays::draw_buffers(
                    frame,
                    &editor.buffers,
                    editor.active_buffer_id(),
                    *selected,
                    &theme,
                );
            }
            Overlay::Themes { selected, .. } => {
                overlays::draw_themes(frame, *selected, &theme);
            }
            Overlay::Jobs { selected } => {
                overlays::draw_jobs(frame, &editor.jobs, *selected, &theme);
            }
            Overlay::Git(state) => {
                git_ui::draw_git(frame, state, &theme);
            }
            Overlay::Extensions { plugins, selected } => {
                overlays::draw_extensions(frame, plugins, *selected, &theme);
            }
            Overlay::Toolbox => {
                toolbox_ui::draw_toolbox(frame, &editor.toolbox, &editor.buffers, &theme);
            }
            Overlay::LspHealth => {
                overlays::draw_lsp_health(
                    frame,
                    &editor.buffers,
                    editor.active_buffer_id(),
                    &theme,
                );
            }
            Overlay::Keymaps => overlays::draw_keymaps(frame, &editor.custom_keymaps, &theme),
            Overlay::AiChat => overlays::draw_ai_chat(frame, &editor.ai_chat, &theme),
            Overlay::AiAuth { selected } => {
                overlays::draw_ai_auth(frame, *selected, &editor.ai_chat.status, &theme)
            }
            Overlay::ApiTester => overlays::draw_api_tester(frame, &editor.api_tester, &theme),
            Overlay::Help => overlays::draw_help(frame, &theme),
        }
    }

    if !overlay_cursor {
        if editor.mode == Mode::Command {
            let prefix_len = editor.command_prefix.trim().chars().count() + 3;
            let cmd_x = chunks[2]
                .x
                .saturating_add(prefix_len as u16)
                .saturating_add(editor.command.chars().count() as u16);
            if chunks[2].contains(Position::new(cmd_x, chunks[2].y)) {
                frame.set_cursor_position(Position::new(cmd_x, chunks[2].y));
            }
        } else if let Some(cursor) = active_cursor {
            frame.set_cursor_position(cursor);
        }
    }
}

fn draw_tab_bar(frame: &mut Frame<'_>, area: Rect, editor: &Editor) {
    let theme = editor.theme;
    let active_buf_id = editor.active_buffer_id();

    let mut badges = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(branch) = crate::git::branch_name(&cwd) {
            badges.push(format!(" ⎇ {branch} "));
        }
    }
    badges.push(format!(" {} ", theme.name));
    let pane_count = editor.active_tab_ref().windows.len();
    if pane_count > 1 && editor.tabs.len() > 1 {
        badges.push(format!(
            " {}/{}T·{}P ",
            editor.active_tab + 1,
            editor.tabs.len(),
            pane_count
        ));
    } else if pane_count > 1 {
        badges.push(format!(" {pane_count}P "));
    } else if editor.tabs.len() > 1 {
        badges.push(format!(
            " T{}/{} ",
            editor.active_tab + 1,
            editor.tabs.len()
        ));
    }
    let right_text = badges.join("");
    let right_w = right_text.chars().count();
    let max_left_w = (area.width as usize).saturating_sub(right_w);

    let mut spans = vec![Span::styled(
        " DVIM ",
        Style::default()
            .fg(theme.accent_fg)
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD),
    )];
    let mut used = 6usize;

    if editor.tabs.len() > 1 {
        for (idx, tab) in editor.tabs.iter().enumerate() {
            let is_active = idx == editor.active_tab;
            let buf_name = editor
                .buffer(tab.active_win().buffer_id)
                .map(|b| b.display_name())
                .unwrap_or_else(|| "?".to_owned());
            let label = format!(" T{}:{buf_name} ", idx + 1);
            let len = label.chars().count();
            if used + len > max_left_w {
                break;
            }
            let style = if is_active {
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.warning)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.warning).bg(theme.surface_alt)
            };
            spans.push(Span::styled(label, style));
            used += len;
        }
        if used + 3 <= max_left_w {
            spans.push(Span::styled(
                " │ ",
                Style::default().fg(theme.border).bg(theme.surface),
            ));
            used += 3;
        }
    }

    for buf in &editor.buffers {
        let is_active = buf.id == active_buf_id;
        let label = format!(" {}:{} ", buf.id, buf.display_name());
        let len = label.chars().count() + 1;
        if used + len > max_left_w {
            if used + 2 <= max_left_w {
                spans.push(Span::styled(
                    "… ",
                    Style::default().fg(theme.muted).bg(theme.surface),
                ));
                used += 2;
            }
            break;
        }
        let style = if is_active {
            Style::default()
                .fg(theme.fg)
                .bg(theme.surface_alt)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted).bg(theme.surface)
        };
        spans.push(Span::styled(label, style));
        spans.push(Span::styled(
            "│",
            Style::default().fg(theme.border).bg(theme.surface),
        ));
        used += len;
    }

    let pad = (area.width as usize).saturating_sub(used + right_w);
    if pad > 0 {
        spans.push(Span::styled(
            " ".repeat(pad),
            Style::default().bg(theme.surface),
        ));
    }
    spans.push(Span::styled(
        right_text,
        Style::default()
            .fg(theme.accent)
            .bg(theme.surface)
            .add_modifier(Modifier::BOLD),
    ));

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(theme.surface)),
        area,
    );
}

use super::markdown;
use crate::buffer::{DiagnosticItem, InlayHintItem};
use crate::editor::{Editor, Mode};
use crate::layout::WindowId;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::collections::HashMap;

pub(super) fn draw_pane(
    frame: &mut Frame<'_>,
    editor: &mut Editor,
    win_id: WindowId,
    area: Rect,
    is_active: bool,
) -> Option<Position> {
    if area.height < 2 || area.width < 4 {
        return None;
    }
    let theme = editor.theme;
    let body = Rect::new(area.x, area.y, area.width, area.height - 1);
    let status_area = Rect::new(area.x, area.y + area.height - 1, area.width, 1);

    let buf_id = editor.window(win_id).buffer_id;
    let show_numbers = editor.show_numbers;
    let selection = if is_active { editor.selection() } else { None };
    let search_term = if is_active && !editor.search_term.is_empty() {
        Some(editor.search_term.clone())
    } else {
        None
    };
    let mode = editor.mode;

    let (line_count, is_browser, number_width) = {
        let buf = editor.buffer(buf_id)?;
        let count = buf.lines.len();
        let num_w = if show_numbers {
            count.to_string().len() + 1
        } else {
            0
        };
        (count, buf.is_browser(), num_w)
    };
    let sign_width: usize = if editor
        .buffer(buf_id)
        .is_some_and(|b| !b.diagnostics.is_empty())
    {
        2
    } else {
        0
    };
    let gutter_width = sign_width + number_width;
    let content_width = body.width.saturating_sub(gutter_width as u16) as usize;
    let content_height = body.height as usize;

    // Update scroll offsets on this pane.
    let (win_row, win_col, win_top, win_left, folds) = {
        let win = editor.window_mut(win_id);
        if win.row < win.top {
            win.top = win.row;
        }
        if content_height > 0 && win.row >= win.top + content_height {
            // Count visible rows between win.top and win.row
            let mut visible_rows_between = 0usize;
            for r in win.top..=win.row {
                if !win.is_line_hidden(r) {
                    visible_rows_between += 1;
                }
            }
            if visible_rows_between > content_height {
                let mut need = content_height;
                let mut new_top = win.row;
                while new_top > 0 && need > 1 {
                    new_top -= 1;
                    if !win.is_line_hidden(new_top) {
                        need -= 1;
                    }
                }
                win.top = new_top;
            }
        }
        if win.col < win.left {
            win.left = win.col;
        }
        if content_width > 0 && win.col >= win.left + content_width {
            win.left = win.col - content_width + 1;
        }
        (win.row, win.col, win.top, win.left, win.folds.clone())
    };

    // Browser buffer gets a dedicated two-pane UI with icons, sizes, and live preview.
    if is_browser {
        let mut scroll_top = win_top;
        if let Some(buf) = editor.buffer(buf_id) {
            super::browser_ui::draw_browser(frame, buf, win_row, &mut scroll_top, body, &theme);
        }
        editor.window_mut(win_id).top = scroll_top;

        let (title, entry_count) = editor
            .buffer(buf_id)
            .map(|b| (b.title.as_str(), b.browser_entries.len()))
            .unwrap_or(("dir", 0));
        let mode_label = "BROWSER";
        let status_bg = if is_active {
            theme.surface_alt
        } else {
            theme.surface
        };
        let status_fg = if is_active { theme.fg } else { theme.muted };
        let pill = format!(" {mode_label} ");
        let info = format!(" {title}  {}/{entry_count} entries ", win_row + 1);
        let pad = " ".repeat(
            (status_area.width as usize)
                .saturating_sub(pill.chars().count() + info.chars().count()),
        );
        let status_line = Line::from(vec![
            Span::styled(
                pill,
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.info)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(info, Style::default().fg(status_fg).bg(status_bg)),
            Span::styled(pad, Style::default().bg(status_bg)),
        ]);
        frame.render_widget(Paragraph::new(status_line), status_area);
        return None;
    }

    // Collect visible row indices starting from win_top (skipping folded lines).
    let mut visible_row_indices = Vec::with_capacity(content_height);
    let mut r = win_top;
    while r < line_count && visible_row_indices.len() < content_height {
        let hidden = folds.iter().any(|&(s, e)| r > s && r <= e);
        if !hidden {
            visible_row_indices.push(r);
        }
        r += 1;
    }

    let buf = editor.buffer(buf_id)?;
    let markdown = buf
        .path
        .as_ref()
        .and_then(|path| path.extension())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        });
    let syntax_styles = if !is_browser && !markdown {
        buf.path
            .as_ref()
            .and_then(|path| crate::syntax::styles(path, &buf.lines))
    } else {
        None
    };

    let mut semantic_by_row = HashMap::<usize, Vec<(usize, usize, &str)>>::new();
    for tok in &buf.semantic_tokens {
        semantic_by_row.entry(tok.row).or_default().push((
            tok.start_col,
            tok.end_col,
            &tok.token_type,
        ));
    }

    let mut diag_by_row = HashMap::<usize, Vec<&DiagnosticItem>>::new();
    for diag in &buf.diagnostics {
        for dr in diag.row..=diag.end_row {
            diag_by_row.entry(dr).or_default().push(diag);
        }
    }

    let mut hints_by_row = HashMap::<usize, Vec<&InlayHintItem>>::new();
    if buf.show_inlay_hints {
        for hint in &buf.inlay_hints {
            hints_by_row.entry(hint.row).or_default().push(hint);
        }
    }

    let mut in_code = markdown
        && buf.lines[..win_top.min(buf.lines.len())]
            .iter()
            .filter(|line| line.trim_start().starts_with("```"))
            .count()
            % 2
            == 1;

    let mut cursor_screen_y: Option<u16> = None;
    let mut visible_lines: Vec<Line<'_>> = Vec::with_capacity(visible_row_indices.len());

    for (screen_idx, row_idx) in visible_row_indices.iter().copied().enumerate() {
        if row_idx == win_row {
            cursor_screen_y = Some(body.y.saturating_add(screen_idx as u16));
        }
        let content = &buf.lines[row_idx];
        let fold_range = folds.iter().copied().find(|&(s, _)| s == row_idx);

        let mut spans = Vec::new();
        let row_diags = diag_by_row.get(&row_idx);

        if sign_width > 0 {
            let worst = row_diags.and_then(|ds| ds.iter().map(|d| d.severity).min());
            let (glyph, color) = match worst {
                Some(1) => ("E ", theme.error),
                Some(2) => ("W ", theme.warning),
                Some(3) => ("I ", theme.info),
                Some(_) => ("H ", theme.hint),
                None => ("  ", theme.fg),
            };
            spans.push(Span::styled(
                glyph,
                Style::default()
                    .fg(color)
                    .bg(theme.bg)
                    .add_modifier(Modifier::BOLD),
            ));
        }

        if show_numbers {
            let num_style = if is_active && row_idx == win_row {
                Style::default()
                    .fg(theme.warning)
                    .bg(theme.bg)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.muted).bg(theme.bg)
            };
            spans.push(Span::styled(
                format!("{:>width$} ", row_idx + 1, width = number_width - 1),
                num_style,
            ));
        }

        // Crease.nvim-style folded line rendering.
        if let Some((start, end)) = fold_range {
            let folded_count = end.saturating_sub(start);
            let pct = (folded_count * 100) / line_count.max(1);
            let preview_raw = content.trim();
            let badge = format!(" ··· {folded_count} lines ({pct}%) ··· ");
            let avail_preview = content_width.saturating_sub(badge.chars().count() + 4);
            let preview: String = preview_raw.chars().take(avail_preview).collect();
            let fill_len =
                content_width.saturating_sub(2 + preview.chars().count() + badge.chars().count());
            let fill = "─".repeat(fill_len);
            spans.push(Span::styled(
                "▸ ",
                Style::default()
                    .fg(theme.fold_accent)
                    .bg(theme.fold_bg)
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                preview,
                Style::default()
                    .fg(theme.fold_fg)
                    .bg(theme.fold_bg)
                    .add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                fill,
                Style::default().fg(theme.border).bg(theme.fold_bg),
            ));
            spans.push(Span::styled(
                badge,
                Style::default()
                    .fg(theme.fold_accent)
                    .bg(theme.fold_bg)
                    .add_modifier(Modifier::ITALIC),
            ));
            visible_lines.push(Line::from(spans));
            continue;
        }

        let is_diff_buf = buf.title == "[git diff]";
        let line_code_fence = markdown && content.trim_start().starts_with("```");
        let base_style = if is_diff_buf {
            super::git_ui::diff_line_style(content, &theme)
        } else if markdown {
            markdown::markdown_style(content, in_code || line_code_fence, &theme)
        } else {
            Style::default().fg(theme.fg).bg(theme.bg)
        };
        let inline_styles = if is_diff_buf {
            vec![base_style; content.chars().count()]
        } else if markdown {
            markdown::markdown_inline_styles(
                content,
                base_style,
                in_code || line_code_fence,
                &theme,
            )
        } else if let Some(styles) = &syntax_styles {
            styles
                .get(row_idx)
                .cloned()
                .unwrap_or_else(|| vec![base_style; content.chars().count()])
        } else {
            vec![base_style; content.chars().count()]
        };

        let row_hints = hints_by_row.get(&row_idx);
        let search_hits = search_term
            .as_deref()
            .map(|term| find_char_ranges(content, term))
            .unwrap_or_default();
        let hex_colors = extract_hex_colors(content);
        let conflict_bg = if content.starts_with("<<<<<<<") {
            Some(theme.info)
        } else if content.starts_with("=======") {
            Some(theme.warning)
        } else if content.starts_with(">>>>>>>") {
            Some(theme.mode_visual)
        } else {
            None
        };
        let mut rendered_cols = 0usize;
        for (col_idx, ch) in content
            .chars()
            .enumerate()
            .skip(win_left)
            .take(content_width)
        {
            if rendered_cols >= content_width {
                break;
            }
            if let Some(hints) = row_hints {
                for hint in hints.iter().filter(|h| h.col == col_idx) {
                    let remaining = content_width.saturating_sub(rendered_cols);
                    if remaining > 0 {
                        let text: String = hint.label.chars().take(remaining).collect();
                        rendered_cols += text.chars().count();
                        spans.push(Span::styled(
                            text,
                            Style::default()
                                .fg(theme.muted)
                                .bg(theme.bg)
                                .add_modifier(Modifier::ITALIC),
                        ));
                    }
                }
            }
            if rendered_cols >= content_width {
                break;
            }
            let selected = if is_browser && row_idx == win_row {
                true
            } else {
                selection
                    .map(|((sr, sc), (er, ec))| {
                        (row_idx > sr || (row_idx == sr && col_idx >= sc))
                            && (row_idx < er || (row_idx == er && col_idx <= ec))
                    })
                    .unwrap_or(false)
            };
            let semantic = semantic_by_row.get(&row_idx).and_then(|tokens| {
                tokens
                    .iter()
                    .find(|(s, e, _)| col_idx >= *s && col_idx < *e)
                    .map(|(_, _, name)| semantic_style(name))
            });
            let is_search_hit = search_hits
                .iter()
                .any(|&(s, e)| col_idx >= s && col_idx < e);
            let mut style = if selected {
                Style::default()
                    .fg(theme.selection_fg)
                    .bg(theme.selection_bg)
            } else if is_search_hit {
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.warning)
                    .add_modifier(Modifier::BOLD)
            } else if let Some(cbg) = conflict_bg {
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(cbg)
                    .add_modifier(Modifier::BOLD)
            } else if let Some((r, g, b)) = hex_colors
                .iter()
                .find(|&&(s, e, _)| col_idx >= s && col_idx < e)
                .map(|&(_, _, rgb)| rgb)
            {
                let luma = (u16::from(r) * 299 + u16::from(g) * 587 + u16::from(b) * 114) / 1000;
                let fg = if luma > 140 {
                    Color::Black
                } else {
                    Color::White
                };
                Style::default().fg(fg).bg(Color::Rgb(r, g, b))
            } else if let Some(s) = semantic {
                s.bg(theme.bg)
            } else {
                inline_styles
                    .get(col_idx)
                    .copied()
                    .unwrap_or(base_style)
                    .bg(theme.bg)
            };
            if !selected {
                if let Some(diags) = row_diags {
                    if let Some(diag) = diags.iter().find(|d| {
                        let in_start = row_idx > d.row || col_idx >= d.col;
                        let in_end = row_idx < d.end_row || col_idx < d.end_col.max(d.col + 1);
                        in_start && in_end
                    }) {
                        let ucolor = match diag.severity {
                            1 => theme.error,
                            2 => theme.warning,
                            3 => theme.info,
                            _ => theme.hint,
                        };
                        let fg = match style.fg {
                            None | Some(Color::Reset) => ucolor,
                            Some(existing) => existing,
                        };
                        style = style.add_modifier(Modifier::UNDERLINED).fg(fg);
                    }
                }
            }
            spans.push(Span::styled(ch.to_string(), style));
            rendered_cols += 1;
        }
        if line_code_fence {
            in_code = !in_code;
        }
        visible_lines.push(Line::from(spans));
    }

    frame.render_widget(
        Paragraph::new(Text::from(visible_lines)).style(Style::default().bg(theme.bg)),
        body,
    );

    // Per-pane lualine-style status bar with left info & right-aligned telemetry/jobs.
    let (mode_label, mode_bg) = if is_browser {
        ("BROWSER", theme.info)
    } else if !is_active {
        ("PANE", theme.surface_alt)
    } else {
        match mode {
            Mode::Normal => ("NORMAL", theme.mode_normal),
            Mode::Insert => ("INSERT", theme.mode_insert),
            Mode::Visual => ("VISUAL", theme.mode_visual),
            Mode::Command => ("COMMAND", theme.mode_command),
        }
    };
    let status_bg = if is_active {
        theme.surface_alt
    } else {
        theme.surface
    };
    let status_fg = if is_active { theme.fg } else { theme.muted };
    let pill_fg = if is_active {
        theme.accent_fg
    } else {
        theme.muted
    };

    let pill = format!(" {mode_label} ");
    let mod_dot = if buf.dirty { " ●" } else { "" };
    let ro_part = if buf.readonly && !is_browser {
        " [RO]"
    } else {
        ""
    };
    let file_part = format!(" {}{}{ro_part}", buf.title, mod_dot);
    let lsp_part = buf
        .lsp_status_badge()
        .map(|s| format!("  │ {s}"))
        .unwrap_or_default();

    let pct_label = if line_count <= content_height || win_top == 0 && line_count <= 1 {
        "All".to_owned()
    } else if win_top == 0 {
        "Top".to_owned()
    } else if win_top + content_height >= line_count {
        "Bot".to_owned()
    } else {
        let pct = ((win_top + 1) * 100) / line_count.max(1);
        format!("{pct}%")
    };
    let fold_part = if !folds.is_empty() {
        format!("{}F │ ", folds.len())
    } else {
        String::new()
    };
    let job_badge = if is_active {
        editor
            .jobs
            .statusline_badge()
            .map(|(label, _)| format!(" {label} "))
    } else {
        None
    };
    let pos_part = format!(
        " {fold_part}Ln {}, Col {} │ {line_count}L │ {pct_label} ",
        win_row + 1,
        win_col + 1
    );

    let left_len = pill.chars().count() + file_part.chars().count() + lsp_part.chars().count();
    let job_len = job_badge.as_ref().map_or(0, |j| j.chars().count());
    let right_len = job_len + pos_part.chars().count();
    let pad = " ".repeat((status_area.width as usize).saturating_sub(left_len + right_len));

    let lsp_color = if buf.diagnostics.iter().any(|d| d.severity == 1) {
        theme.error
    } else if buf.diagnostics.iter().any(|d| d.severity == 2) {
        theme.warning
    } else if buf.lsp.as_ref().is_some_and(|l| l.is_ready()) {
        theme.success
    } else {
        status_fg
    };

    let mut status_spans = vec![
        Span::styled(
            pill,
            Style::default()
                .fg(pill_fg)
                .bg(mode_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            file_part,
            Style::default()
                .fg(if buf.dirty { theme.warning } else { status_fg })
                .bg(status_bg)
                .add_modifier(if is_active {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
        Span::styled(lsp_part, Style::default().fg(lsp_color).bg(status_bg)),
        Span::styled(pad, Style::default().bg(status_bg)),
    ];
    if let Some(job_text) = job_badge {
        status_spans.push(Span::styled(
            job_text,
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.info)
                .add_modifier(Modifier::BOLD),
        ));
    }
    status_spans.push(Span::styled(
        pos_part,
        Style::default().fg(status_fg).bg(status_bg),
    ));
    frame.render_widget(Paragraph::new(Line::from(status_spans)), status_area);

    if is_browser {
        return None;
    }
    let cursor_x = body
        .x
        .saturating_add(gutter_width as u16)
        .saturating_add(win_col.saturating_sub(win_left) as u16);
    let cursor_y = cursor_screen_y?;
    let pos = Position::new(cursor_x, cursor_y);
    body.contains(pos).then_some(pos)
}

fn semantic_style(name: &str) -> Style {
    let color = match name {
        "namespace" | "class" | "enum" | "interface" | "struct" | "type" | "typeParameter" => {
            Color::LightYellow
        }
        "parameter" | "variable" => Color::White,
        "property" | "enumMember" => Color::Cyan,
        "function" | "method" | "macro" => Color::LightBlue,
        "keyword" | "modifier" => Color::Magenta,
        "comment" => Color::DarkGray,
        "string" => Color::LightGreen,
        "number" => Color::LightMagenta,
        "operator" => Color::Gray,
        _ => Color::Reset,
    };
    Style::default().fg(color)
}

fn find_char_ranges(line: &str, term: &str) -> Vec<(usize, usize)> {
    if term.is_empty() {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let term_chars = term.chars().count();
    let mut from = 0;
    while let Some(offset) = line[from..].find(term) {
        let byte_start = from + offset;
        let char_start = line[..byte_start].chars().count();
        ranges.push((char_start, char_start + term_chars));
        from = byte_start + term.len();
        if from >= line.len() {
            break;
        }
    }
    ranges
}

fn extract_hex_colors(line: &str) -> Vec<(usize, usize, (u8, u8, u8))> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 6 < chars.len() {
        if chars[i] == '#' && chars[i + 1..i + 7].iter().all(|c| c.is_ascii_hexdigit()) {
            let not_longer = chars.get(i + 7).is_none_or(|c| !c.is_ascii_hexdigit());
            if not_longer {
                let hex: String = chars[i + 1..i + 7].iter().collect();
                if let (Ok(r), Ok(g), Ok(b)) = (
                    u8::from_str_radix(&hex[0..2], 16),
                    u8::from_str_radix(&hex[2..4], 16),
                    u8::from_str_radix(&hex[4..6], 16),
                ) {
                    out.push((i, i + 7, (r, g, b)));
                    i += 7;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

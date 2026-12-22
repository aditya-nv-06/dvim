use crate::buffer::{Buffer, BufferId, DiagnosticItem};
use crate::editor::CompletionMenu;
use crate::extensions::{has_binary, PluginInfo, PluginKind};
use crate::jobs::{JobManager, JobStatus};
use crate::lsp::protocol::{ActionItem, LocationItem};
use crate::theme::{Theme, THEMES};
use ratatui::layout::{Constraint, Direction, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

pub(super) fn draw_themes(frame: &mut Frame<'_>, selected: usize, theme: &Theme) {
    let area = centered_rect(66, 52, frame.area());
    frame.render_widget(Clear, area);
    let inner_w = area.width.saturating_sub(2) as usize;

    let lines: Vec<Line<'_>> = THEMES
        .iter()
        .enumerate()
        .map(|(idx, t)| {
            let is_selected = idx == selected;
            let row_bg = if is_selected {
                theme.surface_alt
            } else {
                theme.overlay_bg
            };
            let marker = if is_selected { "▸ " } else { "  " };
            let name_col = format!("{:<14}", t.name);
            let used = 2 + 7 + name_col.chars().count() + t.description.chars().count();
            let pad = " ".repeat(inner_w.saturating_sub(used));
            Line::from(vec![
                Span::styled(
                    marker,
                    Style::default()
                        .fg(theme.accent)
                        .bg(row_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("  ", Style::default().bg(t.accent)),
                Span::styled("  ", Style::default().bg(t.mode_insert)),
                Span::styled("  ", Style::default().bg(t.mode_visual)),
                Span::styled(" ", Style::default().bg(row_bg)),
                Span::styled(
                    name_col,
                    Style::default()
                        .fg(theme.fg)
                        .bg(row_bg)
                        .add_modifier(if is_selected {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                ),
                Span::styled(t.description, Style::default().fg(theme.muted).bg(row_bg)),
                Span::styled(pad, Style::default().bg(row_bg)),
            ])
        })
        .collect();

    let widget = Paragraph::new(lines).block(
        Block::default()
            .title(" Themes (live preview) · j/k move · Enter apply · Esc cancel ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(widget, area);
}

pub(super) fn draw_completion(
    frame: &mut Frame<'_>,
    menu: &CompletionMenu,
    anchor: Position,
    bounds: Rect,
    theme: &Theme,
) {
    let filtered = menu.filtered();
    if filtered.is_empty() || bounds.width < 12 || bounds.height < 4 {
        return;
    }
    let selected_doc = filtered
        .get(menu.selected)
        .map(|(_, item)| item.documentation.lines().next().unwrap_or("").to_owned())
        .unwrap_or_default();
    let has_doc = !selected_doc.is_empty();
    let list_rows = filtered.len().clamp(1, 10) as u16;
    let popup_h = (list_rows + 2 + u16::from(has_doc)).min(bounds.height);
    let popup_w = 58u16.min(bounds.width);

    let x = anchor
        .x
        .min(bounds.x + bounds.width.saturating_sub(popup_w));
    let space_below = (bounds.y + bounds.height).saturating_sub(anchor.y + 1);
    let y = if space_below >= popup_h {
        anchor.y + 1
    } else {
        anchor.y.saturating_sub(popup_h).max(bounds.y)
    };
    let area = Rect::new(x, y, popup_w, popup_h);

    let visible_items = list_rows as usize;
    let first = menu
        .selected
        .saturating_sub(visible_items.saturating_sub(1))
        .min(filtered.len().saturating_sub(visible_items));

    let mut lines = Vec::new();
    for (idx, (_, item)) in filtered.iter().enumerate().skip(first).take(visible_items) {
        let is_selected = idx == menu.selected;
        let row_style = if is_selected {
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.fg).bg(theme.surface)
        };
        let kind_style = if is_selected {
            row_style
        } else {
            Style::default().fg(theme.warning).bg(theme.surface)
        };
        let detail_style = if is_selected {
            row_style
        } else {
            Style::default().fg(theme.muted).bg(theme.surface)
        };
        let label = format!(" {:<22}", item.label.chars().take(22).collect::<String>());
        let max_detail = popup_w.saturating_sub(30) as usize;
        let detail = item.detail.chars().take(max_detail).collect::<String>();
        let used = 5 + label.chars().count() + detail.chars().count();
        let pad = " ".repeat((popup_w.saturating_sub(2) as usize).saturating_sub(used));
        lines.push(Line::from(vec![
            Span::styled(format!(" {} ", item.kind_label), kind_style),
            Span::styled(label, row_style),
            Span::styled(detail, detail_style),
            Span::styled(pad, row_style),
        ]));
    }
    if has_doc {
        let doc: String = selected_doc
            .chars()
            .take(popup_w.saturating_sub(4) as usize)
            .collect();
        lines.push(Line::from(Span::styled(
            format!(" {doc}"),
            Style::default()
                .fg(theme.info)
                .bg(theme.overlay_bg)
                .add_modifier(Modifier::ITALIC),
        )));
    }

    let widget = Paragraph::new(lines).block(
        Block::default()
            .title(" Completion · Tab/Enter accept · Esc close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(widget, area);
}

pub(super) fn draw_scrollable_text(
    frame: &mut Frame<'_>,
    title: &str,
    lines: &[String],
    scroll: usize,
    border_color: Color,
    theme: &Theme,
) {
    let area = centered_rect(80, 68, frame.area());
    let visible_h = area.height.saturating_sub(2) as usize;
    let body: Vec<Line<'_>> = lines
        .iter()
        .skip(scroll)
        .take(visible_h)
        .map(|line| {
            let color = if line.starts_with("```") {
                theme.muted
            } else if line.starts_with("▸ ") {
                theme.warning
            } else {
                theme.fg
            };
            Line::from(Span::styled(line.clone(), Style::default().fg(color)))
        })
        .collect();
    let widget = Paragraph::new(body).wrap(Wrap { trim: false }).block(
        Block::default()
            .title(format!(" {title} · j/k scroll · any key closes "))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border_color))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(widget, area);
}

pub(super) fn draw_diagnostics(
    frame: &mut Frame<'_>,
    diagnostics: &[DiagnosticItem],
    selected: usize,
    theme: &Theme,
) {
    let area = centered_rect(82, 72, frame.area());
    let inner_w = area.width.saturating_sub(2) as usize;
    let visible_count = area.height.saturating_sub(2) as usize;
    let lines = if diagnostics.is_empty() {
        vec![Line::from(Span::styled(
            " No diagnostics",
            Style::default().fg(theme.success),
        ))]
    } else {
        let first = selected
            .saturating_sub(visible_count.saturating_sub(1))
            .min(diagnostics.len().saturating_sub(visible_count));
        diagnostics
            .iter()
            .enumerate()
            .skip(first)
            .take(visible_count)
            .map(|(index, diagnostic)| {
                let style = if index == selected {
                    Style::default()
                        .fg(theme.accent_fg)
                        .bg(theme.warning)
                        .add_modifier(Modifier::BOLD)
                } else {
                    match diagnostic.severity {
                        1 => Style::default().fg(theme.error),
                        2 => Style::default().fg(theme.warning),
                        3 => Style::default().fg(theme.info),
                        _ => Style::default().fg(theme.muted),
                    }
                };
                Line::from(Span::styled(
                    pad_row(&format!(" {}", diagnostic.format_line()), inner_w),
                    style,
                ))
            })
            .collect()
    };
    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(" LSP Diagnostics · j/k move · Enter jump · Esc close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.warning))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_locations(
    frame: &mut Frame<'_>,
    title: &str,
    items: &[LocationItem],
    selected: usize,
    theme: &Theme,
) {
    let area = centered_rect(82, 72, frame.area());
    let inner_w = area.width.saturating_sub(2) as usize;
    let visible_count = area.height.saturating_sub(2) as usize;
    let first = selected
        .saturating_sub(visible_count.saturating_sub(1))
        .min(items.len().saturating_sub(visible_count));
    let lines: Vec<Line<'_>> = items
        .iter()
        .enumerate()
        .skip(first)
        .take(visible_count)
        .map(|(idx, item)| {
            let style = if idx == selected {
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.info)
            };
            Line::from(Span::styled(
                pad_row(&format!(" {}", item.label), inner_w),
                style,
            ))
        })
        .collect();
    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(format!(" {title} · j/k move · Enter jump · Esc close "))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_actions(
    frame: &mut Frame<'_>,
    items: &[ActionItem],
    selected: usize,
    theme: &Theme,
) {
    let area = centered_rect(76, 60, frame.area());
    let inner_w = area.width.saturating_sub(2) as usize;
    let visible_count = area.height.saturating_sub(2) as usize;
    let first = selected
        .saturating_sub(visible_count.saturating_sub(1))
        .min(items.len().saturating_sub(visible_count));
    let lines: Vec<Line<'_>> = items
        .iter()
        .enumerate()
        .skip(first)
        .take(visible_count)
        .map(|(idx, item)| {
            let style = if idx == selected {
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.success)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            };
            Line::from(Span::styled(
                pad_row(&format!(" {}  {}", idx + 1, item.title), inner_w),
                style,
            ))
        })
        .collect();
    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(" Code Actions · j/k move · Enter apply · Esc close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.success))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_buffers(
    frame: &mut Frame<'_>,
    buffers: &[Buffer],
    active_id: BufferId,
    selected: usize,
    theme: &Theme,
) {
    let area = centered_rect(76, 65, frame.area());
    let inner_w = area.width.saturating_sub(2) as usize;
    let visible_count = area.height.saturating_sub(2) as usize;
    let first = selected
        .saturating_sub(visible_count.saturating_sub(1))
        .min(buffers.len().saturating_sub(visible_count));
    let lines: Vec<Line<'_>> = buffers
        .iter()
        .enumerate()
        .skip(first)
        .take(visible_count)
        .map(|(idx, buf)| {
            let marker = if buf.id == active_id { "%" } else { " " };
            let lsp = buf
                .lsp_status_badge()
                .map(|s| format!(" [{s}]"))
                .unwrap_or_default();
            let path = buf
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| buf.title.clone());
            let label = format!(
                " {marker} {:>2}  {:<20}{lsp}  {path}",
                buf.id,
                buf.display_name()
            );
            let style = if idx == selected {
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            };
            Line::from(Span::styled(pad_row(&label, inner_w), style))
        })
        .collect();
    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(" Buffers · j/k move · Enter switch · d close · Esc cancel ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_jobs(frame: &mut Frame<'_>, jobs: &JobManager, selected: usize, theme: &Theme) {
    let area = centered_rect(82, 65, frame.area());
    let inner_w = area.width.saturating_sub(2) as usize;
    let visible_count = area.height.saturating_sub(2) as usize;

    let lines: Vec<Line<'_>> = if jobs.jobs.is_empty() {
        vec![Line::from(Span::styled(
            " No background or shell jobs. Run :!<cmd> or :bg <cmd> (e.g. :bg python3 -m http.server)",
            Style::default().fg(theme.muted),
        ))]
    } else {
        let first = selected
            .saturating_sub(visible_count.saturating_sub(1))
            .min(jobs.jobs.len().saturating_sub(visible_count));
        jobs.jobs
            .iter()
            .enumerate()
            .skip(first)
            .take(visible_count)
            .map(|(idx, job)| {
                let is_selected = idx == selected;
                let row_bg = if is_selected {
                    theme.surface_alt
                } else {
                    theme.overlay_bg
                };
                let (glyph, status_color) = match job.status {
                    JobStatus::Running => ("●", theme.info),
                    JobStatus::Exited(0) => ("✓", theme.success),
                    JobStatus::Exited(_) | JobStatus::Failed => ("✗", theme.error),
                    JobStatus::Killed => ("■", theme.warning),
                };
                let status = format!("{glyph} {:<9}", job.status_label());
                let header = format!(
                    " #{:<3} {status} {:>4}s  {}",
                    job.id,
                    job.elapsed_secs(),
                    job.command
                );
                let clipped = pad_row(&header, inner_w);
                Line::from(Span::styled(
                    clipped,
                    Style::default()
                        .fg(if is_selected { theme.fg } else { status_color })
                        .bg(row_bg)
                        .add_modifier(if is_selected {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                ))
            })
            .collect()
    };

    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(" Shell & Background Jobs · j/k move · Enter output · x kill · c clear · Esc close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_extensions(
    frame: &mut Frame<'_>,
    plugins: &[PluginInfo],
    selected: usize,
    theme: &Theme,
) {
    let area = centered_rect(82, 68, frame.area());
    let inner_w = area.width.saturating_sub(2) as usize;
    let visible_count = area.height.saturating_sub(6) as usize;

    let nvim_ok = if has_binary("nvim") {
        "nvim:ok"
    } else {
        "nvim:missing"
    };
    let emacs_ok = if has_binary("emacs") {
        "emacs:ok"
    } else {
        "emacs:missing"
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                format!(" {} plugin(s) installed ", plugins.len()),
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  runtimes: {nvim_ok} · {emacs_ok}"),
                Style::default().fg(theme.muted),
            ),
        ]),
        Line::from(Span::styled(
            "─".repeat(inner_w),
            Style::default().fg(theme.border),
        )),
        Line::from(Span::styled(
            " Host-editor plugins are smoke-loaded in a subprocess; their UI features are not Dvim features.",
            Style::default().fg(theme.warning),
        )),
    ];

    if plugins.is_empty() {
        lines.push(Line::from(Span::styled(
            " No plugins installed. Press i to install (e.g. folke/tokyonight.nvim or emacs/package).",
            Style::default().fg(theme.muted),
        )));
    } else {
        let first = selected
            .saturating_sub(visible_count.saturating_sub(1))
            .min(plugins.len().saturating_sub(visible_count));
        for (idx, plugin) in plugins.iter().enumerate().skip(first).take(visible_count) {
            let is_selected = idx == selected;
            let row_bg = if is_selected {
                theme.surface_alt
            } else {
                theme.overlay_bg
            };
            let badge_color = match plugin.kind {
                PluginKind::Dvim => theme.accent,
                PluginKind::Neovim => theme.success,
                PluginKind::Emacs => theme.mode_visual,
                PluginKind::Unknown => theme.muted,
            };
            let marker = if is_selected { "▸ " } else { "  " };
            let entry = plugin.entrypoint.as_deref().unwrap_or("—");
            let text = format!(" {:<22}  entry: {entry}", plugin.name);
            let used = 2 + 7 + text.chars().count();
            let pad = " ".repeat(inner_w.saturating_sub(used));
            lines.push(Line::from(vec![
                Span::styled(
                    marker,
                    Style::default()
                        .fg(theme.accent)
                        .bg(row_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(" {} ", plugin.kind.badge()),
                    Style::default()
                        .fg(theme.accent_fg)
                        .bg(badge_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    text,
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
            if is_selected {
                lines.push(Line::from(Span::styled(
                    format!("     {}", plugin.compatibility()),
                    Style::default().fg(theme.info).bg(row_bg),
                )));
            }
        }
    }

    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(" Plugins · i install · Enter/r run · c check updates · U update · d remove · Esc close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_lsp_health(
    frame: &mut Frame<'_>,
    buffers: &[crate::buffer::Buffer],
    active_id: usize,
    theme: &Theme,
) {
    let area = centered_rect(90, 78, frame.area());
    let mut lines = vec![Line::from(Span::styled(
        "OPEN BUFFER                    SERVER / STATE                         DIAGNOSTICS",
        Style::default()
            .fg(theme.muted)
            .add_modifier(Modifier::BOLD),
    ))];
    for buffer in buffers.iter().filter(|buffer| buffer.path.is_some()) {
        let path = buffer
            .path
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let server = buffer
            .lsp
            .as_ref()
            .map(|lsp| lsp.program().to_owned())
            .or_else(|| buffer.lsp_status.clone())
            .unwrap_or_else(|| "not configured".to_owned());
        let errors = buffer
            .diagnostics
            .iter()
            .filter(|diag| diag.severity == 1)
            .count();
        let warnings = buffer
            .diagnostics
            .iter()
            .filter(|diag| diag.severity == 2)
            .count();
        let marker = if buffer.id == active_id { "▸" } else { " " };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{marker} {path:<30.30} "),
                Style::default().fg(theme.fg),
            ),
            Span::styled(format!("{server:<32.32} "), Style::default().fg(theme.info)),
            Span::styled(
                format!(
                    "E:{errors} W:{warnings}  {}",
                    buffer.lsp_status.as_deref().unwrap_or("")
                ),
                Style::default().fg(if errors > 0 { theme.error } else { theme.muted }),
            ),
        ]));
    }
    if lines.len() == 1 {
        lines.push(Line::from(Span::styled(
            "No open file buffers.",
            Style::default().fg(theme.muted),
        )));
    }
    let panel = Paragraph::new(lines).wrap(Wrap { trim: true }).block(
        Block::default()
            .title(" LSP Health · :lsp restart / :toolbox · Esc close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_keymaps(
    frame: &mut Frame<'_>,
    keymaps: &std::collections::BTreeMap<char, String>,
    theme: &Theme,
) {
    let mut lines = vec![Line::from(Span::styled(
        "Custom mappings run Dvim commands in Normal mode and persist in ~/.config/dvim/keymaps.json.",
        Style::default().fg(theme.info),
    ))];
    if keymaps.is_empty() {
        lines.push(Line::from("No custom mappings yet."));
    } else {
        for (key, command) in keymaps {
            lines.push(Line::from(format!("  {key}  →  :{command}")));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(
        "Use :map <single-key> <command> or :unmap <single-key>.",
    ));
    let area = centered_rect(78, 70, frame.area());
    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(" Keybinding Editor · Esc close ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_ai_chat(frame: &mut Frame<'_>, chat: &crate::ai::AiChatState, theme: &Theme) {
    let area = centered_rect(98, 94, frame.area());
    let mut lines = Vec::new();
    for message in &chat.messages {
        let color = if message.role == "You" {
            theme.accent
        } else {
            theme.success
        };
        lines.push(Line::from(Span::styled(
            format!("{}:", message.role),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )));
        lines.extend(message.text.lines().map(|line| Line::from(line.to_owned())));
        lines.push(Line::from(""));
    }
    let height = area.height.saturating_sub(5) as usize;
    if lines.len() > height {
        lines.drain(0..lines.len() - height);
    }
    let mut panel_lines = lines;
    panel_lines.push(Line::from(Span::styled(
        format!(" {}", chat.status),
        Style::default().fg(theme.warning),
    )));
    panel_lines.push(Line::from(vec![
        Span::styled(
            "> ",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(&chat.input, Style::default().fg(theme.fg)),
    ]));
    let provider_line = format!(
        " {} · {} · Tab/←→ provider · A auth · Enter send · a apply code · Esc close ",
        chat.provider.name(),
        if chat.provider.available() {
            "CLI ready"
        } else {
            "CLI missing"
        }
    );
    let panel = Paragraph::new(panel_lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(provider_line)
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border_active))
                .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
        );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_ai_auth(frame: &mut Frame<'_>, selected: usize, status: &str, theme: &Theme) {
    let providers = crate::ai::AiProvider::ALL;
    let mut lines = vec![Line::from(Span::styled(
        "Login runs each provider's own browser/OAuth flow. Dvim does not store provider credentials.",
        Style::default().fg(theme.info),
    ))];
    for (index, provider) in providers.iter().enumerate() {
        let marker = if index == selected { "▸" } else { " " };
        let availability = if provider.available() {
            "CLI ready · Enter to start its web sign-in".to_owned()
        } else {
            "CLI missing · install provider CLI first".to_owned()
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {marker} {:<20} ", provider.name()),
                Style::default()
                    .fg(if index == selected {
                        theme.fg
                    } else {
                        theme.muted
                    })
                    .add_modifier(if index == selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(availability, Style::default().fg(theme.info)),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        status,
        Style::default().fg(theme.warning),
    )));
    lines.push(Line::from(
        "Enter / l starts web sign-in · j/k select · Esc return",
    ));
    let area = centered_rect(82, 60, frame.area());
    let panel = Paragraph::new(lines).block(
        Block::default()
            .title(" AI Provider Authentication ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme.border_active))
            .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
    );
    frame.render_widget(Clear, area);
    frame.render_widget(panel, area);
}

pub(super) fn draw_api_tester(
    frame: &mut Frame<'_>,
    tester: &crate::api::ApiTester,
    theme: &Theme,
) {
    let area = centered_rect(96, 90, frame.area());
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(47), Constraint::Percentage(53)])
        .split(area);
    let fields = crate::api::request_field_lines(&tester.request);
    let mut request_lines: Vec<Line<'_>> = fields
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let style = if index == tester.selected_field {
                Style::default()
                    .fg(theme.accent_fg)
                    .bg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            };
            Line::from(Span::styled(value.clone(), style))
        })
        .collect();
    request_lines.push(Line::from(""));
    request_lines.push(Line::from(Span::styled(
        "Headers: Name: value\\nName2: value · {{ENV_VAR}} supported",
        Style::default().fg(theme.muted),
    )));
    request_lines.push(Line::from(Span::styled(
        "Body: use \\n for a line break · 5 MiB transfer limit",
        Style::default().fg(theme.muted),
    )));
    if tester.editing {
        request_lines.push(Line::from(vec![
            Span::styled("Edit: ", Style::default().fg(theme.warning)),
            Span::styled(&tester.edit_value, Style::default().fg(theme.fg)),
        ]));
    }
    request_lines.push(Line::from(""));
    request_lines.push(Line::from(Span::styled(
        format!("SAVED REQUESTS · {}", tester.saved.len()),
        Style::default().fg(theme.info).add_modifier(Modifier::BOLD),
    )));
    let saved_start = tester.selected_request.saturating_sub(3);
    for (index, request) in tester.saved.iter().enumerate().skip(saved_start).take(7) {
        let marker = if index == tester.selected_request {
            "▸"
        } else {
            " "
        };
        request_lines.push(Line::from(format!(
            " {marker} {}  {} {}",
            request.name, request.method, request.url
        )));
    }
    let left = Paragraph::new(request_lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(" REQUEST  ·  j/k move  ·  e edit  ·  m method  ·  s save  ·  r send ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border_active))
                .style(Style::default().bg(theme.surface).fg(theme.fg)),
        );
    let response_lines = if let Some(response) = &tester.response {
        let mut lines = vec![Line::from(Span::styled(
            format!(
                "Status {}   ·   {} ms   ·   {} bytes   ·   {}",
                response.status,
                response.elapsed,
                response.size,
                if response.content_type.is_empty() {
                    "unknown type"
                } else {
                    &response.content_type
                }
            ),
            Style::default()
                .fg(if response.is_error {
                    theme.error
                } else {
                    theme.success
                })
                .add_modifier(Modifier::BOLD),
        ))];
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "── RESPONSE HEADERS ──",
            Style::default().fg(theme.info),
        )));
        lines.extend(
            response
                .headers
                .lines()
                .map(|line| Line::from(line.to_owned())),
        );
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "── RESPONSE BODY ──",
            Style::default().fg(theme.info),
        )));
        lines.extend(
            response
                .body
                .lines()
                .map(|line| Line::from(line.to_owned())),
        );
        lines
    } else {
        vec![Line::from(Span::styled(
            "No response yet. Set an address and press r to send the request.",
            Style::default().fg(theme.muted),
        ))]
    };
    let inner_width = columns[1].width.saturating_sub(2).max(1) as usize;
    let visible_height = columns[1].height.saturating_sub(2) as usize;
    let content_height = response_lines
        .iter()
        .map(|line| line.width().max(1).div_ceil(inner_width))
        .sum::<usize>();
    let max_scroll = content_height.saturating_sub(visible_height);
    let scroll = tester
        .response_scroll
        .min(max_scroll)
        .min(u16::MAX as usize) as u16;
    let response = Paragraph::new(response_lines)
        .scroll((scroll, 0))
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(
                    " RESPONSE  ·  PageUp/Down scroll  ·  Home/End jump  ·  f redirects  ·  v TLS ",
                )
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border))
                .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
        );
    frame.render_widget(Clear, area);
    frame.render_widget(left, columns[0]);
    frame.render_widget(response, columns[1]);
    let footer = Paragraph::new(format!(
        " {}   |   [ / ] saved requests   n new   q close ",
        tester.status
    ))
    .style(Style::default().fg(theme.accent_fg).bg(theme.accent));
    let footer_area = Rect::new(
        area.x,
        area.y + area.height.saturating_sub(1),
        area.width,
        1,
    );
    frame.render_widget(footer, footer_area);
}

pub(super) fn draw_help(frame: &mut Frame<'_>, theme: &Theme) {
    let lines = [
        "WINDOWS, PANES, TABS & BUFFERS",
        "  gt / gT          Next / prev tab (or buffer when 1 tab)",
        "  :tabnew [file]   New tab              :tabc / :tabo  Close / only tab",
        "  Alt+1..9         Jump to tab/buffer   C-w T          Move pane to tab",
        "  C-w s / :sp      Split horizontal     C-w v / :vsp   Split vertical",
        "  C-w hjkl / Alt+hjkl  Focus pane       C-w w/p        Cycle / prev pane",
        "  Tab / Shift+Tab  Cycle pane (or buffer when single pane)",
        "  C-w q / :close   Close pane           C-w o / :only  Only this pane",
        "  C-w +/-/</>/=    Resize / equalize panes",
        "  [b / ]b / Alt+[/]  Prev/next buffer   C-x b / :ls    Buffer switcher",
        "  C-x k / :bd      Close buffer         C-x t          New tab",
        "",
        "FOLDING (CREASE-STYLE) & THEMES",
        "  za / zc / zo     Toggle / close / open fold at cursor",
        "  zM / zR          Close all / open all folds   zf (Visual) fold range",
        "  :themes          Live theme switcher  :theme <name>  Apply theme",
        "",
        "INTELLISENSE & LSP MANAGER (CORE · AI · DEVOPS)",
        "  :toolbox / Alt+t Interactive LSP Manager (install/restart/stop/logs)",
        "  :lsp health / dashboard r  Overview of open LSP buffers, servers and diagnostics",
        "  :project setup      Write a suggested project LSP configuration",
        "  :lsp status / :lsp restart  Show active server details / restart it",
        "  C-Space / typing Auto-completion (LSP + buffer words, Tab/Enter accept)",
        "  gcc / gc (Vis)   Toggle line comment  C-b / :tree    Toggle file tree",
        "  () [] {} \"\" ''   Auto-pairs           :formatonsave  Auto-format on save",
        "  K / :hover       Full hover docs      :definition    Jump to definition",
        "  :references      Interactive refs     :signature     Signature help",
        "  :diagnostics     Jumpable diagnostics (also gutter E/W/I/H signs)",
        "  :actions         Interactive code actions (Enter applies)",
        "  :format / :rename / :semantic / :inlay / :lsp",
        "",
        "VIM & EMACS EDITING",
        "  i a I A o O      Insert modes         v / V          Visual select",
        "  h j k l w b e    Motions              0 ^ $ gg G     Line/file bounds",
        "  x dd dw yy yw    Edit / yank          p / P          Paste after/before",
        "  u / C-r          Undo / redo          /pat, n, N     Search (highlights)",
        "  :filter <pat>    Keep matching lines  :filter! <pat> Exclude lines (:occur)",
        "  C-p / :find      Fuzzy file finder (with live preview)",
        "  :!<cmd> / :bg    Run shell cmd / background server   :jobs  Manage jobs",
        "  :plugins / :nvim / :emacs   Dvim, Neovim & Emacs plugin manager",
        "  :profile save/use/off       Save and switch plugin sets; U updates selected plugin",
        "  :map x <command> / :unmap x Customize a Normal-mode key (persisted)",
        "  :ai / :ai auth    AI chat and provider web login (Codex, Copilot, Claude, OpenCode)",
        "  :api / dashboard x  HTTP API request tester (save, send, inspect responses)",
        "  :w / :wa / :wq   Save / save all / save & quit (:q, :qa!)",
        "  :gs / :G         Interactive Git UI (stage, diff, commit)  :gd  Git diff",
        "",
        "Press any key to return",
    ];
    let content = lines.join("\n");
    let area = centered_rect(80, 92, frame.area());
    let help = Paragraph::new(content)
        .block(
            Block::default()
                .title(" Dvim Help ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.border_active))
                .style(Style::default().bg(theme.overlay_bg).fg(theme.fg)),
        )
        .style(Style::default().fg(theme.info));
    frame.render_widget(Clear, area);
    frame.render_widget(help, area);
}

fn pad_row(text: &str, width: usize) -> String {
    let clipped: String = text.chars().take(width).collect();
    let pad = width.saturating_sub(clipped.chars().count());
    format!("{clipped}{}", " ".repeat(pad))
}

pub(super) fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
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

use crate::picker;
use crate::theme::Theme;
use crate::tree::FileTree;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

pub(super) fn draw_tree(
    frame: &mut Frame<'_>,
    tree: &mut FileTree,
    area: Rect,
    focused: bool,
    theme: &Theme,
) {
    if area.width < 8 || area.height < 4 {
        return;
    }
    let inner_w = area.width.saturating_sub(2) as usize;
    let visible_h = area.height.saturating_sub(2) as usize;

    if tree.selected < tree.scroll {
        tree.scroll = tree.selected;
    }
    if visible_h > 0 && tree.selected >= tree.scroll + visible_h {
        tree.scroll = tree.selected.saturating_sub(visible_h.saturating_sub(1));
    }

    let root_name = tree
        .root
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "files".to_owned());

    let mut lines = Vec::new();
    for (idx, entry) in tree
        .entries
        .iter()
        .enumerate()
        .skip(tree.scroll)
        .take(visible_h)
    {
        let is_selected = idx == tree.selected;
        let row_bg = if is_selected && focused {
            theme.surface_alt
        } else if is_selected {
            theme.surface
        } else {
            theme.bg
        };
        let indent = "  ".repeat(entry.depth.min(6));
        let (icon, icon_color) = if entry.is_dir {
            (if entry.expanded { "▾ " } else { "▸ " }, theme.accent)
        } else {
            let (badge, color) = picker::file_badge(&entry.path);
            let _ = badge;
            ("· ", color)
        };
        let name_display = if entry.is_dir {
            format!("{}/", entry.name)
        } else {
            entry.name.clone()
        };
        let max_name = inner_w.saturating_sub(indent.len() + 2);
        let clipped: String = name_display.chars().take(max_name).collect();
        let used = indent.len() + 2 + clipped.chars().count();
        let pad = " ".repeat(inner_w.saturating_sub(used));

        lines.push(Line::from(vec![
            Span::styled(indent, Style::default().bg(row_bg)),
            Span::styled(
                icon,
                Style::default()
                    .fg(icon_color)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                clipped,
                Style::default()
                    .fg(if is_selected {
                        theme.fg
                    } else if entry.is_dir {
                        theme.info
                    } else {
                        theme.muted
                    })
                    .bg(row_bg)
                    .add_modifier(if is_selected || entry.is_dir {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(pad, Style::default().bg(row_bg)),
        ]));
    }

    let border_color = if focused {
        theme.border_active
    } else {
        theme.border
    };
    let widget = Paragraph::new(lines).block(
        Block::default()
            .title(format!(" {root_name} "))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border_color))
            .style(Style::default().bg(theme.bg).fg(theme.fg)),
    );
    frame.render_widget(widget, area);
}

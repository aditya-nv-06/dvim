use crate::theme::Theme;
use ratatui::style::{Modifier, Style};

pub(crate) fn markdown_style(line: &str, in_code: bool, theme: &Theme) -> Style {
    if in_code {
        return Style::default().fg(theme.success).bg(theme.surface);
    }
    let trimmed = line.trim_start();
    if trimmed.starts_with("```") {
        Style::default().fg(theme.success).bg(theme.surface)
    } else if trimmed.starts_with("###### ") || trimmed.starts_with("##### ") {
        Style::default()
            .fg(theme.hint)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD)
    } else if trimmed.starts_with("#### ") {
        Style::default()
            .fg(theme.mode_normal)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD)
    } else if trimmed.starts_with("### ") {
        Style::default()
            .fg(theme.info)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD)
    } else if trimmed.starts_with("## ") {
        Style::default()
            .fg(theme.warning)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD)
    } else if trimmed.starts_with("# ") {
        Style::default()
            .fg(theme.accent)
            .bg(theme.bg)
            .add_modifier(Modifier::BOLD)
    } else if trimmed.starts_with('>') {
        Style::default()
            .fg(theme.success)
            .bg(theme.bg)
            .add_modifier(Modifier::ITALIC)
    } else if trimmed.starts_with("- ")
        || trimmed.starts_with("* ")
        || trimmed.starts_with("+ ")
        || trimmed.starts_with("1. ")
    {
        Style::default().fg(theme.info).bg(theme.bg)
    } else if trimmed == "---" || trimmed == "***" || trimmed == "___" {
        Style::default().fg(theme.muted).bg(theme.bg)
    } else {
        Style::default().fg(theme.fg).bg(theme.bg)
    }
}

pub(crate) fn markdown_inline_styles(
    line: &str,
    base: Style,
    in_code: bool,
    theme: &Theme,
) -> Vec<Style> {
    let chars: Vec<char> = line.chars().collect();
    let mut styles = vec![base; chars.len()];
    if in_code || chars.is_empty() {
        return styles;
    }
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '`' {
            if let Some(end) = chars[index + 1..].iter().position(|ch| *ch == '`') {
                let end = index + 1 + end;
                for style in &mut styles[index..=end] {
                    *style = Style::default().fg(theme.warning).bg(theme.surface_alt);
                }
                index = end + 1;
                continue;
            }
        }
        if index + 1 < chars.len() && chars[index] == '*' && chars[index + 1] == '*' {
            if let Some(offset) = chars[index + 2..]
                .windows(2)
                .position(|pair| pair == ['*', '*'])
            {
                let end = index + 2 + offset + 2;
                for style in &mut styles[index..end] {
                    *style = Style::default()
                        .fg(theme.warning)
                        .bg(theme.bg)
                        .add_modifier(Modifier::BOLD);
                }
                index = end;
                continue;
            }
        }
        if chars[index] == '[' {
            if let Some(close) = chars[index + 1..].iter().position(|ch| *ch == ']') {
                let close = index + 1 + close;
                if chars.get(close + 1) == Some(&'(') {
                    if let Some(end_offset) = chars[close + 2..].iter().position(|ch| *ch == ')') {
                        let end = close + 2 + end_offset;
                        for style in &mut styles[index..=close] {
                            *style = Style::default()
                                .fg(theme.accent)
                                .bg(theme.bg)
                                .add_modifier(Modifier::UNDERLINED);
                        }
                        for style in &mut styles[close + 1..=end] {
                            *style = Style::default().fg(theme.muted).bg(theme.bg);
                        }
                        index = end + 1;
                        continue;
                    }
                }
            }
        }
        if chars[index] == '*' || chars[index] == '_' {
            let delimiter = chars[index];
            if let Some(offset) = chars[index + 1..].iter().position(|ch| *ch == delimiter) {
                let end = index + 1 + offset;
                for style in &mut styles[index..=end] {
                    *style = Style::default()
                        .fg(theme.info)
                        .bg(theme.bg)
                        .add_modifier(Modifier::ITALIC);
                }
                index = end + 1;
                continue;
            }
        }
        index += 1;
    }
    styles
}

#[cfg(test)]
mod tests {
    use super::{markdown_inline_styles, markdown_style};
    use crate::theme::Theme;
    use ratatui::style::{Modifier, Style};

    #[test]
    fn markdown_heading_gets_heading_style() {
        let theme = Theme::default();
        let style = markdown_style("## Section", false, &theme);
        assert_eq!(style.fg, Some(theme.warning));
        assert!(style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn markdown_inline_code_gets_a_contrast_background() {
        let theme = Theme::default();
        let styles = markdown_inline_styles("use `cargo test`", Style::default(), false, &theme);
        let code_start = "use ".chars().count();
        assert_eq!(styles[code_start].bg, Some(theme.surface_alt));
    }
}

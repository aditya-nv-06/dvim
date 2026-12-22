use ratatui::style::{Color, Modifier, Style};
use std::path::Path;
use std::sync::LazyLock;
use tree_sitter_highlight::{Highlight, HighlightConfiguration, HighlightEvent, Highlighter};

static NAMES: &[&str] = &[
    "attribute",
    "boolean",
    "constant",
    "constructor",
    "function",
    "keyword",
    "number",
    "operator",
    "property",
    "punctuation",
    "string",
    "type",
    "variable",
    "comment",
    "constant.builtin",
    "escape",
    "function.builtin",
    "function.method",
    "function.special",
    "variable.builtin",
    "tag",
    "tag.error",
    "label",
    "delimiter",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.special",
    "embedded",
];

static RUST: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_rust::LANGUAGE.into(),
        "rust",
        tree_sitter_rust::HIGHLIGHTS_QUERY,
        "",
        "",
    )
});
static PYTHON: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_python::LANGUAGE.into(),
        "python",
        tree_sitter_python::HIGHLIGHTS_QUERY,
        "",
        "",
    )
});
static JAVASCRIPT: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_javascript::LANGUAGE.into(),
        "javascript",
        tree_sitter_javascript::HIGHLIGHT_QUERY,
        tree_sitter_javascript::INJECTIONS_QUERY,
        tree_sitter_javascript::LOCALS_QUERY,
    )
});
static JSON: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_json::LANGUAGE.into(),
        "json",
        tree_sitter_json::HIGHLIGHTS_QUERY,
        "",
        "",
    )
});
static TYPESCRIPT: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    let highlights = format!(
        "{}\n{}",
        tree_sitter_javascript::HIGHLIGHT_QUERY,
        tree_sitter_typescript::HIGHLIGHTS_QUERY
    );
    configuration(
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "typescript",
        &highlights,
        "",
        tree_sitter_typescript::LOCALS_QUERY,
    )
});
static TSX: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    let highlights = format!(
        "{}\n{}",
        tree_sitter_javascript::HIGHLIGHT_QUERY,
        tree_sitter_typescript::HIGHLIGHTS_QUERY
    );
    configuration(
        tree_sitter_typescript::LANGUAGE_TSX.into(),
        "tsx",
        &highlights,
        "",
        tree_sitter_typescript::LOCALS_QUERY,
    )
});
static GO: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_go::LANGUAGE.into(),
        "go",
        tree_sitter_go::HIGHLIGHTS_QUERY,
        "",
        "",
    )
});
static C: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_c::LANGUAGE.into(),
        "c",
        tree_sitter_c::HIGHLIGHT_QUERY,
        "",
        "",
    )
});
static CPP: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_cpp::LANGUAGE.into(),
        "cpp",
        tree_sitter_cpp::HIGHLIGHT_QUERY,
        "",
        "",
    )
});
static HTML: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_html::LANGUAGE.into(),
        "html",
        tree_sitter_html::HIGHLIGHTS_QUERY,
        "",
        "",
    )
});
static YAML: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_yaml::LANGUAGE.into(),
        "yaml",
        tree_sitter_yaml::HIGHLIGHTS_QUERY,
        "",
        "",
    )
});
static TOML: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_toml_ng::LANGUAGE.into(),
        "toml",
        tree_sitter_toml_ng::HIGHLIGHTS_QUERY,
        "",
        "",
    )
});
static BASH: LazyLock<Option<HighlightConfiguration>> = LazyLock::new(|| {
    configuration(
        tree_sitter_bash::LANGUAGE.into(),
        "bash",
        tree_sitter_bash::HIGHLIGHT_QUERY,
        "",
        "",
    )
});

fn configuration(
    language: tree_sitter::Language,
    name: &str,
    highlights: &str,
    injections: &str,
    locals: &str,
) -> Option<HighlightConfiguration> {
    let mut config =
        HighlightConfiguration::new(language, name, highlights, injections, locals).ok()?;
    config.configure(NAMES);
    Some(config)
}

pub(crate) fn styles(path: &Path, lines: &[String]) -> Option<Vec<Vec<Style>>> {
    let raw_extension = path.extension().and_then(|extension| extension.to_str());
    let extension = raw_extension.map(str::to_ascii_lowercase);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let config = if matches!(
        file_name,
        "Makefile" | "makefile" | "GNUmakefile" | "PKGBUILD"
    ) || file_name.eq_ignore_ascii_case("Dockerfile")
    {
        BASH.as_ref()
    } else if raw_extension == Some("C") {
        CPP.as_ref()
    } else {
        match extension.as_deref()? {
            "rs" => RUST.as_ref(),
            "py" | "pyi" => PYTHON.as_ref(),
            "js" | "jsx" | "mjs" | "cjs" => JAVASCRIPT.as_ref(),
            "ts" => TYPESCRIPT.as_ref(),
            "tsx" => TSX.as_ref(),
            "go" => GO.as_ref(),
            "c" => C.as_ref(),
            "cc" | "cp" | "cpp" | "cxx" | "c++" | "hpp" | "hh" | "hxx" | "h++" | "h" | "ipp"
            | "inl" | "tpp" | "ixx" => CPP.as_ref(),
            "html" | "htm" => HTML.as_ref(),
            "yaml" | "yml" => YAML.as_ref(),
            "toml" => TOML.as_ref(),
            "sh" | "bash" | "zsh" => BASH.as_ref(),
            "json" | "jsonc" => JSON.as_ref(),
            _ => return None,
        }
    };
    let config = config.as_ref()?;
    let source = lines.join("\n");
    let mut char_offsets = Vec::with_capacity(source.chars().count() + 1);
    for (offset, _) in source.char_indices() {
        char_offsets.push(offset);
    }
    char_offsets.push(source.len());
    let mut styles = lines
        .iter()
        .map(|line| vec![Style::default(); line.chars().count()])
        .collect::<Vec<_>>();
    let line_starts = line_start_offsets(lines);
    let mut highlighter = Highlighter::new();
    let events = highlighter
        .highlight(config, source.as_bytes(), None, |_| None)
        .ok()?;
    let mut active = Vec::new();
    for event in events {
        match event.ok()? {
            HighlightEvent::HighlightStart(highlight) => active.push(highlight),
            HighlightEvent::HighlightEnd => {
                active.pop();
            }
            HighlightEvent::Source { start, end } => {
                if let Some(highlight) = active.last().copied() {
                    let style = style_for(highlight);
                    let first = char_offsets.partition_point(|offset| *offset < start);
                    let last = char_offsets.partition_point(|offset| *offset < end);
                    for &byte in char_offsets.iter().take(last).skip(first) {
                        let row = line_starts
                            .partition_point(|line_start| *line_start <= byte)
                            .saturating_sub(1);
                        if let Some(line_style) = styles.get_mut(row) {
                            let column = source[line_starts[row]..byte].chars().count();
                            if let Some(slot) = line_style.get_mut(column) {
                                *slot = style;
                            }
                        }
                    }
                }
            }
        }
    }
    Some(styles)
}

fn line_start_offsets(lines: &[String]) -> Vec<usize> {
    let mut starts = Vec::with_capacity(lines.len());
    let mut offset = 0;
    for line in lines {
        starts.push(offset);
        offset += line.len() + 1;
    }
    starts
}

fn style_for(highlight: Highlight) -> Style {
    let (foreground, modifier) = match NAMES.get(highlight.0).copied().unwrap_or("") {
        "attribute" => (Color::LightCyan, Modifier::ITALIC),
        "boolean" | "constant" | "constant.builtin" => (Color::LightMagenta, Modifier::BOLD),
        "constructor" | "type" => (Color::LightYellow, Modifier::BOLD),
        "function" | "function.builtin" | "function.method" | "function.special" => {
            (Color::LightBlue, Modifier::BOLD)
        }
        "keyword" => (Color::Magenta, Modifier::BOLD),
        "number" => (Color::LightMagenta, Modifier::empty()),
        "operator"
        | "punctuation"
        | "punctuation.bracket"
        | "punctuation.delimiter"
        | "punctuation.special"
        | "delimiter" => (Color::Gray, Modifier::empty()),
        "property" => (Color::Cyan, Modifier::empty()),
        "string" => (Color::LightGreen, Modifier::empty()),
        "comment" => (Color::DarkGray, Modifier::ITALIC),
        "escape" | "label" => (Color::LightCyan, Modifier::empty()),
        "tag" | "tag.error" => (Color::LightBlue, Modifier::BOLD),
        "variable.builtin" => (Color::LightYellow, Modifier::empty()),
        "embedded" => (Color::LightGreen, Modifier::empty()),
        "variable" => (Color::White, Modifier::empty()),
        _ => (Color::Reset, Modifier::empty()),
    };
    Style::default().fg(foreground).add_modifier(modifier)
}

#[cfg(test)]
mod tests {
    use super::styles;
    use ratatui::style::Color;
    use std::path::Path;

    #[test]
    fn rust_parser_highlights_keywords_and_strings() {
        let lines = vec!["fn main() { let name = \"dvim\"; }".to_owned()];
        let styles = styles(Path::new("main.rs"), &lines).unwrap();
        assert_eq!(styles[0][0].fg, Some(Color::Magenta));
        assert_eq!(styles[0][24].fg, Some(Color::LightGreen));
    }

    #[test]
    fn typescript_parser_highlights_keywords() {
        let lines = vec!["const answer: number = 42;".to_owned()];
        let styles = styles(Path::new("main.ts"), &lines).unwrap();
        assert_eq!(styles[0][0].fg, Some(Color::Magenta));
    }

    #[test]
    fn added_tree_sitter_grammars_parse_supported_files() {
        for (path, source) in [
            ("main.go", "package main\nfunc main() {}"),
            ("main.c", "int main(void) { return 0; }"),
            ("main.cpp", "class Answer {};"),
            ("index.html", "<html><body>hello</body></html>"),
            ("config.yaml", "name: dvim\nenabled: true"),
            ("Cargo.toml", "[package]\nname = \"dvim\""),
            ("build.sh", "echo 'hello'"),
        ] {
            let lines = source.lines().map(str::to_owned).collect::<Vec<_>>();
            assert!(styles(Path::new(path), &lines).is_some(), "{path}");
        }
    }
}

use ratatui::style::Color;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Default)]
pub(crate) struct FilePicker {
    pub(crate) query: String,
    pub(crate) selected: usize,
    pub(crate) files: Vec<PathBuf>,
    pub(crate) root: PathBuf,
}

impl FilePicker {
    pub(crate) fn new() -> Self {
        let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let mut files = if crate::git::is_repo(&root) {
            Command::new("git")
                .args([
                    "ls-files",
                    "--cached",
                    "--others",
                    "--exclude-standard",
                    "-z",
                ])
                .current_dir(&root)
                .output()
                .ok()
                .filter(|output| output.status.success())
                .map(|output| {
                    output
                        .stdout
                        .split(|byte| *byte == 0)
                        .filter(|entry| !entry.is_empty())
                        .map(|entry| PathBuf::from(String::from_utf8_lossy(entry).as_ref()))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if files.is_empty() {
            collect_files(&root, &root, 0, &mut files);
        }
        files.sort();
        files.dedup();
        Self {
            query: String::new(),
            selected: 0,
            files,
            root,
        }
    }

    pub(crate) fn results(&self) -> Vec<PathBuf> {
        let query = self.query.to_lowercase();
        let mut matches = self
            .files
            .iter()
            .filter_map(|path| {
                let label = path.to_string_lossy();
                let score = fuzzy_score(&label.to_lowercase(), &query)?;
                Some((score, path.clone()))
            })
            .collect::<Vec<_>>();
        matches.sort_by_key(|(score, path)| (*score, path.clone()));
        matches
            .into_iter()
            .map(|(_, path)| path)
            .take(150)
            .collect()
    }

    pub(crate) fn resolve(&self, path: &Path) -> PathBuf {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.root.join(path)
        }
    }
}

pub(crate) fn match_indices(candidate: &str, query: &str) -> Vec<usize> {
    if query.is_empty() {
        return Vec::new();
    }
    let query_lower: Vec<char> = query.to_lowercase().chars().collect();
    let mut qi = 0;
    let mut indices = Vec::new();
    for (idx, ch) in candidate.to_lowercase().chars().enumerate() {
        if qi < query_lower.len() && ch == query_lower[qi] {
            indices.push(idx);
            qi += 1;
        }
    }
    if qi == query_lower.len() {
        indices
    } else {
        Vec::new()
    }
}

pub(crate) fn file_preview(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(bytes) = fs::read(path) else {
        return vec!["(cannot read file)".to_owned()];
    };
    let sample = &bytes[..bytes.len().min(8192)];
    if sample.contains(&0) {
        return vec![format!("(binary file · {} bytes)", bytes.len())];
    }
    let text = String::from_utf8_lossy(sample);
    let mut lines: Vec<String> = text.lines().take(max_lines).map(str::to_owned).collect();
    if lines.is_empty() {
        lines.push("(empty file)".to_owned());
    }
    lines
}

pub(crate) fn file_badge(path: &Path) -> (&'static str, Color) {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name.eq_ignore_ascii_case("Dockerfile") || name.starts_with("Dockerfile.") {
        return ("dk", Color::LightBlue);
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "rs" => ("rs", Color::LightRed),
        "py" | "pyi" | "ipynb" => ("py", Color::Yellow),
        "ts" | "tsx" => ("ts", Color::LightBlue),
        "js" | "jsx" | "mjs" | "cjs" => ("js", Color::LightYellow),
        "go" => ("go", Color::Cyan),
        "c" | "h" | "cpp" | "cc" | "hpp" | "cu" | "cuh" => ("c+", Color::Blue),
        "tf" | "tfvars" => ("tf", Color::Magenta),
        "yaml" | "yml" => ("ym", Color::LightMagenta),
        "toml" => ("tm", Color::LightCyan),
        "json" | "jsonc" => ("js", Color::Green),
        "sh" | "bash" | "zsh" => ("sh", Color::LightGreen),
        "md" | "markdown" => ("md", Color::White),
        "html" | "htm" => ("ht", Color::LightRed),
        "mojo" => ("mj", Color::LightRed),
        _ => ("··", Color::DarkGray),
    }
}

fn fuzzy_score(candidate: &str, query: &str) -> Option<usize> {
    if query.is_empty() {
        return Some(0);
    }
    let mut query_chars = query.chars();
    let mut next = query_chars.next()?;
    let mut score = 0;
    let mut last_match = None;
    for (index, ch) in candidate.chars().enumerate() {
        if ch == next {
            score += last_match.map_or(index, |last| index.saturating_sub(last + 1));
            if index == 0
                || candidate
                    .chars()
                    .nth(index.saturating_sub(1))
                    .is_some_and(|previous| matches!(previous, '/' | '_' | '-' | '.' | ' '))
            {
                score = score.saturating_sub(2);
            }
            last_match = Some(index);
            if let Some(following) = query_chars.next() {
                next = following;
            } else {
                return Some(score + candidate.chars().count().saturating_sub(index + 1) / 8);
            }
        }
    }
    None
}

fn collect_files(root: &Path, directory: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    if depth > 12 || files.len() >= 20_000 {
        return;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name == ".git" || name == "target" || name == "node_modules" || name == ".cache" {
                continue;
            }
            collect_files(root, &path, depth + 1, files);
        } else if path.is_file() {
            files.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{fuzzy_score, match_indices};

    #[test]
    fn contiguous_fuzzy_matches_rank_ahead_of_scattered_matches() {
        let contiguous = fuzzy_score("src/editor.rs", "edi").unwrap();
        let scattered = fuzzy_score("src/entry_data_item.rs", "edi").unwrap();
        assert!(contiguous < scattered);
    }

    #[test]
    fn unmatched_queries_are_excluded() {
        assert_eq!(fuzzy_score("src/editor.rs", "xyz"), None);
    }

    #[test]
    fn match_indices_tracks_matched_characters() {
        assert_eq!(match_indices("src/main.rs", "smr"), vec![0, 4, 9]);
    }
}

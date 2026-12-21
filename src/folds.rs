/// Detects a foldable range `(start_row, end_row)` at `row`, supporting:
/// - Brace-delimited blocks (`{ ... }`)
/// - Markdown heading sections (`# ...`)
/// - Indentation-based blocks (Python, YAML, etc.)
pub(crate) fn detect_fold_at(lines: &[String], row: usize) -> Option<(usize, usize)> {
    let line = lines.get(row)?;
    let trimmed = line.trim();

    if let Some(range) = brace_fold_from(lines, row) {
        return Some(range);
    }

    if let Some(level) = heading_level(trimmed) {
        let mut end = row;
        for (idx, candidate) in lines.iter().enumerate().skip(row + 1) {
            if let Some(next_level) = heading_level(candidate.trim()) {
                if next_level <= level {
                    break;
                }
            }
            end = idx;
        }
        while end > row && lines[end].trim().is_empty() {
            end -= 1;
        }
        if end > row {
            return Some((row, end));
        }
    }

    if let Some(range) = indent_fold_from(lines, row) {
        return Some(range);
    }

    // If cursor is inside a brace block, fold the enclosing block.
    enclosing_brace_fold(lines, row)
}

pub(crate) fn detect_all_folds(lines: &[String]) -> Vec<(usize, usize)> {
    let mut folds = Vec::new();
    let mut row = 0;
    while row < lines.len() {
        if let Some((start, end)) =
            brace_fold_from(lines, row).or_else(|| indent_fold_from(lines, row))
        {
            folds.push((start, end));
            row = end + 1;
        } else {
            row += 1;
        }
    }
    folds
}

fn brace_fold_from(lines: &[String], start_row: usize) -> Option<(usize, usize)> {
    let line = lines.get(start_row)?;
    if !line.contains('{') {
        return None;
    }
    let mut depth = 0i32;
    let mut opened = false;
    for (idx, current) in lines.iter().enumerate().skip(start_row) {
        for ch in current.chars() {
            if ch == '{' {
                depth += 1;
                opened = true;
            } else if ch == '}' {
                depth -= 1;
                if opened && depth <= 0 {
                    return (idx > start_row).then_some((start_row, idx));
                }
            }
        }
    }
    None
}

fn enclosing_brace_fold(lines: &[String], row: usize) -> Option<(usize, usize)> {
    for candidate in (0..row).rev() {
        if let Some((start, end)) = brace_fold_from(lines, candidate) {
            if start <= row && row <= end {
                return Some((start, end));
            }
        }
    }
    None
}

fn indent_fold_from(lines: &[String], start_row: usize) -> Option<(usize, usize)> {
    let base_line = lines.get(start_row)?;
    if base_line.trim().is_empty() {
        return None;
    }
    let base_indent = indent_of(base_line);
    let mut end = start_row;
    let mut saw_child = false;
    for (idx, candidate) in lines.iter().enumerate().skip(start_row + 1) {
        if candidate.trim().is_empty() {
            if saw_child {
                end = idx;
            }
            continue;
        }
        if indent_of(candidate) > base_indent {
            saw_child = true;
            end = idx;
        } else {
            break;
        }
    }
    while end > start_row && lines[end].trim().is_empty() {
        end -= 1;
    }
    (saw_child && end > start_row).then_some((start_row, end))
}

fn indent_of(line: &str) -> usize {
    line.chars().take_while(|ch| ch.is_whitespace()).count()
}

fn heading_level(trimmed: &str) -> Option<usize> {
    let hashes = trimmed.chars().take_while(|&ch| ch == '#').count();
    (1..=6)
        .contains(&hashes)
        .then_some(hashes)
        .filter(|_| trimmed.chars().nth(hashes).is_some_and(char::is_whitespace))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_brace_and_indent_folds() {
        let rust: Vec<String> = vec![
            "fn main() {".into(),
            "    let x = 1;".into(),
            "    println!(\"{x}\");".into(),
            "}".into(),
        ];
        assert_eq!(detect_fold_at(&rust, 0), Some((0, 3)));
        assert_eq!(detect_fold_at(&rust, 2), Some((0, 3)));

        let python: Vec<String> = vec![
            "def train():".into(),
            "    loss = 0".into(),
            "    return loss".into(),
            "print('done')".into(),
        ];
        assert_eq!(detect_fold_at(&python, 0), Some((0, 2)));
    }
}

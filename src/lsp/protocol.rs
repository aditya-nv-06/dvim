use crate::buffer::{utf16_to_char, DiagnosticItem, InlayHintItem, SemanticToken};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub(crate) struct CompletionItem {
    pub(crate) label: String,
    pub(crate) insert_text: String,
    pub(crate) detail: String,
    pub(crate) documentation: String,
    pub(crate) kind_label: &'static str,
    pub(crate) text_edit: Option<(usize, usize, usize, usize, String)>,
}

#[derive(Clone, Debug)]
pub(crate) struct LocationItem {
    pub(crate) path: PathBuf,
    pub(crate) row: usize,
    pub(crate) col: usize,
    pub(crate) label: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ActionItem {
    pub(crate) title: String,
    pub(crate) raw: Value,
}

pub(crate) fn parse_diagnostics(items: &[Value], lines: &[String]) -> Vec<DiagnosticItem> {
    items
        .iter()
        .map(|diagnostic| {
            let row = diagnostic
                .pointer("/range/start/line")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let raw_col = diagnostic
                .pointer("/range/start/character")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let end_row = diagnostic
                .pointer("/range/end/line")
                .and_then(Value::as_u64)
                .unwrap_or(row as u64) as usize;
            let raw_end_col = diagnostic
                .pointer("/range/end/character")
                .and_then(Value::as_u64)
                .unwrap_or(raw_col as u64) as usize;
            let col = lines
                .get(row)
                .map_or(raw_col, |line| utf16_to_char(line, raw_col));
            let end_col = lines
                .get(end_row)
                .map_or(raw_end_col, |line| utf16_to_char(line, raw_end_col));
            let severity = diagnostic
                .get("severity")
                .and_then(Value::as_u64)
                .unwrap_or(3);
            let message = diagnostic
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("diagnostic")
                .lines()
                .collect::<Vec<_>>()
                .join(" ");
            DiagnosticItem {
                row,
                col,
                end_row,
                end_col,
                severity,
                message,
                raw: diagnostic.clone(),
            }
        })
        .collect()
}

pub(crate) fn hover_text(value: &Value) -> Option<String> {
    let contents = value.get("contents")?;
    if let Some(text) = contents.as_str() {
        return (!text.trim().is_empty()).then(|| text.trim().to_owned());
    }
    if let Some(text) = contents.get("value").and_then(Value::as_str) {
        return (!text.trim().is_empty()).then(|| text.trim().to_owned());
    }
    if let Some(items) = contents.as_array() {
        let text = items
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .or_else(|| item.get("value").and_then(Value::as_str))
            })
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n---\n");
        return (!text.is_empty()).then_some(text);
    }
    None
}

pub(crate) fn parse_completions(value: &Value, lines: &[String]) -> Vec<CompletionItem> {
    let Some(items) = value
        .get("items")
        .and_then(Value::as_array)
        .or_else(|| value.as_array())
    else {
        return Vec::new();
    };
    items
        .iter()
        .take(100)
        .map(|item| {
            let label = item
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("completion")
                .to_owned();
            let insert_text = item
                .get("textEdit")
                .and_then(|edit| edit.get("newText"))
                .and_then(Value::as_str)
                .or_else(|| item.get("insertText").and_then(Value::as_str))
                .unwrap_or(&label)
                .to_owned();
            let detail = item
                .get("detail")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            let documentation = extract_documentation(item.get("documentation"));
            let kind_label = completion_kind_label(item.get("kind").and_then(Value::as_u64));
            let text_edit = item.get("textEdit").and_then(|edit| {
                let range = edit.get("range").or_else(|| edit.get("replace"))?;
                let sr = range.pointer("/start/line")?.as_u64()? as usize;
                let sc_raw = range.pointer("/start/character")?.as_u64()? as usize;
                let er = range.pointer("/end/line")?.as_u64()? as usize;
                let ec_raw = range.pointer("/end/character")?.as_u64()? as usize;
                let sc = lines.get(sr).map_or(sc_raw, |l| utf16_to_char(l, sc_raw));
                let ec = lines.get(er).map_or(ec_raw, |l| utf16_to_char(l, ec_raw));
                let new_text = edit.get("newText")?.as_str()?.to_owned();
                Some((sr, sc, er, ec, new_text))
            });
            CompletionItem {
                label,
                insert_text,
                detail,
                documentation,
                kind_label,
                text_edit,
            }
        })
        .collect()
}

pub(crate) fn parse_signature_help(value: &Value) -> Vec<String> {
    let Some(signatures) = value.get("signatures").and_then(Value::as_array) else {
        return Vec::new();
    };
    let active_sig = value
        .get("activeSignature")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let active_param = value.get("activeParameter").and_then(Value::as_u64);
    let mut lines = Vec::new();
    for (index, sig) in signatures.iter().enumerate() {
        let marker = if index == active_sig { "▸ " } else { "  " };
        if let Some(label) = sig.get("label").and_then(Value::as_str) {
            lines.push(format!("{marker}{label}"));
        }
        let param_idx = sig
            .get("activeParameter")
            .and_then(Value::as_u64)
            .or(active_param)
            .map(|n| n as usize);
        if let (Some(idx), Some(params)) =
            (param_idx, sig.get("parameters").and_then(Value::as_array))
        {
            if let Some(param) = params.get(idx) {
                let param_label = param
                    .get("label")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let param_doc = extract_documentation(param.get("documentation"));
                if let Some(pl) = param_label {
                    lines.push(format!("    param: {pl}"));
                }
                if !param_doc.is_empty() {
                    for doc_line in param_doc.lines().take(3) {
                        lines.push(format!("    {doc_line}"));
                    }
                }
            }
        }
        let doc = extract_documentation(sig.get("documentation"));
        if !doc.is_empty() {
            for doc_line in doc.lines().take(4) {
                lines.push(format!("    {doc_line}"));
            }
        }
    }
    lines
}

pub(crate) fn parse_locations(value: &Value) -> Vec<LocationItem> {
    let items = value.as_array().map(Vec::as_slice).unwrap_or_else(|| {
        if value.is_null() {
            &[]
        } else {
            std::slice::from_ref(value)
        }
    });
    items
        .iter()
        .take(150)
        .filter_map(|location| {
            let uri = location
                .get("uri")
                .or_else(|| location.get("targetUri"))
                .and_then(Value::as_str)?;
            let start = location
                .pointer("/range/start")
                .or_else(|| location.pointer("/targetSelectionRange/start"))
                .or_else(|| location.pointer("/targetRange/start"))?;
            let path = url::Url::parse(uri)
                .ok()
                .and_then(|url| url.to_file_path().ok())?;
            let row = start.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
            let col = start.get("character").and_then(Value::as_u64).unwrap_or(0) as usize;
            let label = format!("{}:{}", path.display(), row + 1);
            Some(LocationItem {
                path,
                row,
                col,
                label,
            })
        })
        .collect()
}

pub(crate) fn parse_code_actions(value: &Value) -> Vec<ActionItem> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| ActionItem {
                    title: item
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("Code action")
                        .to_owned(),
                    raw: item.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn parse_inlay_hints(value: &Value, lines: &[String]) -> Vec<InlayHintItem> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let row = item.pointer("/position/line").and_then(Value::as_u64)? as usize;
            let raw_col = item
                .pointer("/position/character")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize;
            let col = lines
                .get(row)
                .map_or(raw_col, |line| utf16_to_char(line, raw_col));
            let label = item
                .get("label")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .or_else(|| {
                    item.get("label").and_then(Value::as_array).map(|parts| {
                        parts
                            .iter()
                            .filter_map(|part| part.get("value").and_then(Value::as_str))
                            .collect::<String>()
                    })
                })?;
            Some(InlayHintItem { row, col, label })
        })
        .collect()
}

pub(crate) fn parse_semantic_tokens(
    result: &Value,
    token_types: &[String],
    lines: &[String],
) -> Vec<SemanticToken> {
    let Some(data) = result.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut decoded = Vec::new();
    let (mut row, mut utf16_column) = (0usize, 0usize);
    for chunk in data.as_chunks::<5>().0 {
        let delta_line = chunk[0].as_u64().unwrap_or(0) as usize;
        let delta_start = chunk[1].as_u64().unwrap_or(0) as usize;
        let length = chunk[2].as_u64().unwrap_or(0) as usize;
        let token_idx = chunk[3].as_u64().unwrap_or(0) as usize;
        if delta_line == 0 {
            utf16_column = utf16_column.saturating_add(delta_start);
        } else {
            row = row.saturating_add(delta_line);
            utf16_column = delta_start;
        }
        let Some(line) = lines.get(row) else {
            continue;
        };
        let start_col = utf16_to_char(line, utf16_column);
        let end_col = utf16_to_char(line, utf16_column.saturating_add(length));
        let token_type = token_types.get(token_idx).cloned().unwrap_or_default();
        if end_col > start_col && !token_type.is_empty() {
            decoded.push(SemanticToken {
                row,
                start_col,
                end_col,
                token_type,
            });
        }
    }
    decoded
}

pub(crate) fn extract_document_edits(
    result: &Value,
    fallback_uri: Option<&str>,
) -> Vec<(String, Vec<Value>)> {
    let mut documents = Vec::new();
    if let Some(edits) = result.as_array() {
        if let Some(uri) = fallback_uri {
            documents.push((uri.to_owned(), edits.clone()));
        }
    } else {
        if let Some(changes) = result.get("changes").and_then(Value::as_object) {
            documents.extend(changes.iter().filter_map(|(uri, edits)| {
                edits.as_array().map(|edits| (uri.clone(), edits.clone()))
            }));
        }
        if let Some(changes) = result.get("documentChanges").and_then(Value::as_array) {
            documents.extend(changes.iter().filter_map(|change| {
                let uri = change.pointer("/textDocument/uri")?.as_str()?.to_owned();
                let edits = change.get("edits")?.as_array()?.clone();
                Some((uri, edits))
            }));
        }
    }
    documents
}

fn extract_documentation(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    if let Some(text) = value.as_str() {
        text.trim().to_owned()
    } else if let Some(text) = value.get("value").and_then(Value::as_str) {
        text.trim().to_owned()
    } else {
        String::new()
    }
}

fn completion_kind_label(kind: Option<u64>) -> &'static str {
    match kind.unwrap_or(0) {
        1 => "txt",
        2 => "mth",
        3 => "fn ",
        4 => "ctr",
        5 => "fld",
        6 => "var",
        7 => "cls",
        8 => "ifc",
        9 => "mod",
        10 => "prp",
        11 => "uni",
        12 => "val",
        13 => "enm",
        14 => "kw ",
        15 => "snp",
        16 => "clr",
        17 => "fil",
        18 => "ref",
        19 => "dir",
        20 => "mbr",
        21 => "cst",
        22 => "str",
        23 => "evt",
        24 => "opr",
        25 => "typ",
        _ => "   ",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_completion_list_with_kind_detail_and_docs() {
        let value = json!({
            "isIncomplete": false,
            "items": [{
                "label": "println",
                "kind": 3,
                "detail": "macro",
                "documentation": {"kind": "markdown", "value": "Prints to stdout"}
            }]
        });
        let items = parse_completions(&value, &[]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "println");
        assert_eq!(items[0].kind_label, "fn ");
        assert_eq!(items[0].detail, "macro");
        assert_eq!(items[0].documentation, "Prints to stdout");
    }

    #[test]
    fn parses_hover_marked_string_array() {
        let value = json!({
            "contents": [
                {"language": "rust", "value": "fn foo()"},
                "Does foo"
            ]
        });
        assert_eq!(
            hover_text(&value).as_deref(),
            Some("fn foo()\n---\nDoes foo")
        );
    }

    #[test]
    fn parses_semantic_tokens_with_utf16_columns() {
        let lines = vec!["a🦀fn".to_owned()];
        let types = vec!["keyword".to_owned()];
        let value = json!({ "data": [0, 3, 2, 0, 0] });
        let tokens = parse_semantic_tokens(&value, &types, &lines);
        assert_eq!(tokens.len(), 1);
        assert_eq!(
            (tokens[0].row, tokens[0].start_col, tokens[0].end_col),
            (0, 2, 4)
        );
    }
}

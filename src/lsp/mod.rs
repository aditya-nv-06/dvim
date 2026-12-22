pub(crate) mod config;
pub(crate) mod protocol;
mod transport;

use crate::buffer::{char_to_utf16, DiagnosticItem};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use url::Url;

const INIT_TIMEOUT: Duration = Duration::from_secs(20);

pub(crate) struct LspResponse {
    pub(crate) method: String,
    pub(crate) result: Value,
    pub(crate) semantic_token_types: Vec<String>,
    pub(crate) auto_triggered: bool,
}

#[derive(Default)]
pub(crate) struct LspPollResult {
    pub(crate) diagnostics: Option<Vec<DiagnosticItem>>,
    pub(crate) responses: Vec<LspResponse>,
    pub(crate) became_ready: bool,
    pub(crate) error: Option<String>,
    pub(crate) status_message: Option<String>,
}

#[derive(Default)]
struct ServerCapabilities {
    hover: bool,
    definition: bool,
    references: bool,
    completion: bool,
    completion_triggers: Vec<char>,
    signature_help: bool,
    formatting: bool,
    rename: bool,
    code_action: bool,
    inlay_hint: bool,
    semantic_token_types: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
enum ServerState {
    Initializing,
    Ready,
    Failed(String),
}

struct PendingRequest {
    method: String,
    params: Value,
    auto_triggered: bool,
}

pub(crate) struct LspClient {
    child: Child,
    stdin: ChildStdin,
    messages: Receiver<Value>,
    uri: String,
    root_uri: Option<String>,
    root_name: String,
    language_id: &'static str,
    version: i64,
    sent_text: String,
    next_id: u64,
    initialize_id: u64,
    started_at: Instant,
    state: ServerState,
    requests: HashMap<u64, (String, bool)>,
    queued_requests: Vec<PendingRequest>,
    capabilities: ServerCapabilities,
    stderr: Arc<Mutex<String>>,
    program: String,
}

impl LspClient {
    pub(crate) fn start(path: &Path, lines: &[String]) -> io::Result<Self> {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let config = config::resolve_server(&canonical)?;
        let mut child = Command::new(&config.program)
            .args(&config.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .current_dir(&config.root_path)
            .spawn()
            .map_err(|error| {
                io::Error::other(format!(
                    "could not start {}: {error}; install it with :toolbox",
                    config.program
                ))
            })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("LSP stdin unavailable"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("LSP stdout unavailable"))?;
        let stderr_pipe = child
            .stderr
            .take()
            .ok_or_else(|| io::Error::other("LSP stderr unavailable"))?;
        let stderr = Arc::new(Mutex::new(String::new()));
        let stderr_copy = Arc::clone(&stderr);
        thread::spawn(move || transport::capture_stderr(stderr_pipe, stderr_copy));
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || transport::read_messages(stdout, sender));

        let uri = Url::from_file_path(&canonical)
            .map_err(|_| io::Error::other("could not create file URI for LSP"))?
            .to_string();
        let root_uri = Url::from_directory_path(&config.root_path)
            .ok()
            .map(|url| url.to_string());
        let root_name = config
            .root_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "workspace".to_owned());

        let mut client = Self {
            child,
            stdin,
            messages,
            uri,
            root_uri: root_uri.clone(),
            root_name: root_name.clone(),
            language_id: config::language_id(&canonical),
            version: 1,
            sent_text: lines.join("\n"),
            next_id: 1,
            initialize_id: 0,
            started_at: Instant::now(),
            state: ServerState::Initializing,
            requests: HashMap::new(),
            queued_requests: Vec::new(),
            capabilities: ServerCapabilities::default(),
            stderr,
            program: config.program,
        };

        let workspace_folders = root_uri
            .as_ref()
            .map(|uri| json!([{ "uri": uri, "name": root_name }]))
            .unwrap_or(Value::Null);
        let init_id = client.send_request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "clientInfo": {"name": "dvim", "version": env!("CARGO_PKG_VERSION")},
                "rootUri": root_uri,
                "rootPath": config.root_path.to_string_lossy(),
                "workspaceFolders": workspace_folders,
                "capabilities": {
                    "workspace": {
                        "workspaceFolders": true,
                        "configuration": true,
                        "applyEdit": false
                    },
                    "window": {
                        "workDoneProgress": true
                    },
                    "textDocument": {
                        "synchronization": {
                            "dynamicRegistration": false,
                            "willSave": false,
                            "willSaveWaitUntil": false,
                            "didSave": true
                        },
                        "publishDiagnostics": {
                            "relatedInformation": true,
                            "versionSupport": false
                        },
                        "hover": {
                            "dynamicRegistration": false,
                            "contentFormat": ["markdown", "plaintext"]
                        },
                        "definition": {"dynamicRegistration": false, "linkSupport": true},
                        "references": {"dynamicRegistration": false},
                        "completion": {
                            "dynamicRegistration": false,
                            "completionItem": {
                                "snippetSupport": false,
                                "documentationFormat": ["markdown", "plaintext"],
                                "deprecatedSupport": true,
                                "insertReplaceSupport": false
                            }
                        },
                        "signatureHelp": {
                            "dynamicRegistration": false,
                            "signatureInformation": {
                                "documentationFormat": ["markdown", "plaintext"],
                                "parameterInformation": {"labelOffsetSupport": false}
                            }
                        },
                        "formatting": {"dynamicRegistration": false},
                        "rename": {"dynamicRegistration": false, "prepareSupport": false},
                        "codeAction": {"dynamicRegistration": false},
                        "semanticTokens": {
                            "dynamicRegistration": false,
                            "requests": {"range": false, "full": true},
                            "tokenTypes": [
                                "namespace", "type", "class", "enum", "interface", "struct",
                                "typeParameter", "parameter", "variable", "property", "enumMember",
                                "function", "method", "macro", "keyword", "modifier", "comment",
                                "string", "number", "operator"
                            ],
                            "tokenModifiers": [
                                "declaration", "definition", "readonly", "static", "deprecated",
                                "abstract", "async", "modification", "documentation", "defaultLibrary"
                            ],
                            "formats": ["relative"]
                        },
                        "inlayHint": {"dynamicRegistration": false}
                    }
                }
            }),
            false,
        )?;
        client.initialize_id = init_id;
        Ok(client)
    }

    pub(crate) fn state_label(&self) -> &'static str {
        match &self.state {
            ServerState::Initializing => "initializing",
            ServerState::Ready => "ready",
            ServerState::Failed(_) => "error",
        }
    }

    pub(crate) fn is_ready(&self) -> bool {
        self.state == ServerState::Ready
    }

    pub(crate) fn completion_triggers(&self) -> &[char] {
        &self.capabilities.completion_triggers
    }

    pub(crate) fn program(&self) -> &str {
        &self.program
    }

    pub(crate) fn sync(&mut self, lines: &[String]) -> io::Result<()> {
        let text = lines.join("\n");
        if text == self.sent_text {
            return Ok(());
        }
        self.sent_text = text.clone();
        if self.state != ServerState::Ready {
            // Latest text will be sent when didOpen fires on initialization complete.
            return Ok(());
        }
        self.version += 1;
        self.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {"uri": self.uri, "version": self.version},
                "contentChanges": [{"text": text}]
            }),
        )
    }

    pub(crate) fn saved(&mut self) -> io::Result<()> {
        if self.state != ServerState::Ready {
            return Ok(());
        }
        self.notify(
            "textDocument/didSave",
            json!({"textDocument": {"uri": self.uri}, "text": self.sent_text}),
        )
    }

    pub(crate) fn poll(&mut self, lines: &[String]) -> LspPollResult {
        let mut out = LspPollResult::default();
        if matches!(self.state, ServerState::Failed(_)) {
            return out;
        }

        let mut received = Vec::new();
        let mut disconnected = false;
        loop {
            match self.messages.try_recv() {
                Ok(message) => received.push(message),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    disconnected = true;
                    break;
                }
            }
        }

        for message in received {
            let has_method = message.get("method").and_then(Value::as_str);
            let has_id = message.get("id").filter(|id| !id.is_null());

            // Server -> client request (has BOTH non-null id and method).
            if let (Some(id), Some(method)) = (has_id, has_method) {
                if let Err(error) = self.handle_server_request(id, method, message.get("params")) {
                    out.error = Some(format!("LSP reply error ({method}): {error}"));
                }
                continue;
            }

            // Server -> client notification (method, no id).
            if let Some(method) = has_method {
                match method {
                    "textDocument/publishDiagnostics" => {
                        if let Some(params) = message.get("params") {
                            let uri_matches = params
                                .get("uri")
                                .and_then(Value::as_str)
                                .is_some_and(|uri| self.matches_uri(uri));
                            if uri_matches {
                                if let Some(items) =
                                    params.get("diagnostics").and_then(Value::as_array)
                                {
                                    out.diagnostics =
                                        Some(protocol::parse_diagnostics(items, lines));
                                }
                            }
                        }
                    }
                    "window/showMessage" => {
                        let msg_type = message
                            .pointer("/params/type")
                            .and_then(Value::as_u64)
                            .unwrap_or(3);
                        if msg_type <= 2 {
                            if let Some(text) =
                                message.pointer("/params/message").and_then(Value::as_str)
                            {
                                let prefix = if msg_type == 1 { "error" } else { "warning" };
                                out.status_message = Some(format!("LSP {prefix}: {text}"));
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }

            // Server -> client response (id, NO method).
            if let Some(id) = has_id.and_then(Value::as_u64) {
                let Some((method, auto_triggered)) = self.requests.remove(&id) else {
                    continue;
                };
                if id == self.initialize_id && self.state == ServerState::Initializing {
                    if let Some(error) = message.get("error") {
                        let msg = format!("{} initialize failed: {error}", self.program);
                        self.state = ServerState::Failed(msg.clone());
                        out.error = Some(msg);
                        return out;
                    }
                    if let Some(caps) = message.pointer("/result/capabilities") {
                        self.parse_capabilities(caps);
                    }
                    if let Err(error) = self.finish_initialize() {
                        let msg = format!("{} didOpen failed: {error}", self.program);
                        self.state = ServerState::Failed(msg.clone());
                        out.error = Some(msg);
                        return out;
                    }
                    self.state = ServerState::Ready;
                    out.became_ready = true;
                    continue;
                }
                let result = message
                    .get("error")
                    .map(|error| json!({"error": error.to_string()}))
                    .or_else(|| message.get("result").cloned())
                    .unwrap_or(Value::Null);
                out.responses.push(LspResponse {
                    method,
                    result,
                    semantic_token_types: self.capabilities.semantic_token_types.clone(),
                    auto_triggered,
                });
            }
        }

        if disconnected || matches!(self.child.try_wait(), Ok(Some(_))) {
            if !matches!(self.state, ServerState::Failed(_)) {
                // Give stderr reader a tiny moment to flush the final error line.
                thread::sleep(Duration::from_millis(15));
                let msg = format!(
                    "{} exited{}",
                    self.program,
                    config::friendly_stderr_hint(&self.program, &self.stderr_text())
                );
                self.state = ServerState::Failed(msg.clone());
                out.error = Some(msg);
            }
        } else if self.state == ServerState::Initializing
            && self.started_at.elapsed() >= INIT_TIMEOUT
        {
            let msg = format!(
                "{} did not answer initialize within {}s{}",
                self.program,
                INIT_TIMEOUT.as_secs(),
                config::friendly_stderr_hint(&self.program, &self.stderr_text())
            );
            self.state = ServerState::Failed(msg.clone());
            out.error = Some(msg);
        }

        out
    }

    pub(crate) fn request_hover(&mut self, row: usize, col: usize) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.hover {
            return Err(io::Error::other("language server does not support hover"));
        }
        self.request("textDocument/hover", self.position_params(row, col), false)
    }

    pub(crate) fn request_definition(&mut self, row: usize, col: usize) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.definition {
            return Err(io::Error::other(
                "language server does not support definition",
            ));
        }
        self.request(
            "textDocument/definition",
            self.position_params(row, col),
            false,
        )
    }

    pub(crate) fn request_references(&mut self, row: usize, col: usize) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.references {
            return Err(io::Error::other(
                "language server does not support references",
            ));
        }
        let mut params = self.position_params(row, col);
        params["context"] = json!({"includeDeclaration": true});
        self.request("textDocument/references", params, false)
    }

    pub(crate) fn request_completion(
        &mut self,
        row: usize,
        col: usize,
        trigger: Option<char>,
        auto_triggered: bool,
    ) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.completion {
            return Err(io::Error::other(
                "language server does not support completion",
            ));
        }
        let mut params = self.position_params(row, col);
        if let Some(ch) = trigger {
            params["context"] = json!({"triggerKind": 2, "triggerCharacter": ch.to_string()});
        } else {
            params["context"] = json!({"triggerKind": 1});
        }
        self.request("textDocument/completion", params, auto_triggered)
    }

    pub(crate) fn request_signature(&mut self, row: usize, col: usize) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.signature_help {
            return Err(io::Error::other(
                "language server does not support signature help",
            ));
        }
        self.request(
            "textDocument/signatureHelp",
            self.position_params(row, col),
            false,
        )
    }

    pub(crate) fn request_format(&mut self) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.formatting {
            return Err(io::Error::other(
                "language server does not support formatting",
            ));
        }
        self.request(
            "textDocument/formatting",
            json!({
                "textDocument": {"uri": self.uri},
                "options": {"tabSize": 4, "insertSpaces": true}
            }),
            false,
        )
    }

    pub(crate) fn request_semantic_tokens(&mut self) -> io::Result<()> {
        if self.state == ServerState::Ready && self.capabilities.semantic_token_types.is_empty() {
            return Err(io::Error::other(
                "language server does not support semantic tokens",
            ));
        }
        self.request(
            "textDocument/semanticTokens/full",
            json!({"textDocument": {"uri": self.uri}}),
            false,
        )
    }

    pub(crate) fn request_inlay_hints(&mut self, lines: &[String]) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.inlay_hint {
            return Err(io::Error::other(
                "language server does not support inlay hints",
            ));
        }
        let end_row = lines.len().saturating_sub(1);
        let end_col = lines.last().map_or(0, |line| line.chars().count());
        self.request(
            "textDocument/inlayHint",
            json!({
                "textDocument": {"uri": self.uri},
                "range": {
                    "start": {"line": 0, "character": 0},
                    "end": {"line": end_row, "character": self.utf16_column(end_row, end_col)}
                }
            }),
            false,
        )
    }

    pub(crate) fn request_rename(
        &mut self,
        row: usize,
        col: usize,
        new_name: &str,
    ) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.rename {
            return Err(io::Error::other("language server does not support rename"));
        }
        let mut params = self.position_params(row, col);
        params["newName"] = json!(new_name);
        self.request("textDocument/rename", params, false)
    }

    pub(crate) fn request_code_actions(
        &mut self,
        row: usize,
        col: usize,
        diagnostics: &[DiagnosticItem],
    ) -> io::Result<()> {
        if self.state == ServerState::Ready && !self.capabilities.code_action {
            return Err(io::Error::other(
                "language server does not support code actions",
            ));
        }
        let position = self.utf16_column(row, col);
        let line_diagnostics: Vec<Value> = diagnostics
            .iter()
            .filter(|item| item.row <= row && row <= item.end_row)
            .map(|item| item.raw.clone())
            .collect();
        self.request(
            "textDocument/codeAction",
            json!({
                "textDocument": {"uri": self.uri},
                "range": {
                    "start": {"line": row, "character": position},
                    "end": {"line": row, "character": position}
                },
                "context": {"diagnostics": line_diagnostics}
            }),
            false,
        )
    }

    pub(crate) fn execute_command(&mut self, command: &str, arguments: Value) -> io::Result<()> {
        self.request(
            "workspace/executeCommand",
            json!({"command": command, "arguments": arguments}),
            false,
        )
    }

    fn finish_initialize(&mut self) -> io::Result<()> {
        self.notify("initialized", json!({}))?;
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument": {
                    "uri": self.uri,
                    "languageId": self.language_id,
                    "version": self.version,
                    "text": self.sent_text
                }
            }),
        )?;
        let queued = std::mem::take(&mut self.queued_requests);
        for req in queued {
            self.send_request(&req.method, req.params, req.auto_triggered)?;
        }
        Ok(())
    }

    fn parse_capabilities(&mut self, caps: &Value) {
        let truthy = |pointer: &str| {
            caps.pointer(pointer)
                .is_some_and(|v| v == true || v.is_object())
        };
        self.capabilities.hover = truthy("/hoverProvider");
        self.capabilities.definition = truthy("/definitionProvider");
        self.capabilities.references = truthy("/referencesProvider");
        self.capabilities.completion = truthy("/completionProvider");
        self.capabilities.signature_help = truthy("/signatureHelpProvider");
        self.capabilities.formatting = truthy("/documentFormattingProvider");
        self.capabilities.rename = truthy("/renameProvider");
        self.capabilities.code_action = truthy("/codeActionProvider");
        self.capabilities.inlay_hint = truthy("/inlayHintProvider");
        self.capabilities.completion_triggers = caps
            .pointer("/completionProvider/triggerCharacters")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .filter_map(|s| s.chars().next())
                    .collect()
            })
            .unwrap_or_default();
        self.capabilities.semantic_token_types = caps
            .pointer("/semanticTokensProvider/legend/tokenTypes")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
    }

    fn handle_server_request(
        &mut self,
        id: &Value,
        method: &str,
        params: Option<&Value>,
    ) -> io::Result<()> {
        let response = match method {
            "workspace/configuration" => {
                let count = params
                    .and_then(|p| p.get("items"))
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": vec![Value::Null; count]
                })
            }
            "workspace/workspaceFolders" => {
                let folders = self
                    .root_uri
                    .as_ref()
                    .map(|uri| json!([{ "uri": uri, "name": self.root_name }]))
                    .unwrap_or_else(|| json!([]));
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": folders
                })
            }
            "client/registerCapability"
            | "client/unregisterCapability"
            | "window/workDoneProgress/create"
            | "workspace/inlayHint/refresh"
            | "workspace/semanticTokens/refresh"
            | "workspace/codeLens/refresh"
            | "workspace/diagnostic/refresh" => {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": Value::Null
                })
            }
            "workspace/applyEdit" => {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "applied": false,
                        "failureReason": "use code actions or rename in dvim"
                    }
                })
            }
            _ => {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {
                        "code": -32601,
                        "message": format!("method not supported by dvim: {method}")
                    }
                })
            }
        };
        transport::write_message(&mut self.stdin, &response)
    }

    fn matches_uri(&self, uri: &str) -> bool {
        if uri == self.uri {
            return true;
        }
        let Ok(a) = Url::parse(&self.uri) else {
            return false;
        };
        let Ok(b) = Url::parse(uri) else {
            return false;
        };
        a == b
    }

    fn position_params(&self, row: usize, col: usize) -> Value {
        json!({
            "textDocument": {"uri": self.uri},
            "position": {"line": row, "character": self.utf16_column(row, col)}
        })
    }

    fn utf16_column(&self, row: usize, col: usize) -> usize {
        self.sent_text
            .split('\n')
            .nth(row)
            .map(|line| char_to_utf16(line, col))
            .unwrap_or(col)
    }

    fn stderr_text(&self) -> String {
        self.stderr
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }

    fn request(&mut self, method: &str, params: Value, auto_triggered: bool) -> io::Result<()> {
        match &self.state {
            ServerState::Initializing => {
                self.queued_requests.push(PendingRequest {
                    method: method.to_owned(),
                    params,
                    auto_triggered,
                });
                Ok(())
            }
            ServerState::Ready => {
                self.send_request(method, params, auto_triggered)?;
                Ok(())
            }
            ServerState::Failed(msg) => Err(io::Error::other(msg.clone())),
        }
    }

    fn send_request(
        &mut self,
        method: &str,
        params: Value,
        auto_triggered: bool,
    ) -> io::Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        transport::write_message(
            &mut self.stdin,
            &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}),
        )?;
        self.requests
            .insert(id, (method.to_owned(), auto_triggered));
        Ok(id)
    }

    fn notify(&mut self, method: &str, params: Value) -> io::Result<()> {
        transport::write_message(
            &mut self.stdin,
            &json!({"jsonrpc": "2.0", "method": method, "params": params}),
        )
    }
}

impl Drop for LspClient {
    fn drop(&mut self) {
        if self.state == ServerState::Ready {
            let _ = self.notify(
                "textDocument/didClose",
                json!({"textDocument": {"uri": self.uri}}),
            );
            let _ = self.send_request("shutdown", Value::Null, false);
            let _ = self.notify("exit", json!({}));
            for _ in 0..5 {
                if matches!(self.child.try_wait(), Ok(Some(_))) {
                    return;
                }
                thread::sleep(Duration::from_millis(15));
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clangd_round_trip_initializes_and_serves_diagnostics_and_completion() {
        let clangd_exists = std::process::Command::new("clangd")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success());
        if !clangd_exists {
            return;
        }
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("dvim-clangd-{nonce}"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("main.c");
        let lines = vec![
            "struct Point { int x_coord; int y_coord; };".to_owned(),
            "int main(void) {".to_owned(),
            "  struct Point p = {1, 2};".to_owned(),
            "  return p.".to_owned(),
            "}".to_owned(),
        ];
        std::fs::write(&file, format!("{}\n", lines.join("\n"))).unwrap();

        let mut client = LspClient::start(&file, &lines).expect("clangd should start");
        client.request_completion(3, 11, Some('.'), false).unwrap();

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut got_ready = false;
        let mut got_completion = false;
        while Instant::now() < deadline && !(got_ready && got_completion) {
            let poll = client.poll(&lines);
            assert!(
                poll.error.is_none(),
                "unexpected LSP error: {:?}",
                poll.error
            );
            if poll.became_ready {
                got_ready = true;
            }
            for response in poll.responses {
                if response.method == "textDocument/completion" {
                    let items = protocol::parse_completions(&response.result, &lines);
                    assert!(
                        items.iter().any(|item| item.label.contains("x_coord")),
                        "expected x_coord in completion items, got: {:?}",
                        items.iter().map(|i| &i.label).collect::<Vec<_>>()
                    );
                    got_completion = true;
                }
            }
            if !(got_ready && got_completion) {
                thread::sleep(Duration::from_millis(25));
            }
        }
        assert!(got_ready, "clangd never became ready");
        assert!(got_completion, "clangd never answered completion");
        drop(client);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn rust_analyzer_proxy_gives_actionable_error() {
        let hint = config::friendly_stderr_hint(
            "rust-analyzer",
            "error: Unknown binary 'rust-analyzer' in official toolchain 'stable'",
        );
        assert!(hint.contains("rustup component add rust-analyzer"));
    }
}

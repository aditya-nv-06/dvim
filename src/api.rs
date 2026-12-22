use serde_json::{json, Value};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

const BODY_LIMIT: u64 = 5 * 1024 * 1024;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub(crate) struct ApiRequest {
    pub(crate) name: String,
    pub(crate) method: String,
    pub(crate) url: String,
    pub(crate) headers: String,
    pub(crate) body: String,
    pub(crate) timeout_secs: u16,
    pub(crate) follow_redirects: bool,
    pub(crate) verify_tls: bool,
}

impl Default for ApiRequest {
    fn default() -> Self {
        Self {
            name: "New request".to_owned(),
            method: "GET".to_owned(),
            url: "https://".to_owned(),
            headers: String::new(),
            body: String::new(),
            timeout_secs: 30,
            follow_redirects: false,
            verify_tls: true,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ApiResponse {
    pub(crate) status: String,
    pub(crate) elapsed: String,
    pub(crate) size: String,
    pub(crate) content_type: String,
    pub(crate) headers: String,
    pub(crate) body: String,
    pub(crate) is_error: bool,
}

pub(crate) struct ApiTester {
    pub(crate) request: ApiRequest,
    pub(crate) saved: Vec<ApiRequest>,
    pub(crate) selected_field: usize,
    pub(crate) selected_request: usize,
    pub(crate) editing: bool,
    pub(crate) edit_value: String,
    pub(crate) response: Option<ApiResponse>,
    pub(crate) response_scroll: usize,
    pub(crate) status: String,
    rx: Option<Receiver<io::Result<ApiResponse>>>,
}

impl Default for ApiTester {
    fn default() -> Self {
        Self {
            request: ApiRequest::default(),
            saved: load_requests(),
            selected_field: 1,
            selected_request: 0,
            editing: false,
            edit_value: String::new(),
            response: None,
            response_scroll: 0,
            status: "r send · e edit · s save · n new · Tab fields".to_owned(),
            rx: None,
        }
    }
}

impl ApiTester {
    pub(crate) fn cycle_field(&mut self, direction: isize) {
        let len = 6isize;
        self.selected_field = ((self.selected_field as isize + direction + len) % len) as usize;
    }

    pub(crate) fn edit_selected(&mut self) {
        self.edit_value = match self.selected_field {
            0 => self.request.name.clone(),
            1 => self.request.url.clone(),
            2 => self.request.headers.clone(),
            3 => self.request.body.clone(),
            4 => self.request.timeout_secs.to_string(),
            _ => return,
        };
        self.editing = true;
    }

    pub(crate) fn commit_edit(&mut self) {
        let value = self.edit_value.trim().to_owned();
        match self.selected_field {
            0 => {
                self.request.name = if value.is_empty() {
                    "New request".to_owned()
                } else {
                    value
                }
            }
            1 => self.request.url = value,
            2 => self.request.headers = self.edit_value.clone(),
            3 => self.request.body = self.edit_value.clone(),
            4 => match value.parse::<u16>() {
                Ok(seconds) if (1..=300).contains(&seconds) => self.request.timeout_secs = seconds,
                _ => {
                    self.status = "Timeout must be between 1 and 300 seconds".to_owned();
                    return;
                }
            },
            _ => {}
        }
        self.editing = false;
        self.status = "Request field updated".to_owned();
    }

    pub(crate) fn cycle_method(&mut self) {
        const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];
        let index = METHODS
            .iter()
            .position(|method| *method == self.request.method)
            .unwrap_or(0);
        self.request.method = METHODS[(index + 1) % METHODS.len()].to_owned();
    }

    pub(crate) fn new_request(&mut self) {
        self.request = ApiRequest::default();
        self.response = None;
        self.response_scroll = 0;
        self.selected_request = self.saved.len();
        self.status = "Created a new unsaved request".to_owned();
    }

    pub(crate) fn load_selected(&mut self) {
        if let Some(request) = self.saved.get(self.selected_request).cloned() {
            self.request = request;
            self.response = None;
            self.response_scroll = 0;
            self.status = format!("Loaded {}", self.request.name);
        }
    }

    pub(crate) fn save(&mut self) {
        let mut requests = self.saved.clone();
        if let Some(index) = requests
            .iter()
            .position(|saved| saved.name == self.request.name)
        {
            requests[index] = self.request.clone();
            self.selected_request = index;
        } else {
            requests.push(self.request.clone());
            self.selected_request = requests.len().saturating_sub(1);
        }
        match save_requests(&requests) {
            Ok(()) => {
                self.saved = requests;
                self.status = format!("Saved {}", self.request.name);
            }
            Err(error) => self.status = format!("Save failed: {error}"),
        }
    }

    pub(crate) fn send(&mut self) {
        if self.rx.is_some() {
            self.status = "A request is already running".to_owned();
            return;
        }
        let request = self.request.clone();
        if let Err(error) = validate_request(&request) {
            self.status = format!("Request error: {error}");
            return;
        }
        self.status = format!("Sending {} {}…", request.method, request.url);
        self.response_scroll = 0;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let result = send_request(&request);
            let _ = tx.send(result);
        });
    }

    pub(crate) fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.rx = None;
                self.status = "Request worker ended unexpectedly".to_owned();
                return;
            }
        };
        self.rx = None;
        match result {
            Ok(response) => {
                self.status = format!(
                    "Response {} · {} ms · {} bytes",
                    response.status, response.elapsed, response.size
                );
                self.response = Some(response);
            }
            Err(error) => self.status = format!("Request failed: {error}"),
        }
    }
}

pub(crate) fn validate_request(request: &ApiRequest) -> io::Result<()> {
    if request.method.is_empty() {
        return Err(io::Error::other("method cannot be empty"));
    }
    if request.name.len() > 256
        || request.url.len() > 16 * 1024
        || request.headers.len() > 64 * 1024
    {
        return Err(io::Error::other(
            "request name, URL, or headers exceed their size limit",
        ));
    }
    if !request
        .method
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || b"!#$%&'*+-.^_`|~0123456789".contains(&byte))
    {
        return Err(io::Error::other(
            "method must be a valid uppercase HTTP token",
        ));
    }
    let url = expand_environment(&request.url)?;
    let parsed =
        url::Url::parse(&url).map_err(|error| io::Error::other(format!("invalid URL: {error}")))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(io::Error::other(
            "URL must use http:// or https:// and include a host",
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(io::Error::other(
            "credentials in URLs are not supported; use an Authorization header",
        ));
    }
    if !(1..=300).contains(&request.timeout_secs) {
        return Err(io::Error::other(
            "timeout must be between 1 and 300 seconds",
        ));
    }
    if request.body.len() as u64 > BODY_LIMIT {
        return Err(io::Error::other(
            "request body exceeds the 5 MiB safety limit",
        ));
    }
    let headers = parse_headers(&request.headers)?;
    if headers.iter().any(|(_, value)| value.len() > 16 * 1024) {
        return Err(io::Error::other("a header value exceeds the 16 KiB limit"));
    }
    let expanded_body = expand_environment(&request.body)?;
    if expanded_body.len() as u64 > BODY_LIMIT {
        return Err(io::Error::other(
            "expanded request body exceeds the 5 MiB safety limit",
        ));
    }
    Ok(())
}

fn send_request(request: &ApiRequest) -> io::Result<ApiResponse> {
    if !command_available("curl") {
        return Err(io::Error::other("curl is not installed or not on PATH"));
    }
    let url = expand_environment(&request.url)?;
    let headers = parse_headers(&request.headers)?;
    let temp = TempDir(temporary_dir()?);
    let header_file = temp.0.join("headers");
    let body_file = temp.0.join("body");
    let request_body_file = temp.0.join("request-body");
    let body = expand_environment(&request.body)?
        .replace("\\n", "\n")
        .replace("\\r", "\r");
    if !body.is_empty() {
        fs::write(&request_body_file, body.as_bytes())?;
    }
    let mut command = Command::new("curl");
    command.args([
        "--silent",
        "--show-error",
        "--max-filesize",
        &BODY_LIMIT.to_string(),
        "--globoff",
        "--path-as-is",
        "--proto",
        "=http,https",
        "--proto-redir",
        "=http,https",
        "--compressed",
    ]);
    command.args(["--max-time", &request.timeout_secs.to_string()]);
    command.args([
        "--connect-timeout",
        &request.timeout_secs.min(15).to_string(),
    ]);
    command.args(["--request", &request.method, "--url", &url]);
    if request.follow_redirects {
        command.args(["--location", "--max-redirs", "10"]);
    }
    if !request.verify_tls {
        command.arg("--insecure");
    }
    for (name, value) in headers {
        command.args(["--header", &format!("{name}: {value}")]);
    }
    if !body.is_empty() {
        command.args([
            "--data-binary",
            &format!("@{}", request_body_file.display()),
        ]);
    }
    command.args(["--dump-header", &header_file.display().to_string()]);
    command.args(["--output", &body_file.display().to_string()]);
    command.args([
        "--write-out",
        "%{http_code}\n%{time_total}\n%{size_download}\n%{content_type}",
    ]);
    let started = Instant::now();
    let output = command
        .output()
        .map_err(|error| io::Error::other(format!("could not start curl: {error}")))?;
    let meta = String::from_utf8_lossy(&output.stdout);
    let fields: Vec<&str> = meta.lines().collect();
    let headers_text = fs::read_to_string(&header_file).unwrap_or_default();
    let body_bytes = fs::read(&body_file).unwrap_or_default();
    let elapsed = fields
        .get(1)
        .and_then(|value| value.parse::<f64>().ok())
        .map(|seconds| format!("{:.0}", seconds * 1000.0))
        .unwrap_or_else(|| format!("{}", started.elapsed().as_millis()));
    let size = fields.get(2).copied().unwrap_or("0").to_owned();
    let content_type = fields.get(3).copied().unwrap_or("").to_owned();
    let body = display_body(&body_bytes);
    if body_bytes.len() as u64 > BODY_LIMIT {
        return Err(io::Error::other(
            "response body exceeds the 5 MiB safety limit",
        ));
    }
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(io::Error::other(if error.is_empty() {
            format!("curl failed with {}", output.status)
        } else {
            error
        }));
    }
    Ok(ApiResponse {
        status: fields
            .first()
            .copied()
            .filter(|value| !value.is_empty())
            .unwrap_or("000")
            .to_owned(),
        elapsed,
        size,
        content_type,
        headers: headers_text,
        body,
        is_error: fields
            .first()
            .and_then(|status| status.parse::<u16>().ok())
            .is_some_and(|status| status >= 400),
    })
}

fn display_body(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => {
            let preview = bytes
                .iter()
                .take(512)
                .map(|byte| format!("{byte:02x}"))
                .collect::<Vec<_>>()
                .join(" ");
            format!(
                "[binary body: {} bytes]\n{preview}{}",
                bytes.len(),
                if bytes.len() > 512 { " …" } else { "" }
            )
        }
    }
}

fn parse_headers(raw: &str) -> io::Result<Vec<(String, String)>> {
    let expanded = raw.replace("\\n", "\n");
    let mut headers = Vec::new();
    for line in expanded.lines().filter(|line| !line.trim().is_empty()) {
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| io::Error::other(format!("header must be Name: value: {line}")))?;
        let name = name.trim();
        let value = expand_environment(value.trim())?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
        {
            return Err(io::Error::other(format!("invalid header name: {name}")));
        }
        if value
            .bytes()
            .any(|byte| byte == b'\r' || byte == b'\n' || byte == 0)
        {
            return Err(io::Error::other(format!(
                "invalid newline or NUL in header {name}"
            )));
        }
        headers.push((name.to_owned(), value.to_owned()));
    }
    Ok(headers)
}

fn expand_environment(value: &str) -> io::Result<String> {
    let mut output = String::new();
    let mut remaining = value;
    while let Some(start) = remaining.find("{{") {
        output.push_str(&remaining[..start]);
        let after = &remaining[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| io::Error::other("unclosed {{ENV_VAR}} placeholder"))?;
        let name = &after[..end];
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(io::Error::other(format!(
                "invalid environment variable placeholder: {{{{{name}}}}}"
            )));
        }
        let value = std::env::var(name)
            .map_err(|_| io::Error::other(format!("environment variable {name} is not set")))?;
        output.push_str(&value);
        remaining = &after[end + 2..];
    }
    output.push_str(remaining);
    Ok(output)
}

fn command_available(command: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|path| path.join(command).is_file()))
}

fn temporary_dir() -> io::Result<PathBuf> {
    let mut path = std::env::temp_dir();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    path.push(format!(
        "dvim-api-{}-{stamp}-{}",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path)?;
    Ok(path)
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn storage_path() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("HOME is not set"))?;
    Ok(home.join(".config/dvim/api-requests.json"))
}

fn load_requests() -> Vec<ApiRequest> {
    let Ok(path) = storage_path() else {
        return Vec::new();
    };
    fs::read(path)
        .ok()
        .and_then(|data| serde_json::from_slice::<Value>(&data).ok())
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(parse_saved_request)
        .collect()
}

fn parse_saved_request(value: &Value) -> Option<ApiRequest> {
    Some(ApiRequest {
        name: value.get("name")?.as_str()?.to_owned(),
        method: value.get("method")?.as_str()?.to_owned(),
        url: value.get("url")?.as_str()?.to_owned(),
        headers: value
            .get("headers")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        body: value
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        timeout_secs: value
            .get("timeout_secs")
            .and_then(Value::as_u64)
            .unwrap_or(30)
            .clamp(1, 300) as u16,
        follow_redirects: value
            .get("follow_redirects")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        verify_tls: value
            .get("verify_tls")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    })
}

fn save_requests(requests: &[ApiRequest]) -> io::Result<()> {
    let path = storage_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let values: Vec<Value> = requests
        .iter()
        .map(|request| {
            json!({
                "name": request.name,
                "method": request.method,
                "url": request.url,
                "headers": request.headers,
                "body": request.body,
                "timeout_secs": request.timeout_secs,
                "follow_redirects": request.follow_redirects,
                "verify_tls": request.verify_tls,
            })
        })
        .collect();
    fs::write(
        path,
        serde_json::to_vec_pretty(&values).map_err(|error| io::Error::other(error.to_string()))?,
    )
}

pub(crate) fn request_field_lines(request: &ApiRequest) -> [String; 6] {
    [
        format!("Name       {}", request.name),
        format!("Address    {}", request.url),
        format!(
            "Headers    {}",
            if request.headers.is_empty() {
                "(none)"
            } else {
                &request.headers
            }
        ),
        format!(
            "Body       {}",
            if request.body.is_empty() {
                "(empty)"
            } else {
                &request.body
            }
        ),
        format!("Timeout    {} seconds", request.timeout_secs),
        format!(
            "Method     {} · redirects {} · TLS {}",
            request.method,
            if request.follow_redirects {
                "on"
            } else {
                "off"
            },
            if request.verify_tls { "on" } else { "off" }
        ),
    ]
}

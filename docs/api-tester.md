# API Tester

Dvim includes a terminal HTTP request builder for quickly exercising APIs without leaving the editor. Open it with `:api`, `:apitest`, `:request`, or press `x` on the dashboard. It requires `curl` to be available on `PATH`.

## Build and send a request

Use `j`/`k` or `Tab`/`Shift+Tab` to select a field, then `e` to edit it. `m` cycles GET, POST, PUT, PATCH, DELETE, HEAD, and OPTIONS. Press `r` or `Enter` to send. Requests run in the background, so the editor remains responsive. HTTP error statuses such as 404 and 500 are shown as responses; connection, TLS, timeout, and curl errors appear in the status line.

Headers use one `Name: value` entry per line. Since the single-line terminal editor cannot insert newlines, type `\n` between headers. The body editor also turns `\n` and `\r` into line breaks when sending. Duplicate headers are allowed. Use `{{ENV_VAR}}` in the URL, headers, or body to read an environment variable; variable names must use uppercase letters, digits, and underscores, and missing variables fail before sending. Secrets are not saved outside the request text you explicitly save.

`f` enables redirects (limited to ten hops); redirects are off by default. `v` switches TLS certificate verification; verification is enabled by default. Timeout can be set from 1 to 300 seconds. Request bodies and response bodies are limited to 5 MiB. Response headers, status, elapsed time, size, and content type are displayed; non-UTF-8 response bodies show a bounded hex preview.

The tester accepts only HTTP and HTTPS URLs with a host. URL-embedded credentials are rejected; use an `Authorization` header instead. Header names are validated as HTTP tokens, and header line breaks/NULs are rejected. Curl URL globbing is disabled and transfer protocols are restricted to HTTP(S). Temporary request/response files are removed after each request.

## Saved requests and keys

- `s`: save or update the request by name
- `n`: create a new request
- `[` / `]`: load the previous / next saved request
- `PageUp` / `PageDown`: scroll the response
- `q` / `Esc`: close the panel

Requests are stored at `~/.config/dvim/api-requests.json`. The file is created with user-default permissions under your config directory; avoid saving credentials in request URLs or request definitions if the file is shared.

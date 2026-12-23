# LSP & IntelliSense

Dvim includes built-in Tree-sitter syntax highlighting for Rust, Python, JavaScript, TypeScript/TSX, Go, C/C++, HTML, JSON, YAML, TOML, and shell scripts. It also recognizes common C++ source/header suffixes, Makefiles, PKGBUILD files, and Dockerfiles. Syntax highlighting for other languages requires a configured LSP server that provides semantic tokens. The `#RRGGBB` hex colorizer runs independently of syntax highlighting and works in any file type.

## IntelliSense Controls

- **Auto-completion**: triggers automatically in Insert mode after typing 2+ identifier characters or server trigger characters (`.`, `:`, `>`), or manually via `Ctrl+Space` / `:completion`. Falls back to buffer-word completions when no LSP is active. (`Tab`/`Enter` accept, `Up`/`Down`/`Ctrl+p`/`Ctrl+n` select, `Esc` close.)
- **Hover**: `K` or `:hover` opens scrollable multi-line hover documentation.
- **Diagnostics**: `:diagnostics` / `:diag` opens a jumpable diagnostics list (`Enter` jumps to line/column); inline `E`/`W`/`I`/`H` gutter signs and underlines appear automatically.
- **Navigation**: `:definition` / `:def` jumps to definition; `:references` / `:refs` opens an interactive references list.
- **Signature Help**: `:signature` / `:sig` shows active parameter documentation.
- **Code Actions**: `:actions` / `:codeaction` opens interactive code actions (`Enter` applies, or `:action <n>`).
- **Formatting & Rename**: `:format` / `:fmt` formats the buffer; `:rename <new_name>` renames a symbol across the workspace.
- **Semantic Tokens & Inlay Hints**: `:semantic` applies LSP semantic token colors; `:inlay` toggles inline inlay hints.
- **Status and restart**: `:lsp status` reports the active buffer's server state, `:lsp restart` restarts it, and `:lsp` starts or restarts the server. The Toolbox remains available for install logs and server availability checks.
- **Health and project setup**: `:lsp health` (or `r` on the dashboard) lists open buffers, selected servers, status, and diagnostic counts. `:project setup` writes a suggested server override to `.dvim/settings.json` for the active file's language.

## Supported Language Servers

| Category | Language / Filetypes | Server Executable |
| --- | --- | --- |
| Systems / Core | Rust (`.rs`) | `rust-analyzer` |
| Systems / Core | Go (`.go`) | `gopls` |
| Systems / Core | JS / TS / TSX (`.js`, `.ts`, `.tsx`, …) | `typescript-language-server` |
| AI / ML | Python (`.py`, `.pyi`) | `pyright-langserver`, `ruff` |
| AI / ML | Mojo (`.mojo`) | `mojo-lsp-server` |
| AI / ML / Systems | C / C++ / CUDA (`.c`, `.cpp`, `.cu`, `.cuh`, …) | `clangd` |
| DevOps | Terraform / HCL (`.tf`, `.tfvars`) | `terraform-ls` |
| DevOps | Docker (`Dockerfile`, `*.dockerfile`) | `docker-langserver` |
| DevOps | YAML / K8s / Actions (`.yaml`, `.yml`) | `yaml-language-server` |
| DevOps | Bash / Shell (`.sh`, `.bash`, `.zsh`) | `bash-language-server` |
| DevOps | TOML (`.toml`) | `taplo` |
| DevOps | JSON (`.json`, `.jsonc`) | `vscode-json-language-server` |

## Interactive LSP Manager (`:toolbox`)

Open the LSP Manager with `:toolbox`, `:tools`, `:mason`, `Alt+t`, or `t` on the dashboard:

- Shows availability (`● ready`, `▲ proxy`, `○ missing`), category, binary path/version, and active buffer counts.
- `j`/`k` select, `i`/`Enter` install in the background with live output logs, `r` restart matching buffers, `s` attach to active buffer, `d`/`x` stop server, `a`/`R` rescan, `q`/`Esc` close.
- CLI install shortcut: `:toolbox install <rust|python|ruff|typescript|go|docker|yaml|bash|toml|json>`.

Toolbox installs that can run without system privileges use Dvim's `~/.local/share/dvim` directory. npm, Go, and Taplo binaries are placed under its `bin/`; Pyright and Ruff use private virtual environments there. Dvim adds this directory, `~/.local/bin`, and common Cargo/Go user bin paths to its child-process `PATH`, so detected servers can start immediately. If an install fails, the final error is shown in the status message and the complete installer output remains in the Toolbox log.

## Custom Overrides

1. **Global override**: set `DVIM_LSP_COMMAND` (e.g. `DVIM_LSP_COMMAND="pyright-langserver --stdio"`).
2. **Per-project override**: add `.dvim/settings.json` at the project root:

```json
{
  "lsp": {
    "python": {
      "command": "pyright-langserver",
      "args": ["--stdio"]
    }
  }
}
```

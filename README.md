# Dvim

A fast, modular Rust terminal editor blending **Vim modal editing** with **Emacs commands**, built on `ratatui` and `tree-sitter`.

## Highlights

- **Tabs, Split Panes & Buffers**: recursive split panes (`Ctrl+w s/v`), independent tabpages (`gt`/`gT`, `:tabnew`, `Alt+1..9`), and a live buffer switcher (`Ctrl+x b` / `:ls`).
- **Interactive IntelliSense & LSP Manager**: non-blocking LSP client with as-you-type completion (LSP + buffer-word fallback), hover docs (`K`), jumpable diagnostics (`:diag`), code actions (`:actions`), inlay hints (`:inlay`), semantic tokens, and `:toolbox` to install/manage Core, AI/ML, and DevOps language servers.
- **Built-in Productivity**: Telescope-style `Ctrl+p` fuzzy finder with live preview, `Ctrl+b` collapsible file tree, two-pane directory browser, interactive Git UI (`:gs`), crease-style code folding (`za`/`zM`/`zR`), autopairs, `gcc`/`gc` comments, `#RRGGBB` hex colorizer, and 6 live-preview themes (`:themes`).
- **Background Jobs & Plugins**: run shell commands (`:!cmd`) or background servers (`:bg cmd`) with a live statusline indicator (`:jobs`), plus install/run Dvim, Neovim, and Emacs plugins (`:plugins`).
- **AI Chat**: chat with installed Codex, GitHub Copilot CLI, Claude Code, or OpenCode; use each provider's web login and review complete-file proposals before applying them to a buffer.
- **API Tester**: build and save HTTP requests, inspect responses, and use environment placeholders with timeout, redirect, TLS, and size controls (`:api` or dashboard `x`).

## Install & Run

```sh
# Install binary via Cargo
cargo install --path . --locked

# Or from source / GitHub
./scripts/install.sh
```

See [docs/installation.md](docs/installation.md) for source builds and per-distro package configs (`packaging/arch`, `packaging/debian`, `packaging/rpm`, `packaging/nix`, `packaging/homebrew`).

```sh
dvim                  # start on dashboard
dvim path/to/file     # open file
dvim path/to/folder   # open two-pane directory browser
```

Dvim requires a POSIX terminal (`/dev/tty`) and `stty`. Build locally without installing using `cargo build --release` or run with `cargo run -- [path]`.

## Documentation

Full guides live in [`docs/`](docs/README.md):

- [Installation & Distro Packages](docs/installation.md)
- [Keybindings & Navigation](docs/keybindings.md)
- [LSP & IntelliSense](docs/lsp-and-intellisense.md)
- [Plugins, Git & Background Jobs](docs/plugins-and-jobs.md)
- [API Tester](docs/api-tester.md)
- [Architecture & Development](docs/architecture.md)

## Quick Cheatsheet

| Action | Keys / Command |
| --- | --- |
| Find file (with preview) | `Ctrl+p` / `:find` |
| Toggle file tree | `Ctrl+b` / `:tree` |
| Split pane (horiz / vert) | `Ctrl+w s` / `Ctrl+w v` |
| Move between panes / tabs | `Ctrl+w h/j/k/l` · `gt` / `gT` |
| Completion / Hover / Diag | `Ctrl+Space` · `K` · `:diag` |
| LSP Manager / Themes | `:toolbox` · `:themes` |
| LSP health / project setup | `:lsp health` · `:project setup` |
| Recent files / plugin profiles | Dashboard `1`–`5` · `:profile save/use/off` |
| Keybinding editor | `:keymaps` · `:map x <command>` · `:unmap x` |
| AI chat / sign-in | `:ai` · `:ai auth` |
| API request builder | `:api` · dashboard `x` |
| Interactive Git UI | `:gs` / `:G` |
| Background server / Jobs | `:bg <cmd>` · `:jobs` |
| Save / Save all / Quit | `:w` · `:wa` · `:q` / `:wq` |
| Help overlay | `?` / `:h` |

## Test & Lint

```sh
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

# Dvim

Dvim is a Rust terminal editor blending Vim modal editing with Emacs commands, featuring multiple buffers, split windows/panes, Tree-sitter highlighting, and interactive LSP IntelliSense. Ratatui provides buffered, differential rendering. Markdown files get a custom terminal renderer for headings, quotes, lists, fenced code, inline code, emphasis, and links.

Tree-sitter highlighting is built in for Rust, Python, JavaScript, TypeScript, TSX, JSON, Go, C, C++, HTML, YAML, TOML, Bash, and shell scripts. LSP support includes Rust, Python, Go, C/C++, JavaScript, and TypeScript with non-blocking initialization, document synchronization, save notifications, server-to-client request handling (`workspace/configuration`, `workspace/workspaceFolders`, capability registration, progress tokens, refresh notifications), live stderr reporting, diagnostics with gutter signs and underlines, interactive completion menu, hover docs, definition, interactive references, formatting, rename, signature help, semantic tokens, inline inlay hints, and interactive code actions.

Install `rust-analyzer`, `pyright-langserver`, `gopls`, `clangd`, or `typescript-language-server` and make it available on `PATH`; Dvim starts the matching server automatically when opening a supported source file. `:lsp` restarts it and `:diagnostics` opens the interactive diagnostics list. Set `DVIM_LSP_COMMAND` to override the server command (supports arguments), or configure per-language overrides in `.dvim/settings.json`:

```json
{ "lsp": { "python": { "command": "pyright-langserver", "args": ["--stdio"] } } }
```

Use `:toolbox` to see language server status, or `:toolbox install rust|python|typescript|go` to install the matching server with rustup, pip, npm, or Go. C/C++ uses `clangd`, which must be installed with your system package manager. Dvim's third-party extension manager is `:extensions`: install with `:extensions install <git-url> [name]`, list with `:extensions`, run with `:extensions run <name> [args...]`, and remove with `:extensions remove <name>`. Extensions live under `~/.config/dvim/extensions` and must provide an executable `dvim-plugin` at the repository root.

## Install and run

```sh
cargo install --path .
dvim
dvim path/to/file
dvim path/to/folder
dvin .
```

Ensure `~/.cargo/bin` is on your `PATH`. Dvim requires a controlling POSIX terminal and `stty`. Starting `dvim` without a path opens the dashboard (`Ctrl-p` find file, `b` browse folder, `g` Git status, `t` toolbox, `e` extensions).

## Modules

- `src/main.rs`: command-line startup
- `src/buffer.rs`: buffer state, undo/redo snapshots, diagnostics/tokens/hints, and UTF-16 helpers
- `src/layout.rs`: recursive binary split layout tree for windows and panes
- `src/editor/`:
  - `mod.rs`: `Editor` state, run loop, and active accessors
  - `buffers.rs`: file/directory/output buffer lifecycle, saving, and `:wa`
  - `windows.rs`: tabpages, split panes, directional focus, and resizing
  - `commands.rs`: Ex (`:`) and `M-x` command dispatcher
  - `keys.rs`: Normal, Insert, Visual, Command, Browser, Dashboard, and Overlay key handling
  - `edits.rs`: text editing, motions, yank/paste, search, folding, and undo/redo
  - `intellisense.rs`: multi-buffer LSP polling, completion acceptance, code actions, and workspace edits
- `src/lsp/`:
  - `mod.rs`: non-blocking `LspClient`, JSON-RPC dispatch, and server-to-client request handling
  - `config.rs`: server resolution, project root detection, and friendly error hints
  - `protocol.rs`: parsing for hover, completions, signature help, diagnostics, locations, actions, semantic tokens, and inlay hints
  - `transport.rs`: `Content-Length` stdio framing and live line-by-line stderr capture
- `src/folds.rs`: crease.nvim-style brace, heading, and indentation fold detection
- `src/jobs.rs`: non-blocking shell & background server job manager
- `src/theme.rs`: built-in colorschemes (`catppuccin`, `tokyo-night`, `gruvbox`, `dracula`, `nord`, `light`)
- `src/view/`:
  - `mod.rs`: tab/buffer bar, Git branch & theme badges, pane layout orchestration
  - `pane.rs`: per-pane rendering with crease-style fold bars, diagnostic signs/underlines, inline inlay hints, and themed mode pills
  - `dashboard.rs`: themed start dashboard
  - `picker_ui.rs`: Telescope-style `Ctrl+p` file picker with live syntax-highlighted preview
  - `markdown.rs`: themed Markdown block and inline styling
  - `toolbox_ui.rs`: interactive Mason-style LSP Manager / Toolbox modal with live install logs
  - `overlays.rs`: theme switcher, completion popup, hover, diagnostics, references, actions, buffer switcher, and help
- `src/syntax.rs`: Tree-sitter grammars and highlighting
- `src/input.rs`: terminal key decoding (including `Ctrl+Space`, `PageUp`/`PageDown`, and `Alt+x`)
- `src/picker.rs`: Git-aware file index and fuzzy matching
- `src/clipboard.rs`: desktop clipboard adapters with internal-register fallback
- `src/git.rs`: Git status and diff commands
- `src/toolbox.rs`: language-server setup and availability
- `src/extensions.rs`: third-party command extension management
- `src/terminal.rs`: raw terminal mode and Ratatui backend

## Keys

### Tabs, Windows, Panes & Buffers
- `gt` / `gT`: next / previous tab (switches buffers when only 1 tab is open)
- `:tabnew [file]` / `Ctrl+x t`: open a new tab; `:tabn` / `:tabp`: next / previous tab; `:tab <n>`: jump to tab; `:tabc` / `:tabo`: close / keep only current tab
- `Alt+1..9`: jump directly to tab 1..9 (or buffer 1..9 when only 1 tab is open)
- `Ctrl+w T`: move the active pane into a new tab
- `Ctrl+w s` / `:sp [file]` / `Ctrl+x 2`: horizontal split
- `Ctrl+w v` / `:vsp [file]` / `Ctrl+x 3`: vertical split
- `Ctrl+w h/j/k/l` / `Alt+h/j/k/l` / `Ctrl+w arrows`: move focus between panes
- `Ctrl+w w` / `Ctrl+x o`: cycle active pane; `Ctrl+w p`: jump to previously active pane
- `Tab` / `Shift+Tab` (Normal mode): cycle panes when split, or buffers when single-pane
- `Ctrl+w q` / `:close` / `Ctrl+x 0`: close active pane
- `Ctrl+w o` / `:only` / `Ctrl+x 1`: close all other panes
- `Ctrl+w +`/`-`/`<`/`>`/`=`: resize or equalize panes
- `[b` / `]b` / `Alt+[` / `Alt+]`: previous / next buffer
- `Ctrl+x b` / `:ls` / `:buffers`: interactive buffer switcher (`Enter` switch, `d` close)
- `:bn` / `:bp` / `:b <id|name>`: switch buffers; `:bd` / `Ctrl+x k`: close buffer; `:enew`: new scratch buffer

### Themes & Code Folding (Crease-style)
- `:themes` / `:theme <name>`: live theme switcher (`catppuccin`, `tokyo-night`, `gruvbox`, `dracula`, `nord`, `light`)
- `za` / `zc` / `zo`: toggle / close / open fold at cursor (brace blocks, Markdown headings, Python/YAML indentation)
- `zM` / `zR`: close all / open all folds
- `zf` (Visual mode): fold selected range

### IntelliSense & LSP Manager (Toolbox)
- `:toolbox` / `:tools` / `:mason` / `Alt+t` (or `t` on dashboard): interactive LSP Manager UI with status badges (`ready`, `proxy`, `missing`), category (`Systems`, `AI / ML`, `DevOps`), detected version/binary path, running buffer count, and streaming install log (`j/k` select, `i`/`Enter` background install, `r` restart, `s` start active buffer, `d` stop, `a` rescan, `q`/`Esc` close)
- Supported DevOps & AI LSPs: `pyright-langserver`, `ruff`, `mojo-lsp-server`, `clangd` (C/C++/CUDA), `terraform-ls`, `docker-langserver`, `yaml-language-server`, `bash-language-server`, `taplo`, `vscode-json-language-server`, `rust-analyzer`, `gopls`, `typescript-language-server`
- `Ctrl+Space` (or typing trigger characters like `.`, `:`, `>`): interactive completion menu (`Tab`/`Enter` accept, `Up`/`Down`/`Ctrl+p`/`Ctrl+n` select, `Esc` close)
- `K` / `:hover`: scrollable multi-line hover documentation
- `:diagnostics` / `:diag`: interactive diagnostics popup (`Enter` jumps to line/column); inline `E`/`W`/`I`/`H` gutter signs and underlines
- `:definition` / `:def`: jump to definition
- `:references` / `:refs`: interactive references list (`Enter` jumps to file/line)
- `:signature`: signature help popup with active parameter docs
- `:actions` / `:codeaction`: interactive code actions list (`Enter` applies; `:action <n>` also supported)
- `:format` / `:fmt`: format buffer; `:rename <name>`: rename symbol
- `:semantic`: semantic token highlighting; `:inlay`: toggle inline inlay hints
- `:lsp`: restart buffer's language server

### Shell Commands & Background Servers
- `:!<cmd>` / `:sh <cmd>`: run a shell command asynchronously and stream live output into a `[shell: ...]` buffer
- `:bg <cmd>` / `:serve <cmd>` / `:!<cmd> &`: run a long-lived process (e.g. an API server like `:bg cargo run` or `:bg python3 -m http.server 8000`) in the background with a live spinner badge in the statusline
- `:jobs`: interactive Jobs Manager (`j`/`k` select, `Enter` open live output, `x` kill, `c` clear finished, `q`/`Esc` close)

### Plugins (Dvim, Neovim & Emacs)
- `:plugins` / `:extensions` / `:ext` (or `e` on dashboard): interactive plugin manager (`i` install, `Enter`/`r` run, `d`/`x` remove)
- `:plugins install <git-url|owner/repo> [name]` (or `:nvim install ...` / `:emacs install ...`): installs native `dvim-plugin`, Neovim (`.lua`/`.vim`), or Emacs (`.el`) plugins into `~/.config/dvim/extensions`
- `:plugins run <name> [args]` / `:nvim <name> [cmd]` / `:emacs <name> [elisp]`: runs the plugin against the current file via `dvim-plugin`, headless `nvim`, or batch `emacs`

### Editing & Navigation
- `i`, `a`, `A`, `I`, `o`, `O`, `Esc`: insert modes
- `h`, `j`, `k`, `l`, `w`, `b`, `e`, `0`, `^`, `$`, `gg`, `G`, `PageUp`/`PageDown`: navigate
- `x`, `dd`, `dw`, `yy`, `yw`, `p`, `P`, `v`/`V`, `u`, `Ctrl+r`: edit, visual select, yank/paste, undo/redo
- `/pattern`, `n`, `N`: search
- `Ctrl+a/e/b/f/n/p/k/u/w/y`: Emacs editing in insert mode
- `Ctrl+x Ctrl+s`, `Ctrl+x Ctrl+c`: save and quit
- `Alt+x` or `Ctrl+w x`: command palette (`M-x`)
- `Ctrl+p` or `:find`: fuzzy file finder
- `:gs` / `:gd`: Git status / diff (opens in dedicated read-only output buffer)
- `:w`, `:wa`/`:wall`, `:e file`, `:q`, `:q!`, `:wq`, `:qa`, `:qa!`, `:wqa`: file and quit commands
- `?`, `:h`, or `:help`: help overlay

Build and test with `cargo test`.
# dvim

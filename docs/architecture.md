# Architecture & Development

## Module Layout

- `src/main.rs`: CLI entry point
- `src/buffer.rs`: `Buffer` state, undo/redo snapshots, word completions, diagnostics/tokens/hints, UTF-16 helpers
- `src/layout.rs`: `Tab`, `Window`, and recursive binary `LayoutNode` split tree
- `src/folds.rs`: brace, Markdown heading, and indentation fold detection
- `src/theme.rs`: built-in colorschemes (`catppuccin`, `tokyo-night`, `gruvbox`, `dracula`, `nord`, `light`)
- `src/jobs.rs`: non-blocking shell & background server `JobManager`
- `src/tree.rs`: expandable `FileTree` state
- `src/picker.rs`: Git-aware fuzzy file index, match indices, and preview/badge helpers
- `src/syntax.rs`: Tree-sitter grammars and highlighting
- `src/git.rs`: Git repository detection, status parsing, diffs, staging, and commits
- `src/toolbox.rs`: LSP availability scanner and background installer
- `src/extensions.rs`: Dvim, Neovim, and Emacs plugin detection, installation, and execution
- `src/input.rs`: terminal key decoding (`Ctrl+Space`, `Alt+<key>`, `BackTab`, `PageUp`/`PageDown`, UTF-8)
- `src/clipboard.rs`: desktop clipboard adapters (`wl-copy`, `xclip`, `xsel`) with register fallback
- `src/terminal.rs`: raw terminal mode and Ratatui backend
- `src/editor/`:
  - `mod.rs`: `Editor` state, event loop, and active accessors
  - `buffers.rs`: file/directory/output buffer lifecycle, scratch reuse, `:wa`, and saving
  - `windows.rs`: tabpages, split panes, directional focus, and resizing
  - `commands.rs`: Ex (`:`) and `M-x` command dispatcher
  - `keys.rs`: Normal, Insert, Visual, Command, Tree, Browser, Dashboard, and Overlay input handling
  - `edits.rs`: editing, motions, autopairs, comments (`gcc`/`gc`), folding, search, and undo/redo
  - `intellisense.rs`: multi-buffer LSP polling, auto-completion, code actions, and workspace edits
- `src/lsp/`:
  - `mod.rs`: non-blocking `LspClient`, JSON-RPC dispatch, and server-to-client request handling
  - `config.rs`: server resolution, project root detection, and friendly error hints
  - `protocol.rs`: parsing for hover, completions, signature help, diagnostics, locations, actions, semantic tokens, and inlay hints
  - `transport.rs`: `Content-Length` stdio framing and live stderr capture
- `src/view/`:
  - `mod.rs`: tab/buffer bar, Git branch & theme badges, tree/pane layout orchestration
  - `pane.rs`: per-pane rendering, fold bars, hex colorizer, conflict markers, diagnostic signs/underlines, inlay hints, and lualine-style status bar
  - `browser_ui.rs`: two-pane directory browser with badges, sizes, and syntax-highlighted preview
  - `git_ui.rs`: interactive Git status, live diff preview, staging, and commit UI
  - `dashboard.rs`: themed start dashboard
  - `picker_ui.rs`: Telescope-style `Ctrl+p` file picker with live preview
  - `tree_ui.rs`: collapsible left-hand file tree sidebar
  - `markdown.rs`: themed Markdown block and inline styling
  - `toolbox_ui.rs`: interactive Mason-style LSP Manager modal
  - `overlays.rs`: theme switcher, jobs manager, plugin manager, completion popup, hover, diagnostics, references, actions, buffer switcher, and help

## Testing & CI

```sh
cargo fmt --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
cargo build --release
```

GitHub Actions CI is configured in `.github/workflows/ci.yml`.

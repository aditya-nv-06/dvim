# Keybindings & Navigation

## Tabs, Panes, Windows & Buffers

### Tabs
- `gt` / `gT`: next / previous tab (switches buffers when only 1 tab is open)
- `:tabnew [file]` / `Ctrl+x t`: open a new tab
- `:tabn` / `:tabp` / `:tab <n>`: cycle or jump to tab `n`
- `:tabc` / `:tabo`: close current tab / keep only current tab
- `Alt+1..9`: jump directly to tab `1..9` (or buffer `1..9` when 1 tab is open)
- `Ctrl+w T`: move the active pane into a new tab

### Split Panes / Windows
- `Ctrl+w s` / `:sp [file]` / `Ctrl+x 2`: horizontal split
- `Ctrl+w v` / `:vsp [file]` / `Ctrl+x 3`: vertical split
- `Ctrl+w h/j/k/l` or `Alt+h/j/k/l` or `Ctrl+w <arrows>`: focus pane
- `Ctrl+w w` / `Ctrl+x o`: cycle active pane; `Ctrl+w p`: previous pane
- `Tab` / `Shift+Tab` (Normal mode): cycle panes when split, or buffers when single-pane
- `Ctrl+w q` / `:close` / `Ctrl+x 0`: close active pane
- `Ctrl+w o` / `:only` / `Ctrl+x 1`: close all other panes
- `Ctrl+w +`/`-`/`<`/`>`/`=`: resize or equalize panes

### Buffers
- `[b` / `]b` / `Alt+[` / `Alt+]`: previous / next buffer
- `Ctrl+x b` / `:ls` / `:buffers`: interactive buffer switcher (`Enter` switch, `d` close)
- `:bn` / `:bp` / `:b <id|name>`: switch buffers
- `:bd` / `:bd!` / `Ctrl+x k`: close buffer
- `:enew`: open a new scratch buffer

---

## File Navigation & Sidebars

## API Tester

- Open with `:api`, `:apitest`, `:request`, or `x` on the dashboard.
- `j`/`k` or `Tab`/`Shift+Tab` selects request fields; `e` edits the selected field; `m` cycles common HTTP methods; `r`/`Enter` sends.
- `s` saves or updates by request name, `n` creates a new request, `[`/`]` loads saved requests, `f` toggles redirects, and `v` toggles TLS verification. `PageUp`/`PageDown` scroll the response.
- See [API Tester](api-tester.md) for request syntax and limits.

- `Ctrl+p` / `:find` / `Ctrl+x f`: Telescope-style fuzzy file finder with live syntax-highlighted preview (`Enter` open, `Ctrl+v` vsplit, `Ctrl+s` split)
- `Ctrl+b` / `:NvimTreeToggle` / `:tree`: toggle left-hand file tree sidebar (`Ctrl+w e` / `:NvimTreeFocus` to focus)
  - Tree keys: `j`/`k` move, `Enter`/`l` expand or open, `h`/`Backspace` collapse/parent, `r` refresh, `q`/`Ctrl+b` close
- `dvim <folder>` or `:e <folder>` or `b` on dashboard: two-pane directory browser with file badges, sizes, and live preview
  - Browser keys: `j`/`k` move, `Enter`/`l` open, `h`/`Backspace` parent, `r` refresh, `q`/`Esc` close

---

## Editing, Folding & Themes

### Vim & Emacs Editing
- `i`, `a`, `A`, `I`, `o`, `O`, `Esc`: insert modes (with automatic bracket/quote autopairs)
- `h`, `j`, `k`, `l`, `w`, `b`, `e`, `0`, `^`, `$`, `gg`, `G`, `PageUp`/`PageDown`: motions
- `x`, `dd`, `dw`, `yy`, `yw`, `p`, `P`, `v`/`V`, `u`, `Ctrl+r`: edit, visual select, yank/paste (system clipboard via `wl-copy`/`xclip`/`xsel` with internal register fallback), undo/redo
- `gcc` (Normal) / `gc` (Visual): toggle language-aware line comments
- `/pattern`, `n`, `N`, `:nohl`: search (highlights all matches in the active pane)
- `:filter <pattern>` / `:filter! <pattern>` (`:vfilter`): keep or exclude matching lines in the buffer (`u` to undo)
- `:occur <pattern>` / `:grep <pattern>`: open an interactive list of matching lines (`Enter` jumps to line)
- `Ctrl+a/e/b/f/n/p/k/u/w/y`: Emacs shortcuts in Insert mode
- `Alt+x` or `Ctrl+w x`: `M-x` command palette
- `:w`, `:wa`/`:wall`, `:e <file>`, `:q`, `:q!`, `:wq`, `:qa`, `:qa!`, `:wqa`: file and quit commands
- `:formatonsave`: toggle automatic LSP formatting on `:w`

### Code Folding (Crease-style)
- `za` / `zc` / `zo`: toggle / close / open fold at cursor (brace blocks, Markdown headings, Python/YAML indentation)
- `zM` / `zR`: close all / open all folds
- `zf` (Visual mode): fold selected range

### Themes
- `:themes`: live-preview theme switcher (`catppuccin`, `tokyo-night`, `gruvbox`, `dracula`, `nord`, `light`)
- `:theme <name>`: apply a theme directly

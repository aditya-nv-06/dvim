# Plugins, Git & Background Jobs

## Plugins (`Dvim`, `Neovim`, `Emacs`)

Dvim manages third-party plugins under `~/.config/dvim/extensions` and supports three plugin types:

- **Dvim (`DVIM`)**: repositories with an executable `dvim-plugin` at the root (receives `DVIM_CURRENT_FILE` and arguments).
- **Neovim (`NVIM`)**: repositories with `lua/`, `plugin/`, `*.nvim`, or `vim-*` layouts, loaded in isolated headless `nvim` with sibling plugin paths.
- **Emacs (`EMACS`)**: repositories with `.el` files (root or `lisp/`), loaded in isolated batch `emacs` with package and autoload paths.

Neovim and Emacs plugins are host-editor code. Dvim can check that their entrypoint loads and run explicit host-editor commands, but it does not implement their editor UI APIs or expose their interactive features inside Dvim. The manager shows this compatibility boundary for the selected plugin.

### Commands & Manager UI
- `:plugins` / `:extensions` / `:ext` (or `e` on dashboard): opens the interactive Plugin Manager (`i` install, `Enter`/`r` run, `d`/`x` remove, `q`/`Esc` close).
- `:plugins install <git-url|owner/repo> [name]` (also `:nvim install ...` / `:emacs install ...`): clones a repository (`owner/repo` expands to GitHub HTTPS).
- `:plugins run <name> [args...]` / `:nvim <name> [cmd]` / `:emacs <name> [elisp]`: loads a plugin in its host editor, then runs optional host-editor commands against the current file and streams output to `[plugin:<name>]`.
- `:plugins remove <name>`: uninstalls a plugin.
- `c` checks the selected plugin for upstream commits; `U` updates it. `:plugins check/update <name|all>` checks or fast-forward updates Dvim-managed Git checkouts.
- `:profile save <name>` saves the currently visible plugin set, `:profile use <name>` activates it, and `:profile off` shows all installed plugins again. `p` on the dashboard opens the profile command prompt.

---

## Interactive Git UI

Git features automatically activate only inside repositories initialized with `.git`.

- `:gs` / `:G` / `:Git` / `:git status` (or `g` on dashboard): opens the interactive two-pane Git UI:
  - Header shows branch (`⎇ <branch>`) and staged / modified / untracked counts.
  - Left pane lists changed files with status badges (`M `, `A `, `D `, `??`).
  - Right pane shows live colorized diffs (or file previews for untracked files).
  - Keys: `j`/`k` select, `s`/`Space` stage/unstage, `a` stage all, `u` unstage all, `c` commit (prompts for message), `J`/`K` scroll diff, `Enter` open file, `r` refresh, `q`/`Esc` close.
- `:gd` / `:git diff`: opens a colorized working-tree diff buffer.
- Conflict markers (`<<<<<<<`, `=======`, `>>>>>>>`) are highlighted directly in editor panes.

---

## Shell Commands & Background Servers

- `:!<cmd>` / `:sh <cmd>`: runs `<cmd>` asynchronously via `sh -c` and streams live stdout/stderr into a `[shell: ...]` output buffer.
- `:bg <cmd>` / `:serve <cmd>` / `:!<cmd> &`: runs a long-lived process (such as an API server, e.g. `:bg cargo run` or `:bg python3 -m http.server 8000`) in the background. Running jobs display an animated spinner badge in the statusline.
- `:jobs`: opens the interactive Jobs Manager (`j`/`k` select, `Enter` open output buffer, `x`/`K` kill running process, `c` clear finished, `q`/`Esc` close).

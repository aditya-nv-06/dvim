# Dvim Lua Plugin API

Dvim loads a plugin's `dvim-plugin.lua` file with `lua` or `luajit`. This is a Dvim API for ported plugins; it does not emulate Neovim's `vim.*` API.

## Plugin layout

```text
my-plugin/
└── dvim-plugin.lua
```

Install it with `:plugins install <git-url|owner/repo> [name]`, then run it with `:plugins run <name> <command> [args...]`. A Dvim keymap can invoke the same command, for example `:map x plugins run my-plugin trim`.

## API v1

- `dvim.api_version`: API version (`1`).
- `dvim.args`: arguments passed after the plugin name. The first item is the plugin command.
- `dvim.current_file`: active file path, or `nil` for a scratch buffer.
- `dvim.plugin_root`: plugin checkout path.
- `dvim.get_text()`: return the active Dvim buffer text and an optional error.
- `dvim.set_text(text)`: replace the active Dvim buffer text. Dvim marks the buffer modified and adds an undo step.
- `dvim.read_file(path)`: read a file and return its text, or `nil, error`.
- `dvim.write_file(path, text)`: write text to a file and return `true`, or `nil, error`.
- `dvim.notify(message)`: add a message to the plugin output buffer.

`dvim.get_text()` and `dvim.set_text()` work on the in-memory active buffer, including unsaved edits. `dvim.write_file()` writes directly to disk; use `dvim.set_text()` when changing the active buffer.

## Example

```lua
local command = dvim.args[1]

if command == "trim" then
  local text, err = dvim.get_text()
  assert(text, err)

  local trimmed = text:gsub("[ \t]+\n", "\n"):gsub("[ \t]+$", "")
  assert(dvim.set_text(trimmed))
  dvim.notify("Trimmed trailing whitespace")
else
  dvim.notify("Usage: :plugins run my-plugin trim")
end
```

Lua plugins run in a separate process for each invocation. Their Lua globals do not persist between runs; store persistent plugin state in files under `dvim.plugin_root` if needed.

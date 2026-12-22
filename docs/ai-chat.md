# AI Chat

Dvim provides a chat panel for installed Codex, GitHub Copilot CLI, Claude Code, and OpenCode CLIs. Open it with `:ai` or `a` on the dashboard. The AI Auth panel is available with `:ai auth` or `A` on the dashboard.

## Setup and sign-in

Install the provider CLI you want to use and make sure it is on Dvim's `PATH`. In AI Auth, select the provider and press Enter. Dvim returns the terminal to normal mode and runs that provider's own login flow, which can open a browser or ask for a device code. The provider CLI stores its own credentials; Dvim does not read or copy tokens.

## Chat and buffer edits

- Press Tab or Left/Right to choose a provider, type a prompt, and press Enter to send it.
- Dvim includes the active buffer in the request and asks for a complete file in a fenced code block when code changes are requested.
- Press `a` with an empty input to apply the proposed block to the target buffer. Dvim records an undo snapshot; use `u` to undo or `:w` to save.
- The provider runs in text-only/read-only mode. Dvim applies only the returned block and does not let the model write project files directly.

Provider commands used by the auth panel are `codex login`, `copilot login`, `claude auth login`, and `opencode auth login`.

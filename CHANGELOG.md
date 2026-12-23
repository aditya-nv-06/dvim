# Changelog

## 0.2.4

- Accept GitHub Actions secrets named `token` or `CARGO_REGISTRY_TOKEN` for crates.io publishing.

## 0.2.3

- Fail early with an actionable message when the crates.io publish token is missing.

## 0.2.2

- Load Neovim plugin startup scripts from `plugin/` and `after/plugin/` while smoke-loading detected Lua modules.
- Combine Neovim runtime paths and startup commands so installations with many plugins stay within Neovim's command-line limits.
- Validate Git repositories with `git rev-parse`, avoiding false positives from unrelated or incomplete `.git` paths.
- Clarify that built-in Tree-sitter syntax highlighting supports a defined language set, while hex color highlighting works in any file type.

## 0.2.1

- See Git history for changes.

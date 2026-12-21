#!/usr/bin/env sh
set -eu

REPO_URL="${DVIM_REPO_URL:-https://github.com/aditya-nv-06/dvim.git}"

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo is required. Install Rust via https://rustup.rs" >&2
  exit 1
fi

if [ -f "Cargo.toml" ] && grep -q '^name = "dvim"' Cargo.toml; then
  echo "Installing dvim from local source..."
  cargo install --path . --locked --force
else
  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "$TMP_DIR"' EXIT INT TERM
  echo "Cloning dvim from $REPO_URL..."
  git clone --depth 1 "$REPO_URL" "$TMP_DIR/dvim"
  cd "$TMP_DIR/dvim"
  cargo install --path . --locked --force
fi

echo "Installed dvim to $(command -v dvim || echo "$HOME/.cargo/bin/dvim")"

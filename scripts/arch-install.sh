#!/usr/bin/env bash
set -euo pipefail

echo "==> Installing runtime dependencies (Wayland clipboard + optional auto-paste)..."
if command -v pacman >/dev/null 2>&1; then
  sudo pacman -S --needed --noconfirm wl-clipboard wtype
fi

echo "==> Building clipkey (release)..."
cargo build --release

echo "==> Installing binary to /usr/local/bin/clipkey..."
sudo install -Dm755 target/release/clipkey /usr/local/bin/clipkey

echo "==> Done! Start daemon with: clipkey daemon"
echo "    Open TUI with:         clipkey ui"

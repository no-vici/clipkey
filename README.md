<p align="center">
  <img src="assets/clipkey.svg" alt="clipkey logo" width="96" />
</p>

# clipkey

Minimal, keyboard-first clipboard manager for Linux (Wayland) and macOS with Vim keybindings.

## Features
- **Single binary** (`clipkey daemon` + `clipkey ui`) with Unix Domain Socket IPC (`/tmp/clipkey.sock`).
- **Zero bloat:** No GUI toolkit, no tray icon, daemon RAM < 15MB, instant TUI startup.
- **Text & Images:** Supports plain text, PNG, and JPEG with Blake3 deduplication.
- **Vim-first TUI:** `j`/`k`/`g`/`G`, fuzzy search (`/`), tabs (`1`–`4` / `Tab`: All, Pinned, Images, Text), quick filters (`:pin`, `:img`, `:txt`), pin (`p`), edit in `$EDITOR` (`e`), delete (`d`), clear unpinned (`D`), and auto-paste (`P` or `--paste`).
- **Privacy:** Skips `x-kde-passwordManagerHint` entries and supports `--ignore-regex`.

## Quick Start

```sh
# Start background daemon
clipkey daemon [--max-items 500] [--ignore-regex PATTERN]...

# Open TUI selector
clipkey ui [--limit 500] [--paste]
```

## Floating Window Setup (Hyprland / Sway)

Since `clipkey ui` is a terminal UI, bind a global shortcut to open it in a floating terminal (e.g. `foot`):

### Hyprland (`hyprland.conf`)
```ini
windowrulev2 = float, class:^(clipkey)$
windowrulev2 = size 800 500, class:^(clipkey)$
windowrulev2 = center, class:^(clipkey)$
bind = SUPER, V, exec, foot --app-id clipkey -e clipkey ui --paste
```

### Sway (`config`)
```ini
for_window [app_id="clipkey"] floating enable, resize set 800 500, move position center
unbindsym $mod+v
bindsym $mod+v exec foot --app-id clipkey -e clipkey ui --paste
```

## macOS (ClipkeyBar + Terminal)
- **Menu bar app (`ClipkeyBar.app`):** Lightweight native Swift/AppKit menu bar client (`macos/ClipkeyBar/`) that talks to `clipkey daemon` over `/tmp/clipkey.sock`.
- **Terminal popup:** Use WezTerm (`wezterm start --always-new-process -- clipkey ui`), Alacritty, or iTerm2 Hotkey Window.

See [MANUAL.md](MANUAL.md) or [docs/manual.tex](docs/manual.tex) (compile with `context docs/manual.tex`) for full documentation.

# Changelog

All notable changes to this project will be documented in this file.

## [0.1.0] - 2026-12-05

### Added
- Single-binary client–daemon architecture (`clipkey daemon` + `clipkey ui`) over Unix Domain Socket (`/tmp/clipkey.sock`).
- Persistent SQLite history (`rusqlite` bundled) with Blake3 deduplication and configurable `--max-items` pruning.
- Linux Wayland clipboard support (`wl-clipboard-rs` + `wl-copy` fallback) for plain text, PNG, and JPEG, plus `x-kde-passwordManagerHint` privacy filtering and `--ignore-regex`.
- macOS platform stub ready for extension.
- Vim-first Ratatui TUI with fuzzy search (`nucleo-matcher`), tabs (`1:All`, `2:Pinned`, `3:Images`, `4:Text`), quick filters (`:pin`, `:img`, `:txt`), pin (`p`), `$EDITOR` editing (`e`), delete (`d`), clear unpinned (`D`), dim item numbering, and auto-paste (`P` / `--paste` via `wtype`).
- ConTeXt Lua manual (`docs/manual.tex`), `MANUAL.md`, `scripts/arch-install.sh`, `scripts/generate-codebase.sh`, SVG logo (`assets/clipkey.svg`), and GitHub Actions release workflow.

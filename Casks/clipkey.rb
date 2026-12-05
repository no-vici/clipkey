cask "clipkey" do
  version "0.1.0"
  sha256 "bc3a1ed0c01ec79b4a36c5f3bb22d1395df3b17396636660acb94dcf325da69f"

  url "https://github.com/no-vici/clipkey/releases/download/v#{version}/clipkey-macos-universal.dmg"
  name "clipkey"
  desc "Minimal, keyboard-first clipboard manager for Wayland and macOS"
  homepage "https://github.com/no-vici/clipkey"

  app "ClipkeyBar.app"
  binary "clipkey"
end

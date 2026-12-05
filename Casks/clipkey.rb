cask "clipkey" do
  version "0.1.0"
  sha256 :no_check

  url "https://github.com/no-vici/clipkey/releases/download/v#{version}/clipkey-macos-universal.dmg"
  name "clipkey"
  desc "Minimal, keyboard-first clipboard manager for Wayland and macOS"
  homepage "https://github.com/no-vici/clipkey"

  app "ClipkeyBar.app"
  binary "clipkey"
end

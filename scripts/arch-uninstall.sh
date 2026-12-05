#!/usr/bin/env bash
set -euo pipefail

echo "Removing manual clipkey installation from /usr/local..."
sudo rm -f /usr/local/bin/clipkey
sudo rm -rf /usr/local/share/clipkey

echo "Done."

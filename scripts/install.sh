#!/usr/bin/env bash
# Installs LIGHTNING Browser for the current user under ~/.local (no sudo required).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
BIN_SRC="${1:-$ROOT_DIR/target/release/lightning-browser}"
PREFIX="${HOME}/.local"
BIN_DIR="${PREFIX}/bin"
APP_DIR="${PREFIX}/share/applications"
ICON_DIR="${PREFIX}/share/icons/hicolor/scalable/apps"

if [[ ! -x "$BIN_SRC" ]]; then
  echo "Release binary not found: $BIN_SRC"
  echo "Run: cargo build --release --features gui"
  exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$BIN_SRC" "$BIN_DIR/lightning-browser"
install -m 644 "$ROOT_DIR/assets/lightning-browser.svg" "$ICON_DIR/lightning-browser.svg"
install -m 644 "$ROOT_DIR/assets/lightning-browser.desktop" "$APP_DIR/lightning-browser.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${PREFIX}/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed LIGHTNING Browser:"
echo "  Binary : $BIN_DIR/lightning-browser"
echo "  Icon   : $ICON_DIR/lightning-browser.svg"
echo "  Desktop: $APP_DIR/lightning-browser.desktop"

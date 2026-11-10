#!/usr/bin/env bash
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "$0")" && pwd)"

echo "Building adi2-dbus-service..."
cd "$PROJECT_DIR/adi2-dbus-service"
nix-shell -p cargo pkg-config alsa-lib --run 'cargo build --release'

mkdir -p "$HOME/.local/bin"
cp "$PROJECT_DIR/adi2-dbus-service/target/release/adi2-dbus-service" "$HOME/.local/bin/"

echo "Installing systemd user service..."
mkdir -p "$HOME/.config/systemd/user"
cp "$PROJECT_DIR/adi2-dbus.service" "$HOME/.config/systemd/user/"
systemctl --user daemon-reload
systemctl --user enable --now adi2-dbus.service || true

echo "Installing GNOME extension..."
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/adi2-dac-fs@tfritsche11.github.io"
rm -rf "$EXT_DIR"
cp -r "$PROJECT_DIR/adi2-dac-fs@tfritsche11.github.io" "$EXT_DIR"

echo "Enabling extension..."
gnome-extensions enable adi2-dac-fs@tfritsche11.github.io || true

echo "Done. Log out and back in if the indicator does not appear."

#!/bin/bash
# Builds Apirils and installs it for the current user, with a menu entry and icon.
# Usage: packaging/install-linux.sh            (installs under ~/.local)
#        PREFIX=/usr/local sudo -E packaging/install-linux.sh   (system-wide)
set -euo pipefail
cd "$(dirname "$0")/.."

PREFIX="${PREFIX:-$HOME/.local}"
BIN="$PREFIX/bin/apirils"

cargo build --release

# install(1) writes a new file, so replacing the binary is safe while Apirils is open
# (a signal would kill it before it saves its draft); the new version runs from next start.
install -Dm755 target/release/apirils "$BIN"
for s in 32 64 128 256 512; do
    dir="$PREFIX/share/icons/hicolor/${s}x${s}/apps"
    mkdir -p "$dir"
    if command -v magick >/dev/null; then
        magick packaging/icon.png -resize ${s}x${s} "$dir/apirils.png"
    elif command -v convert >/dev/null; then
        convert packaging/icon.png -resize ${s}x${s} "$dir/apirils.png"
    else
        cp packaging/icon.png "$dir/apirils.png"
    fi
done

# StartupWMClass matches the app_id set in src/main.rs, so docks/taskbars group the window
# with this entry and show its icon.
install -Dm644 /dev/stdin "$PREFIX/share/applications/apirils.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Apirils
GenericName=API Client
Comment=API client ringan
Exec=$BIN
Icon=apirils
Terminal=false
Categories=Development;
StartupWMClass=apirils
EOF

# Make the menu pick up the new entry and icon now instead of at next login.
command -v update-desktop-database >/dev/null && update-desktop-database -q "$PREFIX/share/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
touch "$PREFIX/share/applications"

pgrep -x apirils >/dev/null && echo "Apirils is open; the new version starts the next time you open it."
echo "Installed: $BIN"
case ":$PATH:" in *":$PREFIX/bin:"*) ;; *) echo "Note: $PREFIX/bin is not on PATH; the menu entry works regardless." ;; esac

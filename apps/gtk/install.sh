#!/bin/sh
# Installs the Rattleboard app for this user: `rattleboard-app`, a desktop entry and the icon.
# It needs the `rattleboard` command of the same version in the same place, and GTK 4.12 to build.
set -eu
cd "$(dirname "$0")"

bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
id=io.github.doflip.Rattleboard

cargo build --release --locked
install -Dm755 ../target/release/rattleboard-app "$bin/rattleboard-app"
# An icon already chosen in Settings stays.
[ -f "$data/icons/hicolor/256x256/apps/$id.png" ] ||
  install -Dm644 icons/columns-dark.png "$data/icons/hicolor/256x256/apps/$id.png"
mkdir -p "$data/applications"
# The full path: launchers don't always have ~/.local/bin on their PATH.
cat > "$data/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Rattleboard
Comment=Plan. Organize. Execute.
Exec=$bin/rattleboard-app
Icon=$id
Categories=Office;ProjectManagement;
StartupWMClass=$id
DESKTOP

echo "installed $bin/rattleboard-app"

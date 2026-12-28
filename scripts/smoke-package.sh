#!/usr/bin/env bash
# Installs a packed release into an empty home and starts the app there, on a display of its own (Xvfb).
set -euo pipefail
if [ $# -ne 1 ]; then
  echo "Usage: scripts/smoke-package.sh dist/rattleboard-VERSION-linux-x86_64.tar.gz" >&2
  exit 2
fi
package=$(realpath "$1")
(cd "$(dirname "$package")" && sha256sum --check --quiet "$(basename "$package").sha256")

tmp=$(mktemp -d)
app='' screen=''
trap 'kill $app $screen 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "$tmp"' EXIT
mkdir "$tmp/home" "$tmp/unpacked"
tar -C "$tmp/unpacked" -xzf "$package"

# Nothing of the real user's: no board, settings, session bus or screen.
unset RATTLEBOARD_STORE RATTLEBOARD_BIN WAYLAND_DISPLAY XDG_BIN_HOME
export HOME="$tmp/home" XDG_DATA_HOME="$tmp/home/.local/share" XDG_CONFIG_HOME="$tmp/home/.config"
export XDG_CACHE_HOME="$tmp/home/.cache" DBUS_SESSION_BUS_ADDRESS=disabled: GDK_BACKEND=x11 GTK_A11Y=none
"$tmp"/unpacked/*/install.sh
"$HOME/.local/bin/rattleboard" version

mkfifo "$tmp/display"
Xvfb -displayfd 3 -screen 0 1280x800x24 -nolisten tcp 3>"$tmp/display" 2>/dev/null &
screen=$!
read -r -t 10 number < "$tmp/display"
DISPLAY=":$number" "$HOME/.local/bin/rattleboard-app" 2>"$tmp/app.log" &
app=$!
# The app makes the first board through the command, so the file means that the two work together.
for _ in $(seq 30); do
  [ -s "$XDG_DATA_HOME/Rattleboard/Rattleboard.jsonl" ] && break
  sleep 0.5
done
sleep 2
if ! kill -0 "$app" 2>/dev/null || [ ! -s "$XDG_DATA_HOME/Rattleboard/Rattleboard.jsonl" ] ||
  grep -q '^rattleboard-app:' "$tmp/app.log"; then
  echo "The app didn't start:" >&2
  cat "$tmp/app.log" >&2
  exit 1
fi
echo "package-smoke-passed"

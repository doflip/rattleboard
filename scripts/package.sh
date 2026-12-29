#!/usr/bin/env bash
# Packs a release download into dist/: the command, the app, the installer and the licenses, with a checksum.
set -euo pipefail
if [ $# -ne 3 ]; then
  echo "Usage: scripts/package.sh VERSION RATTLEBOARD RATTLEBOARD_APP" >&2
  exit 2
fi
version=$1 cli=$(realpath "$2") app=$(realpath "$3")
cd "$(dirname "$0")/.."

name="rattleboard-$version-linux-x86_64"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/$name" dist
install -m755 "$cli" "$work/$name/rattleboard"
install -m755 "$app" "$work/$name/rattleboard-app"
install -m755 apps/gtk/install.sh "$work/$name/install.sh"
install -m644 apps/gtk/icons/columns-dark.png "$work/$name/rattleboard.png"
install -m644 LICENSE "$work/$name/LICENSE"
install -m644 apps/gtk/LICENSE "$work/$name/OpenBoard-LICENSE.txt"
install -m644 apps/gtk/fonts/Inter-LICENSE.txt "$work/$name/Inter-LICENSE.txt"
install -m644 apps/gtk/UNICODE-LICENSE.txt "$work/$name/Unicode-LICENSE.txt"
tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "dist/$name.tar.gz"

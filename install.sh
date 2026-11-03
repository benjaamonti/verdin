#!/bin/sh
# Builds a release binary and installs the app for the current user.
# Usage: ./install.sh            (installs into ~/.local)
#        PREFIX=/usr/local ./install.sh
set -eu
cd "$(dirname "$0")"

APP_ID=io.github.benjaamonti.Verdin
PREFIX="${PREFIX:-$HOME/.local}"

cargo build --release
install -Dm755 target/release/verdin "$PREFIX/bin/verdin"
install -Dm644 "data/icons/$APP_ID.svg" "$PREFIX/share/icons/hicolor/scalable/apps/$APP_ID.svg"
install -Dm644 "data/icons/$APP_ID.png" "$PREFIX/share/icons/hicolor/512x512/apps/$APP_ID.png"
install -Dm644 "data/$APP_ID.desktop" "$PREFIX/share/applications/$APP_ID.desktop"
# Point the launcher at the installed binary, in case $PREFIX/bin isn't on PATH.
sed -i "s|^Exec=.*|Exec=$PREFIX/bin/verdin|" "$PREFIX/share/applications/$APP_ID.desktop"

echo "Instalado en $PREFIX. Ya aparece como \"Verdin\" en tu lanzador."

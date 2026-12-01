#!/bin/sh
# Builds a release binary and installs the app for the current user.
# Usage: ./install.sh                  (installs into ~/.local, uses the system language)
#        ./install.sh --lang es        (en or es to pick one)
#        PREFIX=/usr/local ./install.sh
set -eu
cd "$(dirname "$0")"

APP_ID=io.github.benjaamonti.Verdin
PREFIX="${PREFIX:-$HOME/.local}"

lang=""
case "${1:-}" in
    --lang=*) lang="${1#--lang=}" ;;
    --lang) lang="${2:-}" ;;
    "") ;;
    *) echo "Unknown option: $1" >&2; exit 1 ;;
esac
case "${lang:-system}" in
    # Quoted, as the Desktop Entry spec needs for paths with spaces.
    system) exec_line="\"$PREFIX/bin/verdin\"" ;;
    en | es) exec_line="env LANGUAGE=$lang \"$PREFIX/bin/verdin\"" ;;
    *) echo "Unknown language: $lang (use en, es or system)" >&2; exit 1 ;;
esac

cargo build --release
install -Dm755 target/release/verdin "$PREFIX/bin/verdin"
install -Dm644 "data/icons/$APP_ID.svg" "$PREFIX/share/icons/hicolor/scalable/apps/$APP_ID.svg"
install -Dm644 "data/icons/$APP_ID.png" "$PREFIX/share/icons/hicolor/512x512/apps/$APP_ID.png"
install -Dm644 "data/$APP_ID.desktop" "$PREFIX/share/applications/$APP_ID.desktop"
install -Dm644 "data/$APP_ID.metainfo.xml" "$PREFIX/share/metainfo/$APP_ID.metainfo.xml"
# Point the launcher at the installed binary (in case $PREFIX/bin isn't on
# PATH) and at the chosen language.
sed -i "s|^Exec=.*|Exec=$exec_line|" "$PREFIX/share/applications/$APP_ID.desktop"

echo "Installed into $PREFIX. Verdin is now in your app launcher."

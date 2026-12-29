#!/bin/sh
# Builds and installs the app for the current user, or removes it with --remove.
set -eu
cd "$(dirname "$0")/.."

id=io.github.deviablo.mymenuropeball
bin="$HOME/.local/bin"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
entry="$share/applications/$id.desktop"
icon="$share/icons/hicolor/scalable/apps/$id.svg"

if [ "${1:-}" = --remove ]; then
    rm -f "$bin/my-menuropeball" "$bin/my-menuropeball-settings" "$entry" "$icon"
    echo "Removed. If it starts after signing in, switch that off in the desktop settings."
    exit
fi

cargo build --release
install -Dm755 -t "$bin" target/release/my-menuropeball target/release/my-menuropeball-settings
install -Dm644 "data/$id.svg" "$icon"
# With the whole path, because ~/.local/bin is not always searched.
mkdir -p "$share/applications"
sed "s|^Exec=.*|Exec=\"$bin/my-menuropeball\"|" "data/$id.desktop" > "$entry"
echo "Installed. Start: My Menuropeball in the app menu, or $bin/my-menuropeball"

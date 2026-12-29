#!/bin/sh
# Builds and installs the app for the current user, or removes it with --remove.
set -eu
cd "$(dirname "$0")/.."

id=io.github.deviablo.mymenuropeball
bin="$HOME/.local/bin"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
apps="$share/applications"
icon="$share/icons/hicolor/scalable/apps/$id.svg"

if [ "${1:-}" = --remove ]; then
    rm -f "$bin/my-menuropeball" "$bin/my-menuropeball-settings" \
        "$apps/$id.desktop" "$apps/$id-settings.desktop" "$icon"
    echo "Removed. If it starts after signing in, switch that off in the desktop settings."
    exit
fi

cargo build --release
install -Dm755 -t "$bin" target/release/my-menuropeball target/release/my-menuropeball-settings
install -Dm644 "data/$id.svg" "$icon"
# With whole paths: ~/.local/bin is not always searched, and COSMIC does not
# see an icon folder that was made after signing in.
# The second entry is hidden; it gives the settings window its icon.
mkdir -p "$apps"
for part in "" -settings; do
    sed -e "s|^Exec=.*|Exec=\"$bin/my-menuropeball$part\"|" -e "s|^Icon=.*|Icon=$icon|" \
        "data/$id$part.desktop" > "$apps/$id$part.desktop"
done
echo "Installed. Start: Ropeball in the app menu, or $bin/my-menuropeball"

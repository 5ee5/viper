#!/bin/sh
# Install Viper for your user: the game in ~/.local/bin, its icon, and an
# entry in the program list. Run it again after pulling to update.
# `linux/install.sh --uninstall` removes all three; your best score and
# settings in ~/.local/share/viper stay.
set -eu
cd "$(dirname "$0")/.."
data="${XDG_DATA_HOME:-$HOME/.local/share}"
bin="$HOME/.local/bin/viper"
icon="$data/icons/hicolor/scalable/apps/viper.svg"
entry="$data/applications/viper.desktop"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$bin" "$icon" "$entry"
else
    cargo build --release
    install -Dm755 target/release/viper "$bin"
    install -Dm644 android/icon.svg "$icon"
    mkdir -p "$(dirname "$entry")"
    sed "s|^Exec=.*|Exec=$bin|" linux/viper.desktop > "$entry"
    chmod 644 "$entry"
fi

# Tell the desktop the list changed, with whichever tool it has.
update-desktop-database "$data/applications" 2>/dev/null || true
for tool in kbuildsycoca6 kbuildsycoca5; do
    if command -v "$tool" >/dev/null; then
        "$tool" >/dev/null 2>&1 || true
        break
    fi
done

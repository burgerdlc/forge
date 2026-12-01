#!/usr/bin/env bash
set -euo pipefail

project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
default_binary="$project_dir/releases/Forge"
if [[ ! -x "$default_binary" && -x "$project_dir/Forge" ]]; then
    default_binary="$project_dir/Forge"
fi
binary="${1:-$default_binary}"
if [[ ! -x "$binary" ]]; then
    echo "Forge executable not found: $binary" >&2
    exit 1
fi
binary="$(realpath -- "$binary")"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$data_dir/applications" "$data_dir/pixmaps"
install -m 644 "$project_dir/crates/ferrite-app/assets/icon.png" "$data_dir/pixmaps/forge.png"
# Escape characters reserved in Desktop Entry Exec strings and field codes.
exec_path="${binary//\\/\\\\}"
exec_path="${exec_path//\"/\\\"}"
exec_path="${exec_path//\`/\\\`}"
exec_path="${exec_path//\$/\\\$}"
exec_path="${exec_path//%/%%}"
cat > "$data_dir/applications/forge.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Forge
Comment=Java IDE
Exec="$exec_path" %F
Icon=forge
Terminal=false
Categories=Development;IDE;
StartupWMClass=forge
StartupNotify=true
EOF
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$data_dir/applications"
fi
if command -v kbuildsycoca6 >/dev/null 2>&1; then
    kbuildsycoca6 --noincremental
elif command -v kbuildsycoca5 >/dev/null 2>&1; then
    kbuildsycoca5 --noincremental
fi
printf 'Installed Forge launcher: %s\n' "$data_dir/applications/forge.desktop"

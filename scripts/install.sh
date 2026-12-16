#!/bin/sh
# Per-user Linux installer. No package manager, sudo, or FUSE required.
set -eu

# Parse the complete installer before executing it when streamed through curl | sh.
main() {
fail() { printf 'Pier: %s\n' "$*" >&2; exit 1; }
usage() {
    cat <<'HELP'
Usage: sh install.sh [--appimage /path/to/Pier.AppImage | --uninstall]

Installs the latest Linux x86_64 release for the current user.
--appimage installs a trusted local AppImage without downloading anything.
--uninstall removes the installation and menu entry, keeping your settings.
Close Pier before installing, reinstalling, or uninstalling. Do not use sudo.
HELP
}

source_image=
mode=install
while [ "$#" -gt 0 ]; do
    case "$1" in
        --appimage)
            [ "$#" -ge 2 ] || fail '--appimage requires a file.'
            [ -z "$source_image" ] && [ "$mode" = install ] || fail 'Choose one operation.'
            source_image=$2
            shift 2 ;;
        --uninstall)
            [ -z "$source_image" ] || fail 'Choose one operation.'
            mode=uninstall
            shift ;;
        --help|-h) usage; exit 0 ;;
        *) usage >&2; fail "Unknown option: $1" ;;
    esac
done

[ "$(uname -s)" = Linux ] || fail 'This installer is for Linux.'
: "${HOME:?HOME must be set}"
data_home=${XDG_DATA_HOME:-"$HOME/.local/share"}
bin_home=${XDG_BIN_HOME:-"$HOME/.local/bin"}
config_home=${XDG_CONFIG_HOME:-"$HOME/.config"}
# Desktop entries are line-oriented, and XDG directories must be absolute.
for directory in "$data_home" "$bin_home" "$config_home"; do
    case "$directory" in /*) ;; *) fail 'Installation directories must be absolute.' ;; esac
    case "$directory" in *'
'*|*"$(printf '\r')"*|*"$(printf '\t')"*) fail 'Installation directories cannot contain control characters.' ;; esac
done
app_home=$data_home/pier
entry=$data_home/applications/pier.desktop
icon=$data_home/icons/hicolor/scalable/apps/pier.svg

refresh_menu() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$data_home/applications" >/dev/null 2>&1 || :
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "$data_home/icons/hicolor" >/dev/null 2>&1 || :
    fi
}

if [ "$mode" = uninstall ]; then
    if [ ! -f "$app_home/.installer-owned" ]; then
        fail 'No installation managed by this installer was found.'
    fi
    rm -f "$app_home/Pier.AppImage" "$app_home/launch" "$app_home/.installer-owned" \
        "$entry" "$icon"
    # Only remove our symlink, not a command the user replaced it with.
    if [ -L "$bin_home/pier" ] && [ "$(readlink "$bin_home/pier")" = "$app_home/launch" ]; then
        rm "$bin_home/pier"
    fi
    # auto-launch writes the AppImage path directly in this entry. Do not
    # remove a login entry belonging to a different Pier installation.
    autostart=$config_home/autostart/pier.desktop
    if [ -f "$autostart" ] && grep -F "Exec=$app_home/Pier.AppImage " "$autostart" >/dev/null 2>&1; then
        rm "$autostart"
    fi
    rmdir "$app_home" 2>/dev/null || :
    refresh_menu
    printf 'Pier uninstalled. Your settings have been kept.\n'
    exit 0
fi

case "$(uname -m)" in
    x86_64|amd64) arch=x86_64 ;;
    *) fail 'Official Linux releases currently support x86_64 only.' ;;
esac

# Stage beside the final file so replacement uses an atomic rename. Downloads and
# checksum failures leave a previous installation intact.
mkdir -p "$app_home"
stage=$(mktemp -d "$app_home/.install.XXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

if [ -n "$source_image" ]; then
    [ -f "$source_image" ] || fail "AppImage not found: $source_image"
    cp "$source_image" "$stage/Pier.AppImage"
else
    command -v sha256sum >/dev/null 2>&1 || fail 'Install sha256sum, or use --appimage with a trusted local file.'
    download() {
        if command -v curl >/dev/null 2>&1; then
            curl --fail --location --retry 3 --proto '=https' --proto-redir '=https' --output "$2" "$1"
        elif command -v wget >/dev/null 2>&1; then
            wget --https-only -O "$2" "$1"
        else
            fail 'Install curl or wget, or use --appimage with a local file.'
        fi
    }
    base=https://github.com/pier-dock/pier-dock/releases/latest/download
    asset=Pier-linux-$arch.AppImage
    printf 'Downloading the latest Pier release...\n'
    download "$base/$asset" "$stage/Pier.AppImage"
    download "$base/$asset.sha256" "$stage/checksum"
    expected=$(awk 'NR == 1 {print $1}' "$stage/checksum")
    [ "${#expected}" = 64 ] || fail 'Invalid release checksum.'
    case "$expected" in *[!0-9a-fA-F]*) fail 'Invalid release checksum.' ;; esac
    actual=$(sha256sum < "$stage/Pier.AppImage")
    actual=${actual%% *}
    [ "$expected" = "$actual" ] || fail 'Checksum mismatch; installation cancelled. Please retry.'
fi
[ -s "$stage/Pier.AppImage" ] || fail 'The AppImage is empty.'
chmod 755 "$stage/Pier.AppImage"

# Quote a path as one shell word, including embedded apostrophes.
shell_quote() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }
{
    printf '#!/bin/sh\nexport APPIMAGE_EXTRACT_AND_RUN=1\nexec '
    shell_quote "$app_home/Pier.AppImage"
    printf ' "$@"\n'
} > "$stage/launch"
chmod 755 "$stage/launch"

# First escape Exec's quoted argument, then Desktop Entry string escapes.
# env keeps percent signs out of the executable token: GLib checks whether that
# token exists before expanding %% to %, even though it expands argument tokens.
exec_path=$(printf '%s' "$app_home/launch" | sed 's/[\\`"$]/\\&/g; s/%/%%/g; s/\\/\\\\/g')
cat > "$stage/pier.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Pier
GenericName=Dock
Comment=A customizable dock with pinned apps and live widgets
Exec=env "$exec_path"
Icon=pier
Terminal=false
Categories=Utility;
Keywords=dock;launcher;taskbar;panel;
StartupWMClass=pier
DESKTOP

mkdir -p "$bin_home" "$data_home/applications" "$(dirname "$icon")"
# Avoid replacing another command or installation silently.
if [ -e "$bin_home/pier" ] || [ -L "$bin_home/pier" ]; then
    [ -L "$bin_home/pier" ] && [ "$(readlink "$bin_home/pier")" = "$app_home/launch" ] \
        || fail "A different command already exists at $bin_home/pier."
fi
mv -f "$stage/Pier.AppImage" "$app_home/Pier.AppImage"
mv -f "$stage/launch" "$app_home/launch"
mv -f "$stage/pier.desktop" "$entry"
# The application logo is embedded so local/offline installs need no extra files.
cat > "$icon" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="0 0 1024 1024">
  <rect x="100" y="100" width="824" height="824" rx="190" fill="#1C1C1F"/>
  <rect x="103" y="103" width="818" height="818" rx="187" fill="none" stroke="#FFFFFF" stroke-opacity="0.12" stroke-width="6"/>
  <g transform="translate(240 240) scale(8.5)">
    <rect x="6" y="38" width="52" height="14" rx="7" fill="#EDEDEF" fill-opacity="0.32"/>
    <rect x="12" y="24" width="11" height="11" rx="3.5" fill="#EDEDEF"/>
    <rect x="26.5" y="15" width="11" height="20" rx="3.5" fill="#FF6363"/>
    <rect x="41" y="24" width="11" height="11" rx="3.5" fill="#EDEDEF"/>
    <circle cx="32" cy="45" r="2.2" fill="#FF6363"/>
  </g>
</svg>
SVG
ln -sfn "$app_home/launch" "$bin_home/pier"
printf 'pier-installer-v1\n' > "$app_home/.installer-owned"
refresh_menu
printf 'Pier installed. Open Pier from your application menu.\nLauncher: %s/pier\n' "$bin_home"
printf 'On GNOME, install the extension from Pier settings, then log out and back in.\n'

}

main "$@"

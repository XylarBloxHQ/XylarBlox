#!/bin/sh
set -u

minimum_glibc='@GLIBC@'
private=/usr/lib/xylarblox
title='XylarBlox'

installed_version() {
    dpkg-query -W -f='${db:Status-Status} ${Version}\n' "$1" 2>/dev/null | sed -n 's/^installed //p' | head -n 1
}

is_at_least() {
    version=$(installed_version "$1")
    [ -n "$version" ] && dpkg --compare-versions "$version" ge "$2"
}

has_screen() {
    [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]
}

ask() {
    if has_screen && command -v zenity >/dev/null 2>&1; then
        zenity --question --title="$title" --text="$1" --ok-label='Update' --cancel-label='Not now' --width=420
    elif has_screen && command -v kdialog >/dev/null 2>&1; then
        kdialog --title "$title" --yes-label 'Update' --no-label 'Not now' --yesno "$1"
    elif [ -t 0 ]; then
        printf '%s [y/N] ' "$1"
        read -r answer
        case $answer in [yYsS]*) return 0 ;; *) return 1 ;; esac
    else
        return 1
    fi
}

tell() {
    printf '%s\n' "$1" >&2
    if has_screen && command -v zenity >/dev/null 2>&1; then
        zenity --error --title="$title" --text="$1" --width=420
    elif has_screen && command -v kdialog >/dev/null 2>&1; then
        kdialog --title "$title" --error "$1"
    fi
}

as_administrator() {
    if [ "$(id -u)" -eq 0 ]; then
        "$@"
    elif has_screen && command -v pkexec >/dev/null 2>&1; then
        pkexec "$@"
    else
        sudo "$@"
    fi
}

ensure_glibc() {
    is_at_least libc6 "$minimum_glibc" && return 0
    current=$(installed_version libc6)

    if ! ask "XylarBlox needs glibc $minimum_glibc or newer, and this computer has ${current:-an unknown version}. Update it now from your system's official repositories?"; then
        tell "XylarBlox can't start until glibc $minimum_glibc or newer is installed."
        return 1
    fi

    as_administrator "$private/update-glibc" "$minimum_glibc"
    case $? in
        0) ;;
        3)
            tell "Your system doesn't offer glibc $minimum_glibc. XylarBlox needs Ubuntu 24.04 or newer: upgrade the whole system first. Nothing was changed."
            return 1
            ;;
        *)
            tell "glibc wasn't updated, so XylarBlox can't start. Run your system's software updater, then open XylarBlox again."
            return 1
            ;;
    esac
    is_at_least libc6 "$minimum_glibc"
}

ensure_glibc || exit 1

export XYLARBLOX_LAUNCHER="$0"
if is_at_least libgtk-4-1 '@GTK@' && is_at_least libadwaita-1-0 '@LIBADWAITA@'; then
    exec "$private/system/bin/xylarblox" "$@"
fi
export GSETTINGS_SCHEMA_DIR="$private/bundled/share/glib-2.0/schemas"
export GTK_PATH=/usr/lib/x86_64-linux-gnu/gtk-4.0
exec "$private/bundled/bin/xylarblox" "$@"

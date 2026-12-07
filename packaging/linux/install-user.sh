#!/bin/sh
# Installs Sid for the person running this script, from an unpacked SID-linux folder (the tarball
# `python3 packaging/build.py` writes): a desktop entry and the icons, so that Sid shows up in the
# application menu and can be chosen as the default browser. Nothing is copied but those: Sid
# itself stays where it is, and the entry points at it with an absolute path. No root needed.
#
#   install-user.sh [--app-dir DIR]     install (DIR defaults to $SID_APP_DIR, then ../../target/SID-linux
#                                       next to this script in a checkout, then ./SID-linux)
#   install-user.sh --uninstall         remove what an install put in place (Sid's folder is left alone)
#
# Files go under $XDG_DATA_HOME (default ~/.local/share):
#   applications/org.sid.browser.desktop
#   icons/hicolor/<N>x<N>/apps/org.sid.browser.png
#
# The desktop file and the icons are read from this script's own folder (packaging/linux in a
# checkout), or from icons/ beside it when it ships with one; the app can also register itself from
# Settings > Default browser, which writes the same entry.
#
# Only POSIX sh is used.

set -eu

APP_ID=org.sid.browser
SIZES="16 32 64 128 256 512"
HERE=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
DATA_HOME=${XDG_DATA_HOME:-${HOME:?HOME is not set}/.local/share}

usage() {
    sed -n '2,/^$/{s/^# \{0,1\}//;p;}' "$0"
}

fail() {
    printf 'install-user.sh: %s\n' "$1" >&2
    exit 1
}

refresh_caches() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q "$DATA_HOME/applications" >/dev/null 2>&1 || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -f "$DATA_HOME/icons/hicolor/index.theme" ]; then
        gtk-update-icon-cache -q -t -f "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
    fi
}

uninstall() {
    rm -f "$DATA_HOME/applications/$APP_ID.desktop"
    for size in $SIZES; do
        rm -f "$DATA_HOME/icons/hicolor/${size}x${size}/apps/$APP_ID.png"
    done
    refresh_caches
    printf 'Removed the desktop entry and icons of %s from %s.\n' "$APP_ID" "$DATA_HOME"
}

# The folder that holds the icons: icons/ beside this script, or assets/icon in a checkout.
icon_folder() {
    if [ -d "$HERE/icons" ]; then
        printf '%s\n' "$HERE/icons"
    elif [ -d "$HERE/../../assets/icon" ]; then
        (CDPATH='' cd -- "$HERE/../../assets/icon" && pwd)
    else
        fail "no icons found: expected $HERE/icons or ../../assets/icon"
    fi
}

install_entry() {
    app=$1
    source_file="$HERE/$APP_ID.desktop"
    [ -f "$source_file" ] || fail "$source_file is missing"
    target="$DATA_HOME/applications/$APP_ID.desktop"
    mkdir -p "$DATA_HOME/applications"
    # Exec lines need the absolute path: quoted, so these characters cannot be allowed in it (the
    # desktop entry format would need them escaped twice, and % is its field code).
    newline='
'
    case $app in
        *\"* | *\\* | *\`* | *\$* | *%* | *"$newline"*)
            fail "the path $app has a character a desktop entry cannot hold safely; move Sid to another folder"
            ;;
    esac
    temporary="$target.tmp.$$"
    while IFS= read -r line || [ -n "$line" ]; do
        case $line in
            TryExec=*) printf 'TryExec=%s/sid\n' "$app" ;;
            "Exec=sid "*) printf 'Exec="%s/sid" %s\n' "$app" "${line#Exec=sid }" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done <"$source_file" >"$temporary"
    chmod 0644 "$temporary"
    mv -f "$temporary" "$target"
    icons=$(icon_folder)
    for size in $SIZES; do
        directory="$DATA_HOME/icons/hicolor/${size}x${size}/apps"
        mkdir -p "$directory"
        cp "$icons/AppIcon-$size.png" "$directory/$APP_ID.png"
    done
    refresh_caches
    printf 'Installed %s for %s.\n' "$target" "${USER:-this user}"
    printf 'To make Sid the default browser, open Sid > Settings > Default browser.\n'
}

mode=install
app_dir=
while [ $# -gt 0 ]; do
    case $1 in
        --uninstall) mode=uninstall ;;
        --app-dir)
            [ $# -ge 2 ] || fail "--app-dir needs a folder"
            app_dir=$2
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *) fail "unknown argument $1 (try --help)" ;;
    esac
    shift
done

if [ "$mode" = uninstall ]; then
    uninstall
    exit 0
fi

if [ -z "$app_dir" ]; then
    if [ -n "${SID_APP_DIR:-}" ]; then
        app_dir=$SID_APP_DIR
    elif [ -x "$HERE/../../target/SID-linux/sid" ]; then
        app_dir="$HERE/../../target/SID-linux"
    elif [ -x "./SID-linux/sid" ]; then
        app_dir=./SID-linux
    else
        fail "cannot find Sid: pass --app-dir <the unpacked SID-linux folder>"
    fi
fi
[ -d "$app_dir" ] || fail "$app_dir is not a folder"
app=$(CDPATH='' cd -- "$app_dir" && pwd)
[ -x "$app/sid" ] || fail "$app/sid is missing or not executable"
install_entry "$app"

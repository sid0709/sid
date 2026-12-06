#!/bin/sh
# Runs after the deb or rpm of Sid is removed (dpkg passes "remove" or "purge", rpm passes the number
# of copies that remain, so 0 for a removal and 1 for an upgrade). Only a real removal does
# anything. Never fails.

ROOT="${SID_PKG_ROOT:-}"
APPARMOR_DIR="$ROOT/etc/apparmor.d"

case "${1:-}" in
    remove | purge | 0) ;;
    *) exit 0 ;;
esac

# The AppArmor profile that postinst.sh copied (a package does not own it, so it removes it here).
if [ -f "$APPARMOR_DIR/sid" ]; then
    if [ -z "$ROOT" ] && command -v apparmor_parser >/dev/null 2>&1; then
        apparmor_parser -R "$APPARMOR_DIR/sid" >/dev/null 2>&1 || true
    fi
    rm -f "$APPARMOR_DIR/sid"
fi

if [ -z "$ROOT" ]; then
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
    fi
fi

exit 0

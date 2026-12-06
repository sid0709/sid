#!/bin/sh
# Runs before the deb or rpm of Sid is removed or upgraded (dpkg passes "remove" or "upgrade", rpm
# passes 0 for a removal and 1 for an upgrade). Only a real removal does anything. Never fails.

ROOT="${SID_PKG_ROOT:-}"

case "${1:-}" in
    remove | 0) ;;
    *) exit 0 ;;
esac

if [ -z "$ROOT" ] && [ -f /etc/debian_version ] && command -v update-alternatives >/dev/null 2>&1; then
    update-alternatives --remove x-www-browser /usr/bin/sid >/dev/null 2>&1 || true
    update-alternatives --remove gnome-www-browser /usr/bin/sid >/dev/null 2>&1 || true
fi

exit 0

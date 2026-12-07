#!/bin/sh
# Runs after the deb or rpm of Sid is installed or upgraded (dpkg passes "configure", rpm passes
# 1 or 2). Every step is optional and must never make the installation fail, so errors are ignored
# on purpose and the script always ends with status 0.
#
# SID_PKG_ROOT is for the tests only: it puts every path under a scratch folder and keeps the
# script away from the real system's tools.

ROOT="${SID_PKG_ROOT:-}"
INSTALL_DIR="$ROOT/opt/sid"
SHARE_DIR="$ROOT/usr/share/sid-browser"
APPARMOR_DIR="$ROOT/etc/apparmor.d"

# Chromium's setuid sandbox helper, when this CEF build has one. It is the fallback for systems
# without unprivileged user namespaces, and it only works while root owns it with mode 4755. The
# package already says so; this makes sure, whatever the packager did with the mode bits.
if [ -f "$INSTALL_DIR/chrome-sandbox" ]; then
    chown root:root "$INSTALL_DIR/chrome-sandbox" 2>/dev/null || true
    chmod 4755 "$INSTALL_DIR/chrome-sandbox" 2>/dev/null || true
fi

# Ubuntu 23.10 and later stop programs without a profile from using user namespaces, which
# Chromium's sandbox needs. The profile is copied only where AppArmor's 4.0 ABI exists: older
# systems have no such restriction and could not read the profile's "abi" line.
if [ -f "$APPARMOR_DIR/abi/4.0" ] && [ -f "$SHARE_DIR/apparmor/sid" ]; then
    if cp "$SHARE_DIR/apparmor/sid" "$APPARMOR_DIR/sid" 2>/dev/null; then
        chmod 0644 "$APPARMOR_DIR/sid" 2>/dev/null || true
        if [ -z "$ROOT" ] && command -v apparmor_parser >/dev/null 2>&1; then
            apparmor_parser -r "$APPARMOR_DIR/sid" >/dev/null 2>&1 || true
        fi
    fi
fi

if [ -z "$ROOT" ]; then
    # Debian's default-browser alternatives, at a low priority so that Sid never takes the place
    # of a browser the person already chose; they pick it with update-alternatives --config.
    if [ -f /etc/debian_version ] && command -v update-alternatives >/dev/null 2>&1; then
        update-alternatives --install /usr/bin/x-www-browser x-www-browser /usr/bin/sid 20 >/dev/null 2>&1 || true
        update-alternatives --install /usr/bin/gnome-www-browser gnome-www-browser /usr/bin/sid 20 >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
    fi
fi

exit 0

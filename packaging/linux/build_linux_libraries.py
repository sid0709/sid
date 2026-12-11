"""The shared libraries and tools the Linux packages name as dependencies (split out of build_linux.py)."""

from __future__ import annotations

from typing import NamedTuple


# ---- The libraries Sid needs on the system ------------------------------------------------------


class Library(NamedTuple):
    deb: str
    rpm: str
    why: str
    required: bool = True


# One row for each shared library or tool the packages name as a dependency, with the reason.
# deb: a package name, or alternatives (Debian and Ubuntu renamed some library packages with a
# t64 suffix in 2024; the alternative keeps both spellings installable). rpm: a soname capability,
# which Fedora, RHEL and openSUSE all provide whatever their package names are. The first group is
# the list the stream's brief named; the second is what Google Chrome's own .deb depends on and
# Chromium therefore needs. Not tested on a real system.
LIBRARIES = (
    Library("libnss3", "libnss3.so()(64bit)", "Chromium's certificate store and TLS helpers (NSS)"),
    Library("libnspr4", "libnspr4.so()(64bit)", "NSS's portable runtime, which Chromium links"),
    Library("libatk1.0-0t64 | libatk1.0-0", "libatk-1.0.so.0()(64bit)", "the accessibility toolkit Chromium links"),
    Library("libatk-bridge2.0-0t64 | libatk-bridge2.0-0", "libatk-bridge-2.0.so.0()(64bit)",
            "the bridge from ATK to the screen reader's AT-SPI"),
    Library("libcups2t64 | libcups2", "libcups.so.2()(64bit)", "printing: Chromium links the CUPS client"),
    Library("libdrm2", "libdrm.so.2()(64bit)", "direct rendering: the GPU process"),
    Library("libgbm1", "libgbm.so.1()(64bit)", "buffer allocation for the GPU process"),
    Library("libxkbcommon0", "libxkbcommon.so.0()(64bit)", "keyboard layouts: GPUI and Chromium"),
    Library("libxkbcommon-x11-0", "libxkbcommon-x11.so.0()(64bit)", "keyboard layouts under X11: GPUI"),
    Library("libasound2t64 | libasound2", "libasound.so.2()(64bit)", "audio output: Chromium and GPUI"),
    Library("libvulkan1", "libvulkan.so.1()(64bit)", "GPUI's renderer and Chromium's ANGLE use the Vulkan loader"),
    Library("libwayland-client0", "libwayland-client.so.0()(64bit)", "windows under Wayland: GPUI"),
    Library("libxcb1", "libxcb.so.1()(64bit)", "windows under X11: GPUI and Chromium"),
    Library("libfontconfig1", "libfontconfig.so.1()(64bit)", "finding fonts: GPUI's text and Chromium"),
    Library("libx11-6", "libX11.so.6()(64bit)", "X11 client library: Chromium"),
    Library("libxcomposite1", "libXcomposite.so.1()(64bit)", "X11 composite extension: Chromium"),
    Library("libxdamage1", "libXdamage.so.1()(64bit)", "X11 damage extension: Chromium"),
    Library("libxext6", "libXext.so.6()(64bit)", "X11 extensions: Chromium"),
    Library("libxfixes3", "libXfixes.so.3()(64bit)", "X11 fixes extension: Chromium"),
    Library("libxrandr2", "libXrandr.so.2()(64bit)", "X11 screen configuration: Chromium"),
    Library("libpango-1.0-0", "libpango-1.0.so.0()(64bit)", "text layout: Chromium"),
    Library("libcairo2", "libcairo.so.2()(64bit)", "2D drawing: Chromium"),
    Library("libglib2.0-0t64 | libglib2.0-0", "libglib-2.0.so.0()(64bit)", "GLib: Chromium"),
    Library("libdbus-1-3", "libdbus-1.so.3()(64bit)", "D-Bus: Chromium (notifications, power, media keys)"),
    Library("libudev1", "libudev.so.1()(64bit)", "device events: Chromium"),
    Library("xdg-utils", "xdg-utils", "xdg-settings, xdg-mime and xdg-open: default browser, opening links"),
    Library("libgtk-3-0t64 | libgtk-3-0", "libgtk-3.so.0()(64bit)",
            "Chromium's native file dialogs and theme (loaded when present)", required=False),
    Library("fonts-liberation", "liberation-fonts", "metric-compatible Arial, Times and Courier for web pages",
            required=False),
    Library("ca-certificates", "ca-certificates", "the system's root certificates for Sid's own requests",
            required=False),
    Library("libssl3t64 | libssl3", "libssl.so.3()(64bit)", "OpenSSL, when a part of Sid links it", required=False),
)
# Only the deb provides this virtual package: other packages ask for a "www-browser".
DEB_PROVIDES = ("www-browser",)


def dependencies(kind: str, *, required: bool) -> list[str]:
    """The deb or rpm dependency strings of the required (Depends) or optional (Recommends) rows."""
    if kind not in ("deb", "rpm"):
        raise ValueError(f"No dependencies for {kind!r}.")
    return [getattr(library, kind) for library in LIBRARIES if library.required == required]

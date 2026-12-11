"""Finding the helper tools and saying how to install them (split out of build_linux.py)."""

from __future__ import annotations

import os
import shutil

from build_linux_config import FLATHUB_REPO, TOOLS


def find_tool(command: str, override: str | None = None, environment=None) -> str:
    """The tool's command: the argument, else its environment variable, else the plain name."""
    environment = os.environ if environment is None else environment
    return override or environment.get(TOOLS[command], "") or command


def install_hint(command: str) -> str:
    hints = {
        "appimagetool": "Download appimagetool-<arch>.AppImage from https://github.com/AppImage/appimagetool/releases,"
                        " make it executable and put it on PATH (or set APPIMAGETOOL).",
        "nfpm": "Install nfpm from https://github.com/goreleaser/nfpm/releases (or set NFPM).",
        "flatpak-builder": "Install flatpak and flatpak-builder from your distribution and add the Flathub remote:"
                           " flatpak remote-add --if-not-exists --user flathub " + FLATHUB_REPO,
    }
    return hints.get(command, command)


def require_tool(command: str, tool: str) -> str:
    resolved = shutil.which(tool)
    if resolved is None:
        raise SystemExit(f"{tool} was not found. {install_hint(command)}")
    return resolved

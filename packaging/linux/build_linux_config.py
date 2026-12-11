"""Paths, names and tables of build_linux.py: where the files are, what the targets are called, the tool names.

Split out of packaging/linux/build_linux.py, which stays the entry point and re-exports every name."""

from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]

APP_ID = "org.sid.browser"
DESKTOP_ID = f"{APP_ID}.desktop"
BINARY = "sid"
# Written into every Windows and Linux package; the in-app updater replaces only folders that carry it.
PACKAGE_MARKER = ".sid-package"
INSTALL_DIR = "/opt/sid"
REPOSITORY_URL = "https://github.com/sid0709/sid"
# A mailbox that cannot exist: nfpm needs "Name <address>" for a deb. The owner replaces it with
# SID_MAINTAINER (or here) when there is a real address.
DEFAULT_MAINTAINER = "Sid Authors <noreply@sid.invalid>"

DESKTOP_FILE = HERE / DESKTOP_ID
METAINFO_FILE = HERE / f"{APP_ID}.metainfo.xml"
NFPM_TEMPLATE = HERE / "nfpm.yaml"
APPRUN_FILE = HERE / "appimage" / "AppRun"
FLATPAK_DIR = HERE / "flatpak"
FLATPAK_MANIFEST = FLATPAK_DIR / f"{APP_ID}.yml"
FLATPAK_LAUNCHER = FLATPAK_DIR / "sid-launcher.sh"
APPARMOR_PROFILE = HERE / "apparmor" / "sid"
SCRIPTS_DIR = HERE / "scripts"
ICON_DIR = ROOT / "assets" / "icon"
# The sizes assets/icon has; hicolor wants these folders.
ICON_SIZES = (16, 32, 64, 128, 256, 512)

TARGETS = ("appimage", "deb", "rpm", "flatpak")
EXTENSIONS = {"appimage": "AppImage", "deb": "deb", "rpm": "rpm", "flatpak": "flatpak"}
# What a package folder must hold, or it is not Sid and the package would not start.
REQUIRED_FILES = (BINARY, "libcef.so", PACKAGE_MARKER)

# platform.machine() in lower case -> how packaging/build.py names the archives of that architecture.
ARCHITECTURES = {"x86_64": "x86_64", "amd64": "x86_64", "arm64": "arm64", "aarch64": "arm64"}
NFPM_ARCH = {"x86_64": "amd64", "arm64": "arm64"}
APPIMAGE_ARCH = {"x86_64": "x86_64", "arm64": "aarch64"}
FLATPAK_ARCH = {"x86_64": "x86_64", "arm64": "aarch64"}

FLATHUB_REPO = "https://flathub.org/repo/flathub.flatpakrepo"
FLATPAK_BRANCH = "stable"
# The names of the helper tools: the command, the environment variable that overrides it.
TOOLS = {"appimagetool": "APPIMAGETOOL", "nfpm": "NFPM", "flatpak-builder": "FLATPAK_BUILDER"}

"""Constants, paths and the error of the CEF build script.

Split out of packaging/cef-build/build.py, which stays the entry point and re-exports every name."""

from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "third_party/cef/manifest.toml"
SCRIPT_REVISION = 1
DEFAULT_INDEX = "https://cef-builds.spotifycdn.com/index.json"
DEPOT_TOOLS_URL = "https://chromium.googlesource.com/chromium/tools/depot_tools.git"
AUTOMATE_URL = "https://raw.githubusercontent.com/chromiumembedded/cef/{branch}/tools/automate/automate-git.py"
CHROMIUM_TEXT_URL = "https://chromium.googlesource.com/chromium/src/+/refs/tags/{version}/{path}?format=TEXT"
MARKER = ".sid-cef-build"
GIB = 1024 ** 3
# The stages in order. To add one: put its name here, give it a branch in run_stage (what it does) and describe_stage (what the
# dry run says), and a fingerprint in `fingerprint` if its result depends on settings. Or write a hooks.py (see ENGINE below).
STAGES = ["preflight", "check", "tools", "update", "sync", "engine", "configure", "build", "distrib", "install", "verify"]
# A stage that runs again does not make the stages after it run again, for these (they only look or fetch tools).
NO_CASCADE = ("preflight", "check", "tools")
# Sid's own changes to CEF and Chromium (stream P): patches, new files, headers, a checker and hooks. See the section below.
ENGINE = Path(__file__).resolve().parent / "engine"
# Set for every command of the build; the dry run prints them once, not on each line.
COMMON_ENV = ("DEPOT_TOOLS_UPDATE", "GN_DEFINES", "GN_OUT_CONFIGS", "CEF_ARCHIVE_FORMAT", "DEPOT_TOOLS_WIN_TOOLCHAIN",
              "CEF_INSTALL_SYSROOT")
PROFILES = ("official", "fast")
# What download-cef 3.0.1 writes into the index of CEF's builds: every platform key is required.
INDEX_PLATFORMS = ("macosarm64", "macosx64", "windows64", "windowsarm64", "windows32", "linux64", "linuxarm64", "linuxarm")
# Chromium 158's own floor, used until the checkout (or the network) says otherwise.
FALLBACK_MIN_SDK = "15"
FALLBACK_OFFICIAL_SDK = "27.0"


class Failure(Exception):
    pass

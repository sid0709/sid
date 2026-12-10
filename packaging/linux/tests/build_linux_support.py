"""What the build_linux tests share: the module under test, PyYAML when there is one, and the stand-ins for the
folder to package, the icons and the tools.

Split out of test_build_linux.py (which keeps its first tests; the rest are in test_build_linux_packages.py and
test_build_linux_run.py)."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_linux as build  # noqa: E402

try:
    import yaml
except ImportError:  # the structural checks of YAML files need PyYAML; the text checks do not
    yaml = None

PNG = b"\x89PNG\r\n\x1a\n"


def fake_source(folder: Path, *, sandbox=True, locales=True, version="0.1.0") -> Path:
    """A stand-in for target/SID-linux: the files the packager looks at, with made-up contents."""
    source = folder / "SID-linux"
    source.mkdir()
    (source / "sid").write_bytes(b"\x7fELF-sid")
    (source / "libcef.so").write_bytes(b"\x7fELF-cef")
    (source / "libEGL.so.1").write_bytes(b"egl")
    (source / "resources.pak").write_bytes(b"pak")
    (source / "icudtl.dat").write_bytes(b"icu")
    (source / "CEF-LICENSE.txt").write_text("licence")
    (source / build.PACKAGE_MARKER).write_text(f"{version}\n")
    if sandbox:
        (source / "chrome-sandbox").write_bytes(b"sandbox")
    if locales:
        (source / "locales").mkdir()
        (source / "locales" / "en-US.pak").write_bytes(b"en")
        (source / "locales" / "ko.pak").write_bytes(b"ko")
    return source


def fake_icons(folder: Path) -> Path:
    icons = folder / "icons"
    icons.mkdir()
    for size in build.ICON_SIZES:
        (icons / f"AppIcon-{size}.png").write_bytes(PNG + str(size).encode())
    return icons


def fake_tool(folder: Path, name: str, body: str) -> Path:
    path = folder / name
    path.write_text("#!/bin/sh\n" + body)
    path.chmod(0o755)
    return path

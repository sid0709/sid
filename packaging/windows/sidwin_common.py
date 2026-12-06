"""Helpers shared by build_msi.py, brand_exe.py and winget.py. Standard library only.

Everything here is pure, or reads one small file, so that a test can run it on any host.
"""
from __future__ import annotations

import hashlib
import importlib.util
import os
import re
import uuid
import xml.etree.ElementTree as ET
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WXS = HERE / "Sid.wxs"
WIX_NAMESPACE = "http://wixtoolset.org/schemas/v4/wxs"
# Written into every Windows and Linux package; the in-app updater replaces only folders that carry it.
PACKAGE_MARKER = ".sid-package"
APP_USER_MODEL_ID = "Sid.Browser"
REPOSITORY_URL = "https://github.com/sid0709/sid"

# platform.machine() in lower case -> the architecture name WiX takes with -arch.
ARCHITECTURES = {
    "amd64": "x64",
    "x86_64": "x64",
    "x64": "x64",
    "arm64": "arm64",
    "aarch64": "arm64",
}
# WiX architecture -> how packaging/build.py names the archives of that architecture.
ARTIFACT_ARCH = {"x64": "x86_64", "arm64": "arm64"}


def target_dir() -> Path:
    """Cargo's target folder, where packaging/build.py puts SID-windows and dist/."""
    configured = os.environ.get("CARGO_TARGET_DIR")
    return Path(configured) if configured else ROOT / "target"


def wix_arch(name: str) -> str:
    """x64 or arm64, from a name the user or the host gave (amd64, x86_64, aarch64 ...)."""
    try:
        return ARCHITECTURES[name.strip().lower()]
    except KeyError:
        raise ValueError(f"Unsupported architecture {name!r}: use x64 or arm64.") from None


def workspace_version(cargo_toml: str) -> str:
    """The version in the [workspace.package] table of the workspace manifest."""
    section = re.search(r"^\[workspace\.package\][ \t]*$(.*?)(?=^\[|\Z)", cargo_toml, re.MULTILINE | re.DOTALL)
    if section is None:
        raise ValueError("Cargo.toml has no [workspace.package] table.")
    version = re.search(r'^version\s*=\s*"([^"]+)"', section.group(1), re.MULTILINE)
    if version is None:
        raise ValueError("[workspace.package] has no version.")
    return version.group(1)


def read_workspace_version() -> str:
    return workspace_version((ROOT / "Cargo.toml").read_text(encoding="utf-8"))


def product_version(version: str) -> str:
    """The ProductVersion Windows Installer takes: a.b.c, with a and b below 256 and c below 65536.

    A pre-release suffix (0.2.0-rc.1) or build metadata (+abc) is dropped; MSI could not order it.
    A fourth number (0.2.0.7) is dropped too, because MSI ignores it when it compares versions.
    """
    match = re.match(r"^(\d+)\.(\d+)\.(\d+)(?:\.\d+)?(?:[-+].*)?$", version.strip())
    if match is None:
        raise ValueError(f"The version {version!r} is not major.minor.patch.")
    major, minor, patch = (int(part) for part in match.groups())
    if major > 255 or minor > 255 or patch > 65535:
        raise ValueError(f"The version {version!r} does not fit an MSI ProductVersion (255.255.65535).")
    return f"{major}.{minor}.{patch}"


def file_version(version: str) -> tuple[int, int, int, int]:
    """The four numbers of a version resource, from a.b.c (the fourth is 0) or a.b.c.d."""
    match = re.match(r"^(\d+)\.(\d+)\.(\d+)(?:\.(\d+))?(?:[-+].*)?$", version.strip())
    if match is None:
        raise ValueError(f"The version {version!r} is not major.minor.patch.")
    major, minor, patch, build = (int(part or 0) for part in match.groups())
    if max(major, minor, patch, build) > 65535:
        raise ValueError(f"The version {version!r} does not fit a version resource (65535 each).")
    return major, minor, patch, build


def upgrade_code(wxs: Path = WXS) -> str:
    """The fixed UpgradeCode of the package, read from Sid.wxs, the one place that holds it."""
    package = ET.parse(wxs).getroot().find(f"{{{WIX_NAMESPACE}}}Package")
    code = None if package is None else package.get("UpgradeCode")
    if code is None or not re.fullmatch(r"[0-9A-Fa-f]{8}(-[0-9A-Fa-f]{4}){3}-[0-9A-Fa-f]{12}", code):
        raise ValueError(f"{wxs} has no Package with a literal UpgradeCode GUID.")
    return code.upper()


def product_code(version: str, arch: str, code: str | None = None) -> str:
    """The ProductCode of one version and architecture: the same every time it is asked.

    A new version needs a new ProductCode for a major upgrade; a name-based GUID gives one
    without a registry of them, and lets the winget manifest name it before the MSI is built.
    """
    namespace = uuid.UUID(code or upgrade_code())
    return str(uuid.uuid5(namespace, f"{version.strip()}/{wix_arch(arch)}")).upper()


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _load_build_module():
    """packaging/build.py as a module, or None. Loaded by path: `import build` could find another one."""
    path = ROOT / "packaging" / "build.py"
    try:
        spec = importlib.util.spec_from_file_location("sid_packaging_build", path)
        if spec is None or spec.loader is None:
            return None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module
    except Exception:  # a broken or missing build.py must not stop a Windows package
        return None


def write_checksums(folder: Path) -> None:
    """Rewrites SHA256SUMS for every file in the folder, as packaging/build.py does.

    A signature made for the old checksums no longer fits, so SHA256SUMS.sig is removed: sign again.
    """
    module = _load_build_module()
    writer = getattr(module, "write_checksums", None)
    if callable(writer):
        writer(folder)
        return
    lines = [
        f"{sha256(archive)}  {archive.name}"
        for archive in sorted(folder.iterdir())
        if archive.is_file() and archive.name not in ("SHA256SUMS", "SHA256SUMS.sig")
    ]
    (folder / "SHA256SUMS").write_text("\n".join(lines) + "\n")
    (folder / "SHA256SUMS.sig").unlink(missing_ok=True)


def archive_zip(folder: Path, archive: Path) -> None:
    """The release zip, entries named SID-windows/..., as packaging/build.py writes it."""
    module = _load_build_module()
    writer = getattr(module, "archive_zip", None)
    if callable(writer):
        writer(folder, archive)
        return
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zipped:
        for path in sorted(folder.rglob("*")):
            zipped.write(path, path.relative_to(folder.parent))


# The function of packaging/sign.py (stream C's signing hooks) that signs Windows files. It is
# called with a list of paths, decides from its own environment variables (a certificate, or Azure
# Trusted Signing) whether there is anything to sign with, and says whether it signed.
SIGN_FUNCTION = "sign_authenticode"


def load_sign_module():
    """packaging/sign.py as a module, or None when it is not there."""
    path = ROOT / "packaging" / "sign.py"
    if not path.is_file():
        return None
    spec = importlib.util.spec_from_file_location("sid_packaging_sign", path)
    if spec is None or spec.loader is None:
        return None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sign_files(paths: list[Path], module=None) -> str:
    """Signs the files with the Authenticode hook of packaging/sign.py and says what happened.

    An unsigned build is never an error: without the hook, or without a certificate, this only
    says so. The result is one line to print.
    """
    if module is None:
        try:
            module = load_sign_module()
        except Exception as error:  # a broken sign.py must not stop an unsigned build
            return f"not signed: packaging/sign.py could not be loaded ({error})"
    if module is None:
        return "not signed: packaging/sign.py does not exist yet"
    hook = getattr(module, SIGN_FUNCTION, None)
    if not callable(hook):
        return f"not signed: packaging/sign.py has no {SIGN_FUNCTION}() function"
    signed = hook([str(path) for path in paths])
    return "signed" if signed else "not signed: no Authenticode certificate is set up (see docs/windows-linux.md)"


def parse_checksums(text: str) -> dict[str, str]:
    """{file name: sha256} from the text of a SHA256SUMS file."""
    sums: dict[str, str] = {}
    for line in text.splitlines():
        line = line.strip()
        if not line:
            continue
        match = re.fullmatch(r"([0-9a-fA-F]{64}) [ *](.+)", line)
        if match is None:
            raise ValueError(f"Not a SHA256SUMS line: {line!r}")
        sums[match.group(2)] = match.group(1).lower()
    return sums

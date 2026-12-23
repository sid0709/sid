"""A Windows release folder as packaging/release_windows.py build leaves it, small enough to make in a test."""
import base64
import hashlib
import json
import zipfile
from pathlib import Path

VERSION = "2.0.1"
COMMIT = "a1b2c3d4e5" * 4
KEY = base64.b64encode(bytes(range(32))).decode()


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def windows_folder(parent, version=VERSION, commit=COMMIT, key=KEY, arch="x86_64", dll=None,
                   engine=b"an engine that exports sid_engine_api", marker=None, line_end="\r\n"):
    """The zip, the installer, their SHA256SUMS (with the CRLF ends Windows writes) and the record, in parent/version."""
    folder = Path(parent) / version
    folder.mkdir(parents=True)
    archive = folder / f"SID-windows-{arch}.zip"
    with zipfile.ZipFile(archive, "w") as zipped:
        zipped.writestr("SID-windows/SID.exe", b"MZ")
        zipped.writestr("SID-windows/SID.dll", dll if dll is not None else b"code " + key.encode() + b" code")
        zipped.writestr("SID-windows/libcef.dll", engine)
        zipped.writestr("SID-windows/.sid-package", marker if marker is not None else f"{version}\r\n")
    installer = folder / f"SID-windows-{arch}.msi"
    installer.write_bytes(b"an installer")
    lines = "".join(f"{digest(path)}  {path.name}{line_end}" for path in (installer, archive))
    (folder / "SHA256SUMS").write_bytes(lines.encode())
    record = {"version": version, "commit": commit, "arch": arch, "public_key": key}
    (folder / "windows-release.json").write_text(json.dumps(record))
    return folder

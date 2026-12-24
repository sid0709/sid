"""A Windows release folder as packaging/release_windows.py build leaves it, small enough to make in a test."""
import base64
import hashlib
import json
import struct
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import setup_payload  # noqa: E402

VERSION = "2.0.1"
COMMIT = "a1b2c3d4e5" * 4
KEY = base64.b64encode(bytes(range(32))).decode()


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def bare_program():
    """A Windows program with one section that ends at byte 1024, and nothing after it."""
    program = bytearray(1024)
    program[:2], program[0x40:0x44] = b"MZ", b"PE\0\0"
    struct.pack_into("<I", program, 0x3C, 0x40)
    struct.pack_into("<H", program, 0x46, 1)
    struct.pack_into("<H", program, 0x54, 240)
    struct.pack_into("<II", program, 0x58 + 240 + 16, 512, 512)
    return bytes(program)


def setup_of(path, archive):
    """A setup program at `path` that carries `archive`."""
    path.write_bytes(bare_program())
    setup_payload.append(path, archive)


def windows_folder(parent, version=VERSION, commit=COMMIT, key=KEY, arch="x86_64", dll=None,
                   engine=b"an engine that exports sid_engine_api", marker=None, line_end="\r\n"):
    """The zip, the setup program, their SHA256SUMS (with the CRLF ends Windows writes) and the record, in
    parent/version."""
    folder = Path(parent) / version
    folder.mkdir(parents=True)
    archive = folder / f"SID-windows-{arch}.zip"
    with zipfile.ZipFile(archive, "w") as zipped:
        zipped.writestr("SID-windows/SID.exe", b"MZ")
        zipped.writestr("SID-windows/SID.dll", dll if dll is not None else b"code " + key.encode() + b" code")
        zipped.writestr("SID-windows/libcef.dll", engine)
        zipped.writestr("SID-windows/vcruntime140.dll", b"the C runtime")
        zipped.writestr("SID-windows/.sid-package", marker if marker is not None else f"{version}\r\n")
    installer = folder / f"SID-windows-{arch}-setup.exe"
    setup_of(installer, archive)
    lines = "".join(f"{digest(path)}  {path.name}{line_end}" for path in (installer, archive))
    (folder / "SHA256SUMS").write_bytes(lines.encode())
    record = {"version": version, "commit": commit, "arch": arch, "public_key": key}
    (folder / "windows-release.json").write_text(json.dumps(record))
    return folder

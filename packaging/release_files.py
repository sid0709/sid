"""The files of a release and what is checked about them: digests, the checksum list, the app's signature, the Tor
binary inside it, the names in the release folder, and the Windows files a release may carry. Split out of release.py
as it was; release.py re-exports every name it had, so `release.sha256` and the others work as before."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import zipfile

import setup_payload

# The Windows files of a release come from packaging/release_windows.py on a Windows PC, which writes this beside them
# (version, commit, architecture, update key); packaging/release_join.py adds them to the Mac's release.
WINDOWS_ARCHES = ("x86_64", "arm64")
WINDOWS_RECORD = "windows-release.json"


def sha256(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def parse_checksums(text):
    """{file name: digest} from the lines of SHA256SUMS."""
    sums = {}
    for line in text.splitlines():
        if line.strip():
            digest, _, name = line.partition("  ")
            sums[name.strip()] = digest.strip()
    return sums


def signature_problems(description, team_id):
    """What is wrong with `codesign -dvv` output for a release: not Developer ID, wrong team, no hardened runtime."""
    problems = []
    if "Signature=adhoc" in description or "Authority=Developer ID Application" not in description:
        problems.append("the app is not signed with a Developer ID Application certificate")
    if team_id and f"TeamIdentifier={team_id}" not in description:
        problems.append(f"the team is not {team_id}")
    if "(runtime)" not in description:
        problems.append("the hardened runtime is off (notarization needs it)")
    return problems


def tor_binary(app):
    """The Tor executable built into the app (Contents/Resources/tor/<version>/tor/tor), or None."""
    found = sorted(Path(app).glob("Contents/Resources/tor/*/tor/tor"))
    return found[0] if found and os.access(found[0], os.X_OK) else None


def folder_names(dist):
    """The files in the release folder (the .DS_Store that Finder leaves when someone looks inside does not count)."""
    return sorted(path.name for path in dist.iterdir() if path.name != ".DS_Store") if dist.is_dir() else []


def windows_names(arch):
    """The two files of a Windows release: the zip the app updates from and the setup program."""
    return [f"SID-windows-{arch}.zip", f"SID-windows-{arch}-setup.exe"]


def windows_setup_problems(setup, archive):
    """What is wrong with the setup program: it must carry exactly the release's zip."""
    try:
        carried = setup_payload.payload_sha256(setup)
    except (OSError, ValueError) as error:
        return [f"{setup.name} cannot be read: {error}"]
    return [] if carried == sha256(archive) else [f"{setup.name} carries another zip than {archive.name}"]


def windows_record(folder):
    """The record beside the Windows files, or None when there is none that can be used."""
    try:
        record = json.loads((Path(folder) / WINDOWS_RECORD).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None
    keys = ("version", "commit", "arch", "public_key")
    if isinstance(record, dict) and all(isinstance(record.get(key), str) and record[key] for key in keys):
        return record if record["arch"] in WINDOWS_ARCHES else None
    return None


def stream_holds(stream, needle, chunk=1 << 20):
    """Whether what `stream` reads holds the bytes `needle`, without keeping more than a chunk of it."""
    tail = b""
    while data := stream.read(chunk):
        window = tail + data
        if needle in window:
            return True
        tail = window[max(0, len(window) - len(needle) + 1):]
    return False


def windows_zip_problems(archive, version, public_key):
    """What is wrong inside the Windows zip: the app would refuse it, or would never update itself from then on."""
    try:
        with zipfile.ZipFile(archive) as zipped:
            held = set(zipped.namelist())
            wanted = ("SID.exe", "SID.dll", "libcef.dll", "vcruntime140.dll", ".sid-package")
            missing = [f"{archive.name} has no SID-windows/{name}" for name in wanted if f"SID-windows/{name}" not in held]
            if missing:
                return missing
            problems = []
            marker = zipped.read("SID-windows/.sid-package").decode("utf-8", "replace").splitlines()
            if not marker or marker[0].strip() != version:
                problems.append(f"{archive.name} is marked as another version than {version}, so the app would refuse it")
            with zipped.open("SID-windows/SID.dll") as library:
                if not stream_holds(library, public_key.encode()):
                    problems.append("SID.dll does not hold the update key, so this copy would never install an update")
            with zipped.open("SID-windows/libcef.dll") as engine:
                if not stream_holds(engine, b"sid_engine"):
                    problems.append("libcef.dll is not Sid's patched CEF: the build used another engine (SID_CEF_DIST)")
            return problems
    except (OSError, zipfile.BadZipFile) as error:
        return [f"{archive.name} cannot be read: {error}"]


def windows_problems(folder, version, commit=None, public_key=None):
    """What keeps a Windows build from being part of the release of `version`, one line each. `commit` and `public_key`
    are what the release is built from and what will sign it, when the caller knows them."""
    folder = Path(folder)
    record = windows_record(folder)
    if record is None:
        return [f"{folder} has no usable {WINDOWS_RECORD}: give the target/dist/<version> folder that "
                "packaging/release_windows.py build leaves on the Windows PC"]
    problems = []
    if record["version"] != version:
        problems.append(f"it is Sid {record['version']}, and this release is {version}")
    if commit and record["commit"] != commit:
        problems.append(f"it was built from {record['commit'][:9]}, and this release is {commit[:9]}: "
                        "build the Windows files again from that commit")
    if public_key and record["public_key"] != public_key:
        problems.append("it was built with another update key, so it would refuse every update this release key signs")
    checksums = folder / "SHA256SUMS"
    sums = parse_checksums(checksums.read_text()) if checksums.is_file() else {}
    names = windows_names(record["arch"])
    for name in names:
        if not (folder / name).is_file():
            problems.append(f"{name} is missing")
        elif sums.get(name) != sha256(folder / name):
            problems.append(f"SHA256SUMS has no line for {name} with its digest")
    if (folder / names[0]).is_file():
        problems += windows_zip_problems(folder / names[0], record["version"], record["public_key"])
        if (folder / names[1]).is_file():
            problems += windows_setup_problems(folder / names[1], folder / names[0])
    return problems

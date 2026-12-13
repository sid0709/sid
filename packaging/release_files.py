"""The files of a release and what is checked about them: digests, the checksum list, the app's signature, the Tor
binary inside it, and the names in the release folder. Split out of release.py as it was; release.py re-exports
every name, so `release.sha256` and the others work as before."""

from __future__ import annotations

import hashlib
import os
from pathlib import Path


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

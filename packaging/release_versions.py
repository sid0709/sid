"""The versions a release checks before it builds (packaging/release.py): the app's version files agree with Cargo.toml
(AGENTS.md keeps them in step), the tag names the same version, and the notices are current. Moved out of release.py
as it was, which imports it back."""
from __future__ import annotations

import re
from pathlib import Path

import third_party

ROOT = Path(__file__).resolve().parents[1]


class ReleaseError(Exception):
    pass


def read_version(root, relative, pattern):
    text = (Path(root) / relative).read_text()
    found = re.search(pattern, text, re.MULTILINE)
    if not found:
        raise ReleaseError(f"No version in {relative}.")
    return found.group(1)


def workspace_version(root=ROOT):
    return read_version(root, "Cargo.toml", r'^version = "([^"]+)"')


def version_problems(root=ROOT, tag=None):
    """What disagrees: the app's version files (AGENTS.md keeps them in step) and, for a release started by a tag, the tag."""
    cargo = workspace_version(root)
    problems = []
    for name, pattern in (("apps/android/app/build.gradle.kts", r'sidVersionName"\)\.orElse\("([^"]+)"\)'),
                          ("apps/ios/Common.xcconfig", r"^MARKETING_VERSION = (\S+)")):
        found = read_version(root, name, pattern)
        if found != cargo:
            problems.append(f"{name} says {found} and Cargo.toml says {cargo}")
    if tag and tag != f"v{cargo}":
        problems.append(f"the tag is {tag} and Cargo.toml says v{cargo}")
    return problems


def notice_problems(root=ROOT):
    """Every archive carries THIRD_PARTY.md, and a build that finds it older than Cargo.lock writes a new one, so what
    ships would differ from what the tag holds. A release starts from notices that are already current and committed."""
    if third_party.is_current(root, Path(root) / "THIRD_PARTY.md"):
        return []
    return ["THIRD_PARTY.md is older than Cargo.lock: run python3 packaging/third_party.py and commit it"]

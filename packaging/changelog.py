#!/usr/bin/env python3
"""Sid's changelog: checks changelog.json and writes the copy that helpmesid.com publishes.

    python3 packaging/changelog.py check                    is changelog.json well formed? (run it after every edit)
    python3 packaging/changelog.py check --release 2.0.0    ... and ready for the release of 2.0.0 (release-mac.sh)
    python3 packaging/changelog.py check --republish        ... and every entry is a released version (--changelog-only)
    python3 packaging/changelog.py newest                   prints the version of the top entry
    python3 packaging/changelog.py publish --release 2.0.0 --out FILE
    python3 packaging/changelog.py publish --republish --out FILE
                                                            the published copy: each entry with its release tag's date

changelog.json (at the root of this repository) is written by people, or by an AI agent a person asks: nothing makes it
from commits. docs/changelog.md is the guide to what goes in it, packaging/changelog.schema.json the same shape for
editors and agents, and this script is what enforces both. Change the three together.

A release (packaging/release-mac.sh) needs the top entry to be the version in Cargo.toml, and every other entry to be a
version that was released, which is a version with a `vX.Y.Z` tag. The published copy gives each entry the date of its
tag; people never write dates.

Only the Python standard library, from Python 3.9.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CHANGELOG = ROOT / "changelog.json"

KINDS = ("new", "improved", "fix")
TOP_KEYS = {"$schema", "releases"}
RELEASE_KEYS = {"version", "summary", "changes"}
CHANGE_KEYS = {"kind", "area", "title", "body"}
LIMITS = {"summary": 400, "title": 120, "area": 32, "body": 1500}

VERSION = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
TAG = re.compile(r"^v((?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))$")

# The markdown a summary or body may use: paragraphs, lists, **bold**, *italic*, `code` and [links](https://…). Each
# rule is (what it finds, what to write instead). The website renders the same subset and drops anything else.
BLOCKED = [
    (re.compile(r"<[A-Za-z/!?]"), "no HTML (and no <https://…> autolinks): use markdown, [text](https://…) for a link"),
    (re.compile(r"^ {0,3}#{1,6}(\s|$)", re.MULTILINE), "no headings: the page gives each release its own heading"),
    (re.compile(r"!\["), "no images"),
    (re.compile(r"^ {0,3}(```|~~~)", re.MULTILINE), "no code blocks: `inline code` only"),
    (re.compile(r"^ {0,3}>", re.MULTILINE), "no block quotes"),
    (re.compile(r"^ {0,3}\|.*\|\s*$", re.MULTILINE), "no tables"),
    (re.compile(r"^ {0,3}([-*_])( *\1){2,} *$", re.MULTILINE), "no horizontal rules"),
    (re.compile(r"^ {0,3}\[[^\]]+\]:\s", re.MULTILINE), "no reference links: write [text](https://…) in place"),
]
LINK = re.compile(r"\]\(([^)\s]*)")
# What would show as markup in a title or an area, which are plain text (shown as written, `<` included).
MARKUP = re.compile(r"\*\*|__|`|\]\(|^\s*(#|[-*+>] )")


class ChangelogError(Exception):
    pass


def load(path=CHANGELOG):
    """The parsed file; a ChangelogError that says where, when it is not JSON."""
    try:
        text = Path(path).read_text(encoding="utf-8")
    except OSError as error:
        raise ChangelogError(f"{path} cannot be read: {error}") from None
    try:
        return json.loads(text)
    except json.JSONDecodeError as error:
        raise ChangelogError(f"{path} is not valid JSON: line {error.lineno}, column {error.colno}: {error.msg}") from None


def version_key(version):
    return tuple(int(part) for part in version.split("."))


def text_problems(where, value, name, required, markdown):
    """What is wrong with one text field: its type, its length, line breaks or markup where they do not belong."""
    if value is None:
        return [f"{where}: `{name}` is missing"] if required else []
    if not isinstance(value, str):
        return [f"{where}.{name}: must be a string"]
    problems = []
    if not value.strip():
        problems.append(f"{where}.{name}: must not be empty")
    if value != value.strip():
        problems.append(f"{where}.{name}: starts or ends with spaces or line breaks")
    if len(value) > LIMITS[name]:
        problems.append(f"{where}.{name}: {len(value)} characters, at most {LIMITS[name]}")
    if markdown:
        problems += [f"{where}.{name}: {advice}" for pattern, advice in BLOCKED if pattern.search(value)]
        problems += [f"{where}.{name}: the link {url or '(empty)'} must start with https://"
                     for url in LINK.findall(value) if not url.startswith("https://")]
    else:
        if "\n" in value:
            problems.append(f"{where}.{name}: one line only")
        if MARKUP.search(value):
            problems.append(f"{where}.{name}: plain text only, markdown is not rendered here")
    return problems


def change_problems(where, change):
    if not isinstance(change, dict):
        return [f"{where}: must be an object"]
    problems = [f"{where}: unknown field `{key}` (allowed: {', '.join(sorted(CHANGE_KEYS))})"
                for key in change if key not in CHANGE_KEYS]
    kind = change.get("kind")
    if kind is None:
        problems.append(f"{where}: `kind` is missing")
    elif kind not in KINDS:
        problems.append(f"{where}.kind: {json.dumps(kind)} is not one of {', '.join(KINDS)}")
    problems += text_problems(where, change.get("title"), "title", True, False)
    problems += text_problems(where, change.get("area"), "area", False, False)
    problems += text_problems(where, change.get("body"), "body", False, True)
    return problems


def release_entry_problems(where, release):
    if not isinstance(release, dict):
        return [f"{where}: must be an object"]
    problems = []
    for key in release:
        if key == "date":
            problems.append(f"{where}: leave `date` out, the release tool writes it from the release tag")
        elif key not in RELEASE_KEYS:
            problems.append(f"{where}: unknown field `{key}` (allowed: {', '.join(sorted(RELEASE_KEYS))})")
    version = release.get("version")
    if version is None:
        problems.append(f"{where}: `version` is missing")
    elif not isinstance(version, str) or not VERSION.match(version):
        problems.append(f"{where}.version: {json.dumps(version)} is not a version like 2.0.0")
    problems += text_problems(where, release.get("summary"), "summary", False, True)
    changes = release.get("changes")
    if not isinstance(changes, list) or not changes:
        problems.append(f"{where}.changes: must be a list with at least one change")
    else:
        for index, change in enumerate(changes):
            problems += change_problems(f"{where}.changes[{index}]", change)
    return problems


def problems_of(data):
    """Every way the file breaks the rules of docs/changelog.md, each with where it is (`releases[0].changes[2].title`)."""
    if not isinstance(data, dict):
        return ["the file must be a JSON object with a `releases` list"]
    problems = [f"unknown top-level field `{key}` (allowed: releases, $schema)" for key in data if key not in TOP_KEYS]
    releases = data.get("releases")
    if not isinstance(releases, list):
        return problems + ["`releases` must be a list (newest release first)"]
    seen = []
    for index, release in enumerate(releases):
        problems += release_entry_problems(f"releases[{index}]", release)
        version = release.get("version") if isinstance(release, dict) else None
        if isinstance(version, str) and VERSION.match(version):
            if version in seen:
                problems.append(f"releases[{index}]: {version} has two entries; one entry per version")
            elif seen and version_key(version) > version_key(seen[-1]):
                problems.append(f"releases[{index}]: {version} comes after {seen[-1]}; newest first")
            seen.append(version)
    return problems


def released_versions(root=ROOT):
    """{version: date of its tag (YYYY-MM-DD)} for every `vX.Y.Z` tag of the repository."""
    out = subprocess.run(["git", "for-each-ref", "--format=%(refname:strip=2) %(creatordate:short)", "refs/tags/v*"],
                         cwd=root, check=True, capture_output=True, text=True).stdout
    dates = {}
    for line in out.splitlines():
        name, _, date = line.partition(" ")
        found = TAG.match(name)
        if found:
            dates[found.group(1)] = date
    return dates


def release_problems(releases, version, released):
    """What stops the release of `version`: the top entry must be it, and the others released versions."""
    if not releases:
        return [f"changelog.json has no entries: add one for {version} at the top (docs/changelog.md)"]
    newest = releases[0]["version"]
    if newest != version:
        if version_key(newest) > version_key(version):
            return [f"the top entry is {newest}, newer than Cargo.toml's {version}: raise the version or fix the entry"]
        return [f"the top entry is {newest}, not {version}: add the entry of {version} at the top (docs/changelog.md)"]
    return [f"{entry['version']} was never released (it has no tag v{entry['version']}): move what it says into the "
            f"entry of {version} and remove it" for entry in releases[1:] if entry["version"] not in released]


def republish_problems(releases, released):
    """What stops publishing the changelog again without a release: every entry must already be released."""
    if not releases:
        return ["changelog.json has no entries: there is nothing to publish"]
    return [f"{entry['version']} is not released yet (no tag v{entry['version']}): release it with "
            "packaging/release-mac.sh instead" for entry in releases if entry["version"] not in released]


def published(releases, released):
    """The copy the website reads: the same entries, each with `date` after its version, keys in a fixed order."""
    copy = []
    for release in releases:
        entry = {"version": release["version"], "date": released[release["version"]]}
        if "summary" in release:
            entry["summary"] = release["summary"]
        entry["changes"] = [{key: change[key] for key in ("kind", "area", "title", "body") if key in change}
                            for change in release["changes"]]
        copy.append(entry)
    return {"releases": copy}


def checked(path, release=None, republish=False, root=ROOT):
    """The file's releases after every check asked for; a ChangelogError listing all the problems otherwise."""
    data = load(path)
    problems = problems_of(data)
    released = None
    if not problems and (release or republish):
        released = released_versions(root)
        problems = (release_problems(data["releases"], release, released) if release
                    else republish_problems(data["releases"], released))
    if problems:
        raise ChangelogError(f"{Path(path).name} is not ready:\n- " + "\n- ".join(problems)
                             + "\ndocs/changelog.md says how to write it.")
    return data["releases"], released


def plural(count):
    return f"{count} release" if count == 1 else f"{count} releases"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["check", "newest", "publish"])
    parser.add_argument("--file", type=Path, default=CHANGELOG, help="default: changelog.json at the repository root")
    which = parser.add_mutually_exclusive_group()
    which.add_argument("--release", metavar="X.Y.Z", help="the version being released (Cargo.toml's)")
    which.add_argument("--republish", action="store_true", help="every entry must already be released")
    parser.add_argument("--out", type=Path, help="publish: where to write the published copy")
    args = parser.parse_args(argv)
    if args.release and not VERSION.match(args.release):
        parser.error(f"--release {args.release} is not a version like 2.0.0")
    try:
        if args.command == "check":
            releases, _ = checked(args.file, args.release, args.republish)
            say = f"ready for the release of {args.release}" if args.release else "well formed"
            print(f"{args.file.name}: {say} ({plural(len(releases))})")
        elif args.command == "newest":
            releases, _ = checked(args.file)
            if not releases:
                raise ChangelogError(f"{args.file.name} has no entries")
            print(releases[0]["version"])
        else:
            if not args.out or not (args.release or args.republish):
                parser.error("publish needs --out and one of --release or --republish")
            releases, released = checked(args.file, args.release, args.republish)
            if args.release and args.release not in released:
                raise ChangelogError(f"v{args.release} is not tagged yet: release-mac.sh tags it before publishing")
            args.out.parent.mkdir(parents=True, exist_ok=True)
            args.out.write_text(json.dumps(published(releases, released), ensure_ascii=False, indent=2) + "\n",
                                encoding="utf-8")
            print(f"wrote {args.out} ({plural(len(releases))}, newest {releases[0]['version']})")
    except (ChangelogError, subprocess.CalledProcessError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

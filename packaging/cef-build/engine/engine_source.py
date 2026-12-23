#!/usr/bin/env python3
"""Reads the public source of Chromium and CEF without a checkout. Shared by `check_patches.py` (does Sid's engine
fit this version?) and `port_patch.py` (move a patch from one version to the next).

Chromium's files come from chromium.googlesource.com at a release tag (`?format=TEXT`, base64) and CEF's from GitHub at a
commit. A file at a tag or a commit never changes, so every answer is kept on disk (`SID_PATCH_CACHE`, default
`~/.cache/sid-engine-patches`) and a second run is quick. Only the paths of public files are sent. Nothing is
downloaded but single text files: no archive and no checkout. Standard library only (Python 3.9+).
"""
from __future__ import annotations

import ast
import base64
import binascii
import concurrent.futures
import hashlib
import http.client
import json
import os
import posixpath
import re
import subprocess
import threading
import time
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Dict, Iterable, List, Optional, Sequence, Tuple

ENGINE = Path(__file__).resolve().parent
ROOT = ENGINE.parents[2]
MANIFEST = ROOT / "third_party/cef/manifest.toml"
CHROMIUM_URL = "https://chromium.googlesource.com/chromium/src/+/refs/tags/%s/%s?format=TEXT"
# CEF's own repository is on GitHub (it has no mirror on googlesource). Its root is `cef/` in Chromium's tree.
CEF_URL = "https://raw.githubusercontent.com/chromiumembedded/cef/%s/%s"
INDEX_URL = "https://cef-builds.spotifycdn.com/index.json"
SYSTEMS = ("macos", "windows", "linux")
VERSION_PATTERN = re.compile(r"^(\d+\.\d+\.\d+)\+g([0-9a-f]{7,40})\+chromium-(\d+\.\d+\.(\d+)\.\d+)$")


# ---- Versions ----------------------------------------------------------------------------------

@dataclass(frozen=True)
class Version:
    """A CEF build: `158.0.7+g8900448+chromium-158.0.8127.108`."""
    full: str
    short: str
    commit: str
    chromium: str
    branch: str

    @staticmethod
    def parse(text: str) -> "Version":
        found = VERSION_PATTERN.match(text.strip())
        if not found:
            raise SystemExit(f"Not a full CEF version (like 158.0.7+g8900448+chromium-158.0.8127.108): {text!r}")
        return Version(found.group(0), found.group(1), found.group(2), found.group(3), found.group(4))


def manifest_short_version(path: Path = MANIFEST) -> str:
    """`version = "158.0.7"` of third_party/cef/manifest.toml: the one place the repository names its CEF."""
    for line in path.read_text().splitlines():
        found = re.match(r'\s*version\s*=\s*"([^"]*)"', line)
        if found:
            return found.group(1)
    raise SystemExit(f"{path} has no version.")


def installed_full_versions(short: str, roots: Iterable[Path]) -> List[str]:
    """Full versions read from the `archive.json` of CEF SDKs on this machine (what download-cef and the codec build
    both write): the offline way to learn the commit and the Chromium version behind `158.0.7`."""
    found: List[str] = []
    for root in roots:
        for archive in sorted(root.glob("*/cef_*/archive.json")) + sorted(root.glob("cef_*/archive.json")) + sorted(root.glob("archive.json")):
            try:
                name = json.loads(archive.read_text())["name"]
            except (OSError, ValueError, KeyError):
                continue
            match = re.match(r"^cef_binary_(.+?)_[a-z0-9]+_minimal\.tar\.bz2$", name)
            if match and match.group(1).startswith(short + "+") and match.group(1) not in found:
                found.append(match.group(1))
    return found


def resolve_version(text: str, fetcher: Optional["Fetcher"] = None, index_url: str = INDEX_URL,
                    roots: Optional[Sequence[Path]] = None, say: Callable[[str], None] = print) -> Version:
    """A full version as it is, or a short one (158.0.7) looked up in an SDK that is installed and then in CEF's build
    index. Never guessed."""
    if VERSION_PATTERN.match(text.strip()):
        return Version.parse(text)
    short = text.strip().split("+")[0]
    if not re.match(r"^\d+\.\d+\.\d+$", short):
        raise SystemExit(f"Not a CEF version: {text!r}")
    if roots is None:
        roots = [Path(os.environ["CEF_PATH"]).parent] if os.environ.get("CEF_PATH") else []
        roots = list(roots) + [Path.home() / "sid-shell-cef"]
    known = installed_full_versions(short, roots)
    if known:
        return Version.parse(known[0])
    try:
        index = json.loads((fetcher or Fetcher()).get_url(index_url) or b"{}")
        for platform in index.values():
            for entry in platform.get("versions", []):
                if str(entry.get("cef_version", "")).startswith(short + "+"):
                    return Version.parse(entry["cef_version"])
    except (OSError, ValueError, AttributeError, SystemExit) as error:
        say(f"Could not read CEF's build index: {error}")
    raise SystemExit(f"CEF {short}: its commit and Chromium version are in no SDK under {', '.join(map(str, roots))} "
                     f"and not in {index_url}. Give the full version with --cef-version.")


# ---- Fetching, with a cache --------------------------------------------------------------------

def default_cache() -> Path:
    if os.environ.get("SID_PATCH_CACHE"):
        return Path(os.environ["SID_PATCH_CACHE"])
    base = os.environ.get("XDG_CACHE_HOME") or str(Path.home() / ".cache")
    return Path(base) / "sid-engine-patches"


def fetch_from_server(url: str, retries: int = 9) -> Optional[bytes]:
    """The bytes of a public file, None when it is not there (404). Googlesource answers in base64, GitHub's raw files as
    they are. Only a whole answer is returned: one shorter than the length the server gave, or base64 that does not
    decode, is asked for again (a cut answer kept once made every later check say CEF and Chromium do not match)."""
    last: Optional[BaseException] = None
    for attempt in range(retries):
        try:
            request = urllib.request.Request(url, headers={"User-Agent": "sid-engine-patches"})
            with urllib.request.urlopen(request, timeout=60) as answer:
                body = answer.read()
                length = (answer.headers.get("Content-Length") or "").strip()
                if length.isdigit() and len(body) != int(length):
                    raise http.client.IncompleteRead(body, max(int(length) - len(body), 0))
                if url.endswith("format=TEXT"):
                    return base64.b64decode(b"".join(body.split()), validate=True)
                return body
        except urllib.error.HTTPError as error:
            if error.code == 404:
                return None
            last = error
            if error.code in (429, 503):
                time.sleep(min(2 ** attempt, 40))
                continue
        except (urllib.error.URLError, OSError, http.client.HTTPException, binascii.Error) as error:
            last = error
        time.sleep(1.5 * (attempt + 1))
    raise SystemExit(f"Could not read {url}: {last}")


class Fetcher:
    """`get_url` with a disk cache. `transport` is where answers come from (tests give a dictionary's)."""

    def __init__(self, cache: Optional[Path] = None, transport: Optional[Callable[[str], Optional[bytes]]] = None):
        self.cache = Path(cache) if cache else default_cache()
        self.transport = transport or fetch_from_server
        self.network = 0
        self.cached = 0
        self._lock = threading.Lock()

    def get_url(self, url: str) -> Optional[bytes]:
        key = self.cache / hashlib.sha1(url.encode()).hexdigest()
        if key.exists():
            with self._lock:
                self.cached += 1
            return key.read_bytes()
        if key.with_suffix(".404").exists():
            with self._lock:
                self.cached += 1
            return None
        data = self.transport(url)
        with self._lock:
            self.network += 1
        self.cache.mkdir(parents=True, exist_ok=True)
        if data is None:
            key.with_suffix(".404").write_bytes(b"")
        else:
            partial = key.with_suffix(".part-%d" % threading.get_ident())
            partial.write_bytes(data)
            partial.replace(key)
        return data

    def chromium(self, version: Version, path: str) -> Optional[bytes]:
        return self.get_url(CHROMIUM_URL % (version.chromium, path))

    def cef(self, version: Version, path: str) -> Optional[bytes]:
        return self.get_url(CEF_URL % (version.commit, path))


# ---- Patches -----------------------------------------------------------------------------------

def split_patch(text: str) -> List[Tuple[str, bool, str]]:
    """A patch cut by file: (path as it names it (-p0), whether the file is new, that file's part of the text). A part keeps
    its `diff --git` line when it has one."""
    parts = re.split(r"(?m)^(?=diff --git )", text)
    if len(parts) == 1 or not parts[0].strip():
        parts = [part for part in parts if part.strip()]
    if not any(part.startswith("diff --git ") for part in parts):
        parts = re.split(r"(?m)^(?=--- )", text)
        parts = [part for part in parts if part.strip()]
    result: List[Tuple[str, bool, str]] = []
    for part in parts:
        new = re.search(r"(?m)^\+\+\+ ([^\t\n]+)", part)
        old = re.search(r"(?m)^--- ([^\t\n]+)", part)
        if not new or new.group(1) == "/dev/null":
            continue
        result.append((new.group(1), bool(old and old.group(1) == "/dev/null"), part))
    return result


def files_of(patch_text: str) -> List[Tuple[str, bool]]:
    """The files a patch changes, as it names them (-p0), and whether each is new, each once."""
    seen = set()
    result = []
    for path, is_new, _ in split_patch(patch_text):
        if path not in seen:
            seen.add(path)
            result.append((path, is_new))
    return result


def git_apply(folder: Path, patch_text: str, *extra: str) -> Tuple[bool, str]:
    """`git apply -p0` in `folder`, as CEF's patcher applies a patch (whitespace ignored). (ok, message)."""
    result = subprocess.run(["git", "apply", "-p0", "--ignore-whitespace", "--whitespace=nowarn", *extra],
                            cwd=str(folder), input=patch_text.encode(), capture_output=True)
    return result.returncode == 0, (result.stderr or result.stdout).decode(errors="replace").strip()


@dataclass
class QueuedPatch:
    name: str
    folder: str     # relative to Chromium's src; "" for src itself
    text: str
    owner: str      # "CEF" or "Sid"


def cef_patch_queue(fetcher: Fetcher, version: Version) -> List[QueuedPatch]:
    """CEF's own patches of that commit, in CEF's order (`patch/patch.cfg`, read as data and never run)."""
    config = fetcher.cef(version, "patch/patch.cfg")
    if config is None:
        raise SystemExit(f"CEF has no patch/patch.cfg at commit {version.commit}: is the commit right?")
    entries = None
    for node in ast.parse(config.decode()).body:
        if isinstance(node, ast.Assign) and any(getattr(target, "id", "") == "patches" for target in node.targets):
            entries = ast.literal_eval(node.value)
    if entries is None:
        raise SystemExit("Could not read the list of patches from CEF's patch.cfg.")
    with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
        texts = list(pool.map(lambda entry: fetcher.cef(version, f"patch/patches/{entry['name']}.patch"), entries))
    queue = []
    for entry, data in zip(entries, texts):
        if data is None:
            raise SystemExit(f"CEF's list names {entry['name']}.patch, which is not in its repository.")
        queue.append(QueuedPatch(entry["name"], entry.get("path", ""), data.decode(errors="replace"), "CEF"))
    return queue


def sid_patch_files(patches_dir: Path, system: str) -> Dict[str, Dict[str, Path]]:
    """Sid's patches for a system, as the build takes them: every system's (`common`) and the system's own, one list by
    name for each kind (`chromium`, `cef`). A name in two places is an error."""
    result: Dict[str, Dict[str, Path]] = {}
    for kind in ("chromium", "cef"):
        found: Dict[str, Path] = {}
        for part in ("common", system):
            folder = Path(patches_dir) / part / kind
            for patch in sorted(folder.glob("*.patch")) if folder.is_dir() else []:
                if patch.name in found:
                    raise SystemExit(f"patches: {kind}/{patch.name} is both a patch of every system and one of {system}'s.")
                found[patch.name] = patch
        result[kind] = dict(sorted(found.items()))
    return result


def sid_patch_queue(patches_dir: Path, system: str) -> List[QueuedPatch]:
    """The queue the build makes: Chromium's patches first, then CEF's, each by name (`sid_<kind>_<stem>`)."""
    queue = []
    for kind, folder in (("chromium", ""), ("cef", "cef")):
        for name, path in sid_patch_files(patches_dir, system)[kind].items():
            queue.append(QueuedPatch(f"sid_{kind}_{path.stem}", folder, path.read_text(), "Sid"))
    return queue


# ---- A partial tree ----------------------------------------------------------------------------

class Tree:
    """The files of Chromium and of CEF that some patches touch, fetched once, on first need, into a work folder laid out as
    Chromium's `src` is (CEF's files under `cef/`)."""

    def __init__(self, work: Path, version: Version, fetcher: Fetcher):
        self.work = Path(work)
        self.version = version
        self.fetcher = fetcher
        self.have: Dict[str, bool] = {}
        self.work.mkdir(parents=True, exist_ok=True)

    def fetch_one(self, relative: str) -> Optional[bytes]:
        if relative == "cef" or relative.startswith("cef/"):
            return self.fetcher.cef(self.version, relative[len("cef/"):])
        return self.fetcher.chromium(self.version, relative)

    def want(self, relatives: Iterable[str]) -> List[str]:
        """Fetches the files (in parallel) that are not here yet; returns those that are in neither repository."""
        todo = [relative for relative in dict.fromkeys(relatives) if relative not in self.have]
        if todo:
            with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
                answers = list(pool.map(self.fetch_one, todo))
            for relative, data in zip(todo, answers):
                self.have[relative] = data is not None
                if data is not None:
                    target = self.work / relative
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_bytes(data)
        return [relative for relative in dict.fromkeys(relatives) if not self.have.get(relative, False)]

    def read(self, relative: str) -> Optional[str]:
        path = self.work / relative
        return path.read_text(errors="surrogateescape") if path.is_file() else None

    def apply(self, folder: str, patch_text: str, only: Optional[Sequence[str]] = None) -> Tuple[bool, str]:
        """Applies a patch in `folder` (relative to `src`). `only` limits it to those files (as the patch names them): CEF's
        patches carry hundreds of files, and a porting run needs a few."""
        target = self.work / folder
        target.mkdir(parents=True, exist_ok=True)
        extra = [f"--include={path}" for path in only] if only else []
        return git_apply(target, patch_text, *extra)


def relative_to_src(folder: str, path: str) -> str:
    """A path a patch names, as a path from Chromium's `src`, with `/` on every system: it is also a path in the
    repositories the files are fetched from."""
    return posixpath.normpath(posixpath.join(folder, path))


def base_tree(fetcher: Fetcher, version: Version, work: Path, wanted: Sequence[str], queue: Optional[List[QueuedPatch]] = None,
              say: Callable[[str], None] = lambda text: None) -> Tuple[Tree, List[QueuedPatch]]:
    """A tree with the files `wanted` (paths from `src`) as the build has them when Sid's patches come: Chromium's files at
    the tag with CEF's own patches applied, in CEF's order. Only the changes CEF's patches make to those files are
    applied. A file CEF's patch makes new is created. Returns the tree and the queue it used."""
    tree = Tree(work, version, fetcher)
    queue = queue if queue is not None else cef_patch_queue(fetcher, version)
    wanted_set = set(wanted)
    missing = tree.want(wanted)
    new_here = set(missing)
    for patch in queue:
        names = files_of(patch.text)
        mine = [(path, is_new) for path, is_new in names if relative_to_src(patch.folder, path) in wanted_set]
        if not mine:
            continue
        # A file this patch creates is not in the repositories; one it changes is already here.
        for path, is_new in mine:
            relative = relative_to_src(patch.folder, path)
            if is_new:
                new_here.discard(relative)
        ok, message = tree.apply(patch.folder, patch.text, [path for path, _ in mine])
        if not ok:
            raise SystemExit(f"CEF's own patch {patch.name} does not apply to the files it shares with Sid's "
                             f"({', '.join(path for path, _ in mine)}) at {version.full}: CEF and Chromium do not match, or "
                             f"an earlier patch of CEF's changed them.\n{message}")
        say(f"  CEF's {patch.name}: {len(mine)} file(s) of Sid's")
    return tree, queue

"""distrib to install: the layout download-cef makes, the index documents and the build record (split out of build.py)."""

from __future__ import annotations

import hashlib
import json
import os
import platform
import shutil
import tarfile
import time
from pathlib import Path
from typing import Dict, Optional, Sequence, Tuple

from cefbuild_config import Failure, INDEX_PLATFORMS, SCRIPT_REVISION
from cefbuild_host import Host, Pins
from cefbuild_system import run_capture
from cefbuild_context import Context
from cefbuild_engine import engine_summary


# ---- distrib → install ------------------------------------------------------------------------

def sha1_file(path: Path) -> str:
    digest = hashlib.sha1()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def find_distribution(ctx: Context) -> Tuple[Path, Path]:
    """(the archive, the unpacked folder) make_distrib wrote for the pinned version."""
    name = ctx.pins.archive_name(ctx.host)
    archive = ctx.distrib_dir / name
    if not archive.is_file():
        raise Failure(f"make_distrib did not write {archive}. Look in {ctx.distrib_dir} and the distrib log.")
    return archive, ctx.distrib_dir / name[: -len(".tar.bz2")]


def layout_like_download_cef(extracted: Path, target: Path, host_os: str) -> None:
    """The renames download-cef 3.0.1 makes after it unpacks a CEF archive (`extract_target_archive`): Release
    becomes the folder, on Windows and Linux Resources/* joins it, and the cmake files, headers, libcef_dll and
    CREDITS.html come in; the rest is left behind."""
    if target.exists():
        shutil.rmtree(target)
    os.rename(extracted / "Release", target)
    if host_os != "macos":
        for entry in sorted((extracted / "Resources").iterdir()):
            os.rename(entry, target / entry.name)
    for name in ("CMakeLists.txt", "cmake", "include", "libcef_dll", "CREDITS.html"):
        os.rename(extracted / name, target / name)


def safe_extract(archive: Path, destination: Path) -> None:
    """Unpacks a .tar.bz2 of ours, refusing a member that would land outside the destination."""
    with tarfile.open(archive, "r:bz2") as tar:
        root = destination.resolve()
        for member in tar.getmembers():
            if not (destination / member.name).resolve().is_relative_to(root):
                raise Failure(f"The archive has a member outside its folder: {member.name}")
        tar.extractall(destination)


def archive_json_text(name: str, sha1: str) -> str:
    """What download-cef writes as archive.json (serde's pretty JSON of its CefFile)."""
    return json.dumps({"type": "minimal", "name": name, "sha1": sha1}, indent=2)


def index_document(host: Host, pins: Pins, name: str, sha1: str, size: int, when: Optional[str] = None) -> dict:
    """An index.json with this build as the only entry of its platform, in the schema of CEF's own index (every
    platform key present, because download-cef requires them)."""
    document: Dict[str, dict] = {key: {"versions": []} for key in INDEX_PLATFORMS}
    document[host.index_key]["versions"].append({
        "type": "minimal",
        "cef_version": pins.cef_version,
        "chromium_version": pins.chromium,
        "channel": "stable",
        "files": [{"type": "minimal", "name": name, "sha1": sha1, "size": size,
                   "last_modified": when or time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime())}],
    })
    return document


def merge_index_documents(documents: Sequence[dict]) -> dict:
    """One index from several (one per platform): the versions of each platform are joined, a version once."""
    merged: Dict[str, dict] = {key: {"versions": []} for key in INDEX_PLATFORMS}
    for document in documents:
        for key, platform_entry in document.items():
            if key not in merged:
                merged[key] = {"versions": []}
            seen = {version["cef_version"] for version in merged[key]["versions"]}
            for version in platform_entry.get("versions", []):
                if version["cef_version"] not in seen:
                    merged[key]["versions"].append(version)
                    seen.add(version["cef_version"])
    return merged


def do_install(ctx: Context, say=print) -> Path:
    archive, _ = find_distribution(ctx)
    sha1 = sha1_file(archive)
    install = ctx.install_dir
    install.mkdir(parents=True, exist_ok=True)
    temporary = install / ".unpack"
    if temporary.exists():
        shutil.rmtree(temporary)
    temporary.mkdir()
    try:
        say(f"    unpacking {archive.name}")
        safe_extract(archive, temporary)
        extracted = temporary / archive.name[: -len(".tar.bz2")]
        if not extracted.is_dir():
            raise Failure(f"{archive.name} does not hold a folder of that name.")
        for name in ("LICENSE.txt", "README.txt"):
            if (extracted / name).is_file():
                shutil.copy2(extracted / name, install / f"CEF-{name}")
        target = ctx.sdk_dir
        layout_like_download_cef(extracted, target, ctx.host.os)
    finally:
        shutil.rmtree(temporary, ignore_errors=True)
    (target / "archive.json").write_text(archive_json_text(archive.name, sha1))
    kept = install / archive.name
    if kept.exists():
        kept.unlink()
    shutil.copy2(archive, kept)
    size = kept.stat().st_size
    fragment = install / f"index-{ctx.host.index_key}.json"
    fragment.write_text(json.dumps(index_document(ctx.host, ctx.pins, archive.name, sha1, size), indent=2) + "\n")
    (install / "sid-build.json").write_text(json.dumps(build_record(ctx, archive.name, sha1), indent=2, sort_keys=True) + "\n")
    say(f"    installed {target}")
    say(f"    CEF_PATH={target}")
    return target


def build_record(ctx: Context, archive_name: str, sha1: str) -> dict:
    """What a build was made with, kept beside the SDK (and published with it)."""
    return {
        "script_revision": SCRIPT_REVISION,
        "cef_version": ctx.pins.cef_version,
        "chromium": ctx.pins.chromium,
        "platform": ctx.host.index_key,
        "profile": ctx.options.profile,
        "pgo": ctx.pgo,
        "gn_args": ctx.gn,
        "thinlto_jobs": ctx.resources.thinlto_jobs,
        "ninja_jobs": ctx.resources.jobs,
        "archive": archive_name,
        "sha1": sha1,
        "codecs": {"h264": True, "aac": True, "widevine_cdm": False},
        "engine": engine_summary(ctx),
        "built": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "tools": {"python": platform.python_version(), "xcode": run_capture(["xcodebuild", "-version"]).replace("\n", ", ")
                  if platform.system() == "Darwin" else ""},
    }

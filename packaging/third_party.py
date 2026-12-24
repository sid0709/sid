#!/usr/bin/env python3
"""Writes THIRD_PARTY.md: the licences of everything in Sid that is somebody else's work.

The root LICENSE says that it covers everything in this repository except what THIRD_PARTY.md lists as the work of
others, and the release packaging puts THIRD_PARTY.md into every archive (packaging/notices.py). This builds it from
`cargo metadata --offline`: every crate that can end up in a Sid binary (the normal dependencies of the workspace's
crates, on every platform, so the file is the same for each archive) with its version, licence and source, and the
licence texts found in each crate's own folder of the Cargo registry, written once per distinct text. After the
crates come the notices that are not crates: CEF, Chromium and FFmpeg, whose own texts travel in the app next to it.

    python3 packaging/third_party.py             write THIRD_PARTY.md in the repository root
    python3 packaging/third_party.py --check     exit 1 when the file is not what Cargo.lock would make now
    python3 packaging/third_party.py --stdout    print it

Only the Python standard library, and cargo on PATH. The result does not depend on the date or the machine.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from collections import OrderedDict
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Sequence, Set, Tuple

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "THIRD_PARTY.md"
# The face Sid's screens are drawn in comes with Sid, built into the program (`design_tokens::text`).
FIGTREE_LICENSE = ROOT / "crates" / "design-tokens" / "fonts" / "OFL.txt"
MANIFEST = ROOT / "third_party/cef/manifest.toml"
# Workspace crates that are tools of this repository, not parts of a release.
NOT_SHIPPED = {"sid-bench", "sid-harness"}
LICENSE_FILE = re.compile(r"^(licen[sc]e|copying|unlicen[sc]e|notice|copyright)(?![a-z])", re.IGNORECASE)
MAX_LICENSE_BYTES = 200_000
STAMP = "cargo-lock-sha256"
# Licences whose terms ask for more than keeping the notice: the file says where their source is.
COPYLEFT = re.compile(r"\b(L?GPL|AGPL|MPL|EPL|EUPL|CDDL|OSL)\b", re.IGNORECASE)


class Crate:
    """A crate that is somebody else's work and can end up in a Sid binary."""

    def __init__(self, package: dict):
        self.name: str = package["name"]
        self.version: str = package["version"]
        self.license: str = (package.get("license") or "").strip()
        self.license_file: str = package.get("license_file") or ""
        self.repository: str = package.get("repository") or package.get("homepage") or ""
        self.source: str = package.get("source") or ""
        self.directory = Path(package["manifest_path"]).parent
        self.authors: List[str] = package.get("authors") or []

    @property
    def key(self) -> Tuple[str, str]:
        return (self.name.lower(), self.version)

    def origin(self) -> str:
        if self.source.startswith("registry+"):
            return f"https://crates.io/crates/{self.name}/{self.version}"
        if self.source.startswith("git+"):
            return self.source[4:].split("#")[0].split("?")[0]
        return self.repository or "this repository"

    def author_names(self) -> str:
        """The authors of the manifest, names only (no e-mail addresses)."""
        names = [re.sub(r"\s*<[^>]*>", "", author).strip() for author in self.authors]
        return ", ".join(name for name in names if name)

    def license_texts(self) -> List[Tuple[str, str]]:
        """(file name, text) of each licence file in the crate's folder, in name order."""
        names: Set[str] = set()
        if self.directory.is_dir():
            for entry in self.directory.iterdir():
                if entry.is_file() and LICENSE_FILE.match(entry.name):
                    names.add(entry.name)
        if self.license_file:
            candidate = self.directory / self.license_file
            if candidate.is_file():
                names.add(self.license_file)
        found: List[Tuple[str, str]] = []
        for name in sorted(names, key=str.lower):
            path = self.directory / name
            try:
                if path.stat().st_size > MAX_LICENSE_BYTES:
                    continue
                text = path.read_bytes().decode("utf-8", errors="replace")
            except OSError:
                continue
            found.append((name, text))
        return found


def run_metadata(root: Path = ROOT) -> dict:
    result = subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"], cwd=str(root),
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8")
    if result.returncode != 0:
        raise SystemExit("cargo metadata --offline failed (is every crate in the Cargo registry? run cargo fetch):\n"
                         + result.stderr[-800:])
    return json.loads(result.stdout)


def shipped_crates(metadata: dict) -> List[Crate]:
    """The packages reachable from the workspace's crates through normal (not dev, not build) dependencies, minus
    the crates that are Sid's own. Platform-specific dependencies are all included."""
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    members = [member for member in metadata["workspace_members"] if packages[member]["name"] not in NOT_SHIPPED]
    seen: Set[str] = set()
    stack = list(members)
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        for dependency in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
                stack.append(dependency["pkg"])
    workspace = set(metadata["workspace_members"])
    crates = [Crate(packages[identifier]) for identifier in seen if identifier not in workspace]
    return sorted(crates, key=lambda crate: crate.key)


def normalize(text: str) -> str:
    """A licence text with line ends and trailing spaces made alike, so that copies of one text are one."""
    lines = [line.rstrip() for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n")]
    return "\n".join(lines).strip("\n")


def group_texts(crates: Iterable[Crate]) -> "OrderedDict[str, Dict[str, object]]":
    """{sha256 of a normalized text: {"text": …, "users": [crate labels], "files": {file names}}}, most used first."""
    groups: Dict[str, Dict[str, object]] = {}
    for crate in crates:
        label = f"{crate.name} {crate.version}"
        for file_name, raw in crate.license_texts():
            text = normalize(raw)
            if not text:
                continue
            digest = hashlib.sha256(text.encode()).hexdigest()
            group = groups.setdefault(digest, {"text": text, "users": [], "files": set()})
            group["users"].append(label)  # type: ignore[union-attr]
            group["files"].add(file_name)  # type: ignore[union-attr]
    ordered = sorted(groups.items(), key=lambda item: (-len(item[1]["users"]), item[1]["text"]))  # type: ignore[arg-type]
    return OrderedDict(ordered)


def fence(text: str) -> str:
    """A code fence longer than any run of backticks in the text."""
    longest = max((len(run) for run in re.findall(r"`+", text)), default=0)
    ticks = "`" * max(3, longest + 1)
    return f"{ticks}text\n{text}\n{ticks}"


def read_manifest_version() -> str:
    for line in MANIFEST.read_text(encoding="utf-8").splitlines():
        found = re.match(r'\s*version\s*=\s*"([^"]*)"', line)
        if found:
            return found.group(1)
    return "unknown"


def lock_digest(root: Path = ROOT) -> str:
    lock = root / "Cargo.lock"
    if not lock.is_file():
        return "none"
    # A Windows checkout may hold CRLF; the stamp in THIRD_PARTY.md is of the LF file.
    return hashlib.sha256(lock.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def cef_notice(cef_version: str) -> str:
    return f"""## Chromium Embedded Framework, Chromium and FFmpeg

Sid shows web pages with the Chromium Embedded Framework (CEF), built on Chromium. The version Sid is built against is
CEF {cef_version} (`third_party/cef/manifest.toml`).

- CEF is licensed under the BSD 3-Clause licence; its text is in `CEF/LICENSE.txt` in each Sid package.
- Chromium and the libraries it contains (Blink, V8, Skia, ANGLE, Dawn, ICU, HarfBuzz, FreeType, zlib, BoringSSL, protobuf,
  libwebp, libvpx, libaom, dav1d, Opus and many more) have their own licences, listed with their texts in `CEF/CREDITS.html`
  in each Sid package. That file is generated by Chromium's build from its own third-party metadata and is the complete list.
- Chromium's media stack uses FFmpeg (libavcodec, libavformat and libavutil), licensed under the GNU LGPL, version 2.1 or
  later. The FFmpeg source of the Chromium that CEF is built on is at
  <https://chromium.googlesource.com/chromium/third_party/ffmpeg>, and FFmpeg's own at <https://ffmpeg.org/>. Sid does not
  change FFmpeg.
- Sid's own build of CEF with H.264 and AAC (`docs/cef-codecs.md`, `packaging/cef-build/`) compiles Chromium's FFmpeg with
  the decoders for those codecs (`proprietary_codecs=true ffmpeg_branding=Chrome`). H.264 and AAC are covered by patents
  that are licensed through patent pools; the publisher of a build that decodes them is responsible for those licences.
  `CEF/CODECS.txt` in a package built that way says what the build contains. Widevine (DRM) is not included.
"""


def fonts_notice(license_path: Path = FIGTREE_LICENSE) -> str:
    license_text = license_path.read_text(encoding="utf-8", errors="replace").strip() if license_path.is_file() else "SIL Open Font License, Version 1.1"
    return f"""## Fonts

Sid's screens are drawn in Figtree, by The Figtree Project Authors (<https://github.com/erikdkennedy/figtree>), whose
regular, medium, semibold and bold faces are built into Sid (`crates/design-tokens/fonts/`). Figtree is licensed under
the SIL Open Font License, Version 1.1:

{fence(license_text)}
"""


def render(crates: Sequence[Crate], cef_version: str, digest: str) -> str:
    groups = group_texts(crates)
    lines: List[str] = []
    out = lines.append
    out("# Third-party notices")
    out("")
    out(f"<!-- {STAMP}: {digest} -->")
    out("<!-- Generated by packaging/third_party.py from `cargo metadata --offline`. Do not edit by hand: run it again. -->")
    out("")
    out("Sid is built on the work of others. The root `LICENSE` covers Sid's own code, designs and names, and everything that")
    out("is listed here keeps its own licence, which Sid's licence does not change. This file lists the Rust crates that can end")
    out("up in a Sid program (with each one's licence and where it comes from), the texts of those licences, and the notices")
    out("for CEF, Chromium and FFmpeg and for the font Sid's screens are drawn in. It is the same in every Sid package; a")
    out("package that lacks a platform's crate lists a few more than it uses.")
    out("")
    out(cef_notice(cef_version).rstrip())
    out("")
    out(fonts_notice().rstrip())
    out("")
    out("## The mobile apps")
    out("")
    out("The iOS and Android apps (`apps/`) are separate programs. They link the same Rust crates as listed below, built for")
    out("their platforms, and list the notices of the platform libraries they use in their own About screens and project files.")
    out("")
    out(f"## Rust crates ({len(crates)})")
    out("")
    out("Where a licence is an `OR` choice, Sid takes the one that is the permissive one of the choices (MIT, Apache-2.0, BSD or")
    out("Zlib); where it names more than one licence, all of them apply to that crate.")
    out("")
    out("| Crate | Version | Licence | Source |")
    out("|---|---|---|---|")
    for crate in crates:
        licence = crate.license or (f"see {crate.license_file}" if crate.license_file else "not stated in the manifest")
        out(f"| {crate.name} | {crate.version} | {licence.replace('|', '/')} | {crate.origin()} |")
    out("")
    copyleft = [crate for crate in crates if COPYLEFT.search(crate.license)]
    if copyleft:
        out("### Crates whose licence asks for more than keeping the notice")
        out("")
        out("These are used unmodified, as published on crates.io, and their source is at the address in the table above")
        out("(and in the crate's own repository). Where a licence is an `OR` choice that includes a permissive one, Sid takes")
        out("the permissive one.")
        out("")
        for crate in copyleft:
            out(f"- {crate.name} {crate.version}: {crate.license}")
        out("")
    missing = [crate for crate in crates if not crate.license_texts()]
    if missing:
        out("### Crates that ship no licence file")
        out("")
        out("The crates below do not carry the text of their licence in their package. Their manifest names the licence (in the")
        out("table above) and their authors, and the standard text of that licence is in the next section where another crate")
        out("carries it. Their source and copyright notices are at the address given for each.")
        out("")
        for crate in missing:
            who = f"; by {crate.author_names()}" if crate.author_names() else ""
            out(f"- {crate.name} {crate.version}: {crate.license or 'no licence stated'} ({crate.origin()}{who})")
        out("")
    out(f"## Licence texts ({len(groups)} distinct)")
    out("")
    out("Each text is given once, with the crates that carry it.")
    out("")
    for index, group in enumerate(groups.values(), start=1):
        users = sorted(set(group["users"]))  # type: ignore[arg-type]
        files = ", ".join(sorted(group["files"]))  # type: ignore[arg-type]
        out(f"### {index}. {files}")
        out("")
        out("Used by: " + ", ".join(users))
        out("")
        out(fence(str(group["text"])))
        out("")
    return "\n".join(lines).rstrip("\n") + "\n"


def generate(root: Path = ROOT, metadata: Optional[dict] = None) -> str:
    metadata = metadata or run_metadata(root)
    return render(shipped_crates(metadata), read_manifest_version(), lock_digest(root))


def current_stamp(text: str) -> Optional[str]:
    found = re.search(rf"<!-- {STAMP}: ([0-9a-f]+|none) -->", text)
    return found.group(1) if found else None


def is_current(root: Path = ROOT, output: Path = OUTPUT) -> bool:
    """Whether the file exists and was made from the Cargo.lock that is there now (cheap: no cargo)."""
    return output.is_file() and current_stamp(output.read_text(encoding="utf-8", errors="replace")) == lock_digest(root)


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true", help="exit 1 when THIRD_PARTY.md is missing or older than Cargo.lock")
    parser.add_argument("--stdout", action="store_true", help="print the text instead of writing the file")
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args(argv)
    if args.check:
        if is_current(output=args.output):
            print(f"{args.output.name} matches Cargo.lock.")
            return 0
        print(f"{args.output.name} is missing or was made from another Cargo.lock: run python3 packaging/third_party.py",
              file=sys.stderr)
        return 1
    text = generate()
    if args.stdout:
        sys.stdout.write(text)
        return 0
    args.output.write_text(text, encoding="utf-8")
    print(f"Wrote {args.output} ({len(text) // 1024} KB)")
    return 0


if __name__ == "__main__":
    sys.exit(main())

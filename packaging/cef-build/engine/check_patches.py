#!/usr/bin/env python3
"""Do Sid's engine patches fit a Chromium and CEF version? Answered in minutes from the public source, before anything big is downloaded.

  check_patches.py                              the CEF version of third_party/cef/manifest.toml, every system in turn
  check_patches.py --cef-version 160.0.3        a short version is looked up in an SDK on this machine, then in CEF's build index
  check_patches.py --cef-version 158.0.7+g8900448+chromium-158.0.8127.108 --system macos      (how packaging/cef-build/build.py calls it)
  check_patches.py --keep                       keep the work folder, to look at a patch that failed by hand

For each system it does what the build does at its patch step, on copies: it takes the files Sid's patches touch from Chromium's repository
at the version's tag and from CEF's repository at its commit, applies CEF's own patches to them in CEF's order, then Sid's (every system's and
the system's own, Chromium's first and CEF's after, each by name), and says which patch does not apply. Then three more questions that need
no checkout either:
  - do the files Sid adds (src/, include/) include only headers that exist at that version? (a renamed or moved header is the usual
    first break of a new Chromium)
  - do the Chromium and CEF functions Sid's own code and hooks call still exist? (anchors.txt: one `file :: regex` per line)
  - does each `sid::Name` a patch calls exist in a header of Sid's? And does engine/REVISION say what include/sid_engine.h says?
It cannot say whether Sid's C++ compiles: `build.py --compile-first` builds Sid's own files first, a few minutes into the build.

Exit code: 0 when everything fits (a patch to a file of another repository, such as Skia, is not checked), 1 otherwise.
Nothing is written outside a temporary folder and the cache of public files (`SID_PATCH_CACHE`, default ~/.cache/sid-engine-patches).
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import engine_source as es  # noqa: E402

ENGINE = es.ENGINE
PATCHES = ENGINE / "patches"
TTY = sys.stdout.isatty()
# Directories of Chromium's tree that are other repositories (DEPS): their files are not at the tag of chromium/src.
OTHER_REPOSITORIES = ("third_party/skia/", "third_party/icu/", "third_party/abseil-cpp/", "third_party/angle/", "third_party/dawn/",
                      "third_party/webrtc/", "third_party/perfetto/", "third_party/protobuf/", "third_party/boringssl/",
                      "third_party/libxml/", "third_party/harfbuzz-ng/", "third_party/freetype/", "third_party/ffmpeg/", "v8/")
# Headers that a build generates, and so no repository holds.
GENERATED_HEADER = re.compile(r"(\.mojom[^/]*\.h|buildflags?\.h|_buildflags\.h|/features\.h|_jni\.h|\.pb\.h|cef_version\.h|/generated/)")
CHROMIUM_ROOTS = ("base/", "build/", "chrome/", "components/", "content/", "extensions/", "net/", "ui/", "url/", "skia/", "services/",
                  "mojo/", "media/", "gpu/", "device/", "third_party/blink/", "cef/", "include/")
KEYWORDS = set("""alignas alignof and auto bool break case catch char class const constexpr continue decltype default delete do double else enum
explicit extern false float for friend goto if inline int long mutable namespace new noexcept nullptr operator private protected public return
short signed sizeof static static_assert static_cast struct switch template this throw true try typedef typename union unsigned using virtual
void volatile while std base blink sid gfx ui content extensions string size_t uint8_t uint32_t int64_t uint64_t""".split())


def paint(code: str, text: str) -> str:
    return f"\x1b[{code}m{text}\x1b[0m" if TTY else text


@dataclass
class SystemResult:
    system: str
    applied: int = 0
    failed: List[Tuple[str, str]] = field(default_factory=list)
    unchecked: List[str] = field(default_factory=list)
    warnings: List[str] = field(default_factory=list)
    cef_mismatch: str = ""


# ---- Patches -----------------------------------------------------------------------------------

def check_patches(system: str, version: es.Version, fetcher: es.Fetcher, work: Path, say, verbose: bool = False,
                  patches_dir: Optional[Path] = None) -> SystemResult:
    result = SystemResult(system)
    queue = es.sid_patch_queue(patches_dir or PATCHES, system)
    say(f"{len(queue)} patches of Sid's for {system}.")
    wanted: List[str] = []
    for patch in queue:
        for path, is_new in es.files_of(patch.text):
            if not is_new:
                wanted.append(es.relative_to_src(patch.folder, path))
    try:
        tree, _ = es.base_tree(fetcher, version, work / system, wanted)
    except SystemExit as error:
        result.cef_mismatch = str(error)
        say(paint("31;1", "CEF's own patches do not apply to the files Sid shares with them:"))
        say("  " + str(error).replace("\n", "\n  "))
        return result
    for index, patch in enumerate(queue, 1):
        names = es.files_of(patch.text)
        relatives = [es.relative_to_src(patch.folder, path) for path, is_new in names if not is_new]
        missing = [relative for relative in relatives if not tree.have.get(relative, False)]
        if missing and len(missing) == len(relatives) and all(m.startswith(OTHER_REPOSITORIES) for m in missing):
            result.unchecked.append(patch.name)
            say(f"  [{index:2d}/{len(queue)}] {paint('33', 'not checked')}  {patch.name}  ({missing[0]} is in another repository)")
            continue
        ok, message = tree.apply(patch.folder, patch.text)
        if ok:
            result.applied += 1
            say(f"  [{index:2d}/{len(queue)}] {paint('32', 'applies')}      {patch.name}")
        else:
            result.failed.append((patch.name, message))
            say(f"  [{index:2d}/{len(queue)}] {paint('31;1', 'DOES NOT APPLY')}  {patch.name}")
            for line in message.splitlines()[:6]:
                say(f"            {line}")
    result.warnings = identifier_warnings(tree, queue)
    if verbose:
        for warning in result.warnings:
            say(f"  {paint('33', 'hint')}  {warning}")
    elif result.warnings:
        say(f"  {len(result.warnings)} hints: names a hook line uses that appear nowhere else in its file (most are functions of headers; "
            f"--verbose lists them)")
    return result


def identifier_warnings(tree: es.Tree, queue: Sequence[es.QueuedPatch]) -> List[str]:
    """A name that a hook line uses and that appears nowhere else in its file is likely to be one that Chromium renamed. A hint, not
    a verdict: a name from a header the file includes can be genuine."""
    warnings = []
    for patch in queue:
        for path, is_new in es.files_of(patch.text):
            if is_new:
                continue
            text = tree.read(es.relative_to_src(patch.folder, path))
            part = next((part for file, _, part in es.split_patch(patch.text) if file == path), "")
            if text is None:
                continue
            for line in part.splitlines():
                if not line.startswith("+") or line.startswith("+++"):
                    continue
                code = re.sub(r'"(\\.|[^"\\])*"', '""', line[1:]).split("//")[0]
                if code.lstrip().startswith("#") or not code.strip():
                    continue
                for token in set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", code)):
                    if token in KEYWORDS or token.isupper() or len(token) < 4 or "_" not in token.strip("_") and not token[0].isupper():
                        continue
                    if re.search(r"\bsid::" + re.escape(token) + r"\b", code):
                        continue
                    if len(re.findall(r"\b" + re.escape(token) + r"\b", text)) < 2:
                        warnings.append(f"{patch.name}: `{token}` is used by Sid's line in {path} and appears nowhere else in it")
    return sorted(set(warnings))


# ---- Anchors, includes, hooks, revision --------------------------------------------------------

def read_anchors(path: Path) -> List[Tuple[str, str, str]]:
    anchors = []
    for number, line in enumerate(path.read_text().splitlines(), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        if " :: " not in line:
            raise SystemExit(f"{path}:{number}: expected `path :: regex`")
        file, regex = line.split(" :: ", 1)
        anchors.append((file.strip(), regex.strip(), f"{path.name}:{number}"))
    return anchors


def fetch_text(fetcher: es.Fetcher, version: es.Version, path: str) -> Optional[str]:
    data = fetcher.cef(version, path[len("cef/"):]) if path.startswith("cef/") else fetcher.chromium(version, path)
    return data.decode(errors="replace") if data is not None else None


def check_anchors(version: es.Version, fetcher: es.Fetcher, anchors: Sequence[Tuple[str, str, str]], say) -> List[str]:
    problems = []
    for path, regex, where in anchors:
        if path.startswith(OTHER_REPOSITORIES):
            continue
        text = fetch_text(fetcher, version, path)
        if text is None:
            problems.append(f"{where}: {path} is not at {version.chromium}")
        elif not re.search(regex, text):
            problems.append(f"{where}: {path} has nothing like /{regex}/")
    say(f"{len(anchors)} anchors (functions of Chromium and CEF that Sid's code and hooks call): "
        + (paint("32", "all there") if not problems else paint("31;1", f"{len(problems)} missing")))
    for problem in problems:
        say(f"  {problem}")
    return problems


def sid_files(engine: Path) -> List[Path]:
    found = []
    for base in (engine / "src", engine / "include"):
        if base.is_dir():
            found += [p for p in sorted(base.rglob("*")) if p.is_file() and p.suffix in (".h", ".cc", ".mm")]
    return found


def own_header_paths(engine: Path) -> set:
    """The include paths that Sid's own files answer to: `cef/libcef/browser/sid/x.h` for src/common/cef/... and include/x.h."""
    paths = set()
    for part in (engine / "src").iterdir() if (engine / "src").is_dir() else []:
        for file in part.rglob("*.h"):
            paths.add(file.relative_to(part).as_posix())
    for file in (engine / "include").glob("*.h") if (engine / "include").is_dir() else []:
        paths.add("cef/libcef/browser/sid/" + file.name)
    return paths


def check_includes(version: es.Version, fetcher: es.Fetcher, engine: Path, say, patches: Optional[Path] = None) -> List[str]:
    """Every header that Sid's own files include, and every header that a patch adds an #include of, must exist at the version."""
    own = own_header_paths(engine)
    problems = []
    seen = set()
    sources = [(file.name, file.read_text(errors="replace")) for file in sid_files(engine)]
    for patch in sorted((patches or PATCHES).rglob("*.patch")) if (patches or PATCHES).is_dir() else []:
        added = "\n".join(line[1:] for line in patch.read_text(errors="replace").splitlines() if line.startswith("+") and not line.startswith("+++"))
        sources.append((patch.name, added))
    for name, text in sources:
        for header in re.findall(r'^\s*#\s*include\s+"([^"]+)"', text, re.M):
            if header in seen or header in own or "/" not in header:
                continue
            seen.add(header)
            if GENERATED_HEADER.search(header):
                continue
            if header.startswith(OTHER_REPOSITORIES) or not header.startswith(CHROMIUM_ROOTS):
                continue
            if header.startswith("include/"):
                continue  # CEF's public headers: the generated version header is the only one used, and it is allowed above.
            if fetch_text(fetcher, version, header) is None:
                problems.append(f"{name}: #include \"{header}\" is not in Chromium or CEF at {version.chromium}")
    say(f"{len(seen)} headers included by Sid's own files and patches: " + (paint("32", "all exist") if not problems else paint("31;1", f"{len(problems)} missing")))
    for problem in problems:
        say(f"  {problem}")
    return problems


def check_hooks(engine: Path, say, patches: Optional[Path] = None) -> List[str]:
    """Each `sid::Name(` that a patch calls must be declared in a header of Sid's."""
    patches = patches or PATCHES
    declared = ""
    for file in sid_files(engine):
        if file.suffix == ".h":
            declared += file.read_text(errors="replace") + "\n"
    problems = []
    for patch in sorted(patches.rglob("*.patch")):
        for name in sorted(set(re.findall(r"^\+.*\bsid::(\w+)\s*[(<]", patch.read_text(errors="replace"), re.M))):
            if not re.search(r"\b" + re.escape(name) + r"\s*\(", declared):
                problems.append(f"{patch.relative_to(patches)}: calls sid::{name}, which no header of Sid's declares")
    say("Hooks of the patches against Sid's headers: " + (paint("32", "consistent") if not problems else paint("31;1", f"{len(problems)} wrong")))
    for problem in problems:
        say(f"  {problem}")
    return problems


def check_revision(engine: Path, say) -> List[str]:
    problems = []
    revision_file = engine / "REVISION"
    header = engine / "include" / "sid_engine.h"
    from_file = revision_file.read_text().split()[0] if revision_file.is_file() and revision_file.read_text().strip() else ""
    match = re.search(r"#define\s+SID_ENGINE_REVISION\s+(\d+)", header.read_text()) if header.is_file() else None
    if not from_file.isdigit():
        problems.append("engine/REVISION is missing or not a number")
    elif not match or match.group(1) != from_file:
        problems.append(f"engine/REVISION says {from_file} but include/sid_engine.h says {match.group(1) if match else 'nothing'}")
    say(f"Revision {from_file or '?'}: " + (paint("32", "REVISION and sid_engine.h agree") if not problems else paint("31;1", problems[0])))
    return problems


# ---- Main --------------------------------------------------------------------------------------

def main(argv: Optional[Sequence[str]] = None, fetcher: Optional[es.Fetcher] = None) -> int:
    parser = argparse.ArgumentParser(description="Do Sid's engine patches fit a Chromium and CEF version?")
    parser.add_argument("--cef-version", default="", help="full (158.0.7+g8900448+chromium-158.0.8127.108) or short (158.0.7); default: third_party/cef/manifest.toml")
    parser.add_argument("--system", choices=es.SYSTEMS + ("all",), default="all", help="one system's patches (every system's and its own), or each in turn")
    parser.add_argument("--keep", action="store_true", help="keep the work folder")
    parser.add_argument("--json", type=Path, help="write the result as JSON")
    parser.add_argument("--no-sources", action="store_true", help="skip the checks of Sid's own files (anchors, includes)")
    parser.add_argument("--verbose", action="store_true", help="list the hints about names a hook line uses")
    args = parser.parse_args(argv)
    systems = es.SYSTEMS if args.system == "all" else (args.system,)

    fetcher = fetcher or es.Fetcher()
    version = es.resolve_version(args.cef_version or es.manifest_short_version(), fetcher)
    print(f"Checking Sid's engine patches against Chromium {version.chromium} and CEF commit {version.commit} ({version.full}).")
    work = Path(tempfile.mkdtemp(prefix="sid-patch-check-"))
    started = time.time()
    failed = False
    summary: Dict[str, object] = {"version": version.full, "systems": {}}
    try:
        for system in systems:
            if len(systems) > 1:
                print()
                print(paint("1", f"{system}:"))
            result = check_patches(system, version, fetcher, work, print, args.verbose)
            print(f"{result.applied} patches apply, {len(result.unchecked)} lie in other repositories (not checked), "
                  f"{len(result.failed) + (1 if result.cef_mismatch else 0)} fail.")
            failed = failed or bool(result.failed or result.cef_mismatch)
            summary["systems"][system] = {"applied": result.applied, "failed": [name for name, _ in result.failed],
                                          "unchecked": result.unchecked, "warnings": result.warnings, "cef_mismatch": bool(result.cef_mismatch)}
        print()
        problems: List[str] = []
        if not args.no_sources:
            anchors_file = ENGINE / "anchors.txt"
            problems += check_anchors(version, fetcher, read_anchors(anchors_file) if anchors_file.is_file() else [], print)
            problems += check_includes(version, fetcher, ENGINE, print)
        problems += check_hooks(ENGINE, print)
        problems += check_revision(ENGINE, print)
        failed = failed or bool(problems)
        summary["problems"] = problems
        print()
        verdict = "FAILED" if failed else "All of Sid's engine patches fit"
        print(f"{verdict} ({int(time.time() - started)} s; {fetcher.network} files fetched, {fetcher.cached} from the cache).")
        if args.json:
            args.json.write_text(json.dumps(summary, indent=2) + "\n")
        return 1 if failed else 0
    finally:
        if args.keep:
            print(f"Work folder kept: {work}")
        else:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())

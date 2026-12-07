#!/usr/bin/env python3
"""Writes the winget manifests of a Sid release from the templates in packaging/windows/winget/.

    python3 packaging/windows/winget.py --url-base https://github.com/<owner>/<repo>/releases/download/v0.1.0

It reads SHA256SUMS from target/dist/<version>/ (written by packaging/build.py and updated by
build_msi.py), takes every SID-windows-<arch>.msi that is listed there, and writes four files to
target/dist/<version>/winget/: the version manifest, the installer manifest and the English and
Korean locale manifests. The ProductCode of each MSI is the one build_msi.py gave it (it derives it
from the version and the architecture), so the MSI does not have to be opened.

Check them on Windows with `winget validate --manifest <folder>` and try them with
`winget settings --enable LocalManifestFiles`, then `winget install --manifest <folder>`. To publish,
copy the folder to manifests/s/Sid/Sid/<version>/ of a fork of microsoft/winget-pkgs (or give it to
`wingetcreate submit`) and open the pull request. The identifier Sid.Sid is the owner's to confirm:
it cannot change once published.
"""
from __future__ import annotations

import argparse
import datetime
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_msi  # noqa: E402
import sidwin_common as common  # noqa: E402

TEMPLATES = common.HERE / "winget"
TEMPLATE_IDENTIFIER = "Sid.Sid"
DEFAULT_IDENTIFIER = "Sid.Sid"
MANIFEST_VERSION = "1.10.0"
# The manifest file name is the identifier plus one of these; the template has the same suffix.
SUFFIXES = {
    "version": ".yaml",
    "installer": ".installer.yaml",
    "en-US": ".locale.en-US.yaml",
    "ko-KR": ".locale.ko-KR.yaml",
}
# Fields each manifest must have at its top level (winget's schema, version 1.10.0).
REQUIRED = {
    "version": ("PackageIdentifier", "PackageVersion", "DefaultLocale", "ManifestType", "ManifestVersion"),
    "installer": ("PackageIdentifier", "PackageVersion", "InstallerType", "Installers", "ManifestType", "ManifestVersion"),
    "en-US": ("PackageIdentifier", "PackageVersion", "PackageLocale", "Publisher", "PackageName", "License",
              "ShortDescription", "ManifestType", "ManifestVersion"),
    "ko-KR": ("PackageIdentifier", "PackageVersion", "PackageLocale", "Publisher", "PackageName", "License",
              "ShortDescription", "ManifestType", "ManifestVersion"),
}
PLACEHOLDER = re.compile(r"\{\{(\w+)\}\}")
BEGIN = "# BEGIN INSTALLER"
END = "# END INSTALLER"
# winget's PackageIdentifier: two to eight parts joined by dots, each 1 to 32 characters.
IDENTIFIER = re.compile(r'^[^.\s\\/:*?"<>|\x01-\x1f]{1,32}(\.[^.\s\\/:*?"<>|\x01-\x1f]{1,32}){1,7}$')
VERSION = re.compile(r'^[^\\/:*?"<>|\x01-\x1f\s]{1,128}$')


def render(text: str, values: dict[str, str]) -> str:
    """Replaces each {{Name}} with its value; a name without a value is an error."""
    def value(match):
        name = match.group(1)
        if name not in values:
            raise ValueError(f"The template uses {{{{{name}}}}}, which has no value.")
        return values[name]

    return PLACEHOLDER.sub(value, text)


def split_installer_block(text: str) -> tuple[str, str, str]:
    """(text before the block, the block's lines, text after it), without the marker lines."""
    lines = text.splitlines(keepends=True)
    try:
        begin = next(index for index, line in enumerate(lines) if line.startswith(BEGIN))
        end = next(index for index, line in enumerate(lines) if line.startswith(END))
    except StopIteration:
        raise ValueError(f"The installer template needs a '{BEGIN}' and a '{END}' line.") from None
    if end < begin:
        raise ValueError("The installer template's END line is above its BEGIN line.")
    return "".join(lines[:begin]), "".join(lines[begin + 1:end]), "".join(lines[end + 1:])


def strip_comments(text: str) -> str:
    """Drops the template's comment lines, but keeps the schema line at the top."""
    return "".join(
        line for line in text.splitlines(keepends=True)
        if not line.lstrip().startswith("#") or line.startswith("# yaml-language-server")
    )


def installers(sums: dict[str, str], version: str, url_base: str) -> list[dict[str, str]]:
    """One entry for each architecture whose MSI is in SHA256SUMS: the values of the installer block."""
    entries = []
    product_version = common.product_version(version)
    upgrade_code = "{" + common.upgrade_code() + "}"
    for arch in ("x64", "arm64"):
        name = build_msi.msi_name(arch)
        if name not in sums:
            continue
        entries.append({
            "Architecture": arch,
            "InstallerUrl": f"{url_base.rstrip('/')}/{name}",
            "InstallerSha256": sums[name].upper(),
            "ProductCode": "{" + common.product_code(version, arch) + "}",
            "UpgradeCode": upgrade_code,
            "ProductVersion": product_version,
        })
    return entries


def render_all(*, version: str, url_base: str, sums: dict[str, str], release_date: str,
               identifier: str = DEFAULT_IDENTIFIER, templates: Path = TEMPLATES) -> dict[str, str]:
    """{file name: text} of the four manifests."""
    if not IDENTIFIER.match(identifier):
        raise ValueError(f"{identifier!r} is not a winget PackageIdentifier (Publisher.Package).")
    if not VERSION.match(version):
        raise ValueError(f"{version!r} is not a version winget accepts.")
    if not url_base.startswith("https://"):
        raise ValueError("--url-base must be an https:// address: the folder that holds the release's files.")
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", release_date):
        raise ValueError(f"The release date {release_date!r} is not YYYY-MM-DD.")
    entries = installers(sums, version, url_base)
    if not entries:
        names = ", ".join(build_msi.msi_name(arch) for arch in ("x64", "arm64"))
        raise ValueError(f"SHA256SUMS lists none of {names}: build the MSI first (build_msi.py).")
    common_values = {"PackageIdentifier": identifier, "PackageVersion": version, "ReleaseDate": release_date}
    files = {}
    for kind, suffix in SUFFIXES.items():
        template = (templates / f"{TEMPLATE_IDENTIFIER}{suffix}").read_text(encoding="utf-8")
        if kind == "installer":
            before, block, after = split_installer_block(template)
            text = render(before, common_values) + "".join(render(block, {**common_values, **entry}) for entry in entries)
            text += render(after, common_values)
        else:
            text = render(template, common_values)
        files[f"{identifier}{suffix}"] = strip_comments(text)
    return files


def validate(files: dict[str, str], identifier: str = DEFAULT_IDENTIFIER) -> list[str]:
    """What is wrong with the rendered manifests, one sentence each; empty when they look right."""
    problems = []
    for kind, suffix in SUFFIXES.items():
        name = f"{identifier}{suffix}"
        text = files.get(name)
        if text is None:
            problems.append(f"{name} was not written.")
            continue
        if PLACEHOLDER.search(text):
            problems.append(f"{name} still has an unfilled {{{{name}}}}.")
        for field in REQUIRED[kind]:
            if not re.search(rf"^{field}:", text, re.MULTILINE):
                problems.append(f"{name} has no {field}.")
        if f"ManifestVersion: {MANIFEST_VERSION}" not in text:
            problems.append(f"{name} is not manifest version {MANIFEST_VERSION}.")
    installer = files.get(f"{identifier}{SUFFIXES['installer']}", "")
    for sha in re.findall(r"^\s+InstallerSha256:\s*(\S+)", installer, re.MULTILINE):
        if not re.fullmatch(r"[0-9A-F]{64}", sha):
            problems.append(f"InstallerSha256 {sha!r} is not 64 hexadecimal characters.")
    for url in re.findall(r"^\s+InstallerUrl:\s*(\S+)", installer, re.MULTILINE):
        if not url.startswith("https://") or not url.endswith(".msi"):
            problems.append(f"InstallerUrl {url!r} is not an https address of an .msi file.")
    return problems


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--url-base", required=True, help="the https address of the folder that holds the release's files")
    parser.add_argument("--version", help="the release version (default: the workspace version)")
    parser.add_argument("--dist", type=Path, help="the folder with SHA256SUMS (default: target/dist/<version>)")
    parser.add_argument("--output", type=Path, help="where the manifests go (default: <dist>/winget)")
    parser.add_argument("--release-date", help="YYYY-MM-DD (default: today, UTC)")
    parser.add_argument("--identifier", default=DEFAULT_IDENTIFIER, help="the PackageIdentifier (default: Sid.Sid, to be confirmed by the owner)")
    parser.add_argument("--dry-run", action="store_true", help="print the manifests' names and write nothing")
    args = parser.parse_args(argv)

    version = args.version or common.read_workspace_version()
    dist = args.dist or common.target_dir() / "dist" / version
    output = args.output or dist / "winget"
    release_date = args.release_date or datetime.datetime.now(datetime.timezone.utc).date().isoformat()
    sums_file = dist / "SHA256SUMS"
    if not sums_file.is_file():
        print(f"{sums_file} does not exist: run packaging/build.py and packaging/windows/build_msi.py first.", file=sys.stderr)
        return 1
    try:
        files = render_all(
            version=version,
            url_base=args.url_base,
            sums=common.parse_checksums(sums_file.read_text(encoding="utf-8")),
            release_date=release_date,
            identifier=args.identifier,
        )
    except ValueError as error:
        print(error, file=sys.stderr)
        return 1
    problems = validate(files, args.identifier)
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    for name in files:
        print(("would write " if args.dry_run else "wrote ") + str(output / name))
    if not args.dry_run:
        output.mkdir(parents=True, exist_ok=True)
        for name, text in files.items():
            # open(): Path.write_text has no newline argument before Python 3.10.
            with open(output / name, "w", encoding="utf-8", newline="\n") as manifest:
                manifest.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())

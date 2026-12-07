#!/usr/bin/env python3
"""Builds Sid's per-user Windows Installer package, SID-windows-<arch>.msi, from target/SID-windows.

The package installs into %LOCALAPPDATA%\\Programs\\Sid for the person who runs it: no administrator
rights and no UAC prompt. It registers Sid as a browser Windows can list under Settings > Apps >
Default apps, and adds a Start Menu shortcut; see Sid.wxs. The folder to package is what
`python3 packaging/build.py` writes on Windows (SID.exe, SID.dll, the CEF runtime, locales/ and
the .sid-package marker the in-app updater looks for); run packaging/windows/brand_exe.py first to
give SID.exe Sid's icon and version information.

It needs the WiX command line (`wix`, version 5, a .NET tool) and its Util extension:

    dotnet tool install --global wix --version 5.0.2
    wix extension add --global WixToolset.Util.wixext/5.0.2

The steps: check the folder, write Sid.ico and Files.wxs (the components of the folder, one for
each directory) into a temporary folder, run `wix build`, check the MSI with `wix msi validate`
(the ICE rules; Windows only; a finding is printed, and fails the run only with
--strict-validation), sign it through packaging/sign.py when that is set up for signing, copy it
to the output folder and, when that folder has a SHA256SUMS, write it again. `--dry-run` prints
all of it and writes nothing.
"""
from __future__ import annotations

import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from xml.sax.saxutils import quoteattr

sys.path.insert(0, str(Path(__file__).resolve().parent))
import brand_exe  # noqa: E402
import sidwin_common as common  # noqa: E402

WIX_VERSION = "5.0.2"
EXTENSIONS = ("WixToolset.Util.wixext",)
# A package without these is not Sid: stop before WiX produces an MSI that cannot start.
REQUIRED_FILES = ("SID.exe", "SID.dll", "libcef.dll", common.PACKAGE_MARKER)
REQUIRED_FOLDERS = ("locales",)
# Where each component records that it is installed: the HKCU key path that ICE38 asks for. Each
# component has a key of its own, so that no two share a key path whatever way WiX derives the
# auto-generated component GUID from it.
COMPONENT_KEY = "Software\\Sid\\Installer\\Components\\{component}"
COMPONENT_VALUE = "Installed"
ROOT_COMPONENT = "c_InstallFolder"
# The id of SID.exe: Sid.wxs refers to it for the shortcut and the registry values.
EXE_FILE_ID = "SidExe"


# ---- Names -------------------------------------------------------------------------------------

def msi_name(arch: str) -> str:
    """SID-windows-x86_64.msi or SID-windows-arm64.msi: the names packaging/build.py gives archives."""
    return f"SID-windows-{common.ARTIFACT_ARCH[common.wix_arch(arch)]}.msi"


def identifier(prefix: str, relative: str) -> str:
    """A WiX identifier for a folder or file: letters, digits and underscores, at most 72 characters,
    and different for different paths even when their cleaned-up names are the same."""
    slug = re.sub(r"[^A-Za-z0-9_]", "_", relative)[:40]
    digest = hashlib.sha1(relative.encode("utf-8")).hexdigest()[:8]
    return f"{prefix}_{slug}_{digest}"


# ---- The folder to package ---------------------------------------------------------------------

def check_source(source: Path) -> list[str]:
    """What is wrong with the folder, one sentence each; empty when it can be packaged."""
    if not source.is_dir():
        return [f"{source} is not a folder: run `python3 packaging/build.py` on Windows first."]
    problems = [f"{source / name} is missing." for name in REQUIRED_FILES if not (source / name).is_file()]
    problems += [f"{source / name} is missing." for name in REQUIRED_FOLDERS if not (source / name).is_dir()]
    return problems


def source_warnings(source: Path, version: str) -> list[str]:
    """What looks wrong but does not stop the build, one sentence each."""
    found = []
    marker = source / common.PACKAGE_MARKER
    if marker.is_file():
        packaged = marker.read_text(encoding="utf-8", errors="replace").strip()
        if packaged != version:
            found.append(f"{marker.name} says {packaged!r}, but the package is built as {version!r}.")
    exe = source / "SID.exe"
    if exe.is_file() and not brand_exe.is_branded(exe.read_bytes()):
        found.append("SID.exe has no Sid version information: run packaging/windows/brand_exe.py first, "
                     "or the shortcut and the taskbar show CEF's icon.")
    return found


def scan_source(source: Path) -> list[tuple[str, list[str]]]:
    """[(folder relative to source with "/", [file names])] for each folder that holds files.

    The root comes first ("" is its name), the others in alphabetical order. Dotfiles are listed:
    .sid-package must reach the install folder.
    """
    folders = []
    for current, directories, files in os.walk(source):
        directories.sort()
        relative = Path(current).relative_to(source).as_posix()
        if files:
            folders.append(("" if relative == "." else relative, sorted(files)))
    folders.sort(key=lambda item: (item[0] != "", item[0]))
    return folders


def count_files(folders: list[tuple[str, list[str]]]) -> int:
    return sum(len(files) for _, files in folders)


def _directory_tree(folders: list[tuple[str, list[str]]]) -> dict:
    """Nested {name: {...}} of every folder that holds files and the folders above them."""
    tree: dict = {}
    for relative, _ in folders:
        node = tree
        for part in filter(None, relative.split("/")):
            node = node.setdefault(part, {})
    return tree


def _directory_lines(tree: dict, parent: str, indent: str) -> list[str]:
    lines = []
    for name in sorted(tree):
        relative = f"{parent}/{name}" if parent else name
        element = f'{indent}<Directory Id="{identifier("d", relative)}" Name={quoteattr(name)}'
        if tree[name]:
            lines.append(element + ">")
            lines += _directory_lines(tree[name], relative, indent + "  ")
            lines.append(f"{indent}</Directory>")
        else:
            lines.append(element + " />")
    return lines


def _intermediate_folders(folders: list[tuple[str, list[str]]]) -> list[str]:
    """Folders that only hold other folders (a/ in a/b/file): nothing installs into them, yet each
    is in the Directory table, and ICE64 wants every folder below the profile removed on uninstall."""
    own = {relative for relative, _ in folders}
    parents = set()
    for relative, _ in folders:
        parts = relative.split("/") if relative else []
        parents.update("/".join(parts[:count]) for count in range(1, len(parts)))
    return sorted(parents - own)


def file_id(relative: str) -> str:
    """The File id of a path under the package; SID.exe is the one Sid.wxs refers to."""
    return EXE_FILE_ID if relative == "SID.exe" else identifier("f", relative)


def render_files_wxs(folders: list[tuple[str, list[str]]]) -> str:
    """Files.wxs: the folders under InstallFolder and the ComponentGroup SidFiles, one component per
    folder. Each component has an HKCU registry value as its key path (ICE38 asks for it in a
    per-user package) and each folder below the root a RemoveFolder (ICE64); the root's is in
    Sid.wxs. Sources are `$(PayloadDir)` plus the path, so the file does not name this machine."""
    out = [
        '<?xml version="1.0" encoding="utf-8"?>',
        "<!-- Written by build_msi.py from the folder it packages. Do not edit. -->",
        '<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">',
    ]
    tree = _directory_tree(folders)
    if tree:
        out += ["  <Fragment>", '    <DirectoryRef Id="InstallFolder">']
        out += _directory_lines(tree, "", "      ")
        out += ["    </DirectoryRef>", "  </Fragment>"]
    out += ["  <Fragment>", '    <ComponentGroup Id="SidFiles">']
    intermediate = _intermediate_folders(folders)
    for position, (relative, files) in enumerate(folders):
        component = identifier("c", relative) if relative else ROOT_COMPONENT
        directory = identifier("d", relative) if relative else "InstallFolder"
        out.append(f'      <Component Id="{component}" Directory="{directory}" Guid="*">')
        out.append(
            f'        <RegistryValue Root="HKCU" Key={quoteattr(COMPONENT_KEY.format(component=component))} '
            f'Name="{COMPONENT_VALUE}" Type="integer" Value="1" KeyPath="yes" />'
        )
        for name in files:
            path = f"{relative}/{name}" if relative else name
            source = "$(PayloadDir)\\" + path.replace("/", "\\")
            out.append(f'        <File Id="{file_id(path)}" Source={quoteattr(source)} />')
        if relative:
            out.append(f'        <RemoveFolder Id="{identifier("rm", relative)}" Directory="{directory}" On="uninstall" />')
        if position == 0:  # the first component also removes the folders that hold no files
            for parent in intermediate:
                out.append(f'        <RemoveFolder Id="{identifier("rm", parent)}" Directory="{identifier("d", parent)}" On="uninstall" />')
        out.append("      </Component>")
    out += ["    </ComponentGroup>", "  </Fragment>", "</Wix>", ""]
    return "\n".join(out)


# ---- The WiX command ---------------------------------------------------------------------------

def defines(*, source: Path, version: str, arch: str, icon: Path) -> dict[str, str]:
    """The preprocessor variables Sid.wxs and Files.wxs read (see the top of Sid.wxs)."""
    return {
        "PayloadDir": str(source),
        "ProductVersion": common.product_version(version),
        "FullVersion": version,
        "ProductCode": common.product_code(version, arch),
        "IconFile": str(icon),
    }


def wix_command(wix: str, *, arch: str, variables: dict[str, str], output: Path, sources: list[Path]) -> list[str]:
    command = [wix, "build", "-arch", common.wix_arch(arch)]
    for extension in EXTENSIONS:
        command += ["-ext", extension]
    for name, value in variables.items():
        command += ["-d", f"{name}={value}"]
    # No .wixpdb beside the MSI: it would be listed in SHA256SUMS and uploaded as a release file.
    command += ["-pdbtype", "none", "-o", str(output)]
    return command + [str(path) for path in sources]


def validate_command(wix: str, msi: Path) -> list[str]:
    """`wix build` does not run the ICE rules; `wix msi validate` does, on Windows."""
    return [wix, "msi", "validate", str(msi)]


def install_hint() -> str:
    return (
        "Install WiX once, then run this again:\n"
        f"    dotnet tool install --global wix --version {WIX_VERSION}\n"
        f"    wix extension add --global {EXTENSIONS[0]}/{WIX_VERSION}"
    )


# ---- Signing -----------------------------------------------------------------------------------

# packaging/sign.py's Authenticode hook, called through sidwin_common (brand_exe.py signs SID.exe
# and SID.dll the same way).
sign_files = common.sign_files


# ---- The command -------------------------------------------------------------------------------

def plan(*, source: Path, version: str, arch: str, output_dir: Path, wix: str, sign: bool, validate: bool = True) -> list[str]:
    """What a run does, one line each: the text of --dry-run."""
    problems = check_source(source)
    folders = scan_source(source) if source.is_dir() else []
    icon = Path("<temp>") / "Sid.ico"
    variables = defines(source=source, version=version, arch=arch, icon=icon)
    command = wix_command(
        wix,
        arch=arch,
        variables=variables,
        output=Path("<temp>") / msi_name(arch),
        sources=[common.WXS, Path("<temp>") / "Files.wxs"],
    )
    lines = [
        f"package {version} (MSI ProductVersion {variables['ProductVersion']}, ProductCode {variables['ProductCode']}) for {common.wix_arch(arch)}",
        f"source folder {source}: " + ("ready" if not problems else "NOT READY"),
    ]
    lines += [f"  - {problem}" for problem in problems]
    lines += [f"warning: {warning}" for warning in source_warnings(source, version)]
    lines.append(f"would write {icon} (assets/icon, {len(brand_exe.ICON_SIZES)} sizes)")
    lines.append(f"would write <temp>/Files.wxs ({count_files(folders)} files in {len(folders)} folders)")
    lines.append("would run " + " ".join(command))
    if validate:
        lines.append("would run " + " ".join(validate_command(wix, Path("<temp>") / msi_name(arch))) + " (Windows only)")
    else:
        lines.append("would not validate (--no-validate)")
    lines.append("would sign the MSI with packaging/sign.py" if sign else "would not sign (--no-sign)")
    lines.append(f"would copy it to {output_dir / msi_name(arch)}")
    lines.append(f"would write {output_dir / 'SHA256SUMS'} again if it exists (sign it again afterwards)")
    return lines


def validate_msi(wix: str, msi: Path, *, strict: bool) -> None:
    """Runs the ICE rules over the package and prints what they say. A finding stops the run only
    when `strict`; they need Windows (msi.dll), so elsewhere this says it did not run."""
    if sys.platform != "win32":
        print("ICE validation skipped: `wix msi validate` runs on Windows only.")
        return
    command = validate_command(wix, msi)
    print("run", " ".join(command), flush=True)
    result = subprocess.run(command, check=False)
    if result.returncode == 0:
        print("ICE validation passed.")
    elif strict:
        raise SystemExit(f"ICE validation failed ({result.returncode}); see the messages above.")
    else:
        print(f"ICE validation reported problems ({result.returncode}); the package was still built. "
              "Run with --strict-validation to fail on them.")


def build(*, source: Path, version: str, arch: str, output_dir: Path, wix: str, sign: bool,
          validate: bool = True, strict: bool = False) -> Path:
    problems = check_source(source)
    if problems:
        raise SystemExit("\n".join(problems))
    for warning in source_warnings(source, version):
        print(f"warning: {warning}", file=sys.stderr)
    folders = scan_source(source)
    with tempfile.TemporaryDirectory(prefix="sid-msi-") as temp:
        work = Path(temp)
        icon = work / "Sid.ico"
        icon.write_bytes(brand_exe.build_ico(brand_exe.load_icon_images()))
        files = work / "Files.wxs"
        files.write_text(render_files_wxs(folders), encoding="utf-8")
        built = work / msi_name(arch)
        command = wix_command(
            wix,
            arch=arch,
            variables=defines(source=source, version=version, arch=arch, icon=icon),
            output=built,
            sources=[common.WXS, files],
        )
        print("run", " ".join(command), flush=True)
        try:
            result = subprocess.run(command, cwd=work, check=False)
        except FileNotFoundError:
            raise SystemExit(f"{wix} was not found.\n{install_hint()}") from None
        if result.returncode != 0:
            raise SystemExit(f"wix build failed ({result.returncode}). If it complained about an extension:\n{install_hint()}")
        if not built.is_file():
            raise SystemExit(f"wix build finished but wrote no {built.name}.")
        if validate:
            validate_msi(wix, built, strict=strict)
        if sign:
            print(sign_files([built]))
        output_dir.mkdir(parents=True, exist_ok=True)
        destination = output_dir / msi_name(arch)
        shutil.copy2(built, destination)
    if (output_dir / "SHA256SUMS").exists():
        common.write_checksums(output_dir)
        print(f"wrote {output_dir / 'SHA256SUMS'}: sign it again (python3 packaging/sign_release.py sign {output_dir})")
    return destination


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--source", type=Path, help="the folder to package (default: target/SID-windows)")
    parser.add_argument("--version", help="the release version (default: the workspace version)")
    parser.add_argument("--arch", help="x64 or arm64 (default: this machine's)")
    parser.add_argument("--output-dir", type=Path, help="where the MSI goes (default: target/dist/<version>)")
    parser.add_argument("--wix", default="wix", help="the WiX command line (default: wix)")
    parser.add_argument("--dry-run", action="store_true", help="print what would be done and write nothing")
    parser.add_argument("--no-sign", action="store_true", help="do not call the signing hook, whatever is set up")
    parser.add_argument("--no-validate", action="store_true", help="do not run `wix msi validate` (the ICE rules)")
    parser.add_argument("--strict-validation", action="store_true", help="fail when the ICE rules report a problem")
    args = parser.parse_args(argv)

    import platform

    version = args.version or common.read_workspace_version()
    try:
        common.product_version(version)  # fail early on a version an MSI cannot carry
        arch = common.wix_arch(args.arch or platform.machine())
    except ValueError as error:
        parser.error(str(error))
    # Absolute: wix runs in a temporary folder.
    source = (args.source or common.target_dir() / "SID-windows").resolve()
    output_dir = (args.output_dir or common.target_dir() / "dist" / version).resolve()
    validate = not args.no_validate
    lines = plan(source=source, version=version, arch=arch, output_dir=output_dir, wix=args.wix,
                 sign=not args.no_sign, validate=validate)
    if args.dry_run:
        print("\n".join(lines))
        return 0
    destination = build(source=source, version=version, arch=arch, output_dir=output_dir, wix=args.wix,
                        sign=not args.no_sign, validate=validate, strict=args.strict_validation)
    print(destination)
    return 0


if __name__ == "__main__":
    sys.exit(main())

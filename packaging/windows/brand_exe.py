#!/usr/bin/env python3
"""Gives SID.exe and SID.dll Sid's icon and version information.

SID.exe is CEF's bootstrap.exe under another name, so it carries CEF's icon and version
information. This script embeds Sid's icon (assets/icon/AppIcon-Windows-*.png, drawn by
render_icon.ps1) and a VERSIONINFO into target/SID-windows/SID.exe, a VERSIONINFO into SID.dll, and
makes the release zip again from the changed folder, with fresh SHA256SUMS. `packaging/build.py`
does the resources itself (`brand`), so that every build shows Sid's icon.

Run it on Windows after `python3 packaging/build.py` and before `build_msi.py`. Signing comes
after the resources, because changing a resource breaks a signature: when packaging/sign.py is set
up for Authenticode (see docs/windows-linux.md) this signs SID.exe and SID.dll itself, then makes
the zip. It uses the Win32 resource update API through ctypes, which exists on Windows only;
`--dry-run` works anywhere.

The icon group is written under id 1: GPUI loads its window class icon with
LoadImageW(module, MAKEINTRESOURCE(1)), and Explorer shows the first group of an executable.
"""
from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sidwin_common as common  # noqa: E402

ICON_DIR = common.ROOT / "assets" / "icon"
ICON_SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
RT_ICON = 3
RT_GROUP_ICON = 14
RT_VERSION = 16
GROUP_ICON_ID = 1
VERSION_ID = 1
LANG_EN_US = 0x0409
CODEPAGE_UNICODE = 0x04B0
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"

COMPANY = "Sid"
PRODUCT = "Sid"
COPYRIGHT = "Copyright (c) 2026 Sid Authors"


# ---- Icon bytes: pure, tested on any host ----------------------------------------------------

def png_size(data: bytes) -> tuple[int, int]:
    """Width and height from a PNG's IHDR chunk."""
    if data[:8] != PNG_SIGNATURE or data[12:16] != b"IHDR":
        raise ValueError("Not a PNG file.")
    return struct.unpack(">II", data[16:24])


def load_icon_images(icon_dir: Path = ICON_DIR, sizes=ICON_SIZES) -> list[tuple[int, bytes]]:
    """[(pixels, PNG bytes)] for each size, which must be square files of that size."""
    images = []
    for pixels in sizes:
        path = icon_dir / f"AppIcon-Windows-{pixels}.png"
        if not path.is_file():
            raise SystemExit(f"Sid's icon is missing: {path}")
        data = path.read_bytes()
        if png_size(data) != (pixels, pixels):
            raise SystemExit(f"{path} is not {pixels}x{pixels} pixels.")
        images.append((pixels, data))
    return images


def _dimension(pixels: int) -> int:
    """The width or height byte of an icon directory entry: 0 means 256."""
    if not 1 <= pixels <= 256:
        raise ValueError(f"An icon is 1 to 256 pixels, not {pixels}.")
    return 0 if pixels == 256 else pixels


def build_ico(images: list[tuple[int, bytes]]) -> bytes:
    """A .ico file whose images are the PNG files as they are (Windows Vista and later read them)."""
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = len(header) + 16 * len(images)
    entries = b""
    payload = b""
    for pixels, data in images:
        entries += struct.pack("<BBBBHHII", _dimension(pixels), _dimension(pixels), 0, 0, 1, 32, len(data), offset)
        payload += data
        offset += len(data)
    return header + entries + payload


def build_group_icon(images: list[tuple[int, bytes]], first_id: int = 1) -> bytes:
    """The RT_GROUP_ICON resource: like a .ico directory, with a resource id for each image
    where the file has an offset. The images are RT_ICON resources numbered from `first_id`."""
    data = struct.pack("<HHH", 0, 1, len(images))
    for index, (pixels, image) in enumerate(images):
        data += struct.pack("<BBBBHHIH", _dimension(pixels), _dimension(pixels), 0, 0, 1, 32, len(image), first_id + index)
    return data


def group_icon_ids(group: bytes) -> list[int]:
    """The RT_ICON ids that an RT_GROUP_ICON resource names."""
    reserved, kind, count = struct.unpack_from("<HHH", group, 0)
    if reserved != 0 or kind != 1:
        raise ValueError("Not an icon group resource.")
    return [struct.unpack_from("<H", group, 6 + 14 * index + 12)[0] for index in range(count)]


# ---- Version information: pure ---------------------------------------------------------------

def _pad(length: int) -> bytes:
    """Zero bytes that bring `length` to a multiple of four."""
    return b"\0" * (-length % 4)


def _node(key: str, value: bytes = b"", children: bytes = b"", *, text: bool, value_length: int) -> bytes:
    """One structure of a VS_VERSIONINFO: length, value length, type, key, value, children.

    Each structure starts on a four-byte boundary. The padding between a structure and the next
    one is not counted in the first one's length; the parent counts it.
    """
    key_bytes = (key + "\0").encode("utf-16-le")
    body = struct.pack("<HH", value_length, 1 if text else 0) + key_bytes
    body += _pad(2 + len(body)) + value
    if children:
        body += _pad(2 + len(body)) + children
    return struct.pack("<H", 2 + len(body)) + body


def _siblings(nodes: list[bytes]) -> bytes:
    joined = b""
    for node in nodes:
        joined += (_pad(len(joined)) if joined else b"") + node
    return joined


def _string(name: str, value: str) -> bytes:
    data = (value + "\0").encode("utf-16-le")
    # The value length of a string is counted in 16-bit words, the closing zero included.
    return _node(name, data, text=True, value_length=len(data) // 2)


def build_version_info(
    *,
    version: str,
    original_name: str,
    description: str = PRODUCT,
    company: str = COMPANY,
    product: str = PRODUCT,
    copyright: str = COPYRIGHT,
    kind: str = "app",
) -> bytes:
    """The RT_VERSION resource of an executable (kind "app") or a library (kind "dll")."""
    numbers = common.file_version(version)
    major_minor = (numbers[0] << 16) | numbers[1]
    patch_build = (numbers[2] << 16) | numbers[3]
    fixed = struct.pack(
        "<13I",
        0xFEEF04BD,  # dwSignature
        0x00010000,  # dwStrucVersion
        major_minor, patch_build,  # file version
        major_minor, patch_build,  # product version
        0x3F,  # dwFileFlagsMask
        0,  # dwFileFlags
        0x00040004,  # dwFileOS: VOS_NT_WINDOWS32
        1 if kind == "app" else 2,  # dwFileType: VFT_APP or VFT_DLL
        0,  # dwFileSubtype
        0, 0,  # dwFileDate
    )
    full = ".".join(str(number) for number in numbers)
    strings = [
        _string("CompanyName", company),
        _string("FileDescription", description),
        _string("FileVersion", full),
        _string("InternalName", Path(original_name).stem),
        _string("LegalCopyright", copyright),
        _string("OriginalFilename", original_name),
        _string("ProductName", product),
        _string("ProductVersion", version),
    ]
    # Upper-case hex, as Windows' own resource compiler writes the table name ("040904B0").
    table_key = f"{LANG_EN_US:04X}{CODEPAGE_UNICODE:04X}"
    string_info = _node("StringFileInfo", children=_node(table_key, children=_siblings(strings), text=True, value_length=0),
                        text=True, value_length=0)
    translation = struct.pack("<HH", LANG_EN_US, CODEPAGE_UNICODE)
    var_info = _node("VarFileInfo", children=_node("Translation", translation, text=False, value_length=4),
                     text=True, value_length=0)
    return _node("VS_VERSION_INFO", fixed, _siblings([string_info, var_info]), text=False, value_length=len(fixed))


def is_branded(data: bytes) -> bool:
    """Whether an executable's bytes hold Sid's version information (ProductName "Sid").

    The string table is stored as UTF-16, the name, some padding, then the value, so a look at the
    bytes after the name finds it; this is a check for a forgotten step, not a PE parser.
    """
    name = "ProductName\0".encode("utf-16-le")
    value = "Sid\0".encode("utf-16-le")
    position = data.find(name)
    while position != -1:
        after = position + len(name)
        # The value follows the name after at most two bytes of padding.
        if value in data[after:after + len(value) + 4]:
            return True
        position = data.find(name, after)
    return False


# ---- The Windows resource API: not testable here ---------------------------------------------

def _kernel32():
    """kernel32 with the signatures this script uses; Windows only."""
    import ctypes
    from ctypes import wintypes

    k = ctypes.WinDLL("kernel32", use_last_error=True)
    name_proc = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p)
    language_proc = ctypes.WINFUNCTYPE(
        wintypes.BOOL, wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD, ctypes.c_void_p
    )
    k.BeginUpdateResourceW.argtypes = [wintypes.LPCWSTR, wintypes.BOOL]
    k.BeginUpdateResourceW.restype = wintypes.HANDLE
    k.UpdateResourceW.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD, ctypes.c_void_p, wintypes.DWORD]
    k.UpdateResourceW.restype = wintypes.BOOL
    k.EndUpdateResourceW.argtypes = [wintypes.HANDLE, wintypes.BOOL]
    k.EndUpdateResourceW.restype = wintypes.BOOL
    k.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
    k.LoadLibraryExW.restype = wintypes.HMODULE
    k.FreeLibrary.argtypes = [wintypes.HMODULE]
    k.FreeLibrary.restype = wintypes.BOOL
    k.EnumResourceNamesW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, name_proc, ctypes.c_void_p]
    k.EnumResourceNamesW.restype = wintypes.BOOL
    k.EnumResourceLanguagesW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p, language_proc, ctypes.c_void_p]
    k.EnumResourceLanguagesW.restype = wintypes.BOOL
    k.FindResourceExW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p, wintypes.WORD]
    k.FindResourceExW.restype = ctypes.c_void_p
    k.LoadResource.argtypes = [wintypes.HMODULE, ctypes.c_void_p]
    k.LoadResource.restype = ctypes.c_void_p
    k.LockResource.argtypes = [ctypes.c_void_p]
    k.LockResource.restype = ctypes.c_void_p
    k.SizeofResource.argtypes = [wintypes.HMODULE, ctypes.c_void_p]
    k.SizeofResource.restype = wintypes.DWORD
    return k, name_proc, language_proc


LOAD_LIBRARY_AS_DATAFILE = 0x00000002
# The enumeration reports these when the file has no resource of the type: not a failure.
ERROR_RESOURCE_DATA_NOT_FOUND = 1812
ERROR_RESOURCE_TYPE_NOT_FOUND = 1813
ERROR_RESOURCE_NAME_NOT_FOUND = 1814
ERROR_RESOURCE_LANG_NOT_FOUND = 1815


def _name_of(value):
    """The id (int) or name (str) an enumeration callback received as LPWSTR."""
    import ctypes

    if value is None:
        return 0
    return int(value) if value >> 16 == 0 else ctypes.wstring_at(value)


def _name_argument(name):
    """MAKEINTRESOURCE for an id, a wide string for a name."""
    import ctypes

    return ctypes.c_void_p(name) if isinstance(name, int) else ctypes.c_wchar_p(name)


def list_resources(path: Path, resource_type: int) -> list[tuple[object, int, bytes]]:
    """[(name, language, data)] of every resource of one type in a PE file."""
    import ctypes

    k, name_proc, language_proc = _kernel32()
    module = k.LoadLibraryExW(str(path), None, LOAD_LIBRARY_AS_DATAFILE)
    if not module:
        raise OSError(ctypes.get_last_error(), f"Could not open {path} to read its resources.")
    found = []
    try:
        names = []

        def on_name(_module, _type, name, _parameter):
            names.append(_name_of(name))
            return True

        callback = name_proc(on_name)
        kind = ctypes.c_void_p(resource_type)
        if not k.EnumResourceNamesW(module, kind, callback, None):
            error = ctypes.get_last_error()
            if error not in (ERROR_RESOURCE_DATA_NOT_FOUND, ERROR_RESOURCE_TYPE_NOT_FOUND, ERROR_RESOURCE_NAME_NOT_FOUND):
                raise OSError(error, f"Could not list the resources of type {resource_type} in {path}.")
        for name in names:
            languages = []

            def on_language(_module, _type, _name, language, _parameter):
                languages.append(language)
                return True

            language_callback = language_proc(on_language)
            argument = _name_argument(name)
            k.EnumResourceLanguagesW(module, kind, argument, language_callback, None)
            for language in languages:
                resource = k.FindResourceExW(module, kind, argument, language)
                size = k.SizeofResource(module, resource) if resource else 0
                loaded = k.LoadResource(module, resource) if resource else None
                pointer = k.LockResource(loaded) if loaded else None
                data = ctypes.string_at(pointer, size) if pointer and size else b""
                found.append((name, language, data))
    finally:
        k.FreeLibrary(module)
    return found


def update_resources(path: Path, *, icons: list[tuple[int, bytes]] | None, version_info: bytes) -> None:
    """Replaces the icon group (when `icons` is given) and the version information of a PE file.

    Old icon groups and their images are deleted first, each in the language it was found in, so
    that no older entry is picked up beside the new one.
    """
    import ctypes

    k, _, _ = _kernel32()
    kept_alive = []  # buffers must outlive the update calls

    old_groups = list_resources(path, RT_GROUP_ICON) if icons is not None else []
    old_versions = list_resources(path, RT_VERSION)
    handle = k.BeginUpdateResourceW(str(path), False)
    if not handle:
        raise OSError(ctypes.get_last_error(), f"Could not open {path} for a resource update (is Sid running?).")
    committed = False
    try:
        def put(kind: int, name, language: int, data: bytes | None) -> None:
            argument = _name_argument(name)
            buffer = ctypes.create_string_buffer(data, len(data)) if data else None
            kept_alive.append((argument, buffer))
            ok = k.UpdateResourceW(handle, ctypes.c_void_p(kind), argument, language, buffer, len(data) if data else 0)
            if not ok:
                raise OSError(ctypes.get_last_error(), f"UpdateResource failed for type {kind} name {name!r}.")

        for name, language, data in old_groups:
            for icon_id in group_icon_ids(data):
                put(RT_ICON, icon_id, language, None)
            put(RT_GROUP_ICON, name, language, None)
        for name, language, _ in old_versions:
            put(RT_VERSION, name, language, None)
        if icons is not None:
            for index, (_, image) in enumerate(icons):
                put(RT_ICON, index + 1, LANG_EN_US, image)
            put(RT_GROUP_ICON, GROUP_ICON_ID, LANG_EN_US, build_group_icon(icons, first_id=1))
        put(RT_VERSION, VERSION_ID, LANG_EN_US, version_info)
        committed = True
    finally:
        # Discard everything when anything failed: the file is then left as it was.
        if not k.EndUpdateResourceW(handle, not committed) and committed:
            raise OSError(ctypes.get_last_error(), f"Could not write the resources into {path}.")


def brand(folder: Path, version: str) -> list[str]:
    """Puts Sid's icon and version information into SID.exe, and the version into SID.dll, of the
    packaged `folder`; returns what the two hold now, as lines to print."""
    exe, dll = folder / "SID.exe", folder / "SID.dll"
    update_resources(exe, icons=load_icon_images(), version_info=build_version_info(version=version, original_name="SID.exe", kind="app"))
    update_resources(dll, icons=None, version_info=build_version_info(version=version, original_name="SID.dll", kind="dll"))
    return [line for path, expect_icon in ((exe, True), (dll, False)) for line in check_branding(path, expect_icon=expect_icon)]


def check_branding(path: Path, *, expect_icon: bool) -> list[str]:
    """What the file holds now, as lines to print; raises when the new resources are not there."""
    lines = []
    if expect_icon:
        groups = list_resources(path, RT_GROUP_ICON)
        if [name for name, _, _ in groups] != [GROUP_ICON_ID]:
            raise SystemExit(f"{path.name}: expected exactly one icon group with id {GROUP_ICON_ID}, found {[g[0] for g in groups]}.")
        lines.append(f"{path.name}: icon group {GROUP_ICON_ID} with {len(group_icon_ids(groups[0][2]))} images")
    versions = list_resources(path, RT_VERSION)
    if [name for name, _, _ in versions] != [VERSION_ID]:
        raise SystemExit(f"{path.name}: expected exactly one version resource, found {[v[0] for v in versions]}.")
    lines.append(f"{path.name}: version information, {len(versions[0][2])} bytes")
    return lines


# ---- The command ------------------------------------------------------------------------------

def plan(folder: Path, version: str, dist: Path | None, arch: str, sign: bool = True) -> list[str]:
    """What the command will do, one line each; the same text is printed for --dry-run."""
    lines = [
        f"embed Sid's icon (id {GROUP_ICON_ID}, {len(ICON_SIZES)} sizes) and version {version} into {folder / 'SID.exe'}",
        f"embed version {version} into {folder / 'SID.dll'}",
        "sign SID.exe and SID.dll with packaging/sign.py" if sign else "not sign them (--no-sign)",
    ]
    if dist is not None:
        archive = dist / f"SID-windows-{common.ARTIFACT_ARCH[arch]}.zip"
        lines.append(f"make {archive} again from {folder}")
        lines.append(f"rewrite {dist / 'SHA256SUMS'} (sign it again afterwards)")
    return lines


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--folder", type=Path, help="the packaged folder (default: target/SID-windows)")
    parser.add_argument("--version", help="the version for the version information (default: the workspace version)")
    parser.add_argument("--arch", help="x64 or arm64, to name the zip (default: this machine's)")
    parser.add_argument("--dist", type=Path, help="where the zip and SHA256SUMS are (default: target/dist/<version>)")
    parser.add_argument("--no-archive", action="store_true", help="do not make the zip and SHA256SUMS again")
    parser.add_argument("--no-sign", action="store_true", help="do not call the signing hook, whatever is set up")
    parser.add_argument("--dry-run", action="store_true", help="print what would be done and change nothing")
    args = parser.parse_args(argv)

    import platform

    version = args.version or common.read_workspace_version()
    try:
        common.file_version(version)  # fail early on a version that cannot be written
        arch = common.wix_arch(args.arch or platform.machine())
    except ValueError as error:
        parser.error(str(error))
    folder = args.folder or common.target_dir() / "SID-windows"
    dist = None if args.no_archive else (args.dist or common.target_dir() / "dist" / version)
    for line in plan(folder, version, dist, arch, sign=not args.no_sign):
        print(("would " if args.dry_run else "") + line)
    if args.dry_run:
        return 0
    if sys.platform != "win32":
        print("brand_exe.py changes executable resources with the Windows API: run it on Windows (or use --dry-run).", file=sys.stderr)
        return 2

    exe, dll = folder / "SID.exe", folder / "SID.dll"
    for path in (exe, dll, folder / common.PACKAGE_MARKER):
        if not path.is_file():
            print(f"{path} is missing: run packaging/build.py first.", file=sys.stderr)
            return 1
    for line in brand(folder, version):
        print(line)
    if not args.no_sign:
        # After the resources: changing one breaks a signature. Before the zip, so that it holds the signed files.
        print(common.sign_files([exe, dll]))
    if dist is not None:
        dist.mkdir(parents=True, exist_ok=True)
        archive = dist / f"SID-windows-{common.ARTIFACT_ARCH[arch]}.zip"
        archive.unlink(missing_ok=True)
        common.archive_zip(folder, archive)
        common.write_checksums(dist)
        print(archive)
    return 0


if __name__ == "__main__":
    sys.exit(main())

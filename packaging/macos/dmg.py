"""The disk image people open to install Sid: SID.app and a link to /Applications, in a window laid out for dragging the
one onto the other.

`build_dmg` makes a writable image and copies the app into it with `ditto` (which keeps the signature, the symlinks and
the extended attributes). It adds the link after the image is mounted (hdiutil -srcfolder would follow it and copy all
of /Applications), then dresses the window: the picture behind it (dmg/background.png and background@2x.png, joined
into one Retina-ready TIFF), Sid's icon as the volume's icon, and a .DS_Store that sizes the window, hides its toolbar
and sidebar, names the picture and puts each icon where dmg/layout.json says (packaging/macos/ds_store.py). Finder is
not asked to do any of it. Then the image is converted to a compressed read-only one. Signing and notarizing the image
is packaging/macos/signing.py's job and happens after.
"""
from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Callable, List, Sequence

import ds_store
import finder_alias

VOLUME_NAME = "Sid"
ART = Path(__file__).resolve().parent / "dmg"
BACKGROUND_NAME = ".background.tiff"
VOLUME_ICON_NAME = ".VolumeIcon.icns"
APPLICATIONS = "Applications"
# Where the window first stands on the screen, in points; Finder keeps it on the screen.
WINDOW_ORIGIN = (200, 120)
# A folder's Finder information with only kHasCustomIcon set: the volume shows .VolumeIcon.icns.
CUSTOM_ICON_FINDER_INFO = "0000000000000000" + "0400" + "00" * 22


def layout() -> dict:
    return json.loads((ART / "layout.json").read_text())


def megabytes_for(bundle_kilobytes: int) -> int:
    """The size of the writable image: the app, a tenth more for the file system, and a margin (the picture and the
    icon are a few megabytes)."""
    return bundle_kilobytes // 1024 + bundle_kilobytes // 10240 + 64


def hdiutil_create_command(writable: Path, megabytes: int) -> List[str]:
    return ["hdiutil", "create", "-size", f"{megabytes}m", "-fs", "HFS+", "-volname", VOLUME_NAME, str(writable)]


def hdiutil_attach_command(writable: Path, mount: Path) -> List[str]:
    return ["hdiutil", "attach", str(writable), "-nobrowse", "-noautoopen", "-mountpoint", str(mount)]


def hdiutil_convert_command(writable: Path, archive: Path) -> List[str]:
    return ["hdiutil", "convert", str(writable), "-format", "UDZO", "-o", str(archive)]


def background_command(destination: Path) -> List[str]:
    """Joins the 1x and 2x pictures into one TIFF, so Finder draws the sharp one on a Retina screen."""
    return ["tiffutil", "-cathidpicheck", str(ART / "background.png"), str(ART / "background@2x.png"),
            "-out", str(destination)]


def custom_icon_command(folder: Path) -> List[str]:
    """Marks `folder` (the volume's top folder) as having its own icon, as `SetFile -a C` does."""
    return ["xattr", "-wx", "com.apple.FinderInfo", CUSTOM_ICON_FINDER_INFO, str(folder)]


def finder_records(app_name: str, background_alias: bytes) -> List[ds_store.Record]:
    """What the image's .DS_Store says: the window's size and chrome, the icon view with the picture behind it, and
    where the app and the Applications link stand."""
    shape = layout()
    window = shape["window"]
    bounds = f"{{{{{WINDOW_ORIGIN[0]}, {WINDOW_ORIGIN[1]}}}, {{{window['width']}, {window['height']}}}}}"
    browser_window = {
        "ContainerShowSidebar": False,
        "PreviewPaneVisibility": False,
        "ShowPathbar": False,
        "ShowSidebar": False,
        "ShowStatusBar": False,
        "ShowTabView": False,
        "ShowToolbar": False,
        "SidebarWidth": 180,
        "WindowBounds": bounds,
    }
    icon_view = {
        "viewOptionsVersion": 1,
        "arrangeBy": "none",
        "backgroundType": 2,
        "backgroundImageAlias": background_alias,
        # Finder ignores the view's settings without a colour, even when a picture is the background.
        "backgroundColorRed": 1.0,
        "backgroundColorGreen": 1.0,
        "backgroundColorBlue": 1.0,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "iconSize": float(shape["icon_size"]),
        "labelOnBottom": True,
        "scrollPositionX": 0.0,
        "scrollPositionY": 0.0,
        "showIconPreview": False,
        "showItemInfo": False,
        "textSize": float(shape["text_size"]),
    }
    return [
        ds_store.plist_record(".", b"bwsp", browser_window),
        ds_store.plist_record(".", b"icvp", icon_view),
        ds_store.Record(".", b"icvl", b"type", b"icnv"),
        ds_store.Record(".", b"vSrn", b"long", 1),
        ds_store.icon_location(app_name, shape["app"]["x"], shape["app"]["y"]),
        ds_store.icon_location(APPLICATIONS, shape["applications"]["x"], shape["applications"]["y"]),
    ]


def dress(mount: Path, bundle: Path, run: Callable[[Sequence[str]], object]) -> None:
    """Lays out the mounted image's window: the picture, the volume's icon, the .DS_Store."""
    background = mount / BACKGROUND_NAME
    run(background_command(background))
    icon = bundle / "Contents/Resources/AppIcon.icns"
    if icon.is_file():
        shutil.copyfile(icon, mount / VOLUME_ICON_NAME)
        run(custom_icon_command(mount))
    alias = finder_alias.for_file(background, mount, VOLUME_NAME)
    ds_store.write(mount / ".DS_Store", finder_records(bundle.name, alias))
    # Left by the system while the image was mounted; nothing to show for them.
    for leftover in (".Trashes", ".fseventsd"):
        shutil.rmtree(mount / leftover, ignore_errors=True)


def build_dmg(bundle: Path, archive: Path,
              run: Callable[[Sequence[str]], object] = lambda command: subprocess.run(list(command), check=True)) -> None:
    """The disk image of `bundle` at `archive`, the same for every build: the picture says what to do."""
    usage = subprocess.run(["du", "-sk", str(bundle)], check=True, stdout=subprocess.PIPE, universal_newlines=True)
    megabytes = megabytes_for(int(usage.stdout.split()[0]))
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        writable = folder / "writable.dmg"
        mount = folder / "mount"
        mount.mkdir()
        run(hdiutil_create_command(writable, megabytes))
        run(hdiutil_attach_command(writable, mount))
        try:
            run(["ditto", str(bundle), str(mount / bundle.name)])
            (mount / APPLICATIONS).symlink_to("/Applications")
            dress(mount, bundle, run)
        finally:
            subprocess.run(["sync"], check=False)
            detached = subprocess.run(["hdiutil", "detach", str(mount)])
            if detached.returncode != 0:
                subprocess.run(["hdiutil", "detach", "-force", str(mount)], check=True)
        archive.unlink(missing_ok=True)
        run(hdiutil_convert_command(writable, archive))
    run(["hdiutil", "verify", str(archive)])

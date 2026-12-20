"""Tests for the disk image (packaging/macos/dmg.py): the .DS_Store it writes, read back here as Finder reads it; the
alias that names its picture; the pictures against the layout; and, on a Mac, a whole image made from a tiny app."""
import json
import os
import plistlib
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from support import add_path

add_path("packaging/macos")
import dmg  # noqa: E402
import ds_store  # noqa: E402
import finder_alias  # noqa: E402


def read_store(data):
    """The records of a .DS_Store, through its header, root block, table of contents and tree head, as Finder finds
    them; and the allocator's blocks (offset, width), used and free."""
    magic, bud, root_offset, root_size, root_again = struct.unpack(">I4sIII", data[:20])
    assert (magic, bud, root_offset) == (1, b"Bud1", root_again), "not a buddy file"
    at = 4 + root_offset
    count, _ = struct.unpack(">II", data[at:at + 8])
    offsets = list(struct.unpack(">256I", data[at + 8:at + 8 + 1024]))[:count]
    at += 8 + 1024
    (entries,) = struct.unpack(">I", data[at:at + 4])
    at += 4
    toc = {}
    for _ in range(entries):
        length = data[at]
        name = data[at + 1:at + 1 + length]
        (toc[name],) = struct.unpack(">I", data[at + 1 + length:at + 5 + length])
        at += 5 + length
    free = []
    for width in range(32):
        (n,) = struct.unpack(">I", data[at:at + 4])
        free += [(offset, width) for offset in struct.unpack(f">{n}I", data[at + 4:at + 4 + 4 * n])]
        at += 4 + 4 * n

    def block(number):
        address = offsets[number]
        offset, width = address & ~0x1F, address & 0x1F
        return data[4 + offset:4 + offset + (1 << width)]

    head = block(toc[b"DSDB"])
    node, levels, records, nodes, page = struct.unpack(">IIIII", head[:20])
    assert (levels, nodes, page) == (0, 1, 4096), "one leaf page expected"
    leaf = block(node)
    child, n = struct.unpack(">II", leaf[:8])
    assert child == 0 and n == records
    found, at = [], 8
    for _ in range(n):
        (length,) = struct.unpack(">I", leaf[at:at + 4])
        name = leaf[at + 4:at + 4 + 2 * length].decode("utf-16-be")
        at += 4 + 2 * length
        code, kind = leaf[at:at + 4], leaf[at + 4:at + 8]
        at += 8
        if kind == b"blob":
            (size,) = struct.unpack(">I", leaf[at:at + 4])
            value = leaf[at + 4:at + 4 + size]
            at += 4 + size
        elif kind in (b"long", b"type"):
            value = struct.unpack(">I", leaf[at:at + 4])[0] if kind == b"long" else leaf[at:at + 4]
            at += 4
        else:
            raise AssertionError(f"unexpected type {kind!r}")
        found.append((name, code, kind, value))
    used = [(address & ~0x1F, address & 0x1F) for address in offsets] + [(0, 5)]
    return found, used, free


class StoreTests(unittest.TestCase):
    RECORDS = [
        ds_store.icon_location("SID.app", 180, 214),
        ds_store.plist_record(".", b"bwsp", {"ShowToolbar": False}),
        ds_store.Record(".", b"vSrn", b"long", 1),
        ds_store.icon_location("Applications", 480, 214),
        ds_store.Record(".", b"icvl", b"type", b"icnv"),
    ]

    def test_finder_reads_every_record_back_in_its_order(self):
        records, _, _ = read_store(ds_store.contents(self.RECORDS))
        self.assertEqual([(name, code) for name, code, _, _ in records],
                         [(".", b"bwsp"), (".", b"icvl"), (".", b"vSrn"), ("Applications", b"Iloc"), ("SID.app", b"Iloc")])
        values = {(name, code): value for name, code, _, value in records}
        self.assertEqual(plistlib.loads(values[(".", b"bwsp")]), {"ShowToolbar": False})
        self.assertEqual(values[(".", b"vSrn")], 1)
        self.assertEqual(values[(".", b"icvl")], b"icnv")
        self.assertEqual(struct.unpack(">IIII", values[("SID.app", b"Iloc")]), (180, 214, 0xFFFFFFFF, 0xFFFF0000))

    def test_the_used_and_free_blocks_cover_the_space_once(self):
        _, used, free = read_store(ds_store.contents(self.RECORDS))
        pieces = sorted(used + free)
        self.assertEqual(sum(1 << width for _, width in pieces), 1 << 31)
        end = 0
        for offset, width in pieces:
            self.assertEqual(offset, end, "blocks must neither overlap nor leave a gap")
            self.assertEqual(offset % (1 << width), 0, "a buddy block starts at a multiple of its size")
            end = offset + (1 << width)

    def test_too_many_records_for_one_page_are_refused(self):
        many = [ds_store.icon_location(f"file-{n:04}.txt", n, n) for n in range(200)]
        with self.assertRaises(ValueError):
            ds_store.contents(many)


class AliasTests(unittest.TestCase):
    def test_the_alias_names_the_volume_the_file_and_its_paths(self):
        data = finder_alias.record("Sid", 3_900_000_000.5, 2, ".background.tiff", 31, 3_900_000_100.25)
        appinfo, length, version = struct.unpack(">4shh", data[:8])
        self.assertEqual((appinfo, length, version), (b"\0\0\0\0", len(data), 2))
        kind, volume, volume_date, fs, disk, folder, name, file_id = struct.unpack(">h28pI2shI64pI", data[8:8 + 110])
        self.assertEqual((kind, volume, volume_date, fs, folder, name, file_id),
                         (0, b"Sid", 3_900_000_000, b"H+", 2, b".background.tiff", 31))
        tags, at = {}, 8 + 142
        while True:
            number, size = struct.unpack(">hh", data[at:at + 4])
            if number == -1:
                break
            tags[number] = data[at + 4:at + 4 + size]
            at += 4 + size + (size & 1)
        self.assertEqual(at + 4, len(data))
        self.assertEqual(tags[finder_alias.TAG_CARBON_PATH], b"Sid:.background.tiff")
        self.assertEqual(tags[finder_alias.TAG_POSIX_PATH], b"/.background.tiff")
        self.assertEqual(tags[finder_alias.TAG_MOUNT_POINT], b"/Volumes/Sid")
        self.assertEqual(tags[finder_alias.TAG_UNICODE_FILE_NAME][2:].decode("utf-16-be"), ".background.tiff")
        self.assertEqual(struct.unpack(">Q", tags[finder_alias.TAG_PRECISE_VOLUME_DATE])[0], int(3_900_000_000.5 * 65536))

    def test_the_picture_must_be_in_the_top_folder(self):
        with self.assertRaises(ValueError):
            finder_alias.for_file(Path("/Volumes/Sid/art/b.tiff"), Path("/Volumes/Sid"), "Sid")


def png_size(path):
    data = path.read_bytes()[:24]
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    return struct.unpack(">II", data[16:24])


class LayoutTests(unittest.TestCase):
    def test_the_records_lay_out_the_window_from_the_layout(self):
        shape = dmg.layout()
        records = {(record.name, record.code): record for record in dmg.finder_records("SID.app", b"alias")}
        window = plistlib.loads(records[(".", b"bwsp")].value)
        for chrome in ("ShowToolbar", "ShowSidebar", "ShowStatusBar", "ShowPathbar", "ShowTabView"):
            self.assertIs(window[chrome], False)
        self.assertTrue(window["WindowBounds"].endswith(f"{{{shape['window']['width']}, {shape['window']['height']}}}}}"))
        view = plistlib.loads(records[(".", b"icvp")].value)
        self.assertEqual((view["backgroundType"], view["backgroundImageAlias"]), (2, b"alias"))
        self.assertEqual((view["iconSize"], view["textSize"]), (shape["icon_size"], shape["text_size"]))
        self.assertEqual(view["arrangeBy"], "none")
        app = struct.unpack(">II", records[("SID.app", b"Iloc")].value[:8])
        self.assertEqual(app, (shape["app"]["x"], shape["app"]["y"]))
        applications = struct.unpack(">II", records[("Applications", b"Iloc")].value[:8])
        self.assertEqual(applications, (shape["applications"]["x"], shape["applications"]["y"]))

    def test_the_pictures_are_the_window_at_1x_and_2x(self):
        window = dmg.layout()["window"]
        self.assertEqual(png_size(dmg.ART / "background.png"), (window["width"], window["height"]))
        self.assertEqual(png_size(dmg.ART / "background@2x.png"), (window["width"] * 2, window["height"] * 2))

    def test_sizes_and_commands(self):
        self.assertEqual(dmg.megabytes_for(10 * 1024 * 1024), 10 * 1024 + 1024 + 64)
        self.assertEqual(dmg.hdiutil_create_command(Path("/w.dmg"), 500), ["hdiutil", "create", "-size", "500m", "-fs", "HFS+", "-volname", "Sid", "/w.dmg"])
        self.assertEqual(dmg.hdiutil_convert_command(Path("/w.dmg"), Path("/o.dmg"))[-4:], ["-format", "UDZO", "-o", "/o.dmg"][-4:])
        self.assertEqual(dmg.background_command(Path("/m/.background.tiff"))[:2], ["tiffutil", "-cathidpicheck"])
        self.assertEqual(len(bytes.fromhex(dmg.CUSTOM_ICON_FINDER_INFO)), 32)


@unittest.skipUnless(sys.platform == "darwin" and shutil.which("hdiutil") and os.environ.get("SID_TEST_DMG") == "1",
                     "makes a real disk image: set SID_TEST_DMG=1 on a Mac")
class ImageTests(unittest.TestCase):
    def test_a_whole_image_has_the_window_and_no_readme(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            app = folder / "SID.app"
            (app / "Contents/MacOS").mkdir(parents=True)
            (app / "Contents/MacOS/SID").write_bytes(b"#!/bin/sh\n")
            (app / "Contents/Resources").mkdir()
            (app / "Contents/Resources/AppIcon.icns").write_bytes(b"icns\0\0\0\x08")
            archive = folder / "Sid.dmg"
            dmg.build_dmg(app, archive)
            mount = folder / "mount"
            mount.mkdir()
            subprocess.run(["hdiutil", "attach", str(archive), "-nobrowse", "-readonly", "-mountpoint", str(mount)],
                           check=True, stdout=subprocess.DEVNULL)
            try:
                names = sorted(os.listdir(mount))
                self.assertIn(".DS_Store", names)
                self.assertNotIn("README-FIRST.txt", names)
                for name in ("SID.app", "Applications", dmg.BACKGROUND_NAME, dmg.VOLUME_ICON_NAME):
                    self.assertIn(name, names)
                records, _, _ = read_store((mount / ".DS_Store").read_bytes())
                view = plistlib.loads(next(value for name, code, _, value in records if code == b"icvp"))
                alias = view["backgroundImageAlias"]
                file_id = struct.unpack(">I", alias[8 + 106:8 + 110])[0]
                self.assertEqual(file_id, os.stat(mount / dmg.BACKGROUND_NAME).st_ino)
                info = subprocess.run(["xattr", "-px", "com.apple.FinderInfo", str(mount)], check=True,
                                      stdout=subprocess.PIPE, universal_newlines=True).stdout
                self.assertEqual(bytes.fromhex(info.replace(" ", "").replace("\n", ""))[8] & 0x04, 0x04)
            finally:
                subprocess.run(["hdiutil", "detach", str(mount)], check=False, stdout=subprocess.DEVNULL)


if __name__ == "__main__":
    unittest.main()

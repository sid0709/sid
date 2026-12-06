"""Tests of the pure parts of brand_exe.py: the icon and the version resource."""
import contextlib
import io
import struct
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import brand_exe  # noqa: E402


def fake_png(pixels: int) -> bytes:
    """Just enough of a PNG for png_size and the icon builders."""
    header = struct.pack(">II", pixels, pixels) + b"\x08\x06\x00\x00\x00"
    return brand_exe.PNG_SIGNATURE + struct.pack(">I", 13) + b"IHDR" + header + b"\0\0\0\0" + b"payload-%d" % pixels


class IconTests(unittest.TestCase):
    def test_png_size_reads_the_header(self):
        self.assertEqual(brand_exe.png_size(fake_png(64)), (64, 64))
        with self.assertRaises(ValueError):
            brand_exe.png_size(b"GIF89a" + b"\0" * 30)

    def test_the_real_icons_are_square_and_the_size_their_name_says(self):
        images = brand_exe.load_icon_images()
        self.assertEqual([pixels for pixels, _ in images], list(brand_exe.ICON_SIZES))

    def test_ico_file_layout(self):
        images = [(16, fake_png(16)), (32, fake_png(32)), (256, fake_png(256))]
        ico = brand_exe.build_ico(images)
        reserved, kind, count = struct.unpack_from("<HHH", ico, 0)
        self.assertEqual((reserved, kind, count), (0, 1, 3))
        for index, (pixels, data) in enumerate(images):
            width, height, colors, zero, planes, bits, size, offset = struct.unpack_from("<BBBBHHII", ico, 6 + 16 * index)
            self.assertEqual((width, height), (0 if pixels == 256 else pixels,) * 2)
            self.assertEqual((colors, zero, planes, bits), (0, 0, 1, 32))
            self.assertEqual(size, len(data))
            self.assertEqual(ico[offset:offset + size], data)

    def test_group_icon_resource_names_the_icon_images(self):
        images = [(16, fake_png(16)), (32, fake_png(32))]
        group = brand_exe.build_group_icon(images, first_id=5)
        self.assertEqual(len(group), 6 + 14 * 2)
        self.assertEqual(brand_exe.group_icon_ids(group), [5, 6])
        width, height, colors, zero, planes, bits, size, icon_id = struct.unpack_from("<BBBBHHIH", group, 6)
        self.assertEqual((width, height, planes, bits, size, icon_id), (16, 16, 1, 32, len(images[0][1]), 5))
        with self.assertRaises(ValueError):
            brand_exe.group_icon_ids(b"\0" * 20)

    def test_sizes_out_of_range_are_refused(self):
        for pixels in (0, 257, -1):
            with self.assertRaises(ValueError):
                brand_exe.build_ico([(pixels, b"x")])


def read_node(data: bytes, start: int):
    """Parses one version resource structure the way Windows reads it: returns (node, end)."""
    assert start % 4 == 0, f"structure at {start} is not on a four-byte boundary"
    length, value_length, kind = struct.unpack_from("<HHH", data, start)
    end = start + length
    key_end = start + 6
    while data[key_end:key_end + 2] != b"\0\0":
        key_end += 2
    key = data[start + 6:key_end].decode("utf-16-le")
    position = (key_end + 2 + 3) & ~3
    size = value_length * 2 if kind == 1 else value_length
    value = data[position:position + size]
    position = (position + size + 3) & ~3
    children = []
    while position < end:
        child, child_end = read_node(data, position)
        children.append(child)
        position = (child_end + 3) & ~3
    return {"key": key, "kind": kind, "value": value, "children": children}, end


class VersionInfoTests(unittest.TestCase):
    def test_the_resource_parses_the_way_windows_reads_it(self):
        data = brand_exe.build_version_info(version="0.2.0-rc.1", original_name="SID.exe")
        root, end = read_node(data, 0)
        self.assertEqual(end, len(data), "the root structure's length covers the whole resource")
        self.assertEqual(root["key"], "VS_VERSION_INFO")
        signature, structure, file_ms, file_ls, product_ms, product_ls = struct.unpack_from("<6I", root["value"], 0)
        self.assertEqual(signature, 0xFEEF04BD)
        self.assertEqual(structure, 0x00010000)
        self.assertEqual((file_ms, file_ls), (0x00000002, 0x00000000))
        self.assertEqual((product_ms, product_ls), (file_ms, file_ls))
        self.assertEqual(len(root["value"]), 52)
        string_info, var_info = root["children"]
        self.assertEqual(string_info["key"], "StringFileInfo")
        self.assertEqual(var_info["key"], "VarFileInfo")
        (table,) = string_info["children"]
        self.assertEqual(table["key"], "040904B0")
        strings = {child["key"]: child["value"].decode("utf-16-le").rstrip("\0") for child in table["children"]}
        self.assertEqual(strings["ProductName"], "Sid")
        self.assertEqual(strings["FileDescription"], "Sid")
        self.assertEqual(strings["ProductVersion"], "0.2.0-rc.1")
        self.assertEqual(strings["FileVersion"], "0.2.0.0")
        self.assertEqual(strings["OriginalFilename"], "SID.exe")
        self.assertEqual(strings["InternalName"], "SID")
        (translation,) = var_info["children"]
        self.assertEqual(translation["key"], "Translation")
        self.assertEqual(struct.unpack("<HH", translation["value"]), (0x0409, 0x04B0))

    def test_a_library_is_marked_as_one(self):
        app = brand_exe.build_version_info(version="1.2.3", original_name="SID.exe", kind="app")
        library = brand_exe.build_version_info(version="1.2.3", original_name="SID.dll", kind="dll")
        self.assertEqual(struct.unpack_from("<I", read_node(app, 0)[0]["value"], 36)[0], 1)
        self.assertEqual(struct.unpack_from("<I", read_node(library, 0)[0]["value"], 36)[0], 2)

    def test_a_version_that_cannot_be_written_is_refused(self):
        with self.assertRaises(ValueError):
            brand_exe.build_version_info(version="1.2", original_name="SID.exe")


class BrandedTests(unittest.TestCase):
    def test_an_executable_with_sids_version_information_is_recognised(self):
        branded = b"MZ" + b"\x90" * 1000 + brand_exe.build_version_info(version="0.2.0", original_name="SID.exe") + b"\0" * 100
        self.assertTrue(brand_exe.is_branded(branded))

    def test_cefs_bootstrap_and_other_products_are_not(self):
        self.assertFalse(brand_exe.is_branded(b"MZ" + b"\x90" * 1000))
        other = brand_exe.build_version_info(version="0.2.0", original_name="SID.exe", product="Chromium Embedded Framework")
        self.assertFalse(brand_exe.is_branded(b"MZ" + other))
        # "Sid" somewhere else in the file is not enough
        self.assertFalse(brand_exe.is_branded("Sid\0".encode("utf-16-le") + b"\0" * 64))


class CommandTests(unittest.TestCase):
    def test_dry_run_prints_the_plan_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as temp:
            folder, dist = Path(temp) / "SID-windows", Path(temp) / "dist"
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                code = brand_exe.main(["--dry-run", "--version", "0.2.0", "--arch", "amd64", "--folder", str(folder), "--dist", str(dist)])
            self.assertEqual(code, 0)
            text = output.getvalue()
            self.assertIn("would embed Sid's icon", text)
            self.assertIn(str(folder / "SID.dll"), text)
            self.assertIn(str(dist / "SID-windows-x86_64.zip"), text)
            self.assertIn("would sign SID.exe and SID.dll", text)
            self.assertIn("SHA256SUMS", text)
            self.assertEqual(list(Path(temp).iterdir()), [])

    def test_no_archive_leaves_the_zip_out_of_the_plan(self):
        lines = brand_exe.plan(Path("f"), "0.2.0", None, "x64")
        self.assertEqual(len(lines), 3)
        self.assertIn("sign SID.exe and SID.dll", lines[2])
        self.assertIn("--no-sign", brand_exe.plan(Path("f"), "0.2.0", None, "x64", sign=False)[2])

    @unittest.skipIf(sys.platform == "win32", "checks the message of other systems")
    def test_a_real_run_on_another_system_says_why_it_cannot(self):
        error = io.StringIO()
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(error):
            code = brand_exe.main(["--version", "0.2.0", "--arch", "x64", "--no-archive"])
        self.assertEqual(code, 2)
        self.assertIn("Windows", error.getvalue())


if __name__ == "__main__":
    unittest.main()

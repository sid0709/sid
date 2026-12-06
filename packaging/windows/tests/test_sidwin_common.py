"""Tests of the helpers that build_msi.py, brand_exe.py and winget.py share."""
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import sidwin_common as common  # noqa: E402


class VersionTests(unittest.TestCase):
    def test_workspace_version_is_read_from_the_workspace_package_table(self):
        manifest = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "1.4.2"\nedition = "2024"\n\n[workspace.dependencies]\nurl = "2.5"\nversion = "9.9.9"\n'
        self.assertEqual(common.workspace_version(manifest), "1.4.2")
        with self.assertRaises(ValueError):
            common.workspace_version("[workspace]\nmembers = []\n")
        with self.assertRaises(ValueError):
            common.workspace_version("[workspace.package]\nedition = \"2024\"\n")

    def test_the_real_workspace_version_is_a_msi_version(self):
        self.assertEqual(common.product_version(common.read_workspace_version()), common.read_workspace_version().split("-")[0])

    def test_product_version_drops_what_msi_cannot_order(self):
        for given, wanted in [
            ("0.1.0", "0.1.0"),
            ("0.2.0-rc.1", "0.2.0"),
            ("1.2.3+build.5", "1.2.3"),
            ("1.2.3.4", "1.2.3"),
            ("255.255.65535", "255.255.65535"),
            (" 3.0.1 ", "3.0.1"),
        ]:
            self.assertEqual(common.product_version(given), wanted, given)

    def test_product_version_refuses_what_msi_cannot_carry(self):
        for given in ["1.2", "abc", "256.0.0", "0.256.0", "0.0.65536", "", "v1.2.3"]:
            with self.assertRaises(ValueError, msg=given):
                common.product_version(given)

    def test_file_version_has_four_numbers(self):
        self.assertEqual(common.file_version("0.2.0"), (0, 2, 0, 0))
        self.assertEqual(common.file_version("1.2.3.4"), (1, 2, 3, 4))
        self.assertEqual(common.file_version("1.2.3-beta"), (1, 2, 3, 0))
        with self.assertRaises(ValueError):
            common.file_version("1.2")
        with self.assertRaises(ValueError):
            common.file_version("1.2.70000")


class ArchitectureTests(unittest.TestCase):
    def test_names_from_hosts_and_users(self):
        for given, wanted in [("AMD64", "x64"), ("x86_64", "x64"), ("x64", "x64"), ("ARM64", "arm64"), ("aarch64", "arm64")]:
            self.assertEqual(common.wix_arch(given), wanted)
        with self.assertRaises(ValueError):
            common.wix_arch("i386")

    def test_artifact_names_follow_packaging_build_py(self):
        self.assertEqual(common.ARTIFACT_ARCH, {"x64": "x86_64", "arm64": "arm64"})


class CodeTests(unittest.TestCase):
    def test_the_upgrade_code_is_the_fixed_guid_of_sid_wxs(self):
        code = common.upgrade_code()
        self.assertRegex(code, r"^[0-9A-F]{8}(-[0-9A-F]{4}){3}-[0-9A-F]{12}$")
        self.assertEqual(code, common.upgrade_code(common.WXS))

    def test_the_product_code_depends_on_version_and_architecture_only(self):
        first = common.product_code("0.1.0", "x64")
        self.assertEqual(first, common.product_code("0.1.0", "amd64"))
        self.assertRegex(first, r"^[0-9A-F]{8}(-[0-9A-F]{4}){3}-[0-9A-F]{12}$")
        others = {common.product_code("0.1.1", "x64"), common.product_code("0.1.0", "arm64"), common.product_code("0.1.0-rc.1", "x64")}
        self.assertEqual(len(others | {first}), 4)

    def test_the_upgrade_code_is_not_a_product_code(self):
        self.assertNotEqual(common.upgrade_code(), common.product_code("0.1.0", "x64"))

    def test_a_wxs_without_a_literal_upgrade_code_is_refused(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "x.wxs"
            path.write_text('<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs"><Package UpgradeCode="$(UpgradeCode)" /></Wix>')
            with self.assertRaises(ValueError):
                common.upgrade_code(path)


class ChecksumTests(unittest.TestCase):
    def test_parse_checksums(self):
        digest = "ab" * 32
        other = "CD" * 32
        sums = common.parse_checksums(f"{digest}  SID-windows-x86_64.msi\n\n{other} *SID-windows-x86_64.zip\n")
        self.assertEqual(sums, {"SID-windows-x86_64.msi": digest, "SID-windows-x86_64.zip": other.lower()})
        with self.assertRaises(ValueError):
            common.parse_checksums("not a checksum line\n")

    def test_write_checksums_lists_every_file_and_drops_the_old_signature(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            (folder / "SID-windows-x86_64.zip").write_bytes(b"zip")
            (folder / "SID-windows-x86_64.msi").write_bytes(b"msi")
            (folder / "SHA256SUMS.sig").write_bytes(b"old")
            (folder / "winget").mkdir()
            common.write_checksums(folder)
            sums = common.parse_checksums((folder / "SHA256SUMS").read_text())
            self.assertEqual(sorted(sums), ["SID-windows-x86_64.msi", "SID-windows-x86_64.zip"])
            self.assertEqual(sums["SID-windows-x86_64.msi"], common.sha256(folder / "SID-windows-x86_64.msi"))
            self.assertFalse((folder / "SHA256SUMS.sig").exists())

    def test_archive_zip_names_entries_under_the_folder_name(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp) / "SID-windows"
            (folder / "locales").mkdir(parents=True)
            (folder / "SID.exe").write_bytes(b"exe")
            (folder / ".sid-package").write_text("0.1.0\n")
            (folder / "locales" / "en-US.pak").write_bytes(b"pak")
            archive = Path(temp) / "SID-windows-x86_64.zip"
            common.archive_zip(folder, archive)
            with zipfile.ZipFile(archive) as zipped:
                names = set(zipped.namelist())
            self.assertIn("SID-windows/SID.exe", names)
            self.assertIn("SID-windows/.sid-package", names)
            self.assertIn("SID-windows/locales/en-US.pak", names)


if __name__ == "__main__":
    unittest.main()

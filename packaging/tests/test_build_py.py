"""Tests for packaging/build.py: where the engine comes from, and what a release folder lists."""
import json
import os
import tempfile
import unittest
import unittest.mock
import zipfile
from pathlib import Path

from support import ROOT, add_path, load

add_path("packaging")
build = load("sid_build", "packaging/build.py")

VERSION = build.manifest_version()


def make_sdk(root, sdk_dir="cef_macos_aarch64", version=VERSION):
    sdk = Path(root) / sdk_dir
    sdk.mkdir(parents=True)
    (sdk / "archive.json").write_text(json.dumps({"type": "minimal", "name": f"cef_binary_{version}+gabc+chromium-1.0.0.0_macosarm64_minimal.tar.bz2", "sha1": "1" * 40}))
    return sdk


class SdkLookupTests(unittest.TestCase):
    def test_every_folder_layout_finds_the_sdk(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = make_sdk(Path(folder) / f"{VERSION}-codecs")
            self.assertEqual(build.find_sdk(sdk, VERSION, "cef_macos_aarch64"), sdk)  # the SDK itself
            self.assertEqual(build.find_sdk(sdk.parent, VERSION, "cef_macos_aarch64"), sdk)  # the folder cef-build installs
            self.assertEqual(build.find_sdk(Path(folder), VERSION, "cef_macos_aarch64"), sdk)  # the folder around <version>-codecs
            self.assertIsNone(build.find_sdk(Path(folder) / "elsewhere", VERSION, "cef_macos_aarch64"))
        with tempfile.TemporaryDirectory() as folder:
            versioned = make_sdk(Path(folder) / VERSION)
            self.assertEqual(build.find_sdk(folder, VERSION, "cef_macos_aarch64"), versioned)  # CEF_PATH's versioned layout

    def test_another_version_is_not_taken(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = make_sdk(folder, version="1.2.3")
            self.assertIsNone(build.find_sdk(sdk, VERSION, "cef_macos_aarch64"))

    def test_a_folder_becomes_cef_path_and_an_address_becomes_the_download_url(self):
        saved = {key: os.environ.get(key) for key in ("CEF_PATH", "CEF_DOWNLOAD_URL")}
        try:
            with tempfile.TemporaryDirectory() as folder:
                sdk = make_sdk(Path(folder) / f"{VERSION}-codecs")
                os.environ["CEF_DOWNLOAD_URL"] = "https://old.example/"
                build.configure_cef_dist(str(sdk.parent), "macos", "aarch64")
                self.assertEqual(os.environ["CEF_PATH"], str(sdk))
                self.assertNotIn("CEF_DOWNLOAD_URL", os.environ)
                build.configure_cef_dist("https://github.com/o/r/releases/download/cef-158.0.7-codecs/", "macos", "aarch64")
                self.assertEqual(os.environ["CEF_DOWNLOAD_URL"], "https://github.com/o/r/releases/download/cef-158.0.7-codecs")
                self.assertNotIn("CEF_PATH", os.environ)
                with self.assertRaises(SystemExit):
                    build.configure_cef_dist(str(Path(folder) / "nothing"), "macos", "aarch64")
        finally:
            for key, value in saved.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value

    def test_sdk_for_finds_cargo_download_in_both_build_layouts(self):
        with unittest.mock.patch.dict(os.environ):
            os.environ.pop("CEF_PATH", None)
            for build_script_dir in ("cef-dll-sys-0123", "cef-dll-sys/0123"):
                with tempfile.TemporaryDirectory() as folder:
                    sdk = make_sdk(Path(folder) / "release/build" / build_script_dir / "out")
                    self.assertEqual(build.sdk_for(Path(folder), "macos", "aarch64"), sdk)

    def test_sdk_for_follows_cef_path(self):
        saved = os.environ.get("CEF_PATH")
        try:
            with tempfile.TemporaryDirectory() as folder:
                sdk = make_sdk(Path(folder) / f"{VERSION}-codecs")
                os.environ["CEF_PATH"] = str(sdk)
                self.assertEqual(build.sdk_for(Path(folder), "macos", "aarch64"), sdk)
        finally:
            if saved is None:
                os.environ.pop("CEF_PATH", None)
            else:
                os.environ["CEF_PATH"] = saved


class ChecksumTests(unittest.TestCase):
    def test_signatures_are_not_release_files_and_old_ones_are_dropped(self):
        with tempfile.TemporaryDirectory() as folder:
            dist = Path(folder)
            for name in ("SID-linux-x86_64.tar.gz", "SID-linux-x86_64.deb", "SID-linux-x86_64.deb.asc", "SHA256SUMS", "SHA256SUMS.sig", "SHA256SUMS.asc"):
                (dist / name).write_text(name)
            (dist / "winget").mkdir()
            build.write_checksums(dist)
            lines = (dist / "SHA256SUMS").read_text().splitlines()
            self.assertEqual([line.split("  ")[1] for line in lines], ["SID-linux-x86_64.deb", "SID-linux-x86_64.tar.gz"])
            self.assertFalse((dist / "SHA256SUMS.sig").exists())
            self.assertFalse((dist / "SHA256SUMS.asc").exists())

    def test_the_helpers_the_windows_and_linux_scripts_load_are_there(self):
        for name in ("write_checksums", "archive_zip", "sha256", "is_linux_runtime", "archive_tar_gz"):
            self.assertTrue(callable(getattr(build, name)), name)

    def test_the_zip_keeps_the_folder_name(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "SID-windows"
            source.mkdir()
            (source / "SID.exe").write_text("x")
            archive = Path(folder) / "out.zip"
            build.archive_zip(source, archive)
            self.assertEqual(zipfile.ZipFile(archive).namelist(), ["SID-windows/SID.exe"])


if __name__ == "__main__":
    unittest.main()


class PackagingTests(unittest.TestCase):
    """The Windows and Linux folders get the notices, and nothing else of what the installer scripts rely on changed."""

    def setUp(self):
        import notices

        self.notices = notices
        self.patch = unittest.mock.patch.object(notices, "ensure_third_party", return_value=ROOT / "THIRD_PARTY.md")
        self.patch.start()
        self.addCleanup(self.patch.stop)
        # The fake bootstrap.exe is no program to put an icon into (windows/tests/test_brand_exe.py covers that).
        branding = unittest.mock.patch.object(build, "brand_windows")
        self.brand = branding.start()
        self.addCleanup(branding.stop)
        # No Visual Studio is needed to lay out a folder (windows/tests/test_build_setup.py covers the runtime).
        runtime = unittest.mock.patch.object(build, "add_vc_runtime")
        self.runtime = runtime.start()
        self.addCleanup(runtime.stop)

    def fake_sdk(self, folder, windows=False):
        sdk = Path(folder) / "sdk"
        (sdk / ("Release" if windows else ".")).mkdir(parents=True, exist_ok=True)
        (sdk / "CREDITS.html").write_text("credits")
        if windows:
            (sdk / "Release" / "bootstrap.exe").write_text("bootstrap")
        return sdk

    def test_a_linux_folder_has_the_runtime_the_marker_and_the_notices(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "target"
            (target / "release" / "locales").mkdir(parents=True)
            for name in ("sid", "libcef.so", "icudtl.dat", "chrome-sandbox", "notes.txt"):
                (target / "release" / name).write_text(name)
            (target / "release" / "locales" / "en-US.pak").write_text("pak")
            output = build.package_linux(target, self.fake_sdk(folder), "0.1.0")
            names = sorted(path.name for path in output.iterdir())
            for expected in (".sid-package", "CEF-CREDITS.html", "CEF-LICENSE.txt", "LICENSE.txt", "THIRD_PARTY.md", "chrome-sandbox",
                             "icudtl.dat", "libcef.so", "locales", "sid"):
                self.assertIn(expected, names)
            self.assertNotIn("notes.txt", names)
            self.assertEqual((output / ".sid-package").read_text(), "0.1.0\n")

    def test_a_windows_folder_is_branded_and_carries_the_notices(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "target"
            (target / "release" / "locales").mkdir(parents=True)
            for name in ("sid_app.dll", "libcef.dll", "resources.pak", "other.dll"):
                (target / "release" / name).write_text(name)
            output = build.package_windows(target, self.fake_sdk(folder, windows=True), "0.1.0")
            names = sorted(path.name for path in output.iterdir())
            for expected in ("SID.exe", "SID.dll", "libcef.dll", "THIRD_PARTY.md", "LICENSE.txt", "CEF-LICENSE.txt", ".sid-package"):
                self.assertIn(expected, names)
            self.assertNotIn("sid_app.dll", names)
            (folder, version), _ = self.brand.call_args
            self.assertEqual((folder.name, version), ("SID-windows", "0.1.0"))

    def test_the_runtime_is_taken_from_cargos_newer_build_folder(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "target"
            (target / "release" / "build" / "locales").mkdir(parents=True)
            (target / "release" / "sid_app.dll").write_text("app")
            for name in ("libcef.dll", "resources.pak"):
                (target / "release" / "build" / name).write_text(name)
            output = build.package_windows(target, self.fake_sdk(folder, windows=True), "0.1.0")
            names = sorted(path.name for path in output.iterdir())
            for expected in ("SID.dll", "libcef.dll", "resources.pak", "locales"):
                self.assertIn(expected, names)

    def test_a_codec_build_adds_its_own_notice(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.fake_sdk(folder)
            (Path(folder) / "sid-build.json").write_text(json.dumps({"cef_version": "158.0.7+g1+chromium-158.0.1.1", "codecs": {"h264": True, "aac": True}}))
            target = Path(folder) / "target"
            (target / "release").mkdir(parents=True)
            for name in ("sid", "libcef.so"):
                (target / "release" / name).write_text(name)
            output = build.package_linux(target, sdk, "0.1.0")
            self.assertIn("CEF-CODECS.txt", [path.name for path in output.iterdir()])

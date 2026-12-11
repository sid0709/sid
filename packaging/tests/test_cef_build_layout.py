"""packaging/cef-build/build.py: the layout of an installed SDK, the index documents and the self-check (split out of test_cef_build.py)."""

import io
import json
import tarfile
import tempfile
import unittest
from pathlib import Path

from cef_build_support import FULL, cef


class LayoutTests(unittest.TestCase):
    def make_extracted(self, folder, host_os):
        extracted = Path(folder) / "cef_binary_x_minimal"
        (extracted / "Release" / "Chromium Embedded Framework.framework").mkdir(parents=True)
        (extracted / "Release" / "Chromium Embedded Framework.framework" / "Chromium Embedded Framework").write_text("x")
        (extracted / "Resources" / "locales").mkdir(parents=True)
        (extracted / "Resources" / "resources.pak").write_text("p")
        for name in ("include", "libcef_dll", "cmake"):
            (extracted / name).mkdir()
        for name in ("CMakeLists.txt", "CREDITS.html", "LICENSE.txt", "README.txt"):
            (extracted / name).write_text(name)
        return extracted

    def test_mac_layout_matches_what_download_cef_leaves(self):
        with tempfile.TemporaryDirectory() as folder:
            extracted = self.make_extracted(folder, "macos")
            target = Path(folder) / "cef_macos_aarch64"
            cef.layout_like_download_cef(extracted, target, "macos")
            names = sorted(path.name for path in target.iterdir())
            self.assertEqual(names, ["CMakeLists.txt", "CREDITS.html", "Chromium Embedded Framework.framework", "cmake", "include", "libcef_dll"])
            self.assertTrue((extracted / "LICENSE.txt").exists())  # left behind, as download-cef leaves it

    def test_other_systems_get_the_resources_merged_in(self):
        with tempfile.TemporaryDirectory() as folder:
            extracted = self.make_extracted(folder, "linux")
            target = Path(folder) / "cef_linux_x86_64"
            cef.layout_like_download_cef(extracted, target, "linux")
            self.assertTrue((target / "resources.pak").is_file())
            self.assertTrue((target / "locales").is_dir())

    def test_archive_json_is_what_download_cef_writes(self):
        data = json.loads(cef.archive_json_text("cef_binary_x.tar.bz2", "a" * 40))
        self.assertEqual(data, {"type": "minimal", "name": "cef_binary_x.tar.bz2", "sha1": "a" * 40})

    def test_the_archive_unpacks_and_refuses_a_path_that_escapes(self):
        with tempfile.TemporaryDirectory() as folder:
            archive = Path(folder) / "ok.tar.bz2"
            payload = Path(folder) / "payload"
            payload.write_text("hello")
            with tarfile.open(archive, "w:bz2") as tar:
                tar.add(payload, arcname="dir/payload")
            out = Path(folder) / "out"
            out.mkdir()
            cef.safe_extract(archive, out)
            self.assertEqual((out / "dir" / "payload").read_text(), "hello")
            bad = Path(folder) / "bad.tar.bz2"
            with tarfile.open(bad, "w:bz2") as tar:
                member = tarfile.TarInfo("../escape")
                member.size = 0
                tar.addfile(member, io.BytesIO(b""))
            with self.assertRaises(cef.Failure):
                cef.safe_extract(bad, out)


class IndexTests(unittest.TestCase):
    def test_the_index_has_every_platform_key_download_cef_requires(self):
        host = cef.host_for("Darwin", "arm64")
        document = cef.index_document(host, cef.Pins(FULL), cef.Pins(FULL).archive_name(host), "b" * 40, 12345, when="2026-12-06T00:00:00.000Z")
        self.assertEqual(set(document), set(cef.INDEX_PLATFORMS))
        entry = document["macosarm64"]["versions"][0]
        self.assertEqual(entry["cef_version"], FULL)
        self.assertEqual(entry["channel"], "stable")
        self.assertEqual(entry["files"][0]["type"], "minimal")
        self.assertEqual(document["windows64"]["versions"], [])

    def test_fragments_merge_and_a_version_is_listed_once(self):
        mac = cef.index_document(cef.host_for("Darwin", "arm64"), cef.Pins(FULL), "a.tar.bz2", "1" * 40, 1)
        win = cef.index_document(cef.host_for("Windows", "x86_64"), cef.Pins(FULL), "b.tar.bz2", "2" * 40, 2)
        merged = cef.merge_index_documents([mac, win, mac])
        self.assertEqual(len(merged["macosarm64"]["versions"]), 1)
        self.assertEqual(len(merged["windows64"]["versions"]), 1)
        self.assertEqual(merged["linux64"]["versions"], [])

    def test_the_merge_command_writes_a_file(self):
        with tempfile.TemporaryDirectory() as folder:
            first = Path(folder) / "a.json"
            first.write_text(json.dumps(cef.index_document(cef.host_for("Darwin", "arm64"), cef.Pins(FULL), "a", "1" * 40, 1)))
            out = Path(folder) / "index.json"
            self.assertEqual(cef.command_merge_index([str(first)], str(out), say=lambda text: None), 0)
            self.assertIn("macosarm64", json.loads(out.read_text()))


class VerifyTests(unittest.TestCase):
    def make_sdk(self, folder, with_markers):
        sdk = Path(folder) / "cef_macos_aarch64"
        framework = sdk / "Chromium Embedded Framework.framework"
        (framework / "Resources").mkdir(parents=True)
        binary = framework / "Chromium Embedded Framework"
        body = b"\0" * (101 * 1000 * 1000)
        extra = b"nal_length_size\0is_avc\0dual_mono_mode\0" if with_markers else b"H.264 / AVC\0"
        binary.write_bytes(body + extra)
        (framework / "Resources" / "Info.plist").write_bytes(
            __import__("plistlib").dumps({"CFBundleShortVersionString": "158.0.7.0"}))
        for name in ("include", "libcef_dll", "cmake"):
            (sdk / name).mkdir()
        (sdk / "include" / "cef_version.h").write_text(f'#define CEF_VERSION "{FULL}"\n')
        (sdk / "CMakeLists.txt").write_text("x")
        (sdk / "CREDITS.html").write_text("x")
        (sdk / "archive.json").write_text(cef.archive_json_text(f"cef_binary_{FULL}_macosarm64_minimal.tar.bz2", "c" * 40))
        return sdk

    def checks(self, with_markers, args_gn=None):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.make_sdk(folder, with_markers)
            return cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL), None, args_gn)

    def test_a_good_sdk_passes_and_a_stock_one_only_warns(self):
        good = self.checks(True)
        self.assertFalse([check for check in good if check.level == "fail"], [c.text for c in good])
        self.assertFalse([check for check in good if check.level == "warn"])
        stock = self.checks(False)
        self.assertFalse([check for check in stock if check.level == "fail"])
        self.assertEqual(len([check for check in stock if check.level == "warn"]), 2)

    def test_args_gn_must_name_the_codecs(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.make_sdk(folder, True)
            args = Path(folder) / "args.gn"
            args.write_text('proprietary_codecs = true\nffmpeg_branding = "Chrome"\n')
            ok = cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL), None, args)
            self.assertFalse([check for check in ok if check.level == "fail"])
            args.write_text('proprietary_codecs = false\nffmpeg_branding = "Chromium"\n')
            bad = cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL), None, args)
            self.assertTrue([check for check in bad if check.level == "fail"])

    def test_a_wrong_version_header_fails(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.make_sdk(folder, True)
            (sdk / "include" / "cef_version.h").write_text('#define CEF_VERSION "157.0.1+gabc+chromium-157.0.1.1"\n')
            bad = cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL))
            self.assertTrue([check for check in bad if check.level == "fail"])


if __name__ == "__main__":
    unittest.main()

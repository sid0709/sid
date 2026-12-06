import hashlib
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import webdriver


class WebDriverTests(unittest.TestCase):
    def test_patch_can_differ_within_the_chromium_build(self):
        lock = webdriver.read_lock()
        self.assertEqual(webdriver.chrome_build(lock["chromium"]), "158.0.8127")
        self.assertNotEqual(webdriver.chrome_build("158.0.8128.107"), "158.0.8127")

    def test_installs_only_verified_archives(self):
        def fake_download(version, platform, archive):
            self.assertEqual(version, "158.0.8127.107")
            with ZipFile(archive, "w") as output:
                for name in ("chromedriver.exe", "LICENSE.chromedriver", "THIRD_PARTY_NOTICES.chromedriver"):
                    output.writestr(f"chromedriver-{platform}/{name}", "test file")
            return hashlib.sha256(archive.read_bytes()).hexdigest()

        with tempfile.TemporaryDirectory() as temporary, patch.object(webdriver, "download", fake_download):
            temporary = Path(temporary)
            expected = fake_download("158.0.8127.107", "win64", temporary / "sample.zip")
            target = temporary / "webdriver"
            lock = {"driver": "158.0.8127.107", "sha256": {"win64": "0" * 64}}
            with self.assertRaisesRegex(ValueError, "failed SHA-256"):
                webdriver.install(lock, "win64", target)
            self.assertFalse(target.exists())
            lock["sha256"]["win64"] = expected
            webdriver.install(lock, "win64", target)
            self.assertEqual((target / "chromedriver.exe").read_text(), "test file")

    def test_unpinned_platform_does_not_download(self):
        with self.assertRaisesRegex(ValueError, "no pinned SHA-256"), patch.object(webdriver, "download") as download:
            webdriver.install({"sha256": {}}, "mac-arm64", Path("webdriver"))
        download.assert_not_called()

"""macos/bundle.py: Tor goes into the app, a dropped download is tried again, and a release refuses to go without it."""
import os
import stat
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from support import add_path, load

add_path("packaging")
add_path("packaging/macos")
bundle = load("bundle_under_test", "packaging/macos/bundle.py")
release = load("release_for_bundle_tests", "packaging/release.py")

INSTALL = 'mkdir -p "$2/16.0.4/tor/pluggable_transports" "$2/16.0.4/docs"\necho 16.0.4\n'


def program(folder, body):
    """A stand-in for the sid executable: `sid --install-tor FOLDER` runs `body` with $2 = FOLDER."""
    path = Path(folder) / "sid"
    path.write_text("#!/bin/sh\n" + body)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)
    return path


class InstallTor(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp())
        self.app = self.folder / "SID.app"
        self.app.mkdir()
        sleeping = mock.patch.object(bundle.time, "sleep")
        self.sleeps = sleeping.start()
        self.addCleanup(sleeping.stop)
        environment = mock.patch.dict(os.environ, {}, clear=False)
        environment.start()
        self.addCleanup(environment.stop)
        os.environ.pop("SID_BUNDLE_TOR", None)
        os.environ.pop("SID_REQUIRE_TOR", None)

    def test_tor_goes_in_and_its_pluggable_transports_stay_out(self):
        self.assertTrue(bundle.install_tor(self.app, program(self.folder, INSTALL)))
        self.assertTrue((self.app / "Contents/Resources/tor/16.0.4").is_dir())
        self.assertFalse((self.app / "Contents/Resources/tor/16.0.4/tor/pluggable_transports").exists())
        self.sleeps.assert_not_called()

    def test_a_dropped_download_is_tried_again(self):
        counter = self.folder / "tries"
        body = f'echo x >> "{counter}"\nif [ "$(wc -l < "{counter}")" -lt 2 ]; then exit 1; fi\n' + INSTALL
        self.assertTrue(bundle.install_tor(self.app, program(self.folder, body)))
        self.assertEqual(2, len(counter.read_text().split()))
        self.assertEqual(1, self.sleeps.call_count)

    def test_without_tor_a_build_warns_and_goes_on(self):
        self.assertFalse(bundle.install_tor(self.app, program(self.folder, "exit 1\n")))
        self.assertEqual(bundle.TOR_ATTEMPTS - 1, self.sleeps.call_count)
        self.assertFalse((self.app / "Contents/Resources/tor").exists())

    def test_without_tor_a_release_stops(self):
        os.environ["SID_REQUIRE_TOR"] = "1"
        with self.assertRaises(SystemExit) as stop:
            bundle.install_tor(self.app, program(self.folder, "exit 1\n"))
        self.assertIn("SID_REQUIRE_TOR", str(stop.exception))

    def test_leaving_it_out_on_purpose_is_still_possible(self):
        os.environ["SID_BUNDLE_TOR"] = "0"
        self.assertFalse(bundle.install_tor(self.app, program(self.folder, INSTALL)))
        self.assertFalse((self.app / "Contents/Resources/tor").exists())


class TorInTheApp(unittest.TestCase):
    def app(self, mode=0o755, name="tor"):
        app = Path(tempfile.mkdtemp()) / "SID.app"
        folder = app / "Contents/Resources/tor/16.0.4/tor"
        folder.mkdir(parents=True)
        (folder / name).write_text("#!/bin/sh\n")
        (folder / name).chmod(mode)
        return app

    def test_the_executable_is_found(self):
        self.assertEqual("tor", release.tor_binary(self.app()).name)

    def test_a_file_that_cannot_run_is_not_tor(self):
        self.assertIsNone(release.tor_binary(self.app(mode=0o644)))

    def test_an_app_without_the_folder_has_no_tor(self):
        self.assertIsNone(release.tor_binary(Path(tempfile.mkdtemp()) / "SID.app"))


if __name__ == "__main__":
    unittest.main()

"""packaging/release_join.py: the Mac takes the Windows files that belong to its release, and signs one checksum list
for both."""
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from support import add_path
from windows_release_support import COMMIT, KEY, VERSION, digest, windows_folder

add_path("packaging")
import release_join  # noqa: E402
import sign_release  # noqa: E402

WINDOWS = ["SID-windows-x86_64-setup.exe", "SID-windows-x86_64.zip"]
MAC = ["SID-macos-arm64.dmg", "SID-macos-arm64.zip"]


class Sandbox(unittest.TestCase):
    def setUp(self):
        self.parent = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.parent, ignore_errors=True)
        quiet = mock.patch("release_join.say")
        quiet.start()
        self.addCleanup(quiet.stop)


class Take(Sandbox):
    def test_only_the_release_files_are_kept(self):
        folder = windows_folder(self.parent / "copied")
        (folder / "notes.txt").write_text("not a release file")
        keep = self.parent / "dist" / f"{VERSION}.windows"
        release_join.take(folder, keep, VERSION, COMMIT, KEY)
        self.assertEqual(["SHA256SUMS", *WINDOWS, "windows-release.json"], sorted(path.name for path in keep.iterdir()))
        self.assertFalse(keep.with_name(keep.name + ".partial").exists())

    def test_a_run_that_is_done_again_takes_the_kept_files(self):
        keep = self.parent / "dist" / f"{VERSION}.windows"
        release_join.take(windows_folder(self.parent / "copied"), keep, VERSION, COMMIT, KEY)
        release_join.take(keep, keep, VERSION, COMMIT, KEY)
        self.assertEqual(digest(keep / WINDOWS[0]), digest(self.parent / "copied" / VERSION / WINDOWS[0]))

    def test_files_of_another_commit_or_key_are_not_kept(self):
        folder = windows_folder(self.parent / "copied")
        keep = self.parent / "kept"
        for commit, key, words in (("f" * 40, KEY, "built from"), (COMMIT, "A" * 43 + "=", "another update key")):
            with self.assertRaises(release_join.ReleaseError) as stop:
                release_join.take(folder, keep, VERSION, commit, key)
            self.assertIn(words, str(stop.exception))
            self.assertFalse(keep.exists())


class Join(Sandbox):
    """With a real key and OpenSSL, as release-mac.sh uses it. Skipped where there is no OpenSSL 3."""

    def setUp(self):
        super().setUp()
        try:
            self.openssl = sign_release.find_openssl()
        except SystemExit as stop:
            raise unittest.SkipTest(str(stop))
        self.key = self.parent / "key.pem"
        subprocess.run([self.openssl, "genpkey", "-algorithm", "ed25519", "-out", str(self.key)],
                       check=True, capture_output=True)
        self.public = release_join.key_public_half(self.key)
        self.keep = windows_folder(self.parent / "kept", key=self.public)
        self.stage = self.parent / "stage"
        self.stage.mkdir()
        for name in MAC:
            (self.stage / name).write_bytes(name.encode())
        (self.stage / "SHA256SUMS").write_bytes("".join(f"{digest(self.stage / n)}  {n}\n" for n in MAC).encode())
        (self.stage / "SHA256SUMS.sig").write_bytes(b"the signature of the Mac's list alone")

    def join(self):
        with mock.patch("builtins.print"):
            release_join.join(self.keep, self.stage, self.key, self.public)

    def signed(self):
        with tempfile.TemporaryDirectory() as scratch:
            return sign_release.signature_is_good(self.openssl, self.public, self.stage / "SHA256SUMS",
                                                  self.stage / "SHA256SUMS.sig", scratch)

    def test_one_signed_list_names_the_mac_and_windows_files(self):
        mac_lines = (self.stage / "SHA256SUMS").read_text().splitlines()
        self.join()
        listed = (self.stage / "SHA256SUMS").read_bytes()
        self.assertNotIn(b"\r", listed)  # the server's shasum -c reads it
        lines = listed.decode().splitlines()
        self.assertEqual(MAC + WINDOWS, [line.split("  ")[1] for line in lines])
        self.assertEqual(mac_lines, lines[:2])
        for line in lines:
            listed_digest, name = line.split("  ")
            self.assertEqual(digest(self.stage / name), listed_digest, name)
        self.assertTrue(self.signed())
        self.assertEqual(64, (self.stage / "SHA256SUMS.sig").stat().st_size)

    def test_a_list_that_already_has_windows_files_is_left_alone(self):
        self.join()
        before = (self.stage / "SHA256SUMS").read_bytes()
        with self.assertRaises(release_join.ReleaseError):
            self.join()
        self.assertEqual(before, (self.stage / "SHA256SUMS").read_bytes())

    def test_a_kept_file_that_changed_is_not_signed(self):
        (self.keep / WINDOWS[0]).write_bytes(b"something else")
        with self.assertRaises(release_join.ReleaseError):
            self.join()
        self.assertEqual(b"the signature of the Mac's list alone", (self.stage / "SHA256SUMS.sig").read_bytes())

    def test_the_command_line_takes_and_joins_with_the_key_of_the_settings(self):
        env = {"SID_UPDATE_SIGNING_KEY_FILE": str(self.key)}
        keep = self.parent / "dist" / f"{VERSION}.windows"
        with mock.patch.dict("os.environ", env), mock.patch("release_join.release.settings_from_runner"), \
                mock.patch("builtins.print") as printed:
            self.assertEqual(0, release_join.main(["public-key"]))
            self.assertEqual(0, release_join.main(["take", str(self.keep), str(keep), "--version", VERSION,
                                                   "--commit", COMMIT]))
            self.assertEqual(1, release_join.main(["check", str(keep), "--version", "9.9.9", "--commit", COMMIT]))
            self.assertEqual(0, release_join.main(["join", str(keep), str(self.stage)]))
        self.assertTrue(self.signed())
        self.assertIn("9.9.9", str(printed.call_args_list))

    def test_without_the_key_nothing_is_done(self):
        with self.assertRaises(release_join.ReleaseError):
            release_join.key_public_half(self.parent / "no-key.pem")


if __name__ == "__main__":
    unittest.main()

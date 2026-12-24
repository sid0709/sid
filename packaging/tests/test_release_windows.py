"""packaging/release_windows.py and the Windows checks of release_files.py: what a Windows build needs, what it runs,
and what a folder of Windows files must hold before the Mac takes it."""
import io
import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from support import ROOT, add_path
from windows_release_support import COMMIT, KEY, VERSION, windows_folder

add_path("packaging")
import release_files  # noqa: E402
import release_windows  # noqa: E402

READY = {"SID_UPDATE_PUBLIC_KEY": KEY, "SID_SIGNIN_GOOGLE_CLIENT_ID": "id.apps",
         "SID_SIGNIN_GOOGLE_CLIENT_SECRET": "s3cret"}


class Folder(unittest.TestCase):
    def setUp(self):
        self.parent = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.parent, ignore_errors=True)

    def problems(self, folder, **expected):
        return release_files.windows_problems(folder, expected.pop("version", VERSION), **expected)

    def one_problem(self, folder, words, **expected):
        found = self.problems(folder, **expected)
        self.assertEqual(1, len(found), found)
        self.assertIn(words, found[0])

    def test_a_folder_that_a_build_left_is_taken(self):
        folder = windows_folder(self.parent)
        self.assertEqual([], self.problems(folder, commit=COMMIT, public_key=KEY))

    def test_a_folder_without_the_record_says_which_folder_to_give(self):
        folder = windows_folder(self.parent)
        (folder / "windows-release.json").unlink()
        self.one_problem(folder, "target/dist/<version>")

    def test_a_record_that_cannot_be_used_is_no_record(self):
        folder = windows_folder(self.parent)
        for broken in ("{", "[]", '{"version": "2.0.1"}',
                       json.dumps({"version": VERSION, "commit": COMMIT, "arch": "mips", "public_key": KEY})):
            (folder / "windows-release.json").write_text(broken)
            self.one_problem(folder, "no usable windows-release.json")

    def test_another_version_commit_or_key_is_named(self):
        folder = windows_folder(self.parent)
        found = self.problems(folder, version="2.0.2")
        self.assertIn("it is Sid 2.0.1, and this release is 2.0.2", found)
        self.one_problem(folder, "build the Windows files again", commit="f" * 40)
        self.one_problem(folder, "another update key", public_key="A" * 43 + "=")

    def test_a_file_that_is_missing_or_changed_is_named(self):
        folder = windows_folder(self.parent)
        (folder / "SID-windows-x86_64-setup.exe").write_bytes(b"another installer")
        found = "\n".join(release_files.windows_problems(folder, VERSION, COMMIT, KEY))
        self.assertIn("no line for SID-windows-x86_64-setup.exe with its digest", found)
        self.assertIn("SID-windows-x86_64-setup.exe cannot be read", found)
        (folder / "SID-windows-x86_64-setup.exe").unlink()
        self.one_problem(folder, "SID-windows-x86_64-setup.exe is missing")

    def test_a_zip_the_app_would_refuse_is_named(self):
        self.one_problem(windows_folder(self.parent / "a", marker="1.0.0\r\n"), "marked as another version")
        self.one_problem(windows_folder(self.parent / "b", dll=b"a build without a key"), "never install an update")
        self.one_problem(windows_folder(self.parent / "c", engine=b"CEF's own engine"), "not Sid's patched CEF")

    def test_a_zip_that_is_not_one_is_named(self):
        folder = windows_folder(self.parent)
        archive = folder / "SID-windows-x86_64.zip"
        archive.write_bytes(b"not a zip")
        found = self.problems(folder)
        self.assertTrue(any("cannot be read" in line for line in found), found)

    def test_bytes_are_found_across_the_edge_of_a_chunk(self):
        for start in range(0, 12):
            stream = io.BytesIO(b"x" * start + b"needle" + b"y" * 5)
            self.assertTrue(release_files.stream_holds(stream, b"needle", chunk=4), start)
        self.assertFalse(release_files.stream_holds(io.BytesIO(b"needl" + b"y" * 9), b"needle", chunk=4))
        self.assertTrue(release_files.stream_holds(io.BytesIO(b"abc"), b"c", chunk=1))


class Environment(unittest.TestCase):
    def test_the_key_must_be_the_44_characters_of_32_bytes(self):
        self.assertEqual(KEY, release_windows.public_key({"SID_UPDATE_PUBLIC_KEY": f"  {KEY} "}))
        for bad in ("", "abc", "!" * 44, "A" * 44):
            with self.assertRaises(release_windows.ReleaseError) as stop:
                release_windows.public_key({"SID_UPDATE_PUBLIC_KEY": bad})
            self.assertIn("public-key", str(stop.exception))

    def test_the_engine_is_sid_cef_dist_else_cef_path(self):
        self.assertEqual("a", release_windows.cef_dist({"SID_CEF_DIST": "a", "CEF_PATH": "b"}))
        self.assertEqual("b", release_windows.cef_dist({"CEF_PATH": " b "}))
        self.assertEqual("", release_windows.cef_dist({}))


class Checks(unittest.TestCase):
    """What stops a build: everything outside the environment is stubbed as fine."""

    def setUp(self):
        self.cef = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.cef, ignore_errors=True)
        self.tools = {"cargo": "cargo"}
        for target, value in (("platform.system", "Windows"), ("harness_pin.problems", []), ("version_problems", []),
                              ("notice_problems", []), ("checkout_problems", []), ("release.say", None),
                              ("say", None)):
            patcher = mock.patch(f"release_windows.{target}", return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)
        which = mock.patch("release_windows.shutil.which", side_effect=lambda name: self.tools.get(name))
        which.start()
        self.addCleanup(which.stop)

    def test_a_complete_setup_has_no_problem(self):
        self.assertEqual([], release_windows.problems(dict(READY, CEF_PATH=self.cef)))

    def test_each_thing_that_is_missing_is_named(self):
        self.tools = {}
        found = "\n".join(release_windows.problems({}))
        for words in ("SID_UPDATE_PUBLIC_KEY", "SID_CEF_DIST", "Google sign-in client", "cargo is not on PATH"):
            self.assertIn(words, found)

    def test_a_cef_folder_that_is_not_there_is_named(self):
        found = release_windows.problems(dict(READY, SID_CEF_DIST="/no/such/cef"))
        self.assertEqual(["SID_CEF_DIST is not a folder: /no/such/cef"], found)

    def test_another_system_is_refused(self):
        with mock.patch("release_windows.platform.system", return_value="Darwin"):
            found = release_windows.problems(dict(READY, CEF_PATH=self.cef))
        self.assertEqual(["this makes the Windows files of a release: run it on a Windows PC"], found)


class Checkout(unittest.TestCase):
    def answers(self, status="", head="1" * 40, origin="1" * 40, fetch=0):
        def run(command, **_):
            said = {"status": status, "fetch": ""}.get(command[1])
            if command[1] == "rev-parse":
                said = origin if command[2] == "origin/main" else head
            return subprocess.CompletedProcess(command, fetch if command[1] == "fetch" else 0, said)

        with mock.patch("release_windows.release.run", side_effect=run):
            return release_windows.checkout_problems()

    def test_a_clean_checkout_at_origin_main_is_fine(self):
        self.assertEqual([], self.answers())

    def test_changed_files_are_named(self):
        found = self.answers(status=" M Cargo.toml\n?? notes.txt\n")
        self.assertEqual(["these files differ from the commit: Cargo.toml, notes.txt"], found)

    def test_a_commit_that_is_not_origin_main_is_refused(self):
        self.assertIn("not at origin/main", self.answers(origin="2" * 40)[0])
        self.assertEqual(["git fetch origin main failed"], self.answers(fetch=1))


class Build(unittest.TestCase):
    """build() with the compiler stubbed: it leaves a small release folder behind."""

    def setUp(self):
        self.target = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.target, ignore_errors=True)
        self.dist = self.target / "dist" / VERSION
        self.commands, self.made = [], {}
        for target, value in (("check", None), ("say", None), ("workspace_version", VERSION),
                              ("release.dist_dir", self.dist), ("architecture", "x86_64")):
            patcher = mock.patch(f"release_windows.{target}", return_value=value)
            patcher.start()
            self.addCleanup(patcher.stop)
        for target, function in (("git", self.git), ("release.run", self.run_command)):
            patcher = mock.patch(f"release_windows.{target}", side_effect=function)
            patcher.start()
            self.addCleanup(patcher.stop)

    def git(self, *arguments):
        return "" if arguments[0] == "status" else COMMIT

    def run_command(self, command, env=None, **_):
        script = Path(str(command[1])).name
        self.commands.append((script, [str(part) for part in command[2:]], env))
        if script == "build_setup.py":
            staged = windows_folder(self.target / "staged", **self.made)
            (staged / "windows-release.json").unlink()
            shutil.copytree(staged, self.dist)

    def test_the_zip_then_the_installer_are_built_and_recorded(self):
        self.dist.mkdir(parents=True)
        (self.dist / "stale.zip").write_bytes(b"from an earlier build")
        release_windows.build(dict(READY, CEF_PATH="/cef"))
        self.assertEqual(["build.py", "build_setup.py"], [script for script, _, _ in self.commands])
        self.assertEqual(["--version", VERSION, "--output-dir", str(self.dist)], self.commands[1][1])
        env = self.commands[0][2]
        self.assertEqual((KEY, "/cef", "id.apps"),
                         (env["SID_UPDATE_PUBLIC_KEY"], env["SID_CEF_DIST"], env["SID_SIGNIN_GOOGLE_CLIENT_ID"]))
        self.assertFalse((self.dist / "stale.zip").exists())
        self.assertEqual({"version": VERSION, "commit": COMMIT, "arch": "x86_64", "public_key": KEY},
                         release_files.windows_record(self.dist))
        self.assertEqual([], release_files.windows_problems(self.dist, VERSION, COMMIT, KEY))

    def test_a_build_that_fails_its_checks_leaves_no_record(self):
        self.made = {"engine": b"CEF's own engine"}
        with self.assertRaises(release_windows.ReleaseError) as stop:
            release_windows.build(dict(READY, CEF_PATH="/cef"))
        self.assertIn("not Sid's patched CEF", str(stop.exception))
        self.assertFalse((self.dist / "windows-release.json").exists())


class Repository(unittest.TestCase):
    def test_the_scripts_say_how_they_are_run(self):
        for name in ("release_windows.py", "release_join.py"):
            said = subprocess.run([__import__("sys").executable, str(ROOT / "packaging" / name), "--help"],
                                  capture_output=True, text=True)
            self.assertEqual(0, said.returncode, said.stderr)


if __name__ == "__main__":
    unittest.main()

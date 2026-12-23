"""Tests for packaging/third_party.py and packaging/notices.py."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from support import ROOT, add_path, load

add_path("packaging")
third_party = load("sid_third_party", "packaging/third_party.py")
notices = load("sid_notices", "packaging/notices.py")


def package(name, version, license_name="MIT", source="registry+https://github.com/rust-lang/crates.io-index", directory="/nowhere", **more):
    data = {"id": f"{name} {version}", "name": name, "version": version, "license": license_name, "source": source,
            "manifest_path": f"{directory}/Cargo.toml", "authors": more.get("authors", []), "repository": more.get("repository")}
    return data


def metadata_for(packages, edges, members):
    """A cargo metadata document with `packages`, `edges` ({id: [(dep id, kind)]}) and the workspace `members`."""
    nodes = [{"id": package["id"], "deps": [{"pkg": dep, "dep_kinds": [{"kind": kind}]} for dep, kind in edges.get(package["id"], [])]}
             for package in packages]
    return {"packages": packages, "workspace_members": members, "resolve": {"nodes": nodes}}


class ShippedCratesTests(unittest.TestCase):
    def test_only_normal_dependencies_of_shipped_members_count(self):
        packages = [package("desktop", "0.1.0", source=None), package("sid-bench", "0.1.0", source=None),
                    package("serde", "1.0.0"), package("tempfile", "3.0.0"), package("cc", "1.0.0"), package("criterion", "0.5.0"),
                    package("deep", "1.0.0")]
        ids = {p["name"]: p["id"] for p in packages}
        edges = {ids["desktop"]: [(ids["serde"], None), (ids["tempfile"], "dev"), (ids["cc"], "build")],
                 ids["sid-bench"]: [(ids["criterion"], None)],
                 ids["serde"]: [(ids["deep"], None)]}
        names = [crate.name for crate in third_party.shipped_crates(metadata_for(packages, edges, [ids["desktop"], ids["sid-bench"]]))]
        self.assertEqual(names, ["deep", "serde"])

    def test_workspace_members_are_not_third_party(self):
        packages = [package("desktop", "0.1.0", source=None), package("browser-core", "0.1.0", source=None)]
        ids = {p["name"]: p["id"] for p in packages}
        edges = {ids["desktop"]: [(ids["browser-core"], None)]}
        self.assertEqual(third_party.shipped_crates(metadata_for(packages, edges, list(ids.values()))), [])

    def test_a_path_dependency_outside_the_workspace_is_listed(self):
        packages = [package("desktop", "0.1.0", source=None), package("block", "0.1.6", source=None, directory="/repo/third_party/block")]
        ids = {p["name"]: p["id"] for p in packages}
        edges = {ids["desktop"]: [(ids["block"], None)]}
        crates = third_party.shipped_crates(metadata_for(packages, edges, [ids["desktop"]]))
        self.assertEqual([crate.name for crate in crates], ["block"])


class LicenseTextTests(unittest.TestCase):
    def crate_in(self, folder, name, files, license_name="MIT"):
        directory = Path(folder) / name
        directory.mkdir()
        for file_name, text in files.items():
            (directory / file_name).write_text(text)
        return third_party.Crate(package(name, "1.0.0", license_name, directory=str(directory)))

    def test_license_files_are_found_by_name(self):
        with tempfile.TemporaryDirectory() as folder:
            crate = self.crate_in(folder, "a", {"LICENSE-MIT": "mit text", "LICENSE-APACHE": "apache text", "README.md": "readme",
                                                  "COPYING": "copying", "notice.txt": "notice", "licenses.rs": "code"})
            names = [name for name, _ in crate.license_texts()]
            self.assertEqual(names, ["COPYING", "LICENSE-APACHE", "LICENSE-MIT", "notice.txt"])

    def test_identical_texts_are_given_once_with_all_their_users(self):
        with tempfile.TemporaryDirectory() as folder:
            one = self.crate_in(folder, "one", {"LICENSE": "Copyright (c) A\r\n\r\nThe text   \r\n"})
            two = self.crate_in(folder, "two", {"LICENSE-MIT": "Copyright (c) A\n\nThe text\n"})
            three = self.crate_in(folder, "three", {"LICENSE": "Copyright (c) B\n\nThe text\n"})
            groups = third_party.group_texts([one, two, three])
            self.assertEqual(len(groups), 2)
            first = next(iter(groups.values()))
            self.assertEqual(sorted(first["users"]), ["one 1.0.0", "two 1.0.0"])

    def test_a_fence_is_longer_than_any_backtick_run_in_the_text(self):
        self.assertTrue(third_party.fence("plain").startswith("```text"))
        fenced = third_party.fence("has ```` four")
        self.assertTrue(fenced.startswith("`````text"))


class RenderTests(unittest.TestCase):
    def test_the_document_has_the_parts_and_is_the_same_each_time(self):
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder) / "adblock"
            directory.mkdir()
            (directory / "LICENSE").write_text("Mozilla Public License text")
            crates = [third_party.Crate(package("adblock", "0.13.6", "MPL-2.0", directory=str(directory))),
                      third_party.Crate(package("nolicense", "0.1.0", "MIT", authors=["Someone <someone@example.com>"]))]
            text = third_party.render(crates, "158.0.7", "abc123")
            self.assertEqual(text, third_party.render(crates, "158.0.7", "abc123"))
            for needle in ("# Third-party notices", "CEF 158.0.7", "FFmpeg", "## Fonts", "Figtree", "SIL OPEN FONT LICENSE Version 1.1",
                           "| adblock | 0.13.6 | MPL-2.0 |", "Crates whose licence asks for more",
                           "Crates that ship no licence file", "by Someone)", "Mozilla Public License text", "cargo-lock-sha256: abc123"):
                self.assertIn(needle, text)
            self.assertNotIn("someone@example.com", text)

    def test_the_stamp_is_the_same_for_a_crlf_checkout(self):
        with tempfile.TemporaryDirectory() as folder:
            lock = Path(folder) / "Cargo.lock"
            lock.write_bytes(b"a = 1\nb = 2\n")
            digest = third_party.lock_digest(Path(folder))
            lock.write_bytes(b"a = 1\r\nb = 2\r\n")
            self.assertEqual(third_party.lock_digest(Path(folder)), digest)

    def test_the_stamp_tells_whether_the_file_matches_cargo_lock(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "Cargo.lock").write_text("lock v1")
            output = root / "THIRD_PARTY.md"
            self.assertFalse(third_party.is_current(root, output))
            output.write_text(third_party.render([], "1.0.0", third_party.lock_digest(root)))
            self.assertTrue(third_party.is_current(root, output))
            (root / "Cargo.lock").write_text("lock v2")
            self.assertFalse(third_party.is_current(root, output))


class RealFileTests(unittest.TestCase):
    def test_the_file_in_the_repository_is_a_complete_notice(self):
        path = ROOT / "THIRD_PARTY.md"
        self.assertTrue(path.is_file(), "run python3 packaging/third_party.py")
        text = path.read_text()
        for needle in ("# Third-party notices", "Chromium Embedded Framework", "FFmpeg", "| tokio |", "MIT License"):
            self.assertIn(needle, text)
        self.assertIsNotNone(third_party.current_stamp(text))

    def test_the_root_license_points_at_it(self):
        self.assertIn("THIRD_PARTY.md", (ROOT / "LICENSE").read_text())


class NoticesTests(unittest.TestCase):
    def setUp(self):
        # Cargo.lock changes all the time in a shared tree; what these tests look at does not depend on it.
        self.patch = mock.patch.object(notices, "ensure_third_party", return_value=ROOT / "THIRD_PARTY.md")
        self.patch.start()
        self.addCleanup(self.patch.stop)

    def make_sdk(self, folder, record=None):
        root = Path(folder) / "158.0.7-codecs"
        sdk = root / "cef_macos_aarch64"
        sdk.mkdir(parents=True)
        (sdk / "CREDITS.html").write_text("<html>credits</html>")
        if record:
            (root / "sid-build.json").write_text(json.dumps(record))
        return sdk

    def test_a_stock_sdk_gets_the_licences_and_no_codec_note(self):
        with tempfile.TemporaryDirectory() as folder:
            names = [name for name, _ in notices.notice_files(self.make_sdk(folder), "bundle", generate=False)]
            self.assertEqual(sorted(names), ["CEF/CREDITS.html", "CEF/LICENSE.txt", "LICENSE.txt", "THIRD_PARTY.md"])

    def test_flat_names_are_the_ones_the_archives_always_had(self):
        with tempfile.TemporaryDirectory() as folder:
            names = [name for name, _ in notices.notice_files(self.make_sdk(folder), "flat", generate=False)]
            self.assertIn("CEF-CREDITS.html", names)
            self.assertIn("CEF-LICENSE.txt", names)

    def test_a_codec_build_says_what_it_contains(self):
        record = {"cef_version": "158.0.7+g8900448+chromium-158.0.8127.108", "chromium": "158.0.8127.108", "profile": "official",
                  "codecs": {"h264": True, "aac": True}, "archive": "a.tar.bz2", "sha1": "f" * 40, "built": "2026-12-09"}
        with tempfile.TemporaryDirectory() as folder:
            files = dict(notices.notice_files(self.make_sdk(folder, record), "bundle", generate=False))
            note = files["CEF/CODECS.txt"].decode()
            for needle in ("H.264, AAC", "Widevine (DRM) is not part of this build", "answers for", "158.0.8127.108"):
                self.assertIn(needle, note)

    def test_a_build_with_sids_engine_changes_names_them(self):
        record = {"cef_version": "158.0.7+g1+chromium-158.0.1.1", "codecs": {"h264": True, "aac": True},
                  "engine": {"revision": "7", "patches": ["sid_chromium_a", "sid_cef_b"], "files": 3}}
        with tempfile.TemporaryDirectory() as folder:
            files = dict(notices.notice_files(self.make_sdk(folder, record), "bundle", generate=False))
        self.assertIn("revision 7 (2 patches, 3 files)", files["CEF/CODECS.txt"].decode())
        plain = dict(notices.notice_files(self.make_sdk(tempfile.mkdtemp(), {"codecs": {"h264": True}}), "bundle", generate=False))
        self.assertNotIn("Engine", plain["CEF/CODECS.txt"].decode())

    def test_the_written_files_land_where_asked(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.make_sdk(folder)
            target = Path(folder) / "out"
            names = notices.write_notices(target, sdk, "bundle", generate=False)
            for name in names:
                self.assertTrue((target / name).is_file(), name)


if __name__ == "__main__":
    unittest.main()

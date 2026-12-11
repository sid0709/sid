"""packaging/release.py: the settings, the version agreement, the checks of a signed app and the release notes."""
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from support import ROOT, add_path, load

add_path("packaging")
release = load("release_under_test", "packaging/release.py")

IDENTITY = "Developer ID Application: Name Surname (ABCDE12345)"
GOOD = """Authority=Developer ID Application: Name Surname (ABCDE12345)
Authority=Developer ID Certification Authority
CodeDirectory v=20500 size=1 flags=0x10000(runtime) hashes=1+3 location=embedded
TeamIdentifier=ABCDE12345
"""


def tree(cargo="1.2.3", android="1.2.3", ios="1.2.3"):
    """A folder with the three files that carry the version, for version_problems."""
    folder = Path(tempfile.mkdtemp())
    (folder / "apps/android/app").mkdir(parents=True)
    (folder / "apps/ios").mkdir(parents=True)
    (folder / "Cargo.toml").write_text(f'[workspace.package]\nversion = "{cargo}"\n')
    (folder / "apps/android/app/build.gradle.kts").write_text(
        f'val sidVersionName: String = providers.gradleProperty("sidVersionName").orElse("{android}").get()\n')
    (folder / "apps/ios/Common.xcconfig").write_text(f"MARKETING_VERSION = {ios}\nCURRENT_PROJECT_VERSION = 9\n")
    return folder


class Settings(unittest.TestCase):
    def test_what_is_missing_is_named(self):
        with self.assertRaises(release.ReleaseError) as stop:
            release.config_from_env({"SID_SIGN_IDENTITY": IDENTITY})
        self.assertIn("SID_NOTARY_PROFILE", str(stop.exception))
        self.assertIn("SID_CEF_DIST", str(stop.exception))
        self.assertNotIn("SID_SIGN_IDENTITY", str(stop.exception))

    def test_the_team_is_read_from_the_identity(self):
        config = release.config_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x"})
        self.assertEqual("ABCDE12345", config.team_id)
        self.assertEqual(release.DEFAULT_REPO, config.repo)
        self.assertEqual("", config.server_url)

    def test_a_named_repository_and_server_are_taken(self):
        env = {"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "https://x/cef",
               "SID_RELEASES_REPO": "a/b", "SID_SERVER_URL": " https://s "}
        config = release.config_from_env(env)
        self.assertEqual(("a/b", "https://s", "https://x/cef"), (config.repo, config.server_url, config.cef_dist))


class Github(unittest.TestCase):
    def config(self, **more):
        env = {"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x", **more}
        return release.config_from_env(env)

    def calls(self, config):
        """The (command, env) that gh() hands to run()."""
        seen = []
        with mock.patch.object(release, "run", lambda command, **keywords: seen.append((command, keywords.get("env")))):
            release.gh(config, "release", "view", "v1")
        return seen

    def test_without_a_token_gh_uses_the_account_the_mac_is_signed_in_to(self):
        self.assertEqual([(["gh", "release", "view", "v1"], None)], self.calls(self.config()))

    def test_a_token_is_given_to_gh_and_not_printed_in_the_command(self):
        (command, env), = self.calls(self.config(SID_RELEASES_TOKEN=" github_pat_example "))
        self.assertEqual(["gh", "release", "view", "v1"], command)
        self.assertEqual("github_pat_example", env["GH_TOKEN"])


class Versions(unittest.TestCase):
    def test_files_that_agree_have_no_problem(self):
        self.assertEqual([], release.version_problems(tree(), "v1.2.3"))

    def test_each_disagreement_is_named(self):
        problems = release.version_problems(tree(android="1.2.2", ios="1.2.4"), "v1.2.5")
        self.assertEqual(3, len(problems))
        self.assertIn("build.gradle.kts says 1.2.2", problems[0])
        self.assertIn("Common.xcconfig says 1.2.4", problems[1])
        self.assertIn("tag is v1.2.5", problems[2])

    def test_without_a_tag_only_the_files_are_compared(self):
        self.assertEqual([], release.version_problems(tree(), None))

    def test_this_repository_agrees_with_itself(self):
        self.assertEqual([], release.version_problems(ROOT))


class SignedApp(unittest.TestCase):
    def test_a_developer_id_build_with_the_runtime_is_fine(self):
        self.assertEqual([], release.signature_problems(GOOD, "ABCDE12345"))

    def test_an_ad_hoc_build_is_refused(self):
        problems = release.signature_problems("Signature=adhoc\nflags=0x2(adhoc)\nTeamIdentifier=not set\n", "ABCDE12345")
        self.assertEqual(3, len(problems))

    def test_another_team_is_refused(self):
        problems = release.signature_problems(GOOD.replace("ABCDE12345\n", "ZZZZZ99999\n"), "ABCDE12345")
        self.assertEqual(["the team is not ABCDE12345"], problems)

    def test_no_hardened_runtime_is_refused(self):
        problems = release.signature_problems(GOOD.replace("(runtime)", ""), "")
        self.assertEqual(["the hardened runtime is off (notarization needs it)"], problems)


class Notices(unittest.TestCase):
    def folder(self, lock, notices):
        """A folder with a Cargo.lock and, when `notices` is not None, a THIRD_PARTY.md stamped from `notices`'s lock."""
        folder = Path(tempfile.mkdtemp())
        (folder / "Cargo.lock").write_text(lock)
        if notices is not None:
            digest = release.third_party.lock_digest(folder) if notices == lock else "0" * 64
            (folder / "THIRD_PARTY.md").write_text(f"# Third-party notices\n\n<!-- cargo-lock-sha256: {digest} -->\n")
        return folder

    def test_notices_made_from_this_lock_are_current(self):
        self.assertEqual([], release.notice_problems(self.folder("a", "a")))

    def test_notices_made_from_an_older_lock_are_not(self):
        problems = release.notice_problems(self.folder("a", "b"))
        self.assertEqual(1, len(problems))
        self.assertIn("packaging/third_party.py", problems[0])

    def test_missing_notices_are_not_current(self):
        self.assertEqual(1, len(release.notice_problems(self.folder("a", None))))


class Checksums(unittest.TestCase):
    def test_lines_become_a_table(self):
        text = f"{'a' * 64}  SID-macos-arm64.dmg\n{'b' * 64}  SID-macos-arm64.zip\n\n"
        self.assertEqual({"SID-macos-arm64.dmg": "a" * 64, "SID-macos-arm64.zip": "b" * 64}, release.parse_checksums(text))

    def test_the_release_files_are_the_four_the_app_needs(self):
        self.assertEqual({"SID-macos-arm64.dmg", "SID-macos-arm64.zip", "SHA256SUMS", "SHA256SUMS.sig"}, set(release.RELEASE_FILES))


class Notes(unittest.TestCase):
    def test_the_version_label_is_cut_off_each_change(self):
        notes = release.release_notes("1.2.3", ["feat: a thing (1.2.3)", "fix: another (1.2.2)", "docs: no label"])
        self.assertIn("- feat: a thing\n", notes)
        self.assertIn("- fix: another\n", notes)
        self.assertIn("- docs: no label\n", notes)
        self.assertTrue(notes.startswith("## Sid 1.2.3\n"))

    def test_a_long_history_is_cut_and_says_so(self):
        notes = release.release_notes("1.0.0", [f"fix: change {number}" for number in range(release.MAX_CHANGES + 5)])
        self.assertIn("… and 5 earlier changes", notes)
        self.assertNotIn(f"change {release.MAX_CHANGES + 4}\n", notes)

    def test_the_install_text_does_not_tell_people_to_open_an_unsigned_app(self):
        notes = release.release_notes("1.0.0", [])
        self.assertIn("notarized", notes)
        self.assertNotIn("Open Anyway", notes)
        self.assertNotIn("xattr", notes)


if __name__ == "__main__":
    unittest.main()

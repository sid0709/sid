"""packaging/release.py: the settings, the version agreement, the checks of a signed app and the release notes."""
import json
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


class RunnerSettings(unittest.TestCase):
    def test_missing_sid_settings_come_from_the_runner_file_and_the_environment_wins(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / ".env"
            path.write_text("SID_SIGN_IDENTITY=" + IDENTITY + "\nSID_NOTARY_PROFILE=from-file\nSID_EMPTY=\n"
                            "ASC_KEY_ID=not-ours\n# SID_CEF_DIST=/commented\n")
            env = {"SID_NOTARY_PROFILE": "from-shell"}
            filled = release.settings_from_runner(env, path, Path(folder) / "no-client.json")
            self.assertEqual(filled, ["SID_SIGN_IDENTITY"])
            self.assertEqual(env, {"SID_NOTARY_PROFILE": "from-shell", "SID_SIGN_IDENTITY": IDENTITY})

    def test_no_runner_file_fills_nothing(self):
        env = {}
        self.assertEqual(release.settings_from_runner(env, Path("/nonexistent/.env"), Path("/nonexistent/c.json")), [])
        self.assertEqual(env, {})

    def test_googles_sign_in_client_comes_from_its_json_as_build_py_takes_it(self):
        with tempfile.TemporaryDirectory() as folder:
            client = Path(folder) / "client_secret_desktop.json"
            client.write_text(json.dumps({"installed": {"client_id": "id.apps", "client_secret": "s3cret"}}))
            env = {}
            filled = release.settings_from_runner(env, Path(folder) / "none.env", client)
        self.assertEqual(filled, ["SID_SIGNIN_GOOGLE_CLIENT_ID", "SID_SIGNIN_GOOGLE_CLIENT_SECRET"])
        self.assertEqual(("id.apps", "s3cret"), (env["SID_SIGNIN_GOOGLE_CLIENT_ID"], env["SID_SIGNIN_GOOGLE_CLIENT_SECRET"]))


class GoogleClient(unittest.TestCase):
    """Google's apps need no client of Sid's any more: an old setting is not handed to the compiler."""

    def test_an_old_desktop_client_is_not_handed_on(self):
        env = {"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x",
               "SID_GOOGLE_CLIENT_ID": "id.apps", "SID_GOOGLE_CLIENT_SECRET": "s3cret-value"}
        config = release.config_from_env(env)
        with mock.patch.dict(release.os.environ, {"SID_GOOGLE_CLIENT_ID": "from-shell"}, clear=True):
            built = release.build_env(config, "PUBLIC")
        self.assertNotIn("SID_GOOGLE_CLIENT_ID", built)
        self.assertNotIn("SID_GOOGLE_CLIENT_SECRET", built)
        self.assertNotIn("s3cret-value", repr(config))


class SignInClient(unittest.TestCase):
    """The Google client of Sid account sign-in (services/google/identity.rs) travels like the Gmail one, on its own."""

    def build_env(self, shell=None, **settings):
        env = {"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x", **settings}
        config = release.config_from_env(env)
        with mock.patch.dict(release.os.environ, shell or {}, clear=True):
            return config, release.build_env(config, "PUBLIC")

    def test_the_sign_in_client_reaches_the_compiler_apart_from_the_gmail_one(self):
        config, env = self.build_env(SID_SIGNIN_GOOGLE_CLIENT_ID=" signin.apps ", SID_SIGNIN_GOOGLE_CLIENT_SECRET=" other-secret ")
        self.assertEqual(("signin.apps", "other-secret"), (env["SID_SIGNIN_GOOGLE_CLIENT_ID"], env["SID_SIGNIN_GOOGLE_CLIENT_SECRET"]))
        self.assertNotIn("SID_GOOGLE_CLIENT_ID", env)
        self.assertNotIn("other-secret", repr(config))

    def test_half_a_sign_in_client_is_left_out_and_reported(self):
        config, env = self.build_env({"SID_SIGNIN_GOOGLE_CLIENT_SECRET": "from-shell"}, SID_SIGNIN_GOOGLE_CLIENT_ID="signin.apps")
        self.assertNotIn("SID_SIGNIN_GOOGLE_CLIENT_ID", env)
        self.assertNotIn("SID_SIGNIN_GOOGLE_CLIENT_SECRET", env)
        with mock.patch.object(release, "say"):
            problems = release.client_problems(config)
        self.assertEqual(["set both SID_SIGNIN_GOOGLE_CLIENT_ID and SID_SIGNIN_GOOGLE_CLIENT_SECRET, or neither"], problems)
        _, whole = self.build_env(SID_SIGNIN_GOOGLE_CLIENT_ID="a", SID_SIGNIN_GOOGLE_CLIENT_SECRET="b")
        with mock.patch.object(release, "say") as said:
            self.assertEqual([], release.client_problems(release.config_from_env(
                {"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x",
                 "SID_SIGNIN_GOOGLE_CLIENT_ID": "a", "SID_SIGNIN_GOOGLE_CLIENT_SECRET": "b"})))
        self.assertIn("Google sign-in client: built in", [call.args[0] for call in said.call_args_list])
        self.assertEqual("a", whole["SID_SIGNIN_GOOGLE_CLIENT_ID"])

    def test_a_release_without_the_google_client_stops(self):
        config, _ = self.build_env()
        with mock.patch.object(release, "say"):
            problems = release.client_problems(config)
        self.assertEqual(1, len(problems))
        self.assertIn("no Google sign-in client", problems[0])


class CrashReports(unittest.TestCase):
    """Where crash reports go and their key reach the compiler both or not at all, and a value the app would refuse
    stops the release (docs/crash-reports.md)."""

    URL = "https://helpmesid.com/crash/submit"
    KEY = "abcdefghijklmnop0123456789_.~-AB"

    def config(self, **settings):
        return release.config_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x",
                                        **settings})

    def problems(self, **settings):
        with mock.patch.object(release, "say") as said:
            problems = release.crash_problems(self.config(**settings))
        return problems, [call.args[0] for call in said.call_args_list]

    def built_with(self, **settings):
        with mock.patch.dict(release.os.environ, {"SID_CRASH_URL": "from-the-shell"}, clear=True):
            return release.build_env(self.config(**settings), "PUBLIC")

    def test_both_are_built_in_and_neither_keeps_reports_on_the_mac(self):
        problems, said = self.problems(SID_CRASH_URL=f" {self.URL} ", SID_CRASH_KEY=self.KEY)
        self.assertEqual([], problems)
        self.assertIn("Crash reports: built in, sent when the person agrees", said)
        env = self.built_with(SID_CRASH_URL=self.URL, SID_CRASH_KEY=self.KEY)
        self.assertEqual((self.URL, self.KEY), (env["SID_CRASH_URL"], env["SID_CRASH_KEY"]))
        problems, said = self.problems()
        self.assertEqual([], problems)
        self.assertTrue(said[0].startswith("Crash reports: not set"))
        self.assertNotIn("SID_CRASH_URL", self.built_with(), "the shell's half is not built in")

    def test_half_a_pair_or_a_value_the_app_refuses_stops_the_release(self):
        self.assertEqual(["set both SID_CRASH_URL and SID_CRASH_KEY, or neither"],
                         self.problems(SID_CRASH_URL=self.URL)[0])
        for url in ("http://helpmesid.com/crash/submit", "https://helpmesid.com/crash/submit?key=x",
                    "https://helpmesid.com/crash", "https://user@helpmesid.com/submit"):
            self.assertIn("SID_CRASH_URL must be an https address that ends in /submit, with no query",
                          self.problems(SID_CRASH_URL=url, SID_CRASH_KEY=self.KEY)[0], url)
        for key in ("short", "has a space in it, so no", "x" * 129):
            self.assertIn("SID_CRASH_KEY must be 16 to 128 of the letters, digits and _ . ~ -",
                          self.problems(SID_CRASH_URL=self.URL, SID_CRASH_KEY=key)[0], key)


class MicrosoftSignInClient(unittest.TestCase):
    """Sid's Microsoft app registration (services/microsoft.rs) is one public id: it reaches the compiler or nothing does."""

    def build_env(self, shell=None, **settings):
        env = {"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x", **settings}
        config = release.config_from_env(env)
        with mock.patch.dict(release.os.environ, shell or {}, clear=True):
            return config, release.build_env(config, "PUBLIC")

    def test_the_microsoft_client_reaches_the_compiler_trimmed(self):
        config, env = self.build_env(SID_SIGNIN_MICROSOFT_CLIENT_ID=" 11111111-2222-3333-4444-555555555555 ")
        self.assertEqual("11111111-2222-3333-4444-555555555555", env["SID_SIGNIN_MICROSOFT_CLIENT_ID"])
        self.assertNotIn("SID_SIGNIN_GOOGLE_CLIENT_ID", env)
        with mock.patch.object(release, "say") as said:
            problems = release.client_problems(config)
        self.assertFalse([problem for problem in problems if "Microsoft" in problem])
        self.assertIn("Microsoft sign-in client: built in", [call.args[0] for call in said.call_args_list])

    def test_without_it_the_shells_value_is_not_built_in(self):
        _, env = self.build_env({"SID_SIGNIN_MICROSOFT_CLIENT_ID": "from-shell"})
        self.assertNotIn("SID_SIGNIN_MICROSOFT_CLIENT_ID", env)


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


class AfterPublish(unittest.TestCase):
    """What release.py says about a release it has just published, with a stand-in for the network."""
    REPO = "owner/releases"
    TAG = "v9.9.9"

    def setUp(self):
        self.dist = Path(tempfile.mkdtemp())
        for name in release.RELEASE_FILES:
            (self.dist / name).write_bytes(f"content of {name}".encode())
        self.config = release.config_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x",
                                                "SID_RELEASES_REPO": self.REPO})
        self.latest = {"tag_name": self.TAG, "assets": [{"name": name, "size": (self.dist / name).stat().st_size}
                                                         for name in release.RELEASE_FILES]}
        self.downloads = {name: (self.dist / name).read_bytes() for name in ("SHA256SUMS", "SHA256SUMS.sig")}
        self.range_total = (self.dist / release.DMG).stat().st_size
        self.signature_good = True
        for target, value in (("find_openssl", "openssl"), ("public_key_b64", "PUBLIC")):
            patch = mock.patch.object(release.sign_release, target, lambda *a, _v=value: _v)
            patch.start()
            self.addCleanup(patch.stop)
        patch = mock.patch.object(release.sign_release, "signature_is_good", lambda *a: self.signature_good)
        patch.start()
        self.addCleanup(patch.stop)

    def fetch(self, url, headers=None, limit=None):
        if url == f"{release.API}/repos/{self.REPO}/releases/latest":
            return 200, {}, json.dumps(self.latest).encode()
        for name, body in self.downloads.items():
            if url == f"{release.SITE}/{self.REPO}/releases/download/{self.TAG}/{name}":
                return 200, {}, body
        if url == f"{release.SITE}/{self.REPO}/releases/latest/download/{release.DMG}" and headers == {"Range": "bytes=0-0"}:
            return 206, {"Content-Range": f"bytes 0-0/{self.range_total}"}, b"x"
        raise AssertionError(f"unexpected request: {url} {headers}")

    def run_it(self, fetch=None):
        release.after_publish(self.config, self.TAG, self.dist, fetch=fetch or self.fetch, sleep=lambda seconds: None)

    def problems_of(self, **change):
        for key, value in change.items():
            setattr(self, key, value)
        with self.assertRaises(release.ReleaseError) as stop:
            self.run_it()
        return str(stop.exception)

    def test_a_release_that_looks_right_passes(self):
        self.run_it()

    def test_another_latest_release_is_reported(self):
        self.assertIn("latest release is v9.9.8, not v9.9.9", self.problems_of(latest={**self.latest, "tag_name": "v9.9.8"}))

    def test_a_file_of_another_size_is_reported(self):
        wrong = [dict(asset, size=1) if asset["name"] == release.ZIP else asset for asset in self.latest["assets"]]
        self.assertIn(f"{release.ZIP} is missing or has another size", self.problems_of(latest={**self.latest, "assets": wrong}))

    def test_a_missing_file_is_reported(self):
        short = [asset for asset in self.latest["assets"] if asset["name"] != "SHA256SUMS.sig"]
        self.assertIn("SHA256SUMS.sig is missing", self.problems_of(latest={**self.latest, "assets": short}))

    def test_checksums_that_are_not_the_built_ones_are_reported(self):
        self.assertIn("SHA256SUMS on GitHub is not the one that was built",
                      self.problems_of(downloads={**self.downloads, "SHA256SUMS": b"other"}))

    def test_a_signature_that_does_not_verify_is_reported(self):
        self.assertIn("the signature on GitHub does not verify", self.problems_of(signature_good=False))

    def test_a_download_button_that_leads_elsewhere_is_reported(self):
        self.assertIn("Download button", self.problems_of(range_total=1))

    def test_a_site_that_cannot_be_reached_is_reported_and_the_way_back_is_given(self):
        def down(url, headers=None, limit=None):
            raise release.urllib.error.URLError("no network")
        with self.assertRaises(release.ReleaseError) as stop:
            self.run_it(fetch=down)
        self.assertIn("could not be looked at as a visitor", str(stop.exception))
        self.assertIn("gh release delete v9.9.9 --repo owner/releases --cleanup-tag", str(stop.exception))

    def test_a_new_release_is_waited_for_before_it_is_called_the_latest(self):
        answers = [{**self.latest, "tag_name": "v9.9.8"}, self.latest]
        seen = []

        def slow(url, headers=None, limit=None):
            if url.endswith("/releases/latest"):
                seen.append(url)
                return 200, {}, json.dumps(answers[min(len(seen), 2) - 1]).encode()
            return self.fetch(url, headers, limit)
        self.run_it(fetch=slow)
        self.assertEqual(2, len(seen))

    def test_a_server_that_ignores_the_range_is_understood_from_its_content_length(self):
        size = self.range_total
        normal = self.fetch

        def whole(url, headers=None, limit=None):
            if headers == {"Range": "bytes=0-0"}:
                return 200, {"Content-Length": str(size)}, b"x"
            return normal(url, headers, limit)
        self.run_it(fetch=whole)

    def test_the_content_range_total_is_read(self):
        self.assertEqual(373815248, release.total_of("bytes 0-0/373815248"))
        self.assertIsNone(release.total_of("bytes 0-0/*"))
        self.assertIsNone(release.total_of(None))


class ReleaseFolder(unittest.TestCase):
    def test_finders_leftover_does_not_count(self):
        folder = Path(tempfile.mkdtemp())
        for name in (*release.RELEASE_FILES, ".DS_Store"):
            (folder / name).write_text("x")
        self.assertEqual(sorted(release.RELEASE_FILES), release.folder_names(folder))

    def test_a_folder_that_is_not_there_is_empty(self):
        self.assertEqual([], release.folder_names(Path(tempfile.mkdtemp()) / "nothing"))

    def test_a_tag_that_does_not_name_what_was_built_is_refused(self):
        config = release.config_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "p", "SID_CEF_DIST": "/x"})
        with self.assertRaises(release.ReleaseError) as stop:
            release.publish(config, yes=True, tag="v0.0.1", verified=True)
        self.assertIn("a release is named for what it holds", str(stop.exception))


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

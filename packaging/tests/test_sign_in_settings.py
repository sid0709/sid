"""Tests for packaging/sign_in_settings.py: what a local bundle's sign-in is compiled with, and that no value is told."""
import json
import tempfile
import unittest
from pathlib import Path

from support import load

settings = load("sid_sign_in_settings", "packaging/sign_in_settings.py")

SERVER = "https://accounts.example.org"
CLIENT = {"installed": {"client_id": "123-abc.apps.googleusercontent.com", "client_secret": "GOCSPX-not-real"}}


class FillTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        self.runner = self.root / "runner.env"
        self.client = self.root / "client_secret_desktop.json"
        self.repo = self.root / "repo.env"

    def tearDown(self):
        self.folder.cleanup()

    def fill(self, environ):
        return settings.fill(environ, runner_env=self.runner, client_json=self.client, repo_env=self.repo)

    def test_the_checkouts_env_file_comes_before_the_runners(self):
        self.repo.write_text("| a note | that is no setting |\nSID_SERVER_URL=https://checkout.example\n")
        self.runner.write_text(f"SID_SERVER_URL={SERVER}\n")
        added, notes = self.fill({})
        self.assertEqual(added, {settings.SERVER: "https://checkout.example"})
        self.assertIn(str(self.repo), "\n".join(notes))

    def test_the_runners_server_and_googles_desktop_client_fill_an_empty_environment(self):
        self.runner.write_text(f"# release runner\nSID_UPDATE_SIGNING_KEY_FILE=/x\nexport SID_SERVER_URL=\"{SERVER}\"\n")
        self.client.write_text(json.dumps(CLIENT))
        added, notes = self.fill({})
        self.assertEqual(added, {
            settings.SERVER: SERVER,
            settings.GOOGLE_ID: CLIENT["installed"]["client_id"],
            settings.GOOGLE_SECRET: CLIENT["installed"]["client_secret"],
        })
        told = "\n".join(notes)
        self.assertIn(str(self.client), told)
        for value in added.values():
            self.assertNotIn(value, told, "a value was printed")
        self.assertNotIn("warning", told)

    def test_what_the_environment_sets_wins(self):
        self.runner.write_text(f"SID_SERVER_URL={SERVER}\n")
        self.client.write_text(json.dumps(CLIENT))
        mine = {settings.SERVER: "https://mine.example", settings.GOOGLE_ID: "id", settings.GOOGLE_SECRET: "secret"}
        added, notes = self.fill(mine)
        self.assertEqual(added, {})
        self.assertEqual(notes, [])

    def test_a_half_set_google_pair_is_not_completed_from_elsewhere(self):
        self.client.write_text(json.dumps(CLIENT))
        added, notes = self.fill({settings.GOOGLE_ID: "id", settings.SERVER: SERVER})
        self.assertNotIn(settings.GOOGLE_SECRET, added)
        self.assertTrue(any("both" in note for note in notes))

    def test_nothing_found_says_what_the_bundle_will_lack(self):
        self.client.write_text("{not json")
        added, notes = self.fill({})
        self.assertEqual(added, {})
        told = "\n".join(notes)
        self.assertIn("email sign-in", told)
        self.assertIn("no Continue with Google", told)

    def test_a_client_without_a_secret_is_not_used(self):
        self.client.write_text(json.dumps({"installed": {"client_id": "only-id"}}))
        added, _ = self.fill({settings.SERVER: SERVER})
        self.assertEqual(added, {})


if __name__ == "__main__":
    unittest.main()

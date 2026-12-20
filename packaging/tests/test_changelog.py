"""packaging/changelog.py: the rules of changelog.json, the release checks and the published copy."""
import copy
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

from support import ROOT, load

changelog = load("changelog_under_test", "packaging/changelog.py")

GOOD = {
    "$schema": "./packaging/changelog.schema.json",
    "releases": [
        {
            "version": "2.1.0",
            "summary": "Pinned tabs and a calmer **agent**.",
            "changes": [
                {"kind": "new", "area": "tabs", "title": "Tabs can be pinned in the vertical tab strip",
                 "body": "Right-click a tab and choose **Pin**.\n\n- It stays at the top\n- It survives a restart"},
                {"kind": "improved", "title": "The agent waits for a page to settle before it reads it"},
                {"kind": "fix", "area": "account", "title": "Sign-in reaches the account server again",
                 "body": "See [the account page](https://helpmesid.com/account/) and `Settings > Sid Account`."},
            ],
        },
        {"version": "2.0.0", "changes": [{"kind": "new", "title": "Sid 2"}]},
    ],
}


def problems(data):
    return changelog.problems_of(data)


def with_change(**fields):
    data = copy.deepcopy(GOOD)
    data["releases"][0]["changes"][0] = {"kind": "new", "title": "A title", **fields}
    return data


class Rules(unittest.TestCase):
    def test_a_good_file_and_an_empty_one_pass(self):
        self.assertEqual(problems(GOOD), [])
        self.assertEqual(problems({"releases": []}), [])

    def test_the_file_in_the_repository_is_well_formed(self):
        self.assertEqual(problems(changelog.load(ROOT / "changelog.json")), [])

    def test_the_shape_is_required(self):
        self.assertTrue(problems([]))
        self.assertIn("`releases` must be a list (newest release first)", problems({}))
        self.assertIn("unknown top-level field `notes` (allowed: releases, $schema)", problems({"releases": [], "notes": 1}))

    def test_a_release_needs_a_version_and_changes_and_no_date(self):
        found = problems({"releases": [{"date": "2026-12-20", "changes": []}]})
        self.assertIn("releases[0]: leave `date` out, the release tool writes it from the release tag", found)
        self.assertIn("releases[0]: `version` is missing", found)
        self.assertIn("releases[0].changes: must be a list with at least one change", found)

    def test_versions_are_three_numbers_newest_first_and_once(self):
        def entry(version):
            return {"version": version, "changes": [{"kind": "fix", "title": "x"}]}
        self.assertIn('releases[0].version: "v2.0.0" is not a version like 2.0.0', problems({"releases": [entry("v2.0.0")]}))
        self.assertIn('releases[0].version: "2.0" is not a version like 2.0.0', problems({"releases": [entry("2.0")]}))
        self.assertIn("releases[1]: 2.0.1 comes after 2.0.0; newest first",
                      problems({"releases": [entry("2.0.0"), entry("2.0.1")]}))
        self.assertIn("releases[1]: 2.0.0 has two entries; one entry per version",
                      problems({"releases": [entry("2.0.0"), entry("2.0.0")]}))
        self.assertEqual(problems({"releases": [entry("2.10.0"), entry("2.9.0")]}), [])  # numbers, not text

    def test_a_change_has_a_known_kind_a_title_and_known_fields(self):
        self.assertIn('releases[0].changes[0].kind: "added" is not one of new, improved, fix',
                      problems(with_change(kind="added")))
        data = with_change(note="x")
        self.assertIn("releases[0].changes[0]: unknown field `note` (allowed: area, body, kind, title)", problems(data))
        data["releases"][0]["changes"][0] = {"kind": "fix"}
        self.assertIn("releases[0].changes[0]: `title` is missing", problems(data))

    def test_titles_and_areas_are_one_line_of_plain_text(self):
        self.assertIn("releases[0].changes[0].title: one line only", problems(with_change(title="One\nTwo")))
        for title in ("**Bold** title", "With `code`", "A [link](https://x.org)", "# Heading", "- item"):
            self.assertIn("releases[0].changes[0].title: plain text only, markdown is not rendered here",
                          problems(with_change(title=title)), title)
        self.assertEqual(problems(with_change(title="<video> elements play H.264, and 2 < 3")), [])
        self.assertIn("releases[0].changes[0].area: plain text only, markdown is not rendered here",
                      problems(with_change(area="`tabs`")))

    def test_lengths_and_spaces(self):
        self.assertIn("releases[0].changes[0].title: 121 characters, at most 120", problems(with_change(title="x" * 121)))
        self.assertIn("releases[0].changes[0].body: must not be empty", problems(with_change(body="")))
        self.assertIn("releases[0].changes[0].body: starts or ends with spaces or line breaks",
                      problems(with_change(body="Text\n")))
        self.assertIn("releases[0].changes[0].body: must be a string", problems(with_change(body=["x"])))

    def test_bodies_keep_to_the_markdown_subset(self):
        cases = {
            "## Heading": "no headings",
            "<b>bold</b>": "no HTML",
            "See <https://helpmesid.com>": "no HTML",
            "![shot](https://x.org/a.png)": "no images",
            "```\ncode\n```": "no code blocks",
            "> quoted": "no block quotes",
            "| a | b |": "no tables",
            "---": "no horizontal rules",
            "[docs]: https://x.org": "no reference links",
        }
        for body, advice in cases.items():
            found = problems(with_change(body=body))
            self.assertTrue(any(advice in problem for problem in found), (body, found))

    def test_links_must_be_https(self):
        for link in ("http://x.org", "/changelog/", "mailto:a@b.c", ""):
            found = problems(with_change(body=f"[text]({link})"))
            self.assertTrue(any("must start with https://" in problem for problem in found), (link, found))
        self.assertEqual(problems(with_change(body="[text](https://helpmesid.com/)")), [])


class Releases(unittest.TestCase):
    RELEASES = GOOD["releases"]

    def test_the_top_entry_must_be_the_version_released(self):
        self.assertEqual(changelog.release_problems(self.RELEASES, "2.1.0", {"2.0.0": "2026-12-20"}), [])
        self.assertIn("not 2.2.0", changelog.release_problems(self.RELEASES, "2.2.0", {"2.0.0": "x"})[0])
        self.assertIn("newer than Cargo.toml's 2.0.9", changelog.release_problems(self.RELEASES, "2.0.9", {})[0])
        self.assertIn("has no entries", changelog.release_problems([], "2.0.0", {})[0])

    def test_entries_below_the_top_must_have_been_released(self):
        found = changelog.release_problems(self.RELEASES, "2.1.0", {})
        self.assertEqual(found, ["2.0.0 was never released (it has no tag v2.0.0): move what it says into the entry of "
                                 "2.1.0 and remove it"])

    def test_republishing_needs_every_entry_released(self):
        self.assertEqual(changelog.republish_problems(self.RELEASES, {"2.1.0": "a", "2.0.0": "b"}), [])
        self.assertIn("2.1.0 is not released yet", changelog.republish_problems(self.RELEASES, {"2.0.0": "b"})[0])
        self.assertTrue(changelog.republish_problems([], {}))

    def test_the_published_copy_adds_the_dates_and_keeps_the_words(self):
        copy_ = changelog.published(self.RELEASES, {"2.1.0": "2026-12-24", "2.0.0": "2026-12-21"})
        first = copy_["releases"][0]
        self.assertEqual(list(first), ["version", "date", "summary", "changes"])
        self.assertEqual(first["date"], "2026-12-24")
        self.assertEqual(first["changes"], self.RELEASES[0]["changes"])
        self.assertEqual(list(copy_["releases"][1]), ["version", "date", "changes"])
        self.assertNotIn("$schema", copy_)


class Tags(unittest.TestCase):
    def git(self, root, *args):
        env = dict(os.environ, GIT_AUTHOR_DATE="2026-12-21T10:00:00+09:00", GIT_COMMITTER_DATE="2026-12-21T10:00:00+09:00",
                   GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@example.com", GIT_COMMITTER_NAME="t",
                   GIT_COMMITTER_EMAIL="t@example.com")
        subprocess.run(["git", *args], cwd=root, check=True, capture_output=True, env=env)

    def test_released_versions_are_the_vXYZ_tags_with_their_dates(self):
        with tempfile.TemporaryDirectory() as root:
            self.git(root, "init", "-q")
            self.git(root, "commit", "-q", "--allow-empty", "-m", "one")
            self.git(root, "tag", "-a", "v2.0.0", "-m", "Sid 2.0.0")
            self.git(root, "tag", "v2.0.1")
            self.git(root, "tag", "mac-v2.0.2")
            self.git(root, "tag", "v2.0")
            self.assertEqual(changelog.released_versions(Path(root)), {"2.0.0": "2026-12-21", "2.0.1": "2026-12-21"})

    def test_publishing_from_the_command_line_writes_the_copy(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "changelog.json"
            out = Path(folder) / "out/changelog.json"
            data = copy.deepcopy(GOOD)
            source.write_text(json.dumps(data))
            released = {"2.1.0": "2026-12-24", "2.0.0": "2026-12-21"}
            original = changelog.released_versions
            changelog.released_versions = lambda root=None: released
            try:
                self.assertEqual(changelog.main(["publish", "--file", str(source), "--release", "2.1.0", "--out", str(out)]), 0)
                self.assertEqual(json.loads(out.read_text())["releases"][0]["date"], "2026-12-24")
                self.assertEqual(changelog.main(["check", "--file", str(source), "--release", "2.2.0"]), 1)
                del released["2.1.0"]
                self.assertEqual(changelog.main(["publish", "--file", str(source), "--release", "2.1.0", "--out", str(out)]), 1)
            finally:
                changelog.released_versions = original


if __name__ == "__main__":
    unittest.main()

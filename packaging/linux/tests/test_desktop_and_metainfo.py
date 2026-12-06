"""The desktop file and the AppStream metainfo: what a desktop environment and a software store read."""
import re
import shutil
import subprocess
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_linux as build  # noqa: E402

ROOT = build.ROOT
KOREAN_TABLE = ROOT / "crates" / "desktop" / "src" / "locale" / "ko.rs"
EXPECTED_MIME = ["text/html", "application/xhtml+xml", "x-scheme-handler/http", "x-scheme-handler/https"]


def parse_desktop(text):
    """{group: {key: value}} of a desktop entry; a repeated key or a line outside a group raises."""
    groups, current = {}, None
    for number, line in enumerate(text.splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        if line.startswith("[") and line.endswith("]"):
            current = groups.setdefault(line[1:-1], {})
            continue
        if current is None:
            raise ValueError(f"line {number} is outside every group")
        key, separator, value = line.partition("=")
        if not separator:
            raise ValueError(f"line {number} is not key=value: {line!r}")
        if key in current:
            raise ValueError(f"line {number} repeats {key}")
        current[key] = value
    return groups


def desktop_problems(text):
    """What is wrong with a desktop entry for Sid, as sentences (empty: nothing)."""
    try:
        groups = parse_desktop(text)
    except ValueError as error:
        return [str(error)]
    entry = groups.get("Desktop Entry")
    if entry is None:
        return ["no [Desktop Entry] group"]
    problems = [f"missing {key}" for key in ("Type", "Name", "Exec", "Icon", "Categories", "MimeType")
                if key not in entry]
    if entry.get("Type") != "Application":
        problems.append("Type is not Application")
    for key in ("Categories", "MimeType", "Actions"):
        if key in entry and not entry[key].endswith(";"):
            problems.append(f"{key} does not end with ;")
    for action in [name for name in entry.get("Actions", "").split(";") if name]:
        group = groups.get(f"Desktop Action {action}")
        if group is None:
            problems.append(f"Actions names {action}, which has no group")
        elif "Name" not in group or "Exec" not in group:
            problems.append(f"the group of {action} needs Name and Exec")
    listed = {name for name in entry.get("Actions", "").split(";") if name}
    for name in groups:
        if name.startswith("Desktop Action ") and name[len("Desktop Action "):] not in listed:
            problems.append(f"{name} is not listed in Actions")
    return problems


def korean_words():
    """{English: Korean} of the plain `"English" => "한국어",` lines of the desktop crate's Korean table."""
    text = KOREAN_TABLE.read_text(encoding="utf-8")
    return dict(re.findall(r'^\s*"([^"\\]+)" => "([^"\\]+)",', text, re.MULTILINE))


class DesktopFileTests(unittest.TestCase):
    def setUp(self):
        self.text = build.DESKTOP_FILE.read_text(encoding="utf-8")
        self.groups = parse_desktop(self.text)
        self.entry = self.groups["Desktop Entry"]

    def test_the_file_passes_the_checker(self):
        self.assertEqual(desktop_problems(self.text), [])

    def test_the_keys_the_rust_registration_compares_are_what_the_contract_says(self):
        self.assertEqual(self.entry["Name"], "Sid")
        self.assertEqual(self.entry["Exec"], "sid %U")
        self.assertEqual(self.entry["TryExec"], "sid")
        self.assertEqual(self.entry["Icon"], build.APP_ID)
        self.assertEqual(self.entry["StartupWMClass"], build.APP_ID)
        self.assertEqual(self.entry["Terminal"], "false")
        self.assertEqual(self.entry["StartupNotify"], "true")
        self.assertEqual(self.entry["Categories"], "Network;WebBrowser;")
        self.assertEqual(self.entry["MimeType"], ";".join(EXPECTED_MIME) + ";")
        self.assertEqual(self.entry["Actions"], "new-window;new-private-window;")
        self.assertEqual(self.groups["Desktop Action new-window"]["Exec"], "sid --new-window")
        self.assertEqual(self.groups["Desktop Action new-private-window"]["Exec"], "sid --new-private-window")

    def test_the_flags_are_the_ones_the_app_reads(self):
        source = (ROOT / "crates" / "desktop" / "src" / "app" / "command_line.rs").read_text(encoding="utf-8")
        self.assertIn('NEW_WINDOW: &str = "--new-window"', source)
        self.assertIn('NEW_PRIVATE_WINDOW: &str = "--new-private-window"', source)

    def test_the_korean_names_are_the_words_the_app_uses(self):
        words = korean_words()
        self.assertEqual(self.groups["Desktop Action new-window"]["Name"], "New Window")
        self.assertEqual(self.groups["Desktop Action new-window"]["Name[ko]"], words["New Window"])
        self.assertEqual(self.groups["Desktop Action new-private-window"]["Name"], "New Private Window")
        self.assertEqual(self.groups["Desktop Action new-private-window"]["Name[ko]"],
                         words["New Private Window"])
        self.assertEqual(self.entry["GenericName[ko]"], "웹 브라우저")

    def test_the_icon_exists_in_every_size_hicolor_gets(self):
        for size in build.ICON_SIZES:
            self.assertTrue((build.ICON_DIR / f"AppIcon-{size}.png").is_file(), size)

    def test_the_checker_catches_the_mistakes_it_is_for(self):
        broken = self.text.replace("Actions=new-window;new-private-window;", "Actions=new-window;")
        self.assertIn("Desktop Action new-private-window is not listed in Actions", desktop_problems(broken))
        unterminated = re.sub(r"^(MimeType=.*);$", r"\1", self.text, flags=re.MULTILINE)
        self.assertIn("MimeType does not end with ;", desktop_problems(unterminated))
        self.assertTrue(desktop_problems(self.text.replace("Actions=new-window;new-private-window;",
                                                           "Actions=new-window;missing;")))
        self.assertTrue(desktop_problems(self.text.replace("Icon=org.sid.browser\n", "")))
        self.assertTrue(desktop_problems("Name=Sid\n"))

    @unittest.skipUnless(shutil.which("desktop-file-validate"), "desktop-file-validate is not installed")
    def test_desktop_file_validate_accepts_it(self):
        result = subprocess.run(["desktop-file-validate", str(build.DESKTOP_FILE)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


class AppimageEntryTests(unittest.TestCase):
    def test_try_exec_goes_and_the_version_follows_the_icon(self):
        text = build.DESKTOP_FILE.read_text(encoding="utf-8")
        entry = build.appimage_desktop_entry(text, "0.1.0")
        self.assertNotIn("TryExec=", entry)
        lines = entry.splitlines()
        self.assertEqual(lines[lines.index("Icon=org.sid.browser") + 1], "X-AppImage-Version=0.1.0")
        self.assertEqual(desktop_problems(entry), [])
        self.assertEqual(parse_desktop(entry)["Desktop Entry"]["Exec"], "sid %U")

    def test_a_file_without_an_icon_is_refused(self):
        with self.assertRaises(ValueError):
            build.appimage_desktop_entry("[Desktop Entry]\nName=Sid\n", "1.0.0")


class MetainfoTests(unittest.TestCase):
    def setUp(self):
        self.text = build.METAINFO_FILE.read_text(encoding="utf-8")
        self.root = ET.fromstring(self.text)

    def test_the_required_elements_are_there(self):
        self.assertEqual(self.root.tag, "component")
        self.assertEqual(self.root.get("type"), "desktop-application")
        self.assertEqual(self.root.findtext("id"), build.APP_ID)
        self.assertEqual(self.root.findtext("metadata_license"), "CC0-1.0")
        self.assertEqual(self.root.findtext("name"), "Sid")
        self.assertTrue(self.root.findtext("summary"))
        self.assertEqual(self.root.findtext("launchable"), build.DESKTOP_ID)
        self.assertEqual(self.root.find("launchable").get("type"), "desktop-id")
        self.assertEqual(self.root.findtext("provides/binary"), build.BINARY)
        self.assertIsNotNone(self.root.find("description/p"))
        self.assertEqual(self.root.find("content_rating").get("type"), "oars-1.1")
        urls = {url.get("type"): url.text for url in self.root.findall("url")}
        self.assertEqual(urls["homepage"], build.REPOSITORY_URL)
        self.assertEqual(urls["bugtracker"], build.REPOSITORY_URL + "/issues")

    def test_the_license_matches_the_repository_license_not_cargo_toml(self):
        self.assertEqual(self.root.findtext("project_license"), "LicenseRef-proprietary")
        licence = (ROOT / "LICENSE").read_text(encoding="utf-8")
        self.assertIn("Proprietary", licence.splitlines()[0])
        self.assertIn("f:plat-opensource", self.text)

    def test_the_korean_text_is_there(self):
        languages = {element.get("{http://www.w3.org/XML/1998/namespace}lang") for element in self.root.iter()}
        self.assertIn("ko", languages)
        self.assertTrue([p for p in self.root.findall("description/p")
                         if p.get("{http://www.w3.org/XML/1998/namespace}lang") == "ko"])

    def test_the_display_requirement_is_the_smallest_window(self):
        sides = {element.get("side"): element.text for element in self.root.findall("requires/display_length")}
        self.assertEqual(sides, {"shortest": "420", "longest": "620"})
        source = (ROOT / "crates" / "desktop" / "src" / "app" / "browser.rs").read_text(encoding="utf-8")
        self.assertIn("window_min_size: Some(size(px(620.), px(420.)))", source)

    def test_it_has_no_screenshots_because_none_is_hosted(self):
        self.assertIsNone(self.root.find("screenshots"))

    @unittest.skipUnless(shutil.which("appstreamcli"), "appstreamcli is not installed")
    def test_appstreamcli_validates_it(self):
        result = subprocess.run(["appstreamcli", "validate", "--no-net", str(build.METAINFO_FILE)],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


class ReleasesTests(unittest.TestCase):
    def setUp(self):
        self.text = build.METAINFO_FILE.read_text(encoding="utf-8")

    def test_the_release_names_the_build(self):
        rewritten = build.rewrite_releases(self.text, "1.2.3", "2027-01-02")
        release = ET.fromstring(rewritten).find("releases/release")
        self.assertEqual((release.get("version"), release.get("date"), release.get("type")),
                         ("1.2.3", "2027-01-02", None))
        self.assertEqual(rewritten.count("<release "), 1)

    def test_a_prerelease_is_a_development_release(self):
        release = ET.fromstring(build.rewrite_releases(self.text, "1.2.3-rc.1", "2027-01-02")).find("releases/release")
        self.assertEqual(release.get("type"), "development")
        self.assertEqual(release.get("version"), "1.2.3-rc.1")

    def test_only_the_releases_block_changes(self):
        rewritten = build.rewrite_releases(self.text, "9.9.9", "2030-05-06")
        before = re.sub(r"<releases>.*?</releases>", "", self.text, flags=re.DOTALL)
        after = re.sub(r"<releases>.*?</releases>", "", rewritten, flags=re.DOTALL)
        self.assertEqual(before, after)

    def test_exactly_one_releases_element_is_needed(self):
        with self.assertRaises(ValueError):
            build.rewrite_releases("<component/>", "1.0.0", "2027-01-01")
        with self.assertRaises(ValueError):
            build.rewrite_releases("<releases/>", "1.0.0", "2027-01-01")

    def test_the_date_follows_source_date_epoch(self):
        self.assertEqual(build.release_date({"SOURCE_DATE_EPOCH": "1767225600"}), "2026-01-01")
        self.assertRegex(build.release_date({}), r"^\d{4}-\d{2}-\d{2}$")
        self.assertRegex(build.release_date({"SOURCE_DATE_EPOCH": "not a number"}), r"^\d{4}-\d{2}-\d{2}$")


if __name__ == "__main__":
    unittest.main()

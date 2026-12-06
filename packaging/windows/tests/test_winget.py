"""Tests of winget.py: rendering the four manifests from the templates and checking them."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_msi  # noqa: E402
import sidwin_common as common  # noqa: E402
import winget  # noqa: E402

try:
    import yaml
except ImportError:  # PyYAML is not part of Python
    yaml = None

URL = "https://example.invalid/releases/download/v0.2.0"
X64 = "SID-windows-x86_64.msi"
ARM = "SID-windows-arm64.msi"
SUMS = {X64: "ab" * 32, ARM: "cd" * 32, "SID-windows-x86_64.zip": "ef" * 32}


def render(**changes):
    values = dict(version="0.2.0", url_base=URL, sums=SUMS, release_date="2026-12-06")
    values.update(changes)
    return winget.render_all(**values)


class RenderTests(unittest.TestCase):
    def test_four_manifests_named_after_the_identifier(self):
        files = render()
        self.assertEqual(
            sorted(files),
            ["Sid.Sid.installer.yaml", "Sid.Sid.locale.en-US.yaml", "Sid.Sid.locale.ko-KR.yaml", "Sid.Sid.yaml"],
        )
        self.assertEqual(winget.validate(files), [])

    def test_another_identifier_renames_the_files_and_the_field(self):
        files = render(identifier="Acme.Sid")
        self.assertIn("Acme.Sid.installer.yaml", files)
        self.assertIn("PackageIdentifier: Acme.Sid\n", files["Acme.Sid.yaml"])
        self.assertEqual(winget.validate(files, "Acme.Sid"), [])

    def test_there_is_an_installer_for_each_msi_in_the_checksums(self):
        both = render()["Sid.Sid.installer.yaml"]
        self.assertEqual(both.count("- Architecture:"), 2)
        self.assertIn(f"InstallerUrl: {URL}/{X64}\n", both)
        self.assertIn(f"InstallerUrl: {URL}/{ARM}\n", both)
        self.assertIn("InstallerSha256: " + "AB" * 32, both)
        only = render(sums={X64: "ab" * 32})["Sid.Sid.installer.yaml"]
        self.assertEqual(only.count("- Architecture:"), 1)
        self.assertNotIn(ARM, only)

    def test_the_product_code_is_the_one_the_msi_gets(self):
        installer = render(version="0.2.0-rc.1")["Sid.Sid.installer.yaml"]
        code = "{" + common.product_code("0.2.0-rc.1", "x64") + "}"
        self.assertIn(f"ProductCode: '{code}'", installer)
        self.assertIn("UpgradeCode: '{" + common.upgrade_code() + "}'", installer)
        # The package's own version has no pre-release suffix: that is what Apps & features shows.
        self.assertIn("DisplayVersion: 0.2.0\n", installer)
        self.assertIn("PackageVersion: 0.2.0-rc.1\n", installer)

    def test_a_trailing_slash_in_the_url_base_is_fine(self):
        self.assertIn(f"{URL}/{X64}", render(url_base=URL + "/")["Sid.Sid.installer.yaml"])

    def test_the_template_comments_are_dropped_but_the_schema_line_stays(self):
        for name, text in render().items():
            self.assertTrue(text.startswith("# yaml-language-server: $schema="), name)
            self.assertEqual([line for line in text.splitlines() if line.lstrip().startswith("#")][1:], [], name)
            self.assertNotIn("{{", text)

    def test_installer_facts_that_must_not_drift(self):
        installer = render()["Sid.Sid.installer.yaml"]
        for line in ("InstallerType: wix", "Scope: user", "ElevationRequirement: elevationProhibited", "- https", "- xhtml"):
            self.assertIn(line, installer)
        self.assertNotIn("InstallerType: msi", installer)

    def test_the_korean_manifest_is_korean(self):
        text = render()["Sid.Sid.locale.ko-KR.yaml"]
        self.assertIn("PackageLocale: ko-KR", text)
        self.assertIn("ManifestType: locale", text)
        self.assertRegex(text, "ShortDescription: .*[가-힣]")
        self.assertIn("ManifestType: defaultLocale", render()["Sid.Sid.locale.en-US.yaml"])

    @unittest.skipIf(yaml is None, "PyYAML is not installed")
    def test_every_manifest_is_valid_yaml_with_the_expected_types(self):
        for name, text in render().items():
            data = yaml.safe_load(text)
            self.assertEqual(data["PackageIdentifier"], "Sid.Sid", name)
            self.assertEqual(str(data["PackageVersion"]), "0.2.0", name)
            self.assertEqual(data["ManifestVersion"], winget.MANIFEST_VERSION, name)
        installer = yaml.safe_load(render()["Sid.Sid.installer.yaml"])
        self.assertEqual([entry["Architecture"] for entry in installer["Installers"]], ["x64", "arm64"])
        self.assertTrue(installer["Installers"][0]["ProductCode"].startswith("{"))
        self.assertEqual(installer["FileExtensions"], ["htm", "html", "shtml", "xht", "xhtml"])
        self.assertEqual(installer["Protocols"], ["http", "https"])


class RefusalTests(unittest.TestCase):
    def test_no_msi_in_the_checksums(self):
        with self.assertRaisesRegex(ValueError, "build the MSI first"):
            render(sums={"SID-windows-x86_64.zip": "ef" * 32})

    def test_a_url_base_that_is_not_https(self):
        with self.assertRaises(ValueError):
            render(url_base="http://example.invalid/x")

    def test_bad_identifiers_versions_and_dates(self):
        for change in (dict(identifier="Sid"), dict(identifier="Sid..Sid"), dict(version="1.0/2"), dict(release_date="06-12-2026")):
            with self.assertRaises(ValueError, msg=str(change)):
                render(**change)

    def test_a_name_without_a_value_is_an_error(self):
        with self.assertRaisesRegex(ValueError, "Nope"):
            winget.render("a {{Nope}} b", {"Other": "x"})

    def test_a_template_without_the_installer_block_markers(self):
        with self.assertRaises(ValueError):
            winget.split_installer_block("Installers:\n- Architecture: x64\n")


class ValidateTests(unittest.TestCase):
    def test_what_validate_catches(self):
        files = render()
        broken = dict(files)
        broken["Sid.Sid.yaml"] = broken["Sid.Sid.yaml"].replace("DefaultLocale: en-US\n", "")
        self.assertEqual(winget.validate(broken), ["Sid.Sid.yaml has no DefaultLocale."])
        broken = dict(files)
        broken["Sid.Sid.installer.yaml"] = broken["Sid.Sid.installer.yaml"].replace("AB" * 32, "ZZ")
        self.assertTrue(any("InstallerSha256" in problem for problem in winget.validate(broken)))
        broken = dict(files)
        del broken["Sid.Sid.locale.ko-KR.yaml"]
        self.assertEqual(winget.validate(broken), ["Sid.Sid.locale.ko-KR.yaml was not written."])
        broken = dict(files)
        broken["Sid.Sid.locale.en-US.yaml"] += "Left: {{Over}}\n"
        self.assertTrue(any("unfilled" in problem for problem in winget.validate(broken)))


class CommandTests(unittest.TestCase):
    def run_main(self, *args):
        output, error = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(output), contextlib.redirect_stderr(error):
            code = winget.main(list(args))
        return code, output.getvalue(), error.getvalue()

    def dist(self, root: Path) -> Path:
        dist = root / "dist"
        dist.mkdir()
        (dist / "SHA256SUMS").write_text("\n".join(f"{digest}  {name}" for name, digest in SUMS.items()) + "\n")
        return dist

    def test_it_writes_the_manifests_beside_the_release_files(self):
        with tempfile.TemporaryDirectory() as temp:
            dist = self.dist(Path(temp))
            code, text, error = self.run_main("--url-base", URL, "--version", "0.2.0", "--dist", str(dist), "--release-date", "2026-12-06")
            self.assertEqual((code, error), (0, ""))
            written = sorted(path.name for path in (dist / "winget").iterdir())
            self.assertEqual(len(written), 4)
            self.assertEqual(text.count("wrote "), 4)
            self.assertIn("ReleaseDate: 2026-12-06", (dist / "winget" / "Sid.Sid.installer.yaml").read_text(encoding="utf-8"))

    def test_dry_run_writes_nothing(self):
        with tempfile.TemporaryDirectory() as temp:
            dist = self.dist(Path(temp))
            code, text, _ = self.run_main("--url-base", URL, "--version", "0.2.0", "--dist", str(dist), "--dry-run")
            self.assertEqual(code, 0)
            self.assertEqual(text.count("would write "), 4)
            self.assertFalse((dist / "winget").exists())

    def test_without_checksums_it_says_what_to_run_first(self):
        with tempfile.TemporaryDirectory() as temp:
            code, _, error = self.run_main("--url-base", URL, "--version", "0.2.0", "--dist", temp)
            self.assertEqual(code, 1)
            self.assertIn("build_msi.py", error)

    def test_a_checksum_file_with_no_msi_is_an_error_message_not_a_traceback(self):
        with tempfile.TemporaryDirectory() as temp:
            dist = Path(temp)
            (dist / "SHA256SUMS").write_text("ef" * 32 + "  SID-windows-x86_64.zip\n")
            code, _, error = self.run_main("--url-base", URL, "--version", "0.2.0", "--dist", str(dist))
            self.assertEqual(code, 1)
            self.assertIn("build the MSI first", error)


class TemplateTests(unittest.TestCase):
    def test_msi_names_match_build_msi(self):
        # winget.py builds its download addresses from the names build_msi.py gives the files.
        self.assertEqual(build_msi.msi_name("x64"), X64)
        self.assertEqual(build_msi.msi_name("arm64"), ARM)

    def test_all_four_templates_exist_and_use_only_known_names(self):
        known = {"PackageIdentifier", "PackageVersion", "ReleaseDate", "Architecture", "InstallerUrl", "InstallerSha256",
                 "ProductCode", "UpgradeCode", "ProductVersion"}
        for suffix in winget.SUFFIXES.values():
            text = (winget.TEMPLATES / f"{winget.TEMPLATE_IDENTIFIER}{suffix}").read_text(encoding="utf-8")
            self.assertLessEqual(set(winget.PLACEHOLDER.findall(text)), known, suffix)


if __name__ == "__main__":
    unittest.main()

"""build_linux.py: names, the dependency table, the nfpm and Flatpak files it writes, the AppDir, the dry run."""

import tempfile
import unittest
from pathlib import Path

from build_linux_support import build, fake_source


class NameTests(unittest.TestCase):
    def test_architectures_and_artifact_names(self):
        self.assertEqual(build.artifact_arch("amd64"), "x86_64")
        self.assertEqual(build.artifact_arch("X86_64"), "x86_64")
        self.assertEqual(build.artifact_arch("aarch64"), "arm64")
        self.assertEqual(build.artifact_arch("arm64"), "arm64")
        with self.assertRaises(ValueError):
            build.artifact_arch("riscv64")
        self.assertEqual(build.artifact_name("appimage", "x86_64"), "SID-linux-x86_64.AppImage")
        self.assertEqual(build.artifact_name("deb", "aarch64"), "SID-linux-arm64.deb")
        self.assertEqual(build.artifact_name("rpm", "arm64"), "SID-linux-arm64.rpm")
        self.assertEqual(build.artifact_name("flatpak", "amd64"), "SID-linux-x86_64.flatpak")

    def test_the_names_are_the_ones_the_updater_does_not_pick(self):
        updater = (build.ROOT / "crates" / "desktop" / "src" / "update" / "release.rs").read_text(encoding="utf-8")
        self.assertIn('"SID-linux-{arch}.tar.gz"', updater)
        for target in build.TARGETS:
            self.assertFalse(build.artifact_name(target, "x86_64").endswith(".tar.gz"))

    def test_the_tool_architecture_names(self):
        self.assertEqual(build.NFPM_ARCH, {"x86_64": "amd64", "arm64": "arm64"})
        self.assertEqual(build.APPIMAGE_ARCH, {"x86_64": "x86_64", "arm64": "aarch64"})
        self.assertEqual(build.FLATPAK_ARCH, {"x86_64": "x86_64", "arm64": "aarch64"})

    def test_the_workspace_version_is_read(self):
        manifest = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "1.2.3"\nedition = "2024"\n'
        self.assertEqual(build.workspace_version(manifest), "1.2.3")
        self.assertRegex(build.read_workspace_version(), r"^\d+\.\d+\.\d+")
        with self.assertRaises(ValueError):
            build.workspace_version("[package]\nversion = \"1.0.0\"\n")

    def test_versions(self):
        for good in ("0.1.0", "10.20.30", "1.2.3-rc.1", "1.2.3+abc"):
            self.assertEqual(build.check_version(good), good)
        for bad in ("1.2", "banana", "1.2.3.4", ""):
            with self.assertRaises(ValueError):
                build.check_version(bad)


class DependencyTableTests(unittest.TestCase):
    NAMED_IN_THE_BRIEF = (
        "libnss3", "libnspr4", "libatk1.0-0", "libatk-bridge2.0-0", "libcups2", "libdrm2", "libgbm1",
        "libxkbcommon0", "libasound2", "libvulkan1", "libwayland-client0", "libxcb1", "libfontconfig1",
    )

    def test_every_row_has_both_names_and_a_reason(self):
        for library in build.LIBRARIES:
            self.assertTrue(library.deb.strip(), library)
            self.assertTrue(library.rpm.strip(), library)
            self.assertGreater(len(library.why), 10, library)

    def test_the_libraries_the_brief_named_are_required(self):
        required = " ".join(build.dependencies("deb", required=True))
        for name in self.NAMED_IN_THE_BRIEF:
            self.assertIn(name, required)

    def test_names_are_not_listed_twice(self):
        for kind in ("deb", "rpm"):
            names = [getattr(library, kind) for library in build.LIBRARIES]
            self.assertEqual(len(names), len(set(names)), kind)

    def test_rpm_names_are_sonames_or_plain_packages(self):
        for library in build.LIBRARIES:
            self.assertRegex(library.rpm, r"^(lib[A-Za-z0-9_+.-]+\.so(\.\d+)*\(\)\(64bit\)|[a-z][a-z0-9-]+)$", library)

    def test_deb_alternatives_put_the_renamed_package_first_and_are_spelled_right(self):
        for library in build.LIBRARIES:
            for alternative in library.deb.split(" | "):
                self.assertRegex(alternative, r"^[a-z0-9][a-z0-9+.-]+$", library)
        self.assertIn("libasound2t64 | libasound2", build.dependencies("deb", required=True))

    def test_required_and_optional_are_split(self):
        self.assertIn("xdg-utils", build.dependencies("deb", required=True))
        self.assertTrue(build.dependencies("deb", required=False))
        self.assertFalse(set(build.dependencies("deb", required=True)) & set(build.dependencies("deb", required=False)))
        with self.assertRaises(ValueError):
            build.dependencies("apk", required=True)


class SourceTests(unittest.TestCase):
    def test_modes_are_fixed_by_name(self):
        self.assertEqual(build.mode_for("chrome-sandbox"), 0o4755)
        self.assertEqual(build.mode_for("sid"), 0o755)
        self.assertEqual(build.mode_for("libcef.so"), 0o755)
        self.assertEqual(build.mode_for("libEGL.so.1"), 0o755)
        self.assertEqual(build.mode_for("locales/en-US.pak"), 0o644)
        self.assertEqual(build.mode_for("icudtl.dat"), 0o644)
        self.assertEqual(build.mode_for(".sid-package"), 0o644)
        self.assertEqual(build.mode_for("sub/sid"), 0o755)  # only the name counts

    def test_the_folder_is_checked_and_listed(self):
        with tempfile.TemporaryDirectory() as folder:
            source = fake_source(Path(folder))
            self.assertEqual(build.check_source(source), [])
            names = [file.relative for file in build.source_files(source)]
            self.assertIn(".sid-package", names)
            self.assertIn("locales/ko.pak", names)
            self.assertEqual(names, sorted(names))
            modes = {file.relative: file.mode for file in build.source_files(source)}
            self.assertEqual(modes["chrome-sandbox"], 0o4755)
            (source / "libcef.so").unlink()
            self.assertEqual(build.check_source(source), [f"{source} has no libcef.so."])
            self.assertIn("does not exist", build.check_source(Path(folder) / "nowhere")[0])

    def test_warnings_do_not_stop_a_build(self):
        with tempfile.TemporaryDirectory() as folder:
            source = fake_source(Path(folder), sandbox=False, locales=False, version="0.0.9")
            warnings = " ".join(build.source_warnings(source, "0.1.0"))
            self.assertIn("0.0.9", warnings)
            self.assertIn("locales", warnings)
            self.assertIn("chrome-sandbox", warnings)
            self.assertEqual(build.check_source(source), [])


if __name__ == "__main__":
    unittest.main()

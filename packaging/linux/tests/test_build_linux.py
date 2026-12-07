"""build_linux.py: names, the dependency table, the nfpm and Flatpak files it writes, the AppDir, the dry run."""
import io
import os
import re
import stat
import sys
import tempfile
import types
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_linux as build  # noqa: E402

try:
    import yaml
except ImportError:  # the structural checks of YAML files need PyYAML; the text checks do not
    yaml = None

PNG = b"\x89PNG\r\n\x1a\n"


def fake_source(folder: Path, *, sandbox=True, locales=True, version="0.1.0") -> Path:
    """A stand-in for target/SID-linux: the files the packager looks at, with made-up contents."""
    source = folder / "SID-linux"
    source.mkdir()
    (source / "sid").write_bytes(b"\x7fELF-sid")
    (source / "libcef.so").write_bytes(b"\x7fELF-cef")
    (source / "libEGL.so.1").write_bytes(b"egl")
    (source / "resources.pak").write_bytes(b"pak")
    (source / "icudtl.dat").write_bytes(b"icu")
    (source / "CEF-LICENSE.txt").write_text("licence")
    (source / build.PACKAGE_MARKER).write_text(f"{version}\n")
    if sandbox:
        (source / "chrome-sandbox").write_bytes(b"sandbox")
    if locales:
        (source / "locales").mkdir()
        (source / "locales" / "en-US.pak").write_bytes(b"en")
        (source / "locales" / "ko.pak").write_bytes(b"ko")
    return source


def fake_icons(folder: Path) -> Path:
    icons = folder / "icons"
    icons.mkdir()
    for size in build.ICON_SIZES:
        (icons / f"AppIcon-{size}.png").write_bytes(PNG + str(size).encode())
    return icons


def fake_tool(folder: Path, name: str, body: str) -> Path:
    path = folder / name
    path.write_text("#!/bin/sh\n" + body)
    path.chmod(0o755)
    return path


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
        updater = (build.ROOT / "crates" / "desktop" / "src" / "update.rs").read_text(encoding="utf-8")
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


class NfpmTests(unittest.TestCase):
    def render(self, fmt, **options):
        with tempfile.TemporaryDirectory() as folder:
            source = fake_source(Path(folder))
            metainfo = Path(folder) / "metainfo.xml"
            metainfo.write_text("<component/>")
            contents = build.nfpm_contents(source, build.source_files(source), metainfo=metainfo)
            return build.render_nfpm(fmt, version=options.get("version", "0.1.0"), arch=options.get("arch", "x86_64"),
                                     contents=contents), str(source)

    def test_no_placeholder_is_left(self):
        for fmt in ("deb", "rpm"):
            text, _ = self.render(fmt)
            self.assertNotRegex(text, r"\$\{|\$[a-z]")

    def test_the_template_has_only_the_placeholders_the_renderer_fills(self):
        template = build.NFPM_TEMPLATE.read_text(encoding="utf-8")
        found = set(re.findall(r"\$\{(\w+)\}", template))
        self.assertEqual(template.count("$"), len(re.findall(r"\$\{\w+\}", template)), "a stray dollar sign")
        self.assertEqual(found, {"arch", "version", "release", "maintainer", "homepage", "license", "depends",
                                 "recommends", "provides", "contents", "postinstall", "preremove", "postremove"})

    def test_an_unknown_format_or_architecture_is_refused(self):
        with self.assertRaises(ValueError):
            build.render_nfpm("apk", version="1.0.0", arch="x86_64", contents=[])
        with self.assertRaises(ValueError):
            build.render_nfpm("deb", version="1.0.0", arch="mips", contents=[])

    @unittest.skipIf(yaml is None, "PyYAML is not installed")
    def test_the_yaml_has_the_fields_nfpm_reads(self):
        text, source = self.render("deb", arch="aarch64", version="1.2.3-rc.1")
        config = yaml.safe_load(text)
        self.assertEqual(config["name"], "sid")
        self.assertEqual(config["arch"], "arm64")
        self.assertEqual(config["platform"], "linux")
        self.assertEqual(config["version"], "1.2.3-rc.1")
        self.assertEqual(config["release"], "1")
        self.assertIn("<", config["maintainer"])
        self.assertEqual(config["license"], "Proprietary")
        self.assertEqual(config["homepage"], build.REPOSITORY_URL)
        self.assertTrue(config["description"].splitlines()[0])
        self.assertEqual(config["provides"], ["www-browser"])
        self.assertIn("libnss3", config["depends"])
        self.assertIn("libasound2t64 | libasound2", config["depends"])
        self.assertTrue(config["recommends"])
        scripts = config["scripts"]
        for key, name in (("postinstall", "postinst.sh"), ("preremove", "prerm.sh"), ("postremove", "postrm.sh")):
            self.assertEqual(scripts[key], str(build.SCRIPTS_DIR / name))
            self.assertTrue(Path(scripts[key]).is_file())

    @unittest.skipIf(yaml is None, "PyYAML is not installed")
    def test_the_rpm_gets_sonames_and_no_virtual_provides(self):
        text, _ = self.render("rpm", arch="x86_64")
        config = yaml.safe_load(text)
        self.assertEqual(config["arch"], "amd64")  # nfpm turns it into x86_64 for rpm
        self.assertIn("libnss3.so()(64bit)", config["depends"])
        self.assertNotIn("provides", config)

    @unittest.skipIf(yaml is None, "PyYAML is not installed")
    def test_the_contents_are_explicit_and_only_the_sandbox_is_setuid(self):
        text, source = self.render("deb")
        entries = yaml.safe_load(text)["contents"]
        destinations = [entry["dst"] for entry in entries]
        self.assertEqual(len(destinations), len(set(destinations)), "a destination is listed twice")
        by_dst = {entry["dst"]: entry for entry in entries}
        sandbox = by_dst["/opt/sid/chrome-sandbox"]
        self.assertEqual(sandbox["file_info"]["mode"], 0o4755)
        self.assertEqual((sandbox["file_info"]["owner"], sandbox["file_info"]["group"]), ("root", "root"))
        setuid = [entry["dst"] for entry in entries if entry.get("file_info", {}).get("mode", 0) & 0o4000]
        self.assertEqual(setuid, ["/opt/sid/chrome-sandbox"])
        self.assertEqual(by_dst["/opt/sid/sid"]["file_info"]["mode"], 0o755)
        self.assertEqual(by_dst["/opt/sid/sid"]["src"], os.path.join(source, "sid"))
        self.assertEqual(by_dst["/opt/sid/locales/ko.pak"]["file_info"]["mode"], 0o644)
        self.assertEqual(by_dst["/opt/sid/.sid-package"]["src"], os.path.join(source, ".sid-package"))
        link = by_dst["/usr/bin/sid"]
        self.assertEqual((link["type"], link["src"]), ("symlink", "/opt/sid/sid"))
        self.assertEqual(by_dst[f"/usr/share/applications/{build.DESKTOP_ID}"]["src"], str(build.DESKTOP_FILE))
        self.assertEqual(by_dst["/usr/share/sid-browser/apparmor/sid"]["src"], str(build.APPARMOR_PROFILE))
        self.assertIn(f"/usr/share/metainfo/{build.APP_ID}.metainfo.xml", by_dst)
        for size in build.ICON_SIZES:
            self.assertIn(f"/usr/share/icons/hicolor/{size}x{size}/apps/{build.APP_ID}.png", by_dst)
        for entry in entries:
            if entry.get("type") != "symlink":
                self.assertTrue(entry["dst"].startswith(("/opt/sid/", "/usr/share/")), entry["dst"])

    def test_yaml_text_quotes_what_needs_it(self):
        self.assertEqual(build.yaml_text('a "b"\\c'), '"a \\"b\\"\\\\c"')
        self.assertEqual(build.yaml_text("한글"), '"한글"')
        self.assertEqual(build.yaml_list("depends", []), "")
        self.assertEqual(build.yaml_list("depends", ["a | b"]), 'depends:\n  - "a | b"')

    def test_the_commands(self):
        self.assertEqual(
            build.nfpm_command("nfpm", "deb", Path("/w/nfpm.yaml"), Path("/w/out.deb")),
            ["nfpm", "package", "--packager", "deb", "--config", "/w/nfpm.yaml", "--target", "/w/out.deb"])
        self.assertEqual(build.appimagetool_command("tool", Path("/w/AppDir"), Path("/w/out")),
                         ["tool", "/w/AppDir", "/w/out"])
        self.assertEqual(build.appimagetool_command("tool", Path("/w/AppDir"), Path("/w/out"), appstream=False),
                         ["tool", "--no-appstream", "/w/AppDir", "/w/out"])
        environment = build.appimagetool_environment("arm64", {"PATH": "/bin"})
        self.assertEqual((environment["ARCH"], environment["APPIMAGE_EXTRACT_AND_RUN"], environment["PATH"]),
                         ("aarch64", "1", "/bin"))

    def test_no_command_turns_the_sandbox_off(self):
        everything = " ".join(
            [build.NFPM_TEMPLATE.read_text(), build.APPRUN_FILE.read_text(), build.FLATPAK_LAUNCHER.read_text(),
             build.DESKTOP_FILE.read_text(), (build.SCRIPTS_DIR / "postinst.sh").read_text()])
        code = [line for line in everything.splitlines() if not line.lstrip().startswith("#")]
        self.assertNotIn("--no-sandbox", "\n".join(code))
        self.assertNotIn("--disable-setuid-sandbox", "\n".join(code))


class FlatpakTests(unittest.TestCase):
    def setUp(self):
        self.text = build.FLATPAK_MANIFEST.read_text(encoding="utf-8")

    @unittest.skipIf(yaml is None, "PyYAML is not installed")
    def test_the_manifest_is_the_one_the_packages_name(self):
        manifest = yaml.safe_load(self.text)
        self.assertEqual(manifest["app-id"], build.APP_ID)
        self.assertEqual(manifest["command"], "sid")
        self.assertEqual(manifest["runtime"], "org.freedesktop.Platform")
        self.assertEqual(manifest["sdk"], "org.freedesktop.Sdk")
        self.assertRegex(manifest["runtime-version"], r"^\d\d\.\d\d$")
        zypak = next(module for module in manifest["modules"] if module["name"] == "zypak")
        self.assertRegex(zypak["sources"][0]["commit"], r"^[0-9a-f]{40}$")
        self.assertRegex(zypak["sources"][0]["tag"], r"^v\d{4}\.\d{2}")
        application = next(module for module in manifest["modules"] if module["name"] == "sid")
        commands = "\n".join(application["build-commands"])
        self.assertIn("rm -f /app/sid/chrome-sandbox", commands)
        self.assertIn("/app/bin/sid", commands)
        self.assertIn(f"/app/share/applications/{build.DESKTOP_ID}", commands)

    @unittest.skipIf(yaml is None, "PyYAML is not installed")
    def test_the_permissions_are_the_least_that_works(self):
        arguments = yaml.safe_load(self.text)["finish-args"]
        for wanted in ("--share=network", "--share=ipc", "--socket=wayland", "--socket=fallback-x11",
                       "--device=dri", "--socket=pulseaudio", "--talk-name=org.freedesktop.secrets",
                       "--talk-name=org.kde.StatusNotifierWatcher", "--talk-name=org.freedesktop.Notifications",
                       "--talk-name=org.freedesktop.FileManager1", "--filesystem=xdg-download",
                       "--require-version=1.8.2"):
            self.assertIn(wanted, arguments)
        for forbidden in ("--filesystem=home", "--filesystem=host", "--device=all", "--socket=x11",
                          "--talk-name=org.freedesktop.Flatpak", "--own-name=org.kde.*", "--socket=session-bus",
                          "--socket=system-bus"):
            self.assertNotIn(forbidden, arguments)
        self.assertFalse([argument for argument in arguments if argument.startswith("--filesystem=")
                          and argument != "--filesystem=xdg-download"])

    def test_every_permission_has_a_reason_in_a_comment(self):
        lines = self.text.splitlines()
        start = lines.index("finish-args:")
        end = next(index for index, line in enumerate(lines) if line.startswith("modules:"))
        for index in range(start + 1, end):
            if lines[index].lstrip().startswith("- --") and "require-version" not in lines[index]:
                before = lines[index - 1].lstrip()
                self.assertTrue(before.startswith("#") or lines[index - 1].lstrip().startswith("- --"),
                                f"no comment above {lines[index]!r}")
        self.assertIn("does NOT ask for", self.text)

    def test_the_launcher_goes_through_zypak(self):
        launcher = build.FLATPAK_LAUNCHER.read_text()
        self.assertIn("exec zypak-wrapper /app/sid/sid", launcher)
        self.assertIn("ZYPAK_CEF_LIBRARY_PATH=/app/sid/libcef.so", launcher)

    def test_a_manifest_rendered_elsewhere_has_absolute_paths_and_the_given_source(self):
        manifest_dir = build.FLATPAK_DIR
        rendered = build.render_flatpak_manifest(self.text, manifest_dir, Path("/build/folder/SID-linux"))
        paths = re.findall(r"^\s*(?:-\s+)?path:\s*(.+?)\s*$", rendered, re.MULTILINE)
        self.assertGreaterEqual(len(paths), 9)
        for path in paths:
            path = path.strip('"')
            self.assertTrue(path.startswith("/") or path in ("sid-launcher.sh", f"{build.APP_ID}.metainfo.xml"), path)
        self.assertIn('path: "/build/folder/SID-linux"', rendered)
        self.assertIn('path: "sid-launcher.sh"', rendered)
        self.assertIn(f'path: "{build.APP_ID}.metainfo.xml"', rendered)
        self.assertIn(f'path: "{build.ICON_DIR}/AppIcon-16.png"', rendered.replace(
            str(build.ICON_DIR.resolve()), str(build.ICON_DIR)))
        self.assertNotIn("../", rendered.split("modules:")[1].split("# What works")[0].replace("# ", ""))
        if yaml is not None:
            self.assertEqual(yaml.safe_load(rendered)["app-id"], build.APP_ID)

    def test_the_commands(self):
        command = build.flatpak_builder_command("flatpak-builder", Path("/w/m.yml"), Path("/w/b"), Path("/w/r"), "arm64")
        self.assertEqual(command[0], "flatpak-builder")
        self.assertIn("--arch=aarch64", command)
        self.assertIn("--install-deps-from=flathub", command)
        self.assertIn("--repo=/w/r", command)
        self.assertEqual(command[-2:], ["/w/b", "/w/m.yml"])
        bundle = build.flatpak_bundle_command("flatpak", Path("/w/r"), Path("/w/o.flatpak"), "x86_64")
        self.assertEqual(bundle[:3], ["flatpak", "build-bundle", "--arch=x86_64"])
        self.assertEqual(bundle[-3:], ["/w/o.flatpak", build.APP_ID, build.FLATPAK_BRANCH])


class AppDirTests(unittest.TestCase):
    def test_the_layout(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            source = fake_source(folder)
            appdir = folder / "Sid.AppDir"
            icons = fake_icons(folder)
            made = build.stage_appdir(source, appdir, version="0.1.0", date="2026-12-06", icon_dir=icons)
            application = appdir / "usr" / "lib" / "sid"
            self.assertTrue((application / "sid").is_file())
            self.assertTrue((application / "libcef.so").is_file())
            self.assertTrue((application / ".sid-package").is_file())
            self.assertTrue((application / "locales" / "ko.pak").is_file())
            self.assertFalse((application / "chrome-sandbox").exists())
            self.assertTrue((source / "chrome-sandbox").exists(), "the source folder is not changed")
            self.assertEqual(os.readlink(appdir / "usr" / "bin" / "sid"), "../lib/sid/sid")
            self.assertTrue((appdir / "usr" / "bin" / "sid").exists())
            apprun = appdir / "AppRun"
            self.assertTrue(apprun.stat().st_mode & stat.S_IXUSR)
            self.assertEqual(apprun.read_text(), build.APPRUN_FILE.read_text())
            self.assertEqual(os.readlink(appdir / ".DirIcon"), f"{build.APP_ID}.png")
            self.assertEqual((appdir / f"{build.APP_ID}.png").read_bytes(), PNG + b"256")
            for size in build.ICON_SIZES:
                icon = appdir / "usr" / "share" / "icons" / "hicolor" / f"{size}x{size}" / "apps" / f"{build.APP_ID}.png"
                self.assertEqual(icon.read_bytes(), PNG + str(size).encode())
            for entry in (appdir / build.DESKTOP_ID, appdir / "usr" / "share" / "applications" / build.DESKTOP_ID):
                text = entry.read_text(encoding="utf-8")
                self.assertNotIn("TryExec", text)
                self.assertIn("X-AppImage-Version=0.1.0", text)
            metainfo = appdir / "usr" / "share" / "metainfo" / f"{build.APP_ID}.metainfo.xml"
            self.assertIn('<release version="0.1.0" date="2026-12-06"/>', metainfo.read_text(encoding="utf-8"))
            for name in ("AppRun", build.DESKTOP_ID, f"{build.APP_ID}.png", ".DirIcon", "usr/lib/sid", "usr/bin/sid"):
                self.assertIn(name, made)
            with self.assertRaises(FileExistsError):
                build.stage_appdir(source, appdir, version="0.1.0", date="2026-12-06", icon_dir=icons)

    def test_apprun_keeps_the_sandbox_and_finds_the_libraries(self):
        text = build.APPRUN_FILE.read_text()
        self.assertTrue(text.startswith("#!/bin/sh\n"))
        self.assertIn('exec "$APP/sid" "$@"', text)
        self.assertIn("LD_LIBRARY_PATH", text)
        self.assertIn("usr/lib/sid", text)


class PlanTests(unittest.TestCase):
    def test_every_target_names_its_file_and_tool(self):
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "dist"
            for target, tool in (("appimage", "appimagetool"), ("deb", "nfpm"), ("rpm", "nfpm"),
                                 ("flatpak", "flatpak-builder")):
                lines = build.plan(target, source=Path(folder) / "none", version="1.0.0", arch="x86_64",
                                   output_dir=output, sign=True)
                text = "\n".join(lines)
                self.assertIn(str(output / build.artifact_name(target, "x86_64")), lines[0])
                self.assertIn(tool, text)
                self.assertIn("sign_gpg", text)
                self.assertIn("SHA256SUMS", text)
            self.assertFalse(output.exists(), "a plan writes nothing")

    def test_a_tool_can_be_chosen(self):
        lines = build.plan("deb", source=Path("/none"), version="1.0.0", arch="x86_64", output_dir=Path("/out"),
                           sign=False, tools={"nfpm": "/opt/nfpm"})
        self.assertIn("/opt/nfpm package", "\n".join(lines))
        self.assertNotIn("sign_gpg", "\n".join(lines))
        self.assertEqual(build.find_tool("nfpm", None, {"NFPM": "/env/nfpm"}), "/env/nfpm")
        self.assertEqual(build.find_tool("nfpm", "/arg/nfpm", {"NFPM": "/env/nfpm"}), "/arg/nfpm")
        self.assertEqual(build.find_tool("nfpm", None, {}), "nfpm")

    def test_the_dry_run_prints_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / "dist"
            printed = io.StringIO()
            with redirect_stdout(printed):
                code = build.main(["all", "--dry-run", "--version", "2.0.0", "--arch", "aarch64",
                                   "--source", str(Path(folder) / "nowhere"), "--output-dir", str(output)])
            self.assertEqual(code, 0)
            for target in build.TARGETS:
                self.assertIn(f"== {target}:", printed.getvalue())
            self.assertIn("SID-linux-arm64.rpm", printed.getvalue())
            self.assertFalse(output.exists())
            self.assertEqual(list(Path(folder).iterdir()), [])

    def test_a_bad_architecture_or_version_is_a_usage_error(self):
        for arguments in (["deb", "--dry-run", "--arch", "sparc"], ["deb", "--dry-run", "--version", "x"]):
            with self.assertRaises(SystemExit) as stopped, redirect_stdout(io.StringIO()), \
                    mock.patch("sys.stderr", new_callable=io.StringIO):
                build.main(arguments)
            self.assertEqual(stopped.exception.code, 2)

    def test_a_missing_folder_or_tool_is_said_plainly(self):
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(SystemExit) as stopped:
                build.main(["deb", "--source", str(Path(folder) / "nowhere"), "--output-dir", str(Path(folder) / "o")])
            self.assertIn("python3 packaging/build.py", str(stopped.exception))
            with self.assertRaises(SystemExit) as stopped:
                build.require_tool("nfpm", "/definitely/not/a/tool")
            self.assertIn("goreleaser/nfpm", str(stopped.exception))


class SigningTests(unittest.TestCase):
    def test_without_the_module_or_function_the_build_goes_on(self):
        with mock.patch.object(build, "load_sign_module", return_value=None):
            self.assertIn("does not exist yet", build.sign_files([Path("x")]))
        empty = types.SimpleNamespace()
        self.assertIn("no sign_gpg() function", build.sign_files([Path("x")], empty))

    def test_the_hook_gets_the_paths_and_says_what_it_did(self):
        seen = []

        def signed(paths):
            seen.append(paths)
            return True

        module = types.SimpleNamespace(sign_gpg=signed)
        self.assertEqual(build.sign_files([Path("/o/a.deb"), Path("/o/b.rpm")], module), "signed")
        self.assertEqual(seen, [["/o/a.deb", "/o/b.rpm"]])
        module = types.SimpleNamespace(sign_gpg=lambda paths: False)
        self.assertTrue(build.sign_files([Path("a")], module).startswith("not signed: no GPG key"))


class FinishTests(unittest.TestCase):
    def test_a_package_is_moved_signed_and_listed_in_the_checksums(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            built = folder / "work" / "SID-linux-x86_64.deb"
            built.parent.mkdir()
            built.write_bytes(b"deb")
            output = folder / "dist"
            output.mkdir()
            (output / "SID-linux-x86_64.tar.gz").write_bytes(b"tar")
            (output / "SHA256SUMS").write_text("stale\n")
            (output / "SHA256SUMS.sig").write_bytes(b"old signature")
            with mock.patch.object(build, "write_checksums", wraps=build.write_checksums) as written:
                destination = build.finish(built, output, sign=False)
            written.assert_called_once()
            self.assertEqual(destination, output / "SID-linux-x86_64.deb")
            self.assertFalse(built.exists())
            sums = (output / "SHA256SUMS").read_text()
            self.assertIn("SID-linux-x86_64.deb", sums)
            self.assertIn("SID-linux-x86_64.tar.gz", sums)
            self.assertNotIn("stale", sums)

    def test_without_a_checksum_file_none_is_made(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            built = folder / "a.deb"
            built.write_bytes(b"x")
            build.finish(built, folder / "dist", sign=False)
            self.assertFalse((folder / "dist" / "SHA256SUMS").exists())


class FakeToolRunTests(unittest.TestCase):
    """The whole build functions, run with stand-ins for the tools: they prove the wiring, not the tools."""

    def test_nfpm_is_called_with_a_config_that_parses_and_the_package_is_collected(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            source = fake_source(folder)
            log = folder / "log"
            tool = fake_tool(folder, "nfpm", f'''
cp "$5" "{log}"
for last; do :; done
printf package > "$last"
''')
            with mock.patch.object(build, "SCRIPTS_DIR", build.SCRIPTS_DIR):
                destination = build.build_nfpm("deb", source=source, version="0.3.0", arch="x86_64",
                                               output_dir=folder / "dist", tool=str(tool), sign=False)
            self.assertEqual(destination, folder / "dist" / "SID-linux-x86_64.deb")
            self.assertEqual(destination.read_text(), "package")
            config = log.read_text()
            self.assertIn('version: "0.3.0"', config)
            self.assertIn(str(source / "chrome-sandbox"), config)
            if yaml is not None:
                parsed = yaml.safe_load(config)
                metainfo = next(entry for entry in parsed["contents"]
                                if entry["dst"].endswith(".metainfo.xml"))
                self.assertEqual(metainfo["src"].rsplit("/", 1)[-1], f"{build.APP_ID}.metainfo.xml")

    def test_appimagetool_is_called_with_an_appdir_and_the_environment(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            source = fake_source(folder)
            log = folder / "log"
            tool = fake_tool(folder, "appimagetool", f'''
for last; do :; done
printf '%s %s %s\\n' "$ARCH" "$APPIMAGE_EXTRACT_AND_RUN" "$#" > "{log}"
for argument; do case "$argument" in */Sid.AppDir) test -x "$argument/AppRun" && echo appdir-ok >> "{log}" ;; esac; done
printf appimage > "$last"
''')
            destination = build.build_appimage(source=source, version="0.3.0", arch="arm64",
                                               output_dir=folder / "dist", tool=str(tool), sign=False, appstream=True)
            self.assertEqual(destination, folder / "dist" / "SID-linux-arm64.AppImage")
            self.assertTrue(destination.stat().st_mode & stat.S_IXUSR)
            self.assertEqual(log.read_text().split(), ["aarch64", "1", "2", "appdir-ok"])

    def test_flatpak_builder_and_flatpak_are_called_in_order(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            source = fake_source(folder)
            log = folder / "log"
            tool = fake_tool(folder, "flatpak-builder", f'''
echo "builder $*" >> "{log}"
for last; do :; done
cp "$last" "{folder}/manifest.copy"
''')
            flatpak = fake_tool(folder, "flatpak", f'''
echo "flatpak $*" >> "{log}"
for last; do :; done
for argument; do case "$argument" in *.flatpak) printf bundle > "$argument" ;; esac; done
''')
            with mock.patch.dict(os.environ, {"PATH": f"{folder}{os.pathsep}{os.environ['PATH']}"}):
                destination = build.build_flatpak(source=source, version="0.3.0", arch="x86_64",
                                                  output_dir=folder / "dist", tool=str(tool), sign=False)
            self.assertEqual(destination.read_text(), "bundle")
            lines = log.read_text().splitlines()
            self.assertTrue(lines[0].startswith("builder --force-clean --user"))
            self.assertTrue(lines[1].startswith("flatpak build-bundle"))
            manifest = (folder / "manifest.copy").read_text()
            self.assertIn(f'path: "{source.resolve()}"', manifest)
            self.assertIn('path: "sid-launcher.sh"', manifest)


if __name__ == "__main__":
    unittest.main()

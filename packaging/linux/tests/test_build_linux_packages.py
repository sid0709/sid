"""build_linux.py: the nfpm and Flatpak files it writes and the AppDir (split out of test_build_linux.py)."""

import os
import re
import stat
import tempfile
import unittest
from pathlib import Path

from build_linux_support import PNG, build, fake_icons, fake_source, yaml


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


if __name__ == "__main__":
    unittest.main()

"""build_linux.py: the dry run, signing, finishing and the whole build functions with stand-in tools (split out of test_build_linux.py)."""

import io
import os
import stat
import tempfile
import types
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

from build_linux_support import build, fake_source, fake_tool, yaml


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

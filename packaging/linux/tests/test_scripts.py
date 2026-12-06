"""The shell scripts and the AppArmor profiles: syntax, and what they do in a scratch root or home."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import build_linux as build  # noqa: E402

SH = shutil.which("sh")
HERE = build.HERE
SCRIPTS = (
    HERE / "install-user.sh",
    HERE / "scripts" / "postinst.sh",
    HERE / "scripts" / "postrm.sh",
    HERE / "scripts" / "prerm.sh",
    HERE / "appimage" / "AppRun",
    HERE / "flatpak" / "sid-launcher.sh",
)


def run(script, *arguments, env=None):
    environment = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}
    environment.update(env or {})
    return subprocess.run([SH, str(script), *arguments], capture_output=True, text=True, env=environment)


@unittest.skipIf(SH is None, "no sh")
class SyntaxTests(unittest.TestCase):
    def test_every_script_parses_and_starts_with_a_shebang(self):
        for script in SCRIPTS:
            with self.subTest(script=script.name):
                self.assertEqual(script.read_text().splitlines()[0], "#!/bin/sh")
                result = subprocess.run([SH, "-n", str(script)], capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertTrue(os.access(script, os.X_OK), f"{script} is not executable")

    @unittest.skipUnless(shutil.which("shellcheck"), "shellcheck is not installed")
    def test_shellcheck_is_clean(self):
        for script in SCRIPTS:
            with self.subTest(script=script.name):
                result = subprocess.run(["shellcheck", "-s", "sh", str(script)], capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stdout)


@unittest.skipIf(SH is None, "no sh")
class PackageScriptTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.env = {"SID_PKG_ROOT": str(self.root)}
        profile = self.root / "usr" / "share" / "sid-browser" / "apparmor" / "sid"
        profile.parent.mkdir(parents=True)
        shutil.copy2(build.APPARMOR_PROFILE, profile)
        (self.root / "opt" / "sid").mkdir(parents=True)
        (self.root / "opt" / "sid" / "chrome-sandbox").write_bytes(b"helper")
        (self.root / "etc" / "apparmor.d").mkdir(parents=True)

    def installed_profile(self):
        return self.root / "etc" / "apparmor.d" / "sid"

    def test_the_profile_is_installed_only_where_apparmor_4_exists(self):
        result = run(HERE / "scripts" / "postinst.sh", "configure", env=self.env)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.installed_profile().exists())
        (self.root / "etc" / "apparmor.d" / "abi").mkdir()
        (self.root / "etc" / "apparmor.d" / "abi" / "4.0").write_text("abi\n")
        result = run(HERE / "scripts" / "postinst.sh", "configure", env=self.env)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.installed_profile().read_text(), build.APPARMOR_PROFILE.read_text())

    def test_postinst_never_fails_even_when_nothing_is_there(self):
        with tempfile.TemporaryDirectory() as empty:
            for arguments in (("configure",), ("1",), ("2",), ()):
                result = run(HERE / "scripts" / "postinst.sh", *arguments, env={"SID_PKG_ROOT": empty})
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_postrm_removes_the_profile_only_on_a_real_removal(self):
        for argument in ("upgrade", "1", "abort-install", "failed-upgrade"):
            self.installed_profile().write_text("profile")
            self.assertEqual(run(HERE / "scripts" / "postrm.sh", argument, env=self.env).returncode, 0)
            self.assertTrue(self.installed_profile().exists(), argument)
        for argument in ("remove", "purge", "0"):
            self.installed_profile().write_text("profile")
            self.assertEqual(run(HERE / "scripts" / "postrm.sh", argument, env=self.env).returncode, 0)
            self.assertFalse(self.installed_profile().exists(), argument)

    def test_prerm_never_fails(self):
        for argument in ("remove", "upgrade", "0", "1", ""):
            self.assertEqual(run(HERE / "scripts" / "prerm.sh", argument, env=self.env).returncode, 0)

    def test_the_scripts_do_not_touch_the_real_system_in_a_scratch_root(self):
        # With SID_PKG_ROOT set, the scripts must not call the system's tools: a PATH with nothing in it
        # still ends in status 0, which would not be so if they needed a tool.
        for script in ("postinst.sh", "postrm.sh", "prerm.sh"):
            result = subprocess.run([SH, str(HERE / "scripts" / script), "remove"], capture_output=True, text=True,
                                    env={"PATH": "", "SID_PKG_ROOT": str(self.root)})
            self.assertEqual(result.returncode, 0, result.stderr)


class ProfileTests(unittest.TestCase):
    def test_the_deb_profile_allows_user_namespaces_for_the_installed_binary_only(self):
        text = build.APPARMOR_PROFILE.read_text()
        code = [line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("#")]
        self.assertEqual(code[0], "abi <abi/4.0>,")
        self.assertIn("profile sid /opt/sid/sid flags=(unconfined) {", code)
        self.assertIn("userns,", code)
        self.assertEqual(code[-1], "}")
        self.assertFalse([line for line in code if line.startswith(("/", "network", "capability", "file"))],
                         "the profile only allows user namespaces and confines nothing")

    def test_the_appimage_example_names_the_mount_and_warns_against_no_sandbox(self):
        text = (HERE / "apparmor" / "sid-appimage.example").read_text()
        self.assertIn("profile sid-appimage /tmp/.mount_*/usr/lib/sid/sid flags=(unconfined) {", text)
        self.assertIn("userns,", text)
        self.assertIn("Do not start Sid with --no-sandbox", text)

    def test_the_profile_path_is_where_the_packages_install_sid(self):
        self.assertIn(f"profile sid {build.INSTALL_DIR}/{build.BINARY} ", build.APPARMOR_PROFILE.read_text())


@unittest.skipIf(SH is None, "no sh")
class InstallUserTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.data = self.root / "data"
        self.env = {"HOME": str(self.root / "home"), "XDG_DATA_HOME": str(self.data)}

    def app(self, name="SID-linux"):
        folder = self.root / name
        folder.mkdir()
        (folder / "sid").write_text("#!/bin/sh\n")
        (folder / "sid").chmod(0o755)
        return folder

    def desktop(self):
        return self.data / "applications" / build.DESKTOP_ID

    def test_install_writes_an_entry_with_the_absolute_path_and_the_icons(self):
        folder = self.app()
        result = run(HERE / "install-user.sh", "--app-dir", str(folder), env=self.env)
        self.assertEqual(result.returncode, 0, result.stderr)
        text = self.desktop().read_text(encoding="utf-8")
        real = folder  # the script keeps the path as given (pwd, not pwd -P): symlinks stay as the person made them
        self.assertIn(f'Exec="{real}/sid" %U', text)
        self.assertIn(f"TryExec={real}/sid", text)
        self.assertIn(f'Exec="{real}/sid" --new-window', text)
        self.assertIn(f'Exec="{real}/sid" --new-private-window', text)
        self.assertNotIn("Exec=sid", text)
        self.assertIn("MimeType=text/html;application/xhtml+xml;x-scheme-handler/http;x-scheme-handler/https;", text)
        self.assertIn("웹 브라우저", text)
        for size in build.ICON_SIZES:
            icon = self.data / "icons" / "hicolor" / f"{size}x{size}" / "apps" / f"{build.APP_ID}.png"
            self.assertEqual(icon.read_bytes(), (build.ICON_DIR / f"AppIcon-{size}.png").read_bytes())
        self.assertEqual(oct(self.desktop().stat().st_mode & 0o777), "0o644")

    def test_install_again_replaces_and_uninstall_removes_only_what_it_made(self):
        folder = self.app()
        other = self.data / "applications" / "other.desktop"
        other.parent.mkdir(parents=True)
        other.write_text("keep")
        for _ in range(2):
            self.assertEqual(run(HERE / "install-user.sh", "--app-dir", str(folder), env=self.env).returncode, 0)
        self.assertTrue(self.desktop().is_file())
        result = run(HERE / "install-user.sh", "--uninstall", env=self.env)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(self.desktop().exists())
        self.assertFalse(list((self.data / "icons").rglob(f"{build.APP_ID}.png")))
        self.assertEqual(other.read_text(), "keep")
        self.assertTrue((folder / "sid").exists(), "Sid's own folder is left alone")

    def test_a_folder_with_a_space_is_quoted(self):
        folder = self.app("my SID-linux")
        self.assertEqual(run(HERE / "install-user.sh", "--app-dir", str(folder), env=self.env).returncode, 0)
        self.assertIn(f'Exec="{folder}/sid" %U', self.desktop().read_text(encoding="utf-8"))

    def test_a_path_a_desktop_entry_cannot_hold_is_refused(self):
        for name in ('quote"', "percent%", "dollar$", "back`tick"):
            with self.subTest(name=name):
                folder = self.app(name)
                result = run(HERE / "install-user.sh", "--app-dir", str(folder), env=self.env)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("cannot hold safely", result.stderr)
                self.assertFalse(self.desktop().exists())

    def test_a_missing_or_wrong_folder_is_said_plainly(self):
        result = run(HERE / "install-user.sh", "--app-dir", str(self.root / "nowhere"), env=self.env)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("is not a folder", result.stderr)
        empty = self.root / "empty"
        empty.mkdir()
        result = run(HERE / "install-user.sh", "--app-dir", str(empty), env=self.env)
        self.assertIn("missing or not executable", result.stderr)
        result = run(HERE / "install-user.sh", "--bogus", env=self.env)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unknown argument", result.stderr)

    def test_help_prints_the_header(self):
        result = run(HERE / "install-user.sh", "--help", env=self.env)
        self.assertEqual(result.returncode, 0)
        self.assertIn("--uninstall", result.stdout)


if __name__ == "__main__":
    unittest.main()

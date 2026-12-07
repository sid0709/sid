"""Tests of packaging/cross_check.py: the commands it builds and the environment it sets. Nothing runs cargo."""
import importlib.util
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SPEC = importlib.util.spec_from_file_location("sid_cross_check", ROOT / "packaging" / "cross_check.py")
cross_check = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = cross_check
SPEC.loader.exec_module(cross_check)


class CommandTests(unittest.TestCase):
    def test_a_check_names_its_package_target_and_features(self):
        command = cross_check.cargo_command("engine-cef", "x86_64-unknown-linux-gnu", features=["check-only"])
        self.assertEqual(
            command,
            ["cargo", "check", "-p", "engine-cef", "--target", "x86_64-unknown-linux-gnu",
             "--features", "check-only", "--offline"],
        )

    def test_the_test_targets_come_before_the_features(self):
        command = cross_check.cargo_command("desktop", "x86_64-pc-windows-gnu", tests=True,
                                            features=["engine-cef/check-only"], offline=False)
        self.assertIn("--tests", command)
        self.assertNotIn("--offline", command)

    def test_every_group_checks_both_systems(self):
        everything = cross_check.checks("all")
        targets = {target for _, target, _ in everything}
        self.assertEqual(targets, {cross_check.WINDOWS_TARGET, cross_check.LINUX_TARGET, "x86_64-pc-windows-msvc"})
        names = [name for name, _, _ in everything]
        self.assertEqual(len(names), len(set(names)))
        for name, target, command in everything:
            self.assertIn(target, command, name)

    def test_desktop_is_checked_with_the_engine_stubs_and_its_tests(self):
        for name, _, command in cross_check.checks("desktop"):
            self.assertIn("engine-cef/check-only", command, name)
            self.assertIn("--tests", command, name)


class EnvironmentTests(unittest.TestCase):
    def test_linux_gets_the_stand_in_compiler_for_c_and_c_plus_plus(self):
        env = cross_check.environment(cross_check.LINUX_TARGET, fake_cc=Path("/tmp/fake-cc.sh"), base={})
        self.assertEqual(env["CC_x86_64_unknown_linux_gnu"], "/tmp/fake-cc.sh")
        self.assertEqual(env["CXX_x86_64_unknown_linux_gnu"], "/tmp/fake-cc.sh")
        self.assertEqual(env["AR_x86_64_unknown_linux_gnu"], "true")

    def test_windows_uses_mingw_when_it_is_given(self):
        env = cross_check.environment(cross_check.WINDOWS_TARGET, mingw="/opt/mingw/bin/x86_64-w64-mingw32-gcc", base={})
        self.assertEqual(env["CC_x86_64_pc_windows_gnu"], "/opt/mingw/bin/x86_64-w64-mingw32-gcc")
        self.assertEqual(env["AR_x86_64_pc_windows_gnu"], "/opt/mingw/bin/x86_64-w64-mingw32-ar")

    def test_the_other_variables_are_kept_and_the_base_is_not_changed(self):
        base = {"PATH": "/usr/bin"}
        env = cross_check.environment(cross_check.LINUX_TARGET, fake_cc=Path("/x"), base=base)
        self.assertEqual(env["PATH"], "/usr/bin")
        self.assertEqual(base, {"PATH": "/usr/bin"})

    def test_the_stand_in_compiler_creates_the_object_file_it_is_asked_for(self):
        import os
        import subprocess
        import tempfile

        with tempfile.TemporaryDirectory() as folder:
            script = Path(folder) / "fake-cc.sh"
            script.write_text(cross_check.FAKE_CC)
            script.chmod(0o755)
            target = Path(folder) / "out.o"
            result = subprocess.run([str(script), "-c", "a.c", "-o", str(target)], capture_output=True, text=True)
            self.assertEqual(result.returncode, 0)
            self.assertTrue(target.exists())
            version = subprocess.run([str(script), "--version"], capture_output=True, text=True)
            self.assertIn("fake-cc", version.stdout)
            self.assertTrue(os.access(script, os.X_OK))


if __name__ == "__main__":
    unittest.main()

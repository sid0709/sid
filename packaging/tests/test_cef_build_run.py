"""packaging/cef-build/build.py: state, running a command and the command line (split out of test_cef_build.py)."""

import io
import os
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

from cef_build_support import FULL, cef


class StateAndRunTests(unittest.TestCase):
    def context(self, folder, **changes):
        options = cef.Options(work_dir=Path(folder) / "work", install_root=Path(folder) / "root", **changes)
        host = cef.host_for("Darwin", "arm64")
        pins = cef.Pins(FULL)
        resources = cef.plan_resources(8, 16.0, options.profile)
        pgo = options.profile == "official"
        return cef.Context(options, host, pins, resources, cef.gn_args(options.profile, host, resources, pgo), pgo)

    @unittest.skipUnless(os.name == "nt", "the lock on the work folder is Windows'")
    def test_a_second_build_in_the_same_work_folder_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder) / "work"
            with cef.one_build_at_a_time(work):
                with self.assertRaises(cef.Failure):
                    with cef.one_build_at_a_time(work):
                        pass
            with cef.one_build_at_a_time(work):  # free again once the first has ended
                pass

    def test_state_is_kept_between_runs(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "state.json"
            state = cef.State(path)
            state.mark("update", "done", fingerprint="abc")
            again = cef.State(path)
            self.assertEqual(again.stage("update")["status"], "done")
            self.assertEqual(again.stage("build"), {})

    def test_a_finished_stage_is_skipped_until_its_settings_change(self):
        with tempfile.TemporaryDirectory() as folder:
            ctx = self.context(folder)
            state = cef.State(ctx.state_file)
            state.mark("update", "done", fingerprint=cef.fingerprint(ctx, "update"))
            state.mark("build", "done", fingerprint=cef.fingerprint(ctx, "build"))
            self.assertFalse(cef.should_run(ctx, state, "update", False))
            self.assertFalse(cef.should_run(ctx, state, "build", False))
            self.assertTrue(cef.should_run(ctx, state, "build", True))  # an earlier stage ran in this run
            fast = self.context(folder, profile="fast")
            self.assertTrue(cef.should_run(fast, state, "build", False))  # other GN arguments
            redo = self.context(folder, redo=["update"])
            self.assertTrue(cef.should_run(redo, state, "update", False))
            only = self.context(folder, only=["verify"])
            self.assertFalse(cef.should_run(only, state, "build", False))
            self.assertTrue(cef.should_run(only, state, "verify", False))

    def test_the_stages_have_their_commands(self):
        with tempfile.TemporaryDirectory() as folder:
            ctx = self.context(folder)
            update = cef.stage_steps(ctx, "update")[0]
            self.assertIn("--branch=8127", update.argv)
            self.assertIn("--checkout=8900448", update.argv)
            self.assertIn("--no-chromium-history", update.argv)
            self.assertIn("--with-pgo-profiles", update.argv)
            self.assertIn("--arm64-build", update.argv)
            self.assertNotIn("--force-build", update.argv)
            build = cef.stage_steps(ctx, "build")[0]
            self.assertEqual(build.argv[:3], ["autoninja", "-j", "6"])
            self.assertEqual(build.argv[-1], "cefclient")
            self.assertEqual(build.argv[4], "out/Release_GN_arm64")
            distrib = cef.stage_steps(ctx, "distrib")[0]
            self.assertIn("--minimal", distrib.argv)
            self.assertIn("--no-symbols", distrib.argv)
            self.assertEqual(distrib.env["CEF_ARCHIVE_FORMAT"], "tar.bz2")
            self.assertIn("proprietary_codecs=true", distrib.env["GN_DEFINES"])
            fast = self.context(folder, profile="fast")
            self.assertNotIn("--with-pgo-profiles", cef.stage_steps(fast, "update")[0].argv)

    def test_windows_and_linux_plans_name_their_own_tools_and_targets(self):
        with tempfile.TemporaryDirectory() as folder:
            for system, machine, target, tool, env_name in (("Windows", "AMD64", "bootstrapc", "autoninja.bat", "DEPOT_TOOLS_WIN_TOOLCHAIN"),
                                                            ("Linux", "x86_64", "chrome_sandbox", "autoninja", "CEF_INSTALL_SYSROOT")):
                options = cef.Options(work_dir=Path(folder) / "work", install_root=Path(folder) / "root")
                host = cef.host_for(system, machine)
                resources = cef.plan_resources(16, 32.0, "official")
                ctx = cef.Context(options, host, cef.Pins(FULL), resources, cef.gn_args("official", host, resources), True)
                build = cef.stage_steps(ctx, "build")[0]
                self.assertEqual(build.argv[0], tool)
                self.assertIn(target, build.argv)
                self.assertIn(env_name, ctx.environment())
                self.assertEqual(ctx.environment()["GN_OUT_CONFIGS"], "Release_GN_x64")
                self.assertIn("--x64-build", cef.stage_steps(ctx, "update")[0].argv)
                self.assertEqual(ctx.sdk_dir.name, host.sdk_dir)
            self.assertEqual(cef.stage_steps(ctx, "sync")[0].argv[0], "gclient")
            win = cef.host_for("Windows", "AMD64")
            self.assertEqual(cef.gclient_name(win), "gclient.bat")

    def test_the_preflight_of_every_system_runs_and_says_what_that_system_needs(self):
        with tempfile.TemporaryDirectory() as folder:
            for system, machine, needle in (("Windows", "AMD64", "Visual Studio"), ("Linux", "x86_64", "install-build-deps"),
                                            ("Darwin", "arm64", "Xcode")):
                options = cef.Options(work_dir=Path(folder) / "work", install_root=Path(folder) / "root")
                host = cef.host_for(system, machine)
                resources = cef.plan_resources(8, 16.0, "official")
                ctx = cef.Context(options, host, cef.Pins(FULL), resources, cef.gn_args("official", host, resources), True)
                checks = cef.preflight_checks(ctx, offline=True)
                text = " ".join(check.text for check in checks)
                self.assertIn(needle, text)
                self.assertTrue(all(check.level in ("ok", "warn", "fail", "info") for check in checks))

    def test_a_step_runs_logs_and_reports_failure(self):
        with tempfile.TemporaryDirectory() as folder:
            ctx = self.context(folder)
            log = Path(folder) / "logs" / "t.log"
            ok = cef.Step("test", "say hello", [__import__("sys").executable, "-c", "print('[3/10] hi')"], Path(folder))
            said = []
            cef.run_step(ctx, ok, log, say=said.append)
            self.assertIn("[3/10] hi", log.read_text())
            bad = cef.Step("test", "fail", [__import__("sys").executable, "-c", "import sys; print('boom'); sys.exit(3)"], Path(folder))
            with self.assertRaises(cef.Failure):
                cef.run_step(ctx, bad, log, say=said.append)
            self.assertTrue(any("boom" in line for line in said))

    def test_a_retried_step_tries_again(self):
        with tempfile.TemporaryDirectory() as folder:
            ctx = self.context(folder)
            marker = Path(folder) / "marker"
            script = ("import pathlib, sys\np = pathlib.Path(sys.argv[1])\n"
                      "if p.exists():\n    sys.exit(0)\np.write_text('x')\nsys.exit(1)\n")
            step = cef.Step("test", "flaky", [__import__("sys").executable, "-c", script, str(marker)], Path(folder), retries=1)
            with mock.patch.object(cef.time, "sleep") as slept:
                cef.run_step(ctx, step, Path(folder) / "t.log", say=lambda text: None)
            slept.assert_called_once()

    def test_clean_refuses_a_folder_it_did_not_make(self):
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(SystemExit):
                cef.command_clean(Path(folder), True, say=lambda text: None)
            (Path(folder) / cef.MARKER).write_text("x")
            self.assertEqual(cef.command_clean(Path(folder), True, say=lambda text: None), 0)
            self.assertFalse(Path(folder).exists())


class CommandLineTests(unittest.TestCase):
    def run_main(self, *argv):
        out = io.StringIO()
        with redirect_stdout(out):
            code = cef.main(list(argv))
        return code, out.getvalue()

    def test_dry_run_prints_every_stage_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder) / "work"
            code, text = self.run_main("--dry-run", "--cef-version", FULL, "--work-dir", str(work),
                                       "--install-root", str(Path(folder) / "root"))
            self.assertEqual(code, 0)
            for stage in cef.STAGES:
                self.assertIn(f"[{stage}]", text)
            self.assertIn("Dry run: nothing was changed.", text)
            self.assertIn("--branch=8127", text)
            self.assertIn("proprietary_codecs=true", text)
            self.assertFalse(work.exists())

    def test_the_fast_profile_shows_in_the_plan(self):
        with tempfile.TemporaryDirectory() as folder:
            code, text = self.run_main("--dry-run", "--profile", "fast", "--cef-version", FULL, "--work-dir", str(Path(folder) / "w"),
                                       "--install-root", str(Path(folder) / "r"))
            self.assertIn("profile fast", text)
            self.assertIn("is_official_build=false", text)

    def test_version_prints_the_pins_and_the_release_tag_for_the_workflow(self):
        with tempfile.TemporaryDirectory() as folder:
            code, text = self.run_main("version", "--cef-version", FULL, "--install-root", folder)
        values = dict(line.split("=", 1) for line in text.splitlines())
        self.assertEqual(code, 0)
        self.assertEqual((values["short"], values["branch"], values["tag"]), ("158.0.7", "8127", "cef-158.0.7-codecs"))
        self.assertTrue(values["archive"].endswith("_minimal.tar.bz2"))

    def test_status_of_an_empty_work_folder(self):
        with tempfile.TemporaryDirectory() as folder:
            code, text = self.run_main("--status", "--work-dir", str(Path(folder) / "nothing"))
            self.assertEqual(code, 0)
            self.assertIn("No build in", text)


if __name__ == "__main__":
    unittest.main()

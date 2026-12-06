"""Sid's engine changes in the CEF build script: where files and patches are looked for, how they are put into the checkout, the check before
the download, hooks, and what happens when a patch changes."""
import json
import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from support import load

cef = load("cef_build_engine", "packaging/cef-build/build.py")
pipeline = load("cef_pipeline_stand_ins", "packaging/tests/test_cef_pipeline.py")
pcef = pipeline.cef  # the copy of build.py that the stand-in pipeline runs

FULL = "158.0.7+g8900448+chromium-158.0.8127.108"


def patch_text(file, old, new):
    return f"--- {file}\n+++ {file}\n@@ -1 +1 @@\n-{old}\n+{new}\n"


def make_engine(root):
    """An engine folder with two patches of every system, one of macOS's, one of Linux's, files, a header and a revision."""
    engine = Path(root) / "engine"
    for relative, text in {
        "patches/common/chromium/timezone.patch": patch_text("a.txt", "one", "two"),
        "patches/common/chromium/cores.patch": patch_text("b.txt", "one", "two"),
        "patches/common/cef/browser_client.patch": patch_text("c.txt", "one", "two"),
        "patches/macos/cef/mac_only.patch": patch_text("d.txt", "one", "two"),
        "patches/linux/cef/linux_only.patch": patch_text("e.txt", "one", "two"),
        "src/common/third_party/blink/sid_identity.cc": "// identity",
        "src/macos/cef/libcef/browser/sid/mac.mm": "// mac",
        "src/windows/cef/libcef/browser/sid/win.cc": "// win",
        "include/sid_engine.h": "// header",
        "REVISION": "7\n",
    }.items():
        path = engine / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    return engine


class FindingTests(unittest.TestCase):
    def test_patches_and_files_are_those_of_every_system_and_the_systems_own(self):
        with tempfile.TemporaryDirectory() as folder:
            engine = make_engine(folder)
            mac = cef.host_for("Darwin", "arm64")
            self.assertEqual([(kind, name) for kind, name, _ in cef.sid_patches(engine, mac)],
                             [("chromium", "cores.patch"), ("chromium", "timezone.patch"), ("cef", "browser_client.patch"), ("cef", "mac_only.patch")])
            linux = cef.host_for("Linux", "x86_64")
            self.assertIn(("cef", "linux_only.patch"), [(kind, name) for kind, name, _ in cef.sid_patches(engine, linux)])
            self.assertNotIn(("cef", "mac_only.patch"), [(kind, name) for kind, name, _ in cef.sid_patches(engine, linux)])
            destinations = [str(destination) for destination, _ in cef.sid_source_files(engine, mac)]
            self.assertEqual(destinations, ["cef/libcef/browser/sid/mac.mm", "cef/libcef/browser/sid/sid_engine.h", "third_party/blink/sid_identity.cc"])

    def test_a_patch_in_two_places_is_an_error(self):
        with tempfile.TemporaryDirectory() as folder:
            engine = make_engine(folder)
            duplicate = engine / "patches/macos/chromium/timezone.patch"
            duplicate.parent.mkdir(parents=True)
            duplicate.write_text("x")
            with self.assertRaises(cef.Failure):
                cef.sid_patches(engine, cef.host_for("Darwin", "arm64"))

    def test_nothing_in_the_folder_means_nothing_changes(self):
        with tempfile.TemporaryDirectory() as folder:
            options = cef.Options(work_dir=Path(folder) / "w", install_root=Path(folder) / "r", engine_dir=Path(folder) / "none")
            host = cef.host_for("Darwin", "arm64")
            resources = cef.plan_resources(8, 16.0, "official")
            ctx = cef.Context(options, host, cef.Pins(FULL), resources, cef.gn_args("official", host, resources), True)
            self.assertEqual(cef.engine_fingerprint(ctx), "")
            self.assertIsNone(cef.engine_summary(ctx))
            self.assertEqual(cef.stage_steps(ctx, "check"), [])

    def test_the_fingerprint_follows_the_patches_the_files_and_the_revision(self):
        with tempfile.TemporaryDirectory() as folder:
            engine = make_engine(folder)
            options = cef.Options(work_dir=Path(folder) / "w", install_root=Path(folder) / "r", engine_dir=engine)
            host = cef.host_for("Darwin", "arm64")
            resources = cef.plan_resources(8, 16.0, "official")
            ctx = cef.Context(options, host, cef.Pins(FULL), resources, cef.gn_args("official", host, resources), True)
            before = cef.engine_fingerprint(ctx)
            self.assertEqual(cef.engine_fingerprint(ctx), before)
            (engine / "patches/macos/cef/mac_only.patch").write_text(patch_text("d.txt", "one", "three"))
            changed = cef.engine_fingerprint(ctx)
            self.assertNotEqual(changed, before)
            (engine / "REVISION").write_text("8\n")
            self.assertNotEqual(cef.engine_fingerprint(ctx), changed)
            # Another system's patch does not matter to this one.
            again = cef.engine_fingerprint(ctx)
            (engine / "patches/linux/cef/linux_only.patch").write_text("changed")
            self.assertEqual(cef.engine_fingerprint(ctx), again)
            self.assertEqual(cef.engine_summary(ctx)["revision"], "8")


class PatchListTests(unittest.TestCase):
    def test_the_block_is_made_replaced_and_removed(self):
        base = "patches = [\n  {'name': 'cef_own'},\n]\n"
        first = cef.patch_config_with(base, [("sid_chromium_a", "chromium"), ("sid_cef_b", "cef")])
        self.assertIn("{'name': 'sid_chromium_a'},", first)
        self.assertIn("{'name': 'sid_cef_b', 'path': 'cef'},", first)
        self.assertTrue(first.startswith(base))
        second = cef.patch_config_with(first, [("sid_chromium_c", "chromium")])
        self.assertNotIn("sid_chromium_a", second)
        self.assertEqual(second.count("# BEGIN Sid"), 1)
        self.assertEqual(cef.patch_config_with(second, []), base)
        self.assertEqual(cef.patch_config_with(base, []), base)

    def test_registered_names(self):
        self.assertEqual(cef.registered_name("chromium", "timezone.patch"), "sid_chromium_timezone")
        self.assertEqual(cef.registered_name("cef", "browser_client.patch"), "sid_cef_browser_client")


class CheckoutTests(unittest.TestCase):
    """Against a stand-in checkout: a Chromium tree with files and a CEF patch folder."""

    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(__import__("shutil").rmtree, self.folder, True)
        root = Path(self.folder)
        self.engine = make_engine(root)
        options = cef.Options(work_dir=root / "work", install_root=root / "r", engine_dir=self.engine)
        host = cef.host_for("Darwin", "arm64")
        resources = cef.plan_resources(8, 16.0, "official")
        self.ctx = cef.Context(options, host, cef.Pins(FULL), resources, cef.gn_args("official", host, resources), True)
        (self.ctx.cef_src / "patch" / "patches").mkdir(parents=True)
        (self.ctx.cef_src / "patch" / "patch.cfg").write_text("patches = [\n  {'name': 'cef_own'},\n]\n")
        for name in ("a.txt", "b.txt"):
            (self.ctx.src / name).write_text("one\n")
        for name in ("c.txt", "d.txt"):
            (self.ctx.cef_src / name).write_text("one\n")

    def test_files_are_copied_once_and_only_when_they_change(self):
        said = []
        self.assertEqual(cef.copy_sid_files(self.ctx, said.append), 3)
        self.assertEqual((self.ctx.src / "third_party/blink/sid_identity.cc").read_text(), "// identity")
        self.assertTrue((self.ctx.src / "cef/libcef/browser/sid/sid_engine.h").is_file())
        self.assertEqual(cef.copy_sid_files(self.ctx, said.append), 0)
        before = (self.ctx.src / "third_party/blink/sid_identity.cc").stat().st_mtime_ns
        (self.engine / "src/common/third_party/blink/sid_identity.cc").write_text("// identity v2")
        self.assertEqual(cef.copy_sid_files(self.ctx, said.append), 1)
        self.assertGreaterEqual((self.ctx.src / "third_party/blink/sid_identity.cc").stat().st_mtime_ns, before)

    def test_patches_are_registered_after_cefs_own_and_a_removed_one_is_dropped(self):
        names = cef.register_sid_patches(self.ctx)
        self.assertEqual(names, ["sid_chromium_cores", "sid_chromium_timezone", "sid_cef_browser_client", "sid_cef_mac_only"])
        applied = self.ctx.cef_src / "patch" / "patches"
        self.assertTrue((applied / "sid_chromium_timezone.patch").is_file())
        config = (self.ctx.cef_src / "patch" / "patch.cfg").read_text()
        self.assertLess(config.index("cef_own"), config.index("sid_chromium_cores"))
        (self.engine / "patches/macos/cef/mac_only.patch").unlink()
        names = cef.register_sid_patches(self.ctx)
        self.assertNotIn("sid_cef_mac_only", names)
        self.assertFalse((applied / "sid_cef_mac_only.patch").exists())
        self.assertNotIn("sid_cef_mac_only", (self.ctx.cef_src / "patch" / "patch.cfg").read_text())

    def test_a_patch_that_changed_since_it_went_in_is_taken_back(self):
        cef.register_sid_patches(self.ctx)
        applied = self.ctx.cef_src / "patch" / "patches"
        # The patcher applied timezone (a.txt one -> two) and the mac patch (d.txt, in CEF's tree).
        subprocess.run(["git", "apply", "-p0"], cwd=str(self.ctx.src), input=(applied / "sid_chromium_timezone.patch").read_bytes(), check=True)
        subprocess.run(["git", "apply", "-p0"], cwd=str(self.ctx.cef_src), input=(applied / "sid_cef_mac_only.patch").read_bytes(), check=True)
        self.assertEqual((self.ctx.src / "a.txt").read_text(), "two\n")
        # Nothing changed: nothing is taken back.
        self.assertEqual(cef.take_back_changed_patches(self.ctx, lambda text: None), [])
        self.assertEqual((self.ctx.src / "a.txt").read_text(), "two\n")
        # A new text for the Chromium patch: the old one comes out, the file is as CEF left it.
        (self.engine / "patches/common/chromium/timezone.patch").write_text(patch_text("a.txt", "one", "three"))
        self.assertEqual(cef.take_back_changed_patches(self.ctx, lambda text: None), ["sid_chromium_timezone.patch"])
        self.assertEqual((self.ctx.src / "a.txt").read_text(), "one\n")
        self.assertEqual((self.ctx.cef_src / "d.txt").read_text(), "two\n")
        # A patch that left the engine comes out too, and a run that stopped after taking it back finds nothing to do again.
        (self.engine / "patches/macos/cef/mac_only.patch").unlink()
        self.assertEqual(cef.take_back_changed_patches(self.ctx, lambda text: None), ["sid_cef_mac_only.patch"])
        self.assertEqual((self.ctx.cef_src / "d.txt").read_text(), "one\n")
        self.assertEqual(cef.take_back_changed_patches(self.ctx, lambda text: None), [])

    def test_a_chromium_patch_that_shares_a_file_with_cefs_own_comes_out_every_time(self):
        applied = self.ctx.cef_src / "patch" / "patches"
        own = applied / "cef_own.patch"
        own.write_text(patch_text("a.txt", "zero", "one"))
        cef.register_sid_patches(self.ctx)
        subprocess.run(["git", "apply", "-p0"], cwd=str(self.ctx.src), input=(applied / "sid_chromium_timezone.patch").read_bytes(), check=True)
        self.assertEqual(cef.take_back_changed_patches(self.ctx, lambda text: None), ["sid_chromium_timezone.patch"])
        self.assertEqual((self.ctx.src / "a.txt").read_text(), "one\n")


class CompileFirstTests(unittest.TestCase):
    def test_object_files_of_sids_sources_are_chosen_from_ninjas_listing(self):
        listing = ("obj/cef/libcef/browser/sid/sid_window.o: CXX ../../cef/sid_window.cc\n"
                   "obj/base/other.o: CXX ../../base/other.cc\n"
                   "obj/components/x/timezone_override.o: CXX\n"
                   "gen/foo.h: stamp\n")
        self.assertEqual(cef.choose_early_targets(listing, {"sid_window", "timezone_override"}),
                         ["obj/cef/libcef/browser/sid/sid_window.o", "obj/components/x/timezone_override.o"])

    def test_the_names_are_sids_sources_and_the_files_its_patches_change(self):
        with tempfile.TemporaryDirectory() as folder:
            engine = make_engine(folder)
            (engine / "patches/common/chromium/cores.patch").write_text(
                "--- third_party/blink/renderer/core/frame/navigator_concurrent_hardware.cc\n+++ third_party/blink/renderer/core/frame/navigator_concurrent_hardware.cc\n@@ -1 +1 @@\n-a\n+b\n")
            options = cef.Options(work_dir=Path(folder) / "w", install_root=Path(folder) / "r", engine_dir=engine)
            host = cef.host_for("Darwin", "arm64")
            resources = cef.plan_resources(8, 16.0, "official")
            ctx = cef.Context(options, host, cef.Pins(FULL), resources, cef.gn_args("official", host, resources), True)
            self.assertEqual(cef.early_names(ctx), {"sid_identity", "mac", "navigator_concurrent_hardware"})


class PipelineWithEngineTests(pipeline.PipelineTests):
    """The whole run (the stand-in tools of test_cef_pipeline) with an engine folder: the check comes before any download, the files and
    patches go in after the sync, a hook is called around each stage, and a changed patch makes the later stages run again."""

    def setUp(self):
        super().setUp()
        self.engine = make_engine(self.folder)
        self.order = Path(self.folder) / "order.log"
        (self.engine / "check_patches.py").write_text(
            "import sys\nopen(%r, 'a').write('check ' + ' '.join(sys.argv[1:]) + '\\n')\nsys.exit(int(open(%r).read() or 0) if __import__('os').path.exists(%r) else 0)\n"
            % (str(self.order), str(Path(self.folder) / "check_result"), str(Path(self.folder) / "check_result")))
        (self.engine / "hooks.py").write_text(
            "def before(ctx, stage, say):\n    open(%r, 'a').write('before ' + stage + '\\n')\n\n\ndef after(ctx, stage, say):\n    open(%r, 'a').write('after ' + stage + '\\n')\n"
            % (str(self.order), str(self.order)))
        pcef._HOOKS.clear()

    def tearDown(self):
        pcef._HOOKS.clear()

    def test_the_engine_goes_in_between_the_sync_and_the_configure(self):
        ctx = self.context(engine_dir=self.engine)
        self.assertEqual(self.run_all(ctx), 0, "\n".join(self.lines))
        text = self.order.read_text()
        self.assertIn("check --cef-version 158.0.7+g8900448+chromium-158.0.8127.108 --system macos", text)
        stages = [line.split(" ", 1)[1] for line in text.splitlines() if line.startswith("before ")]
        self.assertEqual(stages, pcef.STAGES)
        self.assertEqual([line.split(" ", 1)[1] for line in text.splitlines() if line.startswith("after ")], pcef.STAGES)
        self.assertLess(text.index("check "), text.index("before tools"))
        # Files and patches are in the checkout before CEF's patcher (configure) ran.
        self.assertEqual((ctx.src / "third_party/blink/sid_identity.cc").read_text(), "// identity")
        config = (ctx.cef_src / "patch" / "patch.cfg").read_text()
        self.assertIn("sid_chromium_timezone", config)
        self.assertTrue((ctx.cef_src / "patch" / "patches" / "sid_cef_mac_only.patch").is_file())
        record = json.loads((self.install / "158.0.7-codecs" / "sid-build.json").read_text())
        self.assertEqual(record["engine"]["revision"], "7")
        self.assertEqual(len(record["engine"]["patches"]), 4)
        self.assertIn("revision 7", "\n".join(self.lines))

    def test_a_patch_that_does_not_fit_stops_the_run_before_anything_is_downloaded(self):
        (Path(self.folder) / "check_result").write_text("1")
        ctx = self.context(engine_dir=self.engine)
        with self.assertRaises(pcef.Failure):
            self.run_all(ctx)
        state = pcef.State(ctx.state_file)
        self.assertEqual(state.stage("check")["status"], "failed")
        self.assertEqual(state.stage("update"), {})
        self.assertFalse(ctx.chromium_dir.exists())
        # --skip-check goes on.
        again = self.context(engine_dir=self.engine, skip_check=True)
        self.assertEqual(self.run_all(again), 0, "\n".join(self.lines))

    def test_a_changed_patch_runs_the_engine_and_the_stages_after_it_again_and_not_the_download(self):
        ctx = self.context(engine_dir=self.engine)
        self.assertEqual(self.run_all(ctx), 0, "\n".join(self.lines))
        self.lines.clear()
        calls = self.calls.read_text().count("gclient sync")
        (self.engine / "patches/common/chromium/cores.patch").write_text(patch_text("b.txt", "one", "three"))
        self.assertEqual(self.run_all(ctx), 0, "\n".join(self.lines))
        text = "\n".join(self.lines)
        for stage in ("update", "sync"):
            self.assertIn(f"[{stage}] done before, skipped", text)
        self.assertNotIn("[engine] done before", text)
        self.assertNotIn("[build] done before", text)
        self.assertEqual(self.calls.read_text().count("gclient sync"), calls)
        self.assertIn("three", (ctx.cef_src / "patch" / "patches" / "sid_chromium_cores.patch").read_text())


if __name__ == "__main__":
    unittest.main()

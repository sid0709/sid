"""The CEF build driver run from start to end against stand-ins for depot_tools, automate-git.py and make_distrib.py:
the order of the stages, what is written, and that a build that failed goes on from where it stopped."""
import json
import os
import stat
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from support import load

cef = load("cef_build_pipeline", "packaging/cef-build/build.py")

FULL = "158.0.7+g8900448+chromium-158.0.8127.108"
ARCHIVE = f"cef_binary_{FULL}_macosarm64_minimal.tar.bz2"
BUILD_GN = 'if (use_thin_lto) {\n  ldflags += [ "-Wl,--thinlto-jobs=all" ]\n}\n'

AUTOMATE = f'''import os, sys
from pathlib import Path
work = Path([a for a in sys.argv if a.startswith("--download-dir=")][0].split("=", 1)[1])
src = work / "chromium" / "src"
(src / "chrome").mkdir(parents=True, exist_ok=True)
(src / "chrome" / "VERSION").write_text("MAJOR=158\\n")
(src / "chrome" / "build").mkdir(exist_ok=True)
(src / "chrome" / "build" / "x.profdata").write_text("p")
(src / "build" / "config" / "compiler").mkdir(parents=True, exist_ok=True)
(src / "build" / "config" / "compiler" / "BUILD.gn").write_text({BUILD_GN!r})
tools = src / "cef" / "tools"
tools.mkdir(parents=True, exist_ok=True)
(src / "cef" / "patch" / "patches").mkdir(parents=True, exist_ok=True)
if not (src / "cef" / "patch" / "patch.cfg").exists():
    (src / "cef" / "patch" / "patch.cfg").write_text("patches = [\\n  {{'name': 'cef_own'}},\\n]\\n")
(tools / "gclient_hook.py").write_text("""
import os
from pathlib import Path
out = Path(__file__).resolve().parents[2] / "out" / "Release_GN_arm64"
out.mkdir(parents=True, exist_ok=True)
defines = os.environ["GN_DEFINES"].split()
(out / "args.gn").write_text("\\\\n".join(d.split("=")[0] + ' = ' + (d.split("=")[1] if d.split("=")[1] in ("true", "false") else '"%s"' % d.split("=")[1]) for d in defines) + "\\\\n")
""")
(tools / "make_distrib.py").write_text("""
import sys, tarfile, os
from pathlib import Path
out = Path([a for a in sys.argv if a.startswith("--output-dir=")][0].split("=", 1)[1])
name = "{ARCHIVE[:-8]}"
root = out / name
fw = root / "Release" / "Chromium Embedded Framework.framework"
(fw / "Resources").mkdir(parents=True, exist_ok=True)
with open(fw / "Chromium Embedded Framework", "wb") as f:
    f.truncate(101 * 1000 * 1000)
    f.seek(0); f.write(b"nal_length_size is_avc dual_mono_mode")
import plistlib
(fw / "Resources" / "Info.plist").write_bytes(plistlib.dumps({{"CFBundleShortVersionString": "158.0.7.0"}}))
for d in ("include", "libcef_dll", "cmake"):
    (root / d).mkdir(exist_ok=True)
(root / "include" / "cef_version.h").write_text('#define CEF_VERSION "{FULL}"')
for f in ("CMakeLists.txt", "CREDITS.html", "LICENSE.txt", "README.txt"):
    (root / f).write_text(f)
with tarfile.open(out / (name + ".tar.bz2"), "w:bz2") as tar:
    tar.add(root, arcname=name)
""")
'''

AUTONINJA = '''#!{python}
import os, sys
from pathlib import Path
mark = Path({marker!r})
print("[1/3] CXX a.o"); print("[2/3] CXX b.o")
if os.environ.get("FAIL_ONCE") and not mark.exists():
    mark.write_text("failed once")
    print("FAILED: obj/b.o"); sys.exit(1)
print("[3/3] LINK"); sys.exit(0)
'''

SIMPLE = '''#!{python}
import sys
open({log!r}, "a").write(" ".join(sys.argv[1:]) + "\\n")
'''


def executable(path, text):
    path.write_text(text)
    path.chmod(path.stat().st_mode | stat.S_IEXEC)


class PipelineTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(__import__("shutil").rmtree, self.folder, True)
        root = Path(self.folder)
        self.work, self.install = root / "work", root / "install"
        tools = self.work / "depot_tools"
        tools.mkdir(parents=True)
        self.marker = root / "marker"
        self.calls = root / "calls.log"
        executable(tools / "autoninja", AUTONINJA.format(python=sys.executable, marker=str(self.marker)))
        for name in ("gclient", "gn"):
            executable(tools / name, SIMPLE.format(python=sys.executable, log=str(self.calls)).replace("sys.argv[1:]", f"['{name}'] + sys.argv[1:]"))
        # An engine folder with nothing in it: these tests are about CEF's own stages. (The real folder, packaging/cef-build/engine, holds
        # Sid's patches since stream P; test_cef_engine.py runs the stages with an engine folder of its own.)
        self.options = cef.Options(work_dir=self.work, install_root=self.install, caffeinate=False, retries=0, yes=True,
                                   engine_dir=root / "no-engine")

        def fake_fetch(ctx, say=print):
            ctx.automate.write_text(AUTOMATE)
            return "0" * 64

        for patcher in (mock.patch.object(cef, "fetch_automate", fake_fetch),
                        mock.patch.object(cef, "preflight_checks", return_value=[]),
                        mock.patch.object(cef.time, "sleep")):
            patcher.start()
            self.addCleanup(patcher.stop)
        self.lines = []

    def context(self, **changes):
        options = cef.Options(**{**self.options.__dict__, **changes})
        host = cef.host_for("Darwin", "arm64")
        resources = cef.plan_resources(8, 16.0, options.profile)
        pgo = options.profile == "official"
        return cef.Context(options, host, cef.Pins(FULL), resources, cef.gn_args(options.profile, host, resources, pgo), pgo)

    def run_all(self, ctx):
        return cef.run_pipeline(ctx, say=self.lines.append)

    def test_a_whole_run_installs_a_verified_sdk(self):
        ctx = self.context()
        self.assertEqual(self.run_all(ctx), 0, "\n".join(self.lines))
        state = cef.State(ctx.state_file)
        for stage in cef.STAGES:
            self.assertEqual(state.stage(stage)["status"], "done", stage)
        sdk = self.install / "158.0.7-codecs" / "cef_macos_aarch64"
        self.assertTrue((sdk / "archive.json").is_file())
        self.assertTrue((sdk / "Chromium Embedded Framework.framework" / "Chromium Embedded Framework").is_file())
        self.assertTrue((self.install / "158.0.7-codecs" / "index-macosarm64.json").is_file())
        record = json.loads((self.install / "158.0.7-codecs" / "sid-build.json").read_text())
        self.assertEqual(record["gn_args"]["proprietary_codecs"], "true")
        # The link's thread limit went into Chromium's file, after CEF's step.
        gn = (ctx.src / "build/config/compiler/BUILD.gn").read_text()
        self.assertIn("--thinlto-jobs=4", gn)
        self.assertIn("args.gn", "\n".join(self.lines))
        calls = self.calls.read_text()
        self.assertIn("gclient sync --nohooks --no-history", calls)
        self.assertIn("gn gen out/Release_GN_arm64", calls)
        self.assertFalse(any("WARNING" in line for line in self.lines), "\n".join(self.lines))

    def test_a_failed_build_goes_on_from_the_build_not_from_the_start(self):
        ctx = self.context()
        with mock.patch.dict(os.environ, {"FAIL_ONCE": "1"}):
            with self.assertRaises(cef.Failure):
                self.run_all(ctx)
        state = cef.State(ctx.state_file)
        self.assertEqual(state.stage("configure")["status"], "done")
        self.assertEqual(state.stage("build")["status"], "failed")
        self.assertEqual(state.stage("distrib"), {})
        self.lines.clear()
        gclient_calls_before = self.calls.read_text().count("gclient sync")
        self.assertEqual(self.run_all(ctx), 0, "\n".join(self.lines))
        text = "\n".join(self.lines)
        for stage in ("update", "sync", "configure"):
            self.assertIn(f"[{stage}] done before, skipped", text)
        self.assertEqual(self.calls.read_text().count("gclient sync"), gclient_calls_before)
        self.assertEqual(cef.State(ctx.state_file).stage("verify")["status"], "done")

    def test_another_profile_in_the_same_work_folder_is_refused(self):
        self.assertEqual(self.run_all(self.context()), 0)
        with self.assertRaises(SystemExit) as raised:
            self.run_all(self.context(profile="fast"))
        self.assertIn("profile", str(raised.exception))

    def test_stop_after_stops_and_a_dry_run_changes_nothing_more(self):
        ctx = self.context(stop_after="configure")
        self.assertEqual(self.run_all(ctx), 0)
        state = cef.State(ctx.state_file)
        self.assertEqual(state.stage("configure")["status"], "done")
        self.assertEqual(state.stage("build"), {})


if __name__ == "__main__":
    unittest.main()

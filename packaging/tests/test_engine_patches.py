"""Tests for Sid's engine patches (packaging/cef-build/engine): the readers of public source, the port tool, the checker, and the
layout of the folder. A small made-up Chromium and CEF stand in for the real ones, so nothing here needs the network."""
import base64
import io
import json
import re
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

from support import ROOT, add_path

add_path("packaging/cef-build/engine")

import check_patches as cp  # noqa: E402
import engine_source as es  # noqa: E402
import port_patch as pp  # noqa: E402

ENGINE = ROOT / "packaging/cef-build/engine"
OLD = "156.0.30+g6028375+chromium-156.0.8078.96"
NEW = "158.0.7+g8900448+chromium-158.0.8127.108"

BASE = """#include "a.h"

int One() {
  return 1;
}

int Two() {
  int x = 2;
  return x;
}

int Three() {
  int y = 3;
  return y;
}

int Four() {
  return 4;
}
"""
def patched(text):
    """Sid's change: one line after `int y = 3;`."""
    return text.replace("  int y = 3;\n", "  int y = 3;\n  y = sid::Noise(y);\n")


def make_patch(old, new, path="src/b.cc"):
    with tempfile.TemporaryDirectory() as folder:
        text = pp.git_diff_hunks(old, new, path, Path(folder))
        return text if text.endswith("\n") else text + "\n"


SID_PATCH = make_patch(BASE, patched(BASE))


def world(old_files, new_files, old_cef=None, new_cef=None, cef_files=None):
    """URL -> bytes of a made-up Chromium and CEF at the two versions above. `old_cef` and `new_cef` are CEF's patch.cfg entries and
    patches ({name: text}); `cef_files` is CEF's own repository at both commits."""
    served = {}
    for version, files, cef in ((es.Version.parse(OLD), old_files, old_cef or {}), (es.Version.parse(NEW), new_files, new_cef or {})):
        for path, text in files.items():
            served[es.CHROMIUM_URL % (version.chromium, path)] = text.encode()
        names = list(cef)
        served[es.CEF_URL % (version.commit, "patch/patch.cfg")] = ("patches = [\n" + "".join(f"  {{'name': '{n}'}},\n" for n in names) + "]\n").encode()
        for name, text in cef.items():
            served[es.CEF_URL % (version.commit, f"patch/patches/{name}.patch")] = text.encode()
        for path, text in (cef_files or {}).items():
            served[es.CEF_URL % (version.commit, path)] = text.encode()
    return served


def fetcher_for(served, folder):
    requests = []

    def transport(url):
        requests.append(url)
        return served.get(url)

    fetcher = es.Fetcher(cache=Path(folder) / "cache", transport=transport)
    fetcher.requests = requests
    return fetcher


class SourceTests(unittest.TestCase):
    def test_a_full_version_gives_every_pin(self):
        version = es.Version.parse(NEW)
        self.assertEqual((version.short, version.commit, version.chromium, version.branch), ("158.0.7", "8900448", "158.0.8127.108", "8127"))
        with self.assertRaises(SystemExit):
            es.Version.parse("158.0.7")

    def test_the_manifest_is_the_one_place_for_the_version(self):
        self.assertEqual(es.manifest_short_version(), re.search(r'^version = "([^"]+)"', (ROOT / "third_party/cef/manifest.toml").read_text(), re.M).group(1))

    def test_a_short_version_is_found_in_an_installed_sdk_and_then_in_the_index(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = Path(folder) / "158.0.7" / "cef_macos_aarch64"
            sdk.mkdir(parents=True)
            (sdk / "archive.json").write_text(json.dumps({"type": "minimal", "name": f"cef_binary_{NEW}_macosarm64_minimal.tar.bz2", "sha1": "0" * 40}))
            self.assertEqual(es.resolve_version("158.0.7", roots=[Path(folder)]).full, NEW)
            index = {"macosarm64": {"versions": [{"cef_version": "160.0.3+gabcdef0+chromium-160.0.8200.10"}]}}
            fetcher = es.Fetcher(cache=Path(folder) / "c", transport=lambda url: json.dumps(index).encode())
            self.assertEqual(es.resolve_version("160.0.3", fetcher, roots=[Path(folder)]).commit, "abcdef0")
            with self.assertRaises(SystemExit):
                es.resolve_version("162.0.1", fetcher, roots=[Path(folder)], say=lambda text: None)
            self.assertEqual(es.resolve_version(NEW, roots=[]).full, NEW)

    def test_a_googlesource_answer_is_base64_and_a_missing_file_is_none(self):
        class Answer(io.BytesIO):
            headers = {"Content-Length": ""}

            def __enter__(self):
                return self

            def __exit__(self, *args):
                return False

        text = b"int main() {}\n"
        with mock.patch("urllib.request.urlopen", return_value=Answer(base64.b64encode(text))):
            self.assertEqual(es.fetch_from_server("https://x/y?format=TEXT", retries=1), text)
        import urllib.error
        error = urllib.error.HTTPError("https://x/y", 404, "Not Found", {}, None)
        with mock.patch("urllib.request.urlopen", side_effect=error):
            self.assertIsNone(es.fetch_from_server("https://x/y?format=TEXT", retries=1))

    def test_a_file_is_fetched_once_and_a_404_is_remembered(self):
        with tempfile.TemporaryDirectory() as folder:
            calls = []
            fetcher = es.Fetcher(cache=Path(folder), transport=lambda url: calls.append(url) or (b"x" if url.endswith("yes") else None))
            for _ in range(3):
                self.assertEqual(fetcher.get_url("https://h/yes"), b"x")
                self.assertIsNone(fetcher.get_url("https://h/no"))
            self.assertEqual(len(calls), 2)
            self.assertEqual((fetcher.network, fetcher.cached), (2, 4))

    def test_a_patch_is_cut_by_file_and_a_new_file_is_known(self):
        text = (SID_PATCH + "diff --git x/new.h x/new.h\nnew file mode 100644\n--- /dev/null\n+++ x/new.h\n@@ -0,0 +1 @@\n+int a;\n")
        self.assertEqual(es.files_of(text), [("src/b.cc", False), ("x/new.h", True)])
        without_git_lines = "--- a.cc\n+++ a.cc\n@@ -1 +1 @@\n-a\n+b\n--- c.cc\n+++ c.cc\n@@ -1 +1 @@\n-c\n+d\n"
        self.assertEqual([path for path, _ in es.files_of(without_git_lines)], ["a.cc", "c.cc"])

    def test_cef_patches_are_applied_in_its_order_to_the_files_sid_shares(self):
        cef = {"first": SID_PATCH.replace("sid::Noise(y)", "cef::First(y)").replace("src/b.cc", "src/b.cc"),
               "second": "diff --git src/other.cc src/other.cc\n--- src/other.cc\n+++ src/other.cc\n@@ -1 +1 @@\n-x\n+y\n"}
        served = world({"src/b.cc": BASE, "src/other.cc": "x\n"}, {"src/b.cc": BASE, "src/other.cc": "x\n"}, cef, cef)
        with tempfile.TemporaryDirectory() as folder:
            fetcher = fetcher_for(served, folder)
            tree, queue = es.base_tree(fetcher, es.Version.parse(NEW), Path(folder) / "t", ["src/b.cc"])
            self.assertEqual([patch.name for patch in queue], ["first", "second"])
            self.assertIn("cef::First(y)", tree.read("src/b.cc"))
            # other.cc is not Sid's: it is not fetched, and CEF's second patch is not applied.
            self.assertFalse(any("other.cc" in url for url in fetcher.requests))

    def test_a_cef_patch_that_does_not_apply_stops_with_a_message(self):
        cef = {"broken": "diff --git src/b.cc src/b.cc\n--- src/b.cc\n+++ src/b.cc\n@@ -1 +1 @@\n-NOT THERE\n+y\n"}
        served = world({"src/b.cc": BASE}, {"src/b.cc": BASE}, cef, cef)
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(SystemExit) as raised:
                es.base_tree(fetcher_for(served, folder), es.Version.parse(NEW), Path(folder) / "t", ["src/b.cc"])
            self.assertIn("broken", str(raised.exception))

    def test_patches_of_a_system_are_every_systems_and_its_own_by_name(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for part, kind, name in (("common", "chromium", "b"), ("macos", "chromium", "a"), ("common", "cef", "c"), ("linux", "chromium", "z")):
                (root / part / kind).mkdir(parents=True, exist_ok=True)
                (root / part / kind / f"{name}.patch").write_text("--- x\n+++ x\n")
            queue = es.sid_patch_queue(root, "macos")
            self.assertEqual([patch.name for patch in queue], ["sid_chromium_a", "sid_chromium_b", "sid_cef_c"])
            self.assertEqual([patch.folder for patch in queue], ["", "", "cef"])
            (root / "macos" / "chromium" / "b.patch").write_text("--- x\n+++ x\n")
            with self.assertRaises(SystemExit):
                es.sid_patch_queue(root, "macos")


class PortTests(unittest.TestCase):
    def port(self, old_base, new_base, part=SID_PATCH):
        with tempfile.TemporaryDirectory() as folder:
            return pp.port_file("src/b.cc", part, old_base, new_base, Path(folder))

    def test_a_patch_that_still_fits_is_unchanged(self):
        result = self.port(BASE, BASE)
        self.assertEqual(result.status, "unchanged")
        self.assertEqual(result.merged, patched(BASE))

    def test_a_shifted_patch_is_refreshed_with_the_new_line_numbers(self):
        shifted = "// a new first line\n// and a second\n" + BASE
        result = self.port(BASE, shifted)
        self.assertEqual(result.status, "refreshed")
        original = int(re.search(r"@@ -(\d+),", SID_PATCH).group(1))
        self.assertIn(f"@@ -{original + 2},", result.patch)
        self.assertEqual(result.merged, patched(shifted))

    def test_a_changed_context_line_is_merged_by_three_way_merge(self):
        # One line after Sid's, with a line between: the old patch's context no longer matches, but nothing touches Sid's line.
        upstream = BASE.replace("  return y;\n}\n\nint Four() {\n  return 4;\n", "  return y;\n}\n\nint Four() {\n  return 44;\n")
        upstream = upstream.replace("int Three() {", "int Three(int z) {")
        result = self.port(BASE, upstream)
        self.assertEqual(result.status, "merged", result.notes)
        self.assertEqual(result.merged, patched(upstream))
        self.assertIn("y = sid::Noise(y);", result.patch)

    def test_a_change_to_the_same_lines_is_a_conflict_that_is_never_written_as_a_patch(self):
        upstream = BASE.replace("  int y = 3;\n  return y;\n", "  int y = 33;\n  y += 1;\n  return y;\n")
        result = self.port(BASE, upstream)
        self.assertEqual(result.status, "conflict")
        self.assertEqual(result.patch, "")
        self.assertIn("<<<<<<<", result.merged)
        self.assertEqual(result.conflicts, 1)

    def test_a_change_upstream_already_made_leaves_nothing_to_patch(self):
        result = self.port(BASE, patched(BASE))
        self.assertEqual(result.status, "empty")

    def test_a_patch_that_fits_neither_version_needs_a_person(self):
        stale = SID_PATCH.replace("  int y = 3;\n", "  int q = 3;\n").replace(" int y = 3;\n+", " int q = 3;\n+")
        result = self.port(BASE, BASE, stale)
        self.assertEqual(result.status, "old-fails")

    def test_a_file_that_is_gone_is_a_conflict(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(pp.port_file("src/b.cc", SID_PATCH, BASE, None, Path(folder)).status, "conflict")

    def test_lost_lines_are_reported(self):
        lost = self.port(BASE, BASE).notes
        self.assertEqual(lost, [])

    def test_the_whole_run_reads_both_versions_and_writes_the_new_patches(self):
        # CEF's own patch changes a line inside Sid's context; Sid's patch was made against the file as CEF leaves it.
        cef_base = BASE.replace("  return y;\n", "  return y + 0;\n")
        cef = {"touches_b": make_patch(BASE, cef_base)}
        sid_patch = make_patch(cef_base, patched(cef_base))
        shifted = "// shifted\n" + BASE
        served = world({"src/b.cc": BASE}, {"src/b.cc": shifted}, cef, cef)
        with tempfile.TemporaryDirectory() as folder:
            patches = Path(folder) / "patches" / "common" / "chromium"
            patches.mkdir(parents=True)
            (patches / "noise.patch").write_text(sid_patch)
            out = Path(folder) / "out"
            with redirect_stdout(io.StringIO()) as output:
                code = pp.main(["--from", OLD, "--to", NEW, "--patches", str(Path(folder) / "patches"), "--out", str(out),
                                "--work", str(Path(folder) / "work")], fetcher_for(served, folder))
            self.assertEqual(code, 0, output.getvalue())
            written = (out / "common" / "chromium" / "noise.patch").read_text()
            self.assertIn("y = sid::Noise(y);", written)
            # The patch was made against the file with CEF's patch applied: its context carries CEF's line.
            self.assertIn("return y + 0;", written)
            self.assertIn("refreshed", output.getvalue())

    def test_a_conflict_ends_the_run_with_one_and_leaves_the_merged_file_to_look_at(self):
        upstream = BASE.replace("  int y = 3;\n", "  int y = 33;\n  y += 1;\n")
        served = world({"src/b.cc": BASE}, {"src/b.cc": upstream}, {"x": "diff --git src/c.cc src/c.cc\n--- src/c.cc\n+++ src/c.cc\n"}, {"x": "diff --git src/c.cc src/c.cc\n--- src/c.cc\n+++ src/c.cc\n"})
        with tempfile.TemporaryDirectory() as folder:
            patches = Path(folder) / "patches" / "common" / "chromium"
            patches.mkdir(parents=True)
            (patches / "noise.patch").write_text(SID_PATCH)
            with redirect_stdout(io.StringIO()):
                code = pp.main(["--from", OLD, "--to", NEW, "--patches", str(Path(folder) / "patches"), "--out", str(Path(folder) / "out")],
                               fetcher_for(served, folder))
            self.assertEqual(code, 1)
            self.assertFalse((Path(folder) / "out" / "common" / "chromium" / "noise.patch").exists())
            self.assertTrue(list((Path(folder) / "out" / "CONFLICTS").rglob("b.cc")))


class CheckTests(unittest.TestCase):
    def make_engine(self, folder, patch_text=SID_PATCH, header_revision="3", file_revision="3"):
        engine = Path(folder) / "engine"
        (engine / "patches" / "common" / "chromium").mkdir(parents=True)
        (engine / "patches" / "common" / "chromium" / "noise.patch").write_text(patch_text)
        (engine / "include").mkdir()
        (engine / "include" / "sid_engine.h").write_text(f"#define SID_ENGINE_REVISION {header_revision}\nint sid_engine_info(void);\n")
        (engine / "src" / "common" / "cef" / "libcef" / "browser" / "sid").mkdir(parents=True)
        (engine / "src" / "common" / "cef" / "libcef" / "browser" / "sid" / "sid_hooks.h").write_text("namespace sid { int Noise(int); }\n")
        (engine / "REVISION").write_text(file_revision + "\n")
        return engine

    def run_check(self, folder, engine, served, extra=()):
        with mock.patch.object(cp, "ENGINE", engine), mock.patch.object(cp, "PATCHES", engine / "patches"):
            with redirect_stdout(io.StringIO()) as output:
                code = cp.main(["--cef-version", NEW, "--system", "macos", *extra], fetcher_for(served, folder))
        return code, output.getvalue()

    def test_patches_that_fit_pass(self):
        served = world({}, {"src/b.cc": BASE})
        with tempfile.TemporaryDirectory() as folder:
            code, output = self.run_check(folder, self.make_engine(folder), served)
            self.assertEqual(code, 0, output)
            self.assertIn("sid_chromium_noise", output)
            self.assertIn("1 patches apply", output)

    def test_a_patch_that_does_not_apply_fails_the_check(self):
        served = world({}, {"src/b.cc": BASE.replace("int y = 3;", "int y = 33;")})
        with tempfile.TemporaryDirectory() as folder:
            code, output = self.run_check(folder, self.make_engine(folder), served)
            self.assertEqual(code, 1)
            self.assertIn("DOES NOT APPLY", output)

    def test_a_patch_to_another_repository_is_not_checked(self):
        other = SID_PATCH.replace("src/b.cc", "third_party/skia/src/b.cc")
        served = world({}, {})
        with tempfile.TemporaryDirectory() as folder:
            code, output = self.run_check(folder, self.make_engine(folder, other), served)
            self.assertEqual(code, 0, output)
            self.assertIn("not checked", output)

    def test_a_hook_that_no_header_declares_is_found(self):
        with tempfile.TemporaryDirectory() as folder:
            engine = self.make_engine(folder, SID_PATCH.replace("sid::Noise(y)", "sid::Missing(y)"))
            problems = cp.check_hooks(engine, lambda text: None, engine / "patches")
            self.assertEqual(len(problems), 1)
            self.assertIn("sid::Missing", problems[0])
            self.assertEqual(cp.check_hooks(self.make_engine(Path(folder) / "ok"), lambda text: None, Path(folder) / "ok" / "engine" / "patches"), [])

    def test_the_revision_in_the_file_and_the_header_must_agree(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(cp.check_revision(self.make_engine(folder), lambda text: None), [])
            problems = cp.check_revision(self.make_engine(Path(folder) / "b", header_revision="4"), lambda text: None)
            self.assertEqual(len(problems), 1)

    def test_an_anchor_that_moved_is_reported(self):
        served = world({}, {"base/x.h": "class A { void Run(); };\n"})
        with tempfile.TemporaryDirectory() as folder:
            fetcher = fetcher_for(served, folder)
            anchors = [("base/x.h", r"void Run\(\)", "t:1"), ("base/x.h", r"void Walk\(\)", "t:2"), ("base/y.h", "z", "t:3"),
                       ("third_party/skia/include/core/SkImage.h", "Raster", "t:4")]
            problems = cp.check_anchors(es.Version.parse(NEW), fetcher, anchors, lambda text: None)
            self.assertEqual([problem.split(":")[1] for problem in problems], ["2", "3"])

    def test_an_include_that_no_longer_exists_is_reported_but_generated_and_own_headers_are_not(self):
        served = world({}, {"base/there.h": "x\n"})
        with tempfile.TemporaryDirectory() as folder:
            engine = self.make_engine(folder)
            (engine / "src" / "common" / "cef" / "libcef" / "browser" / "sid" / "x.cc").write_text(
                '#include "base/there.h"\n#include "base/gone.h"\n#include "cef/libcef/browser/sid/sid_hooks.h"\n'
                '#include "foo/bar.mojom.h"\n#include "third_party/skia/include/core/SkImage.h"\n#include <vector>\n#include "local.h"\n')
            problems = cp.check_includes(es.Version.parse(NEW), fetcher_for(served, folder), engine, lambda text: None, engine / "patches")
            self.assertEqual(len(problems), 1)
            self.assertIn("base/gone.h", problems[0])

    def test_a_header_that_a_patch_adds_an_include_of_is_checked_too(self):
        served = world({}, {"base/there.h": "x\n"})
        patch = SID_PATCH.replace("+  y = sid::Noise(y);\n", '+  y = sid::Noise(y);\n+#include "base/moved.h"\n+#include "base/there.h"\n')
        with tempfile.TemporaryDirectory() as folder:
            engine = self.make_engine(folder, patch)
            problems = cp.check_includes(es.Version.parse(NEW), fetcher_for(served, folder), engine, lambda text: None, engine / "patches")
            self.assertEqual(len(problems), 1)
            self.assertIn("noise.patch", problems[0])
            self.assertIn("base/moved.h", problems[0])

    def test_the_hints_name_a_variable_that_is_nowhere_else_in_the_file(self):
        served = world({}, {"src/b.cc": BASE})
        patch = SID_PATCH.replace("sid::Noise(y)", "sid::Noise(renamed_value_)")
        with tempfile.TemporaryDirectory() as folder:
            code, output = self.run_check(folder, self.make_engine(folder, patch), served, ["--verbose"])
            self.assertIn("renamed_value_", output)


class HookTests(unittest.TestCase):
    def stub(self, markers_found):
        import types
        build = types.ModuleType("stub_build")

        class Failure(Exception):
            pass

        build.Failure = Failure
        build.sid_patches = lambda engine, host: [("chromium", "x.patch", Path("x"))]
        build.main_binary = lambda sdk, host: Path("/lib/libcef")
        build.scan_markers = lambda binary, needles: {needle: needle in markers_found for needle in needles}
        build.engine_revision = lambda engine: "7"
        sys.modules["stub_build"] = build

        class Context:
            engine = Path("e")
            host = object()
            sdk_dir = Path("sdk")

        Context.__module__ = "stub_build"
        return build, Context()

    def load_hooks(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location("sid_engine_hooks_test", ENGINE / "hooks.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    def test_the_verify_stage_wants_the_marker_in_the_library(self):
        hooks = self.load_hooks()
        build, context = self.stub(set(hooks.MARKERS))
        said = []
        hooks.after(context, "verify", said.append)
        self.assertIn("revision 7", said[0])
        build, context = self.stub({b"sid_engine_info"})
        with self.assertRaises(build.Failure) as raised:
            hooks.after(context, "verify", lambda text: None)
        self.assertIn("sid-identity", str(raised.exception))
        hooks.after(context, "build", lambda text: None)


class LayoutTests(unittest.TestCase):
    """The folder as it is in the repository: what needs no network."""

    def test_the_revision_file_and_the_header_agree(self):
        self.assertEqual(cp.check_revision(ENGINE, lambda text: None), [])

    def test_every_hook_a_patch_calls_is_declared_in_a_header_of_sids(self):
        self.assertEqual(cp.check_hooks(ENGINE, lambda text: None), [])

    def test_every_system_has_a_patch_list_without_a_name_in_two_places(self):
        for system in es.SYSTEMS:
            queue = es.sid_patch_queue(ENGINE / "patches", system)
            self.assertTrue(queue)
            self.assertEqual(len({patch.name for patch in queue}), len(queue))
            for patch in queue:
                self.assertTrue(es.files_of(patch.text), patch.name)

    def test_anchors_are_well_formed(self):
        anchors = cp.read_anchors(ENGINE / "anchors.txt")
        self.assertGreater(len(anchors), 50)
        for path, regex, where in anchors:
            re.compile(regex)

    def test_libcef_static_lists_exactly_the_files_of_the_engine_that_cef_compiles(self):
        patch = (ENGINE / "patches/common/cef/sid_engine.patch").read_text()
        listed = set(re.findall(r'^\+\s+"libcef/browser/sid/([^"]+)",', patch, re.M))
        here = {path.name for path in (ENGINE / "src/common/cef/libcef/browser/sid").iterdir() if path.suffix in (".cc", ".h")}
        here |= {path.name for path in (ENGINE / "include").glob("*.h")}
        self.assertEqual(listed, here)

    def test_the_symbols_the_library_exports_are_in_the_linux_export_list(self):
        patch = (ENGINE / "patches/common/cef/sid_engine.patch").read_text()
        self.assertRegex(patch, r"(?m)^\+\s+sid_engine_\*;")
        header = (ENGINE / "include/sid_engine.h").read_text()
        names = re.findall(r"(?m)^SID_ENGINE_EXPORT\s+[^;(]*?\b(\w+)\(", header)
        self.assertGreaterEqual(len(names), 6)
        for name in names:
            self.assertTrue(name.startswith("sid_engine_"), name)

    def test_each_identity_source_is_in_the_build_files_of_its_system(self):
        patches = {path: path.read_text() for path in (ENGINE / "patches").rglob("*.patch")}
        for source in (ENGINE / "src").rglob("sid_identity*.cc"):
            part = source.relative_to(ENGINE / "src").parts[0]
            listed = [path for path, text in patches.items() if f'"sid/{source.name}"' in text]
            self.assertTrue(listed, f"{source.name} is in no build patch")
            for path in listed:
                self.assertIn(path.relative_to(ENGINE / "patches").parts[0], ("common", part), f"{source.name} listed by {path}")

    def test_the_marker_and_the_identity_match_what_sids_rust_side_reads(self):
        marker = (ENGINE / "src/common/cef/libcef/browser/sid/sid_engine_info.cc").read_text()
        features = set(re.findall(r'\\"([a-z-]+)\\"', marker.split("features")[1]))
        rust = (ROOT / "crates/engine-cef/src/sid_engine.rs").read_text()
        self.assertIn('"sid_engine_info"', rust)
        self.assertTrue({"fingerprint", "extension-actions"} <= features)
        self.assertIn('"fingerprint"', rust)
        cpp = (ENGINE / "src/common/third_party/blink/renderer/platform/sid/sid_identity.cc").read_text()
        read = set(re.findall(r'Find(?:String|Bool|Int)\("(\w+)"\)', cpp))
        fingerprint = (ROOT / "crates/browser-core/src/preferences/fingerprint.rs").read_text()
        struct = fingerprint.split("pub struct EngineIdentity {")[1].split("}")[0]
        fields = set(re.findall(r"pub (\w+):", struct)) - {"v"}
        self.assertTrue(fields <= read, f"fields Sid's Rust side sends that the engine does not read: {fields - read}")

    def test_the_browser_client_patch_names_the_preferences_sid_registers(self):
        patch = (ENGINE / "patches/common/cef/browser_client.patch").read_text()
        rust = (ROOT / "crates/engine-cef/src/runtime/identity.rs").read_text()
        for name in ("sid.identity", "sid.lang"):
            self.assertIn(name, patch)
            self.assertIn(name, rust)
        self.assertIn('"sid-identity"', patch)


if __name__ == "__main__":
    unittest.main()

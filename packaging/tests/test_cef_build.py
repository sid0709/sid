"""Tests for packaging/cef-build/build.py: what it decides, without running a build."""
import io
import json
import os
import tarfile
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

from support import ROOT, load

cef = load("cef_build", "packaging/cef-build/build.py")

FULL = "158.0.7+g8900448+chromium-158.0.8127.108"
XCODE = "Xcode 27.2\nBuild version 27B52\n"
VM_STAT = """Mach Virtual Memory Statistics: (page size of 16384 bytes)
Pages free:                                    11699.
Pages active:                                 201043.
Pages inactive:                               193745.
Pages speculative:                              6677.
"""
SWAP = "vm.swapusage: total = 9216.00M  used = 8338.12M  free = 877.88M  (encrypted)"
BUILD_GN = """  if (use_thin_lto) {
      ldflags += [ "-Wl,--thinlto-jobs=all" ]
      ldflags += [ "-Wl,-mllvm,-import-instr-limit=$import_instr_limit" ]
  }
"""


def index_for(*entries):
    index = {key: {"versions": []} for key in cef.INDEX_PLATFORMS}
    for key, version in entries:
        index[key]["versions"].append({
            "cef_version": version, "channel": "stable", "chromium_version": "158.0.8127.108",
            "files": [{"type": "minimal", "name": f"cef_binary_{version}_{key}_minimal.tar.bz2", "sha1": "0" * 40}]})
    return index


class VersionTests(unittest.TestCase):
    def test_a_full_version_gives_every_pin(self):
        pins = cef.Pins(FULL)
        self.assertEqual((pins.short, pins.commit, pins.chromium, pins.branch), ("158.0.7", "8900448", "158.0.8127.108", "8127"))

    def test_the_archive_name_is_the_one_cef_publishes(self):
        host = cef.host_for("Darwin", "arm64")
        self.assertEqual(cef.Pins(FULL).archive_name(host),
                         "cef_binary_158.0.7+g8900448+chromium-158.0.8127.108_macosarm64_minimal.tar.bz2")

    def test_the_manifest_is_the_one_place_for_the_version(self):
        self.assertEqual(cef.manifest_value("version"), (ROOT / "third_party/cef/manifest.toml").read_text().split('version = "')[1].split('"')[0])

    def test_a_short_version_is_looked_up_in_the_index(self):
        with tempfile.TemporaryDirectory() as folder:
            index = Path(folder) / "index.json"
            index.write_text(json.dumps(index_for(("macosarm64", FULL), ("windows64", FULL))))
            pins = cef.resolve_pins("158.0.7", cef.host_for("Darwin", "arm64"), str(index), Path(folder), say=lambda text: None)
            self.assertEqual(pins.cef_version, FULL)

    def test_a_full_version_needs_no_index(self):
        pins = cef.resolve_pins(FULL, cef.host_for("Linux", "x86_64"), "/nonexistent/index.json", Path("/nonexistent"), say=lambda text: None)
        self.assertEqual(pins.commit, "8900448")

    def test_without_the_index_an_installed_sdk_names_the_full_version(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = Path(folder) / "158.0.7" / "cef_macos_aarch64"
            sdk.mkdir(parents=True)
            (sdk / "archive.json").write_text(json.dumps({"type": "minimal", "name": f"cef_binary_{FULL}_macosarm64_minimal.tar.bz2", "sha1": "1" * 40}))
            pins = cef.resolve_pins("158.0.7", cef.host_for("Darwin", "arm64"), "/nonexistent/index.json", Path(folder), say=lambda text: None)
            self.assertEqual(pins.cef_version, FULL)

    def test_an_unknown_version_stops_with_a_reason(self):
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(SystemExit) as raised:
                cef.resolve_pins("158.0.7", cef.host_for("Darwin", "arm64"), "/nonexistent/index.json", Path(folder), say=lambda text: None)
            self.assertIn("--cef-version", str(raised.exception))

    def test_every_platform_maps_to_the_folder_download_cef_makes(self):
        names = {(system, machine): cef.host_for(system, machine).sdk_dir
                 for system in ("Darwin", "Windows", "Linux") for machine in ("arm64", "x86_64")}
        self.assertEqual(names[("Darwin", "arm64")], "cef_macos_aarch64")
        self.assertEqual(names[("Darwin", "x86_64")], "cef_macos_x86_64")
        self.assertEqual(names[("Windows", "x86_64")], "cef_windows_x86_64")
        self.assertEqual(names[("Linux", "arm64")], "cef_linux_aarch64")
        self.assertEqual(cef.host_for("Windows", "AMD64").index_key, "windows64")


class PlanTests(unittest.TestCase):
    def test_this_macs_plan(self):
        plan = cef.plan_resources(8, 16.0, "official")
        self.assertEqual((plan.jobs, plan.thinlto_jobs), (6, 4))

    def test_a_big_machine_keeps_chromiums_own_link(self):
        plan = cef.plan_resources(14, 64.0, "official")
        self.assertEqual(plan.jobs, 16)
        self.assertIsNone(plan.thinlto_jobs)

    def test_low_memory_halves_the_work(self):
        plan = cef.plan_resources(8, 16.0, "official", low_memory=True)
        self.assertEqual((plan.jobs, plan.thinlto_jobs), (4, 2))

    def test_choices_on_the_command_line_win(self):
        plan = cef.plan_resources(8, 16.0, "official", jobs=3, thinlto_jobs="6")
        self.assertEqual((plan.jobs, plan.thinlto_jobs), (3, 6))
        self.assertIsNone(cef.plan_resources(8, 16.0, "official", thinlto_jobs="all").thinlto_jobs)

    def test_a_build_without_lto_has_a_link_pool_and_no_link_threads(self):
        plan = cef.plan_resources(8, 16.0, "fast")
        self.assertIsNone(plan.thinlto_jobs)
        self.assertEqual(plan.link_pool, 1)

    def test_tiny_machines_still_get_a_job(self):
        self.assertGreaterEqual(cef.plan_resources(2, 4.0, "official").jobs, 2)


class GnArgsTests(unittest.TestCase):
    def setUp(self):
        self.host = cef.host_for("Darwin", "arm64")
        self.plan = cef.plan_resources(8, 16.0, "official")

    def test_official_asks_for_everything_the_brief_names(self):
        args = cef.gn_args("official", self.host, self.plan)
        for name, value in {"is_official_build": "true", "proprietary_codecs": "true", "ffmpeg_branding": "Chrome",
                            "chrome_pgo_phase": "2", "use_thin_lto": "true", "symbol_level": "0", "blink_symbol_level": "0",
                            "v8_symbol_level": "0", "dcheck_always_on": "false", "is_debug": "false", "use_siso": "false"}.items():
            self.assertEqual(args[name], value, name)

    def test_fast_is_not_official_and_turns_the_test_trials_off(self):
        args = cef.gn_args("fast", self.host, cef.plan_resources(8, 16.0, "fast"), pgo=False)
        self.assertEqual(args["is_official_build"], "false")
        self.assertEqual(args["disable_fieldtrial_testing_config"], "true")
        self.assertEqual(args["use_thin_lto"], "false")
        self.assertEqual(args["chrome_pgo_phase"], "0")
        self.assertEqual(args["proprietary_codecs"], "true")
        self.assertIn("concurrent_links", args)

    def test_no_pgo_asks_for_phase_zero(self):
        self.assertEqual(cef.gn_args("official", self.host, self.plan, pgo=False)["chrome_pgo_phase"], "0")

    def test_no_dsyms_on_a_mac_and_a_sysroot_on_linux(self):
        self.assertEqual(cef.gn_args("official", self.host, self.plan)["enable_dsyms"], "false")
        linux = cef.gn_args("official", cef.host_for("Linux", "x86_64"), self.plan)
        self.assertEqual(linux["use_sysroot"], "true")
        self.assertNotIn("enable_dsyms", linux)

    def test_extra_definitions_come_last_and_can_override(self):
        args = cef.gn_args("official", self.host, self.plan, extra=["symbol_level=1", "foo=bar"])
        self.assertEqual((args["symbol_level"], args["foo"]), ("1", "bar"))
        with self.assertRaises(SystemExit):
            cef.gn_args("official", self.host, self.plan, extra=["nonsense"])

    def test_the_defines_are_one_line(self):
        line = cef.format_gn_defines({"a": "1", "b": "x"})
        self.assertEqual(line, "a=1 b=x")

    def test_an_unknown_profile_is_refused(self):
        with self.assertRaises(SystemExit):
            cef.gn_args("turbo", self.host, self.plan)


class ParsingTests(unittest.TestCase):
    def test_xcode(self):
        self.assertEqual(cef.parse_xcode_version(XCODE), ("27.2", "27B52"))
        self.assertEqual(cef.parse_xcode_version(""), ("", ""))

    def test_vm_stat_and_swap_as_this_mac_prints_them(self):
        available = cef.parse_vm_stat(VM_STAT)
        self.assertAlmostEqual(available, (11699 + 193745 + 6677) * 16384)
        total, used = cef.parse_swapusage(SWAP)
        self.assertAlmostEqual(used / total, 8338.12 / 9216.0, places=3)
        self.assertIsNone(cef.parse_swapusage("nothing"))

    def test_chromiums_sdk_lines(self):
        self.assertEqual(cef.parse_gni_string('declare_args() {\n  mac_sdk_min = "15"\n}', "mac_sdk_min"), "15")
        self.assertEqual(cef.parse_gni_string('  mac_sdk_official_version = "27.0"', "mac_sdk_official_version"), "27.0")
        self.assertIsNone(cef.parse_gni_string("", "mac_sdk_min"))
        self.assertGreater(cef.version_tuple("27.2"), cef.version_tuple("15"))

    def test_ninja_progress(self):
        self.assertEqual(cef.parse_ninja_progress("[1234/45678] CXX obj/foo.o"), (1234, 45678))
        self.assertIsNone(cef.parse_ninja_progress("FAILED: obj/foo.o"))

    def test_times_read_well(self):
        self.assertEqual(cef.human_seconds(59), "59s")
        self.assertEqual(cef.human_seconds(125), "2m05s")
        self.assertEqual(cef.human_seconds(3 * 3600 + 7 * 60), "3h07m")


class ThinLtoEditTests(unittest.TestCase):
    def test_sets_then_restores_chromiums_line(self):
        edited, result = cef.thinlto_patch_text(BUILD_GN, 4)
        self.assertEqual(result, "set")
        self.assertIn("--thinlto-jobs=4", edited)
        self.assertNotIn("--thinlto-jobs=all", edited)
        again, result = cef.thinlto_patch_text(edited, 4)
        self.assertEqual((again, result), (edited, "unchanged"))
        back, result = cef.thinlto_patch_text(edited, None)
        self.assertEqual((back, result), (BUILD_GN, "restored"))

    def test_unchanged_when_all_is_wanted_and_present(self):
        self.assertEqual(cef.thinlto_patch_text(BUILD_GN, None), (BUILD_GN, "unchanged"))

    def test_a_file_that_changed_shape_is_left_alone(self):
        text = "ldflags += [ \"-Wl,--thinlto-jobs=all\" ]\nldflags += [ \"-Wl,--thinlto-jobs=all\" ]\n"
        self.assertEqual(cef.thinlto_patch_text(text, 4), (text, "missing"))
        self.assertEqual(cef.thinlto_patch_text("nothing", 4), ("nothing", "missing"))


class LayoutTests(unittest.TestCase):
    def make_extracted(self, folder, host_os):
        extracted = Path(folder) / "cef_binary_x_minimal"
        (extracted / "Release" / "Chromium Embedded Framework.framework").mkdir(parents=True)
        (extracted / "Release" / "Chromium Embedded Framework.framework" / "Chromium Embedded Framework").write_text("x")
        (extracted / "Resources" / "locales").mkdir(parents=True)
        (extracted / "Resources" / "resources.pak").write_text("p")
        for name in ("include", "libcef_dll", "cmake"):
            (extracted / name).mkdir()
        for name in ("CMakeLists.txt", "CREDITS.html", "LICENSE.txt", "README.txt"):
            (extracted / name).write_text(name)
        return extracted

    def test_mac_layout_matches_what_download_cef_leaves(self):
        with tempfile.TemporaryDirectory() as folder:
            extracted = self.make_extracted(folder, "macos")
            target = Path(folder) / "cef_macos_aarch64"
            cef.layout_like_download_cef(extracted, target, "macos")
            names = sorted(path.name for path in target.iterdir())
            self.assertEqual(names, ["CMakeLists.txt", "CREDITS.html", "Chromium Embedded Framework.framework", "cmake", "include", "libcef_dll"])
            self.assertTrue((extracted / "LICENSE.txt").exists())  # left behind, as download-cef leaves it

    def test_other_systems_get_the_resources_merged_in(self):
        with tempfile.TemporaryDirectory() as folder:
            extracted = self.make_extracted(folder, "linux")
            target = Path(folder) / "cef_linux_x86_64"
            cef.layout_like_download_cef(extracted, target, "linux")
            self.assertTrue((target / "resources.pak").is_file())
            self.assertTrue((target / "locales").is_dir())

    def test_archive_json_is_what_download_cef_writes(self):
        data = json.loads(cef.archive_json_text("cef_binary_x.tar.bz2", "a" * 40))
        self.assertEqual(data, {"type": "minimal", "name": "cef_binary_x.tar.bz2", "sha1": "a" * 40})

    def test_the_archive_unpacks_and_refuses_a_path_that_escapes(self):
        with tempfile.TemporaryDirectory() as folder:
            archive = Path(folder) / "ok.tar.bz2"
            payload = Path(folder) / "payload"
            payload.write_text("hello")
            with tarfile.open(archive, "w:bz2") as tar:
                tar.add(payload, arcname="dir/payload")
            out = Path(folder) / "out"
            out.mkdir()
            cef.safe_extract(archive, out)
            self.assertEqual((out / "dir" / "payload").read_text(), "hello")
            bad = Path(folder) / "bad.tar.bz2"
            with tarfile.open(bad, "w:bz2") as tar:
                member = tarfile.TarInfo("../escape")
                member.size = 0
                tar.addfile(member, io.BytesIO(b""))
            with self.assertRaises(cef.Failure):
                cef.safe_extract(bad, out)


class IndexTests(unittest.TestCase):
    def test_the_index_has_every_platform_key_download_cef_requires(self):
        host = cef.host_for("Darwin", "arm64")
        document = cef.index_document(host, cef.Pins(FULL), cef.Pins(FULL).archive_name(host), "b" * 40, 12345, when="2026-12-06T00:00:00.000Z")
        self.assertEqual(set(document), set(cef.INDEX_PLATFORMS))
        entry = document["macosarm64"]["versions"][0]
        self.assertEqual(entry["cef_version"], FULL)
        self.assertEqual(entry["channel"], "stable")
        self.assertEqual(entry["files"][0]["type"], "minimal")
        self.assertEqual(document["windows64"]["versions"], [])

    def test_fragments_merge_and_a_version_is_listed_once(self):
        mac = cef.index_document(cef.host_for("Darwin", "arm64"), cef.Pins(FULL), "a.tar.bz2", "1" * 40, 1)
        win = cef.index_document(cef.host_for("Windows", "x86_64"), cef.Pins(FULL), "b.tar.bz2", "2" * 40, 2)
        merged = cef.merge_index_documents([mac, win, mac])
        self.assertEqual(len(merged["macosarm64"]["versions"]), 1)
        self.assertEqual(len(merged["windows64"]["versions"]), 1)
        self.assertEqual(merged["linux64"]["versions"], [])

    def test_the_merge_command_writes_a_file(self):
        with tempfile.TemporaryDirectory() as folder:
            first = Path(folder) / "a.json"
            first.write_text(json.dumps(cef.index_document(cef.host_for("Darwin", "arm64"), cef.Pins(FULL), "a", "1" * 40, 1)))
            out = Path(folder) / "index.json"
            self.assertEqual(cef.command_merge_index([str(first)], str(out), say=lambda text: None), 0)
            self.assertIn("macosarm64", json.loads(out.read_text()))


class VerifyTests(unittest.TestCase):
    def make_sdk(self, folder, with_markers):
        sdk = Path(folder) / "cef_macos_aarch64"
        framework = sdk / "Chromium Embedded Framework.framework"
        (framework / "Resources").mkdir(parents=True)
        binary = framework / "Chromium Embedded Framework"
        body = b"\0" * (101 * 1000 * 1000)
        extra = b"nal_length_size\0is_avc\0dual_mono_mode\0" if with_markers else b"H.264 / AVC\0"
        binary.write_bytes(body + extra)
        (framework / "Resources" / "Info.plist").write_bytes(
            __import__("plistlib").dumps({"CFBundleShortVersionString": "158.0.7.0"}))
        for name in ("include", "libcef_dll", "cmake"):
            (sdk / name).mkdir()
        (sdk / "include" / "cef_version.h").write_text(f'#define CEF_VERSION "{FULL}"\n')
        (sdk / "CMakeLists.txt").write_text("x")
        (sdk / "CREDITS.html").write_text("x")
        (sdk / "archive.json").write_text(cef.archive_json_text(f"cef_binary_{FULL}_macosarm64_minimal.tar.bz2", "c" * 40))
        return sdk

    def checks(self, with_markers, args_gn=None):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.make_sdk(folder, with_markers)
            return cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL), None, args_gn)

    def test_a_good_sdk_passes_and_a_stock_one_only_warns(self):
        good = self.checks(True)
        self.assertFalse([check for check in good if check.level == "fail"], [c.text for c in good])
        self.assertFalse([check for check in good if check.level == "warn"])
        stock = self.checks(False)
        self.assertFalse([check for check in stock if check.level == "fail"])
        self.assertEqual(len([check for check in stock if check.level == "warn"]), 2)

    def test_args_gn_must_name_the_codecs(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.make_sdk(folder, True)
            args = Path(folder) / "args.gn"
            args.write_text('proprietary_codecs = true\nffmpeg_branding = "Chrome"\n')
            ok = cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL), None, args)
            self.assertFalse([check for check in ok if check.level == "fail"])
            args.write_text('proprietary_codecs = false\nffmpeg_branding = "Chromium"\n')
            bad = cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL), None, args)
            self.assertTrue([check for check in bad if check.level == "fail"])

    def test_a_wrong_version_header_fails(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = self.make_sdk(folder, True)
            (sdk / "include" / "cef_version.h").write_text('#define CEF_VERSION "157.0.1+gabc+chromium-157.0.1.1"\n')
            bad = cef.verify_distribution(sdk, cef.host_for("Darwin", "arm64"), cef.Pins(FULL))
            self.assertTrue([check for check in bad if check.level == "fail"])


class StateAndRunTests(unittest.TestCase):
    def context(self, folder, **changes):
        options = cef.Options(work_dir=Path(folder) / "work", install_root=Path(folder) / "root", **changes)
        host = cef.host_for("Darwin", "arm64")
        pins = cef.Pins(FULL)
        resources = cef.plan_resources(8, 16.0, options.profile)
        pgo = options.profile == "official"
        return cef.Context(options, host, pins, resources, cef.gn_args(options.profile, host, resources, pgo), pgo)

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

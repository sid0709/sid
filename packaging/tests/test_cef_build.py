"""Tests for packaging/cef-build/build.py: what it decides, without running a build."""

import json
import tempfile
import unittest
from pathlib import Path

from support import ROOT
from cef_build_support import BUILD_GN, FULL, SWAP, VM_STAT, XCODE, cef, index_for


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


if __name__ == "__main__":
    unittest.main()

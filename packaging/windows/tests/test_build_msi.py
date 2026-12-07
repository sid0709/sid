"""Tests of build_msi.py: the folder scan, Files.wxs, the wix command, the dry run and a whole run
with a stand-in for `wix`."""
import contextlib
import io
import re
import stat
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import brand_exe  # noqa: E402
import build_msi  # noqa: E402
import sidwin_common as common  # noqa: E402

NS = "{http://wixtoolset.org/schemas/v4/wxs}"


def make_package(root: Path, extra=()) -> Path:
    """A folder shaped like packaging/build.py's SID-windows, with small files."""
    folder = root / "SID-windows"
    (folder / "locales").mkdir(parents=True)
    for name in ("SID.exe", "SID.dll", "libcef.dll", "chrome_100_percent.pak", "icudtl.dat", "CEF-LICENSE.txt"):
        (folder / name).write_bytes(name.encode())
    (folder / ".sid-package").write_text("0.1.0\n")
    # SID.exe as brand_exe.py leaves it: with Sid's version information.
    (folder / "SID.exe").write_bytes(b"MZ" + brand_exe.build_version_info(version="0.1.0", original_name="SID.exe"))
    (folder / "locales" / "en-US.pak").write_bytes(b"pak")
    (folder / "locales" / "ko.pak").write_bytes(b"pak")
    for relative in extra:
        path = folder / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b"x")
    return folder


class NameTests(unittest.TestCase):
    def test_msi_names_follow_the_archive_names(self):
        self.assertEqual(build_msi.msi_name("x64"), "SID-windows-x86_64.msi")
        self.assertEqual(build_msi.msi_name("AMD64"), "SID-windows-x86_64.msi")
        self.assertEqual(build_msi.msi_name("arm64"), "SID-windows-arm64.msi")

    def test_identifiers_are_valid_short_and_different(self):
        names = ["a/b", "a_b", "a b", "a.b", "locales", "ü/ö", "x" * 300]
        identifiers = [build_msi.identifier("d", name) for name in names]
        self.assertEqual(len(set(identifiers)), len(names), "paths that clean up to the same text still differ")
        for identifier in identifiers:
            self.assertRegex(identifier, r"^[A-Za-z_][A-Za-z0-9_]*$")
            self.assertLessEqual(len(identifier), 72)

    def test_sid_exe_is_the_file_sid_wxs_refers_to(self):
        self.assertEqual(build_msi.file_id("SID.exe"), "SidExe")
        self.assertNotEqual(build_msi.file_id("locales/SID.exe"), "SidExe")


class SourceTests(unittest.TestCase):
    def test_a_complete_folder_passes_and_an_incomplete_one_is_described(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = make_package(Path(temp))
            self.assertEqual(build_msi.check_source(folder), [])
            (folder / ".sid-package").unlink()
            (folder / "SID.dll").unlink()
            problems = build_msi.check_source(folder)
            self.assertEqual(len(problems), 2)
            self.assertTrue(any(".sid-package" in problem for problem in problems))
            self.assertTrue(any("SID.dll" in problem for problem in problems))
            self.assertEqual(len(build_msi.check_source(Path(temp) / "missing")), 1)

    def test_scan_lists_dotfiles_root_first_and_everything_sorted(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = make_package(Path(temp), extra=("zeta/inner/a.bin", "alpha/b.bin"))
            folders = build_msi.scan_source(folder)
            self.assertEqual([name for name, _ in folders], ["", "alpha", "locales", "zeta/inner"])
            root_files = folders[0][1]
            self.assertIn(".sid-package", root_files)
            self.assertEqual(root_files, sorted(root_files))
            self.assertEqual(build_msi.count_files(folders), len(root_files) + 1 + 2 + 1)


class WarningTests(unittest.TestCase):
    def package(self, root: Path, marker="0.1.0\n", branded=True) -> Path:
        folder = make_package(root)
        (folder / ".sid-package").write_text(marker)
        data = b"MZ" + (brand_exe.build_version_info(version="0.1.0", original_name="SID.exe") if branded else b"")
        (folder / "SID.exe").write_bytes(data)
        return folder

    def test_a_branded_folder_of_the_right_version_has_no_warnings(self):
        with tempfile.TemporaryDirectory() as temp:
            self.assertEqual(build_msi.source_warnings(self.package(Path(temp)), "0.1.0"), [])

    def test_a_folder_that_was_not_branded_is_flagged(self):
        with tempfile.TemporaryDirectory() as temp:
            found = build_msi.source_warnings(self.package(Path(temp), branded=False), "0.1.0")
            self.assertEqual(len(found), 1)
            self.assertIn("brand_exe.py", found[0])

    def test_a_marker_of_another_version_is_flagged(self):
        with tempfile.TemporaryDirectory() as temp:
            found = build_msi.source_warnings(self.package(Path(temp), marker="0.0.9\n"), "0.1.0")
            self.assertEqual(len(found), 1)
            self.assertIn("0.0.9", found[0])

    def test_warnings_appear_in_the_dry_run_and_do_not_fail_it(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = self.package(Path(temp), branded=False)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                code = build_msi.main(["--dry-run", "--source", str(folder), "--version", "0.1.0", "--arch", "x64"])
            self.assertEqual(code, 0)
            self.assertIn("warning: SID.exe has no Sid version information", output.getvalue())


class FilesWxsTests(unittest.TestCase):
    def render(self, extra=()):
        with tempfile.TemporaryDirectory() as temp:
            folders = build_msi.scan_source(make_package(Path(temp), extra=extra))
        return build_msi.render_files_wxs(folders), folders

    def test_the_output_is_well_formed_and_deterministic(self):
        text, folders = self.render()
        ET.fromstring(text)
        self.assertEqual(text, build_msi.render_files_wxs(folders))

    def test_every_folder_has_a_component_with_an_hkcu_key_path(self):
        text, folders = self.render(extra=("a/b/c.bin",))
        root = ET.fromstring(text)
        components = list(root.iter(f"{NS}Component"))
        self.assertEqual(len(components), len(folders))
        keys = set()
        for component in components:
            values = component.findall(f"{NS}RegistryValue")
            self.assertEqual(len(values), 1)
            value = values[0]
            self.assertEqual((value.get("Root"), value.get("KeyPath"), value.get("Name")), ("HKCU", "yes", "Installed"))
            self.assertNotIn(value.get("Key"), keys, "no two components share a key path")
            keys.add(value.get("Key"))
            self.assertEqual(component.get("Guid"), "*")

    def test_every_folder_below_the_root_is_removed_on_uninstall(self):
        text, folders = self.render(extra=("a/b/c.bin",))
        root = ET.fromstring(text)
        removed = {item.get("Directory") for item in root.iter(f"{NS}RemoveFolder")}
        wanted = {item.get("Id") for item in root.iter(f"{NS}Directory")}
        self.assertTrue({build_msi.identifier("d", name) for name, _ in folders if name} <= wanted)
        self.assertEqual(removed, wanted)

    def test_a_folder_that_only_holds_folders_is_removed_too(self):
        text, folders = self.render(extra=("a/b/c.bin", "a/d.bin", "x/y/z/w.bin"))
        root = ET.fromstring(text)
        removed = {item.get("Directory") for item in root.iter(f"{NS}RemoveFolder")}
        every_folder = {"a", "a/b", "locales", "x", "x/y", "x/y/z"}
        self.assertEqual(removed, {build_msi.identifier("d", name) for name in every_folder})
        defined = {item.get("Id") for item in root.iter(f"{NS}Directory")}
        self.assertEqual(removed, defined, "every folder in the Directory table is removed on uninstall")
        ids = [item.get("Id") for item in root.iter(f"{NS}RemoveFolder")]
        self.assertEqual(len(ids), len(set(ids)))

    def test_directories_nest_and_components_point_at_them(self):
        text, _ = self.render(extra=("a/b/c.bin",))
        root = ET.fromstring(text)
        reference = root.find(f".//{NS}DirectoryRef")
        self.assertEqual(reference.get("Id"), "InstallFolder")
        defined = {}
        for directory in reference.iter(f"{NS}Directory"):
            defined[directory.get("Id")] = directory.get("Name")
        self.assertEqual(sorted(defined.values()), ["a", "b", "locales"])
        a = reference.find(f"{NS}Directory[@Name='a']")
        self.assertEqual(a.find(f"{NS}Directory").get("Name"), "b")
        for component in root.iter(f"{NS}Component"):
            self.assertTrue(component.get("Directory") == "InstallFolder" or component.get("Directory") in defined)

    def test_the_files_are_there_with_sources_under_payload_dir(self):
        text, folders = self.render()
        root = ET.fromstring(text)
        files = {item.get("Id"): item.get("Source") for item in root.iter(f"{NS}File")}
        self.assertEqual(len(files), build_msi.count_files(folders))
        self.assertEqual(files["SidExe"], "$(PayloadDir)\\SID.exe")
        self.assertIn("$(PayloadDir)\\.sid-package", files.values())
        self.assertIn("$(PayloadDir)\\locales\\en-US.pak", files.values())

    def test_odd_names_are_escaped(self):
        # Windows cannot hold a file name with `<` or `>`, so only the other systems try those.
        folder_name = "a&b 'c'" if sys.platform == "win32" else "a&b <c>"
        with tempfile.TemporaryDirectory() as temp:
            folder = make_package(Path(temp), extra=(f"{folder_name}/it's.bin",))
            text = build_msi.render_files_wxs(build_msi.scan_source(folder))
        root = ET.fromstring(text)
        sources = [item.get("Source") for item in root.iter(f"{NS}File")]
        self.assertIn(f"$(PayloadDir)\\{folder_name}\\it's.bin", sources)

    def test_all_ids_are_unique_and_valid(self):
        text, _ = self.render(extra=tuple(f"d{n}/f{n}.bin" for n in range(40)))
        ids = re.findall(r'\bId="([^"]+)"', text)
        self.assertEqual(len(ids), len(set(ids)))
        for identifier in ids:
            self.assertRegex(identifier, r"^[A-Za-z_][A-Za-z0-9_]*$")
            self.assertLessEqual(len(identifier), 72)


class SidWxsPairTests(unittest.TestCase):
    """Sid.wxs and the generated Files.wxs must fit each other."""

    def test_the_names_sid_wxs_uses_exist_in_the_generated_file(self):
        with tempfile.TemporaryDirectory() as temp:
            files = ET.fromstring(build_msi.render_files_wxs(build_msi.scan_source(make_package(Path(temp)))))
        sid = ET.parse(common.WXS).getroot()
        generated_groups = {item.get("Id") for item in files.iter(f"{NS}ComponentGroup")}
        for reference in sid.iter(f"{NS}ComponentGroupRef"):
            self.assertIn(reference.get("Id"), generated_groups)
        generated_files = {item.get("Id") for item in files.iter(f"{NS}File")}
        text = common.WXS.read_text(encoding="utf-8")
        for name in set(re.findall(r"\[#(\w+)\]", text)):
            self.assertIn(name, generated_files)
        directories = {item.get("Id") for item in sid.iter(f"{NS}Directory")}
        self.assertIn(files.find(f".//{NS}DirectoryRef").get("Id"), directories)

    def test_every_variable_sid_wxs_reads_is_defined_on_the_command_line(self):
        variables = build_msi.defines(source=Path("s"), version="0.1.0", arch="x64", icon=Path("i.ico"))
        text = common.WXS.read_text(encoding="utf-8")
        text = re.sub(r"<!--.*?-->", "", text, flags=re.DOTALL)
        wanted = set(re.findall(r"\$\((\w+)\)", text))
        self.assertTrue(wanted <= set(variables), wanted - set(variables))
        files = build_msi.render_files_wxs([("", ["SID.exe"])])
        self.assertTrue(set(re.findall(r"\$\((\w+)\)", files)) <= set(variables))


class CommandTests(unittest.TestCase):
    def test_the_wix_command(self):
        variables = build_msi.defines(source=Path("C:/p/SID-windows"), version="0.2.0-rc.1", arch="amd64", icon=Path("C:/t/Sid.ico"))
        self.assertEqual(variables["ProductVersion"], "0.2.0")
        self.assertEqual(variables["FullVersion"], "0.2.0-rc.1")
        self.assertEqual(variables["ProductCode"], common.product_code("0.2.0-rc.1", "x64"))
        command = build_msi.wix_command("wix", arch="amd64", variables=variables, output=Path("out.msi"), sources=[Path("Sid.wxs"), Path("Files.wxs")])
        self.assertEqual(command[:4], ["wix", "build", "-arch", "x64"])
        self.assertIn("WixToolset.Util.wixext", command)
        self.assertEqual(command[command.index("-pdbtype") + 1], "none")
        self.assertEqual(command[command.index("-o") + 1], "out.msi")
        self.assertEqual(command[-2:], ["Sid.wxs", "Files.wxs"])
        self.assertIn(f"ProductVersion=0.2.0", command)
        self.assertNotIn("{", variables["ProductCode"], "WiX takes a GUID without braces")

    def test_validation_is_a_separate_wix_command(self):
        self.assertEqual(build_msi.validate_command("wix", Path("a.msi")), ["wix", "msi", "validate", "a.msi"])

    def test_the_install_hint_names_the_tool_and_the_extension(self):
        hint = build_msi.install_hint()
        self.assertIn("dotnet tool install --global wix", hint)
        self.assertIn("wix extension add --global WixToolset.Util.wixext", hint)


class SigningTests(unittest.TestCase):
    class Module:
        def __init__(self, result):
            self.calls = []
            self.result = result

        def sign_authenticode(self, paths):
            self.calls.append(paths)
            return self.result

    def test_a_signing_hook_is_called_with_the_paths(self):
        module = self.Module(True)
        self.assertEqual(build_msi.sign_files([Path("a.msi")], module), "signed")
        self.assertEqual(module.calls, [["a.msi"]])

    def test_a_hook_that_has_nothing_to_sign_with_is_not_an_error(self):
        self.assertTrue(build_msi.sign_files([Path("a.msi")], self.Module(False)).startswith("not signed"))

    def test_a_module_without_the_hook_is_not_an_error(self):
        self.assertIn("has no", build_msi.sign_files([Path("a.msi")], object()))


class DryRunTests(unittest.TestCase):
    def run_main(self, *args):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = build_msi.main(list(args))
        return code, output.getvalue()

    def test_dry_run_prints_every_step_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as temp_name:
            # build_msi prints resolved paths; resolve here too, or a Windows runner's short
            # `RUNNER~1` temp folder is not the `runneradmin` one it prints.
            temp = Path(temp_name).resolve()
            folder = make_package(temp)
            out = temp / "dist"
            before = sorted(temp.rglob("*"))
            code, text = self.run_main("--dry-run", "--source", str(folder), "--version", "0.3.1", "--arch", "arm64", "--output-dir", str(out))
            self.assertEqual(code, 0)
            self.assertEqual(sorted(temp.rglob("*")), before)
            self.assertFalse(out.exists())
            self.assertIn("source folder", text)
            self.assertIn("ready", text)
            self.assertIn("would write <temp>/Files.wxs (9 files in 2 folders)", text)
            self.assertIn("would run wix build -arch arm64", text)
            self.assertIn("would run wix msi validate", text)
            self.assertIn("would sign the MSI", text)
            self.assertIn(str(out / "SID-windows-arm64.msi"), text)
            self.assertIn("SHA256SUMS", text)

    def test_dry_run_of_a_missing_folder_says_so_and_still_succeeds(self):
        code, text = self.run_main("--dry-run", "--source", "/no/such/SID-windows", "--version", "0.3.1", "--arch", "x64")
        self.assertEqual(code, 0)
        self.assertIn("NOT READY", text)

    def test_flags_turn_signing_and_validation_off(self):
        code, text = self.run_main("--dry-run", "--no-sign", "--no-validate", "--source", "/x", "--version", "0.3.1", "--arch", "x64")
        self.assertIn("would not sign", text)
        self.assertIn("would not validate", text)

    def test_a_version_an_msi_cannot_carry_is_refused_before_anything_else(self):
        with self.assertRaises(SystemExit) as caught, contextlib.redirect_stderr(io.StringIO()) as error:
            self.run_main("--dry-run", "--version", "300.0.0", "--arch", "x64")
        self.assertEqual(caught.exception.code, 2)
        self.assertIn("does not fit an MSI ProductVersion", error.getvalue())


@unittest.skipIf(sys.platform == "win32", "uses a shell-script stand-in for wix")
class WholeRunTests(unittest.TestCase):
    """build() with a fake `wix` that checks what it is given and writes the output file."""

    FAKE = """#!{python}
import sys, xml.etree.ElementTree as ET, pathlib
args = sys.argv[1:]
if args[:2] == ["msi", "validate"]:
    print("validated", args[2])
    sys.exit(int(pathlib.Path(__file__).with_name("validate-exit").read_text()) if pathlib.Path(__file__).with_name("validate-exit").exists() else 0)
assert args[0] == "build", args
out = pathlib.Path(args[args.index("-o") + 1])
defines = dict(a.split("=", 1) for a in args if "=" in a and not a.startswith("-"))
sources = [pathlib.Path(a) for a in args if a.endswith(".wxs")]
for source in sources:
    ET.parse(source)
assert pathlib.Path(defines["IconFile"]).read_bytes()[:4] == b"\\0\\0\\1\\0", "the icon is an .ico"
assert pathlib.Path(defines["PayloadDir"], ".sid-package").is_file()
assert pathlib.Path.cwd() != pathlib.Path(defines["PayloadDir"]).parent, "runs in a temporary folder"
out.write_bytes(b"MSI " + defines["ProductVersion"].encode() + b" " + defines["ProductCode"].encode())
(pathlib.Path(__file__).with_name("seen-args.txt")).write_text("\\n".join(args))
"""

    def make_fake_wix(self, folder: Path, validate_exit=None) -> Path:
        script = folder / "fake-wix"
        script.write_text(self.FAKE.format(python=sys.executable))
        script.chmod(script.stat().st_mode | stat.S_IXUSR)
        if validate_exit is not None:
            (folder / "validate-exit").write_text(str(validate_exit))
        return script

    def test_the_msi_is_built_copied_and_listed_in_the_checksums(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder = make_package(root)
            fake = self.make_fake_wix(root)
            out = root / "dist" / "0.1.0"
            out.mkdir(parents=True)
            (out / "SID-windows-x86_64.zip").write_bytes(b"zip")
            (out / "SHA256SUMS").write_text("stale\n")
            (out / "SHA256SUMS.sig").write_bytes(b"sig")
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                code = build_msi.main(["--source", str(folder), "--version", "0.1.0", "--arch", "x64", "--output-dir", str(out), "--wix", str(fake), "--no-sign"])
            self.assertEqual(code, 0)
            msi = out / "SID-windows-x86_64.msi"
            self.assertEqual(msi.read_bytes(), b"MSI 0.1.0 " + common.product_code("0.1.0", "x64").encode())
            self.assertEqual(sorted(path.name for path in out.iterdir()), ["SHA256SUMS", "SID-windows-x86_64.msi", "SID-windows-x86_64.zip"])
            sums = common.parse_checksums((out / "SHA256SUMS").read_text())
            self.assertEqual(sums["SID-windows-x86_64.msi"], common.sha256(msi))
            self.assertIn("ICE validation skipped", output.getvalue())

    def test_a_failing_wix_stops_the_run_and_leaves_no_msi(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            folder = make_package(root)
            fail = root / "fail-wix"
            fail.write_text(f"#!{sys.executable}\nimport sys\nsys.exit(3)\n")
            fail.chmod(fail.stat().st_mode | stat.S_IXUSR)
            out = root / "dist"
            with self.assertRaises(SystemExit) as caught, contextlib.redirect_stdout(io.StringIO()):
                build_msi.main(["--source", str(folder), "--version", "0.1.0", "--arch", "x64", "--output-dir", str(out), "--wix", str(fail), "--no-sign"])
            self.assertIn("wix build failed (3)", str(caught.exception))
            self.assertFalse(out.exists())

    def test_a_missing_wix_says_how_to_install_it(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = make_package(Path(temp))
            with self.assertRaises(SystemExit) as caught, contextlib.redirect_stdout(io.StringIO()):
                build_msi.main(["--source", str(folder), "--version", "0.1.0", "--arch", "x64", "--output-dir", str(Path(temp) / "o"), "--wix", str(Path(temp) / "nope"), "--no-sign"])
            self.assertIn("dotnet tool install", str(caught.exception))

    def test_an_incomplete_folder_is_refused_before_wix_runs(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = make_package(Path(temp))
            (folder / ".sid-package").unlink()
            with self.assertRaises(SystemExit) as caught, contextlib.redirect_stdout(io.StringIO()):
                build_msi.main(["--source", str(folder), "--version", "0.1.0", "--arch", "x64", "--output-dir", str(Path(temp) / "o"), "--wix", "never-run"])
            self.assertIn(".sid-package", str(caught.exception))


if __name__ == "__main__":
    unittest.main()

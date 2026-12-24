"""The setup program's file, without building it: the zip it carries, the runtime packed beside Sid, the plan."""
from __future__ import annotations

import contextlib
import hashlib
import io
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[1]))
sys.path.insert(0, str(HERE.parents[1] / "tests"))

import build_setup  # noqa: E402
import msvc_env  # noqa: E402
import setup_payload  # noqa: E402
from windows_release_support import bare_program  # noqa: E402


class Payload(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp())
        self.archive = self.folder / "sid.zip"
        self.archive.write_bytes(b"the zip" * 1000)

    def test_the_zip_goes_after_the_program_and_is_read_back(self):
        program = self.folder / "setup.exe"
        program.write_bytes(bare_program())
        setup_payload.append(program, self.archive)
        data = program.read_bytes()
        self.assertEqual(b"SIDSETUP" + struct.pack("<Q", 7000), data[1024:1040])
        program.write_bytes(data + b"a signature")
        self.assertEqual(hashlib.sha256(self.archive.read_bytes()).hexdigest(), setup_payload.payload_sha256(program))

    def test_a_program_that_already_carries_something_is_refused(self):
        program = self.folder / "setup.exe"
        program.write_bytes(bare_program() + b"x")
        with self.assertRaisesRegex(ValueError, "already has something"):
            setup_payload.append(program, self.archive)

    def test_a_file_that_is_no_program_or_carries_no_whole_zip_is_refused(self):
        program = self.folder / "setup.exe"
        for data in (b"not a program", bare_program(), bare_program() + b"SIDSETUP" + struct.pack("<Q", 9) + b"abc"):
            program.write_bytes(data)
            with self.assertRaises(ValueError):
                setup_payload.payload_sha256(program)

    def test_the_setup_program_is_made_and_listed(self):
        stub = self.folder / "stub.exe"
        stub.write_bytes(bare_program())
        out = self.folder / "dist"
        out.mkdir()
        (out / "SHA256SUMS").write_text("")
        with mock.patch.object(build_setup.brand_exe, "update_resources"), \
                mock.patch.object(build_setup.brand_exe, "load_icon_images", return_value=[]), \
                contextlib.redirect_stdout(io.StringIO()):
            made = build_setup.build(archive=self.archive, version="1.2.3", arch="x64", output_dir=out, sign=False,
                                     stub=stub)
        self.assertEqual(out / "SID-windows-x86_64-setup.exe", made)
        self.assertEqual(hashlib.sha256(self.archive.read_bytes()).hexdigest(), setup_payload.payload_sha256(made))
        self.assertIn("SID-windows-x86_64-setup.exe", (out / "SHA256SUMS").read_text())

    def test_the_plan_writes_nothing(self):
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            self.assertEqual(0, build_setup.main(["--dry-run", "--version", "1.2.3", "--arch", "x64",
                                                  "--output-dir", str(self.folder / "nowhere")]))
        self.assertIn("SID-windows-x86_64-setup.exe", said.getvalue())
        self.assertFalse((self.folder / "nowhere").exists())


class Runtime(unittest.TestCase):
    def test_the_runtime_of_the_build_tools_is_found(self):
        root = Path(tempfile.mkdtemp())
        library = root / "x64/Microsoft.VC145.CRT/vcruntime140.dll"
        library.parent.mkdir(parents=True)
        library.write_bytes(b"MZ")
        self.assertEqual([library], msvc_env.runtime_dlls("x86_64", {"VCToolsRedistDir": str(root)}))

    def test_a_shell_without_the_tools_says_what_is_missing(self):
        for environ in ({}, {"VCToolsRedistDir": tempfile.mkdtemp()}):
            with self.assertRaisesRegex(SystemExit, "vcruntime140.dll"):
                msvc_env.runtime_dlls("x86_64", environ)


if __name__ == "__main__":
    unittest.main()

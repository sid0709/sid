"""Tests for packaging/harness_pin.py: main builds the published sid-harness, a branch may build the sibling one."""
import io
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

from support import load

pin = load("sid_harness_pin", "packaging/harness_pin.py")

MANIFEST = """[workspace.dependencies]
sid-harness = "0.3.1"

[patch.crates-io]
block = { path = "third_party/block" }
# xattr 0.2.3 does not compile on Linux with libc 0.2.191: see its README.
xattr = { path = "third_party/xattr" }
"""
SIBLING = MANIFEST + 'sid-harness = { path = "../sid-harness" }\n'

LOCK = """version = 4

[[package]]
name = "serde"
version = "1.0.228"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "sid-harness"
version = "0.3.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "a282a2b0e56ea06eaf09d6a0c1091aaf11e7ccc83329a7fe03ee0e177e61cd8b"
"""
LOCK_FROM_PATH = LOCK.replace(
    'version = "0.3.1"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\n'
    'checksum = "a282a2b0e56ea06eaf09d6a0c1091aaf11e7ccc83329a7fe03ee0e177e61cd8b"\n',
    'version = "0.4.0"\n',
)


def checkout(manifest, lock):
    folder = Path(tempfile.mkdtemp())
    (folder / "Cargo.toml").write_text(manifest)
    (folder / "Cargo.lock").write_text(lock)
    return folder


class HarnessPinTests(unittest.TestCase):
    def test_the_published_crate_passes_beside_other_patches(self):
        self.assertEqual(pin.patched(MANIFEST), [])
        self.assertEqual(pin.lock_sources(LOCK), [pin.REGISTRY])
        self.assertEqual(pin.problems(checkout(MANIFEST, LOCK)), [])

    def test_a_branch_on_the_sibling_checkout_is_named(self):
        self.assertEqual(pin.patched(SIBLING), ["patch.crates-io"])
        self.assertEqual(pin.lock_sources(LOCK_FROM_PATH), [""])
        found = pin.problems(checkout(SIBLING, LOCK_FROM_PATH))
        self.assertEqual(len(found), 2)
        self.assertIn("Cargo.toml: [patch.crates-io]", found[0])
        self.assertIn("a path", found[1])

    def test_the_crate_s_own_patch_table_and_a_config_patch_are_named(self):
        own = MANIFEST + '\n[patch.crates-io.sid-harness]\npath = "../sid-harness"\n'
        self.assertEqual(pin.patched(own), ["patch.crates-io.sid-harness"])
        folder = checkout(MANIFEST, LOCK)
        (folder / ".cargo").mkdir()
        (folder / ".cargo" / "config.toml").write_text(
            '[patch.crates-io]\n"sid-harness" = { path = "../sid-harness" }\n'
        )
        self.assertEqual(len(pin.problems(folder)), 1)

    def test_a_comment_or_another_table_is_not_a_patch(self):
        commented = MANIFEST + '# sid-harness = { path = "../sid-harness" }\n'
        self.assertEqual(pin.patched(commented), [])
        dependency = '[workspace.dependencies]\nsid-harness = { path = "../sid-harness" }\n'
        self.assertEqual(pin.patched(dependency), [])

    def test_main_exits_one_and_says_what_to_do(self):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            self.assertEqual(pin.main(["--root", str(checkout(SIBLING, LOCK_FROM_PATH))]), 1)
        self.assertIn("cargo update -p sid-harness", err.getvalue())
        with redirect_stdout(out), redirect_stderr(err):
            self.assertEqual(pin.main(["--root", str(checkout(MANIFEST, LOCK))]), 0)
        self.assertIn("pinned to crates.io", out.getvalue())


if __name__ == "__main__":
    unittest.main()

"""What the tests of packaging/cef-build/build.py share: the loaded script and the sample texts and index they use.

Split out of test_cef_build.py (the rest of its tests are in test_cef_build_layout.py and test_cef_build_run.py)."""
from support import load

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

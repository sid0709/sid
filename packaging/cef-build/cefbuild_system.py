"""Parsing what the system says, and reading the machine's memory (split out of build.py)."""

from __future__ import annotations

import platform
import re
import subprocess
from pathlib import Path
from typing import Optional, Sequence, Tuple


# ---- Parsing what the system says --------------------------------------------------------------

def parse_xcode_version(text: str) -> Tuple[str, str]:
    """("27.2", "27B52") from the output of `xcodebuild -version`, or ("", "")."""
    version = re.search(r"Xcode\s+([\d.]+)", text)
    build = re.search(r"Build version\s+(\w+)", text)
    return (version.group(1) if version else "", build.group(1) if build else "")


def parse_vm_stat(text: str) -> Optional[float]:
    """The bytes the Mac can give a program without swapping (free, inactive and speculative pages)."""
    page = re.search(r"page size of (\d+) bytes", text)
    if not page:
        return None
    pages = 0
    for label in ("Pages free", "Pages inactive", "Pages speculative"):
        found = re.search(rf"{label}:\s+(\d+)", text)
        if found:
            pages += int(found.group(1))
    return float(pages * int(page.group(1)))


def parse_swapusage(text: str) -> Optional[Tuple[float, float]]:
    """(total, used) in bytes from `sysctl vm.swapusage` (… total = 9216.00M  used = 8338.12M …)."""
    found = re.search(r"total = ([\d.]+)([MG]).*?used = ([\d.]+)([MG])", text)
    if not found:
        return None
    unit = {"M": 1024 ** 2, "G": 1024 ** 3}
    return float(found.group(1)) * unit[found.group(2)], float(found.group(3)) * unit[found.group(4)]


def version_tuple(text: str) -> Tuple[int, ...]:
    return tuple(int(part) for part in re.findall(r"\d+", text))


def parse_gni_string(text: str, name: str) -> Optional[str]:
    """The value of `name = "..."` in a .gni file (the first one)."""
    found = re.search(rf'^\s*{re.escape(name)}\s*=\s*"([^"]*)"', text, re.MULTILINE)
    return found.group(1) if found else None


def parse_ninja_progress(line: str) -> Optional[Tuple[int, int]]:
    """(done, total) from a ninja status line such as `[1234/45678] CXX obj/...`."""
    found = re.match(r"^\[(\d+)/(\d+)\]", line)
    return (int(found.group(1)), int(found.group(2))) if found else None


def human_seconds(seconds: float) -> str:
    seconds = int(max(0, seconds))
    hours, rest = divmod(seconds, 3600)
    minutes, secs = divmod(rest, 60)
    if hours:
        return f"{hours}h{minutes:02d}m"
    if minutes:
        return f"{minutes}m{secs:02d}s"
    return f"{secs}s"


def run_capture(argv: Sequence[str], timeout: int = 20) -> str:
    try:
        result = subprocess.run(list(argv), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                universal_newlines=True, timeout=timeout)
        return result.stdout.strip()
    except (OSError, subprocess.TimeoutExpired):
        return ""


def system_memory() -> Tuple[float, Optional[float], Optional[Tuple[float, float]]]:
    """(total bytes, bytes available without swapping, (swap total, swap used)); the last two may be None."""
    system = platform.system()
    if system == "Darwin":
        total = float(int(run_capture(["sysctl", "-n", "hw.memsize"]) or 0))
        return total, parse_vm_stat(run_capture(["vm_stat"])), parse_swapusage(run_capture(["sysctl", "vm.swapusage"]))
    if system == "Linux":
        try:
            info = {line.split(":")[0]: int(line.split()[1]) * 1024 for line in Path("/proc/meminfo").read_text().splitlines()
                    if len(line.split()) >= 2}
            swap = (float(info.get("SwapTotal", 0)), float(info.get("SwapTotal", 0) - info.get("SwapFree", 0)))
            return float(info["MemTotal"]), float(info.get("MemAvailable", 0)), swap
        except (OSError, KeyError, ValueError):
            return 0.0, None, None
    if system == "Windows":
        try:
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong), ("total", ctypes.c_ulonglong),
                            ("avail", ctypes.c_ulonglong), ("totalpage", ctypes.c_ulonglong),
                            ("availpage", ctypes.c_ulonglong), ("totalvirt", ctypes.c_ulonglong),
                            ("availvirt", ctypes.c_ulonglong), ("extended", ctypes.c_ulonglong)]
            status = Status()
            status.length = ctypes.sizeof(Status)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status))  # type: ignore[attr-defined]
            return float(status.total), float(status.avail), None
        except Exception:
            return 0.0, None, None
    return 0.0, None, None

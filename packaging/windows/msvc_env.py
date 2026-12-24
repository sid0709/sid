"""Loads the MSVC developer environment on Windows, so that packaging/build.py runs from any shell.

CEF's sandbox library is built with CMake and Ninja, which need cl.exe and the Windows SDK on the environment. A shell
that already is a developer shell (vcvars*.bat ran in it) is left as it is.
"""
import os
from pathlib import Path
import subprocess

# Visual Studio's component and vcvarsall.bat's argument, for each of build.py's architectures.
TOOLS = {
    "x86_64": ("Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "amd64"),
    "aarch64": ("Microsoft.VisualStudio.Component.VC.Tools.ARM64", "arm64"),
}


def vswhere_path(environ):
    program_files = environ.get("ProgramFiles(x86)", r"C:\Program Files (x86)")
    return Path(program_files) / "Microsoft Visual Studio/Installer/vswhere.exe"


def find_vcvarsall(architecture, environ):
    """vcvarsall.bat of the newest Visual Studio (or Build Tools) that has the C++ tools, or None."""
    vswhere = vswhere_path(environ)
    if not vswhere.is_file():
        return None
    found = subprocess.run(
        [str(vswhere), "-latest", "-products", "*", "-requires", TOOLS[architecture][0], "-property", "installationPath",
         "-utf8"],
        check=True, stdout=subprocess.PIPE, encoding="utf-8",
    ).stdout.strip()
    script = Path(found) / "VC/Auxiliary/Build/vcvarsall.bat"
    return script if found and script.is_file() else None


def runtime_dlls(architecture, environ=os.environ):
    """The Visual C++ runtime DLLs that Sid's own DLL needs, from the redistributable folder of the build tools. They go
    beside Sid (Microsoft allows that), so that a PC without the Visual C++ Redistributable still starts it."""
    folder = {"x86_64": "x64", "aarch64": "arm64"}[architecture]
    root = environ.get("VCToolsRedistDir", "")
    found = sorted(Path(root).glob(f"{folder}/Microsoft.VC*.CRT/vcruntime140.dll")) if root else []
    if not found:
        raise SystemExit("vcruntime140.dll was not found below VCToolsRedistDir: build from a shell with Visual "
                         "Studio's C++ tools.")
    return [found[-1]]


def parse_environment(text):
    """The variables in the output of cmd's `set`. Its own drive entries begin with `=` and are left out."""
    pairs = (line.partition("=") for line in text.splitlines())
    return {name: value for name, equals, value in pairs if name and equals}


def load(architecture, environ=os.environ):
    """Adds the developer environment to `environ`. Returns a sentence for the log, or None when there was one."""
    if environ.get("VSCMD_VER"):
        return None
    script = find_vcvarsall(architecture, environ)
    if script is None:
        raise SystemExit("Visual Studio's C++ tools were not found. Install Visual Studio or its Build Tools with the "
                         "\"Desktop development with C++\" workload.")
    # One string, not a list: cmd.exe does not read the quoting that subprocess would give a list. /u makes `set`
    # write UTF-16, so that a path outside the console's code page survives.
    output = subprocess.run(f'cmd.exe /u /s /c ""{script}" {TOOLS[architecture][1]} >nul && set"',
                            check=True, stdout=subprocess.PIPE, env=dict(environ)).stdout
    environ.update(parse_environment(output.decode("utf-16-le", errors="replace")))
    return f"MSVC environment from {script}"

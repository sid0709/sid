"""The Flatpak manifest and the flatpak-builder and flatpak commands (split out of build_linux.py)."""

from __future__ import annotations

import re
from pathlib import Path

from build_linux_config import APP_ID, FLATHUB_REPO, FLATPAK_ARCH, FLATPAK_BRANCH
from build_linux_names import artifact_arch
from build_linux_nfpm import yaml_text


# ---- Flatpak -----------------------------------------------------------------------------------

_PATH_LINE = re.compile(r"^(?P<indent>\s*(?:-\s+)?path:\s*)(?P<value>\S.*?)\s*$")


def render_flatpak_manifest(text: str, manifest_dir: Path, source: Path, *,
                            copied=("sid-launcher.sh", f"{APP_ID}.metainfo.xml")) -> str:
    """The manifest for a build somewhere else than packaging/linux/flatpak: every `path:` becomes absolute
    (they are written relative to the manifest), the application folder becomes `source`, and the
    files named in `copied` (the launcher, and the metainfo with this build's release) are taken from the
    folder the new manifest is written to."""
    lines = []
    for line in text.splitlines():
        match = _PATH_LINE.match(line)
        if match is None:
            lines.append(line)
            continue
        value = match.group("value").strip("'\"")
        name = value.rstrip("/").rsplit("/", 1)[-1]
        if value.rstrip("/").endswith("target/SID-linux"):
            replacement = str(source)
        elif name in copied:
            replacement = name
        else:
            replacement = str((manifest_dir / value).resolve())
        lines.append(f"{match.group('indent')}{yaml_text(replacement)}")
    return "\n".join(lines) + "\n"


def flatpak_builder_command(tool: str, manifest: Path, build_dir: Path, repo: Path, arch: str) -> list[str]:
    return [tool, "--force-clean", "--user", "--disable-rofiles-fuse", "--install-deps-from=flathub",
            f"--arch={FLATPAK_ARCH[artifact_arch(arch)]}", f"--default-branch={FLATPAK_BRANCH}",
            f"--repo={repo}", str(build_dir), str(manifest)]


def flatpak_bundle_command(flatpak: str, repo: Path, output: Path, arch: str) -> list[str]:
    return [flatpak, "build-bundle", f"--arch={FLATPAK_ARCH[artifact_arch(arch)]}",
            f"--runtime-repo={FLATHUB_REPO}", str(repo), str(output), APP_ID, FLATPAK_BRANCH]

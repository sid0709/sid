"""The nfpm.yaml and the nfpm command for the deb and rpm (split out of build_linux.py)."""

from __future__ import annotations

import json
import os
from pathlib import Path
from string import Template

from build_linux_config import (
    APPARMOR_PROFILE, APP_ID, BINARY, DEFAULT_MAINTAINER, DESKTOP_FILE, DESKTOP_ID, ICON_DIR, ICON_SIZES,
    INSTALL_DIR, NFPM_ARCH, NFPM_TEMPLATE, REPOSITORY_URL, SCRIPTS_DIR,
)
from build_linux_libraries import DEB_PROVIDES, dependencies
from build_linux_names import artifact_arch, check_version
from build_linux_source import PackagedFile


# ---- deb and rpm (nfpm) ------------------------------------------------------------------------


def yaml_text(value: str) -> str:
    """A YAML double-quoted string: JSON's escapes are YAML's."""
    return json.dumps(value, ensure_ascii=False)


def yaml_list(key: str, values: list[str] | tuple[str, ...]) -> str:
    """A top-level block sequence, or nothing when there is nothing to list."""
    if not values:
        return ""
    return key + ":\n" + "\n".join(f"  - {yaml_text(value)}" for value in values)


def _entry(src: str, dst: str, mode: int | None = None, kind: str | None = None) -> list[str]:
    lines = [f"  - src: {yaml_text(src)}", f"    dst: {yaml_text(dst)}"]
    if kind:
        lines.append(f"    type: {kind}")
    if mode is not None:
        lines += ["    file_info:", f"      mode: 0{mode:o}", "      owner: root", "      group: root"]
    return lines


def nfpm_contents(source: Path, files: list[PackagedFile], *, desktop: Path = DESKTOP_FILE,
                  metainfo: Path, profile: Path = APPARMOR_PROFILE, icon_dir: Path = ICON_DIR) -> list[str]:
    """The `contents:` entries: the application folder file by file (so that chrome-sandbox can carry its own
    mode), the symlink on PATH, the desktop file, icons, metainfo and the AppArmor profile that postinst
    copies where AppArmor 4 exists."""
    lines: list[str] = []
    for packaged in files:
        lines += _entry(str(source / packaged.relative), f"{INSTALL_DIR}/{packaged.relative}", packaged.mode)
    lines += _entry(f"{INSTALL_DIR}/{BINARY}", f"/usr/bin/{BINARY}", kind="symlink")
    lines += _entry(str(desktop), f"/usr/share/applications/{DESKTOP_ID}", 0o644)
    for size in ICON_SIZES:
        lines += _entry(str(icon_dir / f"AppIcon-{size}.png"),
                        f"/usr/share/icons/hicolor/{size}x{size}/apps/{APP_ID}.png", 0o644)
    lines += _entry(str(metainfo), f"/usr/share/metainfo/{APP_ID}.metainfo.xml", 0o644)
    lines += _entry(str(profile), "/usr/share/sid-browser/apparmor/sid", 0o644)
    return lines


def render_nfpm(fmt: str, *, version: str, arch: str, contents: list[str], template: str | None = None,
                maintainer: str | None = None, scripts_dir: Path = SCRIPTS_DIR) -> str:
    """The nfpm.yaml for one format. nFPM has no template language of its own, so this fills the $-placeholders
    of packaging/linux/nfpm.yaml; a placeholder left without a value is an error."""
    if fmt not in ("deb", "rpm"):
        raise ValueError(f"nfpm builds deb and rpm, not {fmt!r}.")
    text = NFPM_TEMPLATE.read_text(encoding="utf-8") if template is None else template
    values = {
        "arch": NFPM_ARCH[artifact_arch(arch)],
        "version": yaml_text(check_version(version)),
        "release": yaml_text("1"),
        "maintainer": yaml_text(maintainer or os.environ.get("SID_MAINTAINER") or DEFAULT_MAINTAINER),
        "homepage": yaml_text(REPOSITORY_URL),
        "license": yaml_text("Proprietary"),
        "depends": yaml_list("depends", dependencies(fmt, required=True)),
        "recommends": yaml_list("recommends", dependencies(fmt, required=False)),
        "provides": yaml_list("provides", DEB_PROVIDES if fmt == "deb" else ()),
        "contents": "\n".join(contents),
        "postinstall": yaml_text(str(scripts_dir / "postinst.sh")),
        "preremove": yaml_text(str(scripts_dir / "prerm.sh")),
        "postremove": yaml_text(str(scripts_dir / "postrm.sh")),
    }
    return Template(text).substitute(values)


def nfpm_command(tool: str, fmt: str, config: Path, output: Path) -> list[str]:
    return [tool, "package", "--packager", fmt, "--config", str(config), "--target", str(output)]

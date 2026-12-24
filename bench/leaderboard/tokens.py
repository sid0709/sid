"""Turns Sid's Astryx design tokens into CSS.

The values are read from the Rust sources of `sid/crates/design-tokens`, so the page holds no copy of them that could drift.
"""

from __future__ import annotations

import re
from pathlib import Path

LAYER = re.compile(
    r"ring\(\s*rgba\((\w+),\s*([\d.]+)\),?\s*\)"
    r"|layer\(\s*([\d.]+),\s*([\d.]+),\s*rgba\((\w+),\s*([\d.]+)\),?\s*\)"
)


def named(text: str) -> str:
    """A Rust name as a CSS one."""
    return text.lower().replace("_", "-")


def color(value: str, alpha: str | None, constants: dict[str, str]) -> str:
    """`0xRRGGBB` or a constant's name, as a CSS colour."""
    value = constants.get(value, value)
    red, green, blue = (int(value[at : at + 2], 16) for at in (2, 4, 6))
    return f"rgb({red} {green} {blue})" if alpha is None else f"rgb({red} {green} {blue} / {alpha})"


def shadow(body: str, constants: dict[str, str]) -> str:
    """The layers of one shadow as a `box-shadow` value, in the order they are written."""
    layers = []
    for match in LAYER.finditer(body):
        ring, ring_alpha, y, blur, name, alpha = match.groups()
        if ring:
            layers.append(f"0 0 0 1px {color(ring, ring_alpha, constants)}")
        else:
            layers.append(f"0 {float(y):g}px {float(blur):g}px {color(name, alpha, constants)}")
    return ", ".join(layers)


def theme(source: str, which: str) -> dict[str, str]:
    """The colours and shadows of `LIGHT` or `DARK`, by CSS name."""
    constants = dict(re.findall(r"^const (\w+): u32 = (0x[0-9A-Fa-f]{6});", source, re.M))
    block = re.search(rf"pub const {which}: Tokens = Tokens \{{\n(.*?)\n\}};", source, re.S)
    if not block:
        raise ValueError(f"themes.rs has no {which} tokens")
    values = {}
    for name, body in re.findall(r"^    (\w+): (.*?)(?=^    \w+: |\Z)", block.group(1), re.M | re.S):
        body = body.strip().rstrip(",")
        if body.startswith("&["):
            values[named(name)] = shadow(body, constants)
        elif hexed := re.fullmatch(r"hex\((\w+)\)", body):
            values[named(name)] = color(hexed.group(1), None, constants)
        elif washed := re.fullmatch(r"rgba\((\w+),\s*([\d.]+)\)", body):
            values[named(name)] = color(washed.group(1), washed.group(2), constants)
    return values


def scale(source: str) -> dict[str, str]:
    """Corners, type, motion, Sid's blue and the agent's gradient, by CSS name."""
    values = {}
    radius = re.search(r"pub mod radius \{(.*?)\n\}", source, re.S)
    for name, size in re.findall(r"pub const (\w+): Pixels = px\(([\d.]+)\);", radius.group(1) if radius else ""):
        values[f"radius-{named(name)}"] = f"{float(size):g}px"
    for name, size, line in re.findall(r"pub const (\w+): Step = step\(([\d.]+), ([\d.]+)\);", source):
        values[f"text-{named(name)}"] = f"{float(size):g}px"
        values[f"line-{named(name)}"] = f"{float(line):g}px"
    for name, millis in re.findall(r"pub const (\w+): Duration = Duration::from_millis\((\d+)\);", source):
        values[f"time-{named(name)}"] = f"{millis}ms"
    if curve := re.search(r"pub const CURVE: \[f32; 4\] = \[([^\]]+)\];", source):
        values["curve"] = f"cubic-bezier({', '.join(f'{float(n):g}' for n in curve.group(1).split(','))})"
    if blue := re.search(r"pub const SID_BLUE: Rgba = hex\((0x\w{6})\);", source):
        values["sid-blue"] = color(blue.group(1), None, {})
    if mark := re.search(r"pub const AGENT_MARK: \[Rgba; 5\] = \[(.*?)\];", source, re.S):
        for index, value in enumerate(re.findall(r"hex\((0x\w{6})\)", mark.group(1)), 1):
            values[f"agent-{index}"] = color(value, None, {})
    return values


def declarations(values: dict[str, str]) -> str:
    return "".join(f"  --ax-{name}: {value};\n" for name, value in values.items())


def rules(crate: Path) -> str:
    """Both themes as variables of `.app`. Dark follows the system unless the page's switch says otherwise."""
    themes = (crate / "src/themes.rs").read_text(encoding="utf-8")
    shared = scale((crate / "src/scale.rs").read_text(encoding="utf-8"))
    light, dark = theme(themes, "LIGHT"), theme(themes, "DARK")
    return (
        f".app {{\n  color-scheme: light;\n{declarations(shared)}{declarations(light)}}}\n"
        f"@media (prefers-color-scheme: dark) {{\n.app.auto {{\n  color-scheme: dark;\n{declarations(dark)}}}\n}}\n"
        f".app.dark {{\n  color-scheme: dark;\n{declarations(dark)}}}\n"
    )

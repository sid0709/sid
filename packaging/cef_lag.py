#!/usr/bin/env python3
"""Compare the CEF version Sid is pinned to with the newest stable CEF build.

Chrome ships a security release about every two weeks, and an engine that stays on an old major
misses fixes that are already public. This prints how many Chromium majors the pin is behind and
exits 1 when that is more than --max-lag (default 1). It only reads CEF's public build index.

    python3 packaging/cef_lag.py                      # macOS arm64, the pinned distribution
    python3 packaging/cef_lag.py --platform windows64 --max-lag 0
    python3 packaging/cef_lag.py --index index.json   # a saved copy of the index, no network
"""
import argparse
import json
import os
from pathlib import Path
import re
import sys
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "third_party/cef/manifest.toml"
DEFAULT_INDEX = "https://cef-builds.spotifycdn.com/index.json"


def manifest_value(key):
    """The quoted value of `key = "..."` in third_party/cef/manifest.toml."""
    for line in MANIFEST.read_text().splitlines():
        match = re.match(rf'\s*{re.escape(key)}\s*=\s*"([^"]*)"', line)
        if match:
            return match.group(1)
    raise SystemExit(f"{MANIFEST} has no {key}.")


def version_key(version):
    """`156.0.31+g1234+chromium-156.0.8078.100` as (156, 0, 31), for ordering."""
    return tuple(int(part) for part in re.findall(r"\d+", version.split("+")[0]))


def load_index(source):
    if os.path.isfile(source):
        return json.loads(Path(source).read_text())
    request = urllib.request.Request(source, headers={"User-Agent": "sid-cef-lag/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def newest_stable(index, platform, distribution):
    """The newest stable build of `platform` that ships `distribution`, or None."""
    versions = index.get(platform, {}).get("versions", [])
    stable = [
        version
        for version in versions
        if version.get("channel") == "stable"
        and any(file.get("type") == distribution for file in version.get("files", []))
    ]
    return max(stable, key=lambda version: version_key(version["cef_version"]), default=None)


def major(version):
    """Chromium's major number: CEF versions start with it."""
    return version_key(version)[0]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--platform", default="macosarm64",
        help="a key of CEF's index: macosarm64, macosx64, windows64, windowsarm64, linux64, linuxarm64")
    parser.add_argument("--max-lag", type=int, default=1, help="the most majors the pin may be behind (default 1)")
    parser.add_argument("--index", default=DEFAULT_INDEX, help="the index's address or a saved copy of it")
    args = parser.parse_args()

    pinned = manifest_value("version")
    distribution = manifest_value("distribution")
    latest = newest_stable(load_index(args.index), args.platform, distribution)
    if latest is None:
        raise SystemExit(f"No stable {distribution} build of {args.platform} in {args.index}.")
    lag = max(0, major(latest["cef_version"]) - major(pinned))
    print(f"Pinned CEF {pinned} (Chromium {major(pinned)}), {distribution} distribution.")
    print(f"Newest stable CEF {latest['cef_version'].split('+')[0]} (Chromium {latest['chromium_version']}).")
    print(f"The pin is {lag} Chromium major{'s' if lag != 1 else ''} behind; the limit is {args.max_lag}.")
    if lag > args.max_lag:
        print("Update it: see docs/cef-update.md.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

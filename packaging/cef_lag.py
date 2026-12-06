#!/usr/bin/env python3
"""Compare the CEF version Sid is pinned to with the newest stable CEF build.

Chrome ships a security release about every two weeks, and an engine that stays on an old major
misses fixes that are already public. This prints how many Chromium majors the pin is behind and
exits 1 when that is more than --max-lag (default 1). It only reads CEF's public build index.

    python3 packaging/cef_lag.py                      # macOS arm64, the pinned distribution
    python3 packaging/cef_lag.py --platform windows64 --max-lag 0
    python3 packaging/cef_lag.py --index index.json   # a saved copy of the index, no network
    python3 packaging/cef_lag.py --codecs https://github.com/<owner>/<repo>/releases/download/cef-158.0.7-codecs/index.json

With --codecs it also looks at the codec-enabled CEF that packaging/cef-build makes (docs/cef-codecs.md): its index
is in CEF's own format, and the build comes weeks after the Spotify one because compiling Chromium takes a day, so
it is expected to trail the newest stable build by a little. It is a problem when it is older than the pin (a release
would not find its SDK) or more than --codecs-max-lag majors behind (CEF's stable majors are even, so 2 allows one release).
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


def codecs_report(codec_index, platform, distribution, pinned, latest, max_lag, source="the codec index"):
    """(lines, problem) about the codec-enabled build in `codec_index`: whether it is the pin, whether a release made
    with it would find its SDK, and how far it is behind the newest stable build of CEF."""
    build = newest_stable(codec_index, platform, distribution)
    if build is None:
        return [f"The codec-enabled index {source} has no {distribution} build of {platform}: build one (docs/cef-codecs.md)."], True
    version = build["cef_version"]
    lines = [f"Codec-enabled CEF {version.split('+')[0]} (Chromium {build.get('chromium_version', '?')}) in {source}."]
    problem = False
    if version_key(version) < version_key(pinned):
        lines.append(f"The pin is {pinned}, which is newer: a release built from the pin cannot find its SDK in that index. "
                     "Build the codec-enabled CEF again for the pin (docs/cef-codecs.md).")
        problem = True
    elif version_key(version) > version_key(pinned):
        lines.append(f"It is newer than the pin {pinned}: move the pin to it (docs/cef-update.md) or the release uses the older engine.")
        problem = True
    else:
        lines.append("It is the pinned version.")
    lag = max(0, major(latest["cef_version"]) - major(version))
    lines.append(f"It is {lag} Chromium major{'s' if lag != 1 else ''} behind the newest stable CEF; the limit is {max_lag}.")
    if lag > max_lag:
        lines.append("Build a newer one: docs/cef-codecs.md.")
        problem = True
    return lines, problem


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--platform", default="macosarm64",
        help="a key of CEF's index: macosarm64, macosx64, windows64, windowsarm64, linux64, linuxarm64")
    parser.add_argument("--max-lag", type=int, default=1, help="the most majors the pin may be behind (default 1)")
    parser.add_argument("--index", default=DEFAULT_INDEX, help="the index's address or a saved copy of it")
    parser.add_argument("--codecs-max-lag", type=int, default=2,
        help="the most majors the codec-enabled build may be behind (default 2: CEF's stable majors are even, and a build "
             "takes a day, so one CEF release behind is normal)")
    parser.add_argument("--codecs", default=os.environ.get("SID_CEF_CODECS_INDEX", ""),
        help="also check the codec-enabled CEF: the address (or a saved copy) of its index.json; default: $SID_CEF_CODECS_INDEX")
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
    failed = False
    if lag > args.max_lag:
        print("Update it: see docs/cef-update.md.")
        failed = True
    if args.codecs:
        try:
            codec_index = load_index(args.codecs)
        except (OSError, ValueError) as error:
            print(f"The codec-enabled index {args.codecs} could not be read: {error}")
            return 1
        lines, problem = codecs_report(codec_index, args.platform, distribution, pinned, latest, args.codecs_max_lag, args.codecs)
        print("\n".join(lines))
        failed = failed or problem
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())

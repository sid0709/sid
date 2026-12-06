"""Verify and stage the Chrome for Testing driver used by Sid's development builds."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import tempfile
import tomllib
from urllib.request import urlopen
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parent.parent
LOCK = ROOT / "packaging/webdriver.lock.json"
CEF_MANIFEST = ROOT / "third_party/cef/manifest.toml"
ORIGIN = "https://storage.googleapis.com/chrome-for-testing-public"
PLATFORMS = ("linux-arm64", "linux64", "mac-arm64", "mac-x64", "win32", "win64")
MAX_ARCHIVE = 64 * 1024 * 1024


def chrome_build(version):
    if not re.fullmatch(r"[0-9]+(?:\.[0-9]+){3}", version):
        raise ValueError(f"Invalid Chromium version: {version}")
    return version.rsplit(".", 1)[0]


def read_lock():
    lock = json.loads(LOCK.read_text(encoding="utf-8"))
    cef_version = tomllib.loads(CEF_MANIFEST.read_text(encoding="utf-8"))["version"]
    if lock["cef"] != cef_version:
        raise ValueError(f"ChromeDriver lock is for CEF {lock['cef']}, expected {cef_version}")
    if chrome_build(lock["chromium"]) != chrome_build(lock["driver"]):
        raise ValueError("ChromeDriver must match Chromium's major, minor and build")
    return lock


def download(version, platform, archive):
    url = f"{ORIGIN}/{version}/{platform}/chromedriver-{platform}.zip"
    with urlopen(url, timeout=30) as response, archive.open("wb") as output:
        if response.geturl() != url:
            raise ValueError("Unexpected ChromeDriver download redirect")
        digest = hashlib.sha256()
        total = 0
        while chunk := response.read(1024 * 1024):
            total += len(chunk)
            if total > MAX_ARCHIVE:
                raise ValueError("ChromeDriver download exceeds the size limit")
            digest.update(chunk)
            output.write(chunk)
    return digest.hexdigest()


def verified_digest(actual, expected):
    if not re.fullmatch(r"[0-9a-f]{64}", expected) or actual != expected:
        raise ValueError("ChromeDriver archive failed SHA-256 verification")


def install(lock, platform, destination):
    expected = lock["sha256"].get(platform)
    if expected is None:
        raise ValueError(f"ChromeDriver has no pinned SHA-256 for {platform}")
    if destination.exists():
        raise ValueError(f"Destination already exists: {destination}")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as temporary:
        temporary = Path(temporary)
        archive = temporary / "driver.zip"
        actual = download(lock["driver"], platform, archive)
        verified_digest(actual, expected)
        staged = temporary / "driver"
        staged.mkdir()
        binary = "chromedriver.exe" if platform.startswith("win") else "chromedriver"
        names = (binary, "LICENSE.chromedriver", "THIRD_PARTY_NOTICES.chromedriver")
        with ZipFile(archive) as files:
            for name in names:
                member = files.getinfo(f"chromedriver-{platform}/{name}")
                if member.file_size > MAX_ARCHIVE:
                    raise ValueError(f"Oversized ChromeDriver archive member: {name}")
                with files.open(member) as source, (staged / name).open("xb") as output:
                    shutil.copyfileobj(source, output)
        (staged / binary).chmod(0o755)
        staged.rename(destination)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=PLATFORMS)
    command = parser.add_mutually_exclusive_group(required=True)
    command.add_argument("--output", type=Path, help="stage a verified driver in this directory")
    command.add_argument("--print-sha256", action="store_true", help="review a candidate lock digest")
    args = parser.parse_args()
    try:
        lock = read_lock()
        if args.print_sha256:
            with tempfile.TemporaryDirectory() as temporary:
                print(download(lock["driver"], args.platform, Path(temporary) / "driver.zip"))
        else:
            install(lock, args.platform, args.output)
    except (OSError, ValueError, KeyError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()

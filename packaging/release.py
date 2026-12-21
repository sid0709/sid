#!/usr/bin/env python3
"""Cut the macOS release on this Mac: check, build, verify, publish.

    python3 packaging/release.py check   [--tag vX.Y.Z]   the versions agree; the signing tools and keys are there
    python3 packaging/release.py build                    build with Sid's engine, sign, notarize, sign the checksums
    python3 packaging/release.py verify                   check what came out the way Gatekeeper and the app will
    python3 packaging/release.py publish [--yes]          put it on sid-releases (without --yes: only say what it would do)
    python3 packaging/release.py all     [--yes]          the four, in this order

Settings come from the environment (your shell), never from the repository; a SID_* name the environment leaves out is
read from the release runner's settings file, ~/actions-runner-sid/.env (docs/release-runner.md), which a release by
hand and packaging/release-mac.sh share. Only the names that came from it are printed, never a value:

    SID_SIGN_IDENTITY             "Developer ID Application: Name (TEAMID)"
    SID_NOTARY_PROFILE            the notarytool keychain profile (xcrun notarytool store-credentials)
    SID_CEF_DIST                  the codec-enabled CEF with Sid's engine patches (a folder)
    SID_UPDATE_SIGNING_KEY_FILE   the Ed25519 PEM that signs SHA256SUMS (default ~/keys/sid-update-signing-key.pem)
    SID_SERVER_URL                optional: the account server the build offers by default
    SID_SIGNIN_MICROSOFT_CLIENT_ID  optional: Sid's Microsoft Entra app registration, for Continue with Microsoft
    SID_CRASH_URL, SID_CRASH_KEY  optional, both or neither: where the app sends the crash reports a person agrees to send
                                  (https://helpmesid.com/crash/submit) and its public ingest key (sid-server's
                                  docs/deploy-vps.md, "Crash reports")
    SID_PROVISIONING_PROFILE      optional: the Developer ID provisioning profile that grants the browser passkey
                                  entitlement (packaging/macos/passkeys.py, docs/passkeys.md)
    SID_RELEASES_REPO             optional: where releases go (default sid0709/sid-releases)
    SID_RELEASES_TOKEN            optional: a GitHub token that may write to that repository and nothing else (a fine-grained
                                  token); without it `gh` uses the account this Mac is signed in to

docs/release-runner.md says how the GitHub Actions runner on this Mac uses it. docs/release.md has the manual steps.
"""
from __future__ import annotations

import argparse
import json
import os
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "packaging"))
sys.path.insert(0, str(ROOT / "packaging/macos"))
import passkeys  # noqa: E402
import sign_in_settings  # noqa: E402
import sign_release  # noqa: E402
import third_party  # noqa: E402
from release_versions import (  # noqa: E402
    ReleaseError,
    notice_problems,
    read_version,
    version_problems,
    workspace_version,
)
from release_files import (  # noqa: E402
    folder_names,
    parse_checksums,
    sha256,
    signature_problems,
    tor_binary,
)

DEFAULT_REPO = "sid0709/sid-releases"
DEFAULT_KEY = "~/keys/sid-update-signing-key.pem"
DMG = "SID-macos-arm64.dmg"
ZIP = "SID-macos-arm64.zip"
RELEASE_FILES = [DMG, ZIP, "SHA256SUMS", "SHA256SUMS.sig"]
FRAMEWORK = "Contents/Frameworks/Chromium Embedded Framework.framework/Chromium Embedded Framework"
MAX_CHANGES = 30
API = "https://api.github.com"
SITE = "https://github.com"
LATEST_TRIES = 6
LATEST_WAIT = 5


def say(text):
    print(text, flush=True)


def run(command, *, env=None, check=True, capture=True):
    """Runs a command in the repository. With `capture` its output is returned (and shown if it fails)."""
    parts = [str(part) for part in command]
    result = subprocess.run(parts, cwd=ROOT, env=env, universal_newlines=True,
                            stdout=subprocess.PIPE if capture else None, stderr=subprocess.STDOUT if capture else None)
    if check and result.returncode != 0:
        said = (result.stdout or "").strip()[-2000:]
        raise ReleaseError(f"`{' '.join(parts[:3])}` failed with {result.returncode}" + (f":\n{said}" if said else ""))
    return result


def gh(config, *arguments, check=True, capture=True):
    """`gh` with the releases token when there is one (so a leaked runner can write to sid-releases and nowhere else), else
    with the account this Mac is signed in to."""
    env = dict(os.environ, GH_TOKEN=config.token) if config.token else None
    return run(["gh", *arguments], env=env, check=check, capture=capture)


# ---- Settings -----------------------------------------------------------------------------------------------------

@dataclass
class Config:
    identity: str
    notary_profile: str
    cef_dist: str
    key: Path
    server_url: str = ""
    signin_id: str = ""
    signin_secret: str = field(default="", repr=False)
    microsoft_id: str = ""
    crash_url: str = ""
    crash_key: str = ""
    repo: str = DEFAULT_REPO
    token: str = ""

    @property
    def team_id(self):
        found = re.search(r"\(([A-Z0-9]{10})\)\s*$", self.identity)
        return found.group(1) if found else ""


def settings_from_runner(environ=None, path=None, client_json=None):
    """Fills each SID_* setting `environ` (default: this process's) leaves out from the runner's settings file, and Google's
    sign-in client as packaging/build.py takes it; returns the names filled. The environment wins; no value is printed."""
    environ = os.environ if environ is None else environ
    path = sign_in_settings.RUNNER_ENV if path is None else path
    filled = []
    for name, value in sign_in_settings.read_env_file(path).items():
        if name.startswith("SID_") and value.strip() and not environ.get(name, "").strip():
            environ[name] = value
            filled.append(name)
    added, _ = sign_in_settings.fill(environ, path, sign_in_settings.GOOGLE_CLIENT if client_json is None else client_json)
    environ.update(added)
    return sorted(set(filled) | set(added))


def config_from_env(env=None):
    env = os.environ if env is None else env
    missing = [name for name in ("SID_SIGN_IDENTITY", "SID_NOTARY_PROFILE", "SID_CEF_DIST") if not env.get(name, "").strip()]
    if missing:
        raise ReleaseError(f"Set {', '.join(missing)} (the top of packaging/release.py says what each is).")
    cef = env["SID_CEF_DIST"].strip()
    if not re.match(r"https?://", cef):
        cef = str(Path(cef).expanduser())
    return Config(
        identity=env["SID_SIGN_IDENTITY"].strip(),
        notary_profile=env["SID_NOTARY_PROFILE"].strip(),
        cef_dist=cef,
        key=Path(env.get("SID_UPDATE_SIGNING_KEY_FILE", "").strip() or DEFAULT_KEY).expanduser(),
        server_url=env.get("SID_SERVER_URL", "").strip(),
        signin_id=env.get("SID_SIGNIN_GOOGLE_CLIENT_ID", "").strip(),
        signin_secret=env.get("SID_SIGNIN_GOOGLE_CLIENT_SECRET", "").strip(),
        microsoft_id=env.get("SID_SIGNIN_MICROSOFT_CLIENT_ID", "").strip(),
        crash_url=env.get("SID_CRASH_URL", "").strip(),
        crash_key=env.get("SID_CRASH_KEY", "").strip(),
        repo=env.get("SID_RELEASES_REPO", "").strip() or DEFAULT_REPO,
        token=env.get("SID_RELEASES_TOKEN", "").strip(),
    )


# ---- Versions -----------------------------------------------------------------------------------------------------

# The version checks are in packaging/release_versions.py, with ReleaseError; release.py imports them back.


def dirty_files():
    """Tracked files that differ from the commit (what gets built and shipped must be what is committed)."""
    lines = run(["git", "status", "--porcelain", "--untracked-files=no"]).stdout.splitlines()
    return [line[3:] for line in lines if not line.endswith(".DS_Store")]


def tool_problems(config):
    problems = []
    if platform.system() != "Darwin" or platform.machine().lower() not in ("arm64", "aarch64"):
        problems.append("this makes the Apple-silicon macOS release: run it on an Apple-silicon Mac")
    found = run(["security", "find-identity", "-v", "-p", "codesigning"], check=False).stdout
    if config.identity not in found:
        problems.append(f"the keychain has no valid code signing identity “{config.identity}”")
    if run(["xcrun", "notarytool", "history", "--keychain-profile", config.notary_profile], check=False).returncode != 0:
        problems.append(f"notarytool cannot use the profile “{config.notary_profile}” (store-credentials, and the network)")
    if not config.key.is_file():
        problems.append(f"no update signing key at {config.key}")
    elif config.key.stat().st_mode & 0o077:
        problems.append(f"{config.key} can be read by other users (chmod 600)")
    try:
        sign_release.find_openssl()
    except SystemExit as stop:
        problems.append(str(stop))
    if not re.match(r"https?://", config.cef_dist) and not Path(config.cef_dist).is_dir():
        problems.append(f"SID_CEF_DIST is not a folder: {config.cef_dist}")
    try:
        profile = passkeys.from_env(os.environ, config.identity)
        say(passkeys.describe(profile))
        problems += passkeys.certificate_problems(profile, passkeys.identity_fingerprints(config.identity, found))
    except passkeys.PasskeyError as error:
        problems.append(str(error))
    return problems + client_problems(config) + crash_problems(config)


def client_problems(config):
    """Each client is built in whole or not at all, and a release needs Google's: Continue with Google is the only way
    into a Sid account (no email sign-in) until Microsoft and Apple are done. Says which clients are built in."""
    problems = []
    if bool(config.signin_id) != bool(config.signin_secret):
        problems.append("set both SID_SIGNIN_GOOGLE_CLIENT_ID and SID_SIGNIN_GOOGLE_CLIENT_SECRET, or neither")
    elif not config.signin_id:
        problems.append("no Google sign-in client (the SID_SIGNIN_GOOGLE_CLIENT_* pair, or sid-server/secrets/"
                        "client_secret_desktop.json): a release without Continue with Google has no way to sign in")
    else:
        say("Google sign-in client: built in")
    say("Microsoft sign-in client: " + ("built in" if config.microsoft_id else "not set, so this build has no Continue with Microsoft"))
    return problems


def crash_problems(config):
    """Crash reports (docs/crash-reports.md) go to sid-crash only from a build that knows where and with which key, both
    or neither; the app asks the person before each send. The same rules as the app's own check (crash_reports/upload.rs),
    so a value it would refuse stops the release instead of shipping a build that sends nothing. Says which."""
    if not config.crash_url and not config.crash_key:
        say("Crash reports: not set, so this build keeps them on the Mac (SID_CRASH_URL and SID_CRASH_KEY)")
        return []
    problems = []
    if not (config.crash_url and config.crash_key):
        problems.append("set both SID_CRASH_URL and SID_CRASH_KEY, or neither")
    if config.crash_url and not re.fullmatch(r"https://[^/?#@\s]+/(?:[^?#@\s]*/)?submit", config.crash_url):
        problems.append("SID_CRASH_URL must be an https address that ends in /submit, with no query")
    if config.crash_key and not re.fullmatch(r"[A-Za-z0-9_.~-]{16,128}", config.crash_key):
        problems.append("SID_CRASH_KEY must be 16 to 128 of the letters, digits and _ . ~ -")
    if not problems:
        say("Crash reports: built in, sent when the person agrees")
    return problems


def check(config, tag=None, allow_dirty=False):
    problems = version_problems(tag=tag) + notice_problems() + tool_problems(config)
    dirty = dirty_files()
    if dirty and not allow_dirty:
        problems.append("these files differ from the commit: " + ", ".join(dirty))
    if problems:
        raise ReleaseError("Not ready:\n- " + "\n- ".join(problems))
    say(f"ready to release Sid {workspace_version()} as {config.identity}")


# ---- Build --------------------------------------------------------------------------------------------------------

def dist_dir(version):
    meta = json.loads(run(["cargo", "metadata", "--no-deps", "--format-version", "1"]).stdout)
    return Path(meta["target_directory"]) / "dist" / version


def build_env(config, public):
    """The environment packaging/build.py, and so the compiler, runs in."""
    env = dict(os.environ, SID_SIGN_IDENTITY=config.identity, SID_NOTARY_PROFILE=config.notary_profile,
               SID_UPDATE_PUBLIC_KEY=public, SID_CEF_DIST=config.cef_dist)
    env.pop("SID_SIGNING_LENIENT", None)  # a half-set signing setup must stop the build, not warn
    env.update(SID_BUNDLE_TOR="1", SID_REQUIRE_TOR="1")  # a release holds Tor: a failed download stops the build
    if config.server_url:
        env["SID_SERVER_URL"] = config.server_url
    else:
        env.pop("SID_SERVER_URL", None)
    # Compiled into the app whole or not at all: Sid account sign-in (crates/desktop/src/services/google/identity.rs,
    # and microsoft.rs, whose client has no secret). Google's apps need no client of Sid's: they are read with the
    # browser's own sign-in (docs/connected-apps.md), so SID_GOOGLE_CLIENT_ID and _SECRET are not handed on.
    for name in ("SID_GOOGLE_CLIENT_ID", "SID_GOOGLE_CLIENT_SECRET"):
        env.pop(name, None)
    for client in (
        {"SID_SIGNIN_GOOGLE_CLIENT_ID": config.signin_id, "SID_SIGNIN_GOOGLE_CLIENT_SECRET": config.signin_secret},
        {"SID_SIGNIN_MICROSOFT_CLIENT_ID": config.microsoft_id},
        # Where crash reports go and their key (crash_reports.rs, option_env!): both, or the app has none.
        {"SID_CRASH_URL": config.crash_url, "SID_CRASH_KEY": config.crash_key},
    ):
        for name in client:
            env.pop(name, None)
        if all(client.values()):
            env.update(client)
    return env


def build(config):
    version = workspace_version()
    dist = dist_dir(version)
    shutil.rmtree(dist, ignore_errors=True)  # no stale file may end up in the checksums
    public = sign_release.public_key_b64(sign_release.find_openssl(), config.key)
    env = build_env(config, public)
    say(f"Building Sid {version}: compile, sign, Apple's notarization, packaging (this takes a long time)")
    run([sys.executable, ROOT / "packaging/build.py"], env=env, capture=False)
    run([sys.executable, ROOT / "packaging/sign_release.py", "sign", dist, "--key", config.key, "--public-key", public],
        capture=False)
    return dist


# ---- Verify -------------------------------------------------------------------------------------------------------

def verify(config):
    """Runs every check, prints one line each, and returns the names of the ones that failed."""
    version = workspace_version()
    dist = dist_dir(version)
    failed = []

    def result(name, good, detail=""):
        say(f"{'ok  ' if good else 'FAIL'}  {name}" + (f" ({detail})" if detail and not good else ""))
        if not good:
            failed.append(name)

    names = folder_names(dist)
    result("the release folder holds the four files and nothing else", names == sorted(RELEASE_FILES), ", ".join(names) or "no folder")
    if failed:
        return failed
    sums = parse_checksums((dist / "SHA256SUMS").read_text())
    for name in (DMG, ZIP):
        result(f"SHA256SUMS lists {name} with its real digest", sums.get(name) == sha256(dist / name))
    public = sign_release.public_key_b64(sign_release.find_openssl(), config.key)
    with tempfile.TemporaryDirectory() as scratch:
        good = (dist / "SHA256SUMS.sig").stat().st_size == sign_release.SIGNATURE_BYTES and sign_release.signature_is_good(
            sign_release.find_openssl(), public, dist / "SHA256SUMS", dist / "SHA256SUMS.sig", scratch)
        result("SHA256SUMS.sig is the update key's signature of SHA256SUMS", good)
        run(["ditto", "-x", "-k", dist / ZIP, scratch])
        app = Path(scratch) / "SID.app"
        result("the zip holds SID.app", app.is_dir())
        if not app.is_dir():
            return failed
        result("codesign accepts the app and everything inside it",
               run(["codesign", "--verify", "--deep", "--strict", app], check=False).returncode == 0)
        problems = signature_problems(run(["codesign", "-dvv", app], check=False).stdout, config.team_id)
        result("the app is signed with a Developer ID of the right team, with the hardened runtime", not problems, "; ".join(problems))
        gate = run(["spctl", "--assess", "--type", "execute", "-vv", app], check=False)
        result("Gatekeeper accepts the app as Notarized Developer ID",
               gate.returncode == 0 and "Notarized Developer ID" in gate.stdout, gate.stdout.strip().replace("\n", "; "))
        result("the app carries Apple's notarization ticket", run(["xcrun", "stapler", "validate", app], check=False).returncode == 0)
        gate = run(["spctl", "--assess", "--type", "open", "--context", "context:primary-signature", "-vv", dist / DMG], check=False)
        result("Gatekeeper accepts the disk image", gate.returncode == 0, gate.stdout.strip().replace("\n", "; "))
        result("the disk image carries the ticket", run(["xcrun", "stapler", "validate", dist / DMG], check=False).returncode == 0)
        with (app / "Contents/Info.plist").open("rb") as file:
            result(f"the app says it is {version}", plistlib.load(file).get("CFBundleShortVersionString") == version)
        result("Tor is built into the app", tor_binary(app) is not None, "nothing under Contents/Resources/tor")
        with (app / "Contents/Info.plist").open("rb") as file:
            result("the app says why it uses Bluetooth (passkeys on a phone)",
                   "NSBluetoothAlwaysUsageDescription" in plistlib.load(file))
        if os.environ.get("SID_PROVISIONING_PROFILE", "").strip():
            carried = passkeys.signed_entitlements(app, lambda command: run(command, check=False).stdout)
            result("the app carries the passkey entitlement and its profile",
                   carried.get(passkeys.PASSKEY) is True and (app / passkeys.EMBEDDED).is_file())
        symbols = run(["nm", "-gU", app / FRAMEWORK], check=False).stdout.count("sid_engine")
        result("the engine is Sid's patched CEF, not the stock one", symbols > 0, "no sid_engine symbols")
    return failed


# ---- Publish ------------------------------------------------------------------------------------------------------

def previous_tag(tag):
    tags = run(["git", "tag", "--list", "v*", "--sort=-v:refname"], check=False).stdout.split()
    return next((name for name in tags if name != tag), None)


def commit_subjects(since):
    log = ["git", "log", "--no-merges", "--format=%s"] + ([f"{since}..HEAD"] if since else ["-n", str(MAX_CHANGES)])
    return run(log, check=False).stdout.splitlines()


def release_notes(version, subjects):
    """The notes of a release: what changed (commit subjects, newest first, the version label cut off) and how to install."""
    changes = [re.sub(r"\s*\(\d+\.\d+\.\d+\)$", "", subject) for subject in subjects if subject.strip()]
    lines = [f"## Sid {version}", ""]
    lines += [f"- {change}" for change in changes[:MAX_CHANGES]]
    if len(changes) > MAX_CHANGES:
        lines.append(f"- … and {len(changes) - MAX_CHANGES} earlier changes")
    lines += [
        "", "### Install", "",
        "**macOS (Apple silicon, macOS 13 or later)**: download `SID-macos-arm64.dmg`, open it and drag Sid to Applications. "
        "Sid is signed with an Apple Developer ID and notarized by Apple, so it opens like any app. Afterwards Sid updates "
        "itself (Settings > About).",
        "", "### Check your download", "",
        "`shasum -a 256 SID-macos-arm64.dmg` must match its line in `SHA256SUMS`. `SHA256SUMS.sig` is an Ed25519 signature "
        "of `SHA256SUMS` made with Sid's release key; the app checks it before it installs an update.",
        "", "### Media", "",
        "H.264 video and AAC audio play (Settings > About > Media codecs). Video that needs Widevine does not.",
        "", "Notices for everything Sid is built on are in `THIRD_PARTY.md` and inside the app.", "",
    ]
    return "\n".join(lines)


def publish(config, yes, tag=None, notes=None, verified=False):
    failed = [] if verified else verify(config)
    if failed:
        raise ReleaseError("Not publishing: " + "; ".join(failed))
    version = workspace_version()
    tag = tag or f"v{version}"
    if tag != f"v{version}":
        raise ReleaseError(f"the tag is {tag} but what was built is Sid {version}: a release is named for what it holds")
    dist = dist_dir(version)
    if gh(config, "release", "view", tag, "--repo", config.repo, check=False).returncode == 0:
        raise ReleaseError(f"{tag} already exists on {config.repo}; a published release is never replaced. Bump the version.")
    notes_file = Path(notes) if notes else dist.parent / f"{version}-notes.md"
    if not notes:
        notes_file.write_text(release_notes(version, commit_subjects(previous_tag(tag))))
    command = ["release", "create", tag, "--repo", config.repo, "--title", f"Sid {version}", "--notes-file", notes_file,
               *[dist / name for name in RELEASE_FILES]]
    say(f"Would publish {tag} to {config.repo} with {', '.join(RELEASE_FILES)}\nnotes: {notes_file}")
    if not yes:
        say("Dry run: nothing was published. Add --yes to publish.")
        return
    gh(config, *command, capture=False)
    after_publish(config, tag, dist)
    say(f"Published {tag}: https://github.com/{config.repo}/releases/tag/{tag}")


def fetch(url, headers=None, limit=None):
    """What anyone gets from `url` without signing in, redirects followed: (status, response headers, body). With `limit`
    only that many bytes of the body are read and the connection is closed."""
    request = urllib.request.Request(url, headers={"User-Agent": "sid-release-check", **(headers or {})})
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.status, response.headers, response.read(limit)


def total_of(content_range):
    """The size after the slash of a Content-Range header ("bytes 0-0/373815248"), or None."""
    found = re.fullmatch(r"bytes \d+-\d+/(\d+)", content_range or "")
    return int(found.group(1)) if found else None


def after_publish(config, tag, dist, fetch=fetch, sleep=time.sleep):
    """Looks at the release the way the app and the website will, as someone who is not signed in: it is the latest release,
    it holds the four files at their sizes, the checksums and their signature download as built and verify against the
    update key, and the address behind the website's Download button leads to the disk image that was built."""
    problems = []
    try:
        latest = {}
        for _ in range(LATEST_TRIES):  # GitHub can take a moment to name a new release the latest
            latest = json.loads(fetch(f"{API}/repos/{config.repo}/releases/latest")[2])
            if latest.get("tag_name") == tag:
                break
            sleep(LATEST_WAIT)
        if latest.get("tag_name") != tag:
            problems.append(f"GitHub's latest release is {latest.get('tag_name')}, not {tag}")
        sizes = {asset["name"]: asset["size"] for asset in latest.get("assets", [])}
        for name in RELEASE_FILES:
            if sizes.get(name) != (dist / name).stat().st_size:
                problems.append(f"{name} is missing or has another size on GitHub")
        openssl = sign_release.find_openssl()
        public = sign_release.public_key_b64(openssl, config.key)
        with tempfile.TemporaryDirectory() as scratch:
            for name in ("SHA256SUMS", "SHA256SUMS.sig"):
                body = fetch(f"{SITE}/{config.repo}/releases/download/{tag}/{name}")[2]
                (Path(scratch) / name).write_bytes(body)
                if body != (dist / name).read_bytes():
                    problems.append(f"{name} on GitHub is not the one that was built")
            if not sign_release.signature_is_good(openssl, public, Path(scratch) / "SHA256SUMS",
                                                  Path(scratch) / "SHA256SUMS.sig", scratch):
                problems.append("the signature on GitHub does not verify")
        status, headers, _ = fetch(f"{SITE}/{config.repo}/releases/latest/download/{DMG}", {"Range": "bytes=0-0"}, limit=1)
        size = total_of(headers.get("Content-Range")) or (int(headers.get("Content-Length") or 0) if status == 200 else None)
        if size != (dist / DMG).stat().st_size:
            problems.append("the address behind the website's Download button does not lead to the disk image that was built")
    except (OSError, ValueError, KeyError) as error:  # URLError is an OSError, a bad JSON reply a ValueError
        problems.append(f"it could not be looked at as a visitor: {error}")
    if problems:
        raise ReleaseError(f"{tag} IS PUBLISHED, BUT:\n- " + "\n- ".join(problems)
                           + f"\nTo take it back: gh release delete {tag} --repo {config.repo} --cleanup-tag")


# ---- Command line -------------------------------------------------------------------------------------------------

def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["check", "build", "verify", "publish", "all"])
    parser.add_argument("--tag", help="the tag that started the release; it must be v<version of Cargo.toml>")
    parser.add_argument("--yes", action="store_true", help="really publish (publish and all)")
    parser.add_argument("--notes", help="a file with the release notes; default: made from the commit subjects")
    parser.add_argument("--allow-dirty", action="store_true", help="release a tree that differs from its commit (not for CI)")
    args = parser.parse_args(argv)
    filled = settings_from_runner()
    if filled:
        say(f"settings from {sign_in_settings.RUNNER_ENV} and the sign-in client JSON: {', '.join(filled)}")
    try:
        config = config_from_env()
        if args.command in ("check", "all"):
            check(config, args.tag, args.allow_dirty)
        if args.command in ("build", "all"):
            build(config)
        if args.command in ("verify", "all"):
            failed = verify(config)
            if failed:
                raise ReleaseError("Failed: " + "; ".join(failed))
        if args.command in ("publish", "all"):
            publish(config, args.yes, args.tag, args.notes, verified=args.command == "all")
    except ReleaseError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

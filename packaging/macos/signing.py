"""Code signing, notarization and the checks around them for SID.app and its disk image.

Everything that decides what to run is a pure function that returns a command list (tested without a certificate in
packaging/tests/test_macos_signing.py); the few functions that run them take a `run` callable, so a test can record the
commands instead. The settings come from the environment, so nothing about a certificate is in the repo:

    SID_SIGN_IDENTITY    "Developer ID Application: Name (TEAMID)" or the certificate's SHA-1, as `security
                         find-identity -v -p codesigning` shows it. Without it the app is signed for this Mac only:
    SID_LOCAL_SIGN_IDENTITY  the identity a local (development) build is signed with, plainly: no hardened runtime, no
                         timestamp, no entitlements, never notarized. Unset: the first of this Mac's code-signing
                         identities (Developer ID first, then Apple Development, then any other); "-" or none found:
                         ad hoc. A stable identity keeps the app's designated requirement the same from build to
                         build, so a Keychain "Always Allow" stays granted; an ad hoc build is named by its hash, which
                         every rebuild changes, and the Keychain asks again.
    SID_SIGN_KEYCHAIN    the keychain that holds it (CI makes a temporary one); default: the ones in the search list.
    SID_PROVISIONING_PROFILE   a Developer ID provisioning profile that grants the browser passkey entitlement; only
                         then is the app signed with it (passkeys.py). Optional.

    Notarization (only with an identity), one of:
    SID_NOTARY_PROFILE   a profile made once with `xcrun notarytool store-credentials`
    SID_NOTARY_KEY_PATH + SID_NOTARY_KEY_ID [+ SID_NOTARY_ISSUER]    an App Store Connect API key (.p8)
    SID_NOTARY_APPLE_ID + SID_NOTARY_PASSWORD + SID_NOTARY_TEAM_ID   an Apple ID and an app-specific password

Order of signing is inside-out and never `--deep`: every library, then every framework, then every helper app, then the
app, each with the hardened runtime and a secure timestamp (what notarization requires), the helpers with the
entitlements Chromium's own helpers get (entitlements.py).
"""
from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Dict, List, Mapping, Optional, Sequence, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import entitlements  # noqa: E402
import passkeys  # noqa: E402

MACHO_MAGICS = (b"\xfe\xed\xfa\xce", b"\xfe\xed\xfa\xcf", b"\xce\xfa\xed\xfe", b"\xcf\xfa\xed\xfe",
                b"\xca\xfe\xba\xbe", b"\xbe\xba\xfe\xca")
BUNDLE_SUFFIXES = {".app": "helper", ".xpc": "helper", ".appex": "helper"}


class SigningError(RuntimeError):
    """Signing, notarization or a check of them failed (or was set up half way)."""


# ---- Settings -----------------------------------------------------------------------------------

@dataclass(frozen=True)
class Notary:
    kind: str  # "profile", "api_key" or "apple_id"
    profile: str = ""
    key_path: str = ""
    key_id: str = ""
    issuer: str = ""
    apple_id: str = ""
    team_id: str = ""

    def arguments(self) -> List[str]:
        """The credential arguments of `xcrun notarytool submit` and `log`. An app-specific password is read by
        notarytool from the environment (@env:), so it is never on a command line."""
        if self.kind == "profile":
            return ["--keychain-profile", self.profile]
        if self.kind == "api_key":
            arguments = ["--key", self.key_path, "--key-id", self.key_id]
            if self.issuer:
                arguments += ["--issuer", self.issuer]
            return arguments
        if self.kind == "apple_id":
            return ["--apple-id", self.apple_id, "--password", "@env:SID_NOTARY_PASSWORD", "--team-id", self.team_id]
        raise SigningError(f"Unknown notarization kind {self.kind!r}.")


@dataclass(frozen=True)
class Settings:
    identity: str = ""
    keychain: str = ""
    notary: Optional[Notary] = None
    warnings: Tuple[str, ...] = field(default_factory=tuple)
    # The provisioning profile that lets the app carry the passkey entitlement (passkeys.py), when one is given.
    profile: Optional[passkeys.Profile] = None
    # Without `identity`: what a local build is signed with instead of ad hoc (SID_LOCAL_SIGN_IDENTITY).
    local_identity: str = ""

    @property
    def signed(self) -> bool:
        return bool(self.identity)

    @property
    def notarized(self) -> bool:
        return self.signed and self.notary is not None

    def mode(self) -> str:
        if self.notarized:
            return "Developer ID, notarized"
        if self.signed:
            return "Developer ID, not notarized"
        if self.local_identity:
            return f"local signing with {self.local_identity} (not for release)"
        return "ad hoc (no Developer ID)"


def _get(env: Mapping[str, str], name: str) -> str:
    return (env.get(name) or "").strip()


def notary_choice(env: Mapping[str, str]) -> Tuple[Optional[Notary], List[str]]:
    """(the first complete group of notarization credentials in `env`, what is wrong with the half-set groups). A group is
    a stored profile, an API key, or an Apple ID with its app-specific password."""
    profile = _get(env, "SID_NOTARY_PROFILE")
    if profile:
        return Notary("profile", profile=profile), []
    chosen: Optional[Notary] = None
    problems: List[str] = []
    key_path, key_id, issuer = _get(env, "SID_NOTARY_KEY_PATH"), _get(env, "SID_NOTARY_KEY_ID"), _get(env, "SID_NOTARY_ISSUER")
    if key_path or key_id:
        missing = [name for name, value in (("SID_NOTARY_KEY_PATH", key_path), ("SID_NOTARY_KEY_ID", key_id)) if not value]
        if missing:
            problems.append("Notarization with an API key needs " + " and ".join(missing) + ".")
        elif not Path(key_path).is_file():
            problems.append(f"SID_NOTARY_KEY_PATH does not point at a file: {key_path}")
        else:
            chosen = Notary("api_key", key_path=key_path, key_id=key_id, issuer=issuer)
    apple_id, password, team = _get(env, "SID_NOTARY_APPLE_ID"), _get(env, "SID_NOTARY_PASSWORD"), _get(env, "SID_NOTARY_TEAM_ID")
    if apple_id or password or team:
        missing = [name for name, value in (("SID_NOTARY_APPLE_ID", apple_id), ("SID_NOTARY_PASSWORD", password),
                                            ("SID_NOTARY_TEAM_ID", team)) if not value]
        if missing:
            problems.append("Notarization with an Apple ID needs " + ", ".join(missing) + ".")
        elif chosen is None:
            chosen = Notary("apple_id", apple_id=apple_id, team_id=team)
    return chosen, problems


def notary_from_env(env: Mapping[str, str]) -> Optional[Notary]:
    """The notarization credentials in `env`, None when none are set. A half-set group is an error: it is a mistake that
    would otherwise turn into a release that is silently not notarized."""
    notary, problems = notary_choice(env)
    if problems:
        raise SigningError(problems[0])
    return notary


# =====================================================================================================================
# WHY LOCAL BUILDS ARE NOT SIGNED AD HOC (2026-12-21)
#
# An ad hoc signature names the app only by its code hash (cdhash), and every rebuild changes that hash. The Keychain
# ties each "Always Allow" to the app's designated requirement, so after every rebuild it no longer recognized Sid and
# asked again for the login password to read "org.sid.browser.private-data" (the profile's key). Signing local builds
# with a fixed certificate keeps the requirement identical from build to build (identifier "org.sid.browser" + the
# team), so one "Always Allow" lasts. With the Developer ID it is also the installed release's requirement.
# Do not switch local builds back to `--sign -` without solving this another way.
# =====================================================================================================================
def local_identity_choice(listing: str) -> str:
    """The identity a local build is signed with, from `security find-identity -v -p codesigning` output: Developer ID
    Application first (its requirement is the release's own, so a Keychain grant covers both), then Apple Development,
    then any other; "" when there is none."""
    names = re.findall(r'^\s*\d+\)\s+[0-9A-F]{40}\s+"([^"]+)"', listing, re.MULTILINE)
    for prefix in ("Developer ID Application:", "Apple Development:"):
        for name in names:
            if name.startswith(prefix):
                return name
    return names[0] if names else ""


def find_local_identity() -> str:
    try:
        listing = subprocess.run(["security", "find-identity", "-v", "-p", "codesigning"], stdout=subprocess.PIPE,
                                 stderr=subprocess.DEVNULL, universal_newlines=True, timeout=20).stdout
    except (OSError, subprocess.SubprocessError):
        return ""
    return local_identity_choice(listing)


def settings_from_env(env: Optional[Mapping[str, str]] = None,
                      find_local: Optional[Callable[[], str]] = None) -> Settings:
    """The signing settings of `env`. A half-set notarization is an error, except with SID_SIGNING_LENIENT=1 (which CI
    sets, because a missing secret reaches a job as an empty variable): then it is a warning, and a complete group of
    credentials is still used."""
    if env is None:
        env = os.environ
        find_local = find_local or find_local_identity
    identity = _get(env, "SID_SIGN_IDENTITY")
    warnings: List[str] = []
    notary, problems = notary_choice(env)
    if problems:
        if not _get(env, "SID_SIGNING_LENIENT"):
            raise SigningError(problems[0])
        warnings += [f"{problem} Ignoring that group." for problem in problems]
    if notary is not None and not identity:
        warnings.append("Notarization credentials are set but SID_SIGN_IDENTITY is not: notarization needs a Developer ID "
                        "signature, so the app is signed ad hoc and not sent to Apple.")
        notary = None
    try:
        profile = passkeys.from_env(env, identity)
    except passkeys.PasskeyError as error:
        if not _get(env, "SID_SIGNING_LENIENT"):
            raise SigningError(str(error)) from error
        warnings.append(f"{error} Building without iCloud Keychain passkeys.")
        profile = None
    local = ""
    if not identity:
        local = _get(env, "SID_LOCAL_SIGN_IDENTITY") or (find_local() if find_local else "")
        local = "" if local == "-" else local
    return Settings(identity=identity, keychain=_get(env, "SID_SIGN_KEYCHAIN"), notary=notary, warnings=tuple(warnings),
                    profile=profile, local_identity=local)


# ---- What to sign, in what order ----------------------------------------------------------------

def is_macho(path: Path) -> bool:
    try:
        with path.open("rb") as file:
            return file.read(4) in MACHO_MAGICS
    except OSError:
        return False


def nested_code(app: Path) -> List[Tuple[Path, str]]:
    """The code inside `app` in the order to sign it, inside out: libraries (deepest first), then frameworks, then
    helper apps (deepest first). The app itself comes last and is not in the list. Kinds: library, framework, helper."""
    libraries: List[Path] = []
    frameworks: List[Path] = []
    helpers: List[Path] = []
    for path in sorted(app.rglob("*")):
        if path.is_symlink() or path == app:
            continue
        if path.is_dir():
            if path.suffix == ".framework":
                frameworks.append(path)
            elif path.suffix in BUNDLE_SUFFIXES:
                helpers.append(path)
            continue
        if path.suffix in (".dylib", ".so"):
            libraries.append(path)
        elif not path.suffix and path.stat().st_size > 1024 and is_macho(path):
            # A tool without a suffix. The main executable of a bundle is signed with the bundle.
            owner = path.parent
            inside_bundle_exe = (owner.suffix in (".framework", ".app", ".xpc", ".appex") and path.name == owner.stem) or \
                (owner.name == "MacOS" and owner.parent.name == "Contents")
            if not inside_bundle_exe:
                libraries.append(path)

    def deepest_first(paths: List[Path]) -> List[Path]:
        return sorted(paths, key=lambda path: (-len(path.parts), str(path)))

    ordered: List[Tuple[Path, str]] = []
    ordered += [(path, "library") for path in deepest_first(libraries)]
    ordered += [(path, "framework") for path in deepest_first(frameworks)]
    ordered += [(path, "helper") for path in deepest_first(helpers)]
    return ordered


def entitlements_for(path: Path, kind: str, profile: Optional[passkeys.Profile] = None) -> Dict[str, object]:
    """The entitlements a piece of code is signed with: Chromium's helper set by the helper's name, the app's own for the
    app (with the passkey entitlement when a provisioning profile grants it), none for libraries and frameworks."""
    if kind == "helper":
        return entitlements.for_helper(path.stem)
    if kind == "app":
        return {**entitlements.APP, **passkeys.app_entitlements(profile)}
    return {}


def codesign_command(path: Path, settings: Settings, entitlements_file: Optional[Path] = None) -> List[str]:
    """One `codesign` call. Ad hoc: `--sign -`. With an identity: the hardened runtime, a secure timestamp, the keychain
    and the entitlements file. Never `--deep`: each piece is signed by itself, in order."""
    if not settings.identity:
        return ["codesign", "--force", "--sign", settings.local_identity or "-", str(path)]
    command = ["codesign", "--force", "--timestamp", "--options", "runtime", "--sign", settings.identity]
    if settings.keychain:
        command += ["--keychain", settings.keychain]
    if entitlements_file is not None:
        command += ["--entitlements", str(entitlements_file)]
    return command + [str(path)]


def default_run(command: Sequence[str], env: Optional[Mapping[str, str]] = None) -> str:
    """Runs a command, returns its output, and stops with the output when it fails."""
    result = subprocess.run(list(command), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True,
                            env=dict(env) if env is not None else None)
    if result.returncode != 0:
        tail = "\n".join(result.stdout.strip().splitlines()[-15:])
        raise SigningError(f"{' '.join(command[:3])} failed (exit {result.returncode}):\n{tail}")
    return result.stdout


Run = Callable[[Sequence[str]], str]


def sign_app(app: Path, settings: Settings, run: Run = default_run, say: Callable[[str], None] = print) -> List[Path]:
    """Signs everything in `app` inside out, then the app. Returns the paths in the order they were signed."""
    signed: List[Path] = []
    profile = settings.profile if settings.identity else None
    # The profile is part of the app, so it is in place before the app is sealed.
    passkeys.embed(app, profile)
    with tempfile.TemporaryDirectory(prefix="sidents") as folder:
        sequence = [(path, kind) for path, kind in nested_code(app)] + [(app, "app")]
        for index, (path, kind) in enumerate(sequence):
            granted = entitlements_for(path, kind, profile)
            file = entitlements.write(granted, folder, f"{index:03d}-{path.stem}") if settings.identity else None
            run(codesign_command(path, settings, file))
            signed.append(path)
    say(f"signed {len(signed)} pieces of code ({settings.mode()})")
    return signed


def verify_commands(app: Path) -> List[List[str]]:
    """The checks of a signed app: its seal and everything nested in it (`--deep` is for checking, not signing)."""
    return [["codesign", "--verify", "--deep", "--strict", "--verbose=2", str(app)]]


def gatekeeper_command(path: Path, kind: str = "execute") -> List[str]:
    """What Gatekeeper says: an app `execute`, a disk image `open`."""
    if kind == "open":
        return ["spctl", "--assess", "--type", "open", "--context", "context:primary-signature", "--verbose=2", str(path)]
    return ["spctl", "--assess", "--type", "execute", "--verbose=2", str(path)]


def verify_app(app: Path, settings: Settings, run: Run = default_run, say: Callable[[str], None] = print) -> None:
    """codesign --verify always. Gatekeeper's verdict only for a Developer ID build, and a notarized one must pass it:
    an ad-hoc build is refused by design (the unsigned install path, docs/release.md), and one signed but not notarized
    is warned about."""
    for command in verify_commands(app):
        run(command)
    say("codesign: the signature is valid and every nested piece is sealed")
    if settings.signed and settings.profile is not None:
        carried = passkeys.signed_entitlements(app, run)
        if carried.get(passkeys.PASSKEY) is not True or not (app / passkeys.EMBEDDED).is_file():
            raise SigningError("The app was to carry the passkey entitlement and its provisioning profile, but it does not.")
        leaf = passkeys.signing_certificate(app, run)
        mismatch = passkeys.certificate_problems(settings.profile, [passkeys.fingerprint(leaf)] if leaf else [])
        if mismatch:
            raise SigningError(mismatch[0])
        say(passkeys.describe(settings.profile))
    if not settings.signed:
        say("Gatekeeper: not checked (an ad-hoc build is not accepted by design; see docs/release.md to open one)")
        return
    try:
        run(gatekeeper_command(app))
        say("Gatekeeper: accepted")
    except SigningError as error:
        if settings.notarized:
            raise SigningError("Gatekeeper does not accept the notarized app:\n" + str(error))
        say("Gatekeeper: not accepted yet (not notarized; macOS will warn on first open)")


# ---- Notarization -------------------------------------------------------------------------------

def notarytool_submit_command(archive: Path, notary: Notary) -> List[str]:
    return ["xcrun", "notarytool", "submit", str(archive), *notary.arguments(), "--wait", "--output-format", "json"]


def notarytool_log_command(identifier: str, notary: Notary) -> List[str]:
    return ["xcrun", "notarytool", "log", identifier, *notary.arguments()]


def stapler_commands(path: Path) -> List[List[str]]:
    return [["xcrun", "stapler", "staple", str(path)], ["xcrun", "stapler", "validate", str(path)]]


def parse_notary_output(text: str) -> Tuple[str, str]:
    """(submission id, status) from `notarytool submit --output-format json`, or, when the text is not JSON, from the
    "id:" and "status:" lines of the plain output. Empty strings for what is not there."""
    candidates = [text.strip()]
    candidates += re.findall(r"\{.*?\}", text, re.DOTALL)
    for candidate in candidates:
        try:
            data = json.loads(candidate)
        except ValueError:
            continue
        if isinstance(data, dict) and ("status" in data or "id" in data):
            return str(data.get("id", "")), str(data.get("status", ""))
    identifier = re.search(r"\bid:\s*([0-9a-fA-F-]{20,})", text)
    status = re.search(r"\bstatus:\s*(\w[\w ]*)", text)
    return (identifier.group(1) if identifier else ""), (status.group(1).strip() if status else "")


NOTARY_TRIES = 3
NOTARY_PAUSE = 60


def notarize(path: Path, settings: Settings, run: Run = default_run, say: Callable[[str], None] = print,
             env: Optional[Mapping[str, str]] = None, sleep: Callable[[float], None] = time.sleep) -> str:
    """Sends `path` (a .zip, .dmg or .pkg) to Apple's notary service, waits, and stops with Apple's log when it is
    not accepted. Returns the submission id. An upload that fails before Apple names a submission (the slow link of a
    long upload times out) is tried again, NOTARY_TRIES times in all; an answer from Apple is never tried again."""
    notary = settings.notary
    if notary is None:
        raise SigningError("No notarization credentials are set up.")
    say(f"notarizing {path.name}: Apple's service usually answers within a few minutes")
    command = notarytool_submit_command(path, notary)
    for attempt in range(1, NOTARY_TRIES + 1):
        try:
            output = run(command)
        except SigningError as error:
            # notarytool exits non-zero for an Invalid result as well, with the JSON in its output.
            output = str(error)
        identifier, status = parse_notary_output(output)
        if identifier or status or attempt == NOTARY_TRIES:
            break
        say(f"the upload of {path.name} failed before Apple named a submission (try {attempt} of {NOTARY_TRIES}); "
            f"trying again in {NOTARY_PAUSE} s")
        sleep(NOTARY_PAUSE)
    if status != "Accepted":
        detail = ""
        if identifier:
            try:
                detail = "\n" + run(notarytool_log_command(identifier, notary))
            except SigningError as error:
                detail = f"\n(the log could not be fetched: {error})"
        raise SigningError(f"Apple did not accept {path.name} (status {status or 'unknown'}, id {identifier or 'unknown'}).{detail}\n"
                           + ("" if status else output[-600:]))
    say(f"notarized {path.name} (submission {identifier})")
    return identifier


def staple(path: Path, run: Run = default_run, say: Callable[[str], None] = print) -> None:
    for command in stapler_commands(path):
        run(command)
    say(f"stapled the notarization ticket to {path.name}")


def sign_disk_image(dmg: Path, settings: Settings, run: Run = default_run) -> None:
    """Signs a .dmg (a disk image carries its own signature, which Gatekeeper reads when it is opened)."""
    if not settings.identity:
        return
    command = ["codesign", "--force", "--timestamp", "--sign", settings.identity]
    if settings.keychain:
        command += ["--keychain", settings.keychain]
    run(command + [str(dmg)])

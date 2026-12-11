"""Passkeys in iCloud Keychain for a Developer ID build of SID.app, once Apple grants the entitlement.

Chromium offers the passkeys of iCloud Keychain only when the process holds the entitlement
`com.apple.developer.web-browser.public-key-credential` (device/fido/mac/icloud_keychain_sys.mm checks it at run time).
The entitlement is restricted: Apple grants it to a team on request (docs/passkeys.md), and a Developer ID app may carry
it only beside a provisioning profile that names it. An app signed with a restricted entitlement and no profile that
allows it is stopped by macOS as it starts, so this module adds the entitlement only when such a profile is given:

    SID_PROVISIONING_PROFILE   the Developer ID provisioning profile (.provisionprofile) made in the Apple Developer
                               account for the App ID org.sid.browser once it has the Web Browser Public Key
                               Credential Requests capability.

The profile is checked before anything is signed: it must be for this App ID and the team of SID_SIGN_IDENTITY, grant
the entitlement, and not have expired. Without the variable the build is what it always was; Chromium then offers a
phone (the QR code) or a security key for passkeys.
"""
from __future__ import annotations

import plistlib
import re
import shutil
import subprocess
from dataclasses import dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Callable, Dict, List, Mapping, Optional, Sequence

PASSKEY = "com.apple.developer.web-browser.public-key-credential"
APPLICATION_IDENTIFIER = "com.apple.application-identifier"
TEAM_IDENTIFIER = "com.apple.developer.team-identifier"
BUNDLE_ID = "org.sid.browser"
EMBEDDED = "Contents/embedded.provisionprofile"


class PasskeyError(RuntimeError):
    """The provisioning profile cannot carry the passkey entitlement into this build."""


@dataclass(frozen=True)
class Profile:
    path: Path
    name: str
    team: str
    app_id: str
    entitlements: Dict[str, object] = field(default_factory=dict)
    expires: Optional[datetime] = None


Decode = Callable[[Path], bytes]


def decode_with_security(path: Path) -> bytes:
    """The plist inside a provisioning profile, which is a signed CMS message."""
    result = subprocess.run(["security", "cms", "-D", "-i", str(path)], stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE)
    if result.returncode != 0:
        raise PasskeyError(f"{path} is not a provisioning profile security can read: "
                           f"{result.stderr.decode(errors='replace').strip()}")
    return result.stdout


def read_profile(path: Path, decode: Optional[Decode] = None) -> Profile:
    data = plistlib.loads((decode or decode_with_security)(path))
    entitlements = dict(data.get("Entitlements") or {})
    teams = data.get("TeamIdentifier") or []
    expires = data.get("ExpirationDate")
    if isinstance(expires, datetime) and expires.tzinfo is None:
        expires = expires.replace(tzinfo=timezone.utc)
    return Profile(
        path=path,
        name=str(data.get("Name") or path.stem),
        team=str(teams[0]) if teams else "",
        app_id=str(entitlements.get(APPLICATION_IDENTIFIER) or ""),
        entitlements=entitlements,
        expires=expires if isinstance(expires, datetime) else None,
    )


def identity_team(identity: str) -> str:
    """The team of a "Developer ID Application: Name (TEAMID)" identity; empty for a SHA-1 or anything else."""
    match = re.search(r"\(([A-Z0-9]{10})\)\s*$", identity or "")
    return match.group(1) if match else ""


def problems(profile: Profile, identity: str, now: Optional[datetime] = None) -> List[str]:
    """What keeps `profile` from carrying the passkey entitlement into an app signed by `identity`."""
    now = now or datetime.now(timezone.utc)
    found: List[str] = []
    if not profile.team:
        found.append(f"{profile.name} names no team.")
    team = identity_team(identity)
    if team and profile.team and team != profile.team:
        found.append(f"{profile.name} is for team {profile.team}, but SID_SIGN_IDENTITY is team {team}.")
    expected = f"{profile.team}.{BUNDLE_ID}"
    if profile.app_id != expected:
        found.append(f"{profile.name} is for the App ID {profile.app_id or '(none)'}, not {expected}.")
    if profile.entitlements.get(PASSKEY) is not True:
        found.append(f"{profile.name} does not grant {PASSKEY}: Apple has not added the capability to the App ID yet, "
                     "or the profile was made before it did (make it again).")
    if profile.expires is not None and profile.expires <= now:
        found.append(f"{profile.name} expired on {profile.expires:%Y-%m-%d}.")
    return found


def from_env(env: Mapping[str, str], identity: str, decode: Optional[Decode] = None) -> Optional[Profile]:
    """The profile SID_PROVISIONING_PROFILE names, checked; None when the variable is not set. A profile set without a
    Developer ID, or one that cannot be used, is an error: a release that silently lost its passkeys would be worse."""
    value = (env.get("SID_PROVISIONING_PROFILE") or "").strip()
    if not value:
        return None
    if not identity:
        raise PasskeyError("SID_PROVISIONING_PROFILE is set but SID_SIGN_IDENTITY is not: a provisioning profile goes "
                           "with a Developer ID signature.")
    path = Path(value).expanduser()
    if not path.is_file():
        raise PasskeyError(f"SID_PROVISIONING_PROFILE does not point at a file: {value}")
    profile = read_profile(path, decode)
    found = problems(profile, identity)
    if found:
        raise PasskeyError(" ".join(found))
    return profile


def app_entitlements(profile: Optional[Profile]) -> Dict[str, object]:
    """What the app itself is signed with beyond its usual entitlements: the passkey entitlement and the identifiers a
    restricted entitlement needs beside it, all as the profile says. Nothing without a profile."""
    if profile is None:
        return {}
    return {
        PASSKEY: True,
        APPLICATION_IDENTIFIER: profile.app_id,
        TEAM_IDENTIFIER: profile.team,
    }


def embed(app: Path, profile: Optional[Profile]) -> Optional[Path]:
    """Puts the profile in the app where macOS looks for it, before the app is signed (the seal covers it)."""
    if profile is None:
        return None
    target = app / EMBEDDED
    shutil.copy2(profile.path, target)
    return target


def signed_entitlements(app: Path, run: Callable[[Sequence[str]], str]) -> Dict[str, object]:
    """The entitlements a signed app carries, as codesign reads them."""
    output = run(["codesign", "-d", "--entitlements", ":-", str(app)])
    start = output.find("<?xml")
    if start < 0:
        return {}
    return plistlib.loads(output[start:].encode())


def describe(profile: Optional[Profile]) -> str:
    """One line for a build's log."""
    if profile is None:
        return ("passkeys: no provisioning profile (SID_PROVISIONING_PROFILE), so iCloud Keychain passkeys are off; "
                "a phone or a security key still work")
    expires = f", until {profile.expires:%Y-%m-%d}" if profile.expires else ""
    return f"passkeys: iCloud Keychain on, with {profile.name} for {profile.app_id}{expires}"

"""Tests for packaging/macos/passkeys.py and how signing uses it. No profile from Apple is needed: a profile's plist is
made here and handed over in place of `security cms -D`."""
import plistlib
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path
from unittest import mock

from support import add_path

add_path("packaging/macos")
import passkeys  # noqa: E402
import signing  # noqa: E402

TEAM = "ABCDE12345"
IDENTITY = f"Developer ID Application: Example Name ({TEAM})"
SOON = datetime.now(timezone.utc) + timedelta(days=300)


CERTIFICATE = b"the DER of the Developer ID certificate the profile was made with"
OTHER_CERTIFICATE = b"the DER of a newer certificate, say one in an organization's name"


def profile_plist(team=TEAM, app_id=None, passkey=True, expires=SOON, certificates=()):
    entitlements = {passkeys.APPLICATION_IDENTIFIER: app_id or f"{team}.{passkeys.BUNDLE_ID}",
                    passkeys.TEAM_IDENTIFIER: team}
    if passkey:
        entitlements[passkeys.PASSKEY] = True
    data = {"Name": "Sid Developer ID", "TeamIdentifier": [team], "Entitlements": entitlements,
            "ExpirationDate": expires.replace(tzinfo=None)}
    if certificates:
        data["DeveloperCertificates"] = list(certificates)
    return plistlib.dumps(data)


def read(data):
    return passkeys.read_profile(Path("Sid.provisionprofile"), decode=lambda path: data)


class ProfileTests(unittest.TestCase):
    def test_a_profile_that_grants_the_entitlement_has_no_problems(self):
        profile = read(profile_plist())
        self.assertEqual((profile.team, profile.app_id), (TEAM, f"{TEAM}.org.sid.browser"))
        self.assertEqual(passkeys.problems(profile, IDENTITY), [])
        self.assertEqual(passkeys.app_entitlements(profile), {
            passkeys.PASSKEY: True,
            passkeys.APPLICATION_IDENTIFIER: f"{TEAM}.org.sid.browser",
            passkeys.TEAM_IDENTIFIER: TEAM,
        })

    def test_each_reason_a_profile_cannot_be_used_is_told(self):
        cases = {
            "does not grant": profile_plist(passkey=False),
            "not ABCDE12345.org.sid.browser": profile_plist(app_id=f"{TEAM}.com.example.other"),
            "expired": profile_plist(expires=datetime.now(timezone.utc) - timedelta(days=1)),
        }
        for words, data in cases.items():
            found = " ".join(passkeys.problems(read(data), IDENTITY))
            self.assertIn(words, found, data)
        other_team = read(profile_plist(team="ZZZZZ99999"))
        self.assertIn("SID_SIGN_IDENTITY is team ABCDE12345", " ".join(passkeys.problems(other_team, IDENTITY)))

    def test_the_team_is_read_from_the_identity_when_it_names_one(self):
        self.assertEqual(passkeys.identity_team(IDENTITY), TEAM)
        self.assertEqual(passkeys.identity_team("0123456789ABCDEF0123456789ABCDEF01234567"), "")

    def test_the_certificates_a_profile_names_are_read_as_their_fingerprints(self):
        profile = read(profile_plist(certificates=(CERTIFICATE,)))
        self.assertEqual(profile.certificates, (passkeys.fingerprint(CERTIFICATE),))
        self.assertRegex(profile.certificates[0], r"^[0-9A-F]{40}$")
        self.assertEqual(read(profile_plist()).certificates, ())

    def test_the_identity_is_found_in_the_keychain_listing_by_name_or_fingerprint(self):
        mine, other = passkeys.fingerprint(CERTIFICATE), passkeys.fingerprint(OTHER_CERTIFICATE)
        listing = (f'  1) {mine} "{IDENTITY}"\n'
                   f'  2) {other} "Apple Development: Example Name (ZZZZZ99999)"\n'
                   "     2 valid identities found\n")
        self.assertEqual(passkeys.identity_fingerprints(IDENTITY, listing), [mine])
        self.assertEqual(passkeys.identity_fingerprints(mine.lower(), listing), [mine])
        self.assertEqual(passkeys.identity_fingerprints("Developer ID Application: Nobody (QQQQQ11111)", listing), [])

    def test_a_profile_made_with_another_certificate_is_told(self):
        profile = read(profile_plist(certificates=(CERTIFICATE,)))
        self.assertEqual(passkeys.certificate_problems(profile, [passkeys.fingerprint(CERTIFICATE)]), [])
        found = passkeys.certificate_problems(profile, [passkeys.fingerprint(OTHER_CERTIFICATE)])
        self.assertEqual(len(found), 1)
        self.assertIn("make the profile again", found[0])
        # Nothing to compare: no profile, no certificate found, or a profile that names none.
        self.assertEqual(passkeys.certificate_problems(None, [passkeys.fingerprint(CERTIFICATE)]), [])
        self.assertEqual(passkeys.certificate_problems(profile, []), [])
        self.assertEqual(passkeys.certificate_problems(read(profile_plist()), ["0" * 40]), [])

    def test_without_a_profile_nothing_changes(self):
        self.assertIsNone(passkeys.from_env({}, IDENTITY))
        self.assertEqual(passkeys.app_entitlements(None), {})
        self.assertIsNone(passkeys.embed(Path("/nowhere/SID.app"), None))
        self.assertIn("off", passkeys.describe(None))


class SigningWithAProfileTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.path = Path(self.folder.name) / "Sid.provisionprofile"
        self.path.write_bytes(b"signed profile bytes")
        self.decode = mock.patch.object(passkeys, "decode_with_security", side_effect=lambda path: profile_plist())
        self.decode.start()

    def tearDown(self):
        self.decode.stop()
        self.folder.cleanup()

    def test_a_good_profile_adds_the_entitlement_to_the_app_only(self):
        settings = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY,
                                              "SID_PROVISIONING_PROFILE": str(self.path)})
        self.assertIsNotNone(settings.profile)
        app = signing.entitlements_for(Path("SID.app"), "app", settings.profile)
        self.assertTrue(app[passkeys.PASSKEY])
        self.assertIn("com.apple.security.device.camera", app)
        helper = signing.entitlements_for(Path("SID Helper (Renderer).app"), "helper", settings.profile)
        self.assertNotIn(passkeys.PASSKEY, helper)
        self.assertNotIn(passkeys.PASSKEY, signing.entitlements_for(Path("SID.app"), "app"))

    def test_the_profile_is_embedded_before_the_app_is_signed(self):
        settings = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY,
                                              "SID_PROVISIONING_PROFILE": str(self.path)})
        app = Path(self.folder.name) / "SID.app"
        (app / "Contents/MacOS").mkdir(parents=True)
        commands = []

        def run(command):
            commands.append(list(command))
            if command[-1] == str(app):
                self.assertTrue((app / passkeys.EMBEDDED).is_file(), "the profile is sealed with the app")
            return ""

        signing.sign_app(app, settings, run=run, say=lambda text: None)
        self.assertEqual((app / passkeys.EMBEDDED).read_bytes(), b"signed profile bytes")
        self.assertIn("--entitlements", commands[-1])

    def test_a_profile_without_an_identity_or_that_cannot_serve_stops_the_build(self):
        with self.assertRaises(signing.SigningError):
            signing.settings_from_env({"SID_PROVISIONING_PROFILE": str(self.path)})
        with mock.patch.object(passkeys, "decode_with_security", side_effect=lambda path: profile_plist(passkey=False)):
            with self.assertRaises(signing.SigningError):
                signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_PROVISIONING_PROFILE": str(self.path)})
            lenient = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_SIGNING_LENIENT": "1",
                                                 "SID_PROVISIONING_PROFILE": str(self.path)})
            self.assertIsNone(lenient.profile)
            self.assertTrue(any("without iCloud Keychain passkeys" in warning for warning in lenient.warnings))

    def test_verification_checks_the_signed_app_carries_it(self):
        settings = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY,
                                              "SID_PROVISIONING_PROFILE": str(self.path)})
        app = Path(self.folder.name) / "SID.app"
        (app / "Contents").mkdir(parents=True)
        carried = plistlib.dumps({passkeys.PASSKEY: True}).decode()

        def run(command):
            return carried if "--entitlements" in command else ""

        with self.assertRaises(signing.SigningError):
            signing.verify_app(app, settings, run=run, say=lambda text: None)
        (app / passkeys.EMBEDDED).write_bytes(b"profile")
        lines = []
        signing.verify_app(app, settings, run=run, say=lines.append)
        self.assertTrue(any(line.startswith("passkeys: iCloud Keychain on") for line in lines), lines)

    def test_verification_stops_an_app_signed_with_a_certificate_its_profile_does_not_name(self):
        made_with = profile_plist(certificates=(CERTIFICATE,))
        with mock.patch.object(passkeys, "decode_with_security", side_effect=lambda path: made_with):
            settings = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY,
                                                  "SID_PROVISIONING_PROFILE": str(self.path)})
        app = Path(self.folder.name) / "SID.app"
        (app / "Contents").mkdir(parents=True)
        (app / passkeys.EMBEDDED).write_bytes(b"profile")
        carried = plistlib.dumps({passkeys.PASSKEY: True}).decode()

        def signed_with(certificate):
            def run(command):
                extract = next((part for part in command if part.startswith("--extract-certificates=")), None)
                if extract:
                    Path(extract.partition("=")[2] + "0").write_bytes(certificate)
                return carried if "--entitlements" in command else ""
            return run

        with self.assertRaises(signing.SigningError) as stopped:
            signing.verify_app(app, settings, run=signed_with(OTHER_CERTIFICATE), say=lambda text: None)
        self.assertIn("make the profile again", str(stopped.exception))
        lines = []
        signing.verify_app(app, settings, run=signed_with(CERTIFICATE), say=lines.append)
        self.assertTrue(any(line.startswith("passkeys: iCloud Keychain on") for line in lines), lines)


if __name__ == "__main__":
    unittest.main()

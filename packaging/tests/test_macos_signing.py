"""Tests for packaging/macos: signing, notarization, the CI keychain. No certificate is needed: what would run is
recorded, not run. The disk image has its own tests (test_macos_dmg.py)."""
import base64
import json
import os
import plistlib
import tempfile
import unittest
from pathlib import Path

from support import ROOT, add_path

add_path("packaging/macos")
add_path("packaging")
import ci_keychain  # noqa: E402
import entitlements  # noqa: E402
import signing  # noqa: E402

IDENTITY = "Developer ID Application: Example Name (ABCDE12345)"
SECRET_PASSWORD = "app-specific-SECRET-password"


def fake_app(folder):
    """A bundle with the shape of SID.app: a flat framework with libraries, five helpers, the app."""
    app = Path(folder) / "SID.app"
    framework = app / "Contents/Frameworks/Chromium Embedded Framework.framework"
    (framework / "Libraries").mkdir(parents=True)
    (framework / "Resources").mkdir()
    for library in ("libvulkan.dylib", "libvk_swiftshader.dylib", "libcef_sandbox.dylib"):
        (framework / "Libraries" / library).write_bytes(b"\xcf\xfa\xed\xfe" + b"0" * 2000)
    (framework / "Libraries" / "vk_swiftshader_icd.json").write_text("{}")
    (framework / "Chromium Embedded Framework").write_bytes(b"\xcf\xfa\xed\xfe" + b"0" * 5000)
    (framework / "Resources" / "Info.plist").write_bytes(plistlib.dumps({"CFBundleExecutable": "Chromium Embedded Framework"}))
    for suffix in ("", " (GPU)", " (Renderer)", " (Plugin)", " (Alerts)"):
        executable = app / f"Contents/Frameworks/SID Helper{suffix}.app/Contents/MacOS/SID Helper{suffix}"
        executable.parent.mkdir(parents=True)
        executable.write_bytes(b"\xcf\xfa\xed\xfe" + b"0" * 3000)
    main = app / "Contents/MacOS/SID"
    main.parent.mkdir(parents=True)
    main.write_bytes(b"\xcf\xfa\xed\xfe" + b"0" * 3000)
    (app / "Contents/Resources").mkdir()
    (app / "Contents/Resources/AppIcon.icns").write_bytes(b"icns")
    return app


class SettingsTests(unittest.TestCase):
    def test_nothing_set_is_an_ad_hoc_build(self):
        settings = signing.settings_from_env({})
        self.assertEqual((settings.identity, settings.signed, settings.notarized), ("", False, False))
        self.assertIn("ad hoc", settings.mode())

    def test_an_identity_alone_is_signed_but_not_notarized(self):
        settings = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_SIGN_KEYCHAIN": "/k.keychain-db"})
        self.assertEqual((settings.signed, settings.notarized, settings.keychain), (True, False, "/k.keychain-db"))

    def test_each_notarization_credential_has_its_arguments(self):
        profile = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_PROFILE": "sid"})
        self.assertEqual(profile.notary.arguments(), ["--keychain-profile", "sid"])
        self.assertTrue(profile.notarized)
        with tempfile.TemporaryDirectory() as folder:
            key = Path(folder) / "AuthKey.p8"
            key.write_text("k")
            api = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_KEY_PATH": str(key), "SID_NOTARY_KEY_ID": "K1",
                                             "SID_NOTARY_ISSUER": "I1"})
            self.assertEqual(api.notary.arguments(), ["--key", str(key), "--key-id", "K1", "--issuer", "I1"])
            personal = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_KEY_PATH": str(key), "SID_NOTARY_KEY_ID": "K1"})
            self.assertNotIn("--issuer", personal.notary.arguments())
        apple = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_APPLE_ID": "me@example.com",
                                           "SID_NOTARY_PASSWORD": SECRET_PASSWORD, "SID_NOTARY_TEAM_ID": "ABCDE12345"})
        arguments = apple.notary.arguments()
        self.assertNotIn(SECRET_PASSWORD, " ".join(arguments))
        self.assertIn("@env:SID_NOTARY_PASSWORD", arguments)

    def test_a_half_set_group_is_an_error_except_in_ci(self):
        half = {"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_APPLE_ID": "me@example.com"}
        with self.assertRaises(signing.SigningError) as raised:
            signing.settings_from_env(half)
        self.assertIn("SID_NOTARY_PASSWORD", str(raised.exception))
        lenient = signing.settings_from_env(dict(half, SID_SIGNING_LENIENT="1"))
        self.assertFalse(lenient.notarized)
        self.assertTrue(lenient.warnings)
        with self.assertRaises(signing.SigningError):
            signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY, "SID_NOTARY_KEY_ID": "K1"})

    def test_in_ci_a_complete_group_is_used_though_another_is_half_set(self):
        env = {"SID_SIGN_IDENTITY": IDENTITY, "SID_SIGNING_LENIENT": "1", "SID_NOTARY_KEY_ID": "K1",  # no key file: half set
               "SID_NOTARY_APPLE_ID": "me@example.com", "SID_NOTARY_PASSWORD": SECRET_PASSWORD, "SID_NOTARY_TEAM_ID": "ABCDE12345"}
        settings = signing.settings_from_env(env)
        self.assertEqual(settings.notary.kind, "apple_id")
        self.assertTrue(settings.warnings)
        with self.assertRaises(signing.SigningError):
            signing.settings_from_env({key: value for key, value in env.items() if key != "SID_SIGNING_LENIENT"})

    def test_notarization_without_an_identity_is_ignored_with_a_warning(self):
        settings = signing.settings_from_env({"SID_NOTARY_PROFILE": "sid"})
        self.assertFalse(settings.notarized)
        self.assertTrue(settings.warnings)


class CommandTests(unittest.TestCase):
    def test_ad_hoc_is_the_plain_command(self):
        self.assertEqual(signing.codesign_command(Path("/a/SID.app"), signing.Settings()), ["codesign", "--force", "--sign", "-", "/a/SID.app"])

    def test_developer_id_gets_the_hardened_runtime_a_timestamp_and_never_deep(self):
        settings = signing.Settings(identity=IDENTITY, keychain="/k.keychain-db")
        command = signing.codesign_command(Path("/a/SID.app"), settings, Path("/e.entitlements"))
        self.assertEqual(command, ["codesign", "--force", "--timestamp", "--options", "runtime", "--sign", IDENTITY,
                                   "--keychain", "/k.keychain-db", "--entitlements", "/e.entitlements", "/a/SID.app"])
        self.assertNotIn("--deep", command)

    def test_the_other_commands(self):
        notary = signing.Notary("profile", profile="sid")
        submit = signing.notarytool_submit_command(Path("/a.zip"), notary)
        self.assertEqual(submit[:4], ["xcrun", "notarytool", "submit", "/a.zip"])
        self.assertIn("--wait", submit)
        self.assertEqual(submit[-2:], ["--output-format", "json"])
        self.assertEqual(signing.notarytool_log_command("id-1", notary), ["xcrun", "notarytool", "log", "id-1", "--keychain-profile", "sid"])
        self.assertEqual(signing.stapler_commands(Path("/a.app")), [["xcrun", "stapler", "staple", "/a.app"], ["xcrun", "stapler", "validate", "/a.app"]])
        self.assertEqual(signing.gatekeeper_command(Path("/a.app"))[:3], ["spctl", "--assess", "--type"])
        self.assertIn("context:primary-signature", signing.gatekeeper_command(Path("/a.dmg"), "open"))

    def test_notary_output_is_read_from_json_or_plain_text(self):
        self.assertEqual(signing.parse_notary_output('{"id": "abc-123", "status": "Accepted", "message": "Processing complete"}'), ("abc-123", "Accepted"))
        noisy = 'Conducting pre-submission checks...\n{"id": "1111-2222-3333-4444-5555", "status": "Invalid"}\n'
        self.assertEqual(signing.parse_notary_output(noisy), ("1111-2222-3333-4444-5555", "Invalid"))
        plain = "Processing complete\n  id: 2efe2717-52ef-43a5-96dc-0797e4ca1041\n  status: Accepted"
        self.assertEqual(signing.parse_notary_output(plain), ("2efe2717-52ef-43a5-96dc-0797e4ca1041", "Accepted"))
        self.assertEqual(signing.parse_notary_output("nothing here"), ("", ""))

    def test_entitlements_of_each_helper(self):
        self.assertEqual(entitlements.for_helper("SID Helper"), {})
        self.assertIn("com.apple.security.cs.allow-jit", entitlements.for_helper("SID Helper (GPU)"))
        self.assertIn("com.apple.security.cs.allow-jit", entitlements.for_helper("SID Helper (Renderer)"))
        plugin = entitlements.for_helper("SID Helper (Plugin)")
        self.assertIn("com.apple.security.cs.disable-library-validation", plugin)
        self.assertEqual(entitlements.for_helper("Something Else"), {})
        self.assertIn("com.apple.security.device.camera", signing.entitlements_for(Path("SID.app"), "app"))
        self.assertEqual(signing.entitlements_for(Path("libvulkan.dylib"), "library"), {})


class OrderTests(unittest.TestCase):
    def test_signing_goes_inside_out(self):
        with tempfile.TemporaryDirectory() as folder:
            app = fake_app(folder)
            order = signing.nested_code(app)
            kinds = [kind for _, kind in order]
            self.assertEqual(kinds, ["library"] * 3 + ["framework"] + ["helper"] * 5)
            names = [path.name for path, _ in order]
            self.assertEqual(sorted(names[:3]), ["libcef_sandbox.dylib", "libvk_swiftshader.dylib", "libvulkan.dylib"])
            self.assertEqual(names[3], "Chromium Embedded Framework.framework")
            self.assertTrue(all(name.startswith("SID Helper") for name in names[4:]))
            self.assertNotIn("Chromium Embedded Framework", [path.name for path, kind in order if kind == "library"])

    def test_sign_app_signs_each_piece_once_with_the_right_entitlements_and_the_app_last(self):
        with tempfile.TemporaryDirectory() as folder:
            app = fake_app(folder)
            recorded = []

            def run(command):
                entitlement_file = command[command.index("--entitlements") + 1] if "--entitlements" in command else None
                recorded.append((command[-1], plistlib.loads(Path(entitlement_file).read_bytes()) if entitlement_file else None))
                return ""

            settings = signing.Settings(identity=IDENTITY)
            signed = signing.sign_app(app, settings, run=run, say=lambda text: None)
            self.assertEqual(len(recorded), 10)
            self.assertEqual(recorded[-1][0], str(app))
            self.assertEqual(signed[-1], app)
            self.assertIn("com.apple.security.device.camera", recorded[-1][1])
            gpu = next(entry for entry in recorded if entry[0].endswith("SID Helper (GPU).app"))
            self.assertEqual(gpu[1], {"com.apple.security.cs.allow-jit": True})
            plain = next(entry for entry in recorded if entry[0].endswith("SID Helper.app"))
            self.assertIsNone(plain[1])
            libraries = [entry for entry in recorded if entry[0].endswith(".dylib")]
            self.assertTrue(all(entry[1] is None for entry in libraries))
            self.assertEqual(len({entry[0] for entry in recorded}), 10)

    def test_an_ad_hoc_run_has_no_entitlements_and_no_options(self):
        with tempfile.TemporaryDirectory() as folder:
            app = fake_app(folder)
            commands = []
            signing.sign_app(app, signing.Settings(), run=lambda command: commands.append(command) or "", say=lambda text: None)
            self.assertTrue(all(command[:4] == ["codesign", "--force", "--sign", "-"] for command in commands))


class LocalSigningTests(unittest.TestCase):
    LISTING = ('  1) ' + "A" * 40 + ' "Apple Development: dev@example.com (ABCDE12345)"\n'
               '  2) ' + "B" * 40 + ' "Sid Browser Local Signing"\n'
               '  3) ' + "C" * 40 + ' "Developer ID Application: Test (ABCDE12345)"\n'
               '     3 valid identities found\n')

    def test_developer_id_comes_first_then_apple_development_then_any(self):
        self.assertEqual(signing.local_identity_choice(self.LISTING), "Developer ID Application: Test (ABCDE12345)")
        without = "\n".join(line for line in self.LISTING.splitlines() if "Developer ID" not in line)
        self.assertEqual(signing.local_identity_choice(without), "Apple Development: dev@example.com (ABCDE12345)")
        only = "  1) " + "B" * 40 + ' "Sid Browser Local Signing"\n'
        self.assertEqual(signing.local_identity_choice(only), "Sid Browser Local Signing")
        self.assertEqual(signing.local_identity_choice("     0 valid identities found\n"), "")

    def test_a_local_build_is_signed_plainly_with_a_stable_identity(self):
        settings = signing.settings_from_env({}, find_local=lambda: "Apple Development: x (T)")
        self.assertFalse(settings.signed)
        self.assertEqual(signing.codesign_command(Path("/a/SID.app"), settings),
                         ["codesign", "--force", "--sign", "Apple Development: x (T)", "/a/SID.app"])

    def test_the_environment_chooses_or_turns_it_off(self):
        found = lambda: "Found"
        self.assertEqual(signing.settings_from_env({"SID_LOCAL_SIGN_IDENTITY": "Mine"}, find_local=found).local_identity, "Mine")
        self.assertEqual(signing.settings_from_env({"SID_LOCAL_SIGN_IDENTITY": "-"}, find_local=found).local_identity, "")
        self.assertEqual(signing.settings_from_env({}).local_identity, "")
        release = signing.settings_from_env({"SID_SIGN_IDENTITY": IDENTITY}, find_local=found)
        self.assertEqual(release.local_identity, "")


class NotarizeTests(unittest.TestCase):
    def settings(self):
        return signing.Settings(identity=IDENTITY, notary=signing.Notary("profile", profile="sid"))

    def test_accepted(self):
        calls = []

        def run(command):
            calls.append(command)
            return '{"id": "id-9", "status": "Accepted"}'

        self.assertEqual(signing.notarize(Path("/a.zip"), self.settings(), run=run, say=lambda text: None), "id-9")
        self.assertEqual(len(calls), 1)

    def test_invalid_fetches_apples_log_and_stops(self):
        calls = []

        def run(command):
            calls.append(command)
            if command[2] == "submit":
                raise signing.SigningError('notarytool failed\n{"id": "id-7", "status": "Invalid"}')
            return '{"issues": [{"message": "The binary is not signed with a valid Developer ID certificate."}]}'

        with self.assertRaises(signing.SigningError) as raised:
            signing.notarize(Path("/a.zip"), self.settings(), run=run, say=lambda text: None)
        self.assertIn("not signed with a valid Developer ID", str(raised.exception))
        self.assertEqual(calls[1][2], "log")

    def test_an_upload_that_fails_before_a_submission_is_tried_again(self):
        answers = [signing.SigningError("Error: HTTPClientError.connectTimeout"), '{"id": "id-3", "status": "Accepted"}']
        pauses = []

        def run(command):
            answer = answers.pop(0)
            if isinstance(answer, Exception):
                raise answer
            return answer

        identifier = signing.notarize(Path("/a.zip"), self.settings(), run=run, say=lambda text: None, sleep=pauses.append)
        self.assertEqual((identifier, pauses), ("id-3", [signing.NOTARY_PAUSE]))

    def test_uploads_that_keep_failing_stop_after_the_last_try(self):
        calls = []

        def run(command):
            calls.append(command)
            raise signing.SigningError("Error: HTTPClientError.connectTimeout")

        with self.assertRaises(signing.SigningError) as raised:
            signing.notarize(Path("/a.zip"), self.settings(), run=run, say=lambda text: None, sleep=lambda seconds: None)
        self.assertEqual(len(calls), signing.NOTARY_TRIES)
        self.assertIn("connectTimeout", str(raised.exception))

    def test_no_credentials_is_an_error(self):
        with self.assertRaises(signing.SigningError):
            signing.notarize(Path("/a.zip"), signing.Settings(identity=IDENTITY), run=lambda command: "", say=lambda text: None)


class VerifyTests(unittest.TestCase):
    def test_ad_hoc_checks_the_seal_and_not_gatekeeper(self):
        commands = []
        signing.verify_app(Path("/a.app"), signing.Settings(), run=lambda command: commands.append(command) or "", say=lambda text: None)
        self.assertEqual([command[0] for command in commands], ["codesign"])
        self.assertIn("--strict", commands[0])

    def test_developer_id_without_notarization_tolerates_gatekeeper_refusing(self):
        def run(command):
            if command[0] == "spctl":
                raise signing.SigningError("rejected (Unnotarized Developer ID)")
            return ""

        signing.verify_app(Path("/a.app"), signing.Settings(identity=IDENTITY), run=run, say=lambda text: None)

    def test_a_notarized_app_must_pass_gatekeeper(self):
        def run(command):
            if command[0] == "spctl":
                raise signing.SigningError("rejected")
            return ""

        settings = signing.Settings(identity=IDENTITY, notary=signing.Notary("profile", profile="sid"))
        with self.assertRaises(signing.SigningError):
            signing.verify_app(Path("/a.app"), settings, run=run, say=lambda text: None)

    def test_the_disk_image_is_signed_only_with_an_identity(self):
        commands = []
        signing.sign_disk_image(Path("/a.dmg"), signing.Settings(), run=lambda command: commands.append(command) or "")
        self.assertEqual(commands, [])
        signing.sign_disk_image(Path("/a.dmg"), signing.Settings(identity=IDENTITY), run=lambda command: commands.append(command) or "")
        self.assertEqual(commands[0][:4], ["codesign", "--force", "--timestamp", "--sign"])


class KeychainTests(unittest.TestCase):
    OUTPUT = '''  1) 1234567890ABCDEF1234567890ABCDEF12345678 "Apple Development: someone (XXXXXXXXXX)"
  2) ABCDEF1234567890ABCDEF1234567890ABCDEF12 "Developer ID Application: Example Name (ABCDE12345)"
  3) 0000000000000000000000000000000000000001 "Developer ID Application: Other Team (ZZZZZZZZZZ)"
     3 valid identities found'''

    def test_the_identity_is_the_developer_id_application_one_of_the_team(self):
        names = ci_keychain.parse_identities(self.OUTPUT)
        self.assertEqual(len(names), 3)
        self.assertEqual(ci_keychain.choose_identity(names), "Developer ID Application: Example Name (ABCDE12345)")
        self.assertEqual(ci_keychain.choose_identity(names, "ZZZZZZZZZZ"), "Developer ID Application: Other Team (ZZZZZZZZZZ)")
        self.assertEqual(ci_keychain.choose_identity(names, "NOPE"), "")

    def test_commands(self):
        keychain = Path("/tmp/k.keychain-db")
        create = ci_keychain.create_commands(keychain, "pw")
        self.assertEqual([command[1] for command in create], ["create-keychain", "set-keychain-settings", "unlock-keychain"])
        imported = ci_keychain.import_commands(keychain, Path("/c.p12"), "p12pw", "pw")
        self.assertIn("-T", imported[0])
        self.assertEqual(imported[1][1], "set-key-partition-list")
        self.assertEqual(ci_keychain.search_list_command(keychain, ["/login.keychain-db"])[-2:], [str(keychain), "/login.keychain-db"])

    def test_without_the_secrets_it_does_nothing_and_succeeds(self):
        said = []
        with tempfile.TemporaryDirectory() as folder:
            self.assertIsNone(ci_keychain.do_import({}, Path(folder), run=lambda command: self.fail("nothing may run"), say=said.append))
            self.assertIsNone(ci_keychain.do_import({"APPLE_CERT_P12_BASE64": "AAAA"}, Path(folder), run=lambda command: self.fail("nothing may run"), say=said.append))
        self.assertTrue(any("ad hoc" in line for line in said))

    def test_with_the_secrets_it_imports_and_reports_the_identity(self):
        commands = []

        def run(command):
            commands.append(command)
            if command[:3] == ["security", "list-keychains", "-d"] and len(command) == 4:
                return '    "/Users/runner/Library/Keychains/login.keychain-db"\n'
            if command[1] == "find-identity":
                return self.OUTPUT
            return ""

        with tempfile.TemporaryDirectory() as folder:
            env = {"APPLE_CERT_P12_BASE64": base64.b64encode(b"p12").decode(), "APPLE_CERT_PASSWORD": "p12pw", "APPLE_TEAM_ID": "ABCDE12345"}
            lines = ci_keychain.do_import(env, Path(folder), run=run, say=lambda text: None)
            self.assertEqual(lines[0], "SID_SIGN_IDENTITY=Developer ID Application: Example Name (ABCDE12345)")
            self.assertTrue(lines[1].startswith("SID_SIGN_KEYCHAIN="))
            self.assertFalse((Path(folder) / "sid-developer-id.p12").exists(), "the certificate file is removed at once")
        self.assertEqual(commands[0][1], "create-keychain")

    def test_the_notary_key_is_written_with_private_permissions(self):
        with tempfile.TemporaryDirectory() as folder:
            env = {"APPLE_API_KEY_P8_BASE64": base64.b64encode(b"-----BEGIN PRIVATE KEY-----").decode(), "APPLE_API_KEY_ID": "K1"}
            lines = ci_keychain.write_notary_key(env, Path(folder), say=lambda text: None)
            path = Path(lines[0].split("=", 1)[1])
            self.assertEqual(path.read_bytes(), b"-----BEGIN PRIVATE KEY-----")
            self.assertEqual(oct(path.stat().st_mode & 0o777), "0o600")
            self.assertIsNone(ci_keychain.write_notary_key({}, Path(folder)))


if __name__ == "__main__":
    unittest.main()

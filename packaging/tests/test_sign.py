"""Tests for packaging/sign.py: the Authenticode and GPG hooks, with a recording signtool and a real throw-away GPG key."""
import base64
import io
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

from support import load

sign = load("sid_sign", "packaging/sign.py")

SECRET = "TOPSECRET-VALUE-0123456789"


def fake_signtool(folder, fail_sign=0, fail_verify=False):
    """A `signtool` that records its arguments (and the certificate file it was given) and fails when told to."""
    record = Path(folder) / "record.jsonl"
    count = Path(folder) / "count"
    script = Path(folder) / "signtool"
    script.write_text(f"""#!{sys.executable}
import json, os, sys
args = sys.argv[1:]
entry = {{"args": args}}
if "/f" in args:
    entry["pfx"] = open(args[args.index("/f") + 1], "rb").read().decode("latin-1")
if "/dmdf" in args:
    entry["metadata"] = open(args[args.index("/dmdf") + 1]).read()
open({str(record)!r}, "a").write(json.dumps(entry) + "\\n")
if args[0] == "sign":
    n = int(open({str(count)!r}).read()) if os.path.exists({str(count)!r}) else 0
    open({str(count)!r}, "w").write(str(n + 1))
    if n < {fail_sign}:
        print("SignTool Error: timestamp server did not answer")
        sys.exit(1)
if args[0] == "verify" and {fail_verify!r}:
    print("SignTool Error: A certificate chain could not be built to a trusted root authority.")
    sys.exit(1)
""")
    script.chmod(script.stat().st_mode | stat.S_IEXEC)
    return script, record


def records(record):
    return [json.loads(line) for line in Path(record).read_text().splitlines()]


class AuthenticodeConfigTests(unittest.TestCase):
    def test_nothing_set_means_nothing_to_sign_with(self):
        self.assertIsNone(sign.authenticode_config({}))
        self.assertFalse(sign.sign_authenticode(["a.exe"], {}))

    def test_a_certificate_file_wins_over_a_store_entry_over_trusted_signing(self):
        everything = {"SID_WINDOWS_CERT_PFX_BASE64": "AAAA", "SID_WINDOWS_CERT_PASSWORD": "p", "SID_WINDOWS_CERT_SHA1": "ab cd",
                      "SID_TRUSTED_SIGNING_ENDPOINT": "https://x"}
        self.assertEqual(sign.authenticode_config(everything)["kind"], "pfx")
        del everything["SID_WINDOWS_CERT_PFX_BASE64"]
        config = sign.authenticode_config(everything)
        self.assertEqual((config["kind"], config["thumbprint"], config["store"]), ("store", "abcd", "My"))
        del everything["SID_WINDOWS_CERT_SHA1"]
        self.assertEqual(sign.authenticode_config(everything)["kind"], "trusted")

    def test_trusted_signing_uses_microsofts_timestamp_and_the_others_digicerts(self):
        self.assertEqual(sign.authenticode_config({"SID_TRUSTED_SIGNING_ACCOUNT": "a"})["timestamp"], sign.TRUSTED_SIGNING_TIMESTAMP)
        self.assertEqual(sign.authenticode_config({"SID_WINDOWS_CERT_SHA1": "ab"})["timestamp"], sign.DEFAULT_TIMESTAMP)
        self.assertEqual(sign.authenticode_config({"SID_WINDOWS_CERT_SHA1": "ab", "SID_WINDOWS_TIMESTAMP_URL": "http://t"})["timestamp"], "http://t")

    def test_a_half_set_up_certificate_is_a_problem_not_a_silent_unsigned_build(self):
        config = sign.authenticode_config({"SID_WINDOWS_CERT_PFX_BASE64": "AAAA"})
        self.assertIn("SID_WINDOWS_CERT_PASSWORD is not set", sign.authenticode_problems(config, {}))
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "a.exe"
            target.write_text("x")
            with self.assertRaises(sign.SignError):
                sign.sign_authenticode([target], {"SID_WINDOWS_CERT_PFX_BASE64": "AAAA"})
        trusted = sign.authenticode_config({"SID_TRUSTED_SIGNING_ACCOUNT": "a"})
        problems = " ".join(sign.authenticode_problems(trusted, {}))
        for name in ("SID_TRUSTED_SIGNING_ENDPOINT", "SID_TRUSTED_SIGNING_PROFILE", "SID_TRUSTED_SIGNING_DLIB", "AZURE_CLIENT_SECRET"):
            self.assertIn(name, problems)

    def test_command_lines(self):
        pfx = {"kind": "pfx", "password": "pw", "timestamp": "http://t"}
        command = sign.signtool_sign_command("signtool", pfx, ["a.exe", "b.dll"], pfx="c.pfx")
        self.assertEqual(command[:9], ["signtool", "sign", "/fd", "SHA256", "/tr", "http://t", "/td", "SHA256", "/d"])
        self.assertEqual(command[-4:], ["/p", "pw", "a.exe", "b.dll"])
        self.assertIn("c.pfx", command)
        store = {"kind": "store", "thumbprint": "abcd", "store": "My", "machine": "1", "timestamp": "http://t"}
        command = sign.signtool_sign_command("signtool", store, ["a.exe"])
        self.assertEqual(command[-6:], ["/sha1", "abcd", "/s", "My", "/sm", "a.exe"])
        trusted = {"kind": "trusted", "dlib": "d.dll", "timestamp": "http://t"}
        command = sign.signtool_sign_command("signtool", trusted, ["a.exe"], metadata="m.json")
        self.assertEqual(command[-5:], ["/dlib", "d.dll", "/dmdf", "m.json", "a.exe"])
        self.assertEqual(sign.signtool_verify_command("signtool", ["a.exe"]), ["signtool", "verify", "/pa", "/v", "a.exe"])

    def test_the_metadata_file_of_trusted_signing(self):
        text = sign.trusted_signing_metadata({"endpoint": "https://eus.codesigning.azure.net", "account": "acct", "profile": "prof"})
        self.assertEqual(json.loads(text), {"Endpoint": "https://eus.codesigning.azure.net", "CodeSigningAccountName": "acct",
                                            "CertificateProfileName": "prof"})

    def test_the_password_never_reaches_the_log(self):
        command = ["signtool", "sign", "/f", "c.pfx", "/p", SECRET, "a.exe"]
        self.assertNotIn(SECRET, sign.masked(command))
        self.assertIn("a.exe", sign.masked(command))


class AuthenticodeRunTests(unittest.TestCase):
    def env(self, folder, signtool, **more):
        values = {"SID_SIGNTOOL": str(signtool), "SID_WINDOWS_CERT_PFX_BASE64": base64.b64encode(b"PFXBYTES").decode(),
                  "SID_WINDOWS_CERT_PASSWORD": SECRET}
        values.update(more)
        return values

    def test_signs_with_a_certificate_from_a_secret_and_checks_the_result(self):
        with tempfile.TemporaryDirectory() as folder:
            signtool, record = fake_signtool(folder)
            target = Path(folder) / "SID.exe"
            target.write_text("exe")
            out = io.StringIO()
            with redirect_stdout(out):
                self.assertTrue(sign.sign_authenticode([str(target)], self.env(folder, signtool)))
            calls = records(record)
            self.assertEqual([call["args"][0] for call in calls], ["sign", "verify"])
            self.assertEqual(calls[0]["pfx"], "PFXBYTES")
            self.assertEqual(calls[1]["args"][-1], str(target))
            self.assertNotIn(SECRET, out.getvalue())
            self.assertFalse(Path(calls[0]["args"][calls[0]["args"].index("/f") + 1]).exists())  # the temporary certificate is gone

    def test_trusted_signing_writes_the_metadata_file(self):
        with tempfile.TemporaryDirectory() as folder:
            signtool, record = fake_signtool(folder)
            dlib = Path(folder) / "Azure.CodeSigning.Dlib.dll"
            dlib.write_text("dll")
            target = Path(folder) / "SID.msi"
            target.write_text("msi")
            env = {"SID_SIGNTOOL": str(signtool), "SID_TRUSTED_SIGNING_ENDPOINT": "https://e", "SID_TRUSTED_SIGNING_ACCOUNT": "a",
                   "SID_TRUSTED_SIGNING_PROFILE": "p", "SID_TRUSTED_SIGNING_DLIB": str(dlib), "AZURE_TENANT_ID": "t",
                   "AZURE_CLIENT_ID": "c", "AZURE_CLIENT_SECRET": "s"}
            with redirect_stdout(io.StringIO()):
                self.assertTrue(sign.sign_authenticode([target], env))
            first = records(record)[0]
            self.assertEqual(json.loads(first["metadata"])["CertificateProfileName"], "p")
            self.assertIn("/dlib", first["args"])

    def test_a_failing_time_stamp_server_is_tried_again_then_reported(self):
        with tempfile.TemporaryDirectory() as folder:
            signtool, record = fake_signtool(folder, fail_sign=1)
            target = Path(folder) / "a.exe"
            target.write_text("x")
            with redirect_stdout(io.StringIO()), mock.patch.object(sign.time, "sleep"):
                self.assertTrue(sign.sign_authenticode([target], self.env(folder, signtool)))
            self.assertEqual([call["args"][0] for call in records(record)].count("sign"), 2)
        with tempfile.TemporaryDirectory() as folder:
            signtool, record = fake_signtool(folder, fail_sign=99)
            target = Path(folder) / "a.exe"
            target.write_text("x")
            with redirect_stdout(io.StringIO()), mock.patch.object(sign.time, "sleep"):
                with self.assertRaises(sign.SignError) as raised:
                    sign.sign_authenticode([target], self.env(folder, signtool))
            self.assertIn("timestamp server", str(raised.exception))

    def test_a_signature_windows_does_not_trust_fails_unless_told_to_skip_the_check(self):
        with tempfile.TemporaryDirectory() as folder:
            signtool, record = fake_signtool(folder, fail_verify=True)
            target = Path(folder) / "a.exe"
            target.write_text("x")
            with redirect_stdout(io.StringIO()):
                with self.assertRaises(sign.SignError):
                    sign.sign_authenticode([target], self.env(folder, signtool))
                self.assertTrue(sign.sign_authenticode([target], self.env(folder, signtool, SID_SIGN_SKIP_VERIFY="1")))

    def test_a_missing_signtool_and_a_missing_file_are_errors_when_signing_is_set_up(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "a.exe"
            target.write_text("x")
            env = {"SID_WINDOWS_CERT_SHA1": "abcd", "SID_SIGNTOOL": str(Path(folder) / "nope.exe")}
            with self.assertRaises(sign.SignError):
                sign.sign_authenticode([target], env)
            with self.assertRaises(sign.SignError):
                sign.sign_authenticode([Path(folder) / "missing.exe"], env)


class GpgTests(unittest.TestCase):
    def test_nothing_set_means_unsigned(self):
        self.assertIsNone(sign.gpg_config({}))
        self.assertFalse(sign.sign_gpg(["x"], {}))

    def test_a_secret_is_armor_or_base64_of_it(self):
        armor = "-----BEGIN PGP PRIVATE KEY BLOCK-----\nabc\n-----END PGP PRIVATE KEY BLOCK-----"
        self.assertEqual(sign.armored_key_text(armor), armor)
        self.assertEqual(sign.armored_key_text(base64.b64encode(armor.encode()).decode()), armor)
        with self.assertRaises(sign.SignError):
            sign.armored_key_text("not a key")
        with self.assertRaises(sign.SignError):
            sign.armored_key_text(base64.b64encode(b"plain text").decode())

    def test_command_lines(self):
        command = sign.gpg_sign_command("gpg", output="f.asc", path="f", key_id="K", home="/h", passphrase=True)
        self.assertEqual(command[:4], ["gpg", "--batch", "--yes", "--no-tty"])
        self.assertIn("--passphrase-fd", command)
        self.assertEqual(command[-5:], ["--armor", "--detach-sign", "--output", "f.asc", "f"])
        self.assertNotIn("--passphrase-fd", sign.gpg_sign_command("gpg", output="f.asc", path="f"))
        self.assertEqual(sign.signature_name("a/b.deb"), "a/b.deb.asc")

    def test_release_files_are_the_linux_ones_and_the_checksums_last(self):
        with tempfile.TemporaryDirectory() as folder:
            dist = Path(folder)
            for name in ("SID-linux-x86_64.tar.gz", "SID-linux-x86_64.deb", "SID-linux-x86_64.AppImage", "SID-macos-arm64.dmg",
                         "SID-windows-x86_64.zip", "SHA256SUMS", "SHA256SUMS.sig", "SID-linux-x86_64.deb.asc"):
                (dist / name).write_text("x")
            names = [path.name for path in sign.release_files_for_gpg(dist)]
            self.assertEqual(names, ["SID-linux-x86_64.AppImage", "SID-linux-x86_64.deb", "SID-linux-x86_64.tar.gz", "SHA256SUMS"])

    @unittest.skipUnless(shutil.which("gpg"), "gpg is not installed")
    def test_a_real_signature_from_a_key_in_the_environment(self):
        gpg = shutil.which("gpg")
        home = tempfile.mkdtemp(prefix="sidtest", dir="/tmp")
        os.chmod(home, 0o700)
        try:
            for passphrase in ("", "correct horse"):
                generate = subprocess.run(
                    [gpg, "--homedir", home, "--batch", "--pinentry-mode", "loopback", "--passphrase", passphrase,
                     "--quick-generate-key", f"Sid Test {len(passphrase)} <test@example.invalid>", "ed25519", "sign", "1d"],
                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
                self.assertEqual(generate.returncode, 0, generate.stdout)
            listing = subprocess.run([gpg, "--homedir", home, "--list-secret-keys", "--with-colons"], stdout=subprocess.PIPE, universal_newlines=True).stdout
            fingerprints = [line.split(":")[9] for line in listing.splitlines() if line.startswith("fpr:")]
            self.assertEqual(len(fingerprints), 2)
            for fingerprint, passphrase in zip(fingerprints, ("", "correct horse")):
                exported = subprocess.run(
                    [gpg, "--homedir", home, "--batch", "--pinentry-mode", "loopback", "--passphrase", passphrase, "--armor",
                     "--export-secret-keys", fingerprint], stdout=subprocess.PIPE, universal_newlines=True).stdout
                self.assertIn("BEGIN PGP PRIVATE KEY BLOCK", exported)
                with tempfile.TemporaryDirectory() as folder:
                    target = Path(folder) / "SID-linux-x86_64.deb"
                    target.write_text("package bytes")
                    env = {"SID_GPG_PRIVATE_KEY": base64.b64encode(exported.encode()).decode()}
                    if passphrase:
                        env["SID_GPG_PASSPHRASE"] = passphrase
                    with redirect_stdout(io.StringIO()):
                        self.assertTrue(sign.sign_gpg([target], env))
                    signature = Path(str(target) + ".asc")
                    self.assertTrue(signature.read_text().startswith("-----BEGIN PGP SIGNATURE-----"))
                    checked = subprocess.run([gpg, "--homedir", home, "--batch", "--verify", str(signature), str(target)],
                                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
                    self.assertEqual(checked.returncode, 0, checked.stdout)
                    public = Path(folder) / "public.asc"
                    sign.export_public_key(public, env)
                    self.assertIn("BEGIN PGP PUBLIC KEY BLOCK", public.read_text())
        finally:
            subprocess.run([shutil.which("gpgconf") or "gpgconf", "--homedir", home, "--kill", "gpg-agent"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            shutil.rmtree(home, ignore_errors=True)


class StatusTests(unittest.TestCase):
    def test_status_names_what_is_set_and_never_shows_a_secret(self):
        env = {"SID_GPG_PRIVATE_KEY": SECRET, "SID_GPG_PASSPHRASE": SECRET, "SID_WINDOWS_CERT_PFX_BASE64": SECRET,
               "SID_WINDOWS_CERT_PASSWORD": SECRET, "AZURE_CLIENT_SECRET": SECRET, "SID_UPDATE_SIGNING_KEY": SECRET,
               "SID_SIGN_IDENTITY": "Developer ID Application: Test (ABCDE12345)"}
        text = "\n".join(sign.status_lines(env))
        self.assertNotIn(SECRET, text)
        self.assertIn("pfx", text)
        self.assertIn("private key: set", text)
        self.assertIn("SID_SIGN_IDENTITY: set", text)
        empty = "\n".join(sign.status_lines({}))
        self.assertIn("not set up", empty)

    def test_the_module_loads_the_way_the_installer_scripts_load_it(self):
        for name in ("sign_authenticode", "sign_gpg"):
            self.assertTrue(callable(getattr(sign, name)))

    def test_the_command_line_status_runs(self):
        result = subprocess.run([sys.executable, str(Path(sign.__file__)), "status"], stdout=subprocess.PIPE, universal_newlines=True,
                                env={"PATH": os.environ.get("PATH", "")})
        self.assertEqual(result.returncode, 0)
        self.assertIn("Windows (Authenticode)", result.stdout)


if __name__ == "__main__":
    unittest.main()

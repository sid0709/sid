# Releasing from the maintainer's Mac

The macOS release is built, signed and notarized **on the maintainer's own Mac** by `packaging/release.py`, run by hand, and goes up on Sid's own site, <https://helpmesid.com/downloads/> (docs/release.md). **No GitHub workflow starts a release any more.** `release.yml` (a `v*` tag on a self-hosted runner) was removed on 2026-12-20 together with the hosted build and package jobs: the signed app is served from the site, and GitHub only checks that the code compiles (`.github/workflows/ci.yml`). A `v*` tag push now starts nothing. The old workflow is in the history (`git log --diff-filter=D -- .github/workflows/release.yml`).

The self-hosted runner that is still registered for this repository (label `sid-release`) serves `testflight.yml` (the iPhone app) and, when started by hand, `cef-build.yml`; no workflow uses it for a Mac release any more. Its keys, `.env` and setup below are what `release.py` reads on this Mac as well.

```
python3 packaging/release.py all --yes      (in a terminal on the Mac, by hand)
  ├─ check    versions agree (Cargo.toml, Android, iOS); Developer ID, notary profile, update key, patched CEF are there
  ├─ build    packaging/build.py with the patched engine, Developer ID signing, Apple notarization, stapling, .dmg and .zip,
  │           SHA256SUMS, then SHA256SUMS.sig (Ed25519, the update key)
  ├─ verify   digests, signature, codesign, Gatekeeper ("Notarized Developer ID"), the stapled tickets, the version, sid_engine symbols
  └─ publish  gh release create to sid0709/sid-releases (for a Sid older than 1.153.0, which looks there), then looks at it as the app will

sid-server/deploy/vps/upload-release.sh target/dist/<version> <version>      (docs/release.md, step 6: the site; latest.json goes up last)
  ├─ the app: Settings > About > Check → helpmesid.com/downloads/latest.json → signature check → install (the old copy is kept)
  └─ the website: its Download button serves the .dmg from /downloads/
```

## Why the Mac and not GitHub's runners

- The Developer ID certificate, the notarization profile (`xcrun notarytool store-credentials`) and the update signing key stay in this Mac's keychain and `~/keys`. Nothing of Apple's and no update key is stored in GitHub.
- The patched CEF (codecs and Sid's engine patches, `~/sid-shell-cef/158.0.7-codecs`) is here. A hosted runner would build with CEF's own build: no H.264/AAC, no extension badges.
- A private repository's macOS minutes on GitHub-hosted runners are the most expensive kind.

The price: the Mac has to be on and logged in when a release starts (signing needs the unlocked login keychain).

## One-time setup

1. **Keys and credentials on the Mac** (docs/release.md): the Developer ID Application certificate with its private key in the login keychain, `xcrun notarytool store-credentials sid-notary …`, and the update key `~/keys/sid-update-signing-key.pem` (`python3 packaging/sign_release.py keygen --out …`, mode 600, backed up outside the Mac). `gh auth status` must show an account that may write to `sid0709/sid-releases`.
2. **Register the runner**: GitHub > this repository > Settings > Actions > Runners > New self-hosted runner > macOS, ARM64. Follow its download and `config.sh` commands, adding `--labels sid-release` (`testflight.yml` asks for `self-hosted, macOS, ARM64, sid-release`), then `./svc.sh install && ./svc.sh start`. Run `config.sh` in a terminal where `cargo`, `python3`, `gh` and `openssl` are found: the runner remembers that terminal's PATH (in its `.path` file), and a tool that a job cannot find is fixed by adding its folder there. On macOS this installs a LaunchAgent: it runs as you, after you log in, which is what lets `codesign` use the keychain. The first signing asks whether `codesign` may use the key: choose Always Allow.
3. **Tell the runner where things are** in `<runner folder>/.env` (the runner passes these to every job; it is not in any repository; for a release run by hand, set the same variables in that terminal):

   ```sh
   SID_SIGN_IDENTITY=Developer ID Application: Name (TEAMID)
   SID_NOTARY_PROFILE=sid-notary
   SID_CEF_DIST=/Users/you/sid-shell-cef/158.0.7-codecs
   SID_UPDATE_SIGNING_KEY_FILE=/Users/you/keys/sid-update-signing-key.pem
   SID_SERVER_URL=https://helpmesid.com
   SID_SIGNIN_GOOGLE_CLIENT_ID=….apps.googleusercontent.com
   SID_SIGNIN_GOOGLE_CLIENT_SECRET=…
   SID_SIGNIN_MICROSOFT_CLIENT_ID=…
   SID_RELEASES_TOKEN=github_pat_…
   ```

   For the iPhone's TestFlight uploads (`testflight.yml`) add `ASC_KEY_PATH`, `ASC_KEY_ID` and `ASC_ISSUER_ID`: a
   **Sid-only** App Store Connect API key (App Store Connect > Users and Access > Integrations > Team Keys, made by the
   team's Account Holder or an Admin; role Admin, or App Manager with access to certificates, identifiers and
   profiles, so that the archive may make its signing profiles). Keep the `.p8` outside every repository, mode 600,
   and never use the key another app shares. Without the three the TestFlight job fails before it builds.
   `SID_SERVER_URL` is optional (the account server Settings > Account offers by default). `SID_SIGNIN_GOOGLE_CLIENT_ID` and `SID_SIGNIN_GOOGLE_CLIENT_SECRET` are optional and go together: the Google "Desktop app" client that Settings > Sid Account signs in with (Continue with Google), built into the app so that a Sid opened from Finder can sign in (docs/google-client.md says how to make it); without them the build signs in with a password only. An old `SID_GOOGLE_CLIENT_ID` and `SID_GOOGLE_CLIENT_SECRET` (the Gmail and Calendar client, gone since 2026-12-17) are not handed to the build and may be deleted. `SID_SIGNIN_MICROSOFT_CLIENT_ID` is optional: the application id of Sid's Microsoft Entra app registration (Continue with Microsoft, docs/microsoft-client.md), a public value with no secret. `SID_RELEASES_TOKEN` is optional too and worth having: a fine-grained personal access token that you make for **only** the repository `sid0709/sid-releases` with *Contents: Read and write*. Without it `release.py` publishes with whatever account `gh auth status` shows on this Mac, which can usually write to all your repositories. Restart the service after editing (`./svc.sh stop && ./svc.sh start`). If a job says `Set SID_SIGN_IDENTITY…`, the runner did not pick the file up: the first dry run (below) is what proves this setup.
4. **Nothing to gate**: there is no release job any more, so no `release` environment is needed (the `testflight` environment is the iPhone job's).
5. **Check it** before the first release: `python3 packaging/release.py check` in the repository with the same variables (`--allow-dirty` while you have uncommitted work).

## Cutting a release

1. Bump the version as `AGENTS.md` says (`Cargo.toml` and `cargo update --workspace --offline`, Android, iOS), run `python3 packaging/third_party.py` so `THIRD_PARTY.md` follows `Cargo.lock`, and commit. `check` refuses notices that are older than the lock: the archive would carry text the tag does not hold.
2. Optional dry run: `python3 packaging/release.py build`, then `verify`. It builds, signs, notarizes and verifies, and leaves the files in `target/dist/<version>/`; nothing is published.
3. Publish, in a terminal on this Mac: `python3 packaging/release.py all --yes` (check, build, verify and publish to sid-releases; `all` alone is a dry run that stops before publishing). A release that already exists is never replaced; bump the version instead. Then put it on the site with `sid-server/deploy/vps/upload-release.sh target/dist/<version> <version>` (docs/release.md, step 6). Until `latest.json` names the version, no running Sid knows of it.

`release.py publish` writes the notes from the commit subjects since the previous `v*` tag (`--notes FILE` for your own text) and the install text, which says the app is notarized.

## Security rules for this runner

- Only this repository uses it (it has been public since 2026-12-14), and the one workflow that runs on it, `testflight.yml`, starts on pushes to `main` and manual starts only, never on pull requests or forks.
- Everything that can sign lives in your account on this Mac: treat write access to this repository as access to the signing keys. The releases token (above) limits what a leaked runner can publish, not what it can sign.
- Pin actions by commit (as `testflight.yml` does) and review changes to `.github/workflows/` and `packaging/` like changes to a signing key.
- A leaked update key: make a new one and ship a build that carries its public key (apps with the old key cannot update to it; people download it). A leaked Developer ID: revoke it at developer.apple.com.

## When it stops

| Message | Meaning |
|---|---|
| `Not ready: …` | A version file disagrees with the tag, `THIRD_PARTY.md` is older than `Cargo.lock`, an identity, profile or key is missing, or tracked files differ from the commit. It says which. |
| `Gatekeeper does not accept the notarized app` | Apple rejected the notarization; the build prints Apple's log (usually a binary that is not signed with the hardened runtime and a timestamp). |
| `FAIL … the engine is Sid's patched CEF` | The bundle was built with CEF's own build: `SID_CEF_DIST` is wrong. |
| `… IS PUBLISHED, BUT: …` | The release went up and the check of what GitHub serves failed. The message has the command that takes it back. |

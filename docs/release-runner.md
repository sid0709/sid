# Releasing from the maintainer's Mac

The macOS release is built, signed and notarized **on the maintainer's own Mac** by `packaging/release.py`, run by hand, and goes up on Sid's own site, <https://helpmesid.com/downloads/> (docs/release.md). **No GitHub workflow starts a release any more.** `release.yml` (a `v*` tag on a self-hosted runner) was removed on 2026-12-20 together with the hosted build and package jobs: the signed app is served from the site, and GitHub only checks that the code compiles (`.github/workflows/ci.yml`). A `v*` tag push now starts nothing. The old workflow is in the history (`git log --diff-filter=D -- .github/workflows/release.yml`).

The self-hosted runner that is still registered for this repository (label `sid-release`) serves `testflight.yml` (the iPhone app) and, when started by hand, `cef-build.yml`; no workflow uses it for a Mac release any more. Its keys, `.env` and setup below are what `release.py` reads on this Mac as well.

```
packaging/release-mac.sh      (in a terminal on the Mac, by hand: docs/release.md, "Cutting a release")
  ├─ 1 checks     sid, sid-harness, sid-server on main and clean; versions agree; published harness; changelog.json;
  │               Developer ID, notary profile, update key, patched CEF (release.py check); the VPS login
  ├─ 2 tag        vX.Y.Z on sid's HEAD (never moved or made twice)
  ├─ 3 build      a worktree of the tag with its own target: release.py build (patched engine, Developer ID signing,
  │               notarization, stapling, .dmg and .zip, SHA256SUMS + SHA256SUMS.sig), release.py verify
  ├─ 4 changelog  packaging/changelog.py publish: the entries with their release tags' dates
  ├─ 5 publish    sid-server/deploy/release/publish-mac.sh: commit web/content/changelog.json, tag mac-vX.Y.Z,
  │               upload to helpmesid.com/downloads/ (latest.json last), push main → deploy-site.yml updates the site
  └─ 6 push       the sid tag
      ├─ the app: Settings > About > Check → helpmesid.com/downloads/latest.json → signature check → install (the old copy is kept)
      └─ the website: its Download button serves the .dmg from /downloads/, /changelog/ shows the changelog
```

## Why the Mac and not GitHub's runners

- The Developer ID certificate, the notarization profile (`xcrun notarytool store-credentials`) and the update signing key stay in this Mac's keychain and `~/keys`. Nothing of Apple's and no update key is stored in GitHub.
- The patched CEF (codecs and Sid's engine patches, `~/sid-shell-cef/158.0.7-codecs`) is here. A hosted runner would build with CEF's own build: no H.264/AAC, no extension badges.
- A private repository's macOS minutes on GitHub-hosted runners are the most expensive kind.

The price: the Mac has to be on and logged in when a release starts (signing needs the unlocked login keychain).

## One-time setup

1. **Keys and credentials on the Mac** (docs/release.md): the Developer ID Application certificate with its private key in the login keychain, `xcrun notarytool store-credentials sid-notary …`, and the update key `~/keys/sid-update-signing-key.pem` (`python3 packaging/sign_release.py keygen --out …`, mode 600, backed up outside the Mac). `git push` must work from this Mac for `sid` and `sid-server` (tags and sid-server's `main`), and `~/.ssh/id_ed25519` must log in to the VPS as its administrator, with `VPS_IP` in `sid-server/.env` (`sid-server/docs/deploy-vps.md`).
2. **Register the runner**: GitHub > this repository > Settings > Actions > Runners > New self-hosted runner > macOS, ARM64. Follow its download and `config.sh` commands, adding `--labels sid-release` (`testflight.yml` asks for `self-hosted, macOS, ARM64, sid-release`), then `./svc.sh install && ./svc.sh start`. Run `config.sh` in a terminal where `cargo`, `python3`, `gh` and `openssl` are found: the runner remembers that terminal's PATH (in its `.path` file), and a tool that a job cannot find is fixed by adding its folder there. On macOS this installs a LaunchAgent: it runs as you, after you log in, which is what lets `codesign` use the keychain. The first signing asks whether `codesign` may use the key: choose Always Allow.
3. **Tell the runner where things are** in `<runner folder>/.env` (the runner passes these to every job, and `release.py` reads from it each `SID_*` name your terminal leaves out, so `release-mac.sh` needs nothing else; it is not in any repository):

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
   `SID_SERVER_URL` is optional (the account server Settings > Account offers by default). `SID_SIGNIN_GOOGLE_CLIENT_ID` and `SID_SIGNIN_GOOGLE_CLIENT_SECRET` are optional and go together: the Google "Desktop app" client that Settings > Sid Account signs in with (Continue with Google), built into the app so that a Sid opened from Finder can sign in (docs/google-client.md says how to make it); without them the build signs in with a password only. An old `SID_GOOGLE_CLIENT_ID` and `SID_GOOGLE_CLIENT_SECRET` (the Gmail and Calendar client, gone since 2026-12-17) are not handed to the build and may be deleted. `SID_SIGNIN_MICROSOFT_CLIENT_ID` is optional: the application id of Sid's Microsoft Entra app registration (Continue with Microsoft, docs/microsoft-client.md), a public value with no secret. `SID_RELEASES_TOKEN` is used only by `release.py publish` (a GitHub release on `sid0709/sid-releases`), which a release no longer runs. Restart the service after editing (`./svc.sh stop && ./svc.sh start`). If a job says `Set SID_SIGN_IDENTITY…`, the runner did not pick the file up: `packaging/release-mac.sh --check` (step 5) is what proves this setup.
4. **Nothing to gate**: there is no release job any more, so no `release` environment is needed (the `testflight` environment is the iPhone job's).
5. **Check it** before the first release: `packaging/release-mac.sh --check` with the three checkouts on `main`. It changes nothing; `python3 packaging/release.py check --allow-dirty` checks the signing setup alone while you have uncommitted work.

## Cutting a release

`packaging/release-mac.sh`: [release.md](release.md), "Cutting a release", has the steps and what each run leaves where. `packaging/release-mac.sh --check` first runs every check without changing anything.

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
| `release-mac: … is on …, not main` and the like | A checkout is not on `main`, has changed or new files, or is not level with `origin/main`. It names which. |
| `release-mac: vX.Y.Z already marks …` | That version was tagged on another commit: raise the version and write its changelog entry. |
| `changelog.json is not ready` | The top entry is not the version in `Cargo.toml`, an entry below it was never released, or an entry breaks the rules of docs/changelog.md. Each problem names its place. |

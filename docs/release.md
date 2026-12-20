# Releasing Sid

A release is the platform archives, `SHA256SUMS` and `SHA256SUMS.sig`, published on Sid's own site: `https://helpmesid.com/downloads/` (uploaded with `sid-server/deploy/vps/upload-release.sh`, which writes `latest.json` last). The in-app updater reads `latest.json` there and installs a newer release only when the signature checks out against the release key built into the app. The same files are also a GitHub release (tag `vX.Y.Z`, not a draft or prerelease) in `sid0709/sid-releases`, for people who download from there.

**What the app reads is `https://helpmesid.com/downloads/`, not GitHub (Sid 1.153.0 and later).** The addresses are in `crates/desktop/src/update.rs` (`LATEST_RELEASE`, `DOWNLOAD_PREFIX`, `RELEASES_PAGE`); a Sid built before 1.153.0 looks at the public repository <https://github.com/sid0709/sid-releases> (this one is private, and a private repository's releases answer 404 to an app that does not sign in) and never finds a release published only on the site, so a person on such a build installs 1.153.0 by hand once. The GitHub releases below are still made for them and for people who download from there. Every `gh release` command below needs `--repo sid0709/sid-releases`, and the `v` tag is created there, on that repository's `main`, not on a commit of this one (the version in `Cargo.toml` is what ties a release to its source). No GitHub workflow builds or publishes a release: `ci.yml` only checks that the code compiles, and its trial-archive `package` job and `release.yml` were removed on 2026-12-20. The macOS release is built, signed, notarized and published from the maintainer's Mac by `packaging/release.py`, run by hand: see [release-runner.md](release-runner.md). The steps below are the same work done one step at a time.

Everything below works today with no Apple Developer ID and no Windows certificate: macOS builds are signed ad hoc, archives are unsigned, and the update signature (Ed25519) is the only trust the updater needs. Each certificate or key that the owner gets later is switched on with an environment variable, and nothing in the code changes (see "The day you have a Developer ID").

## What the app checks

1. It downloads `SHA256SUMS` and `SHA256SUMS.sig` from the release.
2. `SHA256SUMS.sig` must be the Ed25519 signature of the exact bytes of `SHA256SUMS`: 64 raw bytes (RFC 8032, plain Ed25519; not base64, not text). The public key is built into the app as `SID_UPDATE_PUBLIC_KEY`, the base64 of its 32 raw bytes (44 characters). Any edit to `SHA256SUMS`, a trailing newline included, means signing it again.
3. Only then is the archive downloaded and compared with its line in `SHA256SUMS`, and the unpacked app compared with the release's version.

A release with no signature, a damaged one or one from another key is refused, and Settings > About says why. A build made without `SID_UPDATE_PUBLIC_KEY` (every development build) checks no signature, and About says so.

## One-time setup

You need OpenSSL 3 for `packaging/sign_release.py` (macOS's own `/usr/bin/openssl` is LibreSSL and cannot sign: `brew install openssl@3`; the script finds the Homebrew copy, or take `OPENSSL=<path>`).

```sh
python3 packaging/sign_release.py keygen --out ~/keys/sid-update-signing-key.pem   # outside this repository
```

`release.py` reads the key from `SID_UPDATE_SIGNING_KEY_FILE` (default `~/keys/sid-update-signing-key.pem`) and builds the app with its public half as `SID_UPDATE_PUBLIC_KEY` (the 44 characters `keygen` printed). Nothing is stored in GitHub: no repository secret or variable is needed.

Back the PEM up somewhere safe and never commit it. Whoever holds it can publish updates that every Sid carrying the public key will install.

## Cutting a release

1. Set the version in the workspace `Cargo.toml` (and the Android and iOS files, as `AGENTS.md` says) and commit. No tag is needed here: a `v*` tag push starts no workflow any more.
2. Build it on the Mac, which has the Developer ID, the notary profile, the update key and the patched CEF: `python3 packaging/release.py build` ([release-runner.md](release-runner.md)). It builds with the update key's public half as `SID_UPDATE_PUBLIC_KEY` and signs the `SHA256SUMS` it wrote, and leaves the archives, `SHA256SUMS` and `SHA256SUMS.sig` in `target/dist/<version>/`. On the way it:
   - makes `THIRD_PARTY.md` again if `Cargo.lock` has moved on, and puts it, `LICENSE` and CEF's notices into every archive (`packaging/notices.py`);
   - builds against the codec-enabled CEF when `SID_CEF_DIST` names one (`docs/cef-codecs.md`); without it the release uses CEF's own build and **cannot play H.264 or AAC**;
   - on macOS signs and notarizes when the signing settings exist (below), and otherwise signs ad hoc;
   - on Linux adds a GPG signature (`FILE.asc`) to the archives and `SHA256SUMS` when `SID_GPG_PRIVATE_KEY` exists.
3. Publish one release holding the archives, one `SHA256SUMS` and its `SHA256SUMS.sig`:
   - macOS only (the platform that is built end to end): upload that artifact's files as they are (`SID-macos-arm64.dmg`, `SID-macos-arm64.zip`, `SHA256SUMS`, `SHA256SUMS.sig`). The `.zip` is what the in-app updater downloads; the `.dmg` is what a person installs from.
   - Several platforms: put the archives in one folder, join their checksum files and sign the joined one:
     ```sh
     cat SID-*/SHA256SUMS | sort -k2 > release/SHA256SUMS
     SID_UPDATE_SIGNING_KEY="$(cat ~/keys/sid-update-signing-key.pem)" python3 packaging/sign_release.py sign release
     ```
     If the Linux files are GPG-signed, sign the joined `SHA256SUMS` again: `SID_GPG_PRIVATE_KEY=… python3 packaging/sign.py gpg release/SHA256SUMS` (the old `.asc` was made for a different list).
4. Before publishing, check it the way the app does: `python3 packaging/sign_release.py verify release --public-key <44 characters>`.
5. `gh release create vX.Y.Z --repo sid0709/sid-releases --title "Sid X.Y.Z" --notes-file notes.md release/*` with notes made from the template below. Then check what the app will see: `gh api repos/sid0709/sid-releases/releases/latest --jq '.tag_name, (.assets[].name)'` must list the tag and every file of step 3 (the app also needs the archive for its own platform, `SID-macos-arm64.zip` for a Mac).
6. Publish it where running copies look: `sid-server/deploy/vps/upload-release.sh target/dist/X.Y.Z X.Y.Z` (zip, dmg, checksums and signature first, then `latest.json`; see `sid-server/docs/deploy-vps.md`). Until `latest.json` names the version, no running Sid knows of it.

To build and sign by hand, set `SID_UPDATE_PUBLIC_KEY` in the environment of `python3 packaging/build.py`, then run `sign target/dist/<version>`. If the key given to `sign` differs from `SID_UPDATE_PUBLIC_KEY` it stops, because apps built with the one would refuse what the other signed.

## What is signed with what

| Platform | File | Signed with | Set by | Without it |
|---|---|---|---|---|
| macOS | `SID.app`, its zip and the `.dmg` | Developer ID Application certificate, hardened runtime, Apple notarization, stapled ticket (`packaging/macos/signing.py`) | `SID_SIGN_IDENTITY` (+ `SID_SIGN_KEYCHAIN`), `SID_NOTARY_PROFILE` or `SID_NOTARY_KEY_PATH`/`_KEY_ID`/`_ISSUER` or `SID_NOTARY_APPLE_ID`/`_PASSWORD`/`_TEAM_ID`. In CI: the `APPLE_*` secrets below | Signed ad hoc (`codesign -s -`). Works on this Mac; other Macs need the unsigned install path |
| Windows | `SID.exe`, `SID.dll`, the `.msi` | Authenticode through `signtool`, with a time stamp (`packaging/sign.py`, called by `packaging/windows/*`) | A certificate: `SID_WINDOWS_CERT_PFX_BASE64` + `SID_WINDOWS_CERT_PASSWORD`, or `SID_WINDOWS_CERT_SHA1` (a store); or Azure Trusted Signing: `SID_TRUSTED_SIGNING_ENDPOINT`/`_ACCOUNT`/`_PROFILE`/`_DLIB` and `AZURE_TENANT_ID`/`AZURE_CLIENT_ID`/`AZURE_CLIENT_SECRET` | Unsigned: SmartScreen warns on first run |
| Linux | `.tar.gz`, `.deb`, `.rpm`, AppImage, `SHA256SUMS` | A detached armored GPG signature, `FILE.asc` (`packaging/sign.py`) | `SID_GPG_PRIVATE_KEY` (armored or base64), `SID_GPG_PASSPHRASE`, `SID_GPG_KEY_ID` | No `.asc` files |
| All | `SHA256SUMS` | Ed25519, `SHA256SUMS.sig`: the one the app checks (`packaging/sign_release.py`) | `SID_UPDATE_SIGNING_KEY` | The app refuses the update (when it was built with the public key) |

`python3 packaging/sign.py status` lists what is set up on a machine (names only; a secret is never printed). A signing step that is set up and fails stops the build; one that is not set up is skipped with a line saying so.

## The disk image's window

`packaging/macos/dmg.py` lays out the window people see when they open the `.dmg`: a picture behind the icons (Sid's
cream ground, "Install Sid", a dotted arrow from Sid to Applications, and a line saying to open Sid from Applications),
Sid's icon as the volume's icon, and no toolbar, sidebar or status bar. It writes the window's `.DS_Store` itself
(`packaging/macos/ds_store.py`, with the picture's alias from `packaging/macos/finder_alias.py`), so building the image
never asks Finder for anything. Where each icon stands, the window's size and the icon and label sizes are in
`packaging/macos/dmg/layout.json`. The picture is `packaging/macos/dmg/background.png` and `background@2x.png`, drawn by
`swift packaging/macos/dmg/background.swift` (Figtree, the light theme's colours); after changing the design or the
layout, run it and commit both pictures. Finder draws the icons' names in black over a picture in either appearance, so
the picture stays light. `SID_TEST_DMG=1 python3 -m unittest discover -s packaging/tests -p test_macos_dmg.py` also makes a
real image from a tiny app and checks what is in it.

## The unsigned release (what to do until there is a Developer ID)

The `.dmg` carries no text file (its window only shows how to install: drag Sid onto Applications), so the release notes must tell people how to open an app Apple has not checked. macOS refuses the first open ("Apple could not verify…" or "is damaged"); after one deliberate action it opens like any app, and the in-app updater keeps working because an update is verified by the Ed25519 signature, not by Gatekeeper:

- macOS 15 and later: open Sid, let it be blocked, then System Settings > Privacy & Security > Security > **Open Anyway** next to Sid, and confirm.
- macOS 14 and earlier: Control-click (right-click) Sid in Applications > **Open** > Open.
- Any macOS, in Terminal: `xattr -dr com.apple.quarantine /Applications/SID.app`.

People should check the download first: `shasum -a 256 SID-macos-arm64.dmg` against `SHA256SUMS`, and the GPG signature of the Linux files.

### Release notes template

```markdown
## Sid X.Y.Z

What changed: …

### Install

**macOS (Apple silicon, macOS 13 or later)** — download `SID-macos-arm64.dmg`, open it and drag Sid to Applications.
This build is not signed with an Apple Developer ID yet, so macOS blocks the first open. Once:
open Sid, then System Settings > Privacy & Security > Open Anyway (macOS 15+), or Control-click Sid > Open (macOS 14
and earlier), or run `xattr -dr com.apple.quarantine /Applications/SID.app`. Sid updates itself afterwards
(Settings > About).

**Windows (64-bit)** — `SID-windows-x86_64.msi` (per user, no administrator) or the zip. SmartScreen may ask: More info > Run anyway.

**Linux (64-bit)** — `.deb`, `.rpm`, AppImage or `SID-linux-x86_64.tar.gz`.

### Check your download

`shasum -a 256 <file>` must match the line in `SHA256SUMS`. Linux files also have `FILE.asc` (GPG; the public key is
`sid-release-gpg-public.asc` in the release): `gpg --verify FILE.asc FILE`.

### Media

H.264 video and AAC audio play (Settings > About > Media codecs). Protected video that needs Widevine does not.

Notices for everything Sid is built on are in `THIRD_PARTY.md` and inside the app.
```

## Getting an Apple Developer ID

The Apple Developer Program costs 99 USD a year (an organization also needs a D-U-N-S number, which is free but slow). Once it is set up, the same steps apply to every release and nothing in the repository changes.

1. **Enroll** at <https://developer.apple.com/programs/enroll/> with an Apple ID that has two-factor authentication on. Approval takes hours to a few days. Whoever enrolls is the Account Holder, the only person who can create a Developer ID certificate.
2. **Create the certificate.** Easiest: Xcode > Settings > Accounts > the team > Manage Certificates > **+** > *Developer ID Application*. By hand: <https://developer.apple.com/account/resources/certificates/add> > Developer ID Application, with a certificate signing request made in Keychain Access (Certificate Assistant > Request a Certificate from a Certificate Authority > Saved to disk). Double-click the downloaded `.cer` to put it in the login keychain next to its private key.
3. **See the identity** it makes: `security find-identity -v -p codesigning` prints `Developer ID Application: Your Name (TEAMID)`. The ten characters in brackets are the Team ID (also under Membership details at developer.apple.com/account).
4. **Export it for CI.** Keychain Access > My Certificates > select the certificate **with its private key** > File > Export Items… > `.p12`, with a password only you know. Then:
   ```sh
   base64 -i DeveloperID.p12 | gh secret set APPLE_CERT_P12_BASE64
   gh secret set APPLE_CERT_PASSWORD        # asks for the password
   gh secret set APPLE_TEAM_ID --body ABCDE12345
   ```
   Delete the `.p12` afterwards or keep it in a password manager; never commit it.
5. **Make notarization credentials**, one of:
   - *An App Store Connect API key* (best for CI): <https://appstoreconnect.apple.com/access/integrations/api> > Team Keys > **+**, access *Developer*; download `AuthKey_XXXXXXXXXX.p8` (it can be downloaded once), and note the Key ID and the Issuer ID shown above the table.
     ```sh
     gh secret set APPLE_API_KEY_ID --body XXXXXXXXXX
     gh secret set APPLE_API_ISSUER --body 00000000-0000-0000-0000-000000000000
     base64 -i AuthKey_XXXXXXXXXX.p8 | gh secret set APPLE_API_KEY_P8_BASE64
     ```
   - *An Apple ID and an app-specific password*: appleid.apple.com > Sign-In and Security > App-Specific Passwords. `gh secret set APPLE_ID`, `gh secret set APPLE_APP_SPECIFIC_PASSWORD` (and `APPLE_TEAM_ID` from step 4).
6. **By hand on a Mac** (no CI): store the credentials once, then build:
   ```sh
   xcrun notarytool store-credentials sid-notary --key AuthKey_XXXXXXXXXX.p8 --key-id XXXXXXXXXX --issuer <issuer id>
   SID_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" SID_NOTARY_PROFILE=sid-notary python3 packaging/build.py
   ```
7. **Check what came out**: `codesign -dvv target/SID.app` shows the Authority chain and `flags=…(runtime)`; `spctl --assess --type execute -vv target/SID.app` says `accepted source=Notarized Developer ID`; `xcrun stapler validate target/dist/*/SID-macos-arm64.dmg`. `packaging/build.py` runs the same checks and stops when they fail; when Apple rejects a submission it prints Apple's log (usually a binary that is not signed with the hardened runtime and a timestamp).

### The day you have a Developer ID

Sid's own releases do not use these secrets: they are built on the maintainer's Mac, where the certificate and the notary profile (step 6) already are, with the patched CEF ([release-runner.md](release-runner.md)). Steps 4 and 5 are for a pipeline on GitHub-hosted runners, which builds with CEF's own engine unless `SID_CEF_DIST` points at one it can reach: set the five or six secrets and run a job that does what the `package` job of `ci.yml` did (removed on 2026-12-20; `git log -p -- .github/workflows/ci.yml` has it). It imported the certificate into a temporary keychain (`packaging/macos/ci_keychain.py`), signed inside out, notarized the app, stapled it, made the disk image, signed, notarized and stapled that too, and deleted the keychain. The code, the entitlements and the workflow are the same as for the ad-hoc build. The Homebrew cask can then go to the official tap.

### Homebrew cask

For a tap of your own (`brew tap <owner>/sid`, file `Casks/sid.rb`); the official tap expects a notarized app.

```ruby
cask "sid" do
  arch arm: "arm64"

  version "X.Y.Z"
  sha256 arm: "<sha256 of SID-macos-arm64.dmg from SHA256SUMS>"

  url "https://github.com/<owner>/sid-releases/releases/download/v#{version}/SID-macos-#{arch}.dmg"
  name "Sid"
  desc "Web browser with an agent"
  homepage "https://github.com/<owner>/sid-releases"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on macos: ">= :ventura"
  depends_on arch: :arm64

  app "SID.app"
  # `sid` on the PATH for scripts, tests and agents (docs/cli.md): the app's own executable.
  binary "#{appdir}/SID.app/Contents/MacOS/SID", target: "sid"

  zap trash: [
    "~/Library/Application Support/SID",
    "~/Library/Caches/org.sid.browser",
    "~/Library/Preferences/org.sid.browser.plist",
    "~/Library/Saved Application State/org.sid.browser.savedState",
  ]
end
```

Until the app is notarized, `brew install --cask sid` leaves it quarantined like any download, so people need the `xattr` line (or Open Anyway) once. The `binary` line is what puts `sid` on the PATH, so `brew install --cask sid` is enough for [the command-line guide](cli.md); it links the app's executable, so the command is always the version of the app (an update of the app updates it). Check after a release: `brew install --cask <tap>/sid && sid --version`.

## Windows and Linux signing

`packaging/sign.py` is called by the installer scripts of `packaging/windows/` and `packaging/linux/`; it never holds a key. `sign_authenticode(paths)` runs `signtool sign /fd SHA256 /tr <timestamp> /td SHA256` with a certificate from a secret (the `.pfx` as base64, written to a private temporary file and deleted), from a store (`/sha1`), or through Azure Trusted Signing (`/dlib Azure.CodeSigning.Dlib.dll /dmdf metadata.json`, authenticated by an Azure service principal), retries a failing time stamp server twice, and then checks `signtool verify /pa` (set `SID_SIGN_SKIP_VERIFY=1` for a test certificate). `sign_gpg(paths)` imports the key into a throw-away keyring, writes `FILE.asc` and checks it. Both return `False` when nothing is set up and raise when something is set up and fails. `python3 packaging/sign.py gpg-dist <folder>` signs the Linux files of a release folder and `gpg-public --out FILE` exports the public key to publish next to them.

## Keys

- **Rotating**: build a release that carries the new public key and sign it with the old key; once people have it, sign with the new key. A Sid that carries the old key refuses anything signed by the new one.
- **Lost or leaked key**: make a new pair and ship a build with it. Sids that carry the old key cannot update themselves to it (the update is refused); people download it from the releases page.
- The Developer ID certificate and the notarization key live in Apple's account and the owner's password manager; a leaked `.p12` is revoked at developer.apple.com (Certificates), which stops new notarizations with it.

## Background checks and going back

- Settings > About > **Update Sid automatically** (on by default, as in Chrome; stored as `updates_off`, so a profile saved before reads as on) looks for a newer release every five hours, through the profile's proxy when it has one, and not at all while that proxy is not connected. When one exists it downloads and checks it in the background (`update/stage.rs`: the signed checksums, the archive's checksum, the unpacked copy's identity and code signature) into `updates/<version>/app`, and when Sid quits a helper swaps it in and does not start Sid again; the next launch is the new version. Only a build made with the release key does this (a development build only looks, so it never replaces itself), and only when the install folder is writable. **Check** in About still does it by hand, after asking, and then restarts Sid. The last answer is kept in `updates/last-check.json` in the data folder; the helper's log is `updates/update.log`.
- **Check** and the install download go out the way the window's pages do, through the profile's proxy when it has one (and not at all while that proxy is down; About says to download the release by hand then). A server may answer a file with a redirect, so these requests follow up to five (`update.rs`: `get`, `REDIRECTS`).
- An update keeps the copy it replaced next to the new one (`SID.app.previous`, or `<install folder>.previous`) on macOS, Linux **and Windows** (the PowerShell helper moves it aside the same way): one copy, replaced by the next update. About then offers **Go back to the previous version**, which restarts into it and deletes the newer copy. Delete the `.previous` folder to get the space back. If the new version cannot even start, quit it, move the new `SID.app` away and rename `SID.app.previous` to `SID.app` by hand.

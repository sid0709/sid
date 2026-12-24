# Releasing Sid

A release of Sid for the Mac is one command on the owner's Mac: **`packaging/release-mac.sh`**. It checks that `sid`, `sid-harness` and `sid-server` are each on `main` and clean, tags `vX.Y.Z`, builds, signs and notarizes the app, writes the published changelog, and hands over to sid-server's `deploy/release/publish-mac.sh`. That script uploads the release to Sid's own site, <https://helpmesid.com/downloads/> (`latest.json` last), tags sid-server `mac-vX.Y.Z` and pushes its `main`, whose `deploy-site.yml` then puts the changelog on <https://helpmesid.com/changelog/>. "Cutting a release" below has the steps; [changelog.md](changelog.md) says how to write the changelog every release needs.

A release is the archives, `SHA256SUMS` and `SHA256SUMS.sig`. The in-app updater reads `latest.json` on the site and installs a newer release only when the signature checks out against the release key built into the app. A release can carry the Windows files too, built on a Windows PC ("The Windows files" below).

**What the app reads is `https://helpmesid.com/downloads/`, not GitHub (Sid 1.153.0 and later).** The addresses are in `crates/desktop/src/update.rs` (`LATEST_RELEASE`, `DOWNLOAD_PREFIX`, `RELEASES_PAGE`). A Sid built before 1.153.0 looks at the public repository <https://github.com/sid0709/sid-releases>, which is no longer updated (its latest release is 1.27.2): a person on such a build installs the current release from the site by hand, once. No GitHub workflow builds or publishes a release: `ci.yml` only checks that the code compiles, and its trial-archive `package` job and `release.yml` were removed on 2026-12-20. [release-runner.md](release-runner.md) has the Mac's one-time setup.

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

1. **Prepare it in a pull request into `main`.** Set the version to release (`AGENTS.md`, "Versioning on commit": `Cargo.toml` and `Cargo.lock`, Android, iOS), run `python3 packaging/third_party.py` if `Cargo.lock` moved, and add the version's entry at the top of `changelog.json` ([changelog.md](changelog.md)). Merge it.
2. **Put the three checkouts on `main`**: `sid`, `sid-harness` and `sid-server` side by side in one folder, each on `main`, pulled, with no changed or new files.
3. **Check**: `packaging/release-mac.sh --check`. Nothing changes: it runs every check of step 1 below, and logs in to the VPS once to see that the upload will work.
4. **Release**: `packaging/release-mac.sh`, in a terminal on the Mac with the keychain unlocked. The first run takes long: a full build in its own target folder, Apple's notarization (a large upload can take 15 to 20 minutes; a failed upload is tried up to three times), then about 1 GB to upload.

When it stops, fix what it says and run it again: a step that an earlier run finished is skipped (a tag already on HEAD, a verified build of that tag, files already on the server, sid-server's release commit). What it does:

1. **Checks.** `sid`, `sid-harness` and `sid-server` are on `main` with no changed or new files; `sid` and `sid-harness` are level with `origin/main`, `sid-server` too or ahead only by its own release commit. The version files agree, `main` builds the published sid-harness and sid-harness carries its tag, `changelog.json` passes `check --release <version>`, and the Developer ID, the notary profile, the update key and Sid's CEF are there (`release.py check`).
2. **Tag** `vX.Y.Z` (annotated) on sid's HEAD. A tag is never moved or made twice: one already on HEAD is kept, one on another commit stops the release (raise the version and write its entry).
3. **Build** in a worktree of the tag, `target/release-build/sid`, with its own Cargo target folder, `target/release-build/cargo`, so that other work in the checkout and the app run from `target/SID.app` are left alone. `release.py build` compiles with Sid's CEF, signs with the Developer ID, notarizes, staples, writes `SHA256SUMS` and signs it; `release.py verify` checks the result. The four files are kept in `target/dist/X.Y.Z` (next to `X.Y.Z.commit`, the commit they came from). On the way the build:
   - writes `THIRD_PARTY.md` again if `Cargo.lock` has moved on, and puts it, `LICENSE` and CEF's notices into every archive (`packaging/notices.py`); `release.py check` refuses notices older than the lock, because the archive would carry text the tag does not hold;
   - builds against the codec-enabled CEF that `SID_CEF_DIST` names (`docs/cef-codecs.md`); without it a build uses CEF's own and **cannot play H.264 or AAC**.
4. **Changelog**: `python3 packaging/changelog.py publish` writes the published copy, every entry with the date of its release tag.
5. **Publish**: the four files and the changelog are copied to `sid-server/mac-releases/X.Y.Z` (git-ignored), and `sid-server/deploy/release/publish-mac.sh X.Y.Z` commits the changelog as `web/content/changelog.json` (that file alone), tags `mac-vX.Y.Z`, uploads the release to helpmesid.com/downloads/ with `deploy/vps/upload-release.sh` (the zip and the dmg under a temporary name, checked on the server, then the checksums and the signature, then `latest.json`), and pushes `main` and the tag. Until `latest.json` names the version, no running Sid knows of it. `deploy-site.yml` then builds the site with the new changelog (about a minute).
6. **Push** the sid tag.

`packaging/release-mac.sh --changelog-only` publishes `changelog.json` again for the version already released (a corrected word): no tag, no build, no upload, only steps 1, 4 and 5 for the changelog.

| Where | What a release leaves |
|---|---|
| `sid` | the tag `vX.Y.Z`; `target/dist/X.Y.Z/` with `SID-macos-arm64.dmg`, `SID-macos-arm64.zip`, `SHA256SUMS`, `SHA256SUMS.sig`; with Windows files, `target/dist/X.Y.Z.windows/` too |
| `sid-server` | a commit of `web/content/changelog.json` and the tag `mac-vX.Y.Z`, both on `origin/main` |
| helpmesid.com/downloads/ | the four files and `latest.json`; with Windows files, `SID-windows-x86_64.zip` and `.msi` too |
| helpmesid.com | the changelog page and the home page's "What's new", from the changelog |

The steps by hand, for a build without a release: `python3 packaging/release.py check`, `build` and `verify` (settings from the environment, or from `~/actions-runner-sid/.env` for each `SID_*` name the environment leaves out). They build in the checkout's own `target/`, which replaces `target/SID.app`. `release.py publish` (a GitHub release on `sid0709/sid-releases`) is no longer part of a release.

For a platform a release does not take (Linux today), join by hand: put the archives in one folder, join their checksum files and sign the joined one. A checksum file written on Windows has CRLF line ends, which the server's `shasum -c` refuses, so they are stripped:

```sh
cat SID-*/SHA256SUMS | tr -d '\r' | sort -k2 > release/SHA256SUMS
SID_UPDATE_SIGNING_KEY="$(cat ~/keys/sid-update-signing-key.pem)" python3 packaging/sign_release.py sign release
python3 packaging/sign_release.py verify release --public-key <44 characters>
```

If the Linux files are GPG-signed, sign the joined `SHA256SUMS` again: `SID_GPG_PRIVATE_KEY=… python3 packaging/sign.py gpg release/SHA256SUMS` (the old `.asc` was made for a different list). On Linux the build adds a GPG signature (`FILE.asc`) to the archives and `SHA256SUMS` when `SID_GPG_PRIVATE_KEY` exists.

To build and sign by hand, set `SID_UPDATE_PUBLIC_KEY` in the environment of `python3 packaging/build.py`, then run `sign target/dist/<version>`. If the key given to `sign` differs from `SID_UPDATE_PUBLIC_KEY` it stops, because apps built with the one would refuse what the other signed.

## The Windows files

A release can carry `SID-windows-x86_64.zip`, which the app on Windows updates from, and `SID-windows-x86_64-setup.exe`, which installs it: the setup program (`crates/windows-setup`) carries that zip and installs it for the signed-in user into `%LOCALAPPDATA%\Programs\Sid`, where the app updates itself. Both are built on a Windows PC, never in CI (a browser is too heavy to build there), copied to the Mac, and listed in the same `SHA256SUMS`, which the Mac signs. The private key stays on the Mac. Without `--windows` a release is the Mac's alone, as before.

**Once people have Windows copies, give every release its Windows files.** A Windows Sid that sees a newer version without them says the release has no checksum for its zip, until a release has one again.

### Once, on the Windows PC

- Git, Python 3, Rust, and Visual Studio or its Build Tools with "Desktop development with C++" (`packaging/build.py` loads its environment itself).
- Sid's codec CEF for Windows, with its engine patches ([cef-codecs.md](cef-codecs.md)).
- `sid-server` checked out beside `sid`, for the Google sign-in client in its `secrets/` (or set `SID_SIGNIN_GOOGLE_CLIENT_ID` and `_SECRET`).
- The settings, in `%USERPROFILE%\actions-runner-sid\.env` (the file the Mac's `release.py` reads) or in the environment:

  ```
  SID_UPDATE_PUBLIC_KEY=<the 44 characters `python3 packaging/release_join.py public-key` prints on the Mac>
  SID_CEF_DIST=D:\path\to\158.0.7-codecs
  ```

  `CEF_PATH` is taken when `SID_CEF_DIST` is not set. Add `SID_SERVER_URL`, `SID_SIGNIN_MICROSOFT_CLIENT_ID`, `SID_CRASH_URL` and `SID_CRASH_KEY` as the Mac has them: the Windows app is built with what the PC's settings say. Never copy the private key to the PC.
- For a signed installer, the Authenticode settings in "What is signed with what".

### With each release

1. Merge the release's pull request, then on the Mac run `packaging/release-mac.sh --check`.
2. On the PC, in `sid`, on `main` and pulled:

   ```powershell
   python packaging\release_windows.py build
   ```

   It first checks that the checkout has no changed or new files and is at `origin/main`, and that everything above is there (`release_windows.py check` does only this). It then builds the zip and the setup program (`build.py`, `windows\build_setup.py`) into `target\dist\X.Y.Z`, checks them (the version, the update key inside `SID.dll`, Sid's engine in `libcef.dll`, `vcruntime140.dll` beside them, the setup program carrying that zip), and writes `windows-release.json` beside them with the commit they came from.
3. Copy `target\dist\X.Y.Z` to the Mac (a network share, a USB stick, `scp`). Nothing in it is secret.
4. On the Mac: `packaging/release-mac.sh --windows <that folder>`. With `--check` added it only looks at the folder. Merge nothing into `main` between steps 2 and 4: the Mac takes only files built from the commit it releases.

The Mac refuses a folder of another version or commit, one built for another key, files that do not match their checksum lines, and a zip that is not the version it says. It keeps what it took in `target/dist/X.Y.Z.windows`, so a release that stopped and is run again carries the files without `--windows`; delete that folder to release for the Mac alone. `SHA256SUMS` then lists all the files, sorted by name, and is signed again, and `upload-release.sh` sends the Windows files it lists. `latest.json` still describes the Mac disk image; `upload-release.sh` also writes `latest-windows.json` for the setup program, which the site's Windows button gives. `windows\build_msi.py` still makes an MSI by hand (WiX 5); a release does not carry it.

## What is signed with what

| Platform | File | Signed with | Set by | Without it |
|---|---|---|---|---|
| macOS | `SID.app`, its zip and the `.dmg` | Developer ID Application certificate, hardened runtime, Apple notarization, stapled ticket (`packaging/macos/signing.py`) | `SID_SIGN_IDENTITY` (+ `SID_SIGN_KEYCHAIN`), `SID_NOTARY_PROFILE` or `SID_NOTARY_KEY_PATH`/`_KEY_ID`/`_ISSUER` or `SID_NOTARY_APPLE_ID`/`_PASSWORD`/`_TEAM_ID`. In CI: the `APPLE_*` secrets below | Signed ad hoc (`codesign -s -`). Works on this Mac; other Macs need the unsigned install path |
| Windows | `SID.exe`, `SID.dll`, the setup program, the `.msi` | Authenticode through `signtool`, with a time stamp (`packaging/sign.py`, called by `packaging/windows/*`) | A certificate: `SID_WINDOWS_CERT_PFX_BASE64` + `SID_WINDOWS_CERT_PASSWORD`, or `SID_WINDOWS_CERT_SHA1` (a store); or Azure Trusted Signing: `SID_TRUSTED_SIGNING_ENDPOINT`/`_ACCOUNT`/`_PROFILE`/`_DLIB` and `AZURE_TENANT_ID`/`AZURE_CLIENT_ID`/`AZURE_CLIENT_SECRET` | Unsigned: SmartScreen warns on first run |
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

- Settings > About > **Update Sid automatically** (on by default, as in Chrome; stored as `updates_off`, so a profile saved before reads as on) looks for a newer release 90 seconds after each start and then every five hours (30 minutes after a check that got no answer, six hours after a download that failed), through the profile's proxy when it has one, and not at all while that proxy is not connected. When one exists it downloads and checks it in the background (`update/stage.rs`: the signed checksums, the archive's checksum, the unpacked copy's identity and code signature) into `updates/<version>/app`, and when Sid quits a helper swaps it in and does not start Sid again; the next launch is the new version. Only a build made with the release key does this (a development build only looks, so it never replaces itself), and only when the install folder is writable. **Check** in About still does it by hand, after asking, and then restarts Sid. The last answer is kept in `updates/last-check.json` in the data folder; the helper's log is `updates/update.log`.
- **Check** and the install download go out the way the window's pages do, through the profile's proxy when it has one (and not at all while that proxy is down; About says to download the release by hand then). A server may answer a file with a redirect, so these requests follow up to five (`update.rs`: `get`, `REDIRECTS`).
- An update keeps the copy it replaced next to the new one (`SID.app.previous`, or `<install folder>.previous`) on macOS, Linux **and Windows** (the PowerShell helper moves it aside the same way): one copy, replaced by the next update. About then offers **Go back to the previous version**, which restarts into it and deletes the newer copy. Delete the `.previous` folder to get the space back. If the new version cannot even start, quit it, move the new `SID.app` away and rename `SID.app.previous` to `SID.app` by hand.

# Releasing Sid

A release is a GitHub release (tag `vX.Y.Z`, not a draft or prerelease) holding the platform archives, `SHA256SUMS` and `SHA256SUMS.sig`. The in-app updater (Settings > About) installs it only when the signature checks out against the release key built into the app.

## What the app checks

1. It downloads `SHA256SUMS` and `SHA256SUMS.sig` from the release.
2. `SHA256SUMS.sig` must be the Ed25519 signature of the exact bytes of `SHA256SUMS`: 64 raw bytes (RFC 8032, plain Ed25519; not base64, not text). The public key is built into the app as `SID_UPDATE_PUBLIC_KEY`, the base64 of its 32 raw bytes (44 characters). Any edit to `SHA256SUMS`, a trailing newline included, means signing it again.
3. Only then is the archive downloaded and compared with its line in `SHA256SUMS`, and the unpacked app compared with the release's version.

A release with no signature, a damaged one or one from another key is refused, and Settings > About says why. A build made without `SID_UPDATE_PUBLIC_KEY` (every development build) checks no signature, and About says so.

## One-time setup

You need OpenSSL 3 for `packaging/sign_release.py` (macOS's own `/usr/bin/openssl` is LibreSSL and cannot sign: `brew install openssl@3`; the script finds the Homebrew copy, or take `OPENSSL=<path>`).

```sh
python3 packaging/sign_release.py keygen --out ~/keys/sid-update-signing-key.pem   # outside this repository
gh secret set SID_UPDATE_SIGNING_KEY < ~/keys/sid-update-signing-key.pem
gh variable set SID_UPDATE_PUBLIC_KEY --body <the 44 characters keygen printed>
```

Back the PEM up somewhere safe and never commit it. Whoever holds it can publish updates that every Sid carrying the public key will install.

## Cutting a release

1. Set the version in the workspace `Cargo.toml`, commit, tag `vX.Y.Z` and push the tag.
2. The `package` job in `.github/workflows/ci.yml` builds with `SID_UPDATE_PUBLIC_KEY` from the repository variable and, when the secret exists, signs the `SHA256SUMS` it wrote. It uploads one artifact per platform, each with its own `SHA256SUMS` and `SHA256SUMS.sig`.
3. Publish one release holding the archives, one `SHA256SUMS` and its `SHA256SUMS.sig`:
   - macOS only (the platform that is built end to end): upload that artifact's three files as they are.
   - Several platforms: put the archives in one folder, join their checksum files and sign the joined one:
     ```sh
     cat SID-*/SHA256SUMS | sort -k2 > release/SHA256SUMS
     SID_UPDATE_SIGNING_KEY="$(cat ~/keys/sid-update-signing-key.pem)" python3 packaging/sign_release.py sign release
     ```
4. Before publishing, check it the way the app does: `python3 packaging/sign_release.py verify release --public-key <44 characters>`.
5. `gh release create vX.Y.Z release/*`

To build and sign by hand, set `SID_UPDATE_PUBLIC_KEY` in the environment of `python3 packaging/build.py`, then run `sign target/dist/<version>`. If the key given to `sign` differs from `SID_UPDATE_PUBLIC_KEY` it stops, because apps built with the one would refuse what the other signed.

## Keys

- **Rotating**: build a release that carries the new public key and sign it with the old key; once people have it, sign with the new key. A Sid that carries the old key refuses anything signed by the new one.
- **Lost or leaked key**: make a new pair and ship a build with it. Sids that carry the old key cannot update themselves to it (the update is refused); people download it from the releases page.

## Background checks and going back

- Settings > About > **Check for updates automatically** (off by default) looks for a newer release at most once a day, through the profile's proxy when it has one, and not at all while that proxy is not connected. It only records what it found, shown in About. It never downloads or installs; **Check** does that, after asking. The last answer is kept in `updates/last-check.json` in the data folder.
- An update keeps the copy it replaced next to the new one (`SID.app.previous`, or `<install folder>.previous`): one copy, replaced by the next update. About then offers **Go back to the previous version**, which restarts into it and deletes the newer copy. Delete the `.previous` folder to get the space back. If the new version cannot even start, quit it, move the new `SID.app` away and rename `SID.app.previous` to `SID.app` by hand. Windows keeps none: its helper deletes the replaced copy.

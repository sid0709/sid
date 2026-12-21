# Open gaps

What Sid did not do yet when it was compared with other browsers in early December 2026. The comparison itself is gone
from this folder; this page keeps only what was open in it. Lines marked **code** were looked up in the code on
2026-12-21 and are still open. The others were not looked at again: check one before you start on it, and take a line
out once it is done.

## Engine and pages

- **code** No Widevine, so sites that need DRM do not play. The engine is built without it.
- Notifications and push messages of web pages were never confirmed to work.
- PDFs: filling in, annotating and signing were never confirmed.
- **code** No live captions.
- Clearing browsing data for a short range empties the whole HTTP cache.
- **code** The engine links FFmpeg statically. What the LGPL asks of that is an open question for the owner
  (`cef-codecs.md`).

## Mac

- Passkeys kept in iCloud Keychain need Apple's entitlement, which needs an Organization team (`passkeys.md`).
- Stealth (Sid left out of screen captures) was not confirmed on macOS 15 and later.
- **code** Nothing in the GPUI crates of Sid describes its own controls to VoiceOver.

## Extensions and developer tools

- No "extension added" notice after an install from the Web Store.
- 1Password and Bitwarden were not confirmed to work with their desktop apps.
- **code** No emulation of a device's screen outside the Developer Tools.

## Windows and Linux

Neither has been run by a person. The list of what to check is in `windows-linux.md`.

- **code** Linux has no check of who is asking before a saved password is shown, so passwords are not shown there.

## Account

- **code** The account's key cannot be changed, so a removed device keeps the key it had.
- Email aliases and the relay that hides the IP address have a server half; whether Sid offers them was not confirmed.

## Decided against

- An add-on store of Sid's own (the owner, 2026-12-06).

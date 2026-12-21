# Crash reports

Sid stores eligible crash reports on this device. In Settings → Privacy, **Ask first** is the initial choice. **Always send** approves reports from eligible launches. **Never send** deletes the upload queue and prevents uploads. Crashpad may still capture local diagnostics for its own retention period. An eligible launch owned the data directory and never opened a guest or incognito window. After a guest or incognito window opens, dumps from that entire launch stay in the local crash database and are never offered for upload.

A report sends a minidump and the product name, version and operating system. Raw minidumps may include memory fragments with addresses, form data or page text. Sid supplies no page addresses, command-line switches, account data or installation identifiers as multipart annotations.

## Build and packaging

Set `SID_CRASH_URL` to the HTTPS ingest URL ending in `/submit` and `SID_CRASH_KEY` to its public ingest key before compiling Sid. A release takes both from the environment or the release runner's settings file (`packaging/release.py`), whose `check` says whether crash reports are built in and stops when only one is set or the app would refuse a value. The ingest is `sid-crash` at `https://helpmesid.com/crash/submit`, and its Mac key is made on the VPS the first time it is deployed (sid-server's `docs/deploy-vps.md`, "Crash reports"). For development with a local server, Settings → Privacy → Crash report server accepts an HTTP loopback address and stores the replacement key in the operating-system keychain. The URL field stays in app-wide preferences. Changing the destination requires new consent. The Never send choice applies to every destination.

The packaging scripts copy `packaging/crash_reporter.cfg` before signing or archiving.

- macOS puts it in `SID.app/Contents/Resources/crash_reporter.cfg`.
- Windows puts it beside `SID.exe`.
- Linux puts it beside `sid`.

Leave CEF's `ServerURL` unset. CEF 158 reads the configuration before initializing Chromium. The recording layout uses the Chromium root cache directory on macOS and Linux. The template's `AppName` selects `%LOCALAPPDATA%/Sid/User Data` on Windows. The CEF 158 SDK describes the layout in `include/cef_crash_util.h`. [CEF crash reporting](https://chromiumembedded.github.io/cef/crash_reporting)

## Run checks

1. Build and install a package containing the local-only config. Configure a test ingest server. In a regular launch, reproduce a crash and verify no request arrives until a choice is made after restarting.
2. Choose **Send once** and verify the server receives one report, the local queue clears, and the next eligible crash asks again. Repeat with **Don’t send** and **Never send** and verify no request arrives.
3. Make the server answer `429` with `Retry-After` or temporarily disconnect it. Check that the pending report remains and that a later successful upload clears it.
4. Open a guest or incognito window, then reproduce a crash in the same launch. Restart into a regular window and verify its dump never appears in the upload queue, even with Always send selected earlier.
5. Verify the privacy settings and prompt in Korean. Verify the local report location and the browser and renderer crash paths on each desktop platform.

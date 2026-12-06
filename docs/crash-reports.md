# Crash reports

Sid stores eligible crash reports on this device. In Settings → Privacy, **Ask first** is the initial choice. **Always send** approves reports from eligible launches. **Never send** deletes the upload queue and prevents uploads. Crashpad may still capture local diagnostics for its own retention period. An eligible launch owned the data directory and never opened a guest or incognito window. After a guest or incognito window opens, dumps from that entire launch stay in the local crash database and are never offered for upload.

A report sends a minidump and the product name, version and operating system. Raw minidumps may include memory fragments with addresses, form data or page text. Sid supplies no page addresses, command-line switches, account data or installation identifiers as multipart annotations.

## Build and packaging

Set `SID_CRASH_URL` to the HTTPS ingest URL ending in `/submit` and `SID_CRASH_KEY` to its public ingest key before compiling Sid. For development with a local server, Settings → Privacy → Crash report server accepts an HTTP loopback address and stores the replacement key in the operating-system keychain. The URL field stays in app-wide preferences. Saving a server resets the upload choice to Ask first so previous consent cannot authorize a new destination.

Package `packaging/crash_reporter.cfg` in the following locations before signing or archiving:

- macOS: `SID.app/Contents/Resources/crash_reporter.cfg`, before the outer `sign(staging, …)` call in `packaging/macos/bundle.py`.
- Windows: `crash_reporter.cfg` beside `SID.exe` in the staged package.
- Linux: `crash_reporter.cfg` beside `sid` in the staged package.

Leave CEF's `ServerURL` unset. CEF 158 reads the configuration before initializing Chromium. The recording layout uses the Chromium root-cache directory for macOS and Linux, and the `AppName` in the template selects `%LOCALAPPDATA%/Sid/User Data` for Windows. See [CEF crash reporting](https://chromiumembedded.github.io/cef/crash_reporting) and `include/cef_crash_util.h` in the CEF 158 SDK.

## Run checks

1. Build and install a package containing the local-only config. Configure a test ingest server. In a regular launch, reproduce a crash and verify no request arrives until a choice is made after restarting.
2. Choose **Send once** and verify the server receives one report, the local queue clears, and the next eligible crash asks again. Repeat with **Don’t send** and **Never send** and verify no request arrives.
3. Make the server answer `429` with `Retry-After` or temporarily disconnect it. Check that the pending report remains and that a later successful upload clears it.
4. Open a guest or incognito window, then reproduce a crash in the same launch. Restart into a regular window and verify its dump never appears in the upload queue, even with Always send selected earlier.
5. Verify the privacy settings and prompt in Korean. Verify the local report location and the browser and renderer crash paths on each desktop platform.

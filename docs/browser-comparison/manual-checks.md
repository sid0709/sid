# Manual checks for the first run

[← Guide](README.md) · [Progress](progress.md) · [Z: what the last stream did](progress/Z.md)

Nothing the 2026-12-06 build-out made was run: no agent launches Sid, a simulator or an emulator. This page is the order I suggest for your own run. Each line links to the numbered checks in the stream's report, and says what you should see in one line. Write down what does not match and which step; a failed step is a bug report, not a surprise.

**Build and start (macOS).** `python3 packaging/build.py` (the CEF SDK is the one in `~/sid-shell-cef/158.0.7`), then open `target/SID.app`. Pages are in Chrome style by default (needed for extensions); `SID_RUNTIME_STYLE=alloy` goes back. `SID_DATA_DIR=/some/folder` keeps a test profile apart from yours. Everything on this page works unsigned. Sid writes `diagnostics.log` next to Chromium's `debug.log` (`~/Library/Application Support/SID/chromium/` with the default profile; made anew at each launch): names, counts and states for Developer Tools and find, no page content. When a check fails, send it with the step ([fixes-2026-12-07](progress/fixes-2026-12-07.md)).

## 1. The three you asked for first

| Check | Do | You should see |
|---|---|---|
| Extensions and "Add to Sid" ([chrome-runtime 1-10](progress/chrome-runtime.md#checks-only-a-run-can-settle)) | Open the Chrome Web Store, find uBlock Origin Lite or Bitwarden, press the button | The button says "Add to Sid" (Sid에 추가); Chrome's prompt shows in the page; the extension is in Settings > Extensions within seconds and works on a page; a pinned one has a button left of the puzzle menu whose popup opens under it; extensions are still there after a restart |
| Docked DevTools ([devtools 1-13](progress/devtools.md#checks-only-a-run-can-settle)) | Right-click a page element > Inspect; then ⌥⌘I, ⌥⌘J | The tools open at the right of the page (about 40 percent), the element is selected, the divider drags, the keys open and close them, each tab keeps its own width, closing leaves nothing behind |
| Tab drag and ⌘/⇧ multi-select ([tab-drag 1-22](progress/tab-drag.md#checks-only-a-run-can-settle)) | Open six tabs; drag the 5th before the 2nd; ⌘ click, ⇧ click, ⇧⌘ click; drag a tab out | A line shows where it lands; a click is not a drag; picked tabs are tinted and move together; a tab torn off keeps its page alive in a new window; the same works with tabs on the side |

## 2. Language

| Check | Do | You should see |
|---|---|---|
| Korean UI ([small-gaps WP16](progress/small-gaps.md#manual-checks), the `f:plat-korean_ui` line of [progress](progress.md)) | Settings > Languages > Sid's language 한국어, restart | Menus, Settings, history, bookmarks, downloads, the agent panel, the start page and the native prompts are Korean; no label is cut or wraps badly; English again after switching back |

## 3. The iOS app (needs Xcode, no signing for the Simulator)

| Check | Do | You should see |
|---|---|---|
| iOS app ([mobile-ios 1-30](progress/mobile-ios.md#manual-checks-for-the-owners-run)) | `apps/ios/prepare.sh simulator`, open `apps/ios/SID.xcodeproj`, run on an iPhone simulator, then an iPad one | The new tab page, search and address, HTTPS-first and the error pages, tabs and private tabs, bookmarks, history, downloads, settings, ad blocking, Korean, Dynamic Type; unit tests pass in Xcode (⌘U) |

## 4. Windows and Linux (only when you have the machines)

| Check | Do | You should see |
|---|---|---|
| Both systems ([windows-linux checks](progress/windows-linux.md#manual-checks-for-the-owners-run), then [docs/windows-linux.md](../windows-linux.md)) | On a Windows and a Linux machine build the package by hand (`docs/windows-linux.md`; the CI of `platform.yml` that did it was removed on 2026-12-20), then start it | The app builds and the archives are made; Sid is still running after 20 seconds (`packaging/linux/smoke.sh`); the tray, jump list, Hello, share and notification lines each work |

## 5. Server features against a local `sid-server`

Accounts, end-to-end encrypted sync, send-tab, email aliases, crash reports and IP protection need a server. The desktop screens were wired by your own coding agent and were still being integrated on 2026-12-06 ([server-wiring](progress/server-wiring.md)); check their state before you start.

Start a local server (`/Users/robin/Desktop/Utils/sid-server`, see its `docs/deploy.md`):

```sh
cd /Users/robin/Desktop/Utils/sid-server
cargo build --release -p sid-server              # first time; add --offline when you have no network
target/release/sid-server keygen                 # prints SID_TOKEN_SEED (secret) and SID_TOKEN_PUBLIC_KEY
SID_TOKEN_SEED='<the seed it printed>' \
SID_DATABASE_URL=sqlite:///tmp/sid-local.db \
  target/release/sid-server                      # listens on 127.0.0.1:8787 (SID_BIND), registration open
curl http://127.0.0.1:8787/healthz               # {"status":"ok"}
```

Then in Sid: Settings > Account, "Account server address" `http://127.0.0.1:8787` (plain HTTP is accepted for localhost only), register with a test email, save the recovery key. A second Sid on the same Mac (another profile, or `SID_DATA_DIR`) is the second device. A phone cannot reach 127.0.0.1: for the iPhone use a real name with TLS (`deploy/core`).

| Check | Do | You should see |
|---|---|---|
| Accounts, sync, send-tab ([server-wiring 1-3, 7](progress/server-wiring.md#manual-checks), [sync 1-12](progress/sync.md#manual-checks-for-the-owners-run-after-the-app-screens-exist)) | Register, add a bookmark and a password, visit a page, send a tab, change the password, recover, revoke the second device | Records appear on the second device within seconds and after a restart; a sent tab arrives and a non-http(s) one cannot be sent; the recovery key works; a revoked device is signed out at once; private and guest windows never sync |
| Aliases, crash reports, IP protection ([server-wiring 4-6](progress/server-wiring.md#manual-checks), [server-services 1-7](progress/server-services.md#manual-checks-for-the-owners-run)) | Run the three services with `deploy/services/env.example` (alias needs a mail catcher, crash a test dump, relay a test certificate) | `/healthz` answers on 8081 to 8083; an alias forwards and can be switched off; a test dump is accepted and shown in `/admin`; a page loads through the relay and `http://127.0.0.1` through it is refused |

## 6. The rest of the macOS items (built, not run)

| Check | Do | You should see |
|---|---|---|
| Resource limits, collections, annotations, web apps ([G1 1-15](progress/G1.md#checks-only-a-run-can-settle)) | Settings > Performance; page menu > Add to Collection, Highlight Selection, Open Site as App | A limit slows pages and Off restores them; collections survive a restart and export; highlights return after a reload; an app window has a slim bar and keeps its place |
| Scheduled runs, record and replay, mouse gestures, Tor window ([G2 1-23](progress/G2.md#checks-only-a-run-can-settle)) | Settings > You and the Agent; page menu > Record Steps; Settings > Mouse Gestures; File > New Tor Window | A task opens a tab behind and notifies; a recording replays and stops at a password or Pay; right-button drags go back, forward, new tab and a plain right click still opens the menu; a Tor window shows progress and check.torproject.org says it is Tor |
| Dictation, drag out, WebDriver, parallel runs, UA presets, Web Risk, cache, history text ([small-gaps WP8-WP15](progress/small-gaps.md#manual-checks)) | One line each in that report | Each does what its line says; the table there also says which need a signed build (dictation) or a key (Web Risk) |
| Built 2026-12-11 (1.29.0 to 1.34.1; use `target/dist/1.34.1/SID-macos-arm64.dmg`) | Hold a link 0.6 s, or ⇧⌥-click it; pinch in on the trackpad over a page; drag a tab to the page's right third and drag the divider; tap, then hold ⌘Q; press ⌥⇧Space in another app and ask; Settings > Diary > Steps and screens of each run; webauthn.io > Register | A preview beside the page; a tab overview; two panes; a notice, then Sid quits; an answer in the small box; runs with steps only; a phone or security-key choice |
| The earlier checklist rows ([progress.md](progress.md), "Checks for these rows that only a run can settle") | Dark mode for pages, cookie banners, report of blocked requests, Read Aloud, start page agent box, Rewrite Selection, safety check, profile export and import, clear data by range, dangerous-site warning | Each row's line in that table |

## 7. Only with Sid's own CEF build (the very end)

Build it once when you are ready: `python3 packaging/cef-build/build.py` (preflight, then hours; [release 1-10](progress/release.md#manual-checks-for-the-owners-run) says how to watch it, resume it and verify it), then `python3 packaging/build.py --cef-dist ~/sid-shell-cef/158.0.7-codecs`. Until then every line here is correct for stock CEF: the engine patches are inert.

| Check | Do | You should see |
|---|---|---|
| Codecs ([release 4-5](progress/release.md#manual-checks-for-the-owners-run)) | Settings > About > Media codecs; play an H.264 MP4 and an AAC M4A | H.264 and AAC say Supported (지원됨); Widevine is not included |
| Engine patches ([engine-patches 1-12](../engine-patches.md#manual-checks-for-the-final-run)) | `nm -gU` the framework; Settings > Privacy > Fingerprint protection | `sid_engine` symbols are there; the row has Off, Standard and Strong, and no "Needs Sid's own engine build" |
| Fingerprint protection ([P-rust 1-6](progress/P-rust.md#manual-checks-for-the-owner)) | Standard, then browserleaks.com/canvas, before and after a restart | The canvas hash differs from Off and is stable per profile; Strong gives 4 cores and a common screen size |
| Extension buttons and page-menu items ([Z 1-9](progress/Z.md#manual-checks); 1 to 4 also on stock CEF) | Install an extension with a badge (a counter) and one with no popup | The badge, hint and per-page icon follow the page; pressing a popup-less button fires `onClicked`; items from `chrome.contextMenus` are in Sid's page menu and run |

## When something fails

Start `target/SID.app/Contents/MacOS/SID` from a terminal to see the lines Sid prints itself; `debug.log` in the data directory is Chromium's own log, and `~/Library/Logs/DiagnosticReports` holds crash reports. Each report's "Not verified" or "Open questions" part says what its author was least sure of: read it before you look at the code.

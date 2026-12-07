# Method, limits and sources

[← Guide](README.md)

## Method

- The comparison covers 203 features in 14 categories. Scores are a simple sum of supported 1, partial/extension 0.5, otherwise 0, and the platform category is excluded from the total. There is no importance weighting.
- Sid: the source at 3805e53 was read on 2026-12-04. Rows judged again that day for the tabs, address bar and system integration work reflect the code after it, and rows marked "(2026-12-04, compiled, not run)" reflect the `feat/gap-closing` branch. Changed code was compiled and unit-tested, not run. The platform and mobile rows ([sid-gaps](sid-gaps.md#completed)) reflect the 2026-12-04 `feat/platform-parity` work, which was checked with `cargo test -p mobile-bridge`, the updater unit tests in `cargo test -p desktop --lib update::`, rustfmt, `cargo clippy` on mobile-bridge, a Swift type check against the iOS simulator SDK, and a dry run of the packaging helpers. The apps were not run, the Kotlin code was not compiled, and Windows and Linux were not built. Rows marked "(2026-12-06, compiled, not run)" reflect the checklist closed on the `feat/func-enhancement` branch on 2026-12-06 ([progress](progress.md)): compiled and unit-tested where a test fits, not run. The rows the later streams of 2026-12-06 built (extensions, DevTools, tab drag, sync and the server features, Tor, collections, annotations, web apps, resource limits, fingerprint protection and the Windows and Linux items) were judged again from their reports in `progress/` and follow a stricter rule: Yes only where the feature could be checked by reading and by unit tests, otherwise Partial with "built, not run" in the note; a row that was already Yes keeps it.
- sid-browser: the source of 2.121.0 (commit ff2938f8) was read. The latest commit e4b2a110 (2.124.0) deletes the Swift app and is moving to a Rust shell, so it was excluded from judgment.
- Chrome, Edge, Safari, Firefox, Brave, Aside: 2026 changes, AI features and discontinued items were confirmed by web search and official documentation; many long-standing basic features are background knowledge. In the feature files, † marks background knowledge.
- High-impact claims (Sid's translation request path, popups, session saving and shortcuts, sid-browser's keychain setting, Aside's defaults, the Arc and Atlas shutdowns) were separately checked once more.
- Material was gathered in parts by multiple research agents and reviewed after merging.

## Limits

- ‘Supported’ means the feature exists, not that quality is equal.
- ‘Supported’ for Sid and sid-browser means the code is wired up, not that it was verified by running. For Sid's rows changed on 2026-12-06, ‘built, not run’ is Partial, whatever the stream called its status (done or partial, not run).
- AI features with region or plan restrictions are often marked ‘partial’. Check the description for availability in Korea.
- Items relying on built-in Chromium behavior, such as passkeys, PIP, notifications and media keys, need to be verified by running in Sid.
- Aside is a new product released in 2026, so it has many unverified cells and changes quickly. The V2 content announced on December 3 is based only on press coverage.
- Scores do not indicate security level. For example, according to Aside's help, the default agent access to saved passwords is ‘Always allow’, and ‘Final confirm’ before payment and sending is off by default.
- The Sid working folder keeps changing with other work. Rows judged again on 2026-12-04 or 2026-12-06 reflect the code of the day they name, including the platform and mobile rows named under Method; the rest still reflect 3805e53.

## Status marks

✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

## How much was checked

| Browser | Checked for this guide | Background knowledge |
|---|---|---|
| Sid | 198 | 5 |
| sid-browser | 197 | 6 |
| Chrome | 64 | 139 |
| Edge | 90 | 113 |
| Safari | 99 | 104 |
| Firefox | 103 | 100 |
| Brave | 58 | 145 |
| Aside | 129 | 74 |

## Sources

### Chrome

- <https://9to5google.com/2026/02/19/chrome-split-view-pdf/>
- <https://9to5google.com/2026/04/14/gemini-in-chrome-skills/>
- <https://9to5google.com/2026/04/20/gemini-chrome-more-countries/>
- <https://9to5google.com/2026/05/06/google-chrome-4gb-storage-ai/>
- <https://9to5google.com/2026/06/10/gemini-chrome-latin-america-more/>
- <https://9to5google.com/2026/06/23/chrome-autofill-google-wallet-2/>
- <https://9to5google.com/2026/10/28/chrome-autofill-gemini/>
- <https://blog.google/products-and-platforms/products/chrome/gemini-3-auto-browse/>
- <https://blog.google/products-and-platforms/products/chrome/new-chrome-productivity-features/>
- <https://blog.google/products-and-platforms/products/search/ai-mode-chrome/>
- <https://blog.google/security/chrome-now-warns-before-insecure-http-connections/>
- <https://chromereleases.googleblog.com/2026/12/stable-channel-update-for-desktop.html>
- <https://chromiumdash.appspot.com/fetch_releases?channel=Stable&platform=Mac&num=4>
- <https://dev.to/tabzipsa/chrome-sunset-its-ai-tab-organizer-so-i-built-my-own-15pa>
- <https://developer.chrome.com/blog/chrome-at-io26>
- <https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session>
- <https://developer.chrome.com/blog/chrome-two-week-start>
- <https://developer.chrome.com/docs/devtools/agents/cli>
- <https://gigazine.net/gsc_news/en/20261118-google-chrome-158/>
- <https://piunikaweb.com/2026/08/26/chrome-testing-gmail-otp-autofill/>
- <https://piunikaweb.com/2026/10/15/google-chrome-native-copy-links-feature/>
- <https://sources.debian.org/src/chromium/139.0.7258.138-1/chrome/browser/preloading/preview/README.md>
- <https://support.google.com/chrome/answer/14582048>
- <https://support.google.com/chrome/answer/14886647>
- <https://support.google.com/chrome/answer/16283624>
- <https://support.google.com/chrome/answer/16704170>
- <https://support.google.com/chrome/answer/16716225>
- <https://support.google.com/chrome/answer/16821166>
- <https://support.google.com/chrome/answer/16988996>
- <https://support.google.com/chrome/answer/17140089>
- <https://support.google.com/chrome/answer/9979877>
- <https://support.google.com/gemini/answer/17094507>
- <https://webmasterid.com/privacy-analytics/ip-protection-in-chrome>
- <https://windowsreport.com/google-chrome-screenshot-is-back/>
- <https://www.androidauthority.com/chrome-auto-browse-expands-to-ai-plus-3743070/>
- <https://www.androidauthority.com/google-chrome-gemini-quizzes-cross-device-tab-sharing-3714859/>
- <https://www.google.com/chrome/ai-innovations/>
- <https://www.mail-archive.com/blink-dev@chromium.org/msg14163.html>
- <https://www.pcworld.com/article/3132803/chrome-silently-downloads-a-4gb-ai-model-heres-how-to-remove-it.html>

### Edge

- <https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>
- <https://blogs.windows.com/msedgedev/2026/08/07/moving-the-microsoft-edge-extensions-ecosystem-forward-with-manifest-version-3/>
- <https://blogs.windows.com/msedgedev/2026/11/17/edge-for-business-ignite-2026-innovations/>
- <https://blogs.windows.com/msedgedev/2026/11/19/hybrid-intelligence-on-the-web-introducing-aion-instruct-and-prompt-api-in-microsoft-edge/>
- <https://explore.microsoft.com/en-us/edge/features/edge-secure-network-vpn>
- <https://explore.microsoft.com/en-us/edge/features/screenshot>
- <https://explore.microsoft.com/en-us/edge/features/split-screen>
- <https://explore.microsoft.com/ko-kr/edge/copilot>
- <https://learn.microsoft.com/en-au/answers/questions/5703169/send-tab-to-devices-not-working>
- <https://learn.microsoft.com/en-us/copilot/cowork/cowork-local-browser>
- <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-pdf>
- <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/newpdfreaderenabled>
- <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>
- <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>
- <https://piunikaweb.com/2026/06/29/microsoft-edge-ai-history-search-cancelled/>
- <https://support.microsoft.com/en-us/edge/changes-to-shopping-in-edge>
- <https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>
- <https://support.microsoft.com/en-us/edge/streamline-access-to-your-favorite-sites-and-apps-with-sidebar-in-microsoft-edge>
- <https://support.microsoft.com/en-us/edge/wallet-is-retired-in-microsoft-edge>
- <https://support.microsoft.com/en-us/edge/web-remix-in-microsoft-edge>
- <https://support.microsoft.com/en-us/microsoft-365-copilot/using-copilot-tasks>
- <https://support.microsoft.com/en-us/microsoft-copilot/connecting-microsoft-copilot-to-other-services>

### Safari

- <https://9to5mac.com/2025/07/29/with-ios-26-safari-will-counter-one-of-the-webs-most-invasive-tracking-methods/>
- <https://9to5mac.com/2026/06/09/heres-everything-new-coming-to-safari-on-macos-27-golden-gate/>
- <https://9to5mac.com/2026/09/28/macos-27-how-to-use-the-new-notify-me-feature-in-safari/>
- <https://appleworld.today/2026/10/how-to-use-automatic-password-strengthening-in-passwords-in-macos-27/>
- <https://club.macstories.net/posts/raindrop-io-and-multi-tab-selection-in-safari-for-macos-sonoma>
- <https://developer.apple.com/documentation/safari-release-notes/safari-26_4-release-notes.md>
- <https://developer.apple.com/documentation/safari-release-notes/safari-27-release-notes>
- <https://developer.apple.com/documentation/safari-release-notes/safari-27_2-release-notes.md>
- <https://developer.apple.com/documentation/safari-release-notes/safari-27_3-release-notes>
- <https://discussions.apple.com/thread/255898927>
- <https://eclecticlight.co/2025/07/01/how-to-stop-safari-quitting-unintentionally/>
- <https://engadget.com/2244143/how-to-organize-group-safari-tabs-macos-27/>
- <https://flaviocopes.com/safari-warn-before-quit/>
- <https://gizmodo.com/safari-vertical-tabs-mac-ipad-iphone-duo-2000833607>
- <https://ithelp.brown.edu/kb/articles/how-to-share-a-webpage-as-a-qr-code>
- <https://macrumors.com/2026/06/08/safari-tab-organization-and-ai-generated-extensions>
- <https://macrumors.com/2026/09/14/siri-can-be-swapped-out-for-chatgpt-claude>
- <https://mobilesyrup.com/2026/11/03/safari-ai-actions-vertical-tabs/>
- <https://supasidebar.com/blog/best-split-screen-browser-mac-2026>
- <https://support.apple.com/105028>
- <https://support.apple.com/127257>
- <https://support.apple.com/en-au/105100>
- <https://support.apple.com/en-gw/102279>
- <https://support.apple.com/en-us/102343>
- <https://support.apple.com/en-us/102602>
- <https://support.apple.com/en-us/102651>
- <https://support.apple.com/en-us/120682>
- <https://support.apple.com/en-za/guide/safari/ibrwebf10132/mac>
- <https://support.apple.com/guide/mac-help/mchldd6ba066>
- <https://support.apple.com/guide/safari/browse-privately-ibrw1069/27.0/mac/27>
- <https://support.apple.com/guide/safari/customize-your-start-page-ibrw01514823/27.0/mac/27>
- <https://support.apple.com/guide/safari/download-items-from-the-web-sfri40598/27.0/mac/27>
- <https://support.apple.com/guide/safari/get-notified-when-a-website-changes-ak35p2kk9h5r/27.0/mac/27>
- <https://support.apple.com/guide/safari/group-tabs-ibrwa2d73908/27.0/mac/27>
- <https://support.apple.com/guide/safari/ibrw1045/mac>
- <https://support.apple.com/guide/safari/ibrw1090/mac>
- <https://support.apple.com/guide/safari/ibrw27660e60/mac>
- <https://support.apple.com/guide/safari/ibrw9ffa6d10/mac>
- <https://support.apple.com/guide/safari/keyboard-shortcuts-and-gestures-cpsh003/27.0/mac/27>
- <https://support.apple.com/guide/safari/sfria1042d31/mac>
- <https://support.apple.com/guide/safari/toc>
- <https://tidbits.com/2025/04/23/text-fragments-enable-deep-linking-on-web-pages/>
- <https://webkit.org/?p=18136>
- <https://www.apple.com/macos/feature-availability/>
- <https://www.apple.com/newsroom/2026/09/siri-ai-a-profoundly-more-capable-and-personal-assistant-is-here/>
- <https://www.idownloadblog.com/2026/10/05/new-safari-features-ios-macos-27/>
- <https://www.idownloadblog.com/2026/11/05/vertical-tabs-safari/>
- <https://www.macrumors.com/2026/11/16/siri-ai-ask-about-page-safari/>
- <https://www.macworld.com/article/3139330/macos-27-mac-features-siri-apple-intelligence-release-date-compatibility.html>
- <https://www.macworld.com/article/671123/should-i-install-macos-beta-latest-version.html>

### Firefox

- <https://blog.mozilla.org/en/firefox/cjk-translation-on-android/>
- <https://blog.mozilla.org/en/firefox/firefox-containers-preview/>
- <https://connect.mozilla.org/t5/discussions/mini-window-beta-is-going-live-in-firefox-160-and-we-want-your/m-p/144217>
- <https://connect.mozilla.org/t5/discussions/new-in-nightly-tab-notes-feedback-wanted/m-p/117040>
- <https://connect.mozilla.org/t5/ideas/copy-link-to-highlight/idc-p/85697>
- <https://connect.mozilla.org/t5/ideas/save-tab-groups-even-if-you-close-the-window-like-chrome/idc-p/82881/highlight/true>
- <https://en.wikipedia.org/wiki/Pocket_(service>
- <https://firefox-source-docs.mozilla.org/ai-agent-tools/firefox-devtools-mcp.html>
- <https://itsfoss.com/news/firefox-ships-brave-adblock-engine/>
- <https://securityboulevard.com/2026/07/passkey-support-matrix-browser-os-and-feature-support/>
- <https://support.mozilla.org/en-US/kb/firefox-ai-controls>
- <https://support.mozilla.org/en-US/kb/search-web-images-firefox-google-lens>
- <https://support.mozilla.org/en-US/kb/smart-window>
- <https://support.mozilla.org/en-US/kb/smart-window-memories>
- <https://support.mozilla.org/en-US/kb/split-view-firefox>
- <https://support.mozilla.org/en-US/kb/use-link-previews-firefox>
- <https://support.mozilla.org/hi-IN/kb/ai-chatbot>
- <https://support.mozilla.org/ja/kb/cookie-banner-reduction>
- <https://support.mozilla.org/kb/firefox-backup>
- <https://support.mozilla.org/kb/smart-window-byom>
- <https://support.mozilla.org/kb/solve-math-calculations-directly-your-firefox-addr>
- <https://support.mozilla.org/kb/web-apps-firefox-windows>
- <https://support.mozilla.org/no/kb/how-use-ai-enhanced-tab-groups>
- <https://techenclave.com/news/items/firefox-160-adds-on-device-speech-recognition-on-desktop>
- <https://www.firefox.com/en-US/blog/firefox-161-updates/>
- <https://www.firefox.com/en-US/blog/firefox-roadmap/>
- <https://www.firefox.com/en-US/blog/firefox-smart-window/>
- <https://www.firefox.com/en-US/blog/free-firefox-cybersecurity-features/>
- <https://www.firefox.com/en-US/blog/how-to-use-ai-controls/>
- <https://www.firefox.com/en-US/blog/new-firefox-design-is-here/>
- <https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>
- <https://www.firefox.com/en-US/firefox/147.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/148.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/149.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/150.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/151.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/152.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/153.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/154.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/155.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/156.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/157.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/158.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/159.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/160.0/releasenotes/>
- <https://www.firefox.com/en-US/firefox/161.0.1/releasenotes/>
- <https://www.firefox.com/en-US/firefox/161.0/releasenotes/>
- <https://www.firefox.com/en-US/landing/vpn/>
- <https://www.firefox.com/en-US/smart-window/start/>
- <https://www.macrumors.com/2026/09/01/firefox-ios-ad-blocker/>

### Brave

- <https://alternativeto.net/news/2026/4/brave-introduces-site-specific-shred-button-and-auto-shred-on-android/>
- <https://brave.com/blog/ai-browsing/>
- <https://brave.com/blog/brave-accounts/>
- <https://brave.com/blog/brave-origin/>
- <https://brave.com/blog/browser-ai-e2ee/>
- <https://brave.com/blog/containers/>
- <https://brave.com/blog/leo-skills/>
- <https://brave.com/firewall-vpn/>
- <https://brave.com/latest/>
- <https://brave.com/leo/>
- <https://brave.com/privacy-updates/>
- <https://brave.com/privacy-updates/36-adblock-memory-reduction/>
- <https://brave.com/privacy-updates/38-webgl-webgpu-fingerprinting-protections/>
- <https://brave.com/privacy-updates/40-remove-tracking-metadata/>
- <https://brave.com/privacy-updates/41-email-aliases-limit-bump/>
- <https://brave.com/whats-new/>
- <https://en.wikipedia.org/wiki/Brave_Leo>
- <https://github.com/brave/brave-browser/releases/tag/v1.100.62>
- <https://piunikaweb.com/2026/07/31/brave-update-out-with-massive-changelog/>
- <https://piunikaweb.com/2026/08/28/brave-update-hide-vertical-tabs-button-news-sidebar/>
- <https://piunikaweb.com/2026/10/12/brave-browser-stack-split-screen-tabs/>
- <https://piunikaweb.com/2026/12/03/brave-removed-paywall-blocker-filter/>
- <https://ppc.land/one-site-one-alias-brave-lifts-free-email-aliases-to-20/>
- <https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>

### Aside

- <https://aside.com/blog>
- <https://aside.com/blog/ai-agent-that-doesnt-get-blocked>
- <https://aside.com/blog/aside-vs-dia>
- <https://aside.com/blog/how-to-use-aside>
- <https://aside.com/blog/how-to-use-aside-computer-use>
- <https://aside.com/download>
- <https://aside.com/pricing>
- <https://docs.aside.com/changelog/components.md>
- <https://docs.aside.com/changelog/native.md>
- <https://docs.aside.com/help/ai.md>
- <https://docs.aside.com/help/automation.md>
- <https://docs.aside.com/help/browser-basics.md>
- <https://docs.aside.com/help/developers.md>
- <https://docs.aside.com/help/devices.md>
- <https://docs.aside.com/help/get-started.md>
- <https://docs.aside.com/help/memory.md>
- <https://docs.aside.com/help/password-manager.md>
- <https://docs.aside.com/help/passwords.md>
- <https://docs.aside.com/help/privacy.md>
- <https://docs.aside.com/help/security.md>
- <https://docs.aside.com/help/side-panel.md>
- <https://docs.aside.com/help/tasks.md>
- <https://docs.aside.com/help/troubleshooting.md>
- <https://docs.aside.com/help/ultrabrowse.md>
- <https://docs.aside.com/whats-new/quick-chat-with-mini-popup.md>
- <https://piunikaweb.com/2026/06/24/aside-ai-browser-comet-dia-alternative/>
- <https://piunikaweb.com/2026/07/07/aside-ai-browser-faster-lighter-chromium-update/>
- <https://piunikaweb.com/2026/09/14/aside-ai-browser-windows-release/>
- <https://www.browseros.com/compare/browseros-neo-vs-aside/>
- <https://www.unite.ai/aside-raises-6-million-ai-browser-agent/>

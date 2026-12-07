# Privacy and security

[← Guide](../README.md)

22 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Built-in ad blocking](#priv-adblock) | ✅ | ✅ | 🟡 | 🟡 | 🧩 | 🧩 | ✅ | ✅ |
| [Blocks trackers by default or by built-in setting](#priv-trackers) | ✅ | ✅ | — | ✅ | ✅ | ✅ | ✅ | ❔ |
| [Third-party cookies blocked or partitioned by default](#priv-cookies3p) | ✅ | 🟡 | 🟡 | 🟡 | ✅ | ✅ | ✅ | ❔ |
| [Anti-fingerprinting protection](#priv-fingerprint) | 🟡 | 🟡 | 🟡 | 🟡 | ✅ | ✅ | ✅ | ❔ |
| [HTTPS-first / HTTPS-only](#priv-https_first) | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ | ❔ |
| [Safe browsing / phishing protection](#priv-safe_browsing) | 🟡 | 🖼️ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| [DNS over HTTPS setting](#priv-secure_dns) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| [Delete data on exit](#priv-clear_on_exit) | ✅ | — | 🟡 | ✅ | 🟡 | ✅ | ✅ | ❔ |
| [Per-site permissions and global defaults](#priv-permissions) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Pop-up blocker](#priv-popups) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Report of blocked trackers etc.](#priv-report) | ✅ | 🟡 | — | 🟡 | ✅ | ✅ | 🟡 | ❔ |
| [One-click safety / privacy check](#priv-safety_check) | ✅ | — | ✅ | 🟡 | — | — | ❔ | ❔ |
| [Built-in VPN (free or paid)](#priv-vpn) | — | — | — | 🟡 | — | 🟡 | 🟡 | ❔ |
| [Tor private window](#priv-tor) | 🟡 | — | — | — | — | — | ✅ | ❔ |
| [Hides IP from trackers/sites](#priv-ip_protect) | 🟡 | — | — | 🟡 | ✅ | 🟡 | 🟡 | ❔ |
| [Proxy configured per profile](#priv-proxy_profile) | ✅ | ✅ | 🧩 | 🧩 | — | ✅ | — | ❔ |
| [Different user-agent/fingerprint identity per profile](#priv-identity_profile) | ✅ | ✅ | — | — | — | — | — | ❔ |
| [Masked email aliases](#priv-email_alias) | 🟡 | — | 🧩 | 🧩 | 🟡 | ✅ | ✅ | ❔ |
| [Process sandbox and site isolation](#priv-sandbox) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Telemetry off or user-controllable](#priv-telemetry) | ✅ | ✅ | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ |
| [Auto-hide or auto-reject cookie banners](#priv-cookie_banner) | ✅ | — | 🧩 | 🧩 | 🧩 | 🧩 | ✅ | ❔ |
| [Lock private tabs / profile / passwords with Touch ID etc.](#priv-lock) | ✅ | 🟡 | 🟡 | 🟡 | ✅ | 🟡 | 🟡 | ✅ |
| **Score** | **84** | **55** | **52** | **61** | **64** | **75** | **77** | **34** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="priv-adblock"></a>

### Built-in ad blocking

`priv.adblock`

- **Sid** ✅ Yes: Built-in Brave adblock-rust: EasyList, EasyPrivacy and uBO unbreak updated daily, per-site element hiding, global, profile and site switches ([`crates/engine-cef/src/shields.rs:47`](../../../crates/engine-cef/src/shields.rs#L47))
- **sid-browser** ✅ Yes: Built-in Shields (EasyList+uBlock Unbreak, Brave adblock engine). On by default, off per site (`crates/core/src/shields.rs:27`, `crates/core/src/shields.rs:90`)
- **Chrome** 🟡 Partial: Blocks only sites that violate ad quality standards (Better Ads). General blocking via MV3 extensions †
- **Edge** 🟡 Partial: Level of blocking sites with intrusive or deceptive ads. Blocking extensions are in the MV3 transition (target to disable MV2 by year end) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/08/07/moving-the-microsoft-edge-extensions-ecosystem-forward-with-manifest-version-3/>))
- **Safari** 🧩 Extension: No built-in ad blocker. Use App Store content blocker extensions ([support.apple.com](<https://support.apple.com/en-us/102343>))
- **Firefox** 🧩 Extension: No built-in blocking on desktop (adblock-rust in 149 is a hidden experiment). Supports uBlock Origin ([itsfoss.com](<https://itsfoss.com/news/firefox-ships-brave-adblock-engine/>))
- **Brave** ✅ Yes: Shields on by default (Rust adblock-rust, 75% memory reduction in 1.85) ([brave.com](<https://brave.com/privacy-updates/36-adblock-memory-reduction/>))
- **Aside** ✅ Yes: Built-in ad blocking (default filters turned on during setup), added recommended filter lists can be disabled individually ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="priv-trackers"></a>

### Blocks trackers by default or by built-in setting

`priv.trackers`

- **Sid** ✅ Yes: EasyPrivacy blocked by default (once the lists have been downloaded). Turn off per site in toolbar Shields, or entirely in settings ([`crates/desktop/src/chrome/popup/toolbar/shields.rs:13`](../../../crates/desktop/src/chrome/popup/toolbar/shields.rs#L13))
- **sid-browser** ✅ Yes: EasyPrivacy tracker blocking, per-page blocked count in the address bar panel. Off by default for identity-value profiles (`crates/core/src/shields.rs:31`, `apps/macos/Sources/App/Profiles/Profiles.swift:41@ff2938f8`)
- **Chrome** — No: No tracker blocklist feature. Substituted by the third-party cookie blocking setting and extensions †
- **Edge** ✅ Yes: Tracking prevention Balanced (default), Basic, and Strict ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Intelligent Tracking Prevention by default (cross-site tracking prevention) ([support.apple.com](<https://support.apple.com/guide/safari/toc>))
- **Firefox** ✅ Yes: Enhanced Tracking Protection by default. From 155, blocked count in the address bar (gradual, can be hidden) ([firefox.com](<https://www.firefox.com/en-US/firefox/155.0/releasenotes/>))
- **Brave** ✅ Yes: Shields blocks ads and trackers by default, per-site panel (new UI in 1.98) ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Aside** ❔ Unknown: Has ad filters, but the scope of tracker blocking and filter lists are not in public materials ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="priv-cookies3p"></a>

### Third-party cookies blocked or partitioned by default

`priv.cookies3p`

- **Sid** ✅ Yes: Block third-party cookies is on from the start: a new profile blocks them in every window, and a profile that already stored a choice keeps it. Settings > Privacy keeps the switch and the per-site exceptions; private and guest windows always block (2026-12-06, compiled, not run) ([`crates/browser-core/src/preferences.rs`](../../../crates/browser-core/src/preferences.rs), [`crates/desktop/src/pages/settings/privacy.rs`](../../../crates/desktop/src/pages/settings/privacy.rs))
- **sid-browser** 🟡 Partial: Third-party cookie blocking + exceptions selectable in Settings > Privacy. Allowed by default (`crates/core/src/pages/privacy.rs:88`, `apps/views/ui/shell/settings/privacy.js:151`)
- **Chrome** 🟡 Partial: Allowed by default in normal windows, blocked by default only in Incognito. 'Block third-party cookies' can be selected in settings †
- **Edge** 🟡 Partial: Not a full block by default (tracking prevention restricts known trackers). Block third-party cookies in settings ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Third-party cookies blocked by default †
- **Firefox** ✅ Yes: Total Cookie Protection isolates cross-site cookies (old option cleaned up in 153) ([firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>))
- **Brave** ✅ Yes: Third-party cookies blocked by default + storage partitioning † ([brave.com](<https://brave.com/blog/containers/>))
- **Aside** ❔ Unknown: Allow/Block all selectable in settings. The default is not in the docs ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="priv-fingerprint"></a>

### Anti-fingerprinting protection

`priv.fingerprint`

- **Sid** 🟡 Partial: Built, not run, and only in Sid's own CEF build: Settings > Privacy > Fingerprint protection (Off, Standard, Strong, per profile) with a random seed per profile that is never exported, imported, synced or used in private windows. The engine writes the level, seed and time zone into the profile's context, and 20 patches to CEF 158 (canvas, WebGL read-back and audio noise, core count, screen size, fonts, voices, time zone) read it. The patches were checked against the public Chromium and CEF sources and by tests of the tooling, but never compiled; on stock CEF the row says it needs Sid's own engine and has no control (2026-12-06) ([`crates/engine-cef/src/sid_engine.rs`](../../../crates/engine-cef/src/sid_engine.rs), [`packaging/cef-build/engine/`](../../../packaging/cef-build/engine/), [`docs/engine-patches.md`](../../engine-patches.md), [`progress/P-rust.md`](../progress/P-rust.md), [`progress/engine-patches.md`](../progress/engine-patches.md))
- **sid-browser** 🟡 Partial: No general fingerprinting defense; identity-value disguise profiles (own engine) substitute canvas, WebGL, audio etc. (`engine/README.md:18`)
- **Chrome** 🟡 Partial: Limited to User-Agent reduction. Reports conflict on the rollout status of Incognito fingerprinting script blocking (Script Blocking) ([mail-archive.com](<https://www.mail-archive.com/blink-dev@chromium.org/msg14163.html>))
- **Edge** 🟡 Partial: Tracking prevention restricts fingerprinting trackers using a blocklist †
- **Safari** ✅ Yes: From 26, advanced fingerprinting defense extended by default to all browsing. Stronger settings are default in Private ([9to5mac.com](<https://9to5mac.com/2025/07/29/with-ios-26-safari-will-counter-one-of-the-webs-most-invasive-tracking-methods/>))
- **Firefox** ✅ Yes: From 151, stronger fingerprinting defense in Standard protection (announced reduction in uniquely identifiable share: about 14% on average, about 49% on macOS) ([firefox.com](<https://www.firefox.com/en-US/firefox/151.0/releasenotes/>))
- **Brave** ✅ Yes: Fingerprint farbling by default; defense against WebGL/WebGPU GPU identification since 1.93 ([brave.com](<https://brave.com/privacy-updates/38-webgl-webgpu-fingerprinting-protections/>))
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-https_first"></a>

### HTTPS-first / HTTPS-only

`priv.https_first`

- **Sid** ✅ Yes: Always use HTTPS (off by default) asks every page but localhost for HTTPS first; when that fails, a bar warns that the site has no secure connection and offers Go Back or Continue Without HTTPS, which lets the site through over HTTP in that window until Sid quits (2026-12-04, compiled, not run) ([`crates/engine-cef/src/scheme/https.rs`](../../../crates/engine-cef/src/scheme/https.rs), [`crates/desktop/src/window/https_fallback.rs`](../../../crates/desktop/src/window/https_fallback.rs))
- **sid-browser** ✅ Yes: Secure connections warning: public internet/all connections. Off by default, per profile (`crates/core/src/pages/privacy.rs:76`, `apps/views/ui/shell/settings/privacy.js:186`)
- **Chrome** ✅ Yes: The 'Always use secure connections' HTTP warning for public sites is the default for everyone (announced 10-21). Private IPs and internal hosts excluded ([blog.google](<https://blog.google/security/chrome-now-warns-before-insecure-http-connections/>))
- **Edge** 🟡 Partial: Automatic HTTPS upgrade and secure connection settings. Whether strict mode is the default is unconfirmed †
- **Safari** ✅ Yes: HTTPS-first connections; optional setting warns before insecure connections ([support.apple.com](<https://support.apple.com/en-gw/102279>))
- **Firefox** ✅ Yes: HTTPS-First by default, HTTPS-Only Mode selectable †
- **Brave** ✅ Yes: HTTPS by Default upgrades, strict mode selectable † ([brave.com](<https://brave.com/privacy-updates/>))
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-safe_browsing"></a>

### Safe browsing / phishing protection

`priv.safe_browsing`

- **Sid** 🟡 Partial: CEF does not provide Chrome Safe Browsing, so Sid downloads two free lists once a day, URLhaus (malware) and OpenPhish (phishing), into a hashed list on this computer, and the check runs there. A main-frame navigation to a listed address stops at a `sid://warning` page with Back to safety and, per profile and in memory only, Visit this site anyway. Subresources, `sid:`, `about:`, `file:`, loopback and private hosts are never stopped, and nothing is stopped while no list is loaded. Settings > Privacy > Warn about dangerous sites (on by default, always on in private and guest windows) has a status line. Coverage is small. Google Safe Browsing is not used (its terms keep the API for non-commercial use); an optional Google Web Risk provider that takes the person's own API key, kept in the OS keychain, with only hash prefixes sent, is being added by the owner's agent (WP13, partial, not run, `docs/web-risk.md`). The feeds were never fetched here, abuse.ch may now ask for an Auth-Key for URLhaus, and the feeds' terms of use were not checked (2026-12-06, compiled, not run) ([`crates/browser-core/src/threats.rs`](../../../crates/browser-core/src/threats.rs), [`crates/engine-cef/src/threats.rs`](../../../crates/engine-cef/src/threats.rs), [`crates/desktop/src/pages/warning.rs`](../../../crates/desktop/src/pages/warning.rs), [`docs/web-risk.md`](../../web-risk.md))
- **sid-browser** 🖼️ UI only: Dangerous site warning UI exists but there is no service URL to receive the threat list (`crates/core/src/threats.rs:59`)
- **Chrome** ✅ Yes: Safe Browsing Standard/Enhanced protection, Gemini Nano on-device scam detection ([google.com](<https://www.google.com/chrome/ai-innovations/>))
- **Edge** ✅ Yes: SmartScreen + AI Scareware blocker. Notifications from blocked scam sites are automatically unsubscribed ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: Settings > Security > Fraudulent website warning (Google Safe Browsing etc.) †
- **Firefox** ✅ Yes: Blocks phishing and malicious sites; Safe Browsing V5 from 147 ([firefox.com](<https://www.firefox.com/en-US/firefox/147.0/releasenotes/>))
- **Brave** ✅ Yes: Safe Browsing protection (via a Brave proxy) †
- **Aside** 🟡 Partial: Privacy settings link to the Safe Browsing settings page. Protection level not disclosed ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="priv-secure_dns"></a>

### DNS over HTTPS setting

`priv.secure_dns`

- **Sid** ✅ Yes: Settings > Privacy: System/Off/Automatic/Cloudflare/Google/Quad9. For proxy profiles the proxy resolves names ([`crates/engine-cef/src/runtime/dns.rs:27`](../../../crates/engine-cef/src/runtime/dns.rs#L27))
- **sid-browser** ✅ Yes: Secure DNS provider/custom in Settings > Privacy (`apps/views/ui/shell/settings/privacy.js:195`)
- **Chrome** ✅ Yes: Settings > Privacy and security > Security > Secure DNS: automatic or a chosen provider †
- **Edge** ✅ Yes: Settings > choose a secure DNS provider †
- **Safari** — No: No DoH setting in Safari. Requires a macOS encrypted DNS profile or app †
- **Firefox** ✅ Yes: DNS over HTTPS in Settings > Privacy (default, increased, max, custom) †
- **Brave** ✅ Yes: Secure DNS (DoH) in settings †
- **Aside** ✅ Yes: Open browser DNS settings from the Advanced DNS item in privacy settings ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="priv-clear_on_exit"></a>

### Delete data on exit

`priv.clear_on_exit`

- **Sid** ✅ Yes: Settings > Privacy > Delete data when Sid quits (per profile): once Chromium has shut down, the profile's cookies and other site data, caches and visit history are deleted, its containers' too. Bookmarks, passwords, settings and open tabs stay (2026-12-04, compiled, not run) ([`crates/desktop/src/app/clear_on_exit.rs`](../../../crates/desktop/src/app/clear_on_exit.rs))
- **sid-browser** — No: No automatic clear-on-exit setting (substituted by private and guest windows) (`apps/views/ui/shell/settings/privacy.js`)
- **Chrome** 🟡 Partial: 'Delete site data when you close all windows' setting (cookies and site data). No automatic history deletion †
- **Edge** ✅ Yes: Setting 'Choose what to clear every time you close the browser' (policy ClearBrowsingDataOnExit) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** 🟡 Partial: Only 'Remove history items' auto-deletion after 1 day to 1 year. No delete-on-quit option †
- **Firefox** ✅ Yes: Delete cookies and data on close. From 154, per-site exceptions can be set while keeping tracking protection ([firefox.com](<https://www.firefox.com/en-US/firefox/154.0/releasenotes/>))
- **Brave** ✅ Yes: Delete on exit + delete when a site is closed (Forgetful Browsing) † ([brave.com](<https://brave.com/privacy-updates/>))
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-permissions"></a>

### Per-site permissions and global defaults

`priv.permissions`

- **Sid** ✅ Yes: Global defaults (Ask/Don't allow) + 13 types per site, app prompt on request. The address bar's site panel can also set Location, Camera, Microphone and Notifications per site ([`crates/desktop/src/pages/settings/content.rs:105`](../../../crates/desktop/src/pages/settings/content.rs#L105))
- **sid-browser** ✅ Yes: Site settings: camera, microphone, location, notifications etc., list of storage, zoom and mute for all sites (`apps/views/ui/shell/settings/content.js:63`)
- **Chrome** ✅ Yes: Settings > Site settings + address bar panel, allow location, camera, etc. just this once †
- **Edge** ✅ Yes: Per-site permissions and global defaults, Omnibox and settings UI unified in 156 ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: Settings > Websites: camera, microphone, location, notifications etc., per site plus defaults †
- **Firefox** ✅ Yes: Managed per permission and per site. 160: 'Never allow' for repeated requests such as mailto ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** ✅ Yes: Per-site permissions and global defaults, origin shown in the permission panel, Local Network Access ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Site permission settings and Page Info bubble. Agent tool permissions are a separate Allow/Ask/Deny ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="priv-popups"></a>

### Pop-up blocker

`priv.popups`

- **Sid** ✅ Yes: Blocked by default (new tabs only on user gesture or for allowed sites). On macOS an allowed popup to a web or blank page becomes a tab right after its opener and keeps `window.opener` (2026-12-04, compiled, not run); on Windows and Linux the opener is still severed ([`crates/engine-cef/src/client.rs:224`](../../../crates/engine-cef/src/client.rs#L224), [`crates/engine-cef/src/popups.rs`](../../../crates/engine-cef/src/popups.rs))
- **sid-browser** ✅ Yes: Popups without user action are blocked; allow in site settings Pop-ups and redirects. No block notification UI found (`apps/macos/Sources/Chromium/ChromiumBrowserView.mm:4855@ff2938f8`, `apps/views/ui/shell/settings/content.js:63`)
- **Chrome** ✅ Yes: Pop-ups and redirects blocked by default, exceptions allowed from the address bar icon †
- **Edge** ✅ Yes: Pop-up and redirect blocking †
- **Safari** ✅ Yes: Pop-ups blocked by default, allow per site ([support.apple.com](<https://support.apple.com/guide/safari/toc>))
- **Firefox** ✅ Yes: Pop-ups blocked by default, allow per site †
- **Brave** ✅ Yes: Pop-up blocking †
- **Aside** ✅ Yes: Presumed inherited from Chromium pop-up blocking †

<a id="priv-report"></a>

### Report of blocked trackers etc.

`priv.report`

- **Sid** ✅ Yes: The blocker keeps each profile's requests, requests stopped and stopped hosts by day (90 days, 40 hosts a day) in `Shields/report-<id>.json`, adding the tally of the profile's pages every 30 seconds; private and guest pages add nothing. Settings > Privacy > blocking shows today, 7 and 30 days, a 14-day bar chart, the most stopped hosts and Clear Report. The Shields card still shows the current page's count (2026-12-06, compiled, not run) ([`crates/browser-core/src/shield_report.rs`](../../../crates/browser-core/src/shield_report.rs), [`crates/engine-cef/src/shields/tally.rs`](../../../crates/engine-cef/src/shields/tally.rs), [`crates/desktop/src/pages/settings/shields.rs`](../../../crates/desktop/src/pages/settings/shields.rs))
- **sid-browser** 🟡 Partial: Only per-page blocked/request counts in the address bar Shields panel. No period aggregate report (`apps/macos/Sources/App/Privacy/Shields.swift:37@ff2938f8`)
- **Chrome** — No: No blocked tracker report (only the privacy guide) †
- **Edge** 🟡 Partial: Check blocked trackers on the tracking prevention screen in settings †
- **Safari** ✅ Yes: Privacy Report: summary of blocked trackers (Start Page, toolbar) ([support.apple.com](<https://support.apple.com/guide/safari/customize-your-start-page-ibrw01514823/27.0/mac/27>))
- **Firefox** ✅ Yes: Blocking statistics on the about:protections dashboard †
- **Brave** 🟡 Partial: Blocking statistics shown on the new tab page. Detailed reporting is limited †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-safety_check"></a>

### One-click safety / privacy check

`priv.safety_check`

- **Sid** ✅ Yes: A safety check heads Settings > Privacy: ad and tracker blocking, third-party cookies, HTTPS, saved sign-ins with a weak, reused or breached password (the existing local judgement) and sites given the camera, microphone or location for good. Each row shows a tick, or the button that fixes it or leads to it, and is read from the profile's settings on the spot (2026-12-06, compiled, not run) ([`crates/desktop/src/pages/settings/safety_check.rs`](../../../crates/desktop/src/pages/settings/safety_check.rs))
- **sid-browser** — No: No Chrome-style safety check. Only password check (reused, weak)
- **Chrome** ✅ Yes: Safety Check runs automatically: breached passwords, risky extensions, revoking permissions of unused sites †
- **Edge** 🟡 Partial: Password health check and browser security guidance. The performance detector is being retired (announced in 158) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** — No: No one-click safety check. Security recommendations in Passwords partly substitute †
- **Firefox** — No: No one-click safety check (spread across the dashboard and breach alerts) †
- **Brave** ❔ Unknown: A one-click safety check screen could not be confirmed †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-vpn"></a>

### Built-in VPN (free or paid)

`priv.vpn`

- **Sid** — No: Not required: owner decision, 2026-12-06
- **sid-browser** — No: No VPN (substituted by per-profile proxies)
- **Chrome** — No: No built-in VPN †
- **Edge** 🟡 Partial: Edge Secure Network: personal MS account, 5GB free per month, region restrictions, unavailable on managed devices ([explore.microsoft.com](<https://explore.microsoft.com/en-us/edge/features/edge-secure-network-vpn>))
- **Safari** — No: No built-in VPN. Private Relay is not a VPN but a dual relay for Safari (iCloud+) ([support.apple.com](<https://support.apple.com/en-us/102602>))
- **Firefox** 🟡 Partial: Free built-in VPN (browser traffic only, 50GB per month, unlimited until 2027-01-31). Account required, gradual by region, Korea uncertain ([firefox.com](<https://www.firefox.com/en-US/landing/vpn/>))
- **Brave** 🟡 Partial: Built-in Brave VPN (paid $9.99/month or $99.99/year, up to 10 devices). macOS, Windows, iOS, Android; Linux planned ([brave.com](<https://brave.com/firewall-vpn/>))
- **Aside** ❔ Unknown: No mention of a VPN †

<a id="priv-tor"></a>

### Tor private window

`priv.tor`

- **Sid** 🟡 Partial: Built, not run: File > New Tor Window opens a private window whose pages go through a `tor` that Sid starts (its own copy, `PATH`, Homebrew or a Tor Browser folder, or a download that Settings > Tor Window offers after a question and checks against the Tor Project's pinned signing key and signed hash list). One Tor serves all Tor windows and stops with the last; Chromium sends every name to Tor's SOCKS port, WebRTC is limited to proxied UDP, there is no QUIC, history, saved passwords, cards, extensions, AI or translation, and a bar says this is not Tor Browser (no fingerprint defences, no per-site circuits). The `tor-host` crate has 48 tests; nothing was run, and the bundle's macOS binary may need a signature to start (2026-12-06) ([`crates/tor-host/`](../../../crates/tor-host/), [`crates/desktop/src/app/tor.rs`](../../../crates/desktop/src/app/tor.rs), [`crates/desktop/src/window/tor.rs`](../../../crates/desktop/src/window/tor.rs), [`progress/G2.md`](../progress/G2.md))
- **sid-browser** — No: No Tor window
- **Chrome** — No: No Tor window †
- **Edge** — No: No Tor window †
- **Safari** — No: No Tor window †
- **Firefox** — No: No Tor window †
- **Brave** ✅ Yes: Private window with Tor. Widevine disabled in Tor windows (1.96) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ❔ Unknown: No mention of Tor windows †

<a id="priv-ip_protect"></a>

### Hides IP from trackers/sites

`priv.ip_protect`

- **Sid** 🟡 Partial: Built, not run, and no relay runs anywhere yet. The `sid-relay` service (an authenticated HTTPS forward proxy that takes the account's access token, refuses private and metadata addresses, limits each account, keeps counters only and no destination in any log; 105 tests) is written in `sid-server`. In the app the local proxy relay gained an upstream for it and Settings gets the modes Off, Trackers only and All traffic of a profile, with token renewal and a choice of failing open or closed: the owner's agent's WP6, partial, not run, still being integrated on 2026-12-06. A single hop: the operator sees both the address and the destination; blind tokens and a second hop are not built. IP protection and a profile's own proxy exclude each other ([`crates/desktop/src/app/ip_protection.rs`](../../../crates/desktop/src/app/ip_protection.rs), [`crates/proxy-relay/src/sid.rs`](../../../crates/proxy-relay/src/sid.rs), [`progress/server-services.md`](../progress/server-services.md), [`progress/server-wiring.md`](../progress/server-wiring.md))
- **sid-browser** — No: No IP hiding relay. Only possible to assign a proxy you obtained yourself to a profile
- **Chrome** — No: Incognito IP Protection was announced as discontinued during the 2025-10 Privacy Sandbox cleanup ([webmasterid.com](<https://webmasterid.com/privacy-analytics/ip-protection-in-chrome>))
- **Edge** 🟡 Partial: Secure Network 'Private IP': reroutes only traffic to known trackers (gradual rollout in 146) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Setting to hide IP from trackers (free) + iCloud+ Private Relay (paid, not supported in some countries) ([support.apple.com](<https://support.apple.com/en-us/102602>))
- **Firefox** 🟡 Partial: Hide IP with the built-in VPN (limited regions). Per-site always on/off rules from 161, location selection in 151 (gradual) ([firefox.com](<https://www.firefox.com/en-US/blog/firefox-161-updates/>))
- **Brave** 🟡 Partial: Hide IP with a Tor window (free) or VPN (paid). No relay for normal windows †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-proxy_profile"></a>

### Proxy configured per profile

`priv.proxy_profile`

- **Sid** ✅ Yes: Per-profile HTTP/HTTPS/SOCKS5 (authenticated) proxy: local relay, loading blocked on failure, exit IP and country check. Page translation goes through the relay too since 2026-12-04 (compiled, not run) ([`crates/desktop/src/app/proxy.rs:247`](../../../crates/desktop/src/app/proxy.rs#L247))
- **sid-browser** ✅ Yes: Assign per-profile proxy (HTTP/SOCKS), local relay (`apps/macos/Sources/App/Privacy/Proxy.swift:9@ff2938f8`)
- **Chrome** 🧩 Extension: No per-profile proxy setting (uses the OS proxy). Possible with a proxy extension †
- **Edge** 🧩 Extension: No per-profile proxy setting (OS settings or extensions) †
- **Safari** — No: No per-profile proxy (macOS network settings used in common) †
- **Firefox** ✅ Yes: Proxy in Network Settings is stored per profile †
- **Brave** — No: No per-profile proxy setting (system proxy/extension) †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-identity_profile"></a>

### Different user-agent/fingerprint identity per profile

`priv.identity_profile`

- **Sid** ✅ Yes: Each profile has its own proxy, and Settings > Privacy > Browser identity: the browser its pages are told they run in (Chrome or Firefox on Windows, Chrome or Safari on a Mac, Safari on an iPhone, or a custom user agent) in every request header and to scripts, and the time zone scripts see. Canvas, font and audio noise come from Fingerprint protection above, in Sid's own CEF build only. The presets name Chrome 158 since 2026-12-06 and a stored preset of an older Chrome moves to the new one when the profile loads (2026-12-04 and 2026-12-06, compiled, not run) ([`crates/engine-cef/src/runtime/preferences.rs`](../../../crates/engine-cef/src/runtime/preferences.rs), [`crates/engine-cef/src/scheme/shields.rs`](../../../crates/engine-cef/src/scheme/shields.rs))
- **sid-browser** ✅ Yes: Per-profile disguise of timezone, language, CPU, screen, canvas, WebGL, fonts and UA (requires own engine) (`engine/README.md:18`)
- **Chrome** — No: No per-profile separation of UA or fingerprint (DevTools UA override is temporary) †
- **Edge** — No: No per-profile separation of browser identifiers †
- **Safari** — No: Profiles separate data only; UA and fingerprint identifiers are the same †
- **Firefox** — No: No settings UI for per-profile UA or fingerprint values †
- **Brave** — No: No feature to set per-profile UA or fingerprint identifiers (farbling randomizes automatically) †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-email_alias"></a>

### Masked email aliases

`priv.email_alias`

- **Sid** 🟡 Partial: Built, not run: the `sid-alias` service (an HTTP API plus an SMTP server that forwards through an outbound mail relay with the sender rewritten so DMARC passes, sends replies back through the alias without the real address, removes tracking pixels, limits each alias and account, encrypts the real address at rest and stores no mail; 103 tests) is written in `sid-server`. The owner's agent is adding the client: a scoped alias client, a Settings page to verify the real address and to make, switch off and delete aliases, and an alias suggestion on email fields and in their context menu (WP4, partial, not run, still being integrated on 2026-12-06). Mail passes through the operator's server in transit. No real mail domain or outbound relay was ever used ([`crates/desktop/src/services/alias.rs`](../../../crates/desktop/src/services/alias.rs), [`crates/desktop/src/window/settings/aliases.rs`](../../../crates/desktop/src/window/settings/aliases.rs), [`progress/server-services.md`](../progress/server-services.md), [`progress/server-wiring.md`](../progress/server-wiring.md))
- **sid-browser** — No: No email aliases
- **Chrome** 🧩 Extension: No built-in email alias. Extensions such as addy.io or iCloud required †
- **Edge** 🧩 Extension: No built-in email alias (extensions or external services) †
- **Safari** 🟡 Partial: Hide My Email: create aliases on sign-up forms (paid, iCloud+) †
- **Firefox** ✅ Yes: Firefox Relay email masks (50 free). Phone masks in the US and Canada only ([firefox.com](<https://www.firefox.com/en-US/blog/free-firefox-cybersecurity-features/>))
- **Brave** ✅ Yes: Email Aliases: 20 free on desktop 1.99.41+ (expanded 12-03), Brave Account required ([brave.com](<https://brave.com/privacy-updates/41-email-aliases-limit-bump/>))
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-sandbox"></a>

### Process sandbox and site isolation

`priv.sandbox`

- **Sid** ✅ Yes: Keeps the Chromium process sandbox (macOS helper, Windows broker) ([`crates/engine-cef/src/runtime/startup.rs:37`](../../../crates/engine-cef/src/runtime/startup.rs#L37))
- **sid-browser** ✅ Yes: Keeps the Chromium process sandbox (no_sandbox=false) (`apps/macos/Sources/Chromium/ChromiumEngine.mm:842@ff2938f8`)
- **Chrome** ✅ Yes: Renderer sandbox and Site Isolation by default †
- **Edge** ✅ Yes: Chromium sandbox and site isolation, Enhanced security mode †
- **Safari** ✅ Yes: Per-tab WebContent process sandbox (scope of full site isolation not confirmed) †
- **Firefox** ✅ Yes: Fission site isolation + process sandbox †
- **Brave** ✅ Yes: Chromium sandbox and site isolation †
- **Aside** ✅ Yes: Chromium-based + OS sandbox for agent commands (files, network). Confirms before lifting it ([docs.aside.com](<https://docs.aside.com/help/security.md>))

<a id="priv-telemetry"></a>

### Telemetry off or user-controllable

`priv.telemetry`

- **Sid** ✅ Yes: No analytics or remote collection. Outbound traffic is AI, translation, suggestions, blocklists, updates and proxy checks, plus what the person turns on: account sync, the IP protection relay, email aliases and crash reports (a minidump with the product, version and system; off until the person answers Send once, Always send or Never send, and never from a launch that opened a private or guest window; built, not run, 2026-12-06) ([`crates/desktop/src/lib.rs`](../../../crates/desktop/src/lib.rs))
- **sid-browser** ✅ Yes: No own analytics or remote collection code. no-pings, domain reliability and field trial turned off (`apps/macos/Sources/Chromium/ChromiumEngine.mm:347@ff2938f8`)
- **Chrome** 🟡 Partial: Usage statistics and crash reports can be turned off. Service communication such as Safe Browsing is set separately †
- **Edge** 🟡 Partial: Optional diagnostic data can be turned off; required diagnostic data remains †
- **Safari** ✅ Yes: Turn off macOS analytics sharing; the ad effectiveness measurement setting can also be turned off †
- **Firefox** ✅ Yes: Setting to turn off data collection. 148: remote improvements are chosen separately even with telemetry off ([firefox.com](<https://www.firefox.com/en-US/firefox/148.0/releasenotes/>))
- **Brave** ✅ Yes: Daily usage ping, crash reports and P3A can be turned off; removed in Origin ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Aside** ✅ Yes: Controlled by the Analytics sharing setting. Default is on ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="priv-cookie_banner"></a>

### Auto-hide or auto-reject cookie banners

`priv.cookie_banner`

- **Sid** ✅ Yes: The ad blocker also subscribes uBlock Origin's "Cookie notices" list beside its other lists, and hides the elements and stops the requests that list names. A list file that is missing is fetched at once, so an updated app does not wait a day. The engine ignores scriptlets, so a banner that locks scrolling may stay locked once hidden: Shields off for the site is the way out. The list was not fetched here (2026-12-06, compiled, not run) ([`crates/engine-cef/src/shields/lists.rs`](../../../crates/engine-cef/src/shields/lists.rs))
- **sid-browser** — No: No automatic cookie banner handling (no cookie list among filter lists) (`crates/core/src/shields.rs:27`)
- **Chrome** 🧩 Extension: No automatic cookie banner rejection (extension required) †
- **Edge** 🧩 Extension: No feature for automatically rejecting cookie banners confirmed (extension required) †
- **Safari** 🧩 Extension: No automatic rejection. Content blocker extension, or hide manually with Distraction Control ([support.apple.com](<https://support.apple.com/en-us/120682>))
- **Firefox** 🧩 Extension: Built-in Cookie Banner Blocker discontinued; support document points to uBlock Origin filters ([support.mozilla.org](<https://support.mozilla.org/ja/kb/cookie-banner-reduction>))
- **Brave** ✅ Yes: Cookie consent banner blocking (rules collected automatically by Cookiecrumbler) ([brave.com](<https://brave.com/privacy-updates/>))
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="priv-lock"></a>

### Lock private tabs / profile / passwords with Touch ID etc.

`priv.lock`

- **Sid** ✅ Yes: Lock private windows (Settings > Privacy, macOS, off by default): once Sid is in the background, private windows hide their tabs, toolbar and pages until Touch ID or the Mac password unlocks them. Showing, copying or exporting saved passwords and filling a saved card also ask first (2026-12-04, compiled, not run) ([`crates/desktop/src/window/private_lock.rs`](../../../crates/desktop/src/window/private_lock.rs), [`crates/desktop/src/private_data/presence.rs`](../../../crates/desktop/src/private_data/presence.rs))
- **sid-browser** 🟡 Partial: Touch ID before viewing, copying or exporting saved passwords and cards. No private or profile lock (`apps/macos/Sources/App/Profiles/OwnerCheck.swift:12@ff2938f8`)
- **Chrome** 🟡 Partial: Touch ID confirmation possible for viewing and filling passwords. No biometric lock for desktop Incognito windows or profiles †
- **Edge** 🟡 Partial: Device authentication (Touch ID/Windows Hello) for password autofill. The custom primary password was retired (06-04) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Privacy > Touch ID/password lock for Private windows. Locks automatically when the screen locks. Passwords also use Touch ID ([support.apple.com](<https://support.apple.com/105028>))
- **Firefox** 🟡 Partial: macOS authentication/Primary Password to view saved passwords. No Private tab lock on desktop †
- **Brave** 🟡 Partial: OS authentication to view saved passwords. No private window lock on desktop †
- **Aside** ✅ Yes: Unlock Vault with Touch ID/Windows Hello or a Vault password. Local data password gate ([docs.aside.com](<https://docs.aside.com/help/password-manager.md>))

# Accessibility and language

[← Guide](../README.md)

8 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Caret browsing](#a11y-caret) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| [Live captions for audio/video](#a11y-live_caption) | — | 🟡 | ✅ | ❔ | ✅ | — | ❔ | ❔ |
| [Highlight focused object](#a11y-focus) | ✅ | — | ✅ | ✅ | ✅ | ❔ | ❔ | ❔ |
| [Minimum font size](#a11y-min_font) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Spell check with custom dictionary](#a11y-spellcheck) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Automatic image descriptions / alt text](#a11y-image_desc) | ✅ | — | ✅ | ✅ | 🟡 | 🟡 | ❔ | ❔ |
| [Browser UI and pages exposed to screen readers](#a11y-screen_reader) | ❔ | ❔ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Respects or offers reduced motion](#a11y-reduced_motion) | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ❔ |
| **Score** | **75** | **50** | **100** | **88** | **81** | **69** | **63** | **50** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="a11y-caret"></a>

### Caret browsing

`a11y.caret`

- **Sid** ✅ Yes: F7 or Settings > Accessibility ([`crates/engine-cef/src/runtime/preferences.rs:102`](../../../crates/engine-cef/src/runtime/preferences.rs#L102))
- **sid-browser** ✅ Yes: F7 caret browsing (`apps/macos/Sources/App/App/SidBrowserApp.swift:194@ff2938f8`)
- **Chrome** ✅ Yes: F7 caret browsing †
- **Edge** ✅ Yes: F7 caret browsing (including PDFs) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-pdf>))
- **Safari** — No: No caret browsing setting †
- **Firefox** ✅ Yes: F7 Caret Browsing †
- **Brave** ✅ Yes: F7 caret browsing †
- **Aside** ✅ Yes: Presumed inherited from Chromium caret browsing (F7) †

<a id="a11y-live_caption"></a>

### Live captions for audio/video

`a11y.live_caption`

- **Sid** — No: Only a link to the system caption settings ([`crates/desktop/src/pages/settings/accessibility.rs:9`](../../../crates/desktop/src/pages/settings/accessibility.rs#L9))
- **sid-browser** 🟡 Partial: No captions of its own. Opens macOS Live Captions settings (`apps/views/ui/shell/settings/accessibility.js:31`)
- **Chrome** ✅ Yes: Settings > Accessibility > Live Caption (on-device processing, limited supported languages) †
- **Edge** ❔ Unknown: Whether native live captions are provided on desktop (especially macOS) is unconfirmed. Real-time video translation was retired ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: macOS Live Captions (system, supports Korean) also captions Safari audio ([apple.com](<https://www.apple.com/macos/feature-availability/>))
- **Firefox** — No: No built-in live captions. The speech recognition API in 160 is for web apps ([techenclave.com](<https://techenclave.com/news/items/firefox-160-adds-on-device-speech-recognition-on-desktop>))
- **Brave** ❔ Unknown: Whether Live Caption is provided is not confirmed †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="a11y-focus"></a>

### Highlight focused object

`a11y.focus`

- **Sid** ✅ Yes: Settings > Accessibility > Highlight the focused object: a ring around the link, button or field that has the keyboard, on pages that open afterward. Sid's own controls keep their own focus look (2026-12-04, compiled, not run) ([`crates/engine-cef/src/page_styles.rs`](../../../crates/engine-cef/src/page_styles.rs))
- **sid-browser** — No: No focus highlight setting (`apps/views/ui/shell/settings/accessibility.js`)
- **Chrome** ✅ Yes: Settings > Accessibility > highlight the focused object †
- **Edge** ✅ Yes: Focus highlighting in accessibility settings †
- **Safari** ✅ Yes: Advanced > press Tab to highlight each item on a webpage, macOS focus indicator †
- **Firefox** ❔ Unknown: A separate focus highlight setting could not be confirmed †
- **Brave** ❔ Unknown: Could not be confirmed in this research †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="a11y-min_font"></a>

### Minimum font size

`a11y.min_font`

- **Sid** ✅ Yes: Settings > Appearance fonts: minimum font size 0–24 ([`crates/desktop/src/pages/settings/display.rs`](../../../crates/desktop/src/pages/settings/display.rs))
- **sid-browser** ✅ Yes: Settings > Appearance minimum font size (`apps/views/ui/shell/settings/appearance.js:218`)
- **Chrome** ✅ Yes: Minimum font size in font settings †
- **Edge** ✅ Yes: Minimum font size in font settings †
- **Safari** ✅ Yes: Advanced > never use font sizes smaller than the set size †
- **Firefox** ✅ Yes: Minimum font size in Fonts > Advanced †
- **Brave** ✅ Yes: Minimum size in font settings †
- **Aside** ✅ Yes: Presumed inherited from the minimum size in Chromium font settings †

<a id="a11y-spellcheck"></a>

### Spell check with custom dictionary

`a11y.spellcheck`

- **Sid** ✅ Yes: Chromium spellcheck + languages and user words; Sid's own right-click menu now shows up to five suggestions for a misspelled word and Add to Dictionary (2026-12-04, compiled, not run) ([`crates/engine-cef/src/runtime/preferences.rs:110`](../../../crates/engine-cef/src/runtime/preferences.rs#L110))
- **sid-browser** ✅ Yes: Settings > Languages spellcheck on/off, manage the list of words learned by the Mac (`apps/views/ui/shell/settings/languages.js:132`)
- **Chrome** ✅ Yes: Basic/Enhanced spell check, custom dictionary editing †
- **Edge** ✅ Yes: Spell check (Basic/Microsoft Editor), custom dictionary †
- **Safari** ✅ Yes: macOS spelling and grammar check, user dictionary via Learn Spelling †
- **Firefox** ✅ Yes: Spell check and add to dictionary. 152 expands built-in dictionary languages (Korean is not in the added list) ([firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>))
- **Brave** ✅ Yes: Spell check and user dictionary †
- **Aside** ✅ Yes: Presumed inherited from Chromium spell check †

<a id="a11y-image_desc"></a>

### Automatic image descriptions / alt text

`a11y.image_desc`

- **Sid** ✅ Yes: Right-click an image > Describe Image: what shows of the picture is captured and the agent describes it in the panel (what it shows, its text, its purpose), with the page's alt text as a hint. On request only, with AI on; no automatic descriptions for every unlabeled image (2026-12-04, compiled, not run) ([`crates/desktop/src/window/describe_image.rs`](../../../crates/desktop/src/window/describe_image.rs))
- **sid-browser** — No: No image description generation (asking the agent is possible)
- **Chrome** ✅ Yes: Option to get image descriptions from Google for screen readers †
- **Edge** ✅ Yes: Option to generate image descriptions for screen readers †
- **Safari** 🟡 Partial: Not a Safari feature of its own. Relies on VoiceOver image descriptions †
- **Firefox** 🟡 Partial: On-device AI suggests alt text for images inserted into PDFs (not web images in general) ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/firefox-ai-controls>))
- **Brave** ❔ Unknown: Could not be confirmed in this research †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="a11y-screen_reader"></a>

### Browser UI and pages exposed to screen readers

`a11y.screen_reader`

- **Sid** ❔ Unknown: GPUI's own UI is known to have a weak accessibility tree. Exposure of web pages is unverified †
- **sid-browser** ❔ Unknown: Only some SwiftUI chrome labels. No code to enable VoiceOver for CEF web content; needs verification by execution † (`apps/macos/Sources/Chromium/ChromiumEngine.mm:41@ff2938f8`)
- **Chrome** ✅ Yes: Supports screen readers such as VoiceOver †
- **Edge** ✅ Yes: VoiceOver and NVDA support, also supported in the PDF reader ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-pdf>))
- **Safari** ✅ Yes: VoiceOver support (27.2 fixes duplicate aria-live reading and more) ([developer.apple.com](<https://developer.apple.com/documentation/safari-release-notes/safari-27_2-release-notes.md>))
- **Firefox** ✅ Yes: Supports VoiceOver etc.; PDF math accessibility improved in 148 and 160 ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** ✅ Yes: Chromium accessibility †
- **Aside** ✅ Yes: Based on Chromium accessibility (fix records for assistive technology crashes) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="a11y-reduced_motion"></a>

### Respects or offers reduced motion

`a11y.reduced_motion`

- **Sid** ✅ Yes: Sid's own interface follows macOS Reduce motion and a Reduce motion switch in Settings > Accessibility: the agent panel and tabs take their place without sliding and the start page does not spin (fades stay). Settings pages and the agent cursor honor prefers-reduced-motion (2026-12-04, compiled, not run) ([`crates/desktop/src/chrome/motion.rs`](../../../crates/desktop/src/chrome/motion.rs), [`crates/desktop/src/pages/settings.css:131`](../../../crates/desktop/src/pages/settings.css#L131))
- **sid-browser** 🟡 Partial: Start page and Sid mode honor macOS Reduce Motion. Native chrome in general unverified (`apps/macos/Sources/App/Web/SidModeHost.swift:21@ff2938f8`, `apps/views/ui/shell/start.html:336`)
- **Chrome** ✅ Yes: Follows the OS reduce motion setting and passes prefers-reduced-motion to the web †
- **Edge** ✅ Yes: Honors the OS reduce motion setting †
- **Safari** ✅ Yes: macOS Reduce Motion applied to web (prefers-reduced-motion) and UI †
- **Firefox** ✅ Yes: Reflects the OS reduce motion setting †
- **Brave** ✅ Yes: Respects the OS reduce motion setting †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

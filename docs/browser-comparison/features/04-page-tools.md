# Page tools

[← Guide](../README.md)

25 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Long-press or right-click Back/Forward list](#page-history_menu) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Hard reload](#page-hard_reload) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Home button / homepage](#page-home) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❔ |
| [Page zoom remembered per site](#page-zoom) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Find in page](#page-find) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Reader mode](#page-reader) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❔ |
| [Built-in full-page translation](#page-translate) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Translate selected text](#page-translate_selection) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ |
| [Read page aloud (TTS)](#page-read_aloud) | 🟡 | 🟡 | 🟡 | ✅ | 🟡 | 🟡 | 🟡 | ❔ |
| [Capture visible area / region / full page from the browser](#page-screenshot) | ✅ | 🟡 | 🟡 | ✅ | 🟡 | ✅ | ✅ | ✅ |
| [Built-in PDF viewer](#page-pdf_view) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Annotate / fill / sign PDF](#page-pdf_edit) | ❔ | ❔ | ✅ | ✅ | 🟡 | ✅ | ❔ | ❔ |
| [Print and save as PDF](#page-print) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Save page to disk](#page-save) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Force dark appearance on web content](#page-force_dark) | 🟡 | — | 🟡 | 🟡 | 🟡 | 🧩 | 🟡 | ✅ |
| [Copy link to highlighted text](#page-text_fragment) | ✅ | ✅ | ✅ | ✅ | ✅ | ❔ | ✅ | ✅ |
| [Link / image / selection / media / field context menus](#page-context_menu) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Visual search on an image or region](#page-visual_search) | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ❔ | ✅ |
| [Install a site as an app / web app](#page-web_apps) | 🟡 | — | ✅ | ✅ | ✅ | — | ✅ | ❔ |
| [Preview a link without leaving the page](#page-link_preview) | ✅ | — | 🟡 | ❔ | ✅ | ✅ | ❔ | — |
| [Picture-in-picture video](#page-pip) | ❔ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Control media playing in any tab from one place](#page-media_hub) | ✅ | ✅ | ✅ | ✅ | 🟡 | 🟡 | ✅ | ✅ |
| [Highlight / annotate pages or take notes in browser](#page-annotate) | 🟡 | — | 🧩 | 🧩 | ✅ | 🟡 | — | ❔ |
| [Hide chosen page elements (distraction control / element picker)](#page-hide_elements) | ✅ | 🟡 | 🧩 | 🟡 | ✅ | 🧩 | ✅ | ❔ |
| [Block or limit autoplaying video/audio](#page-autoplay) | ✅ | — | 🟡 | ✅ | ✅ | ✅ | ✅ | ❔ |
| **Score** | **84** | **70** | **86** | **90** | **90** | **80** | **78** | **64** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="page-history_menu"></a>

### Long-press or right-click Back/Forward list

`page.history_menu`

- **Sid** ✅ Yes: Long press or right click on Back or Forward lists up to 12 pages that way (DevTools `Page.getNavigationHistory`) and Show Full History (2026-12-04, compiled, not run) ([`crates/desktop/src/window/navigation_lists.rs`](../../../crates/desktop/src/window/navigation_lists.rs))
- **sid-browser** ✅ Yes: Long press or right-click back/forward buttons for the history list (DevTools getNavigationHistory) (`apps/macos/Sources/App/Browser/BrowserModel.swift:317@ff2938f8`)
- **Chrome** ✅ Yes: Long-press or right-click the Back/Forward buttons for the visit list †
- **Edge** ✅ Yes: Long-press or right-click Back/Forward for the visit list †
- **Safari** ✅ Yes: Long-press or right-click the back/forward button for the visited list †
- **Firefox** ✅ Yes: Right-click or long-press the back/forward button †
- **Brave** ✅ Yes: Long-press list on back/forward †
- **Aside** ✅ Yes: Presumed inherited from the Chromium back/forward long-press list †

<a id="page-hard_reload"></a>

### Hard reload

`page.hard_reload`

- **Sid** ✅ Yes: ⇧⌘R (Ctrl+F5 or Shift+F5 on Windows and Linux) and Navigate ▸ Reload Ignoring Cache reload without the cache (2026-12-04, compiled, not run) ([`crates/desktop/src/window/shortcuts.rs`](../../../crates/desktop/src/window/shortcuts.rs))
- **sid-browser** ✅ Yes: ⇧⌘R cache-bypassing reload, stop (`apps/macos/Sources/App/App/SidBrowserApp.swift:180@ff2938f8`)
- **Chrome** ✅ Yes: ⌘⇧R. With DevTools open, long-press reload to empty the cache †
- **Edge** ✅ Yes: ⌘⇧R refresh ignoring cache †
- **Safari** ✅ Yes: ⌥⌘R(Reload Page From Origin) †
- **Firefox** ✅ Yes: ⇧⌘R or ⇧-click reload; from 154 also refreshes the favicon cache ([firefox.com](<https://www.firefox.com/en-US/firefox/154.0/releasenotes/>))
- **Brave** ✅ Yes: Cmd/Ctrl+Shift+R †
- **Aside** ✅ Yes: Presumed inherited from Chromium hard reload †

<a id="page-home"></a>

### Home button / homepage

`page.home`

- **Sid** ✅ Yes: Home button (shown via Settings > Appearance) and homepage URL ([`crates/desktop/src/window/navigation.rs:165`](../../../crates/desktop/src/window/navigation.rs#L165))
- **sid-browser** ✅ Yes: Settings > Appearance Show home button (Start Page or specified URL), ⇧⌘H (`apps/views/ui/shell/settings/appearance.js:172`)
- **Chrome** ✅ Yes: Settings > Appearance > Show home button, new tab or a specified URL †
- **Edge** ✅ Yes: Show the home button and set a URL in settings †
- **Safari** ✅ Yes: Settings > General > Homepage; add a home button with Customize Toolbar ([support.apple.com](<https://support.apple.com/guide/safari/toc>))
- **Firefox** ✅ Yes: Add a home button and set the homepage †
- **Brave** ✅ Yes: Home button and homepage setting (hidden by default) †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="page-zoom"></a>

### Page zoom remembered per site

`page.zoom`

- **Sid** ✅ Yes: ⌘+/−/0, ⋯ menu. 25–500%, saved per site ([`crates/engine-cef/src/runtime/preferences.rs:55`](../../../crates/engine-cef/src/runtime/preferences.rs#L55))
- **sid-browser** ✅ Yes: 25–500%, remembered per site, default zoom, list management (`apps/macos/Sources/App/App/SidBrowserApp.swift:187@ff2938f8`)
- **Chrome** ✅ Yes: ⌘+/⌘−, zoom remembered per site, default zoom setting †
- **Edge** ✅ Yes: Zoom remembered per site †
- **Safari** ✅ Yes: ⌘+/⌘-, zoom remembered per site (Settings > Websites > Page Zoom) †
- **Firefox** ✅ Yes: Zoom remembered per site; finer steps in 152 ([firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>))
- **Brave** ✅ Yes: Per-site zoom is remembered †
- **Aside** ✅ Yes: Presumed inherited from Chromium per-site zoom memory †

<a id="page-find"></a>

### Find in page

`page.find`

- **Sid** ✅ Yes: ⌘F find bar with 'x of y' display (⌘G is not bound) ([`crates/desktop/src/window/find.rs:17`](../../../crates/desktop/src/window/find.rs#L17))
- **sid-browser** ✅ Yes: ⌘F find, ⌘G next (`apps/macos/Sources/App/App/SidBrowserApp.swift:169@ff2938f8`)
- **Chrome** ✅ Yes: ⌘F, shows match count and positions on the scrollbar †
- **Edge** ✅ Yes: ⌘F find on page †
- **Safari** ✅ Yes: ⌘F find, matches highlighted †
- **Firefox** ✅ Yes: ⌘F, highlight all, match case, whole words †
- **Brave** ✅ Yes: Cmd/Ctrl+F †
- **Aside** ✅ Yes: Presumed inherited from Chromium find in page †

<a id="page-reader"></a>

### Reader mode

`page.reader`

- **Sid** ✅ Yes: Page right-click Reading Mode (Mozilla Readability) ([`crates/desktop/src/window/context_page.rs:36`](../../../crates/desktop/src/window/context_page.rs#L36))
- **sid-browser** ✅ Yes: Reading mode with local Readability.js (`apps/macos/Sources/App/Reading/ReaderMode.swift:9@ff2938f8`)
- **Chrome** ✅ Yes: Right-click > 'Open in reading mode': a full-page immersive reading view from 2026-04 ([blog.google](<https://blog.google/products-and-platforms/products/chrome/new-chrome-productivity-features/>))
- **Edge** ✅ Yes: Immersive Reader: font, spacing, focus. Copilot summaries from 147 (Windows) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Reader (⇧⌘R): adjust font and background; summary on Apple Intelligence devices †
- **Firefox** ✅ Yes: Reader View (⌥⌘R): adjust font, width and theme †
- **Brave** ✅ Yes: Speedreader reading mode (excluded in Origin) † ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Aside** ❔ Unknown: No mention of a separate reading mode †

<a id="page-translate"></a>

### Built-in full-page translation

`page.translate`

- **Sid** ✅ Yes: ⋯ menu and right-click Translate (default target ko), restore original. Unofficial Google translation; in a proxied profile, private windows included, the text goes through the profile's relay and is not sent while the relay is down (2026-12-04, compiled, not run) ([`crates/desktop/src/window/translation/service.rs:7`](../../../crates/desktop/src/window/translation/service.rs#L7), [`crates/desktop/src/app/proxy/route.rs`](../../../crates/desktop/src/app/proxy/route.rs))
- **sid-browser** ✅ Yes: Translate Page / Translate Page To (Google translation endpoint), sites and languages excluded from translation (`crates/core/src/translate.rs:40`, `apps/macos/Sources/App/App/SidBrowserApp.swift:280@ff2938f8`)
- **Chrome** ✅ Yes: Translate icon in the address bar or right-click > Translate, per-language always-translate setting †
- **Edge** ✅ Yes: Built-in Microsoft Translator: translate icon in the address bar, per-language automatic translation †
- **Safari** ✅ Yes: Translate the page with the translate icon in the address bar. 18+ languages including Korean ([apple.com](<https://www.apple.com/macos/feature-availability/>))
- **Firefox** ✅ Yes: On-device full-page translation (supports Korean). Includes iframes from 154 ([blog.mozilla.org](<https://blog.mozilla.org/en/firefox/cjk-translation-on-android/>))
- **Brave** ✅ Yes: Brave Translate full-page translation (proxy that does not send directly to Google) †
- **Aside** ✅ Yes: Aside translation in the Translate menu and right-click. Remembers the target language, prioritizes the visible area, includes frames ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="page-translate_selection"></a>

### Translate selected text

`page.translate_selection`

- **Sid** ✅ Yes: Right-click a selection > Translate Selection to (the translation language) shows Google's translation with Copy; it goes out the way the window's pages do, through a profile's proxy too. The Lasso Translate quick question still uses the AI model (2026-12-04, compiled, not run) ([`crates/desktop/src/window/translation/selection.rs`](../../../crates/desktop/src/window/translation/selection.rs))
- **sid-browser** ✅ Yes: After selecting, right-click Translate Selection to (configured language) (`crates/core/src/menu/page.rs:282`)
- **Chrome** ✅ Yes: Select text, then right-click > translate the selected text †
- **Edge** ✅ Yes: Right-click to translate selected text †
- **Safari** ✅ Yes: Right-click selected text > Translate (macOS translation popup) †
- **Firefox** ✅ Yes: Right-click selected text to translate (on device) †
- **Brave** 🟡 Partial: Request translation of selected text through the right-click Brave Leo menu †
- **Aside** ✅ Yes: Translate is a default shortcut button when text is selected ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="page-read_aloud"></a>

### Read page aloud (TTS)

`page.read_aloud`

- **Sid** 🟡 Partial: Built, not run: Page menu > Read Aloud runs a script in the page that reads the selection, else the article Readability finds, else the page's text, in short pieces through the page's `speechSynthesis` in the page's language, with a bar to pause or stop (Esc stops too, and asking again stops). Whether CEF has voices is unverified and needs a run; the script alerts when `speechSynthesis` is missing (2026-12-06, compiled, not run) ([`crates/desktop/src/window/context_page/read_aloud.js`](../../../crates/desktop/src/window/context_page/read_aloud.js), [`crates/desktop/src/chrome/popup/native/page.rs`](../../../crates/desktop/src/chrome/popup/native/page.rs))
- **sid-browser** 🟡 Partial: Only a right-click Speech menu for selected text. No whole-page read-aloud (`apps/macos/Sources/App/Browser/UI/PageMenu.swift:116@ff2938f8`)
- **Chrome** 🟡 Partial: Read aloud within reading mode (voice, speed, highlighting). No read-aloud button for the regular page view †
- **Edge** ✅ Yes: ⌘⇧U Read aloud: natural voices and speed, PDF support (speed and stability improved in 145) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** 🟡 Partial: A dedicated 'Listen to Page' on Mac is not confirmed. macOS reading such as Edit > Speech > Start Speaking ([discussions.apple.com](<https://discussions.apple.com/thread/255898927>))
- **Firefox** 🟡 Partial: Desktop centers on Reader View narration. A new 'listen to page' is only previewed on the roadmap ([firefox.com](<https://www.firefox.com/en-US/blog/firefox-roadmap/>))
- **Brave** 🟡 Partial: Read aloud (TTS) inside Speedreader (reading mode) †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="page-screenshot"></a>

### Capture visible area / region / full page from the browser

`page.screenshot`

- **Sid** ✅ Yes: The page's right-click menu has Capture Page (what shows) and Capture Full Page (the whole page, up to 16,384 px tall), saved as a PNG in the downloads folder with Show in Finder; no region picker (2026-12-04, compiled, not run) ([`crates/desktop/src/window/page_capture.rs`](../../../crates/desktop/src/window/page_capture.rs))
- **sid-browser** 🟡 Partial: No UI tool. Only CLI `sid shot [element] [--full]` (`crates/cli/src/main.rs:292`)
- **Chrome** 🟡 Partial: No official button: DevTools 'Capture full size screenshot' or the experimental Desktop Screenshots flag ([windowsreport.com](<https://windowsreport.com/google-chrome-screenshot-is-back/>))
- **Edge** ✅ Yes: Screenshot (⌘⇧S): area or full page, copy or save after pen markup ([explore.microsoft.com](<https://explore.microsoft.com/en-us/edge/features/screenshot>))
- **Safari** 🟡 Partial: No browser capture tool. macOS ⇧⌘5, File > Export as PDF, Web Inspector capture †
- **Firefox** ✅ Yes: ⇧⌘S: capture region, visible area or full page; copy/save †
- **Brave** ✅ Yes: Screenshot tool (Ctrl+Shift+S area selection), preview before saving, Save menu ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Capture visible area, full page, element or free area, then copy/save as PNG ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="page-pdf_view"></a>

### Built-in PDF viewer

`page.pdf_view`

- **Sid** ✅ Yes: Chromium built-in PDF viewer. Can be changed to 'download' in Settings > Content (execution unverified) ([`crates/engine-cef/src/runtime/preferences/site.rs:75`](../../../crates/engine-cef/src/runtime/preferences/site.rs#L75))
- **sid-browser** ✅ Yes: Chromium PDF viewer, choose open/download in site settings (`apps/views/ui/shell/settings/content.js:175`)
- **Chrome** ✅ Yes: Built-in PDF viewer (thumbnails, outline, rotation, two-page view) ([9to5google.com](<https://9to5google.com/2026/02/19/chrome-split-view-pdf/>))
- **Edge** ✅ Yes: Built-in PDF reader based on the Adobe engine (transition completed in 156), table of contents, two-page view ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-policies/newpdfreaderenabled>))
- **Safari** ✅ Yes: Built-in PDF viewing in the window: zoom, save, open in Preview ([support.apple.com](<https://support.apple.com/guide/safari/ibrw1090/mac>))
- **Firefox** ✅ Yes: Built-in PDF.js viewer; startup speed improved up to 45% in 156 ([firefox.com](<https://www.firefox.com/en-US/firefox/156.0/releasenotes/>))
- **Brave** ✅ Yes: Built-in PDF viewer †
- **Aside** ✅ Yes: Presumed inherited from the Chromium PDF viewer (the agent reads PDFs with PDFium) † ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="page-pdf_edit"></a>

### Annotate / fill / sign PDF

`page.pdf_edit`

- **Sid** ❔ Unknown: No editing features of the app's own. Whether the Chromium viewer's annotation tools are exposed is unverified †
- **sid-browser** ❔ Unknown: No PDF editing UI of its own. Whether annotation and signing work in the CEF PDF viewer needs verification by execution †
- **Chrome** ✅ Yes: Highlighting, handwriting (signatures), and notes in the PDF viewer, form filling, 'Save to Google Drive' (145) ([9to5google.com](<https://9to5google.com/2026/02/19/chrome-split-view-pdf/>))
- **Edge** ✅ Yes: Handwriting, highlighting, text notes, basic forms, certificate signature verification. Editing body text requires paid Acrobat ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-pdf>))
- **Safari** 🟡 Partial: Editing in the Safari viewer is limited. Annotate and sign by opening in Preview (extent of form filling not confirmed) †
- **Firefox** ✅ Yes: Highlight, text, draw, image, signature; reorder, delete and merge pages (150~153) ([firefox.com](<https://www.firefox.com/en-US/firefox/150.0/releasenotes/>))
- **Brave** ❔ Unknown: Annotation and signing features could not be confirmed †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="page-print"></a>

### Print and save as PDF

`page.print`

- **Sid** ✅ Yes: ⋯ menu and right-click Print (save as PDF from the system print dialog). Only a ⌘P label, no shortcut ([`crates/engine-cef/src/page.rs:128`](../../../crates/engine-cef/src/page.rs#L128))
- **sid-browser** ✅ Yes: ⌘P, ⌥⌘P system print (save as PDF) (`apps/macos/Sources/App/App/SidBrowserApp.swift:162@ff2938f8`)
- **Chrome** ✅ Yes: ⌘P preview, destination 'Save as PDF' †
- **Edge** ✅ Yes: Print preview and Save as PDF †
- **Safari** ✅ Yes: ⌘P, save as PDF / File > Export as PDF †
- **Firefox** ✅ Yes: Print preview, save as PDF †
- **Brave** ✅ Yes: Printing and save as PDF †
- **Aside** ✅ Yes: Presumed inherited from Chromium printing and save as PDF †

<a id="page-save"></a>

### Save page to disk

`page.save`

- **Sid** ✅ Yes: Right-click > Save Page as Single File… saves the page with its images and styles as one MHTML file where you choose; Save As still downloads the address again (2026-12-04, compiled, not run) ([`crates/desktop/src/window/save_page.rs`](../../../crates/desktop/src/window/save_page.rs))
- **sid-browser** ✅ Yes: ⌘S save page (`apps/macos/Sources/App/App/SidBrowserApp.swift:130@ff2938f8`)
- **Chrome** ✅ Yes: ⌘S: complete webpage / HTML only / single file (MHTML) †
- **Edge** ✅ Yes: ⌘S save page †
- **Safari** ✅ Yes: File > Save As: Web Archive or Page Source †
- **Firefox** ✅ Yes: ⌘S: save as complete web page/HTML/text †
- **Brave** ✅ Yes: Save page †
- **Aside** ✅ Yes: Presumed inherited from Chromium save page †

<a id="page-force_dark"></a>

### Force dark appearance on web content

`page.force_dark`

- **Sid** 🟡 Partial: Built, not run: Settings > Appearance > Dark mode for web pages (`web.force_dark`, saved with the profile): the engine sends DevTools' `Emulation.setAutoDarkModeOverride` to each page when it applies the profile's user agent and time zone, and clears it when the switch is turned off. Whether CEF applies the override is unverified and needs a run (2026-12-06, compiled, not run) ([`crates/browser-core/src/preferences.rs`](../../../crates/browser-core/src/preferences.rs), [`crates/engine-cef/src/runtime/preferences.rs`](../../../crates/engine-cef/src/runtime/preferences.rs), [`crates/engine-cef/src/automation.rs`](../../../crates/engine-cef/src/automation.rs))
- **sid-browser** — No: No forced dark mode on web pages
- **Chrome** 🟡 Partial: Only the experimental 'Auto Dark Mode for Web Contents' flag in chrome://flags †
- **Edge** 🟡 Partial: Dark mode in Web Remix appearance settings (gradual rollout) or forced dark via flags ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/web-remix-in-microsoft-edge>))
- **Safari** 🟡 Partial: 27.3 beta Adaptive Dark Mode: automatically darkens light pages (sites can opt out with only light) ([developer.apple.com](<https://developer.apple.com/documentation/safari-release-notes/safari-27_3-release-notes>))
- **Firefox** 🧩 Extension: No built-in forced dark. Contrast (color override) setting or the Dark Reader extension †
- **Brave** 🟡 Partial: Requires Auto Dark Mode for Web Contents in brave://flags †
- **Aside** ✅ Yes: Setting to force dark mode on web pages (improved by applying it earlier) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="page-text_fragment"></a>

### Copy link to highlighted text

`page.text_fragment`

- **Sid** ✅ Yes: Right-click a selection on a web page > Copy Link to Highlight copies the address with a text fragment (`#:~:text=`; the first and last words of a long selection) (2026-12-04, compiled, not run) ([`crates/browser-core/src/text_fragment.rs`](../../../crates/browser-core/src/text_fragment.rs))
- **sid-browser** ✅ Yes: After selecting, right-click Copy Link to Highlight (`crates/core/src/menu/page.rs:258`)
- **Chrome** ✅ Yes: Select, then right-click > 'Copy link to highlight' (#:~:text=) †
- **Edge** ✅ Yes: Select, then right-click > Copy link to highlight †
- **Safari** ✅ Yes: Select text, then right-click > Copy Link with Highlight (18.2+) ([tidbits.com](<https://tidbits.com/2025/04/23/text-fragments-enable-deep-linking-on-web-pages/>))
- **Firefox** ❔ Unknown: Text fragment links open, but official availability of a 'copy link to selected sentence' menu could not be confirmed (extensions exist) ([connect.mozilla.org](<https://connect.mozilla.org/t5/ideas/copy-link-to-highlight/idc-p/85697>))
- **Brave** ✅ Yes: 'Copy link to selection' †
- **Aside** ✅ Yes: Presumed inherited from Chromium 'copy link to selection' †

<a id="page-context_menu"></a>

### Link / image / selection / media / field context menus

`page.context_menu`

- **Sid** ✅ Yes: Link, image (with Google Lens), selection, field (spelling suggestions, Add to Dictionary, Autofill…), video and audio (Play/Pause, Mute, Loop, Show Controls, Picture in Picture, Open/Save/Copy address) and page menus, drawn natively (2026-12-04, compiled, not run) ([`crates/desktop/src/chrome/popup/native/page.rs`](../../../crates/desktop/src/chrome/popup/native/page.rs), [`crates/engine-cef/src/automation/media.js`](../../../crates/engine-cef/src/automation/media.js))
- **sid-browser** ✅ Yes: Shared Rust right-click menu (extension items, translate, lens, PIP etc.) (`crates/core/src/menu/page.rs:244`)
- **Chrome** ✅ Yes: Menus for links (Split View, Incognito), images (Lens), selections (translate, Gemini), and input fields (passwords) †
- **Edge** ✅ Yes: Separate menus for links, images, selections, and input fields. The mini menu on Mac was removed in 143 ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Separate menus for links, images, selections and media, with Look Up, translate, share and Services integration †
- **Firefox** ✅ Yes: Separate menus for links, images, selections, media and input fields (including translate, screenshot and AI) †
- **Brave** ✅ Yes: Rich right-click menu; Shift+right-click bypasses a site's menu hijacking ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Adds Aside items such as translate and bookmark to the Chromium right-click menu † ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="page-visual_search"></a>

### Visual search on an image or region

`page.visual_search`

- **Sid** ✅ Yes: Right-click an image > Search Image with Google Lens opens Lens with the image's address (2026-12-04, compiled, not run). Lasso's area 'Search image' still asks the AI model for a description and search terms ([`crates/desktop/src/chrome/popup/native/page.rs`](../../../crates/desktop/src/chrome/popup/native/page.rs))
- **sid-browser** ✅ Yes: Image right-click Search Image with Google Lens (`crates/core/src/menu/page.rs:244`)
- **Chrome** ✅ Yes: Right-click > Search with Google Lens: drag over a screen area, results and follow-up questions in the side panel †
- **Edge** ✅ Yes: Right-click image > Bing Visual Search (area selection) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Right-click image > Look Up; macOS 27 Visual Intelligence (⇧⌘Space) searches or asks about a screen region ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** 🟡 Partial: Right-click image for Google Lens search when Google is the default engine (gradual rollout) ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/search-web-images-firefox-google-lens>))
- **Brave** ❔ Unknown: A built-in lens-style image search could not be confirmed †
- **Aside** ✅ Yes: Circle an area with Lasso, then Search image (default shortcut action) ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="page-web_apps"></a>

### Install a site as an app / web app

`page.web_apps`

- **Sid** 🟡 Partial: Page menu > Open Site as App (also the command palette and Settings > Web Apps) opens the site in a window with a slim bar (back, reload, the page's name, a menu) instead of tabs and toolbar, in the same profile and at its remembered place and size; links to other sites go to the browser and a sign-in popup opens over the app. Sid writes the launcher itself (macOS `~/Applications/<Name>.app`, a Linux desktop file, a Windows Start Menu shortcut) and starts it with `--app=<url>`. It is not a PWA install: the launcher icon is Sid's and the Dock or taskbar does not group per app. Built, not run; the Windows and Linux launcher code could not be built here (2026-12-06) ([`crates/desktop/src/window/web_app.rs`](../../../crates/desktop/src/window/web_app.rs), [`crates/desktop/src/app/web_apps.rs`](../../../crates/desktop/src/app/web_apps.rs), [`crates/browser-core/src/web_apps.rs`](../../../crates/browser-core/src/web_apps.rs), [`progress/G1.md`](../progress/G1.md))
- **sid-browser** — No: No installing sites as apps (PWA)
- **Chrome** ✅ Yes: ⋮ > Cast, save, and share > Install page as app. Web Install API added in 158 ([gigazine.net](<https://gigazine.net/gsc_news/en/20261118-google-chrome-158/>))
- **Edge** ✅ Yes: ⋯ > Apps > Install this site as an app (menu bug fixed in a 158 update) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: File > Add to Dock: web app with its own window, cookies and notifications (Sonoma+) †
- **Firefox** — No: Not supported on macOS. Web apps (taskbar) are Windows only ([support.mozilla.org](<https://support.mozilla.org/kb/web-apps-firefox-windows>))
- **Brave** ✅ Yes: Install sites as apps (PWA), address bar Install icon (can be hidden) † ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ❔ Unknown: No mention of a feature to install sites as apps †

<a id="page-link_preview"></a>

### Preview a link without leaving the page

`page.link_preview`

- **Sid** ✅ Yes: Hold a link for 0.6 seconds or ⇧⌥-click it (since 1.29.0, 2026-12-11; Settings > Mouse Gestures > Preview links by holding them, on by default), or right-click a link > Preview Link: the link opens beside the page as a preview (split view), with a bar to Keep as Tab or Close Preview; a new preview replaces the last. No floating popover over the page. The owner's first try (2026-12-11) failed because the right-click menu did not show; the hold and ⇧⌥-click do not need that menu (2026-12-11, built, not run) ([`crates/desktop/src/window/link_preview.rs`](../../../crates/desktop/src/window/link_preview.rs), [`crates/engine-cef/src/page_bridge.js`](../../../crates/engine-cef/src/page_bridge.js))
- **sid-browser** — No: No link Peek (peek is only for the sidebar edge)
- **Chrome** 🟡 Partial: chrome://flags/#link-preview experiment (Alt+click, long press). Not an official feature ([sources.debian.org](<https://sources.debian.org/src/chromium/139.0.7258.138-1/chrome/browser/preloading/preview/README.md>))
- **Edge** ❔ Unknown: Could not confirm an official desktop link preview feature †
- **Safari** ✅ Yes: Force Click (press hard on the trackpad) a link for a preview popover †
- **Firefox** ✅ Yes: Long-click or right-click a link, Preview Link. Optional on-device AI key points (English-focused) ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/use-link-previews-firefox>))
- **Brave** ❔ Unknown: A Peek-style preview on desktop could not be confirmed †
- **Aside** — No: User opinion that there is no link preview like Arc's Peek (the company's own comparison article) ([aside.com](<https://aside.com/blog/aside-vs-dia>))

<a id="page-pip"></a>

### Picture-in-picture video

`page.pip`

- **Sid** ❔ Unknown: No app UI (video right-click items removed). Whether a site's own PiP button works is unverified ([`crates/engine-cef/src/client/context_menu.rs:45`](../../../crates/engine-cef/src/client/context_menu.rs#L45))
- **sid-browser** ✅ Yes: Video right-click Picture in Picture (`crates/core/src/menu/page.rs:317`)
- **Chrome** ✅ Yes: Video PIP (right-click, media controls), automatic PIP on tab switch for supported sites †
- **Edge** ✅ Yes: Video PIP, automatic PIP on supported sites †
- **Safari** ✅ Yes: Video PIP: Enter Picture in Picture from the video menu or the address bar audio icon †
- **Firefox** ✅ Yes: PIP, option for automatic PIP of background tabs (147), 0.25~2x speed (160) ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** ✅ Yes: PIP supported (Linux behavior fixed in 1.96) † ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Auto PiP (on tab switch, off by default), native macOS PiP window ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="page-media_hub"></a>

### Control media playing in any tab from one place

`page.media_hub`

- **Sid** ✅ Yes: A media button appears in the toolbar while a tab of the window has video or audio; its list shows each such tab's media title, plays or pauses it, and goes to the tab. Media keys and Now Playing control the last tab that played (2026-12-04, compiled, not run) ([`crates/desktop/src/chrome/popup/toolbar/extras.rs`](../../../crates/desktop/src/chrome/popup/toolbar/extras.rs))
- **sid-browser** ✅ Yes: Control playing tabs from the toolbar media control (`apps/macos/Sources/App/Browser/UI/MediaControls.swift:56@ff2938f8`)
- **Chrome** ✅ Yes: Toolbar media controls manage playback, PIP, and Cast for all tabs †
- **Edge** ✅ Yes: Per-tab playback control in the toolbar media controls †
- **Safari** 🟡 Partial: No Safari hub of its own. Control from Now Playing in the macOS menu bar or Control Center †
- **Firefox** 🟡 Partial: No unified hub. macOS Now Playing and media keys, mute command in the address bar ([firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>))
- **Brave** ✅ Yes: Chromium global media controls †
- **Aside** ✅ Yes: Toolbar media control (always shown before Ask Aside) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="page-annotate"></a>

### Highlight / annotate pages or take notes in browser

`page.annotate`

- **Sid** 🟡 Partial: Select text, right-click > Highlight Selection (yellow, green, blue, pink, or with a note). The highlight is saved per page with a text-quote anchor that Rust finds again after the page changes a little, and painted with the page's CSS Custom Highlight API by a script in Sid's own world, so the page cannot see the notes. `sid://annotations` lists them by page and edits, deletes, jumps to, exports (Markdown) and copies them. Not in private windows; iframes and shadow roots are not read. Built, not run (2026-12-06) ([`crates/browser-core/src/annotations.rs`](../../../crates/browser-core/src/annotations.rs), [`crates/engine-cef/src/automation/annotate.js`](../../../crates/engine-cef/src/automation/annotate.js), [`crates/desktop/src/window/annotations.rs`](../../../crates/desktop/src/window/annotations.rs), [`progress/G1.md`](../progress/G1.md))
- **sid-browser** — No: No web highlights or notes
- **Chrome** 🧩 Extension: No feature for saving highlights or notes on web pages (PDF only). Extension required †
- **Edge** 🧩 Extension: No web page annotations or notes (Collections retired). Extension required †
- **Safari** ✅ Yes: Adding a selected sentence to a Quick Note leaves a highlight on the page, and the note leads back to it †
- **Firefox** 🟡 Partial: Tab Notes: per-page (URL) notes up to 1,000 characters, a Firefox Labs experimental feature ([connect.mozilla.org](<https://connect.mozilla.org/t5/discussions/new-in-nightly-tab-notes-feedback-wanted/m-p/117040>))
- **Brave** — No: No web highlight or note tool (extensions substitute) †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="page-hide_elements"></a>

### Hide chosen page elements (distraction control / element picker)

`page.hide_elements`

- **Sid** ✅ Yes: Right-click > Hide Element hides the element under the menu and remembers it for the site (by id, or a path of tags and classes); Show Hidden Elements brings the site's back. Ad list rules still hide ads automatically (2026-12-04, compiled, not run) ([`crates/desktop/src/window/hide_elements.rs`](../../../crates/desktop/src/window/hide_elements.rs), [`crates/engine-cef/src/automation/pick_element.js`](../../../crates/engine-cef/src/automation/pick_element.js))
- **sid-browser** 🟡 Partial: No element picker tool; hiding only via Site Boosts (user CSS/JS) (`crates/core/src/boosts.rs:14`)
- **Chrome** 🧩 Extension: No element hiding feature. Content blocking extension required †
- **Edge** 🟡 Partial: Hide elements and simplify pages with a Web Remix 'Custom' request (experimental, MS account, gradual rollout) ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/web-remix-in-microsoft-edge>))
- **Safari** ✅ Yes: Page Menu > Hide Distracting Items; Show Hidden Items from the eye icon (macOS 15+) ([support.apple.com](<https://support.apple.com/en-us/120682>))
- **Firefox** 🧩 Extension: No built-in element hiding. uBlock Origin element picker etc. †
- **Brave** ✅ Yes: Select and hide elements with Shields Block Elements; a shortcut can be assigned (1.94) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ❔ Unknown: Supports ad filter rules, but no mention of a UI to pick and hide elements †

<a id="page-autoplay"></a>

### Block or limit autoplaying video/audio

`page.autoplay`

- **Sid** ✅ Yes: Site Settings > Block autoplay makes video and sound wait for a click or key on the page (Chromium's `autoplay-policy=user-gesture-required`, for every profile from the next launch) (2026-12-04, compiled, not run) ([`crates/engine-cef/src/runtime/startup.rs`](../../../crates/engine-cef/src/runtime/startup.rs))
- **sid-browser** — No: No autoplay policy setting (tab and site mute only)
- **Chrome** 🟡 Partial: No autoplay blocking setting (automatic policy based on visit history). Only per-site sound blocking †
- **Edge** ✅ Yes: Settings > Site permissions > Media autoplay: Allow/Limit (policy also 'Limit' in 148) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Settings > Websites > Auto-Play: allow all/stop media with sound/never †
- **Firefox** ✅ Yes: Autoplay setting: block audio (default) or block audio and video, per-site exceptions †
- **Brave** ✅ Yes: Autoplay permission control in site settings †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

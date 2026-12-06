// Sid's engine API: what Sid asks of the custom CEF build that carries Sid's engine patches (docs/engine-patches.md), as plain
// C functions that Sid finds by name at run time (`dlsym` on macOS and Linux, `GetProcAddress` on Windows). Stock CEF has none
// of them, and Sid then does without: nothing here is needed to start.
//
// Rules: every call is made on CEF's UI thread (the thread Sid pumps CEF on; on macOS the main thread). A call made from
// another thread does nothing and returns the failure value. A string the engine returns is its own copy: the caller frees it
// with `sid_engine_free_string`. Strings are UTF-8. A browser is named by `CefBrowser::GetIdentifier()`.
//
// One copy of this file: patches/common/cef/sid_engine.patch makes the build compile the engine side from it, and
// crates/engine-cef declares the same functions for Rust. SID_ENGINE_REVISION is raised whenever the engine patches change in a
// way Sid should be able to see (the `revision` of `sid_engine_info`); `check_patches.py` and the tests read it from here.

#ifndef SID_ENGINE_H_
#define SID_ENGINE_H_

#ifdef __cplusplus
extern "C" {
#endif

// The revision of Sid's engine patches (a whole number, raised with every change that Sid's Rust side could notice).
#define SID_ENGINE_REVISION 1

// What `sid_engine_extension_action_run` answers.
#define SID_ACTION_FAILED (-1)            // no such page or extension, not on the UI thread, or the page has no action runner
#define SID_ACTION_DONE 0                 // nothing for Sid to show: `chrome.action.onClicked` was fired, or the click did nothing
#define SID_ACTION_SHOW_POPUP 1           // Sid shows the extension's popup page (`popup` in the snapshot)
#define SID_ACTION_TOGGLE_SIDE_PANEL 2    // the extension asked for its side panel (Sid has no engine support for one yet)

#if defined(SID_ENGINE_IMPLEMENTATION)
#if defined(_WIN32)
#define SID_ENGINE_EXPORT __declspec(dllexport)
#else
#define SID_ENGINE_EXPORT __attribute__((visibility("default")))
#endif
#else
#define SID_ENGINE_EXPORT
#endif

// A static JSON text that says this is Sid's engine: {"revision":1,"cef":"158.0.7+g...+chromium-...","features":["fingerprint",
// "extension-actions"]}. A feature is listed only if the patches that make it work are in this build. Never null; not freed.
SID_ENGINE_EXPORT const char* sid_engine_info(void);

// The state of every enabled extension's action (its toolbar button) for the page `browser_id` shows, as a JSON text, or null:
//   {"v":1,"tab":<the extension system's id of the page's tab>,"actions":[
//     {"id":"<extension id>","name":"...","type":"action"|"browser_action"|"page_action",
//      "title":"<tooltip, per tab>","badge":"<badge text, per tab, may be empty>",
//      "badge_bg":<ARGB integer>,"badge_fg":<ARGB integer>,
//      "visible":true|false,        // false: the extension disabled the button for this tab (Sid greys it out)
//      "popup":"<popup page URL for this tab, or empty>",
//      "icon_png":"<base64 PNG of an icon the extension set with action.setIcon for this tab, or absent>"}, ...]}
// Extensions with no action are left out. Free the text with `sid_engine_free_string`.
SID_ENGINE_EXPORT char* sid_engine_extension_actions(int browser_id);

// A number that goes up every time any extension changes its action (badge, title, icon, visibility, popup): Sid reads it on its
// own tick and asks for the snapshot only when it changed. 0 before the first call of `sid_engine_extension_actions`.
SID_ENGINE_EXPORT int sid_engine_extension_action_serial(void);

// The person pressed an extension's button for the page `browser_id` shows. Chromium runs the click as Chrome does: it grants the
// extension `activeTab` on the page, runs what the extension had waiting for permission, and fires `chrome.action.onClicked`
// when the extension has no popup. Returns one of the SID_ACTION_ values; with SID_ACTION_SHOW_POPUP, Sid opens the popup page
// itself and tells the engine about it with `sid_engine_extension_popup_attach`.
SID_ENGINE_EXPORT int sid_engine_extension_action_run(int browser_id, const char* extension_id);

// Sid shows an extension's popup page (or any page of an extension that is Sid's own window) in the browser `popup_browser_id`, for
// the page `owner_browser_id`. From now on the extension's calls from that page that mean "the current window" (`chrome.tabs.query`
// with `currentWindow: true`, `chrome.windows.getCurrent`) answer with the window of the owner, as they do for a popup in Chrome,
// and not with the popup's own window. Returns 1 on success, 0 on failure. `sid_engine_extension_popup_detach` ends it (it also ends
// by itself when the popup's page goes away).
SID_ENGINE_EXPORT int sid_engine_extension_popup_attach(int popup_browser_id, int owner_browser_id);
SID_ENGINE_EXPORT void sid_engine_extension_popup_detach(int popup_browser_id);

// Frees a string the engine returned.
SID_ENGINE_EXPORT void sid_engine_free_string(char* text);

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SID_ENGINE_H_
